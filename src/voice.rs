//! Voice notes: the microphone into an .m4a (AAC, the format chat apps take as a voice clip) in
//! Music\mig. When it stops the file is put on the clipboard (paste it into Zalo, Messenger,
//! Discord… to send it) and on the shelf. Same pieces as the screen recorder (record.rs):
//! WASAPI for the mic, Media Foundation's AAC encoder for the file.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::eCapture;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::HSTRING;

use crate::events::{self, Event};
use crate::record::{HNS, RATE, Source, audio_type, e2s, sample};

/// A voice note stops by itself after this long.
pub const MAX_SECS: u64 = 15 * 60;

static STOP: AtomicBool = AtomicBool::new(false);
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);
/// How loud the mic is right now (0..1), for the island's bars.
static LEVEL: AtomicU32 = AtomicU32::new(0);

/// When the running voice note started, if one is running.
pub fn since() -> Option<Instant> {
    *SINCE.lock().unwrap()
}

pub fn level() -> f32 {
    f32::from_bits(LEVEL.load(Ordering::Relaxed))
}

pub fn stop() {
    STOP.store(true, Ordering::Relaxed);
}

/// Start recording; ends with Event::VoiceSaved carrying the file and its length, or None.
pub fn start() {
    if since().is_some() {
        return;
    }
    STOP.store(false, Ordering::Relaxed);
    LEVEL.store(0, Ordering::Relaxed);
    *SINCE.lock().unwrap() = Some(Instant::now());
    std::thread::Builder::new()
        .name("voice".into())
        .spawn(|| {
            let r = unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                let r = match MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                    Ok(()) => {
                        let r = record();
                        let _ = MFShutdown();
                        r
                    }
                    Err(e) => Err(e.to_string()),
                };
                CoUninitialize();
                r
            };
            if let Err(e) = &r {
                events::log(&format!("voice: {e}"));
            }
            *SINCE.lock().unwrap() = None;
            LEVEL.store(0, Ordering::Relaxed);
            events::emit(Event::VoiceSaved(r.ok()));
        })
        .ok();
}

/// Music\mig, created if needed.
pub fn folder() -> Option<String> {
    use windows::Win32::UI::Shell::{FOLDERID_Music, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Music, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s?
    };
    let dir = format!("{dir}\\mig");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// The file and how many seconds it holds.
unsafe fn record() -> Result<(String, u64), String> {
    unsafe {
        let mut mic = Source::open(eCapture).map_err(|e| format!("mic: {e}"))?;
        let dir = folder().ok_or("no Music folder")?;
        let t = windows::Win32::System::SystemInformation::GetLocalTime();
        let path = format!("{dir}\\Voice {:04}-{:02}-{:02} {:02}-{:02}-{:02}.m4a", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_str()), None, None).map_err(e2s)?;
        let out = audio_type(&MFAudioFormat_AAC).map_err(e2s)?;
        out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 16_000).map_err(e2s)?; // 128 kbit/s
        let st = writer.AddStream(&out).map_err(e2s)?;
        let inp = audio_type(&MFAudioFormat_PCM).map_err(e2s)?;
        inp.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(e2s)?;
        inp.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4).map_err(e2s)?;
        writer.SetInputMediaType(st, &inp, None).map_err(e2s)?;
        writer.BeginWriting().map_err(e2s)?;

        let start = Instant::now();
        let mut done: u64 = 0; // stereo frames written
        let mut chunk: Vec<i16> = Vec::new();
        let mut smooth = 0.0f32;
        while !STOP.load(Ordering::Relaxed) && start.elapsed() < Duration::from_secs(MAX_SECS) {
            std::thread::sleep(Duration::from_millis(40));
            mic.drain();
            // the clock decides how much sound there is: a mic that sends nothing is silence
            let target = start.elapsed().as_micros() as u64 * RATE as u64 / 1_000_000;
            if target < done + RATE as u64 / 50 {
                continue;
            }
            let n = (target - done) as usize;
            chunk.clear();
            let take = mic.buf.len().min(n * 2);
            chunk.extend(mic.buf.drain(..take));
            chunk.resize(n * 2, 0);
            // a mic that runs ahead of the clock: drop what is too old
            let keep = RATE as usize / 5 * 2;
            if mic.buf.len() > keep {
                let extra = mic.buf.len() - keep;
                mic.buf.drain(..extra);
            }
            let peak = chunk.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0) as f32 / 32768.0;
            smooth = if peak > smooth { peak } else { smooth * 0.8 + peak * 0.2 };
            LEVEL.store(smooth.sqrt().min(1.0).to_bits(), Ordering::Relaxed);
            let bytes = std::slice::from_raw_parts(chunk.as_ptr() as *const u8, chunk.len() * 2);
            let s = sample(bytes, done as i64 * HNS / RATE as i64, n as i64 * HNS / RATE as i64).map_err(e2s)?;
            writer.WriteSample(st, &s).map_err(e2s)?;
            done = target;
        }
        drop(mic);
        writer.Finalize().map_err(e2s)?;
        Ok((path, done / RATE as u64))
    }
}

#[cfg(test)]
mod tests {
    /// Records the real microphone for 2 s (run by hand: cargo test -- --ignored voice).
    #[test]
    #[ignore]
    fn voice_records_a_file() {
        super::start();
        std::thread::sleep(std::time::Duration::from_secs(2));
        super::stop();
        let t = std::time::Instant::now();
        while super::since().is_some() && t.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let dir = super::folder().unwrap();
        let newest = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with("Voice ")).max_by_key(|e| e.metadata().unwrap().modified().unwrap()).unwrap();
        let len = newest.metadata().unwrap().len();
        println!("{} {len} bytes", newest.path().display());
        assert!(len > 10_000, "too small: {len}");
        let _ = std::fs::remove_file(newest.path());
    }
}
