//! Quick controls: monitor brightness (DDC/CI), dark mode, screenshot, screen recording.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, PHYSICAL_MONITOR, SetMonitorBrightness,
};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GetDC, GetPixel, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, KF_FLAG_CREATE, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

// ---------------------------------------------------------------- brightness

/// Current brightness 0..1 of the island's monitor, None if it doesn't support DDC/CI.
static BRIGHT: Mutex<Option<f32>> = Mutex::new(None);
static BRIGHT_TX: OnceLock<Sender<f32>> = OnceLock::new();

pub fn brightness() -> Option<f32> {
    *BRIGHT.lock().unwrap()
}

pub fn set_brightness(v: f32) {
    if let Some(b) = BRIGHT.lock().unwrap().as_mut() {
        *b = v.clamp(0.0, 1.0); // show the new value right away
    }
    if let Some(tx) = BRIGHT_TX.get() {
        let _ = tx.send(v.clamp(0.0, 1.0));
    }
}

/// Monitors drop DDC/CI commands that arrive too close together (the spec asks for ~50 ms).
const DDC_GAP: Duration = Duration::from_millis(80);

/// (min, current, max) brightness of the primary monitor.
fn read_brightness() -> Option<(u32, u32, u32)> {
    with_monitor(|m| unsafe {
        let (mut lo, mut cur, mut hi) = (0u32, 0u32, 0u32);
        (GetMonitorBrightness(m, &mut lo, &mut cur, &mut hi) != 0 && hi > lo).then_some((lo, cur, hi))
    })
    .flatten()
}

fn write_brightness(target: u32) {
    with_monitor(|m| unsafe { SetMonitorBrightness(m, target) });
}

/// DDC/CI is slow (tens of ms per call), so it lives on its own thread.
pub fn spawn_brightness() {
    let (tx, rx) = channel::<f32>();
    let _ = BRIGHT_TX.set(tx);
    std::thread::spawn(move || {
        let mut range: Option<(u32, u32)> = None;
        let mut since_read = Duration::MAX;
        loop {
            if since_read >= Duration::from_secs(30) {
                match read_brightness() {
                    Some((lo, cur, hi)) => {
                        range = Some((lo, hi));
                        *BRIGHT.lock().unwrap() = Some((cur.clamp(lo, hi) - lo) as f32 / (hi - lo) as f32);
                    }
                    // one failed read on a monitor that worked before is just a flaky bus
                    None if range.is_none() => *BRIGHT.lock().unwrap() = None,
                    None => {}
                }
                since_read = Duration::ZERO;
            }
            let Ok(mut v) = rx.recv_timeout(Duration::from_secs(5)) else {
                since_read += Duration::from_secs(5);
                continue;
            };
            let (lo, hi) = range.unwrap_or((0, 100));
            'apply: loop {
                while let Ok(newer) = rx.try_recv() {
                    v = newer; // only the latest slider position matters
                }
                let target = lo + ((hi - lo) as f32 * v).round() as u32;
                write_brightness(target);
                std::thread::sleep(DDC_GAP);
                // slider settled: make sure the monitor really took the last value
                for _ in 0..3 {
                    if let Ok(newer) = rx.try_recv() {
                        v = newer;
                        continue 'apply;
                    }
                    if matches!(read_brightness(), Some((_, cur, _)) if cur == target) {
                        break;
                    }
                    std::thread::sleep(DDC_GAP);
                    write_brightness(target);
                    std::thread::sleep(DDC_GAP);
                }
                if let Ok(newer) = rx.try_recv() {
                    v = newer;
                    continue 'apply;
                }
                break;
            }
            since_read = Duration::ZERO;
        }
    });
}

fn with_monitor<T>(f: impl FnOnce(windows::Win32::Foundation::HANDLE) -> T) -> Option<T> {
    unsafe {
        // brightness of the monitor the island is on
        let mon = crate::monitors::current();
        let mut n = 0u32;
        GetNumberOfPhysicalMonitorsFromHMONITOR(mon, &mut n).ok()?;
        if n == 0 {
            return None;
        }
        let mut mons = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(mon, &mut mons).ok()?;
        let out = f(mons[0].hPhysicalMonitor);
        let _ = DestroyPhysicalMonitors(&mons);
        Some(out)
    }
}

// ---------------------------------------------------------------- dark mode

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn dark_mode() -> bool {
    crate::reg::get_dword(PERSONALIZE, "AppsUseLightTheme") == Some(0)
}

pub fn set_dark_mode(dark: bool) {
    let light = (!dark) as u32;
    crate::reg::set_dword(PERSONALIZE, "AppsUseLightTheme", light);
    crate::reg::set_dword(PERSONALIZE, "SystemUsesLightTheme", light);
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
}

// ---------------------------------------------------------------- screenshot / recording

/// Grab all monitors as top-down BGRA. Call while the island is hidden.
pub fn capture_screen() -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        capture_area(x, y, w, h)
    }
}

/// The color of one screen pixel (desktop coordinates).
pub fn pixel_at(x: i32, y: i32) -> Option<[u8; 3]> {
    unsafe {
        let dc = GetDC(None);
        let c = GetPixel(dc, x, y).0;
        ReleaseDC(None, dc);
        (c != 0xFFFF_FFFF).then_some([(c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8])
    }
}

/// Grab part of the desktop (desktop pixels) as top-down BGRA.
pub fn capture_area(x: i32, y: i32, w: i32, h: i32) -> Option<(u32, u32, Vec<u8>)> {
    grab(x, y, w, h, false)
}

/// The main screen as top-down BGRA, with the mouse pointer drawn in, for watching it from the
/// phone: without layered windows (CAPTUREBLT makes the real pointer flicker, many times a second).
pub fn capture_main_screen() -> Option<(u32, u32, Vec<u8>)> {
    unsafe { grab(0, 0, GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN), true) }
}

fn grab(x: i32, y: i32, w: i32, h: i32, live: bool) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        if w <= 0 || h <= 0 {
            return None;
        }
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let out = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) => {
                let old = SelectObject(dc, bmp.into());
                let ok = BitBlt(dc, 0, 0, w, h, Some(screen), x, y, if live { SRCCOPY } else { SRCCOPY | CAPTUREBLT }).is_ok();
                if live {
                    draw_pointer(dc, x, y);
                }
                let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
                SelectObject(dc, old);
                let _ = DeleteObject(bmp.into());
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
                ok.then_some((w as u32, h as u32, px))
            }
            Err(_) => None,
        };
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        out
    }
}

/// Save BGRA as PNG in Pictures\Screenshots. Returns the file path.
pub fn save_png(w: u32, h: u32, bgra: &[u8]) -> Option<String> {
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    for (d, s) in pm.data_mut().chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = 255;
    }
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s?
    };
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let path = format!(
        "{dir}\\Island {:04}-{:02}-{:02} {:02}-{:02}-{:02}.png",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    pm.save_png(&path).ok()?;
    Some(path)
}

/// Open a URL in the default browser.
pub fn open_url(url: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
    }
}

/// Open the file's folder in Explorer with the file selected. The argument goes as is: Rust's own
/// quoting would wrap all of `/select,…` and Explorer then opens the wrong folder when the path
/// has spaces.
pub fn show_in_folder(path: &str) {
    use std::os::windows::process::CommandExt;
    let path = path.replace('/', "\\");
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn();
}

/// The mouse pointer drawn into `dc` (whose top-left is desktop point x, y), at its hot spot.
unsafe fn draw_pointer(dc: windows::Win32::Graphics::Gdi::HDC, x: i32, y: i32) {
    use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, HICON, ICONINFO};
    unsafe {
        let mut ci = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_err() || ci.flags.0 & CURSOR_SHOWING.0 == 0 {
            return;
        }
        let icon = HICON(ci.hCursor.0);
        let mut ii = ICONINFO::default();
        let (hx, hy) = if GetIconInfo(icon, &mut ii).is_ok() {
            // GetIconInfo makes copies of the cursor's bitmaps
            let _ = DeleteObject(ii.hbmMask.into());
            if !ii.hbmColor.is_invalid() {
                let _ = DeleteObject(ii.hbmColor.into());
            }
            (ii.xHotspot as i32, ii.yHotspot as i32)
        } else {
            (0, 0)
        };
        let _ = DrawIconEx(dc, ci.ptScreenPos.x - x - hx, ci.ptScreenPos.y - y - hy, icon, 0, 0, 0, None, DI_NORMAL);
    }
}
