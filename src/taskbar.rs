//! Where the taskbar's own buttons are (Start, search, pinned apps, tray, clock), so a wide
//! activity in taskbar mode can slide into empty taskbar space instead of covering them.
//! Read through UI Automation on a background thread; the UI thread only reads the cache.

use std::sync::{mpsc, Mutex};

use windows::core::{w, Result};
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId,
};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowRect};

/// Screen x ranges (physical px) taken by taskbar buttons, sorted and merged.
static SPANS: Mutex<Vec<(i32, i32)>> = Mutex::new(Vec::new());
static TX: Mutex<Option<mpsc::Sender<RECT>>> = Mutex::new(None);

pub fn spawn() {
    let (tx, rx) = mpsc::channel::<RECT>();
    *TX.lock().unwrap() = Some(tx);
    std::thread::spawn(move || unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return;
        }
        let ua: Result<IUIAutomation> = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER);
        let Ok(ua) = ua else { return };
        while let Ok(mut mon) = rx.recv() {
            while let Ok(m) = rx.try_recv() {
                mon = m; // only the latest request matters
            }
            *SPANS.lock().unwrap() = scan(&ua, mon).unwrap_or_default();
        }
    });
}

/// Ask for a fresh scan of the taskbar on the monitor `mon` (screen rect).
pub fn refresh(mon: RECT) {
    if let Some(tx) = &*TX.lock().unwrap() {
        let _ = tx.send(mon);
    }
}

pub fn spans() -> Vec<(i32, i32)> {
    SPANS.lock().unwrap().clone()
}

/// Where to put a shape `half` px wide on each side (physical) whose home center is `c`,
/// so it stays clear of the taskbar buttons: the new center, or None to stay put.
pub fn clear_center(c: i32, half: i32, mon: RECT) -> Option<i32> {
    let spans = spans();
    if spans.is_empty() {
        return None;
    }
    let (l0, r0) = (mon.left + 4, mon.right - 4);
    let mut gaps = Vec::new();
    let mut x = l0;
    for (a, b) in spans {
        if a > x {
            gaps.push((x, a.min(r0)));
        }
        x = x.max(b + 4);
    }
    if x < r0 {
        gaps.push((x, r0));
    }
    let fits: Vec<(i32, i32)> = gaps.into_iter().filter(|g| g.1 - g.0 >= 2 * half).collect();
    let dist = |g: &(i32, i32)| if c < g.0 { g.0 - c } else if c > g.1 { c - g.1 } else { 0 };
    let g = fits.iter().min_by_key(|g| dist(g))?;
    Some(c.clamp(g.0 + half, g.1 - half))
}

unsafe fn scan(ua: &IUIAutomation, mon: RECT) -> Option<Vec<(i32, i32)>> {
    unsafe {
        let bar = taskbar_on(mon)?;
        let mut tr = RECT::default();
        GetWindowRect(bar, &mut tr).ok()?;
        let root = ua.ElementFromHandle(bar).ok()?;
        let cond = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &cond).ok()?;
        let mut v = Vec::new();
        for i in 0..all.Length().ok()? {
            let Ok(e) = all.GetElement(i) else { continue };
            let Ok(r) = e.CurrentBoundingRectangle() else { continue };
            if r.right - r.left < 4 || r.bottom <= tr.top || r.top >= tr.bottom {
                continue; // invisible, or not on the bar (overflow flyouts)
            }
            v.push((r.left, r.right));
        }
        // the notification area / clock, in case its parts are not exposed as buttons
        if let Ok(t) = FindWindowExW(Some(bar), None, w!("TrayNotifyWnd"), None) {
            let mut r = RECT::default();
            if GetWindowRect(t, &mut r).is_ok() && r.right > r.left {
                v.push((r.left, r.right));
            }
        }
        v.sort();
        let mut merged: Vec<(i32, i32)> = Vec::new();
        for (a, b) in v {
            match merged.last_mut() {
                Some(m) if a <= m.1 + 8 => m.1 = m.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        Some(merged)
    }
}

/// The taskbar window (primary or secondary) on the monitor `mon`.
unsafe fn taskbar_on(mon: RECT) -> Option<windows::Win32::Foundation::HWND> {
    unsafe {
        for class in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            let mut after = None;
            while let Ok(h) = FindWindowExW(None, after, class, None) {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                if cx >= mon.left && cx < mon.right && cy >= mon.top && cy < mon.bottom {
                    return Some(h);
                }
                after = Some(h);
            }
        }
        None
    }
}
