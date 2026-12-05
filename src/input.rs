//! Synthetic keyboard / mouse input (SendInput). Used by the quick controls and the phone remote.
//! No hooks are installed, so it does not interfere with anti-cheat software.

use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn send(inputs: &[INPUT]) {
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}

fn key_input(vk: u16, up: bool) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    // keys that live on the extended part of the keyboard
    if matches!(vk, 0x21..=0x2E | 0x5B | 0x5C | 0xA3 | 0xA5 | 0xAD..=0xB3) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), dwFlags: flags, ..Default::default() } },
    }
}

/// Press the keys in order, then release them in reverse (e.g. [VK_LWIN, VK_SHIFT, 'R']).
pub fn combo(vks: &[u16]) {
    let mut v: Vec<INPUT> = vks.iter().map(|&k| key_input(k, false)).collect();
    v.extend(vks.iter().rev().map(|&k| key_input(k, true)));
    send(&v);
}

pub fn key(vk: u16) {
    combo(&[vk]);
}

/// Type text as Unicode characters (works for Vietnamese regardless of the keyboard layout).
pub fn text(s: &str) {
    let mut v = Vec::new();
    for u in s.encode_utf16() {
        if u == '\n' as u16 {
            v.push(key_input(VK_RETURN.0, false));
            v.push(key_input(VK_RETURN.0, true));
            continue;
        }
        for up in [false, true] {
            v.push(INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wScan: u,
                        dwFlags: KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                        ..Default::default()
                    },
                },
            });
        }
    }
    send(&v);
}

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) {
    send(&[INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, ..Default::default() } },
    }]);
}

pub fn mouse_move(dx: i32, dy: i32) {
    mouse(dx, dy, 0, MOUSEEVENTF_MOVE);
}

/// button: 0 = left, 1 = right, 2 = middle
pub fn click(button: u8) {
    let (d, u) = match button {
        1 => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        2 => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };
    mouse(0, 0, 0, d);
    mouse(0, 0, 0, u);
}

pub fn button(down: bool) {
    mouse(0, 0, 0, if down { MOUSEEVENTF_LEFTDOWN } else { MOUSEEVENTF_LEFTUP });
}

/// Positive = scroll up.
pub fn scroll(dy: i32) {
    mouse(0, 0, dy, MOUSEEVENTF_WHEEL);
}
