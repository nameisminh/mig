//! Notification-area (tray) icon with a right-click menu.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::HSTRING;

pub const WM_TRAY: u32 = WM_APP + 2;

pub const CMD_TOGGLE: usize = 1;
pub const CMD_NOTIF: usize = 2;
pub const CMD_AUTOSTART: usize = 3;
pub const CMD_QUIT: usize = 4;
pub const CMD_LANG_EN: usize = 5;
pub const CMD_LANG_VI: usize = 6;
pub const CMD_TASKBAR: usize = 8;
pub const CMD_CAPTURE: usize = 9;
pub const CMD_SETTINGS: usize = 10;
pub const CMD_SEND: usize = 11;
pub const CMD_FS_WINDOWED: usize = 12;
pub const CMD_FS_DYNAMIC: usize = 13;
pub const CMD_GLASS: usize = 14;
pub const CMD_DISCORD: usize = 15;
/// "Display" submenu: CMD_MON + index into MenuState::monitors.
pub const CMD_MON: usize = 100;
pub const CMD_EYE_STYLE: usize = 200; // + style index
pub const CMD_EYE_COLOR: usize = 220; // + color index
/// "Show over full-screen apps" submenu: CMD_FS_APP + index into MenuState::fs_apps.
pub const CMD_FS_APP: usize = 300;

pub struct MenuState {
    pub hidden: bool,
    pub notif: bool,
    pub autostart: bool,
    pub taskbar: bool,
    /// the island shows in screenshots and recordings
    pub capture: bool,
    /// (label, chosen) per monitor
    pub monitors: Vec<(String, bool)>,
    pub eye_style: usize,
    pub eye_color: usize,
    /// (name, the island stays up over it) per full-screen app seen lately
    pub fs_apps: Vec<(String, bool)>,
    /// a game in a window leaves the island up
    pub fs_windowed: bool,
    /// over a full-screen app the island drops in while something happens
    pub fs_dynamic: bool,
    /// the open panel is frosted glass over what is behind it
    pub glass: bool,
    /// the song playing shows on the Discord profile
    pub discord: bool,
}

fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    }
}

pub fn add(hwnd: HWND) {
    let mut nid = data(hwnd);
    nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = make_icon().unwrap_or_default();
    let tip: Vec<u16> = "mig".encode_utf16().collect();
    nid.szTip[..tip.len()].copy_from_slice(&tip);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn remove(hwnd: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
    }
}

/// Show the menu at the cursor; returns the chosen command (0 = none).
pub fn menu(hwnd: HWND, s: &MenuState) -> usize {
    use crate::i18n::{is_vi, tr};
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    let item = |m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str| unsafe {
        let _ = AppendMenuW(m, flags, id, &HSTRING::from(text));
    };
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        item(m, MF_STRING, CMD_TOGGLE, if s.hidden { tr("Show island", "Hiện island") } else { tr("Hide island", "Ẩn island") });
        item(m, MF_STRING, CMD_SETTINGS, tr("Settings…", "Cài đặt…"));
        item(m, MF_STRING, CMD_SEND, tr("Send files to the phone…", "Gửi file sang điện thoại…"));
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        item(m, MF_STRING | check(s.notif), CMD_NOTIF, tr("Show notifications", "Hiện thông báo"));
        item(m, MF_STRING | check(s.taskbar), CMD_TASKBAR, tr("Put island in the taskbar", "Đặt island trong taskbar"));
        item(m, MF_STRING | check(s.capture), CMD_CAPTURE, tr("Show in screenshots and recordings", "Hiện trong ảnh chụp và quay màn hình"));
        item(m, MF_STRING | check(s.glass), CMD_GLASS, tr("Frosted glass background (open island)", "Nền kính mờ khi mở island"));
        item(m, MF_STRING | check(s.discord), CMD_DISCORD, tr("Show the song on Discord", "Hiện bài đang nghe lên Discord"));
        item(m, MF_STRING | check(s.autostart), CMD_AUTOSTART, tr("Start with Windows", "Khởi động cùng Windows"));
        // games and full-screen apps hide the island: a game in a window may leave it up, a
        // full-screen one may let it drop in for a moment, and the apps ticked keep it up always
        if let Ok(fs) = CreatePopupMenu() {
            item(fs, MF_STRING | check(s.fs_windowed), CMD_FS_WINDOWED, tr("Show over windowed games", "Hiện khi game ở dạng cửa sổ"));
            item(fs, MF_STRING | check(s.fs_dynamic), CMD_FS_DYNAMIC, tr("Dynamic over full screen (pops up on news)", "Hiện kiểu dynamic khi toàn màn hình (có tin mới mới hiện)"));
            let _ = AppendMenuW(fs, MF_SEPARATOR, 0, None);
            item(fs, MF_STRING | MF_GRAYED, 0, tr("Always show over these apps:", "Luôn hiện trên các app này:"));
            if s.fs_apps.is_empty() {
                item(fs, MF_STRING | MF_GRAYED, 0, tr("Open a full-screen app first", "Mở một app toàn màn hình trước"));
            }
            for (i, (name, on)) in s.fs_apps.iter().enumerate() {
                item(fs, MF_STRING | check(*on), CMD_FS_APP + i, name);
            }
            let _ = AppendMenuW(m, MF_POPUP, fs.0 as usize, &HSTRING::from(tr("Games & full screen", "Game & toàn màn hình")));
        }
        if s.monitors.len() > 1 {
            if let Ok(mons) = CreatePopupMenu() {
                for (i, (label, on)) in s.monitors.iter().enumerate() {
                    item(mons, MF_STRING | check(*on), CMD_MON + i, label);
                }
                let _ = AppendMenuW(m, MF_POPUP, mons.0 as usize, &HSTRING::from(tr("Display", "Màn hình")));
            }
        }
        if let Ok(eyes) = CreatePopupMenu() {
            let names = crate::eyes::style_names();
            for i in crate::eyes::ORDER {
                item(eyes, MF_STRING | check(s.eye_style == i), CMD_EYE_STYLE + i, names[i]);
            }
            let _ = AppendMenuW(eyes, MF_SEPARATOR, 0, None);
            for (i, name) in crate::eyes::color_names().iter().enumerate() {
                item(eyes, MF_STRING | check(s.eye_color == i), CMD_EYE_COLOR + i, name);
            }
            let _ = AppendMenuW(m, MF_POPUP, eyes.0 as usize, &HSTRING::from(tr("Eyes", "Mắt")));
        }
        if let Ok(lang) = CreatePopupMenu() {
            item(lang, MF_STRING | check(!is_vi()), CMD_LANG_EN, "English");
            item(lang, MF_STRING | check(is_vi()), CMD_LANG_VI, "Tiếng Việt");
            let _ = AppendMenuW(m, MF_POPUP, lang.0 as usize, &HSTRING::from(tr("Language", "Ngôn ngữ")));
        }
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        item(m, MF_STRING, CMD_QUIT, tr("Quit", "Thoát"));
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, None, hwnd, None);
        let _ = DestroyMenu(m);
        cmd.0 as usize
    }
}

fn make_icon() -> Option<HICON> {
    unsafe {
        let size = GetSystemMetrics(SM_CXSMICON).max(16);
        let px = crate::draw::tray_icon_bgra(size as u32);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let color = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
        let mask = CreateBitmap(size, size, 1, 1, None);
        let info = ICONINFO {
            fIcon: true.into(),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        };
        let icon = CreateIconIndirect(&info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}
