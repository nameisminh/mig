//! What fills the screen: games, films, browsers, and the user's choices for each.

use super::*;

/// Lowercased exe path of the foreground window's process.
pub(super) fn foreground_exe() -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

pub(super) fn is_region_picker(path: &str) -> bool {
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
    ["ShareX.exe", "ScreenClippingHost.exe", "SnippingTool.exe", "ScreenSketch.exe", "Greenshot.exe", "Lightshot.exe", "flameshot.exe", "Snipaste.exe", "PicPick.exe", "FSCapture.exe", "NVIDIA Overlay.exe"]
        .iter().any(|p| name.eq_ignore_ascii_case(p))
}

/// Alt + Tab, Task view and the like: Explorer's own windows over the whole screen, for a moment.
pub(super) fn is_switcher(class: &str) -> bool {
    matches!(class, "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "TaskSwitcherWnd" | "ForegroundStaging")
}

pub(super) unsafe fn foreground_class() -> String {
    let mut class = [0u16; 64];
    let n = unsafe { GetClassNameW(GetForegroundWindow(), &mut class) } as usize;
    String::from_utf16_lossy(&class[..n])
}

/// Browsers and video players go full screen for films: those are not games.
pub(super) fn is_video_app(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    is_browser(path)
        || matches!(
            exe.as_str(),
            "vlc.exe" | "mpc-hc64.exe" | "mpc-be64.exe" | "potplayermini64.exe" | "potplayermini.exe" | "mpv.exe" | "wmplayer.exe"
                | "microsoft.media.player.exe" | "video.ui.exe" | "applicationframehost.exe" | "netflix.exe"
                // calls, streams and lyrics
                | "discord.exe" | "telegram.exe" | "zoom.exe" | "ms-teams.exe" | "spotify.exe" | "ytm-rs.exe"
        )
}

/// "Show over windowed games" (on by default): a game in a window (not full screen) leaves the
/// island up; off, a known game hides it even in a window, once that covers the island's place.
pub(crate) fn fs_windowed() -> bool {
    reg::get_bool("FsWindowed", true)
}
pub(crate) fn set_fs_windowed(on: bool) {
    reg::set_bool("FsWindowed", on);
}

/// "Dynamic over full screen" (off by default): a full-screen app still hides the island, but
/// it comes up for a moment when something happens, then hides again.
pub(crate) fn fs_dynamic() -> bool {
    reg::get_bool("FsDynamic", false)
}
pub(crate) fn set_fs_dynamic(on: bool) {
    reg::set_bool("FsDynamic", on);
}

/// Which activities bring the island up over a full-screen app ("Dynamic over full screen"):
/// the short ones, not a recording or a download still running (they would stay for minutes).
pub(super) fn pops_over_fullscreen(a: &Act) -> bool {
    match a {
        Act::Rec { .. } | Act::Voice { .. } => false,
        Act::Progress { done, .. } => *done,
        _ => true,
    }
}

/// How many full-screen apps the tray's "Show over full-screen apps" offers.
pub(super) const FS_SEEN_MAX: usize = 10;

/// A list saved in the registry as one string, a line each.
pub(super) fn reg_lines(name: &str) -> Vec<String> {
    reg::get_string(name).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// The full-screen apps the tray lists: the chosen ones, then the others seen lately.
pub(super) fn fs_menu_apps(show: &[String], seen: &[String]) -> Vec<String> {
    let mut all: Vec<String> = show.to_vec();
    all.extend(seen.iter().filter(|e| !show.contains(e)).cloned());
    all
}

/// "Thin line" (on by default): over a full-screen video or a browser filling the screen, the
/// island shrinks to a thin line at its edge, and comes back while the cursor is on it. Off, a
/// full-screen app hides it as before (a maximised browser leaves it as it is).
/// "Shrink when not in use" (on unless turned off).
pub(crate) fn nap_on() -> bool {
    reg::get_bool("Nap", true)
}

pub(crate) fn fs_line_on() -> bool {
    reg::get_bool("FsLine", true)
}

/// Apps the thin line is turned off for (the island acts as without it there).
pub(super) fn fs_line_off() -> Vec<String> {
    reg_lines("FsLineOff")
}

/// The apps the thin line can be turned off for, as Settings lists them: (name, exe, line on),
/// the browsers and players seen lately.
pub(crate) fn fs_line_apps() -> Vec<(String, String, bool)> {
    let off = fs_line_off();
    let mut all: Vec<String> = reg_lines("FsSeenApps").into_iter().filter(|e| is_video_app(e) || fs_line_game()).collect();
    // ones turned off stay listed (to turn them on again) even once out of the recent list
    all.extend(off.iter().filter(|e| !all.contains(e)).cloned().collect::<Vec<_>>());
    all.truncate(8);
    all.into_iter().map(|e| (exe_label(&e), e.clone(), !off.contains(&e))).collect()
}

/// Turn the thin line off (or back on) for `exe`.
pub(crate) fn fs_line_toggle(exe: &str) {
    let mut off = fs_line_off();
    if off.iter().any(|e| e == exe) {
        off.retain(|e| e != exe);
    } else {
        off.push(exe.to_string());
    }
    reg::set_string("FsLineOff", &off.join("\n"));
}

/// A web browser (where "browsing" means the thin line over a maximised window).
pub(super) fn is_browser(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    matches!(exe.as_str(), "msedge.exe" | "chrome.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe" | "zen.exe" | "coccoc.exe" | "browser.exe")
}

/// Is the foreground window maximised (or filling the work area) on the island's monitor?
pub(super) unsafe fn foreground_maximized(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own || IsIconic(fg).as_bool() {
            return false;
        }
        let mon = monitors::current();
        if MonitorFromWindow(fg, MONITOR_DEFAULTTONULL) != mon {
            return false;
        }
        if IsZoomed(fg).as_bool() {
            return true;
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let wa = mi.rcWork;
        // (a snapped-to-top, edge-to-edge window counts too; its frame may reach a few px past)
        r.left <= wa.left + 8 && r.top <= wa.top + 8 && r.right >= wa.right - 8
    }
}

/// "C:\games\foo\Foo.exe" → "foo": how an app is named in the tray.
pub(super) fn exe_label(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

/// Tools that Steam installs beside the games, and what Windows takes for a game: a launcher's
/// window, an editor.
/// shortcut: only the common ones; the tray's "Show over full-screen apps" has the others.
const NOT_GAMES: [&str; 19] = [
    "sharex.exe", "wallpaper32.exe", "wallpaper64.exe", "ui32.exe", "obs64.exe", "blender.exe", "krita.exe", "aseprite.exe", "losslessscaling.exe", "soundpad.exe",
    "displayfusion.exe", "vtube studio.exe", "crosshairx.exe", "borderlessgaming.exe", "vrmonitor.exe", "leagueclientux.exe", "riotclientux.exe", "riotclientservices.exe", "robloxstudiobeta.exe",
];

/// A game even when it runs in a window: Windows lists it as a game, or it lives in a Steam library.
pub(super) fn is_known_game(path: &str, games: &[String]) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    !NOT_GAMES.contains(&exe) && (games.iter().any(|g| g == path) || path.contains(r"\steamapps\common\"))
}

/// Is the foreground window on the island's own monitor?
pub(super) unsafe fn foreground_here() -> bool {
    unsafe { MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTONULL) == monitors::current() }
}

/// Does the foreground window reach into this part of the screen?
pub(super) unsafe fn foreground_over(at: RECT) -> bool {
    let mut r = RECT::default();
    unsafe { GetWindowRect(GetForegroundWindow(), &mut r) }.is_ok() && meet(r, at)
}

fn meet(a: RECT, b: RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}

/// Does a window (`zoomed`: maximised, with its title bar) take the whole monitor for itself? A
/// maximised one reaches past every edge by its frame, and covers the monitor just so when the
/// taskbar hides itself: that is no full screen.
fn takes_all(r: RECT, m: RECT, zoomed: bool) -> bool {
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom && !(zoomed && r.left < m.left && r.top < m.top)
}

/// Can the foreground window be seen: shown, not minimised, not cloaked (a window on another
/// virtual desktop, or a suspended UWP app)?
pub(super) unsafe fn foreground_on_screen() -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut cloaked = 0u32;
        let ok = DwmGetWindowAttribute(fg, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size_of::<u32>() as u32).is_ok();
        !(ok && cloaked != 0)
    }
}

/// The whole monitor the mouse is on (desktop pixels).
pub(super) fn monitor_under_cursor() -> Option<RECT> {
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
    let (x, y) = sys::cursor_pos()?;
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(mon, &mut mi).as_bool().then_some(mi.rcMonitor)
    }
}

/// Is the foreground window a full-screen app on the primary monitor (not the desktop)?
pub(super) unsafe fn foreground_is_fullscreen(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own || fg == GetShellWindow() || fg == GetDesktopWindow() {
            return false;
        }
        let class = foreground_class();
        if is_switcher(&class) || matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        // only a full-screen app on the island's own monitor hides it
        if !foreground_here() {
            return false;
        }
        let mut r = RECT::default();
        let Some(m) = monitors::rect(monitors::current()).filter(|_| GetWindowRect(fg, &mut r).is_ok()) else { return false };
        let style = GetWindowLongPtrW(fg, GWL_STYLE) as u32;
        takes_all(r, m, IsZoomed(fg).as_bool() && style & WS_CAPTION.0 == WS_CAPTION.0)
    }
}

#[test]
fn what_is_no_game_and_no_full_screen() {
    let listed = [r"c:\riot games\league of legends\leagueclientux.exe".to_string(), r"c:\riot games\league of legends\game\league of legends.exe".into()];
    for (path, game) in [
        (r"c:\program files (x86)\steam\steamapps\common\sharex\sharex\sharex.exe", false),
        (r"d:\steamlibrary\steamapps\common\wallpaper_engine\wallpaper64.exe", false),
        (r"d:\steamlibrary\steamapps\common\path of exile 2\pathofexilesteam.exe", true),
        (listed[0].as_str(), false),
        (listed[1].as_str(), true),
        (r"c:\windows\explorer.exe", false),
    ] {
        assert_eq!(is_known_game(path, &listed), game, "{path}");
    }
    assert!(is_switcher("XamlExplorerHostIslandWindow") && !is_switcher("CabinetWClass"));
    let r = |left, top, right, bottom| RECT { left, top, right, bottom };
    let m = r(0, 0, 1920, 1080);
    // a game or a film; one a little larger; a Store app's full screen, which counts as maximised
    assert!(takes_all(m, m, false) && takes_all(r(-1, -1, 1921, 1081), m, false) && takes_all(m, m, true));
    // maximised above the taskbar, and with the taskbar out of sight
    assert!(!takes_all(r(-8, -8, 1928, 1040), m, true) && !takes_all(r(-8, -8, 1928, 1088), m, true));
    // a game's window clear of the taskbar, or maximised above it; one that hangs into it; the top edge
    let (bar, edge) = (r(240, 1044, 540, 1068), r(810, 12, 1110, 22));
    assert!(!meet(r(52, 52, 1668, 991), bar) && !meet(r(-8, -8, 1928, 1040), bar) && meet(r(52, 200, 1668, 1060), bar));
    assert!(!meet(r(52, 52, 1668, 991), edge) && meet(r(-8, -8, 1928, 1040), edge));
}

/// "Thin line over games too" (on unless turned off): a full-screen game leaves the thin line
/// too instead of hiding the island.
pub(crate) fn fs_line_game() -> bool {
    reg::get_bool("FsLineGame", true)
}

/// The cursor is there for the user: shown, and not held inside a window (a game aiming with
/// the mouse hides it, or keeps it in its own window). Only then does pointing at the thin line
/// or the little eyes bring the island back.
pub(super) fn cursor_free() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetClipCursor, GetCursorInfo, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN};
    unsafe {
        let mut ci = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_ok() && ci.flags.0 & CURSOR_SHOWING.0 == 0 {
            return false;
        }
        let mut clip = windows::Win32::Foundation::RECT::default();
        if GetClipCursor(&mut clip).is_ok() {

            let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            // held in a smaller box than the screens: a game has the mouse
            if clip.right - clip.left < vw - 2 || clip.bottom - clip.top < vh - 2 {
                return false;
            }
        }
        true
    }
}
