//! Copy the text inside a region of the screen: grab the pixels, read them on this PC (nothing
//! goes online) and hand the text back as Event::TextFound. The installer puts Tesseract with its
//! Vietnamese model next to mig.exe (`tesseract\`), which reads Vietnamese with its accents (and
//! English too); without it Windows' own OCR (`Windows.Media.Ocr`) is used, which has no
//! Vietnamese pack, so Vietnamese comes out without its accents.

use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Gdi::{
    CAPTUREBLT, CreateCompatibleDC, DeleteDC, DeleteObject,
    GetDC, HALFTONE, ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;

use crate::events::{self, Event};

/// Read the text inside `area` (screen pixels) on a background thread; `translate`: then
/// translate it (Google, online) and answer with Event::Translated instead.
pub fn start(area: RECT, translate: bool) {
    // in Vietnamese without the pack: fetch it now, for the next time
    if crate::i18n::is_vi() && !has_vietnamese() {
        get_vietnamese();
    }
    std::thread::spawn(move || {
        // let the picker's overlay leave the screen first
        std::thread::sleep(std::time::Duration::from_millis(150));
        let text = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let t = read(area);
            CoUninitialize();
            t
        };
        if let Err(e) = &text {
            events::log(&format!("ocr: {e}"));
        }
        if !translate {
            events::emit(Event::TextFound(text.ok()));
            return;
        }
        events::emit(Event::Translated(match text {
            Err(_) => Err("read"),
            Ok(t) if t.trim().is_empty() => Err("empty"),
            Ok(t) => crate::ask::translate(&t).map(|(o, f, to)| (t, o, f, to)).ok_or("net"),
        }));
    });
}

/// Whether Copy text keeps Vietnamese accents: the bundled Tesseract, or a Vietnamese pack in
/// Windows' OCR (there is none today).
pub fn has_vietnamese() -> bool {
    tesseract_dir().is_some() || windows_vi()
}

fn windows_vi() -> bool {
    Language::CreateLanguage(&HSTRING::from("vi")).and_then(|l| OcrEngine::IsLanguageSupported(&l)).unwrap_or(false)
}

fn engine() -> windows::core::Result<OcrEngine> {
    // Vietnamese reads English too, so it goes first when Windows has it
    if let Ok(vi) = Language::CreateLanguage(&HSTRING::from("vi")) {
        if OcrEngine::IsLanguageSupported(&vi).unwrap_or(false) {
            if let Ok(e) = OcrEngine::TryCreateFromLanguage(&vi) {
                return Ok(e);
            }
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from("en-US"))?))
}

/// The text in `area`, line by line ("" when there is none).
fn read(area: RECT) -> windows::core::Result<String> {
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    // small text reads much better enlarged: twice the size, within OCR's limit
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600) as i32;
    let k = if w * 2 <= max && h * 2 <= max && w * h <= 2_000_000 { 2 } else { 1 };
    let (w, h) = (w.min(max / k), h.min(max / k));
    let px = unsafe { grab(area.left, area.top, w, h, k) }.ok_or_else(|| windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
    recognize(px, w * k, h * k)
}

/// Read the text in a copied picture (top-down straight RGBA) on a background thread; the
/// answer comes as Event::TextFound like a screen area's.
pub fn start_image(w: u32, h: u32, rgba: Vec<u8>) {
    std::thread::spawn(move || {
        let text = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let t = image_text(w, h, rgba);
            CoUninitialize();
            t
        };
        if let Err(e) = &text {
            events::log(&format!("ocr: {e}"));
        }
        events::emit(Event::TextFound(text.ok()));
    });
}

pub fn image_text(w: u32, h: u32, rgba: Vec<u8>) -> windows::core::Result<String> {
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600);
    // small text reads better enlarged (twice, nearest), big pictures are cut to OCR's limit
    let k = if w * 2 <= max && h * 2 <= max && w * h <= 2_000_000 { 2 } else { 1 };
    let (tw, th) = ((w * k).min(max), (h * k).min(max));
    let mut px = vec![0u8; (tw * th * 4) as usize];
    for y in 0..th {
        for x in 0..tw {
            let s = (((y / k) * w + x / k) * 4) as usize;
            let o = ((y * tw + x) * 4) as usize;
            // straight RGBA over white, as BGRA
            let a = rgba[s + 3] as u32;
            for c in 0..3 {
                px[o + 2 - c] = ((rgba[s + c] as u32 * a + 255 * (255 - a)) / 255) as u8;
            }
            px[o + 3] = 255;
        }
    }
    recognize(px, tw as i32, th as i32)
}

/// The text in top-down BGRA pixels: Tesseract when it is bundled, else Windows' OCR.
fn recognize(mut px: Vec<u8>, w: i32, h: i32) -> windows::core::Result<String> {
    clarify(&mut px);
    let k = 1;
    // Debug: env ISLAND_OCR_DUMP=<file.bmp> saves the picture OCR gets
    if let Ok(p) = std::env::var("ISLAND_OCR_DUMP") {
        dump_bmp(&p, &px, w * k, h * k);
    }
    if let Some(dir) = tesseract_dir() {
        match tesseract(&dir, &px, w * k, h * k) {
            Some(t) => return Ok(t),
            None => events::log("ocr: tesseract failed, using Windows OCR"),
        }
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(&px)?;
    let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, w * k, h * k, BitmapAlphaMode::Premultiplied)?;
    let result = engine()?.RecognizeAsync(&bmp)?.join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let t = line.Text()?.to_string_lossy();
        if t.trim().is_empty() {
            continue;
        }
        // the line's box: around its words
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, 0.0f32, 0.0f32);
        for wd in line.Words()? {
            let r = wd.BoundingRect()?;
            (x0, y0) = (x0.min(r.X), y0.min(r.Y));
            (x1, y1) = (x1.max(r.X + r.Width), y1.max(r.Y + r.Height));
        }
        if x1 <= x0 {
            let n = lines.len() as f32;
            (x0, y0, x1, y1) = (0.0, n * 40.0, 1.0, n * 40.0 + 16.0);
        }
        lines.push(Line { text: t, x: x0, y: y0, w: x1 - x0, h: y1 - y0 });
    }
    let text = layout(lines);
    // Vietnamese read by another language's engine comes out with that language's accents
    // ("Tất cả" as "Tåt cå"): plain letters read better than wrong accents
    if crate::i18n::is_vi() && !windows_vi() {
        return Ok(plain_letters(&text));
    }
    Ok(text)
}

/// Where the Vietnamese pack (Tesseract and its model) goes when it is fetched: beside the
/// settings. It is not in the installer (it is most of its size): fetched once, when asked for.
fn own_dir() -> std::path::PathBuf {
    crate::reg::settings_path().with_file_name("tesseract")
}

/// The pack, zipped, kept with a release of its own (not a version of mig: the updater never
/// sees it).
const PACK_URL: &str = "https://github.com/nameisminh/mig/releases/download/ocr-vi/tesseract.zip";

use std::sync::atomic::{AtomicU8, Ordering};
/// 0 nothing, 1..=101 fetching (percent + 1), 200 failed
static GET: AtomicU8 = AtomicU8::new(0);

/// The pack being fetched: how far, percent.
pub fn getting() -> Option<u8> {
    match GET.load(Ordering::Relaxed) {
        p @ 1..=101 => Some(p - 1),
        _ => None,
    }
}

pub fn get_failed() -> bool {
    GET.load(Ordering::Relaxed) == 200
}

/// Fetch the Vietnamese pack (once; again after a failure), on a thread of its own.
pub fn get_vietnamese() {
    if getting().is_some() || has_vietnamese() {
        return;
    }
    GET.store(1, Ordering::Relaxed);
    std::thread::spawn(|| {
        let ok = fetch_zips(&[(PACK_URL, None)], &own_dir(), "tesseract.exe", &mut |p| {
            GET.store(p + 1, Ordering::Relaxed);
            events::emit(Event::Redraw);
        }) && has_vietnamese();
        GET.store(if ok { 0 } else { 200 }, Ordering::Relaxed);
        if !ok {
            events::log("ocr: the Vietnamese pack could not be fetched");
        }
        events::emit(Event::Redraw);
    });
}

/// Fetch these zip files (with their SHA-256, where they are not mig's own) into the folder `dir`,
/// all together or not at all: `has` is in there then. Tells `progress` how far, percent.
pub(crate) fn fetch_zips(packs: &[(&str, Option<&str>)], dir: &std::path::Path, has: &str, progress: &mut dyn FnMut(u8)) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let zip = dir.with_extension("zip.part");
    let part = dir.with_extension("part");
    // unpacked beside, then moved into place whole (Windows' own tar reads zip files)
    let _ = std::fs::remove_dir_all(&part);
    let tar = std::env::var("SystemRoot").map_or_else(|_| "tar.exe".into(), |r| std::path::Path::new(&r).join("System32").join("tar.exe"));
    let mut last = 0u8;
    let ok = std::fs::create_dir_all(&part).is_ok()
        && packs.iter().enumerate().all(|(i, (url, sha256))| {
            crate::net::download(url, &zip, &mut |n, total| {
                if total > 0 {
                    let p = ((i as u64 * 100 + n * 100 / total) / packs.len() as u64).min(99) as u8;
                    if p != last {
                        last = p;
                        progress(p);
                    }
                }
            }) && sha256.is_none_or(|want| std::fs::read(&zip).is_ok_and(|bytes| crate::update::sha256(&bytes).as_deref() == Some(want)))
                && std::process::Command::new(&tar)
                    .arg("-xf")
                    .arg(&zip)
                    .arg("-C")
                    .arg(&part)
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status()
                    .is_ok_and(|s| s.success())
        });
    let _ = std::fs::remove_file(&zip);
    if !ok || !part.join(has).is_file() {
        let _ = std::fs::remove_dir_all(&part);
        return false;
    }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::rename(&part, dir).is_ok()
}

/// The Tesseract to read with (`tesseract\` beside mig.exe as older installers put it, the one
/// fetched beside the settings, or `third_party\tesseract` up from a cargo build), when it is
/// there with its Vietnamese model.
fn tesseract_dir() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let here = exe.parent()?;
    let dev = here.ancestors().nth(2).map(|r| r.join("third_party").join("tesseract"));
    [Some(here.join("tesseract")), Some(own_dir()), dev]
        .into_iter()
        .flatten()
        .find(|d| d.join("tesseract.exe").is_file() && d.join("tessdata").join("vie.traineddata").is_file())
}

/// Read gray top-down BGRA pixels with Tesseract (Vietnamese model, which reads English too).
fn tesseract(dir: &std::path::Path, px: &[u8], w: i32, h: i32) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // a gray PGM: clarify() already made the picture gray, and Tesseract reads PNM as is
    let mut img = format!("P5\n{w} {h}\n255\n").into_bytes();
    img.extend(px.chunks_exact(4).map(|p| p[0]));
    // one file per reading: two at once (a copied picture while the screen is read) must not share it
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let file = std::env::temp_dir().join(format!("mig-ocr-{}-{n}.pgm", std::process::id()));
    std::fs::write(&file, img).ok()?;
    // automatic page layout first (it finds columns); a uniform block when that finds nothing
    let run = |psm: &str| -> Option<String> {
        let out = std::process::Command::new(dir.join("tesseract.exe"))
            .arg(&file)
            .arg("stdout")
            .arg("--tessdata-dir")
            .arg(dir.join("tessdata"))
            // TSV by setting, not the "tsv" config file: the bundled tessdata has no configs folder
            .args(["-l", "vie", "--psm", psm, "-c", "tessedit_create_tsv=1"])
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status.success().then(|| layout(tsv_lines(&String::from_utf8_lossy(&out.stdout))))
    };
    let text = run("3").filter(|t| !t.trim().is_empty()).or_else(|| run("6"));
    let _ = std::fs::remove_file(&file);
    text
}

/// Tesseract's TSV (one row per word: level, page, block, paragraph, line, word, left, top,
/// width, height, confidence, text) as lines with their boxes.
fn tsv_lines(tsv: &str) -> Vec<Line> {
    let mut lines: Vec<((u32, u32, u32), Line)> = Vec::new();
    for row in tsv.lines().skip(1) {
        let f: Vec<&str> = row.split('\t').collect();
        if f.len() < 12 || f[0] != "5" || f[11].trim().is_empty() {
            continue;
        }
        let n = |i: usize| f[i].parse::<f32>().unwrap_or(0.0);
        let key = (n(2) as u32, n(3) as u32, n(4) as u32);
        let (x, y, w, h) = (n(6), n(7), n(8), n(9));
        match lines.last_mut().filter(|(k, _)| *k == key) {
            Some((_, l)) => {
                let (x1, y1) = ((l.x + l.w).max(x + w), (l.y + l.h).max(y + h));
                (l.x, l.y) = (l.x.min(x), l.y.min(y));
                (l.w, l.h) = (x1 - l.x, y1 - l.y);
                l.text.push(' ');
                l.text.push_str(f[11]);
            }
            None => lines.push((key, Line { text: f[11].to_string(), x, y, w, h })),
        }
    }
    lines.into_iter().map(|(_, l)| l).collect()
}

/// Latin letters without their accents (đ stays: no other language has it, so it is read right).
fn plain_letters(s: &str) -> String {
    const FROM: &str = "àáâãäåāăąèéêëēĕėęěìíîïĩīĭįòóôõöøōŏőùúûüũūŭůűųỳýÿçñÀÁÂÃÄÅĀĂĄÈÉÊËĒĔĖĘĚÌÍÎÏĨĪĬĮÒÓÔÕÖØŌŎŐÙÚÛÜŨŪŬŮŰŲỲÝŸÇÑ";
    const TO: &str = "aaaaaaaaaeeeeeeeeeiiiiiiiiooooooooouuuuuuuuuuyyycnAAAAAAAAAEEEEEEEEEIIIIIIIIOOOOOOOOOUUUUUUUUUUYYYCN";
    s.chars()
        .map(|c| FROM.chars().position(|f| f == c).and_then(|i| TO.chars().nth(i)).unwrap_or(c))
        .collect()
}

/// Make text easier for OCR: gray, dark text on a light ground (light text on dark gets turned
/// around), and the contrast stretched so faint text stands out.
fn clarify(px: &mut [u8]) {
    let lum: Vec<u8> = px.chunks_exact(4).map(|p| ((p[2] as u32 * 299 + p[1] as u32 * 587 + p[0] as u32 * 114) / 1000) as u8).collect();
    if lum.is_empty() {
        return;
    }
    let mut sorted = lum.clone();
    sorted.sort_unstable();
    let at = |f: f32| sorted[((sorted.len() - 1) as f32 * f) as usize] as i32;
    // the ground is what most of the area is; text is the rest
    let dark_ground = at(0.5) < 128;
    let (lo, hi) = (at(0.02), at(0.98).max(at(0.02) + 1));
    for (p, &l) in px.chunks_exact_mut(4).zip(&lum) {
        let mut v = ((l as i32 - lo) * 255 / (hi - lo)).clamp(0, 255);
        if dark_ground {
            v = 255 - v;
        }
        p[0] = v as u8;
        p[1] = v as u8;
        p[2] = v as u8;
        p[3] = 255;
    }
}

/// Write top-down BGRA pixels as a .bmp file.
fn dump_bmp(path: &str, px: &[u8], w: i32, h: i32) {
    let mut f = Vec::with_capacity(54 + px.len());
    f.extend_from_slice(b"BM");
    f.extend_from_slice(&(54 + px.len() as u32).to_le_bytes());
    f.extend_from_slice(&[0; 4]);
    f.extend_from_slice(&54u32.to_le_bytes());
    f.extend_from_slice(&40u32.to_le_bytes());
    f.extend_from_slice(&w.to_le_bytes());
    f.extend_from_slice(&(-h).to_le_bytes());
    f.extend_from_slice(&1u16.to_le_bytes());
    f.extend_from_slice(&32u16.to_le_bytes());
    f.extend_from_slice(&[0; 24]);
    f.extend_from_slice(px);
    let _ = std::fs::write(path, f);
}

/// The screen pixels of (x, y, w, h), scaled by k, as top-down BGRA with full alpha.
unsafe fn grab(x: i32, y: i32, w: i32, h: i32, k: i32) -> Option<Vec<u8>> {
    unsafe {
        let (ow, oh) = (w * k, h * k);
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let out = match crate::sys::bitmap(Some(mem), ow, oh) {
            Some((bmp, bits)) => {
                let old = SelectObject(mem, bmp.into());
                SetStretchBltMode(mem, HALFTONE);
                let ok = StretchBlt(mem, 0, 0, ow, oh, Some(screen), x, y, w, h, SRCCOPY | CAPTUREBLT).as_bool();
                let mut px = std::slice::from_raw_parts(bits as *const u8, (ow * oh * 4) as usize).to_vec();
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                ok.then_some(px)
            }
            None => None,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}


// ---------------------------------------------------------------- layout

/// A line of text read off the screen and where it sat (picture px).
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The lines put back together as a reader would copy them: lines of one paragraph joined into
/// one (a word split by a hyphen made whole), a blank line between paragraphs, side-by-side
/// columns one after the other, and the cells of a table row kept on one line, tab-separated.
pub fn layout(lines: Vec<Line>) -> String {
    let lines: Vec<Line> = lines.into_iter().filter(|l| !l.text.trim().is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let mut hs: Vec<f32> = lines.iter().map(|l| l.h).collect();
    hs.sort_by(f32::total_cmp);
    let mh = hs[hs.len() / 2].max(1.0);
    column(lines, mh)
}

/// Two columns side by side: split at the widest clear gap, when the lines either side are not
/// rows of a table (those keep together).
fn column(mut lines: Vec<Line>, mh: f32) -> String {
    lines.sort_by(|a, b| a.y.total_cmp(&b.y));
    if let Some(cut) = gutter(&lines, mh) {
        let (left, right): (Vec<Line>, Vec<Line>) = lines.into_iter().partition(|l| l.x + l.w <= cut);
        return [column(left, mh), column(right, mh)].join("\n\n");
    }
    let rows = rows(lines, mh);
    let left = rows.iter().map(|r| r.x).fold(f32::MAX, f32::min);
    let right = rows.iter().map(|r| r.x + r.w).fold(0.0, f32::max);
    let mut out = String::new();
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            let p = &rows[i - 1];
            let gap = r.y - (p.y + p.h);
            let starts_item = r.text.starts_with(['•', '-', '*', '–', '·']) || list_number(&r.text);
            // the line above ended on purpose (a heading, a paragraph's end) when the next line's
            // first word would have fitted in the room left on it; a table row ends its line too
            let per_char = p.w / p.text.chars().count().max(1) as f32;
            let word = r.text.split_whitespace().next().map_or(0, |w| w.chars().count() + 1) as f32;
            let ended = right - (p.x + p.w) > word * per_char || p.text.contains('\t') || r.text.contains('\t');
            if gap > 0.9 * mh {
                out.push_str("\n\n");
            } else if starts_item || ended || (r.x - left).abs() > 2.0 * mh && !(p.x - left > 2.0 * mh) {
                out.push('\n');
            } else if out.ends_with('-') && out[..out.len() - 1].chars().last().is_some_and(char::is_alphabetic) {
                out.pop(); // "hyphen-" + "ated" -> "hyphenated"
            } else {
                out.push(' ');
            }
        }
        out.push_str(r.text.trim());
    }
    out
}

/// "1." "2)" "a." at the start: an item of a list.
fn list_number(s: &str) -> bool {
    let head: String = s.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    !head.is_empty() && head.len() <= 2 && s[head.len()..].starts_with(['.', ')'])
}

/// Lines at the same height (cells of a row) as one, left to right, tab-separated.
fn rows(lines: Vec<Line>, mh: f32) -> Vec<Line> {
    let mut rows: Vec<Vec<Line>> = Vec::new();
    for l in lines {
        let cy = l.y + l.h / 2.0;
        match rows.last_mut().filter(|r| (r[0].y + r[0].h / 2.0 - cy).abs() < 0.5 * mh) {
            Some(r) => r.push(l),
            None => rows.push(vec![l]),
        }
    }
    rows.into_iter()
        .map(|mut r| {
            r.sort_by(|a, b| a.x.total_cmp(&b.x));
            let x = r[0].x;
            let y = r.iter().map(|l| l.y).fold(f32::MAX, f32::min);
            let w = r.iter().map(|l| l.x + l.w).fold(0.0, f32::max) - x;
            let h = r.iter().map(|l| l.y + l.h).fold(0.0, f32::max) - y;
            let text = r.iter().map(|l| l.text.trim()).collect::<Vec<_>>().join("\t");
            Line { text, x, y, w, h }
        })
        .collect()
}

/// Where a clear gap (wider than two letters' height) runs top to bottom between two columns
/// of at least two lines each, unless most lines have a partner at the same height across it
/// (a table).
fn gutter(lines: &[Line], mh: f32) -> Option<f32> {
    let mut spans: Vec<(f32, f32)> = lines.iter().map(|l| (l.x, l.x + l.w)).collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut end = spans[0].1;
    let mut best: Option<(f32, f32)> = None;
    for &(s, e) in &spans[1..] {
        if s - end > 2.0 * mh && best.is_none_or(|b| s - end > b.1) {
            best = Some(((s + end) / 2.0, s - end));
        }
        end = end.max(e);
    }
    let cut = best?.0;
    let (left, right): (Vec<&Line>, Vec<&Line>) = lines.iter().partition(|l| l.x + l.w <= cut);
    if left.len() < 2 || right.len() < 2 {
        return None;
    }
    let paired = left.iter().filter(|l| right.iter().any(|r| ((l.y + l.h / 2.0) - (r.y + r.h / 2.0)).abs() < 0.5 * mh)).count();
    (paired * 2 < left.len()).then_some(cut)
}

#[cfg(test)]
mod tests {
    use super::{Line, layout, tsv_lines};

    #[test]
    fn reads_a_qr_code_from_pixels() {
        let qr = qrcodegen::QrCode::encode_text("https://ming-dev.id.vn/", qrcodegen::QrCodeEcc::Medium).unwrap();
        // 4 pixels a module, a quiet zone of 4 modules, white elsewhere (BGRA)
        let side = (qr.size() + 8) * 4;
        let mut px = vec![255u8; (side * side * 4) as usize];
        for y in 0..side {
            for x in 0..side {
                if qr.get_module(x / 4 - 4, y / 4 - 4) {
                    let i = ((y * side + x) * 4) as usize;
                    px[i..i + 3].fill(0);
                }
            }
        }
        assert_eq!(super::scan_qr(side as u32, side as u32, &px).as_deref(), Some("https://ming-dev.id.vn/"));
        assert_eq!(super::scan_qr(64, 64, &vec![255u8; 64 * 64 * 4]), None);
    }

    fn l(text: &str, x: f32, y: f32, w: f32) -> Line {
        Line { text: text.into(), x, y, w, h: 20.0 }
    }

    #[test]
    fn layout_joins_paragraphs_and_keeps_lists_columns_and_tables() {
        // a wrapped paragraph (with a word split by a hyphen), a gap, a short heading-like line
        let p = layout(vec![
            l("Meet at Braga Street at 9 AM and bring", 0.0, 0.0, 400.0),
            l("cash for the coffee stalls, it is a hy-", 0.0, 26.0, 400.0),
            l("phenated word.", 0.0, 52.0, 140.0),
            l("Next paragraph", 0.0, 110.0, 160.0),
        ]);
        assert_eq!(p, "Meet at Braga Street at 9 AM and bring cash for the coffee stalls, it is a hyphenated word.\n\nNext paragraph");
        // ragged right (a chat, a web page): a line a few letters short still runs on, but a short
        // one whose next word would have fitted on it ends there
        let ragged = layout(vec![
            l("Tomorrow we go to the market", 0.0, 0.0, 280.0),
            l("together early", 0.0, 26.0, 140.0),
            l("in the morning", 0.0, 52.0, 300.0 - 160.0),
            l("Ok", 0.0, 78.0, 20.0),
            l("see you", 0.0, 104.0, 70.0),
        ]);
        assert_eq!(ragged, "Tomorrow we go to the market together early\nin the morning\nOk\nsee you");
        // a list stays one item a line
        assert_eq!(layout(vec![l("Buy:", 0.0, 0.0, 300.0), l("- milk and bread", 0.0, 26.0, 300.0), l("2. eggs", 0.0, 52.0, 300.0)]), "Buy:\n- milk and bread\n2. eggs");
        // two columns: the left one whole, then the right one
        let cols = layout(vec![
            l("left one", 0.0, 0.0, 200.0),
            l("right one", 300.0, 13.0, 200.0),
            l("left two", 0.0, 26.0, 200.0),
            l("right two", 300.0, 39.0, 200.0),
            l("left three", 0.0, 52.0, 200.0),
        ]);
        assert_eq!(cols, "left one left two left three\n\nright one right two");
        // a table: its rows keep their cells, tab-separated
        let table = layout(vec![l("Name", 0.0, 0.0, 60.0), l("Price", 300.0, 0.0, 60.0), l("Tea", 0.0, 26.0, 40.0), l("20k", 300.0, 26.0, 40.0)]);
        assert_eq!(table, "Name\tPrice\nTea\t20k");
        assert_eq!(layout(vec![]), "");
    }

    #[test]
    fn tesseract_tsv_becomes_lines() {
        let tsv = "level\tpage_num\tblock_num\tpar_num\tline_num\tword_num\tleft\ttop\twidth\theight\tconf\ttext\n\
                   4\t1\t1\t1\t1\t0\t10\t10\t100\t20\t-1\t\n\
                   5\t1\t1\t1\t1\t1\t10\t10\t40\t20\t96\tXin\n\
                   5\t1\t1\t1\t1\t2\t60\t12\t50\t18\t95\tchào\n\
                   5\t1\t1\t1\t2\t1\t10\t40\t40\t20\t95\tbạn\n";
        let lines = tsv_lines(tsv);
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].text.as_str(), lines[0].x, lines[0].w), ("Xin chào", 10.0, 100.0));
        assert_eq!(lines[1].text, "bạn");
    }

    #[test]
    fn plain_letters_drops_wrong_accents() {
        assert_eq!(super::plain_letters("Tåt cå · Video ngån · Mua såm · Đà"), "Tat ca · Video ngan · Mua sam · Đa");
    }
}

#[cfg(test)]
mod picture_tests {
    /// OCR_IMG=<picture> cargo test --release reads_a_picture -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reads_a_picture() {
        let p = std::env::var("OCR_IMG").unwrap();
        let (w, h, px) = crate::convert::load_rgba(&p).unwrap();
        unsafe {
            let _ = super::CoInitializeEx(None, super::COINIT_MULTITHREADED);
        }
        println!("text: {:?}", super::image_text(w, h, px));
    }
}

/// The text of the first QR code in a top-down BGRA picture.
pub fn scan_qr(w: u32, h: u32, bgra: &[u8]) -> Option<String> {
    // a small code on screen reads better enlarged (nearest), like small text for OCR
    let k = if w.max(h) < 300 { 3 } else { 1 };
    let luma = |x: usize, y: usize| {
        let p = &bgra[((y / k) * w as usize + x / k) * 4..];
        ((p[0] as u32 * 29 + p[1] as u32 * 150 + p[2] as u32 * 77) >> 8) as u8
    };
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w as usize * k, h as usize * k, luma);
    img.detect_grids().iter().find_map(|g| g.decode().ok()).map(|(_, text)| text)
}

/// The text in a straight RGBA picture, on any thread (None: it could not be read).
pub fn picture_text(w: u32, h: u32, rgba: Vec<u8>) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let t = image_text(w, h, rgba);
        CoUninitialize();
        t.ok()
    }
}
