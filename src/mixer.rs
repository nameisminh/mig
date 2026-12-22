//! The volume of each app that plays sound (Windows' volume mixer), for the Controls tab. The
//! audio thread reads the apps twice a second, only while the list is on screen; one entry per
//! program, whatever number of streams and output devices it uses.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    AudioSessionStateActive, AudioSessionStateExpired, DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator,
    ISimpleAudioVolume, eRender,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::Interface;

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    /// stays the same for a program while mig runs
    pub id: u32,
    /// "" for Windows' own sounds
    pub name: String,
    pub level: f32,
    pub muted: bool,
    /// a sound is playing now
    pub active: bool,
}

/// Where sound can come out: speakers, headphones, a screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: u32,
    /// Windows' own id of it
    pub key: String,
    /// "Headphones (WH-1000XM4)"
    pub name: String,
    /// in use now
    pub on: bool,
}

/// The list is shown in place of the Controls tab's buttons.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// ... and that tab is on screen: the apps are read.
static LIVE: AtomicBool = AtomicBool::new(false);
/// The first row shown, and how far it can go (the panel measures it).
static FIRST: AtomicUsize = AtomicUsize::new(0);
static LAST_FIRST: AtomicUsize = AtomicUsize::new(0);
/// None: not read yet.
static APPS: Mutex<Option<Vec<App>>> = Mutex::new(None);
static DEVICES: Mutex<Vec<Device>> = Mutex::new(Vec::new());
/// The devices are listed instead of the apps.
static PICKING: AtomicBool = AtomicBool::new(false);
/// What was just set here, so a reading from before it does not pull the slider back.
static SET: Mutex<Option<(u32, Instant)>> = Mutex::new(None);

pub fn shown() -> bool {
    SHOWN.load(Ordering::Relaxed)
}

pub fn show(on: bool) {
    if SHOWN.swap(on, Ordering::Relaxed) != on {
        PICKING.store(false, Ordering::Relaxed);
        FIRST.store(0, Ordering::Relaxed);
        *APPS.lock().unwrap() = None;
    }
}

pub fn picking() -> bool {
    PICKING.load(Ordering::Relaxed)
}

/// List the devices, or the apps again.
pub fn pick(on: bool) {
    PICKING.store(on, Ordering::Relaxed);
    FIRST.store(0, Ordering::Relaxed);
}

pub fn devices() -> Vec<Device> {
    DEVICES.lock().unwrap().clone()
}

/// Show a device as the one in use right away (the audio thread switches to it). Its key.
pub fn choose(id: u32) -> Option<String> {
    let mut g = DEVICES.lock().unwrap();
    let key = g.iter().find(|d| d.id == id && !d.on)?.key.clone();
    g.iter_mut().for_each(|d| d.on = d.id == id);
    Some(key)
}

pub fn set_live(on: bool) {
    LIVE.store(on, Ordering::Relaxed);
}

pub fn live() -> bool {
    LIVE.load(Ordering::Relaxed)
}

pub fn apps() -> Option<Vec<App>> {
    APPS.lock().unwrap().clone()
}

/// The first row to draw when `fit` of `total` rows fit.
pub fn first(total: usize, fit: usize) -> usize {
    let max = total.saturating_sub(fit);
    LAST_FIRST.store(max, Ordering::Relaxed);
    FIRST.load(Ordering::Relaxed).min(max)
}

/// Scroll a row up or down; false at the end.
pub fn scroll(down: bool) -> bool {
    let max = LAST_FIRST.load(Ordering::Relaxed);
    let at = FIRST.load(Ordering::Relaxed).min(max);
    let to = if down { (at + 1).min(max) } else { at.saturating_sub(1) };
    FIRST.store(to, Ordering::Relaxed);
    to != at
}

/// Show a change right away (the audio thread makes it): `level`, or the mute flipped. Returns
/// what the app is to be set to.
pub fn change(id: u32, level: Option<f32>) -> Option<(f32, bool)> {
    let mut g = APPS.lock().unwrap();
    let app = g.as_mut()?.iter_mut().find(|a| a.id == id)?;
    match level {
        // turning it up is heard again, like the main volume
        Some(l) => (app.level, app.muted) = (l.clamp(0.0, 1.0), app.muted && l <= 0.0),
        None => app.muted = !app.muted,
    }
    *SET.lock().unwrap() = Some((id, Instant::now()));
    Some((app.level, app.muted))
}

/// The streams playing on every output device: (program id, name, control, volume).
fn sessions(en: &IMMDeviceEnumerator) -> windows::core::Result<Vec<(u32, String, bool, ISimpleAudioVolume)>> {
    let mut out = Vec::new();
    unsafe {
        let devices = en.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for d in 0..devices.GetCount()? {
            // (a device pulled out meanwhile: the others still count)
            let Ok(list) = devices.Item(d).and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)).and_then(|m| m.GetSessionEnumerator()) else { continue };
            for i in 0..list.GetCount().unwrap_or(0) {
                let Ok(s) = list.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                let state = s.GetState().unwrap_or(AudioSessionStateExpired);
                if state == AudioSessionStateExpired {
                    continue;
                }
                let system = s.IsSystemSoundsSession().0 == 0;
                // (an app that plays from several processes gives an error with a usable id)
                let pid = s.GetProcessId().unwrap_or(0);
                let name = if system {
                    String::new()
                } else {
                    if pid == 0 || (pid == std::process::id() && !cfg!(test)) {
                        continue;
                    }
                    let Some(exe) = crate::usage::exe_path(pid) else { continue };
                    crate::usage::app_name(&exe)
                };
                let Ok(vol) = s.cast::<ISimpleAudioVolume>() else { continue };
                out.push((id_of(&name), name, state == AudioSessionStateActive, vol));
            }
        }
    }
    Ok(out)
}

fn id_of(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// Read the apps again (audio thread). True when the list on screen changes.
pub fn read(en: &IMMDeviceEnumerator) -> bool {
    let found = match sessions(en) {
        Ok(s) => s,
        Err(e) => {
            crate::events::log(&format!("mixer: {e:?}"));
            Vec::new()
        }
    };
    let now = found
        .into_iter()
        .filter_map(|(id, name, active, v)| unsafe { Some(App { id, name, active, level: v.GetMasterVolume().ok()?, muted: v.GetMute().ok()?.as_bool() }) })
        .collect();
    let devices = crate::audio::outputs(en).into_iter().map(|(key, name, on)| Device { id: id_of(&key), key, name, on }).collect();
    let other = std::mem::replace(&mut *DEVICES.lock().unwrap(), devices);
    let held = SET.lock().unwrap().filter(|s| s.1.elapsed() < Duration::from_millis(700)).map(|s| s.0);
    let mut g = APPS.lock().unwrap();
    let new = merge(g.as_deref().unwrap_or(&[]), now, held);
    let changed = g.as_ref() != Some(&new) || *DEVICES.lock().unwrap() != other;
    *g = Some(new);
    changed
}

/// Set every stream of a program (audio thread).
pub fn apply(en: &IMMDeviceEnumerator, id: u32, level: f32, muted: bool) {
    for (_, _, _, v) in sessions(en).unwrap_or_default().into_iter().filter(|s| s.0 == id) {
        unsafe {
            let _ = v.SetMasterVolume(level, std::ptr::null());
            let _ = v.SetMute(muted, std::ptr::null());
        }
    }
}

/// One entry per program out of its streams. Rows keep their place from `old` (they must not
/// jump under the cursor); new ones follow, those playing first, then by name, Windows' sounds
/// last. `held` keeps what it was just set to.
fn merge(old: &[App], streams: Vec<App>, held: Option<u32>) -> Vec<App> {
    let mut out: Vec<App> = Vec::new();
    for s in streams {
        match out.iter_mut().find(|a| a.id == s.id) {
            // the loudest stream stands for all; muted only when all are
            Some(a) => {
                a.level = a.level.max(s.level);
                a.muted &= s.muted;
                a.active |= s.active;
            }
            None => out.push(s),
        }
    }
    let place = |id: u32| old.iter().position(|o| o.id == id);
    out.sort_by_cached_key(|a| (place(a.id).unwrap_or(usize::MAX), a.name.is_empty(), !a.active, a.name.to_lowercase()));
    if let Some(o) = held.and_then(|h| old.iter().find(|o| o.id == h)) {
        if let Some(a) = out.iter_mut().find(|a| a.id == o.id) {
            (a.level, a.muted) = (o.level, o.muted);
        }
    }
    out
}

/// Made-up apps, for previews.
pub fn demo() {
    let app = |name: &str, level: f32, muted: bool, active: bool| App { id: id_of(name), name: name.into(), level, muted, active };
    show(true);
    *APPS.lock().unwrap() = Some(vec![
        app("Path of Exile", 0.45, false, true), app("Discord", 1.0, false, true), app("Microsoft Edge", 0.7, false, false),
        app("Spotify", 0.3, true, false), app("Steam", 0.8, false, false), app("Zalo", 0.6, false, false), app("", 0.5, false, false),
    ]);
    let out = |name: &str, on: bool| Device { id: id_of(name), key: name.into(), name: name.into(), on };
    *DEVICES.lock().unwrap() = vec![out("Speakers (Realtek(R) Audio)", true), out("Headphones (WH-1000XM4)", false), out("DELL S2721DGF (NVIDIA High Definition Audio)", false)];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, level: f32, muted: bool, active: bool) -> App {
        App { id: id_of(name), name: name.into(), level, muted, active }
    }

    #[test]
    fn streams_of_a_program_are_one_row_that_stays_put() {
        let names = |v: &[App]| v.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
        let first = merge(&[], vec![app("", 1.0, false, true), app("Zalo", 0.5, false, false), app("Edge", 0.2, true, false), app("Edge", 0.6, false, true)], None);
        assert_eq!(names(&first), ["Edge", "Zalo", ""]);
        assert_eq!((first[0].level, first[0].muted, first[0].active), (0.6, false, true));
        // Zalo starts playing and a new app comes: nothing that was there moves
        let next = merge(&first, vec![app("Discord", 1.0, false, true), app("Zalo", 0.5, false, true), app("Edge", 0.6, false, false), app("", 1.0, false, false)], None);
        assert_eq!(names(&next), ["Edge", "Zalo", "", "Discord"]);
        // just set here: an older reading does not pull it back
        let mut set = next.clone();
        set[0].level = 0.1;
        assert_eq!(merge(&set, next.clone(), Some(id_of("Edge")))[0].level, 0.1);
        assert_eq!(merge(&set, next, None)[0].level, 0.6);
    }

    // Plays silence as a stream of its own and turns only that one down.
    #[test]
    #[ignore = "opens a silent stream on the real sound device"]
    fn sets_only_the_stream_asked_for() {
        use windows::Win32::Media::Audio::{AUDCLNT_SHAREMODE_SHARED, IAudioClient, MMDeviceEnumerator, eConsole};
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            let before: Vec<_> = sessions(&en).unwrap().into_iter().map(|s| (s.1, s.3.GetMasterVolume().unwrap(), s.3.GetMute().unwrap().as_bool())).collect();
            println!("{before:?}");
            let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).unwrap();
            let client: IAudioClient = dev.Activate(CLSCTX_ALL, None).unwrap();
            let fmt = client.GetMixFormat().unwrap();
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 1_000_000, 0, fmt, None).unwrap();
            CoTaskMemFree(Some(fmt as _));
            let own: ISimpleAudioVolume = client.GetService().unwrap();
            let was = (own.GetMasterVolume().unwrap(), own.GetMute().unwrap().as_bool());
            let me = id_of(&crate::usage::app_name(&crate::usage::exe_path(std::process::id()).unwrap()));
            apply(&en, me, 0.37, true);
            let set = (own.GetMasterVolume().unwrap(), own.GetMute().unwrap().as_bool());
            let others: Vec<_> = sessions(&en).unwrap().into_iter().filter(|s| s.0 != me).map(|s| (s.1, s.3.GetMasterVolume().unwrap(), s.3.GetMute().unwrap().as_bool())).collect();
            apply(&en, me, was.0, was.1);
            assert!((set.0 - 0.37).abs() < 0.01 && set.1, "{set:?}");
            assert_eq!(before, others);
            let t = Instant::now();
            assert!(read(&en));
            println!("read in {:?}: {:?}", t.elapsed(), apps());
        }
    }
}
