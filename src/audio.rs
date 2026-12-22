//! Polls the default output device: master volume / mute changes and device switches
//! (e.g. Bluetooth headphones connecting). Polling at 20 Hz is cheap and avoids COM callbacks.
//! Also applies volume / mute / microphone-mute commands from the panel.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use crate::events::{Event, emit};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture, eCommunications, eConsole, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ};

#[derive(Clone, Copy, Default)]
pub struct State {
    pub level: f32,
    pub muted: bool,
    /// None = no microphone
    pub mic_muted: Option<bool>,
}

pub enum Cmd {
    SetVolume(f32),
    ToggleMute,
    ToggleMicMute,
    /// an app of the mixer: its level and mute
    SetApp(u32, f32, bool),
    /// play through this device from now on (its id)
    UseDevice(String),
}

static STATE: Mutex<State> = Mutex::new(State { level: 0.0, muted: false, mic_muted: None });
static TX: OnceLock<Sender<Cmd>> = OnceLock::new();
/// The loudest sample just played, 0..1 (f32 bits): what the island's liquid edge dances to.
static PEAK: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// Goes up each time the default output device changes (the spectrum reopens its capture).
pub static DEVICE_GEN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// How loud the computer is playing right now, 0..1 (before the master volume).
pub fn peak() -> f32 {
    f32::from_bits(PEAK.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn state() -> State {
    *STATE.lock().unwrap()
}

pub fn send(c: Cmd) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(c);
    }
}

pub fn spawn() {
    let (tx, rx) = channel();
    let _ = TX.set(tx);
    std::thread::spawn(move || unsafe {
        if let Err(e) = run(rx) {
            crate::events::log(&format!("audio: {e:?}"));
        }
    });
}

unsafe fn run(rx: Receiver<Cmd>) -> windows::core::Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let mut dev_id = String::new();
        let mut vol: Option<IAudioEndpointVolume> = None;
        let mut meter: Option<IAudioMeterInformation> = None;
        let mut mic: Option<IAudioEndpointVolume> = None;
        let mut last: Option<(f32, bool)> = None;
        let mut first = true;
        let mut n: u32 = 0;
        let mut apps_in = 0; // rounds until the mixer's apps are read again
        loop {
            if n % 20 == 0 {
                // about once a second: did the default output device change?
                match en.GetDefaultAudioEndpoint(eRender, eConsole) {
                    Ok(d) => {
                        let id = device_id(&d).unwrap_or_default();
                        if id != dev_id {
                            vol = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok();
                            meter = d.Activate::<IAudioMeterInformation>(CLSCTX_ALL, None).ok();
                            if !first {
                                if let Some(name) = device_name(&d) {
                                    emit(Event::AudioDevice(name));
                                }
                            }
                            dev_id = id;
                            DEVICE_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            last = None;
                        }
                    }
                    Err(e) => {
                        crate::events::log(&format!("audio: default endpoint: {e:?}"));
                        vol = None;
                        dev_id.clear();
                    }
                }
                mic = en
                    .GetDefaultAudioEndpoint(eCapture, eCommunications)
                    .ok()
                    .and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok());
                first = false;
            }

            // commands from the panel; changes we make ourselves don't pop up the volume activity
            // (a drag sends many levels: only the last one of an app is worth a walk over the streams)
            let mut app_set = None;
            while let Ok(cmd) = rx.try_recv() {
                match cmd {
                    Cmd::SetApp(id, level, muted) => {
                        if let Some((was, l, m)) = app_set.replace((id, level, muted)).filter(|s| s.0 != id) {
                            crate::mixer::apply(&en, was, l, m);
                        }
                    }
                    Cmd::UseDevice(id) => {
                        if let Err(e) = use_device(&en, &id) {
                            crate::events::log(&format!("audio: use device: {e:?}"));
                        }
                        n = u32::MAX; // the next round looks at the default device again
                        apps_in = 0;
                    }
                    Cmd::SetVolume(l) => {
                        if let Some(v) = &vol {
                            let l = l.clamp(0.0, 1.0);
                            let _ = v.SetMasterVolumeLevelScalar(l, std::ptr::null());
                            if l > 0.0 && v.GetMute().is_ok_and(|m| m.as_bool()) {
                                let _ = v.SetMute(false, std::ptr::null());
                            }
                            last = None;
                        }
                    }
                    Cmd::ToggleMute => {
                        if let Some(v) = &vol {
                            let m = v.GetMute().map(|m| m.as_bool()).unwrap_or(false);
                            let _ = v.SetMute(!m, std::ptr::null());
                            last = None;
                        }
                    }
                    Cmd::ToggleMicMute => {
                        let muted = mic.as_ref().and_then(|m| {
                            let cur = m.GetMute().ok()?.as_bool();
                            m.SetMute(!cur, std::ptr::null()).ok()?;
                            m.GetMute().ok().map(|value| value.as_bool())
                        });
                        emit(Event::MicChanged(muted));
                    }
                }
            }

            if let Some((id, l, m)) = app_set {
                crate::mixer::apply(&en, id, l, m);
            }
            if crate::mixer::live() {
                if apps_in == 0 {
                    apps_in = 10;
                    if crate::mixer::read(&en) {
                        emit(Event::Redraw);
                    }
                }
                apps_in -= 1;
            } else {
                apps_in = 0;
            }

            let mut st = State::default();
            if let Some(v) = &vol {
                let (lv, mt) = (v.GetMasterVolumeLevelScalar(), v.GetMute());
                if let (Ok(level), Ok(muted)) = (lv, mt) {
                    let cur = (level, muted.as_bool());
                    if let Some(prev) = last {
                        if (prev.0 - cur.0).abs() > 0.004 || prev.1 != cur.1 {
                            emit(Event::Volume { level: cur.0, muted: cur.1 });
                        }
                    }
                    last = Some(cur);
                    st.level = cur.0;
                    st.muted = cur.1;
                }
            }
            let p = meter.as_ref().and_then(|m| m.GetPeakValue().ok()).unwrap_or(0.0);
            PEAK.store(p.clamp(0.0, 1.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
            st.mic_muted = mic.as_ref().and_then(|m| m.GetMute().ok()).map(|m| m.as_bool());
            *STATE.lock().unwrap() = st;

            crate::events::thread_cpu("audio");
            n = n.wrapping_add(1);
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Every device sound can come out of now: (id, name, in use).
pub fn outputs(en: &IMMDeviceEnumerator) -> Vec<(String, String, bool)> {
    unsafe {
        let now = en.GetDefaultAudioEndpoint(eRender, eConsole).ok().and_then(|d| device_id(&d));
        let Ok(all) = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return Vec::new() };
        (0..all.GetCount().unwrap_or(0))
            .filter_map(|i| {
                let d = all.Item(i).ok()?;
                let id = device_id(&d)?;
                Some((id.clone(), device_name(&d)?, Some(&id) == now.as_ref()))
            })
            .collect()
    }
}

/// Make a device the default output. Windows has no documented call for it: this is the one its own
/// sound settings use (IPolicyConfig, unchanged since Windows 7). Calls keep a device of their
/// own when they had one.
fn use_device(en: &IMMDeviceEnumerator, id: &str) -> windows::core::Result<()> {
    use windows::core::{GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR};
    const CLASS: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const POLICY: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// SetDefaultEndpoint's place among its functions
    const SET_DEFAULT: usize = 13;
    unsafe {
        let was = |role| en.GetDefaultAudioEndpoint(eRender, role).ok().and_then(|d| device_id(&d));
        let calls_too = was(eCommunications) == was(eConsole);
        let any: IUnknown = CoCreateInstance(&CLASS, None, CLSCTX_ALL)?;
        let mut raw = std::ptr::null_mut();
        any.query(&POLICY, &mut raw).ok()?;
        let policy = IUnknown::from_raw(raw);
        let table = *(policy.as_raw() as *const *const usize);
        let set: unsafe extern "system" fn(*mut std::ffi::c_void, PCWSTR, i32) -> HRESULT = std::mem::transmute(*table.add(SET_DEFAULT));
        let id = HSTRING::from(id);
        for role in [Some(eConsole), Some(eMultimedia), calls_too.then_some(eCommunications)].into_iter().flatten() {
            set(policy.as_raw(), PCWSTR(id.as_ptr()), role.0).ok()?;
        }
    }
    Ok(())
}

unsafe fn device_id(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.GetId().ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

unsafe fn device_name(d: &IMMDevice) -> Option<String> {
    unsafe {
        let store = d.OpenPropertyStore(STGM_READ).ok()?;
        let v = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let p = PropVariantToStringAlloc(&v).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Sets the device in use to itself: Windows must take the call and nothing changes.
    #[test]
    #[ignore = "talks to the real sound devices"]
    fn windows_takes_the_device_call() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let t = std::time::Instant::now();
            let all = outputs(&en);
            println!("{} devices in {:?}", all.len(), t.elapsed());
            let now = all.iter().find(|d| d.2).expect("a device in use");
            use_device(&en, &now.0).unwrap();
            assert_eq!(outputs(&en), all);
            assert!(use_device(&en, "no such device").is_err());
            assert_eq!(outputs(&en), all);
        }
    }
}
