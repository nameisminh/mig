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
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject,
    GetDC, HALFTONE, ReleaseDC, SRCCOPY, SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;

use crate::events::{self, Event};

/// Read the text inside `area` (screen pixels) on a background thread.
pub fn start(area: RECT) {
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
        events::emit(Event::TextFound(text.ok()));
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
        if !t.trim().is_empty() {
            lines.push(t);
        }
    }
    let text = lines.join("\n");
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
        let ok = fetch_pack();
        GET.store(if ok { 0 } else { 200 }, Ordering::Relaxed);
        if !ok {
            events::log("ocr: the Vietnamese pack could not be fetched");
        }
        events::emit(Event::Redraw);
    });
}

fn fetch_pack() -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let dir = own_dir();
    let zip = dir.with_extension("zip.part");
    let part = dir.with_extension("part");
    let mut last = 0u8;
    let got = crate::net::download(PACK_URL, &zip, &mut |n, total| {
        if total > 0 {
            let p = (n * 100 / total).min(99) as u8;
            if p != last {
                last = p;
                GET.store(p + 1, Ordering::Relaxed);
                events::emit(Event::Redraw);
            }
        }
    });
    if !got {
        let _ = std::fs::remove_file(&zip);
        return false;
    }
    // unpacked beside, then moved into place whole (Windows' own tar reads zip files)
    let _ = std::fs::remove_dir_all(&part);
    if std::fs::create_dir_all(&part).is_err() {
        return false;
    }
    let tar = std::env::var("SystemRoot").map_or_else(|_| "tar.exe".into(), |r| std::path::Path::new(&r).join("System32").join("tar.exe"));
    let ok = std::process::Command::new(tar)
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&part)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&zip);
    if !ok || !part.join("tesseract.exe").is_file() {
        let _ = std::fs::remove_dir_all(&part);
        return false;
    }
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&part, &dir).is_ok() && has_vietnamese()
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
    let file = std::env::temp_dir().join(format!("mig-ocr-{}.pgm", std::process::id()));
    std::fs::write(&file, img).ok()?;
    let out = std::process::Command::new(dir.join("tesseract.exe"))
        .arg(&file)
        .arg("stdout")
        .arg("--tessdata-dir")
        .arg(dir.join("tessdata"))
        .args(["-l", "vie", "--psm", "6"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output();
    let _ = std::fs::remove_file(&file);
    let out = out.ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    Some(lines.join("\n"))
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
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: ow,
                biHeight: -oh,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let out = match CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) => {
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
            Err(_) => None,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}

#[cfg(test)]
mod tests {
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
