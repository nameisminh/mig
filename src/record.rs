//! Screen recorder, all inside mig (no Snipping Tool, no ffmpeg): Windows Graphics Capture for
//! the picture (with the cursor; the island keeps itself out of it), WASAPI for the sound (the
//! computer's own output via loopback, and the microphone, each with its own volume, mixed into
//! one track), and Media Foundation's H.264 + AAC encoders writing an MP4 to Videos\mig.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem};
use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_SDK_VERSION,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, EDataFlow, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator,
    WAVE_FORMAT_PCM, WAVEFORMATEX, eCapture, eConsole, eRender,
};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize};
use windows::Win32::System::WinRT::Direct3D11::{CreateDirect3D11DeviceFromDXGIDevice, IDirect3DDxgiInterfaceAccess};
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::core::{HSTRING, Interface};

use crate::events::{self, Event};
use crate::i18n::tr;
use crate::reg;

/// Frame rate choices.
pub const FPS: [u32; 4] = [15, 24, 30, 60];
pub(crate) const RATE: u32 = 48_000; // audio: 48 kHz, stereo, 16-bit
pub(crate) const HNS: i64 = 10_000_000; // Media Foundation time unit: 100 ns

/// What to record, as set on the settings page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prefs {
    /// pick a region before recording (false: the whole screen)
    pub region: bool,
    /// index into FPS
    pub fps: usize,
    /// the computer's own sound, and its volume 0..1
    pub sys: bool,
    pub sys_vol: f32,
    /// the microphone, and its volume 0..1
    pub mic: bool,
    pub mic_vol: f32,
    /// say so each time this many minutes were recorded (0: never)
    pub warn: u32,
}

pub fn prefs() -> Prefs {
    let vol = |name, d| reg::get_dword(reg::SETTINGS, name).unwrap_or(d).min(100) as f32 / 100.0;
    Prefs {
        region: reg::get_bool("RecRegion", false),
        fps: (reg::get_dword(reg::SETTINGS, "RecFps").unwrap_or(2) as usize).min(FPS.len() - 1),
        sys: reg::get_bool("RecSystem", true),
        sys_vol: vol("RecSystemVol", 100),
        mic: reg::get_bool("RecMic", false),
        mic_vol: vol("RecMicVol", 100),
        warn: reg::get_dword(reg::SETTINGS, "RecWarn").unwrap_or(10),
    }
}

pub fn save(p: &Prefs) {
    reg::set_bool("RecRegion", p.region);
    reg::set_dword(reg::SETTINGS, "RecFps", p.fps as u32);
    reg::set_bool("RecSystem", p.sys);
    reg::set_dword(reg::SETTINGS, "RecSystemVol", (p.sys_vol * 100.0).round() as u32);
    reg::set_bool("RecMic", p.mic);
    reg::set_dword(reg::SETTINGS, "RecWarn", p.warn);
    reg::set_dword(reg::SETTINGS, "RecMicVol", (p.mic_vol * 100.0).round() as u32);
    set_volumes(p);
}

/// Volumes are read live by the recorder, so they can be changed mid-recording.
static SYS_VOL: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0
static MIC_VOL: AtomicU32 = AtomicU32::new(0x3f80_0000);
static SYS_ON: AtomicBool = AtomicBool::new(true);
static MIC_ON: AtomicBool = AtomicBool::new(true);

pub fn set_volumes(p: &Prefs) {
    SYS_VOL.store(p.sys_vol.to_bits(), Ordering::Relaxed);
    MIC_VOL.store(p.mic_vol.to_bits(), Ordering::Relaxed);
    SYS_ON.store(p.sys, Ordering::Relaxed);
    MIC_ON.store(p.mic, Ordering::Relaxed);
}

static STOP: AtomicBool = AtomicBool::new(false);
static SINCE: Mutex<Option<Instant>> = Mutex::new(None);

/// When the running recording started, if one is running.
pub fn since() -> Option<Instant> {
    *SINCE.lock().unwrap()
}

/// When the running recording was paused, while it is.
static PAUSED: Mutex<Option<Instant>> = Mutex::new(None);

pub fn paused() -> bool {
    PAUSED.lock().unwrap().is_some()
}

/// How long the video is by now: the time it was paused does not count.
pub fn elapsed() -> Option<Duration> {
    let start = since()?;
    Some(PAUSED.lock().unwrap().unwrap_or_else(Instant::now).saturating_duration_since(start))
}

/// Pause the running recording, or go on with it.
pub fn toggle_pause() {
    let mut start = SINCE.lock().unwrap();
    let Some(t) = start.as_mut() else { return };
    let mut paused = PAUSED.lock().unwrap();
    match paused.take() {
        Some(p) => *t += p.elapsed(),
        None => *paused = Some(Instant::now()),
    }
}

/// The choices for `Prefs::warn`.
pub const WARN: [u32; 5] = [0, 5, 10, 15, 30];

/// After `mins` of recording, last told at `told`: time to say so again?
pub fn warn_due(mins: u32, told: u32, every: u32) -> bool {
    every > 0 && mins / every > told / every
}

/// Debug: act as if a recording had been running for `mins`, None: as if it ended (nothing is recorded).
pub fn pretend(mins: Option<u64>) {
    *SINCE.lock().unwrap() = mins.and_then(|m| Instant::now().checked_sub(Duration::from_secs(m * 60)));
}

/// The first moment of a recording, when a click on the island is taken as a second click on
/// the button rather than "stop" (stopping then saved nothing and showed "Failed").
pub const GRACE: Duration = Duration::from_millis(1500);

/// Stop the recording. Not in its first GRACE (false then: still recording).
pub fn stop() -> bool {
    if since().is_some_and(|t| t.elapsed() < GRACE) {
        return false;
    }
    stop_from_key();
    true
}

/// Registered hotkeys suppress repeats, so the mouse double-click grace period doesn't apply.
pub fn stop_from_key() {
    STOP.store(true, Ordering::Relaxed);
}

/// Record `monitor` (an HMONITOR), the whole of it or `area` (x, y, w, h in its pixels).
/// Ends with Event::Recorded carrying the saved file, or None if it failed.
pub fn start(monitor: isize, area: Option<(i32, i32, i32, i32)>, p: Prefs) {
    if since().is_some() {
        return;
    }
    STOP.store(false, Ordering::Relaxed);
    set_volumes(&p);
    *PAUSED.lock().unwrap() = None;
    *SINCE.lock().unwrap() = Some(Instant::now());
    let fps = FPS[p.fps.min(FPS.len() - 1)];
    std::thread::spawn(move || {
        let r = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let r = match MFStartup(MF_VERSION, MFSTARTUP_FULL) {
                Ok(()) => {
                    let r = record(HMONITOR(monitor as _), area, fps, p.sys, p.mic);
                    let _ = MFShutdown();
                    r
                }
                Err(e) => Err(e.to_string()),
            };
            CoUninitialize();
            r
        };
        if let Err(e) = &r {
            events::log(&format!("record: {e}"));
        }
        *SINCE.lock().unwrap() = None;
        *PAUSED.lock().unwrap() = None;
        events::emit(Event::Recorded(r.ok()));
    });
}

/// Videos\mig, created if needed.
pub fn folder() -> Option<String> {
    use windows::Win32::UI::Shell::{FOLDERID_Videos, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s?
    };
    let dir = format!("{dir}\\mig");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

pub fn open_folder() {
    if let Some(dir) = folder() {
        crate::controls::open_url(&dir);
    }
}

pub(crate) fn e2s(e: windows::core::Error) -> String {
    e.to_string()
}

/// One audio input (the computer's output via loopback, or the microphone), converted by
/// Windows to 48 kHz stereo 16-bit.
pub(crate) struct Source {
    client: IAudioClient,
    cap: IAudioCaptureClient,
    pub(crate) buf: VecDeque<i16>,
}

impl Source {
    pub(crate) unsafe fn open(flow: EDataFlow) -> windows::core::Result<Source> {
        unsafe {
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let dev = en.GetDefaultAudioEndpoint(flow, eConsole)?;
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None)?;
            let fmt = WAVEFORMATEX {
                wFormatTag: WAVE_FORMAT_PCM as u16,
                nChannels: 2,
                nSamplesPerSec: RATE,
                nAvgBytesPerSec: RATE * 4,
                nBlockAlign: 4,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            if flow == eRender {
                flags |= AUDCLNT_STREAMFLAGS_LOOPBACK;
            }
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, HNS, 0, &fmt, None)?;
            let cap: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Source { client, cap, buf: VecDeque::new() })
        }
    }

    /// Move everything captured so far into `buf`.
    pub(crate) unsafe fn drain(&mut self) {
        unsafe {
            while let Ok(n) = self.cap.GetNextPacketSize() {
                if n == 0 {
                    break;
                }
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                if self.cap.GetBuffer(&mut data, &mut frames, &mut flags, None, None).is_err() {
                    break;
                }
                let n = frames as usize * 2;
                if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                    self.buf.extend(std::iter::repeat_n(0i16, n));
                } else {
                    self.buf.extend(std::slice::from_raw_parts(data as *const i16, n));
                }
                let _ = self.cap.ReleaseBuffer(frames);
            }
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

unsafe fn media_type(major: &windows::core::GUID, sub: &windows::core::GUID) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, major)?;
        t.SetGUID(&MF_MT_SUBTYPE, sub)?;
        Ok(t)
    }
}

unsafe fn video_type(sub: &windows::core::GUID, w: u32, h: u32, fps: u32) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = media_type(&MFMediaType_Video, sub)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
        Ok(t)
    }
}

pub(crate) unsafe fn audio_type(sub: &windows::core::GUID) -> windows::core::Result<IMFMediaType> {
    unsafe {
        let t = media_type(&MFMediaType_Audio, sub)?;
        t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
        t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
        t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
        Ok(t)
    }
}

/// A sample holding `bytes`, at `time` for `dur` (100 ns units).
pub(crate) unsafe fn sample(bytes: &[u8], time: i64, dur: i64) -> windows::core::Result<IMFSample> {
    unsafe {
        let b = MFCreateMemoryBuffer(bytes.len() as u32)?;
        let mut p = std::ptr::null_mut();
        b.Lock(&mut p, None, None)?;
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        b.Unlock()?;
        b.SetCurrentLength(bytes.len() as u32)?;
        let s = MFCreateSample()?;
        s.AddBuffer(&b)?;
        s.SetSampleTime(time)?;
        s.SetSampleDuration(dur)?;
        Ok(s)
    }
}

/// Only remove files reserved by this capture if encoding fails.
pub(crate) struct Output(pub(crate) String);

impl Output {
    pub(crate) fn reserve(dir: &str, prefix: &str, extension: &str) -> Result<Self, String> {
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let stem = format!("{dir}\\{prefix} {:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
        for n in 0..1000 {
            let suffix = if n == 0 { String::new() } else { format!(" ({n})") };
            let path = format!("{stem}{suffix}.{extension}");
            match std::fs::File::create_new(&path) {
                Ok(_) => return Ok(Self(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("no free recording name".into())
    }

    pub(crate) fn keep(mut self) -> String {
        std::mem::take(&mut self.0)
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if !self.0.is_empty() {
            let _ = std::fs::remove_file(&self.0);
        }
    }
}

/// Enough for text to stay sharp: about 0.1 bit per pixel per frame, at least 2 Mbit/s.
pub(crate) fn bitrate(w: u32, h: u32, fps: u32) -> u32 {
    ((w as u64 * h as u64 * fps as u64) / 10).clamp(2_000_000, 40_000_000) as u32
}

pub(crate) unsafe fn screen_writer(path: &str, cw: u32, ch: u32, fps: u32, with_audio: bool) -> Result<(IMFSinkWriter, u32, u32), String> {
    unsafe {
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 2).map_err(e2s)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(e2s)?;
        attrs.SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1).map_err(e2s)?;
        let writer = MFCreateSinkWriterFromURL(&HSTRING::from(path), None, &attrs).map_err(e2s)?;

        let out = video_type(&MFVideoFormat_H264, cw, ch, fps).map_err(e2s)?;
        out.SetUINT32(&MF_MT_AVG_BITRATE, bitrate(cw, ch, fps)).map_err(e2s)?;
        let vs = writer.AddStream(&out).map_err(e2s)?;
        let inp = video_type(&MFVideoFormat_RGB32, cw, ch, fps).map_err(e2s)?;
        inp.SetUINT32(&MF_MT_DEFAULT_STRIDE, cw * 4).map_err(e2s)?;
        writer.SetInputMediaType(vs, &inp, None).map_err(e2s)?;
        let mut aus = 0;
        if with_audio {
            let out = audio_type(&MFAudioFormat_AAC).map_err(e2s)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 24_000).map_err(e2s)?; // 192 kbit/s
            aus = writer.AddStream(&out).map_err(e2s)?;
            let inp = audio_type(&MFAudioFormat_PCM).map_err(e2s)?;
            inp.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4).map_err(e2s)?;
            inp.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * 4).map_err(e2s)?;
            writer.SetInputMediaType(aus, &inp, None).map_err(e2s)?;
        }
        writer.BeginWriting().map_err(e2s)?;
        Ok((writer, vs, aus))
    }
}

unsafe fn record(monitor: HMONITOR, area: Option<(i32, i32, i32, i32)>, fps: u32, want_sys: bool, want_mic: bool) -> Result<String, String> {
    unsafe {
        // Direct3D device for the capture
        let (mut dev, mut ctx): (Option<ID3D11Device>, Option<ID3D11DeviceContext>) = (None, None);
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )
        .map_err(e2s)?;
        let (dev, ctx) = (dev.ok_or("no device")?, ctx.ok_or("no context")?);
        let dxgi: IDXGIDevice = dev.cast().map_err(e2s)?;
        let d3d: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(&dxgi).map_err(e2s)?.cast().map_err(e2s)?;

        // the monitor as a capture item
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(e2s)?;
        let item: GraphicsCaptureItem = interop.CreateForMonitor(monitor).map_err(e2s)?;
        let size = item.Size().map_err(e2s)?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&d3d, DirectXPixelFormat::B8G8R8A8UIntNormalized, 2, size).map_err(e2s)?;
        let session = pool.CreateCaptureSession(&item).map_err(e2s)?;
        let _ = session.SetIsCursorCaptureEnabled(true);
        let _ = session.SetIsBorderRequired(false);
        session.StartCapture().map_err(e2s)?;

        // the part to keep; the encoder wants even sizes
        let (sw, sh) = (size.Width.max(2), size.Height.max(2));
        let (mut cx, mut cy, mut cw, mut ch) = area.unwrap_or((0, 0, sw, sh));
        cx = cx.clamp(0, sw - 2);
        cy = cy.clamp(0, sh - 2);
        cw = cw.clamp(2, sw - cx) & !1;
        ch = ch.clamp(2, sh - cy) & !1;
        let (cw, ch) = (cw as u32, ch as u32);
        let desc = D3D11_TEXTURE2D_DESC {
            Width: cw,
            Height: ch,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut staging: Option<ID3D11Texture2D> = None;
        dev.CreateTexture2D(&desc, None, Some(&mut staging)).map_err(e2s)?;
        let staging = staging.ok_or("no texture")?;
        let row = cw as usize * 4;
        let mut picture = vec![0u8; row * ch as usize];

        // sound sources; one that can't open (no mic) is left out
        let mut sys = if want_sys { Source::open(eRender).map_err(|e| events::log(&format!("record: system sound: {e}"))).ok() } else { None };
        let mut mic = if want_mic { Source::open(eCapture).map_err(|e| events::log(&format!("record: mic: {e}"))).ok() } else { None };
        let with_audio = sys.is_some() || mic.is_some();

        // the file
        let dir = folder().ok_or("no Videos folder")?;
        let path = Output::reserve(&dir, "mig", "mp4")?;
        let (writer, vs, aus) = screen_writer(&path.0, cw, ch, fps, with_audio)?;

        let mut start = Instant::now();
        let mut held: Option<Instant> = None; // paused since
        let frame_hns = HNS / fps as i64;
        let mut next_frame: u64 = 0;
        let mut audio_done: u64 = 0; // stereo frames written
        let mut mixed: Vec<i16> = Vec::new();
        let mut have_picture = false;
        while !STOP.load(Ordering::Relaxed) {
            // the newest screen image, cropped, into `picture`
            let mut latest: Option<Direct3D11CaptureFrame> = None;
            while let Ok(f) = pool.TryGetNextFrame() {
                latest = Some(f);
            }
            if let Some(f) = latest {
                let tex: Option<ID3D11Texture2D> = f.Surface().ok().and_then(|s| s.cast::<IDirect3DDxgiInterfaceAccess>().ok()).and_then(|a| a.GetInterface().ok());
                if let Some(tex) = tex {
                    let bx = D3D11_BOX { left: cx as u32, top: cy as u32, front: 0, right: cx as u32 + cw, bottom: cy as u32 + ch, back: 1 };
                    ctx.CopySubresourceRegion(&staging, 0, 0, 0, 0, &tex, 0, Some(&bx));
                    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
                    if ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut m)).is_ok() {
                        for y in 0..ch as usize {
                            let src = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), row);
                            picture[y * row..(y + 1) * row].copy_from_slice(src);
                        }
                        ctx.Unmap(&staging, 0);
                        have_picture = true;
                    }
                }
                let _ = f.Close();
            }

            // paused: nothing is written and what is heard is dropped; going on, the clock starts
            // from where it stood (the screen is still read above: it only sends what changes)
            if paused() || held.is_some() {
                for s in [sys.as_mut(), mic.as_mut()].into_iter().flatten() {
                    s.drain();
                    s.buf.clear();
                }
                if paused() {
                    held.get_or_insert_with(Instant::now);
                    std::thread::sleep(Duration::from_millis(40));
                    continue;
                }
                start += held.take().map_or(Duration::ZERO, |t| t.elapsed());
            }

            let now = start.elapsed();
            // one picture per frame slot; a slow moment skips slots instead of drifting
            let due = (now.as_nanos() as u64 * fps as u64) / 1_000_000_000;
            if have_picture && due >= next_frame {
                let s = sample(&picture, due as i64 * frame_hns, frame_hns).map_err(e2s)?;
                writer.WriteSample(vs, &s).map_err(e2s)?;
                next_frame = due + 1;
            }

            // sound: mix whatever arrived up to now; a silent loopback sends nothing, so the
            // clock decides how much there should be and gaps are silence
            if with_audio {
                if let Some(s) = sys.as_mut() {
                    s.drain();
                }
                if let Some(s) = mic.as_mut() {
                    s.drain();
                }
                let target = now.as_micros() as u64 * RATE as u64 / 1_000_000;
                if target >= audio_done + RATE as u64 / 50 {
                    let n = (target - audio_done) as usize;
                    mixed.clear();
                    mixed.resize(n * 2, 0);
                    let mut acc = vec![0i32; n * 2];
                    for (src, on, vol) in [(sys.as_mut(), &SYS_ON, &SYS_VOL), (mic.as_mut(), &MIC_ON, &MIC_VOL)] {
                        let Some(src) = src else { continue };
                        // too far behind the clock (a device that started late): drop the oldest
                        let keep = n * 2 + RATE as usize / 5 * 2;
                        if src.buf.len() > keep {
                            let extra = src.buf.len() - keep;
                            src.buf.drain(..extra);
                        }
                        let v = if on.load(Ordering::Relaxed) { f32::from_bits(vol.load(Ordering::Relaxed)) } else { 0.0 };
                        let take = src.buf.len().min(n * 2);
                        for (a, s) in acc.iter_mut().zip(src.buf.drain(..take)) {
                            *a += (s as f32 * v) as i32;
                        }
                    }
                    for (m, a) in mixed.iter_mut().zip(&acc) {
                        *m = (*a).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
                    }
                    let bytes = std::slice::from_raw_parts(mixed.as_ptr() as *const u8, mixed.len() * 2);
                    let t0 = audio_done as i64 * HNS / RATE as i64;
                    let dur = n as i64 * HNS / RATE as i64;
                    let s = sample(bytes, t0, dur).map_err(e2s)?;
                    writer.WriteSample(aus, &s).map_err(e2s)?;
                    audio_done = target;
                }
            }

            // sleep until the next frame slot (at most 10 ms, so sound keeps flowing)
            let next_at = Duration::from_nanos(next_frame * 1_000_000_000 / fps as u64);
            let wait = next_at.saturating_sub(start.elapsed()).min(Duration::from_millis(10));
            std::thread::sleep(wait.max(Duration::from_millis(1)));
        }
        let _ = session.Close();
        let _ = pool.Close();
        drop(sys.take());
        drop(mic.take());
        // a recording stopped before the screen sent its first picture: one picture all the
        // same (a file with no picture can't be saved)
        if next_frame == 0 {
            let s = sample(&picture, 0, frame_hns).map_err(e2s)?;
            writer.WriteSample(vs, &s).map_err(e2s)?;
        }
        writer.Finalize().map_err(e2s)?;
        Ok(path.keep())
    }
}

/// "Recording · 01:23" style text for the island.
pub fn label() -> &'static str {
    if paused() { tr("Paused", "Tạm dừng") } else { tr("Recording", "Đang quay") }
}

#[cfg(test)]
mod capture_tests {
    use super::*;

    #[test]
    fn says_so_every_few_minutes() {
        let told = |every: u32| {
            let mut last = 0;
            (0..=40).filter(|&m| { let due = warn_due(m, last, every); if due { last = m } due }).collect::<Vec<_>>()
        };
        assert_eq!(told(10), [10, 20, 30, 40]);
        assert_eq!(told(15), [15, 30]);
        assert!(told(0).is_empty());
        // asleep or busy past the mark: told late, once
        assert!(warn_due(47, 30, 10) && !warn_due(49, 47, 10));
    }

    #[test]
    fn a_pause_does_not_count() {
        pretend(Some(2));
        toggle_pause();
        let at = elapsed().unwrap();
        std::thread::sleep(Duration::from_millis(60));
        assert!(paused() && elapsed().unwrap() == at);
        toggle_pause();
        assert!(!paused() && elapsed().unwrap() - at < Duration::from_millis(50));
        *SINCE.lock().unwrap() = None;
        toggle_pause(); // nothing is recorded: nothing to pause
        assert!(!paused() && elapsed().is_none());
    }

    #[test]
    fn output_does_not_overwrite_or_leave_failed_captures() {
        let dir = std::env::temp_dir();
        let reserve = || Output::reserve(dir.to_str().unwrap(), "mig-test", "mp4").unwrap();
        let first = reserve();
        std::fs::write(&first.0, b"existing").unwrap();
        let second = reserve();
        assert_ne!(first.0, second.0);
        let path = second.0.clone();
        drop(second);
        assert!(!std::path::Path::new(&path).exists());
        assert_eq!(std::fs::read(&first.0).unwrap(), b"existing");
    }

    #[test]
    #[ignore = "requires Windows Media Foundation encoders"]
    fn synthetic_capture_files() {
        let dir = std::env::temp_dir();
        let dir = dir.to_str().unwrap();
        let video = Output::reserve(dir, "mig-test", "mp4").unwrap();
        let audio = Output::reserve(dir, "mig-test", "m4a").unwrap();
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            MFStartup(MF_VERSION, MFSTARTUP_FULL).unwrap();
            {
                let (screen, vs, aus) = screen_writer(&video.0, 320, 240, 25, true).unwrap();
                let (voice, st) = crate::voice::voice_writer(&audio.0).unwrap();
                for i in 0..25 {
                    let dt = HNS / 25;
                    let frame = sample(&vec![i as u8 * 9; 320 * 240 * 4], i * dt, dt).unwrap();
                    screen.WriteSample(vs, &frame).unwrap();
                    let pcm = vec![10u8; (RATE / 25 * 4) as usize];
                    for (writer, stream) in [(&screen, aus), (&voice, st)] {
                        writer.WriteSample(stream, &sample(&pcm, i * dt, dt).unwrap()).unwrap();
                    }
                }
                screen.Finalize().unwrap();
                voice.Finalize().unwrap();
            }
            MFShutdown().unwrap();
            CoUninitialize();
        }
        for path in [&video.0, &audio.0] {
            let bytes = std::fs::read(path).unwrap();
            for atom in [b"ftyp", b"moov", b"mdat"] {
                assert!(bytes.windows(4).any(|p| p == atom));
            }
        }
    }
}
