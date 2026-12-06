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

/// One entry of the clipboard history: text, or an image (then `text` is empty).
#[derive(Clone)]
pub struct Item {
    pub text: String,
    pub image: Option<Arc<Image>>,
    pub pinned: bool,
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
pub const MAX_ITEMS: usize = 7;
pub const MAX_PINS: usize = 5;
/// images bigger than this are not kept (a 4K screenshot is ~33 MB)
const MAX_DIB: usize = 64 << 20;
/// pinned texts in the registry, joined by this separator
const PINS_KEY: &str = "ClipPins";
const SEP: char = '\u{1E}';

impl Item {
    pub fn text(text: String) -> Self {
        Item { text, image: None, pinned: false }
    }

    pub fn same(&self, other: &Item) -> bool {
        match (&self.image, &other.image) {
            (Some(a), Some(b)) => a.hash == b.hash,
            (None, None) => self.text == other.text,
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
        .map(|s| Item { text: s.to_string(), image: None, pinned: true })
        .collect()
}

pub fn save_pins(items: &[Item]) {
    let s: Vec<&str> = items.iter().filter(|i| i.pinned && i.image.is_none()).map(|i| i.text.as_str()).collect();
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

/// The image on the clipboard, if there is one and no text.
pub fn read_image(hwnd: HWND) -> Option<Image> {
    unsafe {
        if excluded() || IsClipboardFormatAvailable(CF_DIB.0 as u32).is_err() || !open(hwnd) {
            return None;
        }
        let dib = (|| {
            let h = GetClipboardData(CF_DIB.0 as u32).ok()?;
            let g = windows::Win32::Foundation::HGLOBAL(h.0);
            let size = GlobalSize(g);
            if size == 0 || size > MAX_DIB {
                return None;
            }
            let p = GlobalLock(g) as *const u8;
            if p.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(p, size).to_vec();
            let _ = GlobalUnlock(g);
            Some(v)
        })();
        let _ = CloseClipboard();
        let dib = dib?;
        let (thumb, w, h) = thumbnail(&dib, THUMB)?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&dib, &mut hasher);
        Some(Image { hash: std::hash::Hasher::finish(&hasher), dib, thumb, w, h })
    }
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
    unsafe {
        if !open(hwnd) {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(g);
            SetClipboardData(format, Some(HANDLE(g.0))).ok()?;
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

/// Put a top-down BGRA image on the clipboard as a DIB.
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
