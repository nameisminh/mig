//! Keep the window being worked in above all the others, and let it go again: Windows' own
//! "topmost", set from outside. Nothing is kept here; the window itself says whether it is.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::UI::WindowsAndMessaging::*;


/// An app's own window (not mig's, the desktop, the taskbar, or a menu).
pub fn is_app(h: HWND) -> bool {
    unsafe {
        if h.is_invalid() || !IsWindowVisible(h).as_bool() || GetAncestor(h, GA_ROOT) != h {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 || pid == std::process::id() || WINDOW_EX_STYLE(GetWindowLongW(h, GWL_EXSTYLE) as u32).contains(WS_EX_NOACTIVATE) {
            return false;
        }
        // (a Store app put away, or on another desktop)
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as _, 4);
        let mut buf = [0u16; 64];
        let n = GetClassNameW(h, &mut buf).max(0) as usize;
        let class = String::from_utf16_lossy(&buf[..n]);
        // (its size and place are the shell's own: the desktop, the taskbars, Start, Alt + Tab)
        cloaked == 0 && !matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow") && !title(h).is_empty()
    }
}

/// What its title bar says.
pub fn title(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n]).trim().to_string()
}

pub fn pinned(h: HWND) -> bool {
    WINDOW_EX_STYLE(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32).contains(WS_EX_TOPMOST)
}

/// For the Controls button: the window's title, and whether it is pinned. None: no such window.
pub fn look(h: HWND) -> Option<(String, bool)> {
    is_app(h).then(|| (title(h), pinned(h)))
}

/// Pin the window, or let it go: whether it is pinned now. None: Windows refused (the app runs as
/// administrator and mig does not).
pub fn toggle(h: HWND) -> Option<bool> {
    let was = pinned(h);
    let after = if was { HWND_NOTOPMOST } else { HWND_TOPMOST };
    let _ = unsafe { SetWindowPos(h, Some(after), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    let now = pinned(h);
    (now != was).then_some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand, on a desktop with a window open: the apps are found, the shell is not (nothing is changed).
    #[test]
    #[ignore]
    fn finds_the_apps_windows() {
        let find = |class| unsafe { FindWindowW(class, None) }.unwrap_or_default();
        for shell in [windows::core::w!("Progman"), windows::core::w!("Shell_TrayWnd")] {
            assert!(!find(shell).is_invalid() && !is_app(find(shell)));
        }
        let (mut h, mut n) = (unsafe { GetTopWindow(None) }.unwrap(), 0);
        while !h.is_invalid() {
            n += is_app(h) as u32;
            h = unsafe { GetWindow(h, GW_HWNDNEXT) }.unwrap_or_default();
        }
        println!("{n} windows");
        assert!(n > 0);
    }

    #[test]
    fn pins_and_lets_go() {
        let h = unsafe { CreateWindowExW(WS_EX_NOACTIVATE, windows::core::w!("STATIC"), windows::core::w!("mig test"), WS_POPUP, 0, 0, 10, 10, None, None, None, None) }.unwrap();
        assert!(!is_app(h), "hidden, and mig's own");
        // with a game in front, Windows quietly lets no window of another program above it
        let _ = unsafe { SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        if !pinned(h) {
            println!("not now: no window may be pinned while that app is in front");
            return;
        }
        let _ = unsafe { SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
        assert_eq!(title(h), "mig test");
        assert!(!pinned(h));
        assert_eq!((toggle(h), pinned(h)), (Some(true), true));
        assert_eq!((toggle(h), pinned(h)), (Some(false), false));
        unsafe { DestroyWindow(h).unwrap() };
        assert!(!is_app(h) && look(h).is_none() && toggle(h).is_none());
    }
}
