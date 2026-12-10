//! The camera mirror: the first webcam's picture, flipped like a mirror, small enough for the
//! island. A background thread reads it (Media Foundation's source reader, turned to RGB32 by
//! its own video processor) only while the Mirror page asks for frames, and lets the camera go
//! a moment after the page is left. While an app uses the virtual camera (vcam.rs) it also runs
//! with the page closed, and hands each frame on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize};

use crate::events::{self, Event};

/// the longest side of a kept frame (larger while the virtual camera is on: apps get 720p)
const MAX_W: u32 = 480;
const MAX_W_VCAM: u32 = 640;

#[derive(Clone)]
pub enum View {
    Starting,
    /// premultiplied RGBA, mirrored
    Live(Arc<(u32, u32, Vec<u8>)>),
    NoCamera,
    /// Windows said no, or the camera is busy (the log says why)
    Failed,
}

struct State {
    view: View,
    /// the Mirror page asked for a frame
    asked: Option<Instant>,
    /// an app uses the virtual camera
    kept: Option<Instant>,
}

static STATE: Mutex<State> = Mutex::new(State { view: View::Starting, asked: None, kept: None });
static RUNNING: AtomicBool = AtomicBool::new(false);

/// The newest frame; asking keeps the camera on (it stops ~1.5 s after the last ask).
pub fn view() -> View {
    let mut s = STATE.lock().unwrap();
    s.asked = Some(Instant::now());
    if !RUNNING.swap(true, Ordering::SeqCst) {
        s.view = View::Starting;
        std::thread::spawn(run);
    }
    s.view.clone()
}

/// The virtual camera is in use: keep the camera on (for ~1.5 s), page open or not.
pub fn keep_on() {
    let mut s = STATE.lock().unwrap();
    s.kept = Some(Instant::now());
    if !RUNNING.swap(true, Ordering::SeqCst) {
        s.view = View::Starting;
        std::thread::spawn(run);
    }
}

fn recent(t: Option<Instant>) -> bool {
    t.is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
}

fn wanted() -> bool {
    let s = STATE.lock().unwrap();
    recent(s.asked) || recent(s.kept)
}

fn set(v: View) {
    let mut s = STATE.lock().unwrap();
    s.view = v;
    // redraw only for the page: a camera kept on for an app alone changes nothing on screen
    if recent(s.asked) {
        events::emit(Event::Redraw);
    }
}

fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        match MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            Ok(()) => {
                if let Err(e) = capture() {
                    events::log(&format!("camera: {e}"));
                    set(View::Failed);
                }
                let _ = MFShutdown();
            }
            Err(e) => {
                events::log(&format!("camera: {}", e.message()));
                set(View::Failed);
            }
        }
        CoUninitialize();
    }
    RUNNING.store(false, Ordering::SeqCst);
}

unsafe fn capture() -> Result<(), String> {
    unsafe {
        let e2s = |e: windows::core::Error| e.message().to_string();
        // the first video capture device
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e2s)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID).map_err(e2s)?;
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut n = 0u32;
        MFEnumDeviceSources(&attrs, &mut list, &mut n).map_err(e2s)?;
        let devices: Vec<Option<IMFActivate>> = (0..n as usize).map(|i| (*list.add(i)).take()).collect();
        if !list.is_null() {
            CoTaskMemFree(Some(list as _));
        }
        // never our own virtual camera: it shows what this reads
        let Some(dev) = devices.into_iter().flatten().find(|d| friendly_name(d).as_deref() != Some(crate::vcam::CAMERA_NAME)) else {
            set(View::NoCamera);
            return Ok(());
        };
        let source: IMFMediaSource = dev.ActivateObject().map_err(e2s)?;
        let mut rattrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut rattrs, 1).map_err(e2s)?;
        let rattrs = rattrs.ok_or("no attributes")?;
        rattrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1).map_err(e2s)?;
        // hand over the newest frame, not a queued one: the mirror follows you without delay
        let _ = rattrs.SetUINT32(&MF_LOW_LATENCY, 1);
        let reader = MFCreateSourceReaderFromMediaSource(&source, &rattrs).map_err(e2s)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = MFCreateMediaType().map_err(e2s)?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).map_err(e2s)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).map_err(e2s)?;
        reader.SetCurrentMediaType(stream, None, &t).map_err(e2s)?;
        let cur = reader.GetCurrentMediaType(stream).map_err(e2s)?;
        let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e2s)?;
        let (w, h) = ((size >> 32) as u32, (size & 0xFFFF_FFFF) as u32);
        if w == 0 || h == 0 {
            return Err("no frame size".into());
        }
        // rows may run bottom-up (a negative stride)
        let stride = cur.GetUINT32(&MF_MT_DEFAULT_STRIDE).map(|s| s as i32).unwrap_or((w * 4) as i32);
        let max_w = if crate::vcam::enabled() { MAX_W_VCAM } else { MAX_W };
        let k = (max_w as f32 / w.max(h) as f32).min(1.0);
        let (ow, oh) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
        // the background behind the person (blurred, or a picture), when chosen
        let mut bg = crate::camera_bg::Bg::new();
        while wanted() {
            let mut flags = 0u32;
            let mut sample: Option<IMFSample> = None;
            reader.ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample)).map_err(e2s)?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("the camera stopped".into());
            }
            let Some(sample) = sample else { continue };
            let buf = sample.ConvertToContiguousBuffer().map_err(e2s)?;
            let mut p: *mut u8 = std::ptr::null_mut();
            let mut len = 0u32;
            buf.Lock(&mut p, None, Some(&mut len)).map_err(e2s)?;
            let row = stride.unsigned_abs() as usize;
            let mut frame = None;
            if !p.is_null() && len as usize >= row * h as usize {
                let src = std::slice::from_raw_parts(p, len as usize);
                let mut out = vec![0u8; (ow * oh * 4) as usize];
                for y in 0..oh {
                    let sy = (y * h / oh) as usize;
                    let sy = if stride < 0 { h as usize - 1 - sy } else { sy };
                    for x in 0..ow {
                        // a mirror: the picture's right edge drawn on the left
                        let sx = (w - 1 - x * w / ow) as usize;
                        let s = sy * row + sx * 4;
                        let o = ((y * ow + x) * 4) as usize;
                        out[o] = src[s + 2];
                        out[o + 1] = src[s + 1];
                        out[o + 2] = src[s];
                        out[o + 3] = 255;
                    }
                }
                frame = Some(out);
            }
            // hand the camera its buffer back before the slower part
            let _ = buf.Unlock();
            if let Some(mut out) = frame {
                bg.apply(ow, oh, &mut out);
                crate::vcam::push(ow, oh, &out);
                set(View::Live(Arc::new((ow, oh, out))));
            }
        }
        let _ = source.Shutdown();
        Ok(())
    }
}

/// A capture device's name, as Windows shows it.
unsafe fn friendly_name(dev: &IMFActivate) -> Option<String> {
    unsafe {
        let mut p = windows::core::PWSTR::null();
        let mut n = 0u32;
        dev.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut p, &mut n).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
