//! Clipboard: the history (text and images, pins kept in the registry), reading and
//! writing text and images.

use std::sync::Arc;

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows::core::w;

fn open(hwnd: HWND) -> bool {
    for _ in 0..10 {
        if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    false
}

/// One entry of the clipboard history: text, an image (then `text` is empty), or files copied
/// in Explorer (then `text` holds their paths, one a line).
#[derive(Clone)]
pub struct Item {
    pub text: String,
    pub image: Option<Arc<Image>>,
    pub pinned: bool,
    /// the same text with its formatting (HTML from browsers, RTF from Word), put back with it
    pub rich: Vec<(u32, Arc<[u8]>)>,
    pub files: bool,
}

static KIND: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Which kind the list shows: 0 all, 1 text, 2 links, 3 images, 4 files.
pub fn kind() -> u8 {
    KIND.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn set_kind(k: u8) {
    KIND.store(k, std::sync::atomic::Ordering::Relaxed);
}

impl Item {
    pub fn is_kind(&self, k: u8) -> bool {
        let link = || {
            let t = self.text.trim();
            (t.starts_with("http://") || t.starts_with("https://") || t.starts_with("www.")) && !t.contains(char::is_whitespace)
        };
        match k {
            1 => self.image.is_none() && !self.files && !link(),
            2 => self.image.is_none() && !self.files && link(),
            3 => self.image.is_some(),
            4 => self.files,
            _ => true,
        }
    }

    /// It has every word of `q` (folded: accents and case don't matter), in any order.
    pub fn has_words(&self, q: &str) -> bool {
        if q.is_empty() {
            return true;
        }
        // (asked every frame: the start of a long text is enough)
        let cut = self.text.char_indices().nth(20_000).map_or(self.text.len(), |c| c.0);
        let text = crate::panel::fold(&self.text[..cut]);
        q.split_whitespace().all(|w| text.contains(w))
    }
}

/// A copied image: the clipboard bytes to put back, and a small square preview.
pub struct Image {
    pub dib: Vec<u8>,
    /// THUMB x THUMB premultiplied RGBA, center crop
    pub thumb: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub hash: u64,
}

pub const THUMB: u32 = 48;
/// history length, pins included
pub const MAX_ITEMS: usize = 30;
pub const MAX_PINS: usize = 5;
/// images bigger than this are not kept (a 4K screenshot is ~33 MB)
const MAX_DIB: usize = 64 << 20;
/// pinned texts in the registry, joined by this separator
const PINS_KEY: &str = "ClipPins";
const SEP: char = '\u{1E}';
/// a pinned entry that is files, not text, starts with this
const FILES_MARK: char = '\u{1F}';
/// formatted copies kept with a text: browsers (HTML), Word / WordPad (RTF)
const RICH: [windows::core::PCWSTR; 2] = [w!("HTML Format"), w!("Rich Text Format")];
/// the most kept of one formatted copy, and of a text
const MAX_RICH: usize = 8 << 20;
pub const MAX_TEXT: usize = 4 << 20;

impl Item {
    pub fn text(text: String) -> Self {
        Item { text, image: None, pinned: false, rich: Vec::new(), files: false }
    }

    pub fn files(paths: &[String]) -> Self {
        Item { text: paths.join("\n"), image: None, pinned: false, rich: Vec::new(), files: true }
    }

    /// The copied files' paths (empty for text and images).
    pub fn paths(&self) -> Vec<&str> {
        if self.files { self.text.lines().filter(|l| !l.is_empty()).collect() } else { Vec::new() }
    }

    pub fn same(&self, other: &Item) -> bool {
        match (&self.image, &other.image) {
            (Some(a), Some(b)) => a.hash == b.hash,
            (None, None) => self.text == other.text && self.files == other.files,
            _ => false,
        }
    }
}

/// Pinned texts saved last time (images are not saved).
pub fn load_pins() -> Vec<Item> {
    crate::reg::get_string(PINS_KEY)
        .unwrap_or_default()
        .split(SEP)
        .filter(|s| !s.is_empty())
        .take(MAX_PINS)
        .map(|s| {
            let mut it = match s.strip_prefix(FILES_MARK) {
                Some(p) => Item::files(&p.lines().map(str::to_string).collect::<Vec<_>>()),
                None => Item::text(s.to_string()),
            };
            it.pinned = true;
            it
        })
        .collect()
}

pub fn save_pins(items: &[Item]) {
    let s: Vec<String> = items
        .iter()
        .filter(|i| i.pinned && i.image.is_none())
        .map(|i| if i.files { format!("{FILES_MARK}{}", i.text) } else { i.text.clone() })
        .collect();
    crate::reg::set_string(PINS_KEY, &s.join(&SEP.to_string()));
}

/// The source app (e.g. a password manager) asked clipboard monitors to ignore this.
fn excluded() -> bool {
    unsafe {
        [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")].into_iter().any(|name| {
            let f = RegisterClipboardFormatW(name);
            f != 0 && IsClipboardFormatAvailable(f).is_ok()
        })
    }
}

/// The bytes of one clipboard format (the clipboard is open), at most `max`.
unsafe fn data(format: u32, max: usize) -> Option<Vec<u8>> {
    unsafe {
        if IsClipboardFormatAvailable(format).is_err() {
            return None;
        }
        let h = GetClipboardData(format).ok()?;
        let g = windows::Win32::Foundation::HGLOBAL(h.0);
        let size = GlobalSize(g);
        if size == 0 || size > max {
            return None;
        }
        let p = GlobalLock(g) as *const u8;
        if p.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(p, size).to_vec();
        let _ = GlobalUnlock(g);
        Some(v)
    }
}

/// UTF-16 bytes up to the first NUL.
fn wide(b: &[u8]) -> String {
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&u)
}

/// The paths in a CF_HDROP block (DROPFILES, then the names, each ending in NUL, then a NUL).
fn drop_paths(b: &[u8]) -> Vec<String> {
    let at = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let (Some(off), Some(wide_names)) = (at(0), at(16)) else { return Vec::new() };
    let Some(rest) = b.get(off as usize..) else { return Vec::new() };
    if wide_names != 0 {
        let u: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        u.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(String::from_utf16_lossy).collect()
    } else {
        rest.split(|&c| c == 0).take_while(|s| !s.is_empty()).map(|s| String::from_utf8_lossy(s).into_owned()).collect()
    }
}

/// The words of a "HTML Format" block: its fragment with the tags taken out, line breaks kept.
fn html_text(b: &[u8]) -> String {
    let s = String::from_utf8_lossy(b);
    let frag = match (s.find("<!--StartFragment-->"), s.find("<!--EndFragment-->")) {
        (Some(i), Some(j)) if j > i => &s[i + 20..j],
        _ => &s,
    };
    let mut out = String::new();
    let mut tag = String::new();
    let mut in_tag = false;
    for ch in frag.chars() {
        match ch {
            '<' => {
                in_tag = true;
                tag.clear();
            }
            '>' if in_tag => {
                in_tag = false;
                let t = tag.trim_start_matches('/').split([' ', '/']).next().unwrap_or("").to_ascii_lowercase();
                if matches!(t.as_str(), "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4") && !out.ends_with('\n') && !out.is_empty() {
                    out.push('\n');
                }
            }
            _ if in_tag => tag.push(ch),
            '\r' | '\n' => {}
            _ => out.push(ch),
        }
    }
    let out = out.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    out.trim().to_string()
}

/// What was just copied, as a history entry: files (Explorer), else text with its formatting,
/// else an image. None for nothing usable, or when the source app (a password manager) asked
/// clipboard watchers and Windows' own history to leave it alone.
pub fn read(hwnd: HWND) -> Option<Item> {
    unsafe {
        if excluded() || !open(hwnd) {
            return None;
        }
        let item = (|| {
            // "CanIncludeInClipboardHistory" = 0: keep it out of the history
            let f = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
            if f != 0 && data(f, 64).is_some_and(|b| b.len() >= 4 && b[..4] == [0, 0, 0, 0]) {
                return None;
            }
            if let Some(b) = data(windows::Win32::System::Ole::CF_HDROP.0 as u32, 4 << 20) {
                let paths = drop_paths(&b);
                if !paths.is_empty() {
                    return Some(Item::files(&paths));
                }
            }
            let html = RegisterClipboardFormatW(RICH[0]);
            let text = match data(CF_UNICODETEXT.0 as u32, MAX_TEXT * 2 + 2) {
                Some(b) => Some(wide(&b)),
                // only HTML (some web apps): its words, the HTML kept with them
                None => data(html, MAX_RICH).map(|b| html_text(&b)),
            };
            if let Some(text) = text {
                if text.trim().is_empty() {
                    return None;
                }
                let mut it = Item::text(text);
                for name in RICH {
                    let f = RegisterClipboardFormatW(name);
                    if let Some(r) = data(f, MAX_RICH) {
                        it.rich.push((f, r.into()));
                    }
                }
                return Some(it);
            }
            let dib = data(CF_DIB.0 as u32, MAX_DIB)?;
            let (thumb, w, h) = thumbnail(&dib, THUMB)?;
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            std::hash::Hash::hash(&dib, &mut hasher);
            let img = Image { hash: std::hash::Hasher::finish(&hasher), dib, thumb, w, h };
            Some(Item { text: String::new(), image: Some(Arc::new(img)), pinned: false, rich: Vec::new(), files: false })
        })();
        let _ = CloseClipboard();
        item
    }
}

/// Put a history entry back exactly as it was copied: the text with its formatting, the
/// image, or the files (pasted in Explorer, chat apps, mail as files).
pub fn write_item(hwnd: HWND, it: &Item) -> bool {
    if let Some(img) = &it.image {
        return write_dib(hwnd, &img.dib);
    }
    if it.files {
        // DROPFILES: names start at byte 20, wide
        let mut b = Vec::new();
        for v in [20u32, 0, 0, 0, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for p in it.paths() {
            for c in p.encode_utf16().chain(Some(0)) {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
        b.extend_from_slice(&[0, 0]);
        let effect = unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) };
        return put_all(hwnd, &[(windows::Win32::System::Ole::CF_HDROP.0 as u32, &b), (effect, &1u32.to_le_bytes())]);
    }
    let wide: Vec<u8> = it.text.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
    let mut all: Vec<(u32, &[u8])> = vec![(CF_UNICODETEXT.0 as u32, &wide)];
    all.extend(it.rich.iter().map(|(f, b)| (*f, &b[..])));
    put_all(hwnd, &all)
}

/// A square preview (center crop) of a 24/32-bit DIB, and the image's size.
fn thumbnail(dib: &[u8], side: u32) -> Option<(Vec<u8>, u32, u32)> {
    let u32_at = |o: usize| dib.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let header = u32_at(0)? as usize;
    let w = u32_at(4)? as i32;
    let h = u32_at(8)? as i32;
    let bpp = u16::from_le_bytes([*dib.get(14)?, *dib.get(15)?]) as usize;
    let comp = u32_at(16)?;
    let colors = u32_at(32)? as usize;
    if w <= 0 || h == 0 || !(bpp == 24 || bpp == 32) || !(comp == 0 || comp == 3) {
        return None;
    }
    let mut off = header + colors * 4;
    if comp == 3 && header == 40 {
        off += 12; // the three color masks follow a plain header
    }
    let (w, hh) = (w as usize, h.unsigned_abs() as usize);
    let stride = (w * bpp / 8 + 3) & !3;
    if dib.len() < off + stride * hh {
        return None;
    }
    let s = w.min(hh);
    let (x0, y0) = ((w - s) / 2, (hh - s) / 2);
    let side = side as usize;
    let mut out = vec![0u8; side * side * 4];
    for ty in 0..side {
        let sy = y0 + ty * s / side;
        let row = if h > 0 { hh - 1 - sy } else { sy }; // h > 0: stored bottom-up
        for tx in 0..side {
            let p = off + row * stride + (x0 + tx * s / side) * bpp / 8;
            let o = (ty * side + tx) * 4;
            out[o..o + 4].copy_from_slice(&[dib[p + 2], dib[p + 1], dib[p], 255]);
        }
    }
    Some((out, w as u32, hh as u32))
}

/// The whole picture of a clipboard DIB as top-down straight RGBA: (w, h, pixels). Reads the
/// same 24 / 32-bit kinds as `thumbnail`; a 32-bit one whose alpha is all 0 counts as opaque
/// (most apps leave it unset).
pub fn dib_rgba(dib: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let u32_at = |o: usize| dib.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let header = u32_at(0)? as usize;
    let w = u32_at(4)? as i32;
    let h = u32_at(8)? as i32;
    let bpp = u16::from_le_bytes([*dib.get(14)?, *dib.get(15)?]) as usize;
    let comp = u32_at(16)?;
    let colors = u32_at(32)? as usize;
    if w <= 0 || h == 0 || !(bpp == 24 || bpp == 32) || !(comp == 0 || comp == 3) {
        return None;
    }
    let mut off = header + colors * 4;
    if comp == 3 && header == 40 {
        off += 12;
    }
    let (w, hh) = (w as usize, h.unsigned_abs() as usize);
    let stride = (w * bpp / 8 + 3) & !3;
    if dib.len() < off + stride * hh {
        return None;
    }
    let mut out = vec![0u8; w * hh * 4];
    let mut any_alpha = false;
    for y in 0..hh {
        let row = if h > 0 { hh - 1 - y } else { y };
        for x in 0..w {
            let p = off + row * stride + x * bpp / 8;
            let a = if bpp == 32 { dib[p + 3] } else { 255 };
            any_alpha |= bpp == 32 && a != 0;
            let o = (y * w + x) * 4;
            out[o..o + 4].copy_from_slice(&[dib[p + 2], dib[p + 1], dib[p], a]);
        }
    }
    if bpp == 32 && !any_alpha {
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }
    }
    Some((w as u32, hh as u32, out))
}

/// Put a kept image back on the clipboard.
pub fn write_dib(hwnd: HWND, dib: &[u8]) -> bool {
    put(hwnd, CF_DIB.0 as u32, dib)
}

/// Current clipboard text, unless the source app (e.g. a password manager) asked
/// clipboard monitors to ignore it.
pub fn read_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if excluded() {
            return None;
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err() || !open(hwnd) {
            return None;
        }
        let text = (|| {
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let g = windows::Win32::Foundation::HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while *p.add(len) != 0 && len < 1_000_000 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(g);
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}

fn put(hwnd: HWND, format: u32, bytes: &[u8]) -> bool {
    put_all(hwnd, &[(format, bytes)])
}

/// Replace the clipboard with these formats (all of one thing: a text and its formatting).
fn put_all(hwnd: HWND, all: &[(u32, &[u8])]) -> bool {
    unsafe {
        if !open(hwnd) {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            for (format, bytes) in all {
                let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1)).ok()?;
                let p = GlobalLock(g) as *mut u8;
                if p.is_null() {
                    return None;
                }
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                let _ = GlobalUnlock(g);
                SetClipboardData(*format, Some(HANDLE(g.0))).ok()?;
            }
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

pub fn write_text(hwnd: HWND, s: &str) -> bool {
    let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
    put(hwnd, CF_UNICODETEXT.0 as u32, bytes)
}

/// ... a code or a password: Windows' own history, its cloud and the clipboard watchers (mig's
/// too) are asked to leave it alone.
pub fn write_secret(hwnd: HWND, s: &str) -> bool {
    let wide: Vec<u8> = s.encode_utf16().chain(Some(0)).flat_map(u16::to_le_bytes).collect();
    let no = 0u32.to_le_bytes();
    let [watch, history, cloud] = [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")].map(|n| unsafe { RegisterClipboardFormatW(n) });
    put_all(hwnd, &[(watch, &no), (history, &no), (cloud, &no), (CF_UNICODETEXT.0 as u32, &wide)])
}

/// Put a top-down BGRA image on the clipboard as a DIB.
/// Top-down straight RGBA made crisper (an unsharp mask: each pixel pushed away from the mean of
/// its 3x3 neighbours), as top-down BGRA for `write_image`. Alpha is kept.
pub fn sharpen(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    const AMOUNT: i32 = 16; // tenths: 1.6x the difference from the blur
    let (w, h) = (w as usize, h as usize);
    let mut out = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let o = (y * w + x) * 4;
            for c in 0..3 {
                let mut sum = 0i32;
                for dy in [-1i32, 0, 1] {
                    for dx in [-1i32, 0, 1] {
                        // the edge repeats outward
                        let (sx, sy) = ((x as i32 + dx).clamp(0, w as i32 - 1) as usize, (y as i32 + dy).clamp(0, h as i32 - 1) as usize);
                        sum += rgba[(sy * w + sx) * 4 + c] as i32;
                    }
                }
                let p = rgba[o + c] as i32;
                out[o + 2 - c] = (p + (p * 9 - sum) * AMOUNT / 90).clamp(0, 255) as u8;
            }
            out[o + 3] = rgba[o + 3];
        }
    }
    out
}

pub fn write_image(hwnd: HWND, w: u32, h: u32, bgra: &[u8]) -> bool {
    let mut data = Vec::with_capacity(40 + bgra.len());
    let header: [u32; 10] = [40, w, h, 0, 0, 0, 0, 0, 0, 0]; // filled below
    let _ = header;
    data.extend_from_slice(&40u32.to_le_bytes()); // biSize
    data.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    data.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight > 0: bottom-up
    data.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    data.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    data.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    data.extend_from_slice(&((w * h * 4) as u32).to_le_bytes());
    data.extend_from_slice(&[0u8; 16]); // resolution + colors
    let row = (w * 4) as usize;
    for y in (0..h as usize).rev() {
        data.extend_from_slice(&bgra[y * row..(y + 1) * row]);
    }
    put(hwnd, CF_DIB.0 as u32, &data)
}

#[cfg(test)]
mod tests {
    #[test]
    fn kinds_and_words() {
        let it = |text: &str, files: bool| super::Item { text: text.into(), image: None, pinned: false, rich: Vec::new(), files };
        let kinds = |i: &super::Item| (1..5).filter(|k| i.is_kind(*k)).collect::<Vec<_>>();
        assert_eq!(kinds(&it("https://a.b/c", false)), [2]);
        assert_eq!(kinds(&it("see https://a.b/c", false)), [1]);
        assert_eq!(kinds(&it("C:\\a.txt", true)), [4]);
        assert!(it("Báo cáo quý ba", false).has_words("quy bao"));
        assert!(!it("Báo cáo", false).has_words("quy bao"));
        assert!(it(&"ế".repeat(50_000), false).has_words("e"));
    }

    /// A bottom-up DIB of `w` x 2 pixels, `bpp` 24 or 32, row 0 (top) red, row 1 (bottom) blue.
    fn dib(w: usize, bpp: usize, alpha: u8) -> Vec<u8> {
        let stride = (w * bpp / 8 + 3) & !3;
        let mut d = Vec::new();
        for v in [40u32, w as u32, 2] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&1u16.to_le_bytes());
        d.extend_from_slice(&(bpp as u16).to_le_bytes());
        d.extend_from_slice(&[0; 24]); // compression .. colors used, important
        for bgr in [[255u8, 0, 0], [0, 0, 255]] {
            // stored bottom row first: blue, then red
            let mut row = Vec::new();
            for _ in 0..w {
                row.extend_from_slice(&bgr);
                if bpp == 32 {
                    row.push(alpha);
                }
            }
            row.resize(stride, 0);
            d.extend_from_slice(&row);
        }
        d
    }

    #[test]
    fn dib_rgba_reads_rows_top_down() {
        for (bpp, alpha, want_a) in [(24, 0, 255), (32, 0, 255), (32, 128, 128)] {
            let (w, h, px) = super::dib_rgba(&dib(3, bpp, alpha)).expect("reads");
            assert_eq!((w, h), (3, 2));
            assert_eq!(&px[0..4], &[255, 0, 0, want_a], "top row red, {bpp} bpp");
            assert_eq!(&px[12..16], &[0, 0, 255, want_a], "bottom row blue, {bpp} bpp");
        }
    }
}

#[cfg(test)]
mod live_tests {
    /// Reads what is on the clipboard now and puts it back the way mig does:
    /// cargo test --release clip_round_trip -- --ignored --nocapture
    #[test]
    #[ignore]
    fn clip_round_trip() {
        let h = windows::Win32::Foundation::HWND::default();
        let it = super::read(h).expect("something on the clipboard");
        println!("files {} text {:?} rich {:?}", it.files, it.text.chars().take(40).collect::<String>(), it.rich.iter().map(|r| (r.0, r.1.len())).collect::<Vec<_>>());
        assert!(super::write_item(h, &it));
    }
}

#[cfg(test)]
mod format_tests {
    #[test]
    fn reads_drop_paths() {
        let mut b = Vec::new();
        for v in [20u32, 0, 0, 0, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for p in ["C:/a b/tệp.txt", "D:/x"] {
            for c in p.encode_utf16().chain(Some(0)) {
                b.extend_from_slice(&c.to_le_bytes());
            }
        }
        b.extend_from_slice(&[0, 0]);
        assert_eq!(super::drop_paths(&b), vec!["C:/a b/tệp.txt".to_string(), "D:/x".to_string()]);
    }

    #[test]
    fn html_words() {
        let h = b"Version:0.9\r\n<html><body><!--StartFragment--><b>Bold</b> &amp; <a href=\"x\">link</a><br>two<p>three</p><!--EndFragment--></body></html>";
        assert_eq!(super::html_text(h), "Bold & link\ntwo\nthree");
    }
}

#[cfg(test)]
mod sharpen_tests {
    #[test]
    fn sharpen_keeps_flat_areas_and_lifts_edges() {
        // 3x1: dark, mid, light (RGBA); flat 2x2 gray stays gray
        let flat = [100u8, 100, 100, 255].repeat(4);
        assert_eq!(super::sharpen(2, 2, &flat), flat);
        let px = [[40u8, 40, 40, 255], [120, 120, 120, 255], [200, 200, 200, 200]].concat();
        let out = super::sharpen(3, 1, &px);
        assert!(out[0] < 40 && out[8] > 200, "{out:?}"); // ends pushed apart
        assert_eq!(out[11], 200); // alpha kept
        let bgr = super::sharpen(1, 1, &[10, 20, 30, 255]);
        assert_eq!(bgr, [30, 20, 10, 255]); // BGRA out
    }
}

#[cfg(test)]
mod sharpen_look {
    /// before | after, side by side: SHARPEN_IMG=in.png SHARPEN_OUT=out.png cargo test -- --ignored sharpen_side_by_side
    #[test]
    #[ignore]
    fn sharpen_side_by_side() {
        let (w, h, px) = crate::convert::load_rgba(&std::env::var("SHARPEN_IMG").unwrap()).unwrap();
        let out = super::sharpen(w, h, &px);
        let mut pm = tiny_skia::Pixmap::new(w * 2, h).unwrap();
        for y in 0..h as usize {
            for x in 0..w as usize {
                let s = (y * w as usize + x) * 4;
                let a = (y * 2 * w as usize + x) * 4;
                pm.data_mut()[a..a + 4].copy_from_slice(&[px[s], px[s + 1], px[s + 2], 255]);
                let b = a + w as usize * 4;
                pm.data_mut()[b..b + 4].copy_from_slice(&[out[s + 2], out[s + 1], out[s], 255]);
            }
        }
        pm.save_png(std::env::var("SHARPEN_OUT").unwrap()).unwrap();
    }
}
