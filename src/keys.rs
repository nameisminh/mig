//! What the user set up for keys and clicks: opt-in global hotkeys, what a
//! click / middle click / right click on the closed island does, and which buttons the Controls
//! tab shows in which order. All of it lives in settings.ini.

use std::sync::Mutex;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyNameTextW, GetKeyState, HOT_KEY_MODIFIERS, MAPVK_VK_TO_VSC, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
    MapVirtualKeyW, RegisterHotKey, UnregisterHotKey, VK_CONTROL, VK_F1, VK_F24, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};

use crate::i18n::tr;
use crate::reg;

// ---------------------------------------------------------------- hotkeys

/// Hotkey slots; RegisterHotKey's id is the slot + 1.
pub const HK_ASK: usize = 0;
pub const HK_TEXT: usize = 1;
pub const HK_MIC: usize = 2;
pub const HK_RECORD: usize = 22;
pub const HK_VOICE: usize = 23;
pub const HK_SNAP: usize = 26;
pub const HK_COLOR: usize = 27;
pub const HK_STAGE: usize = 28;
pub const HK_PAUSE: usize = 29;
pub const HK_AWAKE: usize = 30;
pub const HK_EJECT: usize = 31;
pub const HK_WIFI: usize = 32;
pub const HK_ONTOP: usize = 33;
pub const HK_NOISE: usize = 34;
pub const HOTKEYS: usize = 35;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shortcut {
    Island(Action),
    Previous,
    Speaker,
    VolumeUp,
    VolumeDown,
    Back5,
    Ahead5,
    Shuffle,
    Repeat,
    SwitchPlayer,
    Lyrics,
    Music,
    Files,
    Clipboard,
    Controls,
    Settings,
    ScreenRecording,
    VoiceNote,
    Annotate,
    PickColor,
    Stage,
    PauseRecording,
    KeepAwake,
    EjectUsb,
    WifiQr,
    OnTop,
    Noise,
}

pub const SHORTCUTS: [Shortcut; HOTKEYS] = [
    Shortcut::Island(Action::Ask), Shortcut::Island(Action::CopyText),
    Shortcut::Island(Action::MicMute), Shortcut::Speaker,
    Shortcut::Island(Action::PlayPause), Shortcut::Previous, Shortcut::Island(Action::NextTrack),
    Shortcut::Island(Action::Screenshot), Shortcut::Island(Action::Open),
    Shortcut::VolumeUp,
    Shortcut::VolumeDown,
    Shortcut::Back5,
    Shortcut::Ahead5,
    Shortcut::Shuffle,
    Shortcut::Repeat,
    Shortcut::SwitchPlayer,
    Shortcut::Lyrics,
    Shortcut::Music,
    Shortcut::Files,
    Shortcut::Clipboard,
    Shortcut::Controls,
    Shortcut::Settings,
    Shortcut::ScreenRecording,
    Shortcut::VoiceNote,
    Shortcut::Island(Action::Translate),
    Shortcut::Island(Action::ScanQr),
    Shortcut::Annotate,
    Shortcut::PickColor,
    Shortcut::Stage,
    Shortcut::PauseRecording,
    Shortcut::KeepAwake,
    Shortcut::EjectUsb,
    Shortcut::WifiQr,
    Shortcut::OnTop,
    Shortcut::Noise,
];

pub fn shortcut_for_message(id: usize, editing: bool, binding: impl FnOnce(usize) -> Hotkey) -> Option<Shortcut> {
    let slot = id.checked_sub(1)?;
    let action = *SHORTCUTS.get(slot)?;
    (!editing && binding(slot).vk != 0).then_some(action)
}

pub fn shortcut_name(slot: usize) -> &'static str {
    match SHORTCUTS[slot] {
        Shortcut::Island(action) => action.name(),
        Shortcut::VolumeUp => tr("Volume +5%", "Tăng âm lượng 5%"),
        Shortcut::VolumeDown => tr("Volume −5%", "Giảm âm lượng 5%"),
        Shortcut::Back5 => tr("Back 5 seconds", "Lùi 5 giây"),
        Shortcut::Ahead5 => tr("Forward 5 seconds", "Tiến 5 giây"),
        Shortcut::Shuffle => tr("Shuffle", "Trộn bài"),
        Shortcut::Repeat => tr("Cycle repeat", "Đổi chế độ lặp"),
        Shortcut::SwitchPlayer => tr("Switch player", "Đổi trình phát"),
        Shortcut::Lyrics => tr("Show / hide lyrics", "Hiện / ẩn lời bài hát"),
        Shortcut::Music => tr("Music panel", "Bảng nhạc"),
        Shortcut::Files => tr("File shelf", "Khay tệp"),
        Shortcut::Clipboard => tr("Clipboard", "Bảng tạm"),
        Shortcut::Controls => tr("Controls", "Điều khiển"),
        Shortcut::ScreenRecording => tr("Record screen", "Quay màn hình"),
        Shortcut::PauseRecording => tr("Pause / resume recording", "Tạm dừng / quay tiếp"),
        Shortcut::KeepAwake => tr("Keep awake", "Giữ máy không ngủ"),
        Shortcut::EjectUsb => tr("Eject USB safely", "Rút USB an toàn"),
        Shortcut::WifiQr => tr("Wi-Fi QR code", "Mã QR Wi-Fi"),
        Shortcut::OnTop => tr("Keep window on top", "Ghim cửa sổ lên trên"),
        Shortcut::Noise => tr("Rain and sea sounds", "Tiếng mưa, sóng biển"),
        Shortcut::VoiceNote => tr("Record voice", "Ghi âm"),
        Shortcut::Annotate => tr("Capture & annotate", "Chụp & chú thích"),
        Shortcut::PickColor => tr("Pick a color", "Hút màu"),
        Shortcut::Stage => tr("Full-screen lyrics", "Lời toàn màn hình"),
        Shortcut::Settings => tr("Open settings", "Mở cài đặt mig"),
        Shortcut::Previous => tr("Previous track", "Bài trước"),
        Shortcut::Speaker => tr("Mute / unmute sound", "Tắt / bật loa"),
    }
}

/// A key with its modifiers (MOD_* bits); vk 0 = no hotkey.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

impl Hotkey {
    pub const OFF: Hotkey = Hotkey { mods: 0, vk: 0 };
}

const DEFAULT: [Hotkey; HOTKEYS] = {
    let mut defaults=[Hotkey::OFF; HOTKEYS];
    defaults[HK_ASK]=Hotkey{mods:MOD_ALT.0,vk:0x20};
    defaults[HK_SNAP]=Hotkey{mods:MOD_ALT.0|MOD_SHIFT.0,vk:0x41};
    defaults[HK_COLOR]=Hotkey{mods:MOD_ALT.0|MOD_SHIFT.0,vk:0x43};
    defaults
};
const KEY_NAME: [&str; HOTKEYS] = [
    "HotkeyAsk", "HotkeyText", "HotkeyMic", "HotkeySound", "HotkeyPlay",
    "HotkeyPrevious", "HotkeyNext", "HotkeyScreenshot", "HotkeyOpen",
    "HotkeyVolumeUp",
    "HotkeyVolumeDown",
    "HotkeyBack5",
    "HotkeyAhead5",
    "HotkeyShuffle",
    "HotkeyRepeat",
    "HotkeySwitchPlayer",
    "HotkeyLyrics",
    "HotkeyMusic",
    "HotkeyFiles",
    "HotkeyClipboard",
    "HotkeyControls",
    "HotkeySettings", "HotkeyRecord", "HotkeyVoice", "HotkeyTranslate", "HotkeyScanQr", "HotkeySnap", "HotkeyColor", "HotkeyStage", "HotkeyPauseRecord", "HotkeyAwake", "HotkeyEject", "HotkeyWifiQr", "HotkeyOnTop", "HotkeyNoise",
];

static HOTKEY: Mutex<Option<[Hotkey; HOTKEYS]>> = Mutex::new(None);

/// The hotkey in a slot, saved as "mods,vk".
pub fn hotkey(slot: usize) -> Hotkey {
    let mut cell = HOTKEY.lock().unwrap();
    let all = cell.get_or_insert_with(|| {
        std::array::from_fn(|i| {
            reg::get_string(KEY_NAME[i])
                .and_then(|s| {
                    let (m, v) = s.split_once(',')?;
                    Some(Hotkey { mods: m.trim().parse().ok()?, vk: v.trim().parse().ok()? })
                })
                .unwrap_or(DEFAULT[i])
        })
    });
    all[slot]
}

pub fn save_hotkey(slot: usize, hk: Hotkey) {
    hotkey(slot);
    if let Some(all) = HOTKEY.lock().unwrap().as_mut() {
        all[slot] = hk;
    }
    reg::set_string(KEY_NAME[slot], &format!("{},{}", hk.mods, hk.vk));
}

/// Register a slot's hotkey with Windows (dropping whatever it had); false if another app holds it.
/// A registered hotkey, not a keyboard hook: nothing for anti-cheat to object to.
pub fn register(hwnd: HWND, slot: usize, hk: Hotkey) -> bool {
    let id = slot as i32 + 1;
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), id);
        hk.vk == 0 || RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(hk.mods) | MOD_NOREPEAT, hk.vk).is_ok()
    }
}

pub fn unregister(hwnd: HWND, slot: usize) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), slot as i32 + 1);
    }
}

/// "Ctrl + Alt + T"; "Off" for none.
pub fn name(hk: Hotkey) -> String {
    if hk.vk == 0 {
        return tr("Off", "Tắt").to_string();
    }
    let mut parts: Vec<String> = Vec::new();
    for (bit, n) in [(MOD_CONTROL.0, "Ctrl"), (MOD_ALT.0, "Alt"), (MOD_SHIFT.0, "Shift"), (MOD_WIN.0, "Win")] {
        if hk.mods & bit != 0 {
            parts.push(n.into());
        }
    }
    parts.push(key_name(hk.vk));
    parts.join(" + ")
}

fn key_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_string(),
        v if (VK_F1.0 as u32..=VK_F24.0 as u32).contains(&v) => format!("F{}", v - VK_F1.0 as u32 + 1),
        _ => unsafe {
            let mut sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
            // keys of the navigation block share scan codes with the number pad: mark them extended
            if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E) {
                sc |= 0x100;
            }
            let mut buf = [0u16; 32];
            let n = GetKeyNameTextW((sc << 16) as i32, &mut buf);
            if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("#{vk}") }
        },
    }
}

/// The key just pressed (vk) with the modifiers held now, as a hotkey: None for a modifier alone,
/// or for a plain key without Ctrl / Alt / Win (that would steal typing), F-keys aside.
pub fn from_press(vk: u32) -> Option<Hotkey> {
    let modifier = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, windows::Win32::UI::Input::KeyboardAndMouse::VK_LCONTROL,
        windows::Win32::UI::Input::KeyboardAndMouse::VK_RCONTROL, windows::Win32::UI::Input::KeyboardAndMouse::VK_LMENU,
        windows::Win32::UI::Input::KeyboardAndMouse::VK_RMENU, windows::Win32::UI::Input::KeyboardAndMouse::VK_LSHIFT,
        windows::Win32::UI::Input::KeyboardAndMouse::VK_RSHIFT];
    if modifier.iter().any(|m| m.0 as u32 == vk) {
        return None;
    }
    let down = |k: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    let mut mods = 0;
    if down(VK_CONTROL) {
        mods |= MOD_CONTROL.0;
    }
    if down(VK_MENU) {
        mods |= MOD_ALT.0;
    }
    if down(VK_SHIFT) {
        mods |= MOD_SHIFT.0;
    }
    if down(VK_LWIN) || down(VK_RWIN) {
        mods |= MOD_WIN.0;
    }
    shortcut_chord(mods, vk)
}

fn shortcut_chord(mods: u32, vk: u32) -> Option<Hotkey> {
    let fkey = (VK_F1.0 as u32..=VK_F24.0 as u32).contains(&vk);
    (fkey || mods & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) != 0).then_some(Hotkey { mods, vk })
}

// ---------------------------------------------------------------- clicks on the island

/// Ways to click the closed island.
pub const CLICK: usize = 0;
pub const MIDDLE: usize = 1;
pub const RIGHT: usize = 2;
pub const GESTURES: usize = 3;

/// What a click can do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Open,
    PlayPause,
    NextTrack,
    Ask,
    CopyText,
    Screenshot,
    MicMute,
    Nothing,
    /// read the text in a picked area and translate it
    Translate,
    /// read the QR code in a picked area
    ScanQr,
}

// (saved by place: a new action goes at the end)
pub const ACTIONS: [Action; 10] =
    [Action::Open, Action::PlayPause, Action::NextTrack, Action::Ask, Action::CopyText, Action::Screenshot, Action::MicMute, Action::Nothing, Action::Translate, Action::ScanQr];

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Action::Open => tr("Open panel", "Mở bảng"),
            Action::PlayPause => tr("Play / pause", "Phát / dừng nhạc"),
            Action::NextTrack => tr("Next track", "Bài tiếp"),
            Action::Ask => tr("Quick ask", "Hỏi nhanh"),
            Action::CopyText => tr("Copy text", "Copy chữ"),
            Action::Screenshot => tr("Screenshot", "Chụp màn hình"),
            Action::MicMute => tr("Mute mic", "Tắt / bật mic"),
            Action::Nothing => tr("Nothing", "Không làm gì"),
            Action::Translate => tr("Translate text", "Dịch chữ"),
            Action::ScanQr => tr("Scan QR code", "Quét mã QR"),
        }
    }
}

const GESTURE_KEY: [&str; GESTURES] = ["IslandClick", "IslandMiddle", "IslandRight"];
const GESTURE_DEFAULT: [Action; GESTURES] = [Action::Open, Action::Nothing, Action::Nothing];

static GESTURE: Mutex<Option<[Action; GESTURES]>> = Mutex::new(None);

pub fn gesture_name(g: usize) -> &'static str {
    match g {
        CLICK => tr("Click", "Bấm"),
        MIDDLE => tr("Middle click", "Bấm chuột giữa"),
        _ => tr("Right click", "Bấm chuột phải"),
    }
}

/// What gesture `g` on the closed island does.
pub fn action(g: usize) -> Action {
    let mut cell = GESTURE.lock().unwrap();
    let all = cell.get_or_insert_with(|| {
        let mut all: [Action; GESTURES] = std::array::from_fn(|i| {
            reg::get_dword(reg::SETTINGS, GESTURE_KEY[i])
                .and_then(|n| ACTIONS.get(n as usize).copied())
                .unwrap_or(GESTURE_DEFAULT[i])
        });
        // no click opening the panel locks the user out: the plain click opens it again
        if !all.contains(&Action::Open) {
            all[CLICK] = Action::Open;
            reg::set_dword(reg::SETTINGS, GESTURE_KEY[CLICK], 0);
        }
        all
    });
    all[g]
}

/// Set gesture `g` to `ACTIONS[i]`, unless that leaves no click opening the panel.
pub fn set_action(g: usize, i: usize) {
    let Some(act) = ACTIONS.get(i).copied() else { return };
    let others_open = (0..GESTURES).any(|o| o != g && action(o) == Action::Open);
    if !others_open && act != Action::Open {
        return;
    }
    reg::set_dword(reg::SETTINGS, GESTURE_KEY[g], i as u32);
    if let Some(all) = GESTURE.lock().unwrap().as_mut() {
        all[g] = act;
    }
}

// ---------------------------------------------------------------- Controls tab buttons

/// Buttons of the Controls tab, by id: volume, brightness, mic, dark mode, screenshot, record,
/// taskbar / top edge, timer, copy text, voice note, Wi-Fi, Bluetooth, each app's volume, timed shutdown,
/// keep awake, eject USB, pin a window on top.
pub const CONTROLS: usize = 17;

/// The user's order of the Controls buttons, saved as "0,1,...,9"; buttons added since it was saved
/// go at the end; anything else odd is the default order.
pub fn control_order() -> [u8; CONTROLS] {
    let mut order: [u8; CONTROLS] = std::array::from_fn(|i| i as u8);
    if let Some(s) = reg::get_string("ControlOrder") {
        let mut v: Vec<u8> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        // an order saved before a button was added: the new ones at the end
        for id in 0..CONTROLS as u8 {
            if !v.contains(&id) && v.iter().all(|n| (*n as usize) < CONTROLS) {
                v.push(id);
            }
        }
        let mut seen = v.clone();
        seen.sort();
        if seen == order {
            order.copy_from_slice(&v);
        }
    }
    order
}

pub fn save_control_order(order: &[u8; CONTROLS]) {
    let s: Vec<String> = order.iter().map(|g| g.to_string()).collect();
    reg::set_string("ControlOrder", &s.join(","));
}

/// Hidden Controls buttons, a bit each.
pub fn control_hidden() -> u32 {
    reg::get_dword(reg::SETTINGS, "ControlHidden").unwrap_or(0)
}

pub fn save_control_hidden(bits: u32) {
    reg::set_dword(reg::SETTINGS, "ControlHidden", bits);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opt_in_shortcuts() {
        assert_eq!(shortcut_chord(0, 0x79), Some(Hotkey { mods: 0, vk: 0x79 }));
        assert_eq!(shortcut_chord(0, b'A' as u32), None);
        assert_eq!(shortcut_chord(MOD_SHIFT.0, b'A' as u32), None);
        assert!(shortcut_chord(MOD_CONTROL.0, b'F' as u32).is_some());
        for slot in 0..HOTKEYS {
            assert!(!KEY_NAME[..slot].contains(&KEY_NAME[slot]));
            assert!(!SHORTCUTS[..slot].contains(&SHORTCUTS[slot]));
        }
    }

    #[test]
    fn capture_message_routing() {
        let binding = |slot| match slot {
            HK_RECORD => Hotkey { mods: 0, vk: 0x77 },
            HK_VOICE => Hotkey { mods: 0, vk: 0x78 },
            _ => Hotkey::OFF,
        };
        for (slot, action) in [(HK_RECORD, Shortcut::ScreenRecording), (HK_VOICE, Shortcut::VoiceNote)] {
            assert_eq!(shortcut_for_message(slot + 1, false, binding), Some(action));
            assert_eq!(shortcut_for_message(slot + 1, true, binding), None);
            assert_eq!(shortcut_for_message(slot + 1, false, |_| Hotkey::OFF), None);
        }
        for id in [0, HK_MIC + 1, HOTKEYS + 1, usize::MAX] {
            assert_eq!(shortcut_for_message(id, false, binding), None);
        }
    }

    #[test]
    #[ignore = "requires an interactive Windows session"]
    fn capture_hotkeys_register_and_release() {
        use windows::Win32::UI::WindowsAndMessaging::*;
        let hwnd = unsafe {
            CreateWindowExW(WINDOW_EX_STYLE::default(), windows::core::w!("STATIC"), None,
                WINDOW_STYLE::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None).unwrap()
        };
        for slot in [HK_RECORD, HK_VOICE] {
            let key = Hotkey { mods: MOD_CONTROL.0 | MOD_SHIFT.0, vk: VK_F24.0 as u32 - (slot - HK_RECORD) as u32 };
            assert!(register(hwnd, slot, key), "RegisterHotKey: {:?}", windows::core::Error::from_thread());
            unregister(hwnd, slot);
            assert!(register(hwnd, slot, key), "RegisterHotKey: {:?}", windows::core::Error::from_thread());
            unregister(hwnd, slot);
        }
        unsafe { DestroyWindow(hwnd).unwrap(); }
    }

    #[test]
    fn hotkey_names() {
        assert_eq!(DEFAULT[HK_ASK].vk, 0x20);
        assert!(DEFAULT[1..HK_SNAP].iter().all(|hk| *hk == Hotkey::OFF));
        assert_eq!(name(DEFAULT[HK_SNAP]), "Alt + Shift + A");
        assert_eq!(SHORTCUTS[HK_COLOR], Shortcut::PickColor);
        assert_eq!(SHORTCUTS[HK_RECORD], Shortcut::ScreenRecording);
        assert_eq!(SHORTCUTS[HK_VOICE], Shortcut::VoiceNote);
        assert_eq!(SHORTCUTS[HK_MIC], Shortcut::Island(Action::MicMute));
        assert_eq!(name(Hotkey { mods: 0, vk: 0x79 }), "F10");
        assert_eq!(name(Hotkey { mods: MOD_CONTROL.0 | MOD_ALT.0, vk: b'T' as u32 }), "Ctrl + Alt + T");
        assert_eq!(name(Hotkey { mods: MOD_SHIFT.0 | MOD_WIN.0, vk: VK_F1.0 as u32 + 4 }), "Shift + Win + F5");
        assert_eq!(name(Hotkey { mods: MOD_ALT.0, vk: b'7' as u32 }), "Alt + 7");
    }
}
