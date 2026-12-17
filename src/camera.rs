//! Webcam access is granted for a single visit to Mirror, never by a frame request.

use std::sync::{Arc, Mutex};

use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};

use crate::events::{self, Event};

/// the longest side of a kept frame (larger while the virtual camera is on: apps get 720p)
const MAX_W: u32 = 480;
const MAX_W_VCAM: u32 = 640;

#[derive(Clone)]
pub enum View {
    Off,
    Starting,
    /// premultiplied RGBA, mirrored
    Live(Arc<(u32, u32, Vec<u8>)>),
    NoCamera,
    /// Windows said no, or the camera is busy (the log says why)
    Failed,
}

struct State {
    view: View,
    generation: u64,
    sharing: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    view: View::Off,
    generation: 0,
    sharing: false,
});
static DEVICE: Mutex<()> = Mutex::new(());

#[cfg(test)]
#[test]
fn viewing_mirror_does_not_grant_access() {
    assert!(matches!(view(), View::Off));
    toggle_share();
    assert!(!sharing());
    assert!(!wanted(0));
    set(0, View::Starting);
    assert!(matches!(view(), View::Off));
}

pub fn view() -> View {
    STATE.lock().unwrap().view.clone()
}

pub fn sharing() -> bool {
    STATE.lock().unwrap().sharing
}

pub fn toggle_share() {
    let mut s = STATE.lock().unwrap();
    if matches!(s.view, View::Live(_)) && crate::vcam::enabled() {
        s.sharing = !s.sharing;
        if !s.sharing {
            crate::vcam::clear();
        }
    }
}

pub fn start() {
    let mut s = STATE.lock().unwrap();
    if !matches!(s.view, View::Off) {
        return;
    }
    s.generation += 1;
    let session = s.generation;
    s.view = View::Starting;
    std::thread::spawn(move || run(session));
}

pub fn stop() {
    let mut s = STATE.lock().unwrap();
    if matches!(s.view, View::Off) {
        return;
    }
    s.generation += 1;
    s.view = View::Off;
    if s.sharing {
        crate::vcam::clear();
    }
    s.sharing = false;
}

fn wanted(session: u64) -> bool {
    let s = STATE.lock().unwrap();
    s.generation == session && !matches!(s.view, View::Off)
}

fn set(session: u64, v: View) {
    let mut s = STATE.lock().unwrap();
    if s.generation != session || matches!(s.view, View::Off) {
        return;
    }
    if s.sharing {
        if let View::Live(frame) = &v {
            crate::vcam::push(frame.0, frame.1, &frame.2);
        } else {
            s.sharing = false;
            crate::vcam::clear();
        }
    }
    s.view = v;
    drop(s);
    events::emit(Event::Redraw);
}

fn run(session: u64) {
    let _device = DEVICE.lock().unwrap();
    if !wanted(session) {
        return;
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        match MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            Ok(()) => {
                if let Err(e) = capture(session) {
                    events::log(&format!("camera: {e}"));
                    set(session, View::Failed);
                }
                let _ = MFShutdown();
            }
            Err(e) => {
                events::log(&format!("camera: {}", e.message()));
                set(session, View::Failed);
            }
        }
        CoUninitialize();
    }
}

unsafe fn capture(session: u64) -> Result<(), String> {
    unsafe {
        let e2s = |e: windows::core::Error| e.message().to_string();
        // the first video capture device
        let mut attrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut attrs, 1).map_err(e2s)?;
        let attrs = attrs.ok_or("no attributes")?;
        attrs
            .SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )
            .map_err(e2s)?;
        let mut list: *mut Option<IMFActivate> = std::ptr::null_mut();
        let mut n = 0u32;
        MFEnumDeviceSources(&attrs, &mut list, &mut n).map_err(e2s)?;
        let devices: Vec<Option<IMFActivate>> =
            (0..n as usize).map(|i| (*list.add(i)).take()).collect();
        if !list.is_null() {
            CoTaskMemFree(Some(list as _));
        }
        // never our own virtual camera: it shows what this reads
        let Some(dev) = devices
            .into_iter()
            .flatten()
            .find(|d| friendly_name(d).as_deref() != Some(crate::vcam::CAMERA_NAME))
        else {
            set(session, View::NoCamera);
            return Ok(());
        };
        if !wanted(session) {
            return Ok(());
        }
        let source: IMFMediaSource = dev.ActivateObject().map_err(e2s)?;
        let mut rattrs: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut rattrs, 1).map_err(e2s)?;
        let rattrs = rattrs.ok_or("no attributes")?;
        rattrs
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .map_err(e2s)?;
        // hand over the newest frame, not a queued one: the mirror follows you without delay
        let _ = rattrs.SetUINT32(&MF_LOW_LATENCY, 1);
        let reader = MFCreateSourceReaderFromMediaSource(&source, &rattrs).map_err(e2s)?;
        let stream = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
        let t = MFCreateMediaType().map_err(e2s)?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(e2s)?;
        t.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)
            .map_err(e2s)?;
        reader.SetCurrentMediaType(stream, None, &t).map_err(e2s)?;
        let cur = reader.GetCurrentMediaType(stream).map_err(e2s)?;
        let size = cur.GetUINT64(&MF_MT_FRAME_SIZE).map_err(e2s)?;
        let (w, h) = ((size >> 32) as u32, (size & 0xFFFF_FFFF) as u32);
        if w == 0 || h == 0 {
            return Err("no frame size".into());
        }
        // rows may run bottom-up (a negative stride)
        let stride = cur
            .GetUINT32(&MF_MT_DEFAULT_STRIDE)
            .map(|s| s as i32)
            .unwrap_or((w * 4) as i32);
        let max_w = if crate::vcam::enabled() {
            MAX_W_VCAM
        } else {
            MAX_W
        };
        let k = (max_w as f32 / w.max(h) as f32).min(1.0);
        let (ow, oh) = (
            ((w as f32 * k) as u32).max(1),
            ((h as f32 * k) as u32).max(1),
        );
        // the background behind the person (blurred, or a picture), when chosen
        let mut bg = crate::camera_bg::Bg::new();
        while wanted(session) {
            let mut flags = 0u32;
            let mut sample: Option<IMFSample> = None;
            reader
                .ReadSample(stream, 0, None, Some(&mut flags), None, Some(&mut sample))
                .map_err(e2s)?;
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0
                || flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0
            {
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
                set(session, View::Live(Arc::new((ow, oh, out))));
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
        dev.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut p, &mut n)
            .ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
