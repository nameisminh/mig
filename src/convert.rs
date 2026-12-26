//! Image converter: WEBP, PNG, JPG, BMP, GIF, TIFF, HEIC... to PNG, JPG or WEBP, optionally
//! smaller. Windows' own imaging decodes (it knows the photo's rotation and color profile) and
//! writes PNG / JPG; libwebp writes WEBP (and reads it when Windows lacks the WebP codec).
//! The new file goes next to the original ("photo.webp" -> "photo.png", "photo (2).png" if
//! taken); the original is never touched.
//!
//! Images also go to PDF (every image a page of one file, as JPEG) and to TXT (the text read
//! from each). Video and music go to MP4, MP3 or M4A through Windows' own transcoder.

use std::path::{Path, PathBuf};

use windows::Foundation::PropertyValue;
use windows::Foundation::Collections::{IIterable, IKeyValuePair};
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapEncoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapProperties, BitmapPropertySet,
    BitmapTransform, BitmapTypedValue, ColorManagementMode, ExifOrientationMode,
};
use windows::Storage::Streams::{DataReader, DataWriter, InMemoryRandomAccessStream};
use windows::core::{HSTRING, Interface};

use crate::i18n::tr;

pub const FORMATS: [&str; 7] = ["PNG", "JPG", "WEBP", "PDF", "TXT", "TIFF", "BMP"];
const EXT: [&str; 7] = ["png", "jpg", "webp", "pdf", "txt", "tiff", "bmp"];
pub const PDF: usize = 3;
pub const TXT: usize = 4;
pub const TIFF: usize = 5;
pub const BMP: usize = 6;
/// what video and music go to
pub const MEDIA: [&str; 6] = ["MP4", "MP3", "M4A", "WAV", "FLAC", "GIF"];
pub const GIF: usize = 5;
/// what a PDF goes to: a picture of each page (PNG or JPG), or its text
pub const PDF_TO: [&str; 3] = ["PNG", "JPG", "TXT"];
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
    /// index into QUALITY (JPG / WEBP only); for video and music: high, medium, small too
    pub quality: usize,
    /// index into MEDIA
    pub media: usize,
    /// index into PDF_TO: what a PDF becomes
    pub pdf: usize,
    /// index into FIT: the most an MP4 may weigh
    pub fit: usize,
    /// index into IMG_FIT: the most a JPG or WEBP may weigh (then `quality` is not asked)
    pub img_fit: usize,
}

/// Kilobytes a picture is made to fit in (0: as its quality has it): what most forms take.
pub const IMG_FIT: [usize; 3] = [0, 1000, 200];

/// Megabytes a video is made to fit in (0: as it comes): what Discord takes, what a mail takes.
pub const FIT: [u64; 4] = [0, 10, 25, 50];
/// The sound of a video made to fit, bits a second (the least Windows' AAC encoder makes).
const FIT_SOUND: u32 = 96_000;
const TOO_LONG: &str = "too long to fit";

/// The bits a second left for the picture of a video of `secs` made to fit in `mb` megabytes.
/// None: so little that nothing could be made out.
fn fit_rate(mb: u64, secs: f64) -> Option<u32> {
    // (a part goes to the file's own tables, and the encoder is not exact)
    let all = (mb * 8_000_000) as f64 * 0.94 / secs.max(1.0);
    (all >= (FIT_SOUND + 120_000) as f64).then(|| (all - FIT_SOUND as f64).min(20_000_000.0) as u32)
}

/// The most lines (its shorter side) a picture of so many bits a second looks right with.
fn fit_lines(rate: u32) -> u32 {
    match rate {
        3_500_000.. => 1080,
        1_500_000.. => 720,
        600_000.. => 480,
        300_000.. => 360,
        _ => 240,
    }
}

impl Opts {
    pub fn load() -> Self {
        let g = |k: &str, n: usize, d: u32| (crate::reg::get_dword(crate::reg::SETTINGS, k).unwrap_or(d) as usize).min(n - 1);
        Opts { format: g("ConvFormat", FORMATS.len(), 0), size: g("ConvSize", SIZES, 0), quality: g("ConvQuality", 3, 0), media: g("ConvMedia", MEDIA.len(), 0), pdf: g("ConvPdf", PDF_TO.len(), 0), fit: g("ConvFit", FIT.len(), 0), img_fit: g("ConvImgFit", IMG_FIT.len(), 0) }
    }

    pub fn save(&self) {
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvFormat", self.format as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvSize", self.size as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvQuality", self.quality as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvMedia", self.media as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvPdf", self.pdf as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvFit", self.fit as u32);
        crate::reg::set_dword(crate::reg::SETTINGS, "ConvImgFit", self.img_fit as u32);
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

/// Video or music Windows can transcode (by its extension).
pub fn is_media(path: &str) -> bool {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "mp4" | "m4v" | "mov" | "mkv" | "avi" | "wmv" | "3gp" | "webm" | "mp3" | "m4a" | "wav" | "wma" | "aac" | "flac")
}

/// Convert every file in a background thread; the island hears how it went.
pub fn spawn(paths: Vec<String>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let mut done = Vec::new();
        let mut failed = 0;
        if opts.format == PDF {
            // all the images: pages of one PDF next to the first
            match to_pdf(&paths, opts) {
                Ok(p) => done.push(p),
                Err(e) => {
                    crate::events::log(&format!("convert: pdf: {e}"));
                    failed = paths.len();
                }
            }
            crate::events::emit(crate::events::Event::Converted { done, failed, format: FORMATS[PDF], why: None });
            return;
        }
        for p in &paths {
            match convert(p, opts) {
                Ok(out) => done.push(out),
                Err(e) => {
                    crate::events::log(&format!("convert: {p}: {e}"));
                    failed += 1;
                }
            }
        }
        crate::events::emit(crate::events::Event::Converted { done, failed, format: FORMATS[opts.format], why: None });
    });
}

/// Same for pixels that have no file (an image on the clipboard): saved in Downloads\mig.
pub fn spawn_pixels(w: u32, h: u32, rgba: Vec<u8>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let res = (|| -> Result<String, String> {
            let dir = crate::remote::downloads().ok_or("no Downloads folder")?;
            let bytes = match opts.format {
                TXT => crate::ocr::image_text(w, h, rgba).map_err(|e| e.to_string())?.into_bytes(),
                PDF => {
                    let (w, h, px) = fit(w, h, rgba, opts.size);
                    pdf(&[(w, h, encode(w, h, px, Opts { format: 1, img_fit: 0, ..opts }).map_err(|e| e.to_string())?)])
                }
                _ => {
                    let (w, h, px) = fit(w, h, rgba, opts.size);
                    encode(w, h, px, opts).map_err(|e| e.to_string())?
                }
            };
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
        crate::events::emit(crate::events::Event::Converted { done, failed, format: FORMATS[opts.format], why: None });
    });
}

/// Convert one file; returns the new file's path.
pub fn convert(path: &str, opts: Opts) -> Result<String, String> {
    let src = Path::new(path);
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    // the text is read at full size: smaller would only read worse
    let size = if opts.format == TXT { 0 } else { opts.size };
    let (w, h, px) = decode(&bytes, size).or_else(|e| decode_webp(&bytes, size).ok_or(e))?;
    let out = if opts.format == TXT {
        crate::ocr::image_text(w, h, px).map_err(|e| e.to_string())?.into_bytes()
    } else {
        encode(w, h, px, opts).map_err(|e| e.to_string())?
    };
    let dir = src.parent().ok_or("no folder")?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
    write_unique(dir, &stem, EXT[opts.format], &out)
}

/// Every image a page of one PDF, saved next to the first one ("photo.pdf").
fn to_pdf(paths: &[String], opts: Opts) -> Result<String, String> {
    let mut pages = Vec::new();
    for p in paths {
        let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
        let (w, h, px) = decode(&bytes, opts.size).or_else(|e| decode_webp(&bytes, opts.size).ok_or(e))?;
        pages.push((w, h, encode(w, h, px, Opts { format: 1, img_fit: 0, ..opts }).map_err(|e| e.to_string())?));
    }
    let first = Path::new(paths.first().ok_or("no images")?);
    let dir = first.parent().ok_or("no folder")?;
    let stem = first.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "images".into());
    write_unique(dir, &stem, "pdf", &pdf(&pages))
}

/// A PDF with one page per JPEG (width, height, bytes). Each page is the picture's shape,
/// fitted inside an A4 sheet turned its way (pictures are never cropped or stretched).
fn pdf(pages: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offs: Vec<usize> = Vec::new();
    let mut obj = |out: &mut Vec<u8>, head: String, stream: Option<&[u8]>| {
        offs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj
{head}
", offs.len()).as_bytes());
        if let Some(s) = stream {
            out.extend_from_slice(b"stream
");
            out.extend_from_slice(s);
            out.extend_from_slice(b"
endstream
");
        }
        out.extend_from_slice(b"endobj
");
    };
    let n = pages.len();
    // 1 the catalog, 2 the page list, then for each page: the page, its drawing, its picture
    let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 3 + 3 * i)).collect();
    obj(&mut out, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    obj(&mut out, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")), None);
    for (i, (w, h, jpg)) in pages.iter().enumerate() {
        let (w, h) = (*w as f32, *h as f32);
        let (sw, sh) = if w > h { (842.0, 595.0) } else { (595.0, 842.0) };
        let k = (sw / w).min(sh / h);
        let (pw, ph) = ((w * k).round().max(1.0), (h * k).round().max(1.0));
        let (page, draw, img) = (3 + 3 * i, 4 + 3 * i, 5 + 3 * i);
        obj(
            &mut out,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Resources << /XObject << /Im0 {img} 0 R >> >> /Contents {draw} 0 R >>"),
            None,
        );
        let _ = page;
        let content = format!("q {pw} 0 0 {ph} 0 0 cm /Im0 Do Q");
        obj(&mut out, format!("<< /Length {} >>", content.len()), Some(content.as_bytes()));
        obj(
            &mut out,
            format!(
                "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>",
                w as u32,
                h as u32,
                jpg.len()
            ),
            Some(jpg),
        );
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref
0 {}
0000000000 65535 f 
", offs.len() + 1).as_bytes());
    for o in &offs {
        out.extend_from_slice(format!("{o:010} 00000 n 
").as_bytes());
    }
    out.extend_from_slice(format!("trailer
<< /Size {} /Root 1 0 R >>
startxref
{xref}
%%EOF
", offs.len() + 1).as_bytes());
    out
}

/// A PDF (by its extension).
pub fn is_pdf(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
}

/// Turn every PDF into pictures of its pages or into its text, in a background thread (Windows'
/// own PDF reader draws the pages; the text is read off them). The island hears how it went.
pub fn spawn_pdf(paths: Vec<String>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let mut done = Vec::new();
        let mut failed = 0;
        for p in &paths {
            match from_pdf(p, opts) {
                Ok(out) => done.push(out),
                Err(e) => {
                    crate::events::log(&format!("convert: {p}: {e}"));
                    failed += 1;
                }
            }
        }
        crate::events::emit(crate::events::Event::Converted { done, failed, format: PDF_TO[opts.pdf.min(PDF_TO.len() - 1)], why: None });
    });
}

/// Every page of a PDF drawn as straight RGBA, `width` px wide (the page's own shape).
fn pdf_pages(path: &str, width: u32) -> Result<Vec<(u32, u32, Vec<u8>)>, String> {
    pdf_draw(path, width, None).map(|p| p.1)
}

/// How many pages a PDF has, and all of them drawn, or only one (from 0).
pub fn pdf_draw(path: &str, width: u32, only: Option<u32>) -> Result<(u32, Vec<(u32, u32, Vec<u8>)>), String> {
    use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
    use windows::Storage::StorageFile;
    let e = |e: windows::core::Error| e.message().to_string();
    let path = path.replace('/', "\\");
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_str())).and_then(|o| o.join()).map_err(e)?;
    let doc = PdfDocument::LoadFromFileAsync(&file).and_then(|o| o.join()).map_err(|err| {
        if err.code().0 as u32 == 0x8007_052B { "the PDF has a password".to_string() } else { e(err) }
    })?;
    let n = doc.PageCount().map_err(e)?;
    let mut pages = Vec::new();
    for i in only.map_or(0..n, |i| i.min(n.saturating_sub(1))..n.min(i.saturating_add(1))) {
        let page = doc.GetPage(i).map_err(e)?;
        let opts = PdfPageRenderOptions::new().map_err(e)?;
        opts.SetDestinationWidth(width).map_err(e)?;
        // a white sheet under the page (a PDF page's own background is see-through)
        opts.SetBackgroundColor(windows::UI::Color { A: 255, R: 255, G: 255, B: 255 }).map_err(e)?;
        let stream = InMemoryRandomAccessStream::new().map_err(e)?;
        page.RenderWithOptionsToStreamAsync(&stream, &opts).and_then(|o| o.join()).map_err(e)?;
        let size = stream.Size().map_err(e)? as u32;
        let rd = DataReader::CreateDataReader(&stream.GetInputStreamAt(0).map_err(e)?).map_err(e)?;
        rd.LoadAsync(size).and_then(|o| o.join()).map_err(e)?;
        let mut png = vec![0u8; size as usize];
        rd.ReadBytes(&mut png).map_err(e)?;
        pages.push(decode(&png, 0)?);
    }
    Ok((n, pages))
}

/// One PDF: its text in "name.txt", or a picture per page. One page goes next to the PDF
/// ("name.png"); more go in a folder named after it ("name\Page 1.png"…), which is returned.
fn from_pdf(path: &str, opts: Opts) -> Result<String, String> {
    let src = Path::new(path);
    let dir = src.parent().ok_or("no folder")?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into());
    let to = opts.pdf.min(PDF_TO.len() - 1);
    if to == 2 {
        // the text: each page drawn large enough to read, then read
        let mut text = String::new();
        for (i, (w, h, px)) in pdf_pages(path, 1700)?.into_iter().enumerate() {
            let t = crate::ocr::image_text(w, h, px).map_err(|e| e.to_string())?;
            if i > 0 {
                text.push_str("\r\n\r\n");
            }
            text.push_str(t.trim());
        }
        return write_unique(dir, &stem, "txt", text.as_bytes());
    }
    // pictures: the size choice picks how wide a page is drawn (sharp by default)
    let width = [2000, 1000, 1920, 1280][opts.size.min(SIZES - 1)];
    let pages = pdf_pages(path, width)?;
    let ext = ["png", "jpg"][to];
    let fmt = Opts { format: to, ..opts };
    if pages.len() == 1 {
        let (w, h, px) = pages.into_iter().next().ok_or("no pages")?;
        return write_unique(dir, &stem, ext, &encode(w, h, px, fmt).map_err(|e| e.to_string())?);
    }
    let folder = (1..1000)
        .map(|i| if i == 1 { dir.join(&stem) } else { dir.join(format!("{stem} ({i})")) })
        .find(|p| !p.exists())
        .ok_or("no free name")?;
    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let word = crate::i18n::tr("Page", "Trang");
    for (i, (w, h, px)) in pages.into_iter().enumerate() {
        write_unique(&folder, &format!("{word} {}", i + 1), ext, &encode(w, h, px, fmt).map_err(|e| e.to_string())?)?;
    }
    Ok(folder.to_string_lossy().into_owned())
}

/// Transcode every video / music file in a background thread (Windows' MediaTranscoder, the
/// graphics card's encoder when there is one); the island hears how it went.
pub fn spawn_media(paths: Vec<String>, opts: Opts) {
    std::thread::spawn(move || {
        let _com = Com::new();
        let mut done = Vec::new();
        let (mut failed, mut why) = (0, None);
        for p in &paths {
            match transcode(p, opts) {
                Ok(out) => done.push(out),
                Err(e) => {
                    crate::events::log(&format!("convert: {p}: {e}"));
                    failed += 1;
                    if e == TOO_LONG {
                        why = Some(tr("Too long for that size", "Video quá dài để vừa mức đó"));
                    }
                }
            }
        }
        crate::events::emit(crate::events::Event::Converted { done, failed, format: MEDIA[opts.media.min(MEDIA.len() - 1)], why });
    });
}

fn transcode(path: &str, opts: Opts) -> Result<String, String> {
    if opts.media == GIF {
        return to_gif(path);
    }
    use windows::Media::MediaProperties::{AudioEncodingQuality, MediaEncodingProfile, VideoEncodingQuality};
    use windows::Media::Transcoding::MediaTranscoder;
    use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};
    // Windows.Storage wants backslashes
    let path = &path.replace('/', "\\");
    let e = |e: windows::core::Error| e.message().to_string();
    let src_path = Path::new(path);
    let dir = src_path.parent().ok_or("no folder")?;
    let stem = src_path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "media".into());
    let q = opts.quality.min(2);
    let fmt = opts.media.min(MEDIA.len() - 1);
    let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(path)).and_then(|o| o.join()).map_err(e)?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.to_string_lossy().as_ref())).and_then(|o| o.join()).map_err(e)?;
    let aq = [AudioEncodingQuality::High, AudioEncodingQuality::Medium, AudioEncodingQuality::Low][q];
    let video = if fmt == 0 { src.Properties().and_then(|pr| pr.GetVideoPropertiesAsync()).and_then(|o| o.join()).ok() } else { None };
    // made to fit in so many megabytes: the bits a second its picture may have
    let most = if fmt == 0 { FIT[opts.fit.min(FIT.len() - 1)] } else { 0 };
    let mut rate = match most {
        0 => None,
        mb => {
            let secs = video.as_ref().and_then(|v| v.Duration().ok()).map_or(0.0, |d| d.duration as f64 / 1e7);
            if secs <= 0.0 {
                return Err("no length".into());
            }
            Some(fit_rate(mb, secs).ok_or(TOO_LONG)?)
        }
    };
    let profile = |rate: Option<u32>| Ok::<_, String>(match fmt {
        0 => {
            let p = MediaEncodingProfile::CreateMp4([VideoEncodingQuality::HD1080p, VideoEncodingQuality::HD720p, VideoEncodingQuality::Vga][q]).map_err(e)?;
            if let Some(r) = rate {
                // (never more than it would have had)
                let vp = p.Video().map_err(e)?;
                vp.SetBitrate(r.min(vp.Bitrate().map_err(e)?)).map_err(e)?;
                p.Audio().and_then(|s| s.SetBitrate(FIT_SOUND)).map_err(e)?;
            }
            // keep the video's own shape, only made smaller to fit the quality's height
            if let Some(v) = &video {
                let (w, h) = (v.Width().unwrap_or(0), v.Height().unwrap_or(0));
                if w > 0 && h > 0 {
                    let cap = [1080u32, 720, 480][q].min(rate.map_or(u32::MAX, fit_lines));
                    let short = w.min(h);
                    let k = if short > cap { cap as f32 / short as f32 } else { 1.0 };
                    let even = |x: f32| ((x / 2.0).round() as u32 * 2).max(2);
                    if let Ok(vp) = p.Video() {
                        let _ = vp.SetWidth(even(w as f32 * k));
                        let _ = vp.SetHeight(even(h as f32 * k));
                    }
                }
            }
            p
        }
        1 => MediaEncodingProfile::CreateMp3(aq).map_err(e)?,
        2 => MediaEncodingProfile::CreateM4a(aq).map_err(e)?,
        3 => MediaEncodingProfile::CreateWav(aq).map_err(e)?,
        // FLAC is lossless: the quality only picks the sample rate it keeps
        _ => MediaEncodingProfile::CreateFlac(aq).map_err(e)?,
    });
    let name = format!("{stem}.{}", ["mp4", "mp3", "m4a", "wav", "flac"][fmt]);
    // (an encoder may overshoot the rate asked of it: then again, with that much less)
    for _ in 0..3 {
        let dst = folder.CreateFileAsync(&HSTRING::from(&name), CreationCollisionOption::GenerateUniqueName).and_then(|o| o.join()).map_err(e)?;
        let out = dst.Path().map_err(e)?.to_string_lossy();
        let res = (|| -> Result<(), String> {
            let tc = MediaTranscoder::new().map_err(e)?;
            let prep = tc.PrepareFileTranscodeAsync(&src, &dst, &profile(rate)?).and_then(|o| o.join()).map_err(e)?;
            if !prep.CanTranscode().map_err(e)? {
                return Err(format!("cannot transcode: {:?}", prep.FailureReason().map_err(e)?));
            }
            prep.TranscodeAsync().and_then(|o| o.join()).map_err(e)
        })();
        let size = std::fs::metadata(&out).map_or(0, |m| m.len());
        if res.is_ok() && (most == 0 || size <= most * 1_000_000) {
            return Ok(out);
        }
        let _ = std::fs::remove_file(&out);
        res?;
        rate = rate.map(|r| (r as f64 * 0.92 * (most * 1_000_000) as f64 / size as f64) as u32);
    }
    Err(TOO_LONG.into())
}


/// GIF: 10 frames a second, at most 480 px on the longer side and 20 s (a GIF has 256 colors a
/// frame and grows fast; for a short clip, not a film).
const GIF_FPS: i64 = 10;
const GIF_SIDE: u32 = 480;
const GIF_SECS: i64 = 20;

/// A video's pictures as they come: their size, bytes a row, and whether they run bottom-up.
pub(crate) struct Picture {
    w: u32,
    h: u32,
    row: usize,
    flip: bool,
}

impl Picture {
    /// A picture made smaller, all of it (opaque BGRA). None: less in it than its size says.
    unsafe fn shrunk(&self, sample: &windows::Win32::Media::MediaFoundation::IMFSample, to: (u32, u32), from: (u32, u32, u32, u32)) -> windows::core::Result<Option<Vec<u8>>> {
        unsafe {
            let buf = sample.ConvertToContiguousBuffer()?;
            let mut p: *mut u8 = std::ptr::null_mut();
            let mut len = 0u32;
            buf.Lock(&mut p, None, Some(&mut len))?;
            let out = (!p.is_null() && len as usize >= self.row * self.h as usize).then(|| {
                let (x, y, w, h) = from;
                let y = if self.flip { self.h - y - h } else { y } as usize;
                let src = std::slice::from_raw_parts(p, len as usize);
                shrink_bgra(&src[y * self.row + x as usize * 4..], (w, h, self.row, self.flip), to)
            });
            let _ = buf.Unlock();
            Ok(out)
        }
    }

    /// ... or its middle, as much as fills `to` without stretching.
    pub(crate) unsafe fn filling(&self, sample: &windows::Win32::Media::MediaFoundation::IMFSample, to: (u32, u32)) -> windows::core::Result<Option<Vec<u8>>> {
        let k = (self.w as f32 / to.0 as f32).min(self.h as f32 / to.1 as f32);
        let (w, h) = (((to.0 as f32 * k) as u32).clamp(1, self.w), ((to.1 as f32 * k) as u32).clamp(1, self.h));
        unsafe { self.shrunk(sample, to, ((self.w - w) / 2, (self.h - h) / 2, w, h)) }
    }
}

/// A video to read pictures from (as BGRA), with Media Foundation (started by the caller).
pub(crate) unsafe fn open_video(path: &str) -> Result<(windows::Win32::Media::MediaFoundation::IMFSourceReader, Picture), String> {
    use windows::Win32::Media::MediaFoundation::*;
    let e = |e: windows::core::Error| e.message().to_string();
    unsafe {
        let mut attrs = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(e)?;
        let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path), &attrs).map_err(e)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = MFCreateMediaType().map_err(e)?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(e)?;
        reader.SetCurrentMediaType(stream, None, &t).map_err(|_| tr("no video in it", "không có hình").to_string())?;
        let cur = reader.GetCurrentMediaType(stream).map_err(e)?;
        let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e)?;
        let (w, h) = ((size >> 32) as u32, (size & 0xFFFF_FFFF) as u32);
        if w == 0 || h == 0 {
            return Err("no frame size".to_string());
        }
        // rows may run bottom-up (a negative stride)
        let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or((w * 4) as i32);
        Ok((reader, Picture { w, h, row: stride.unsigned_abs() as usize, flip: stride < 0 }))
    }
}

/// The frames of a video (BGRA, all the same size), read with Media Foundation.
fn video_frames(path: &str) -> Result<(u32, u32, Vec<Vec<u8>>), String> {
    use windows::Win32::Media::MediaFoundation::*;
    let e = |e: windows::core::Error| e.message().to_string();
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(e)?;
        let res = (|| {
            let (reader, pic) = open_video(path)?;
            let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
            let (w, h) = (pic.w, pic.h);
            let k = (GIF_SIDE as f32 / w.max(h) as f32).min(1.0);
            let (ow, oh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
            let step = 10_000_000 / GIF_FPS; // 100 ns units
            let mut next = 0i64;
            let mut frames = Vec::new();
            loop {
                let (mut flags, mut at) = (0u32, 0i64);
                let mut sample: Option<IMFSample> = None;
                reader.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample)).map_err(e)?;
                if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 || at >= GIF_SECS * 10_000_000 {
                    break;
                }
                let Some(sample) = sample.filter(|_| at >= next) else { continue };
                next += step;
                frames.extend(pic.shrunk(&sample, (ow, oh), (0, 0, w, h)).map_err(e)?);
            }
            if frames.is_empty() {
                return Err(tr("no video in it", "không có hình").to_string());
            }
            Ok((ow, oh, frames))
        })();
        let _ = MFShutdown();
        res
    }
}

/// A frame made smaller (each new pixel the average of the ones it covers), opaque.
fn shrink_bgra(src: &[u8], (w, h, row, flip): (u32, u32, usize, bool), (ow, oh): (u32, u32)) -> Vec<u8> {
    let mut out = vec![0u8; (ow * oh * 4) as usize];
    for y in 0..oh {
        let (y0, y1) = (y * h / oh, ((y + 1) * h / oh).max(y * h / oh + 1));
        for x in 0..ow {
            let (x0, x1) = (x * w / ow, ((x + 1) * w / ow).max(x * w / ow + 1));
            let mut sum = [0u32; 3];
            for sy in y0..y1 {
                let sy = if flip { h - 1 - sy } else { sy } as usize;
                for sx in x0..x1 {
                    let s = sy * row + sx as usize * 4;
                    for c in 0..3 {
                        sum[c] += src[s + c] as u32;
                    }
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            let o = ((y * ow + x) * 4) as usize;
            for c in 0..3 {
                out[o + c] = (sum[c] / n) as u8;
            }
            out[o + 3] = 255;
        }
    }
    out
}

/// Frames into an animated GIF that plays on a loop (Windows' own GIF encoder picks the colors).
fn encode_gif(w: u32, h: u32, frames: &[Vec<u8>]) -> windows::core::Result<Vec<u8>> {
    let out = InMemoryRandomAccessStream::new()?;
    let enc = BitmapEncoder::CreateAsync(BitmapEncoder::GifEncoderId()?, &out)?.join()?;
    let set = |props: &BitmapProperties, pairs: Vec<(&str, BitmapTypedValue)>| -> windows::core::Result<()> {
        let ps = BitmapPropertySet::new()?;
        for (k, v) in pairs {
            ps.Insert(&HSTRING::from(k), &v)?;
        }
        let it: IIterable<IKeyValuePair<HSTRING, BitmapTypedValue>> = ps.cast()?;
        props.SetPropertiesAsync(&it)?.join()
    };
    let typed = |v: windows::core::IInspectable, t| BitmapTypedValue::Create(&v, t);
    use windows::Foundation::PropertyType;
    // loop for ever (the NETSCAPE2.0 block: sub-block 1, count 0)
    set(&enc.BitmapContainerProperties()?, vec![
        ("/appext/Application", typed(PropertyValue::CreateUInt8Array(b"NETSCAPE2.0")?, PropertyType::UInt8Array)?),
        ("/appext/Data", typed(PropertyValue::CreateUInt8Array(&[3, 1, 0, 0, 0])?, PropertyType::UInt8Array)?),
    ])?;
    for (i, f) in frames.iter().enumerate() {
        if i > 0 {
            enc.GoToNextFrameAsync()?.join()?;
        }
        enc.SetPixelData(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Ignore, w, h, 96.0, 96.0, f)?;
        // hundredths of a second
        set(&enc.BitmapProperties()?, vec![("/grctlext/Delay", typed(PropertyValue::CreateUInt16((100 / GIF_FPS) as u16)?, PropertyType::UInt16)?)])?;
    }
    enc.FlushAsync()?.join()?;
    let n = out.Size()? as u32;
    let rd = DataReader::CreateDataReader(&out.GetInputStreamAt(0)?)?;
    rd.LoadAsync(n)?.join()?;
    let mut buf = vec![0u8; n as usize];
    rd.ReadBytes(&mut buf)?;
    Ok(buf)
}

fn to_gif(path: &str) -> Result<String, String> {
    let (w, h, frames) = video_frames(path)?;
    let bytes = encode_gif(w, h, &frames).map_err(|e| e.message().to_string())?;
    let p = Path::new(path);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "video".into());
    write_unique(p.parent().ok_or("no folder")?, &stem, "gif", &bytes)
}
/// "stem.ext", or "stem (2).ext"... if that is taken. Never overwrites.
pub(crate) fn write_unique(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<String, String> {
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
    bytes_rgba(&bytes)
}

/// A picture file's bytes (any kind Windows reads, or WEBP) as straight RGBA.
pub fn bytes_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    decode(bytes, 3).or_else(|e| decode_webp(bytes, 3).ok_or(e))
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
pub(crate) fn decode(bytes: &[u8], size: usize) -> Result<(u32, u32, Vec<u8>), String> {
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
pub(crate) fn decode_webp(bytes: &[u8], size: usize) -> Option<(u32, u32, Vec<u8>)> {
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
    (tw, th, shrink(w, h, &px, tw, th))
}

/// The pixels made smaller, each the mean of those it covers.
pub(crate) fn shrink(w: u32, h: u32, px: &[u8], tw: u32, th: u32) -> Vec<u8> {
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
    out
}

/// Encode under so many bytes: a lower quality first, then a smaller picture.
fn encode_under(w: u32, h: u32, px: Vec<u8>, format: usize, most: usize) -> windows::core::Result<Vec<u8>> {
    let mut last = Vec::new();
    for q in [0.92, 0.82, 0.7, 0.58] {
        last = encode_at(w, h, px.clone(), format, q)?;
        if last.len() <= most {
            return Ok(last);
        }
    }
    let mut k = 1.0;
    for _ in 0..8 {
        // (its weight goes a little slower than its area)
        k *= (most as f64 / last.len() as f64).sqrt().min(1.0) * 0.96;
        let (tw, th) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        last = encode_at(tw, th, shrink(w, h, &px, tw, th), format, 0.7)?;
        if last.len() <= most {
            break;
        }
    }
    Ok(last)
}

/// A JPEG of at most so many bytes, smaller than the picture if it has to be.
pub(crate) fn jpg_under(w: u32, h: u32, px: Vec<u8>, most: usize) -> Option<Vec<u8>> {
    encode_under(w, h, px, 1, most).ok().filter(|jpg| jpg.len() <= most)
}

fn encode(w: u32, h: u32, px: Vec<u8>, opts: Opts) -> windows::core::Result<Vec<u8>> {
    match IMG_FIT[opts.img_fit.min(IMG_FIT.len() - 1)] {
        kb if kb > 0 && matches!(opts.format, 1 | 2) => encode_under(w, h, px, opts.format, kb * 1000),
        _ => encode_at(w, h, px, opts.format, QUALITY[opts.quality.min(2)]),
    }
}

fn encode_at(w: u32, h: u32, mut px: Vec<u8>, format: usize, q: f32) -> windows::core::Result<Vec<u8>> {
    match format {
        2 => {
            let mem = webp::Encoder::from_rgba(&px, w, h).encode(q * 100.0);
            Ok(mem.to_vec())
        }
        f => {
            let jpg = f == 1;
            if jpg || f == BMP {
                // JPG (and BMP) have no transparency: lay it on white (not the black it would get)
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
                let id = match f {
                    TIFF => BitmapEncoder::TiffEncoderId()?,
                    BMP => BitmapEncoder::BmpEncoderId()?,
                    _ => BitmapEncoder::PngEncoderId()?,
                };
                BitmapEncoder::CreateAsync(id, &out)?.join()?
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
pub(crate) struct Com(bool);

impl Com {
    pub(crate) fn new() -> Self {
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
    fn gif_frames_play_on_a_loop() {
        let _com = Com::new();
        let (w, h) = (8u32, 6u32);
        let frames: Vec<Vec<u8>> = (0..3u8).map(|i| [i * 100, 50, 200 - i * 60, 255].repeat((w * h) as usize)).collect();
        let bytes = encode_gif(w, h, &frames).unwrap();
        assert_eq!(&bytes[..6], b"GIF89a");
        assert!(bytes.windows(11).any(|b| b == b"NETSCAPE2.0"));
        // one image descriptor (0x2C after a graphic control block) per frame
        assert_eq!(bytes.windows(2).filter(|b| b[0] == 0x00 && b[1] == 0x2C).count(), 3);
        let shrunk = shrink_bgra(&[10, 20, 30, 0, 30, 40, 50, 0], (2, 1, 8, false), (1, 1));
        assert_eq!(shrunk, vec![20, 30, 40, 255]);
    }

    /// By hand: `MIG_GIF_VIDEO=<file.mp4> cargo test video_to_gif -- --ignored` (the GIF goes beside it).
    #[test]
    #[ignore]
    fn video_to_gif() {
        let _com = Com::new();
        let out = to_gif(&std::env::var("MIG_GIF_VIDEO").unwrap()).unwrap();
        println!("{out}: {} bytes", std::fs::metadata(&out).unwrap().len());
    }

    #[test]
    fn a_picture_made_to_fit() {
        let _com = Com::new();
        // noise: nothing is harder to press together
        let (w, h) = (1400u32, 1000u32);
        let mut n = 7u32;
        let px: Vec<u8> = (0..w * h).flat_map(|_| { n = n.wrapping_mul(1664525).wrapping_add(1013904223); let b = n.to_le_bytes(); [b[1], b[2], b[3], 255] }).collect();
        for format in [1, 2] {
            for (i, kb) in IMG_FIT.iter().enumerate().skip(1) {
                let o = Opts { format, size: 0, quality: 0, media: 0, pdf: 0, fit: 0, img_fit: i };
                let out = encode(w, h, px.clone(), o).unwrap();
                let (tw, th, _) = decode(&out, 0).or_else(|e| decode_webp(&out, 0).ok_or(e)).unwrap();
                println!("{} {kb} kB: {} bytes, {tw}x{th}", FORMATS[format], out.len());
                assert!(out.len() <= kb * 1000 && out.len() > kb * 500 && tw <= w);
                assert!((tw as f64 / th as f64 - 1.4).abs() < 0.02);
            }
        }
        // a small one stays as it is, at the best quality
        let o = Opts { format: 1, size: 0, quality: 2, media: 0, pdf: 0, fit: 0, img_fit: 2 };
        let small = encode(64, 48, vec![200; 64 * 48 * 4], o).unwrap();
        assert_eq!(decode(&small, 0).map(|d| (d.0, d.1)).unwrap(), (64, 48));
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
        let png = convert(&src, Opts { format: 0, size: 0, quality: 0, media: 0, pdf: 0, fit: 0, img_fit: 0 }).unwrap();
        assert!(png.ends_with("ảnh thử.png"), "{png}");
        let again = convert(&src, Opts { format: 0, size: 1, quality: 0, media: 0, pdf: 0, fit: 0, img_fit: 0 }).unwrap();
        assert!(again.ends_with("ảnh thử (2).png"), "{again}");
        let jpg = convert(&png, Opts { format: 1, size: 0, quality: 1, media: 0, pdf: 0, fit: 0, img_fit: 0 }).unwrap();
        let back = convert(&jpg, Opts { format: 2, size: 0, quality: 1, media: 0, pdf: 0, fit: 0, img_fit: 0 }).unwrap();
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

/// By hand, on real files: `MIG_CONV_DIR=<folder with a.png and v.mp4> cargo test real_files -- --ignored`.
#[cfg(test)]
mod real {
    use super::*;

    #[test]
    fn what_fits_in_a_message() {
        // a minute in 10 MB: 720 lines; ten minutes: only in 25 MB; two hours: in none
        assert_eq!(fit_rate(10, 60.0).map(fit_lines), Some(480));
        assert_eq!(fit_rate(10, 40.0).map(fit_lines), Some(720));
        assert_eq!(fit_rate(50, 60.0).map(fit_lines), Some(1080));
        assert_eq!(fit_rate(10, 600.0), None);
        assert!(fit_rate(25, 600.0).is_some());
        assert_eq!(fit_rate(50, 7200.0), None);
        // picture and sound together stay under the size
        for mb in &FIT[1..] {
            for secs in [1.0, 30.0, 300.0] {
                if let Some(r) = fit_rate(*mb, secs) {
                    assert!((r + FIT_SOUND) as f64 * secs / 8.0 < (*mb * 1_000_000) as f64);
                }
            }
        }
    }

    /// By hand: `MIG_FIT_VIDEO=<a long.mp4>` (the results go beside it).
    #[test]
    #[ignore]
    fn a_video_made_to_fit() {
        let _com = Com::new();
        let path = std::env::var("MIG_FIT_VIDEO").expect("MIG_FIT_VIDEO");
        for fit in 1..FIT.len() {
            let t = std::time::Instant::now();
            let out = transcode(&path, Opts { format: 0, size: 0, quality: 0, media: 0, pdf: 0, fit, img_fit: 0 });
            println!("{} MB: {out:?} {:?} bytes in {:?}", FIT[fit], out.as_ref().ok().map(|o| std::fs::metadata(o).unwrap().len()), t.elapsed());
        }
    }

    #[test]
    #[ignore]
    fn real_files() {
        let dir = std::env::var("MIG_CONV_DIR").expect("MIG_CONV_DIR");
        let _com = Com::new();
        let png = format!("{dir}/a.png");
        let mp4 = format!("{dir}/v.mp4");
        let o = Opts { format: TXT, size: 0, quality: 2, media: 0, pdf: 0, fit: 0, img_fit: 0 };
        let txt = convert(&png, o).unwrap();
        println!("txt: {txt}: {:?}", std::fs::read_to_string(&txt).unwrap());
        let pdf = to_pdf(&[png.clone(), png.clone()], Opts { format: PDF, ..o }).unwrap();
        println!("pdf: {pdf} {} bytes", std::fs::metadata(&pdf).unwrap().len());
        for m in 0..3 {
            let out = transcode(&mp4, Opts { media: m, ..o }).unwrap();
            println!("{}: {out} {} bytes", MEDIA[m], std::fs::metadata(&out).unwrap().len());
        }
    }
}

/// The new formats, on made-up files: a picture to TIFF and BMP, a two-page PDF to a picture
/// per page and to text, a WAV to FLAC (Windows does every step).
#[cfg(test)]
mod more_formats {
    use super::*;

    #[test]
    fn new_formats() {
        let _com = Com::new();
        let dir = std::env::temp_dir().join(format!("mig-conv-more-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (w, h) = (64u32, 48u32);
        let mut px = vec![255u8; (w * h * 4) as usize];
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            p[0] = (i % 64 * 4) as u8;
            p[1] = 90;
        }
        let png = dir.join("a.png");
        std::fs::write(&png, encode(w, h, px.clone(), Opts { format: 0, size: 0, quality: 0, media: 0, pdf: 0, fit: 0, img_fit: 0 }).unwrap()).unwrap();
        let png = png.to_string_lossy().into_owned();
        let o = Opts { format: TIFF, size: 0, quality: 0, media: 0, pdf: 0, fit: 0, img_fit: 0 };
        for f in [TIFF, BMP] {
            let out = convert(&png, Opts { format: f, ..o }).unwrap();
            assert!(out.ends_with(EXT[f]), "{out}");
            let (ow, oh, _) = decode(&std::fs::read(&out).unwrap(), 0).unwrap();
            assert_eq!((ow, oh), (w, h), "{}", FORMATS[f]);
        }
        // a PDF of two pages (made from the picture), then back to pictures and to text
        let pdf = to_pdf(&[png.clone(), png.clone()], Opts { format: PDF, ..o }).unwrap();
        let folder = from_pdf(&pdf, Opts { pdf: 0, size: 3, ..o }).unwrap();
        let pages: Vec<_> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().path()).collect();
        assert_eq!(pages.len(), 2, "a picture per page in {folder}");
        let (pw, _, _) = decode(&std::fs::read(&pages[0]).unwrap(), 0).unwrap();
        assert_eq!(pw, 1280);
        let txt = from_pdf(&pdf, Opts { pdf: 2, ..o }).unwrap();
        assert!(txt.ends_with(".txt") && std::path::Path::new(&txt).is_file());
        // a second of a tone as WAV, then FLAC
        let rate = 44100u32;
        let samples: Vec<i16> = (0..rate).map(|i| ((i as f32 * 440.0 * std::f32::consts::TAU / rate as f32).sin() * 8000.0) as i16).collect();
        let mut wav = Vec::new();
        let data = samples.len() as u32 * 2;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        for v in [16u32.to_le_bytes(), 0x0001_0001u32.to_le_bytes(), rate.to_le_bytes(), (rate * 2).to_le_bytes(), 0x0010_0002u32.to_le_bytes()] {
            wav.extend_from_slice(&v);
        }
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data.to_le_bytes());
        for s in &samples {
            wav.extend_from_slice(&s.to_le_bytes());
        }
        let wav_path = dir.join("tone.wav");
        std::fs::write(&wav_path, wav).unwrap();
        let flac = transcode(&wav_path.to_string_lossy(), Opts { media: 4, quality: 0, ..o }).unwrap();
        let b = std::fs::read(&flac).unwrap();
        assert_eq!(&b[..4], b"fLaC", "{flac}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
