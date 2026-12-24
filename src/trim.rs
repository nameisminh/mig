//! Cutting a video shorter on the island: pictures of it for the card (a strip of small ones,
//! and the one at the end being moved), read on a thread, and the cut itself by Windows' own
//! transcoder. The cut goes in a new file; the video is never touched.

use std::path::Path;
use std::sync::{Condvar, Mutex};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::core::{GUID, HSTRING};

use crate::convert::{Com, Picture};
use crate::events::{self, Event};
use crate::i18n::tr;

/// The strip: how many pictures, and the size of each in pixels (drawn at half that).
pub const STRIP: usize = 10;
pub const STRIP_PX: (u32, u32) = (82, 72);
/// The shortest cut, seconds.
pub const LEAST: f32 = 0.5;

/// Can this file be cut (its kind of file is what comes out)?
pub fn can(path: &str) -> bool {
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "mp4" | "m4v" | "mov")
}

/// "1:05.3"
pub fn clock(t: f32) -> String {
    let d = (t.max(0.0) * 10.0).round() as u32;
    format!("{}:{:02}{}{}", d / 600, d / 10 % 60, tr(".", ","), d % 10)
}

/// The ends after moving one of them (`end`: the last one) to `t`: in the video, and at least
/// LEAST apart.
pub fn moved((from, to): (f32, f32), end: bool, t: f32, len: f32) -> (f32, f32) {
    let least = LEAST.min(len);
    if end { (from, t.clamp((from + least).min(len), len)) } else { (t.clamp(0.0, (to - least).max(0.0)), to) }
}

struct Want {
    /// goes up when the card opens or closes: the thread of an older one ends
    job: u32,
    at: Option<f32>,
}
static WANT: Mutex<Want> = Mutex::new(Want { job: 0, at: None });
static BELL: Condvar = Condvar::new();

fn next_job() -> u32 {
    let mut w = WANT.lock().unwrap();
    w.job += 1;
    w.at = None;
    BELL.notify_all();
    w.job
}

/// The card is gone: let go of the file.
pub fn close() {
    next_job();
}

/// The picture at `t` seconds, please (only the newest wish counts).
pub fn want(t: f32) {
    WANT.lock().unwrap().at = Some(t);
    BELL.notify_all();
}

/// Start reading `path`: Event::TrimLen, then Event::TrimFrame for each picture.
pub fn open(path: String) {
    let job = next_job();
    std::thread::spawn(move || {
        let _com = Com::new();
        unsafe {
            if MFStartup(MF_VERSION, MFSTARTUP_FULL).is_ok() {
                if let Err(e) = read(&path, job) {
                    events::log(&format!("trim: {path}: {e}"));
                    events::emit(Event::TrimLen(path, 0.0));
                }
                let _ = MFShutdown();
            }
        }
    });
}

unsafe fn read(path: &str, job: u32) -> Result<(), String> {
    let e = |e: windows::core::Error| e.message().to_string();
    unsafe {
        let (reader, pic) = crate::convert::open_video(path)?;
        let len = u64::try_from(&reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).map_err(e)?).map_err(e)? as f32 / 1e7;
        if len <= 0.0 {
            return Err("no length".into());
        }
        events::emit(Event::TrimLen(path.into(), len));
        let mut strip = 0;
        loop {
            let at = {
                let mut w = WANT.lock().unwrap();
                loop {
                    if w.job != job {
                        return Ok(());
                    }
                    if w.at.is_some() || strip < STRIP {
                        break w.at.take();
                    }
                    w = BELL.wait(w).unwrap();
                }
            };
            let found = match at {
                // exactly there, unless something newer is wanted meanwhile
                Some(t) => frame(&reader, &pic, t.min(len - 0.05), crate::CLIP_PX, || {
                    let w = WANT.lock().unwrap();
                    w.job != job || w.at.is_some()
                }),
                // the strip: the nearest whole picture before is quick, and near enough
                None => frame(&reader, &pic, len * (strip as f32 + 0.5) / STRIP as f32, STRIP_PX, || true),
            };
            let slot = at.is_none().then_some(strip);
            strip += at.is_none() as usize;
            if let Some(px) = found.map_err(e)? {
                events::emit(Event::TrimFrame(path.into(), slot, px));
            }
        }
    }
}

/// The picture at `t`, filling `size`: RGBA. Seeking lands on a whole picture before it, the ones
/// between are read through; `enough` true ends that early (with the picture reached).
unsafe fn frame(reader: &IMFSourceReader, pic: &Picture, t: f32, size: (u32, u32), enough: impl Fn() -> bool) -> windows::core::Result<Option<Vec<u8>>> {
    unsafe {
        let want = (t.max(0.0) as f64 * 1e7) as i64;
        reader.SetCurrentPosition(&GUID::zeroed(), &PROPVARIANT::from(want))?;
        let mut last = None;
        loop {
            let (mut flags, mut at) = (0u32, 0i64);
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0, None, Some(&mut flags), Some(&mut at), Some(&mut sample))?;
            if let Some(s) = sample {
                // (a picture stays on for its own time: the next one begins after `want`)
                let dur = s.GetSampleDuration().unwrap_or(0);
                last = Some(s);
                if at + dur > want || enough() {
                    break;
                }
            }
            if flags & (MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0) as u32 != 0 {
                break;
            }
        }
        let Some(s) = last else { return Ok(None) };
        let mut px = pic.filling(&s, size)?;
        if let Some(px) = &mut px {
            px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        }
        Ok(px)
    }
}

static CUTTING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A cut is being written (mig must not be replaced by an update meanwhile).
pub fn busy() -> bool {
    CUTTING.load(std::sync::atomic::Ordering::Relaxed)
}

/// Write `from`..`to` (seconds) of the video as a new file beside it (Event::Trimmed).
pub fn save(path: String, from: f32, to: f32) {
    std::thread::spawn(move || {
        let _com = Com::new();
        CUTTING.store(true, std::sync::atomic::Ordering::Relaxed);
        let r = cut(&path, from, to);
        CUTTING.store(false, std::sync::atomic::Ordering::Relaxed);
        if let Err(e) = &r {
            events::log(&format!("trim: {path}: {e}"));
        }
        events::emit(Event::Trimmed(r.ok()));
    });
}

/// The size to write a picture too big for the encoder at (its shape kept, even sides).
fn fit(w: u32, h: u32) -> Option<(u32, u32)> {
    let k = (4096.0 / w.max(1) as f32).min(2304.0 / h.max(1) as f32);
    (k < 1.0).then(|| (((w as f32 * k) as u32 & !1).max(2), ((h as f32 * k) as u32 & !1).max(2)))
}

fn cut(path: &str, from: f32, to: f32) -> Result<String, String> {
    use windows::Foundation::TimeSpan;
    use windows::Media::MediaProperties::{MediaEncodingProfile, VideoEncodingQuality};
    use windows::Media::Transcoding::MediaTranscoder;
    use windows::Storage::{CreationCollisionOption, StorageFile, StorageFolder};
    let e = |e: windows::core::Error| e.message().to_string();
    // Windows.Storage wants backslashes
    let path = path.replace('/', "\\");
    let p = Path::new(&path);
    let (dir, stem) = (p.parent().ok_or("no folder")?, p.file_stem().ok_or("no name")?.to_string_lossy());
    let src = StorageFile::GetFileFromPathAsync(&HSTRING::from(&path)).and_then(|o| o.join()).map_err(e)?;
    let folder = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir.to_string_lossy().as_ref())).and_then(|o| o.join()).map_err(e)?;
    let name = format!("{stem} ({}).mp4", tr("cut", "cắt"));
    let dst = folder.CreateFileAsync(&HSTRING::from(name), CreationCollisionOption::GenerateUniqueName).and_then(|o| o.join()).map_err(e)?;
    let out = dst.Path().map_err(e)?.to_string_lossy();
    let span = |t: f32| TimeSpan { duration: (t as f64 * 1e7) as i64 };
    let go = |profile: MediaEncodingProfile| -> Result<(), String> {
        let tc = MediaTranscoder::new().map_err(e)?;
        tc.SetTrimStartTime(span(from)).map_err(e)?;
        tc.SetTrimStopTime(span(to)).map_err(e)?;
        // (copied as it is, a cut could only begin at one of the few whole pictures)
        tc.SetAlwaysReencode(true).map_err(e)?;
        let prep = tc.PrepareFileTranscodeAsync(&src, &dst, &profile).and_then(|o| o.join()).map_err(e)?;
        if !prep.CanTranscode().map_err(e)? {
            return Err(format!("cannot transcode: {:?}", prep.FailureReason().map_err(e)?));
        }
        prep.TranscodeAsync().and_then(|o| o.join()).map_err(e)
    };
    // the way the video is made now; else (a kind Windows only reads) a plain MP4 of its size
    let done = MediaEncodingProfile::CreateFromFileAsync(&src)
        .and_then(|o| o.join())
        .and_then(|p| {
            // Windows writes no picture bigger than 4096 x 2304
            let v = p.Video()?;
            let (w, h) = (v.Width()?, v.Height()?);
            if let Some((w, h)) = fit(w, h) {
                v.SetWidth(w)?;
                v.SetHeight(h)?;
            }
            // (the rate it has is that of the whole video: too little for a lively part of a
            // long, still recording)
            let r = v.FrameRate()?;
            let fps = r.Numerator()?.div_ceil(r.Denominator()?.max(1)).clamp(1, 60);
            v.SetBitrate(v.Bitrate()?.max(crate::record::bitrate(v.Width()?, v.Height()?, fps)))?;
            Ok(p)
        })
        .map_err(e)
        .and_then(&go)
        .or_else(|_| MediaEncodingProfile::CreateMp4(VideoEncodingQuality::Auto).map_err(e).and_then(&go));
    if let Err(err) = done {
        let _ = std::fs::remove_file(&out);
        return Err(err);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ends_stay_in_the_video_and_apart() {
        let r = (2.0, 8.0);
        assert_eq!(moved(r, false, 5.0, 10.0), (5.0, 8.0));
        assert_eq!(moved(r, false, -1.0, 10.0), (0.0, 8.0));
        assert_eq!(moved(r, false, 9.0, 10.0), (7.5, 8.0));
        assert_eq!(moved(r, true, 20.0, 10.0), (2.0, 10.0));
        assert_eq!(moved(r, true, 0.0, 10.0), (2.0, 2.5));
        // shorter than the shortest cut: it stays whole
        assert_eq!(moved((0.0, 0.3), true, 0.1, 0.3), (0.0, 0.3));
        assert_eq!(moved((0.0, 0.3), false, 0.2, 0.3), (0.0, 0.3));
    }

    #[test]
    fn times() {
        assert_eq!(clock(65.34).replace(',', "."), "1:05.3");
        assert_eq!(clock(59.96).replace(',', "."), "1:00.0");
        assert_eq!(clock(-1.0).replace(',', "."), "0:00.0");
        assert!(can(r"C:\a\b.MP4") && !can(r"C:\a\b.mkv") && !can("mp4"));
    }

    #[test]
    fn too_big_a_picture_is_made_smaller() {
        assert_eq!(fit(3840, 2160), None);
        assert_eq!(fit(1080, 1920), None);
        assert_eq!(fit(4500, 3000), Some((3456, 2304)));
        assert_eq!(fit(5120, 1440), Some((4096, 1152)));
    }

    /// TRIM_TEST=<w>x<h>x<fps> (else 1280x720x30): makes a video the way the recorder does, each
    /// picture a little brighter, looks at it here and there, and cuts it.
    #[test]
    #[ignore = "requires Windows Media Foundation encoders"]
    fn cuts_a_video_exactly() {
        use crate::record::{HNS, Output, RATE, sample, screen_writer};
        let size: Vec<u32> = std::env::var("TRIM_TEST").unwrap_or("1280x720x30".into()).split('x').map(|n| n.parse().unwrap()).collect();
        let (w, h, fps, secs) = (size[0], size[1], size[2], 8);
        let _com = Com::new();
        let dir = std::env::temp_dir();
        let made = Output::reserve(dir.to_str().unwrap(), "mig-trim-test", "mp4").unwrap();
        unsafe {
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            {
                let (out, vs, aus) = screen_writer(&made.0, w, h, fps, true).unwrap();
                let n = secs * fps;
                for i in 0..n {
                    let (t, dt) = (i as i64 * HNS / fps as i64, HNS / fps as i64);
                    let grey = (30 + i * 200 / n) as u8;
                    out.WriteSample(vs, &sample(&vec![grey; (w * h * 4) as usize], t, dt).unwrap()).unwrap();
                    out.WriteSample(aus, &sample(&vec![0u8; (RATE / fps * 4) as usize], t, dt).unwrap()).unwrap();
                }
                out.Finalize().unwrap();
            }
            // how bright the middle of the picture at `t` is, as the moment it was made at
            let look = |path: &str, t: f32| {
                let (reader, pic) = crate::convert::open_video(path).unwrap();
                let at = std::time::Instant::now();
                let px = frame(&reader, &pic, t, crate::CLIP_PX, || false).unwrap().unwrap();
                assert_eq!(px.len(), (crate::CLIP_PX.0 * crate::CLIP_PX.1 * 4) as usize);
                let mid = px[px.len() / 2 + crate::CLIP_PX.0 as usize * 2] as f32;
                ((mid - 30.0) / 200.0 * secs as f32, at.elapsed())
            };
            let len = |path: &str| {
                let (reader, _) = crate::convert::open_video(path).unwrap();
                u64::try_from(&reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION).unwrap()).unwrap() as f32 / 1e7
            };
            for t in [0.0, 1.1, 3.7, 5.9, 7.9] {
                let (seen, took) = look(&made.0, t);
                println!("at {t}: looks like {seen:.2}, {took:?}");
                assert!((seen - t).abs() < 0.15);
            }
            let at = std::time::Instant::now();
            let cut = Output(cut(&made.0, 2.3, 5.6).unwrap());
            println!("cut in {:?}: {} s, {} of {} bytes", at.elapsed(), len(&cut.0), std::fs::metadata(&cut.0).unwrap().len(), std::fs::metadata(&made.0).unwrap().len());
            assert!((len(&cut.0) - 3.3).abs() < 0.1);
            let ((first, _), (last, _)) = (look(&cut.0, 0.0), look(&cut.0, 3.25));
            println!("it begins at {first:.2} and ends at {last:.2}");
            assert!((first - 2.3).abs() < 0.15 && (last - 5.55).abs() < 0.15);
            MFShutdown().unwrap();
        }
    }
}
