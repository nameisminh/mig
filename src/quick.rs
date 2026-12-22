//! Quick settings for the Controls tab: the Wi-Fi and Bluetooth radios (Windows.Devices.Radios)
//! and the power mode (the slider in Windows' battery flyout: best efficiency, balanced, best
//! performance). Reads are cached and done off the UI thread; nothing runs while the tab is shut.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::core::GUID;

/// (Wi-Fi, Bluetooth): None = no such radio; and when they were read.
static RADIOS: Mutex<(Option<bool>, Option<bool>, Option<Instant>)> = Mutex::new((None, None, None));
static BUSY: AtomicBool = AtomicBool::new(false);

/// The radios as last read; reads them again (in the background) when that is over 3 s old.
pub fn radios() -> (Option<bool>, Option<bool>) {
    let (w, b, at) = *RADIOS.lock().unwrap();
    if at.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) {
        run(None);
    }
    (w, b)
}

/// Turn the Wi-Fi (true) or Bluetooth (false) radio on or off.
pub fn toggle(wifi: bool) {
    // show the change at once; the read after it says how it went
    {
        let mut r = RADIOS.lock().unwrap();
        if wifi {
            r.0 = r.0.map(|v| !v);
        } else {
            r.1 = r.1.map(|v| !v);
        }
    }
    run(Some(wifi));
}

fn run(flip: Option<bool>) {
    if BUSY.swap(true, Ordering::AcqRel) {
        if flip.is_none() {
            return;
        }
        // a read is under way: flip after it
        std::thread::spawn(move || {
            while BUSY.swap(true, Ordering::AcqRel) {
                std::thread::sleep(Duration::from_millis(50));
            }
            work(flip);
        });
        return;
    }
    std::thread::spawn(move || work(flip));
}

fn work(flip: Option<bool>) {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if let Some(wifi) = flip {
        if let Err(e) = set(wifi) {
            crate::events::log(&format!("radio: {e}"));
        }
    }
    match read() {
        Ok((w, b)) => *RADIOS.lock().unwrap() = (w, b, Some(Instant::now())),
        Err(_) => RADIOS.lock().unwrap().2 = Some(Instant::now()),
    }
    unsafe { CoUninitialize() };
    BUSY.store(false, Ordering::Release);
}

fn read() -> windows::core::Result<(Option<bool>, Option<bool>)> {
    let all = Radio::GetRadiosAsync()?.join()?;
    let (mut w, mut b) = (None, None);
    for i in 0..all.Size()? {
        let r = all.GetAt(i)?;
        let on = r.State()? == RadioState::On;
        match r.Kind()? {
            RadioKind::WiFi => w = Some(w.unwrap_or(false) || on),
            RadioKind::Bluetooth => b = Some(b.unwrap_or(false) || on),
            _ => {}
        }
    }
    Ok((w, b))
}

fn set(wifi: bool) -> windows::core::Result<()> {
    if Radio::RequestAccessAsync()?.join()? != RadioAccessStatus::Allowed {
        return Err(windows::core::Error::new(windows::core::HRESULT(-1), "radio access denied"));
    }
    let want = if wifi { RadioKind::WiFi } else { RadioKind::Bluetooth };
    let all = Radio::GetRadiosAsync()?.join()?;
    let radios: Vec<Radio> = (0..all.Size()?).filter_map(|i| all.GetAt(i).ok()).filter(|r| r.Kind().ok() == Some(want)).collect();
    // one on: all off; all off: all on
    let on = radios.iter().any(|r| r.State().ok() == Some(RadioState::On));
    for r in radios {
        r.SetStateAsync(if on { RadioState::Off } else { RadioState::On })?.join()?;
    }
    Ok(())
}

// ---------------------------------------------------------------- power mode

/// The three modes, as Windows' overlay schemes.
const MODES: [GUID; 3] = [
    GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a), // best power efficiency
    GUID::zeroed(),                                          // balanced
    GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238), // best performance
];
/// Windows 10's "better performance": shown as balanced
const BETTER: GUID = GUID::from_u128(0x3af9b8d9_7c97_431d_ad78_34a8bfea439f);

type GetFn = unsafe extern "system" fn(*mut GUID) -> u32;
type SetFn = unsafe extern "system" fn(GUID) -> u32;

fn procs() -> Option<(GetFn, SetFn)> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
    use windows::core::{s, w};
    static P: std::sync::OnceLock<Option<(usize, usize)>> = std::sync::OnceLock::new();
    let (g, s_) = (*P.get_or_init(|| unsafe {
        let lib = LoadLibraryW(w!("powrprof.dll")).ok()?;
        let g = GetProcAddress(lib, s!("PowerGetEffectiveOverlayScheme"))?;
        let s_ = GetProcAddress(lib, s!("PowerSetActiveOverlayScheme"))?;
        Some((g as usize, s_ as usize))
    }))?;
    unsafe { Some((std::mem::transmute::<usize, GetFn>(g), std::mem::transmute::<usize, SetFn>(s_))) }
}

static POWER: Mutex<(Option<u8>, Option<Instant>)> = Mutex::new((None, None));

/// The power mode (0 efficiency, 1 balanced, 2 performance); None where Windows has no such
/// choice (a power plan other than Balanced). Read at most every 2 s.
pub fn power_mode() -> Option<u8> {
    static READING: AtomicBool = AtomicBool::new(false);
    let p = *POWER.lock().unwrap();
    // (in the background: the first time took 0.12 s, a visible stop as the tab slid in)
    if p.1.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) && !READING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(move || {
            let mut g = GUID::zeroed();
            let ok = procs().is_some_and(|(get, _)| unsafe { get(&mut g) } == 0);
            let mode = ok.then(|| if g == BETTER { 1 } else { MODES.iter().position(|m| *m == g).unwrap_or(1) as u8 });
            let mut now = POWER.lock().unwrap();
            // (one chosen meanwhile stands)
            if now.1 == p.1 {
                *now = (mode, Some(Instant::now()));
            }
            drop(now);
            READING.store(false, Ordering::Release);
            if mode != p.0 {
                crate::events::emit(crate::events::Event::Redraw);
            }
        });
    }
    p.0
}

pub fn set_power_mode(m: u8) {
    let Some((_, set)) = procs() else { return };
    let ok = unsafe { set(MODES[(m as usize).min(2)]) } == 0;
    if !ok {
        crate::events::log("power mode: Windows refused");
    }
    *POWER.lock().unwrap() = (ok.then_some(m), Some(Instant::now()));
}
