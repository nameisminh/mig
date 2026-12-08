//! Image converter: WEBP, PNG, JPG, BMP, GIF, TIFF, HEIC... to PNG, JPG or WEBP, optionally
//! smaller. Windows' own imaging decodes (it knows the photo's rotation and color profile) and
//! writes PNG / JPG; libwebp writes WEBP (and reads it when Windows lacks the WebP codec).
//! The new file goes next to the original ("photo.webp" -> "photo.png", "photo (2).png" if
//! taken); the original is never touched.

use std::path::{Path, PathBuf};

use windows::Foundation::PropertyValue;
use windows::Foundation::Collections::{IIterable, IKeyValuePair};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapPropertySet,
    BitmapTransform, BitmapTypedValue, ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::{HSTRING, Interface};

use crate::i18n::tr;

pub const FORMATS: [&str; 3] = ["PNG", "JPG", "WEBP"];
const EXT: [&str; 3] = ["png", "jpg", "webp"];
/// Size choices: original, half, at most 1920 px, at most 1280 px (the longer side).
pub const SIZES: usize = 4;
/// JPG / WEBP quality: high, medium, small file.
const QUALITY: [f32; 3] = [0.92, 0.80, 0.62];

pub fn size_names() -> [&'static str; SIZES] {
    [tr("Original", "Gốc"), "50%", "1920px", "1280px"]
}

pub fn quality_names() -> [&'static str; 3] {
    [tr("High", "Cao"), tr("Medium", "Vừa"), tr("Small", "Nhỏ")]
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Opts {
    /// index into FORMATS
    pub format: usize,
    /// 0..SIZES
    pub size: usize,
    /// index into QUALITY (JPG / WEBP only)
    pub quality: usize,
}

impl Opts {
    pub fn load() -> Self {
        let g = |k: &str, n: usize, d: u32| (crate::reg::get_dword(crate::reg::SETTINGS, k).unwrap_or(d) as usize).min(n - 1);
        Opts { format: g("ConvFormat", FORMATS.len(), 0), size: g("ConvSize", SIZES, 0), quality: g("ConvQuality", 3, 0) }
    }

    pub fn save(&self) {
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvFormat", self.format as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvSize", self.size as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvQuality", self.quality as u32);
    }
}

/// A file this can read (by its extension).
pub fn is_image(path: &str) -> bool {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "tif" | "tiff" | "heic" | "heif" | "avif" | "ico" | "jxr" | "dib"
    )
}

/// Convert every file in a background thread; the island hears how it went.
pub fn spawn(paths: Vec<String>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let mut done = Vec::new();
        let mut failed = 0;
        for p in &paths {
            match convert(p, opts) {
                Ok(out) => done.push(out),
                Err(e) => {
                    crate::events::log(&format!("convert: {p}: {e}"));
                    failed += 1;
                }
            }
        }
        crate::events::emit(crate::events::Event::Converted { done, failed, format: FORMATS[opts.format] });
    });
}

/// Same for pixels that have no file (an image on the clipboard): saved in Downloads\mig.
pub fn spawn_pixels(w: u32, h: u32, rgba: Vec<u8>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let res = (|| -> Result<String, String> {
            let dir = crate::remote::downloads().ok_or("no Downloads folder")?;
            let (w, h, px) = fit(w, h, rgba, opts.size);
            let bytes = encode(w, h, px, opts).map_err(|e| e.to_string())?;
            let stamp = chrono_stamp();
            write_unique(&PathBuf::from(dir), &format!("clipboard {stamp}"), EXT[opts.format], &bytes)
        })();
        let (done, failed) = match res {
            Ok(p) => (vec![p], 0),
            Err(e) => {
                crate::events::log(&format!("convert: clipboard: {e}"));
                (Vec::new(), 1)
            }
        };
        crate::events::emit(crate::events::Event::Converted { done, failed, format: FORMATS[opts.format] });
    });
}

/// Convert one file; returns the new file's path.
pub fn convert(path: &str, opts: Opts) -> Result<String, String> {
    let src = Path::new(path);
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    let (w, h, px) = decode(&bytes, opts.size).or_else(|e| decode_webp(&bytes, opts.size).ok_or(e))?;
    let out = encode(w, h, px, opts).map_err(|e| e.to_string())?;
    let dir = src.parent().ok_or("no folder")?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
    write_unique(dir, &stem, EXT[opts.format], &out)
}

/// "stem.ext", or "stem (2).ext"... if that is taken. Never overwrites.
fn write_unique(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
    for i in 1..1000 {
        let name = if i == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({i}).{ext}") };
        let p = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                use std::io::Write;
                if let Err(e) = f.write_all(bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(&p);
                    return Err(e.to_string());
                }
                return Ok(p.to_string_lossy().into_owned());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("no free name".into())
}

/// A picture file as straight RGBA, at most 1280 px on its longer side (for a background).
pub fn load_rgba(path: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    decode(&bytes, 3).or_else(|e| decode_webp(&bytes, 3).ok_or(e))
}

/// A picture file's size as shown (rotation applied), without decoding its pixels.
pub fn image_size(path: &str) -> Option<(u32, u32)> {
    let bytes = std::fs::read(path).ok()?;
    let r = (|| -> windows::core::Result<(u32, u32)> {
        let stream = InMemoryRandomAccessStream::new()?;
        let wr = DataWriter::CreateDataWriter(&stream)?;
        wr.WriteBytes(&bytes)?;
        wr.StoreAsync()?.join()?;
        wr.DetachStream()?;
        stream.Seek(0)?;
        let dec = BitmapDecoder::CreateAsync(&stream)?.join()?;
        Ok((dec.OrientedPixelWidth()?, dec.OrientedPixelHeight()?))
    })();
    r.ok()
}

/// The output size for a `w` x `h` picture.
fn target(w: u32, h: u32, size: usize) -> (u32, u32) {
    let k = match size {
        1 => 0.5,
        2 => (1920.0 / w.max(h) as f64).min(1.0),
        3 => (1280.0 / w.max(h) as f64).min(1.0),
        _ => 1.0,
    };
    (((w as f64 * k).round() as u32).max(1), ((h as f64 * k).round() as u32).max(1))
}

/// Windows decodes: upright (EXIF), sRGB, straight RGBA, already scaled.
fn decode(bytes: &[u8], size: usize) -> Result<(u32, u32, Vec<u8>), String> {
    let r = (|| -> windows::core::Result<(u32, u32, Vec<u8>)> {
        let stream = InMemoryRandomAccessStream::new()?;
        let wr = DataWriter::CreateDataWriter(&stream)?;
        wr.WriteBytes(bytes)?;
        wr.StoreAsync()?.join()?;
        wr.DetachStream()?;
        stream.Seek(0)?;
        let dec = BitmapDecoder::CreateAsync(&stream)?.join()?;
        let (pw, ph) = (dec.PixelWidth()?, dec.PixelHeight()?);
        let (ow, oh) = (dec.OrientedPixelWidth()?, dec.OrientedPixelHeight()?);
        // one factor for both sides, so it does not matter whether scaling comes before the rotation
        let (tw, _) = target(ow, oh, size);
        let k = tw as f64 / ow as f64;
        let t = BitmapTransform::new()?;
        t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
        let (sw, sh) = (((pw as f64 * k).round() as u32).max(1), ((ph as f64 * k).round() as u32).max(1));
        t.SetScaledWidth(sw)?;
        t.SetScaledHeight(sh)?;
        let data = dec
            .GetPixelDataTransformedAsync(
                BitmapPixelFormat::Rgba8,
                BitmapAlphaMode::Straight,
                &t,
                ExifOrientationMode::RespectExifOrientation,
                ColorManagementMode::ColorManageToSRgb,
            )?
            .join()?;
        let px = data.DetachPixelData()?.to_vec();
        // rotated a quarter turn: the sides swap
        let (w, h) = if (ow, oh) == (pw, ph) || ow == oh { (sw, sh) } else { (sh, sw) };
        Ok((w, h, px))
    })();
    match r {
        Ok((w, h, px)) if px.len() == (w * h * 4) as usize => Ok((w, h, px)),
        Ok(_) => Err("unexpected pixel data".into()),
        Err(e) => Err(e.message().to_string()),
    }
}

/// WEBP without the Windows codec (Windows N, Server...).
fn decode_webp(bytes: &[u8], size: usize) -> Option<(u32, u32, Vec<u8>)> {
    let img = webp::Decoder::new(bytes).decode()?;
    let (w, h) = (img.width(), img.height());
    let px: Vec<u8> = if img.is_alpha() {
        img.to_vec()
    } else {
        img.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect()
    };
    Some(fit(w, h, px, size))
}

/// Scale RGBA pixels down to the chosen size (area average: sharp, no moiré).
fn fit(w: u32, h: u32, px: Vec<u8>, size: usize) -> (u32, u32, Vec<u8>) {
    let (tw, th) = target(w, h, size);
    if (tw, th) == (w, h) || tw > w {
        return (w, h, px);
    }
    let mut out = vec![0u8; (tw * th * 4) as usize];
    let (kx, ky) = (w as f64 / tw as f64, h as f64 / th as f64);
    for y in 0..th {
        let (y0, y1) = ((y as f64 * ky) as u32, (((y + 1) as f64 * ky).ceil() as u32).min(h));
        for x in 0..tw {
            let (x0, x1) = ((x as f64 * kx) as u32, (((x + 1) as f64 * kx).ceil() as u32).min(w));
            let mut acc = [0u64; 4];
            let mut n = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * w + sx) * 4) as usize;
                    let a = px[i + 3] as u64;
                    // weight colors by alpha so transparent pixels don't darken the edges
                    for c in 0..3 {
                        acc[c] += px[i + c] as u64 * a;
                    }
                    acc[3] += a;
                    n += 1;
                }
            }
            let o = ((y * tw + x) * 4) as usize;
            if acc[3] > 0 {
                for c in 0..3 {
                    out[o + c] = (acc[c] / acc[3]) as u8;
                }
            }
            out[o + 3] = (acc[3] / n.max(1)) as u8;
        }
    }
    (tw, th, out)
}

fn encode(w: u32, h: u32, mut px: Vec<u8>, opts: Opts) -> windows::core::Result<Vec<u8>> {
    let q = QUALITY[opts.quality.min(2)];
    match opts.format {
        2 => {
            let mem = webp::Encoder::from_rgba(&px, w, h).encode(q * 100.0);
            Ok(mem.to_vec())
        }
        f => {
            let jpg = f == 1;
            if jpg {
                // JPG has no transparency: lay it on white (not the black it would get)
                for p in px.chunks_exact_mut(4) {
                    let a = p[3] as u32;
                    for c in 0..3 {
                        p[c] = ((p[c] as u32 * a + 255 * (255 - a)) / 255) as u8;
                    }
                    p[3] = 255;
                }
            }
            let out = InMemoryRandomAccessStream::new()?;
            let enc = if jpg {
                let props = BitmapPropertySet::new()?;
                let v = BitmapTypedValue::Create(&PropertyValue::CreateSingle(q)?, windows::Foundation::PropertyType::Single)?;
                props.Insert(&HSTRING::from("ImageQuality"), &v)?;
                let it: IIterable<IKeyValuePair<HSTRING, BitmapTypedValue>> = props.cast()?;
                BitmapEncoder::CreateWithEncodingOptionsAsync(BitmapEncoder::JpegEncoderId()?, &out, &it)?.join()?
            } else {
                BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &out)?.join()?
            };
            enc.SetPixelData(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, w, h, 96.0, 96.0, &px)?;
            enc.FlushAsync()?.join()?;
            let n = out.Size()? as u32;
            let rd = DataReader::CreateDataReader(&out.GetInputStreamAt(0)?)?;
            rd.LoadAsync(n)?.join()?;
            let mut buf = vec![0u8; n as usize];
            rd.ReadBytes(&mut buf)?;
            Ok(buf)
        }
    }
}

/// COM for this thread (Windows imaging), released when dropped.
struct Com(bool);

impl Com {
    fn new() -> Self {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        Com(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
    }
}

/// "2026-12-06 08.15.03" in local time, for clipboard images.
fn chrono_stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(target(4000, 3000, 0), (4000, 3000));
        assert_eq!(target(4000, 3000, 1), (2000, 1500));
        assert_eq!(target(4000, 3000, 2), (1920, 1440));
        assert_eq!(target(3000, 4000, 3), (960, 1280));
        // never upscaled
        assert_eq!(target(800, 600, 2), (800, 600));
    }

    #[test]
    fn half_size_keeps_edges_and_alpha() {
        // 4x2: left half opaque red, right half transparent
        let mut px = Vec::new();
        for _ in 0..2 {
            for x in 0..4 {
                px.extend_from_slice(if x < 2 { &[255, 0, 0, 255] } else { &[0, 0, 0, 0] });
            }
        }
        let (w, h, out) = fit(4, 2, px, 1);
        assert_eq!((w, h), (2, 1));
        assert_eq!(&out[..4], &[255, 0, 0, 255]);
        assert_eq!(out[7], 0);
    }

    /// Real round trip through Windows and libwebp (writes into the temp folder).
    #[test]
    fn webp_to_png_jpg_and_back() {
        let _com = Com::new();
        let dir = std::env::temp_dir().join(format!("mig-conv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // a 64x48 gradient with a transparent corner, as WEBP
        let (w, h) = (64u32, 48u32);
        let mut px = Vec::new();
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&[(x * 4) as u8, (y * 5) as u8, 128, if x < 8 && y < 8 { 0 } else { 255 }]);
            }
        }
        let src = dir.join("ảnh thử.webp");
        std::fs::write(&src, &*webp::Encoder::from_rgba(&px, w, h).encode_lossless()).unwrap();
        let src = src.to_string_lossy().into_owned();
        let png = convert(&src, Opts { format: 0, size: 0, quality: 0 }).unwrap();
        assert!(png.ends_with("ảnh thử.png"), "{png}");
        let again = convert(&src, Opts { format: 0, size: 1, quality: 0 }).unwrap();
        assert!(again.ends_with("ảnh thử (2).png"), "{again}");
        let jpg = convert(&png, Opts { format: 1, size: 0, quality: 1 }).unwrap();
        let back = convert(&jpg, Opts { format: 2, size: 0, quality: 1 }).unwrap();
        // read each result back: right size, PNG kept the transparent corner exactly
        let (pw, ph, p) = decode(&std::fs::read(&png).unwrap(), 0).unwrap();
        assert_eq!((pw, ph), (w, h));
        assert_eq!(p[3], 0);
        assert_eq!(&p[(20 * w as usize + 30) * 4..][..4], &px[(20 * w as usize + 30) * 4..][..4]);
        let (hw, hh, _) = decode(&std::fs::read(&again).unwrap(), 0).unwrap();
        assert_eq!((hw, hh), (32, 24));
        let (jw, jh, j) = decode(&std::fs::read(&jpg).unwrap(), 0).unwrap();
        assert_eq!((jw, jh), (w, h));
        assert!(j[0] > 240 && j[3] == 255, "transparent corner turns white in JPG: {:?}", &j[..4]);
        let (bw, bh, _) = decode_webp(&std::fs::read(&back).unwrap(), 0).unwrap();
        assert_eq!((bw, bh), (w, h));
        assert!(std::fs::read(&src).is_ok(), "original kept");
        let _ = std::fs::remove_dir_all(dir);
    }
}
