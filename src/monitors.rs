//! Which monitor the island lives on. The choice is saved as the display number
//! (the N in \\.\DISPLAYN); 0 or a missing display means the primary monitor.

use std::sync::atomic::{AtomicIsize, Ordering};

use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MONITORINFOEXW,
    MonitorFromPoint,
};
use windows::core::BOOL;

use crate::i18n::tr;
use crate::reg;

const MONITORINFOF_PRIMARY: u32 = 1;

pub struct Mon {
    pub handle: HMONITOR,
    pub num: u32,
    pub primary: bool,
    pub rect: RECT,
}

/// Monitor the island was last placed on (for brightness and full-screen checks).
static CURRENT: AtomicIsize = AtomicIsize::new(0);

pub fn list() -> Vec<Mon> {
    unsafe extern "system" fn cb(h: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let out = unsafe { &mut *(lp.0 as *mut Vec<Mon>) };
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if unsafe { GetMonitorInfoW(h, &mut mi as *mut _ as *mut MONITORINFO) }.as_bool() {
            let name = String::from_utf16_lossy(&mi.szDevice).trim_end_matches('\0').to_string();
            let num = name.trim_start_matches(r"\\.\DISPLAY").parse().unwrap_or(0);
            out.push(Mon {
                handle: h,
                num,
                primary: mi.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
                rect: mi.monitorInfo.rcMonitor,
            });
        }
        true.into()
    }
    let mut out: Vec<Mon> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut out as *mut _ as isize));
    }
    // left to right, like Windows numbers them in Settings
    out.sort_by_key(|m| (m.rect.left, m.rect.top));
    out
}

pub fn chosen() -> u32 {
    reg::get_dword(reg::SETTINGS, "Monitor").unwrap_or(0)
}

pub fn choose(num: u32) {
    reg::set_dword(reg::SETTINGS, "Monitor", num);
}

/// The monitor to put the island on: the chosen one if it is connected, else the primary.
pub fn pick() -> HMONITOR {
    let want = chosen();
    let h = list()
        .into_iter()
        .find(|m| want != 0 && m.num == want)
        .map(|m| m.handle)
        .unwrap_or_else(|| unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) });
    CURRENT.store(h.0 as isize, Ordering::Relaxed);
    h
}

/// Where a monitor is on the desktop (None: it is gone).
pub fn rect(h: HMONITOR) -> Option<RECT> {
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(h, &mut mi) }.as_bool().then_some(mi.rcMonitor)
}

/// Monitor the island is on right now.
pub fn current() -> HMONITOR {
    match CURRENT.load(Ordering::Relaxed) {
        0 => unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) },
        v => HMONITOR(v as *mut _),
    }
}

/// Tray labels, e.g. "1 · 1920×1080 (primary)", with the one in use checked.
pub fn menu_items(mons: &[Mon]) -> Vec<(String, bool)> {
    let cur = current();
    mons.iter()
        .enumerate()
        .map(|(i, m)| {
            let (w, h) = (m.rect.right - m.rect.left, m.rect.bottom - m.rect.top);
            let mut label = format!("{} · {w}×{h}", i + 1);
            if m.primary {
                label += tr(" (primary)", " (chính)");
            }
            (label, m.handle == cur)
        })
        .collect()
}
