//! Suggestions: now and then the island points at something mig can do that is still off,
//! and a click opens the settings page where it is turned on. At most one a day, each one
//! only once, never while the user is busy with the island; and it can be turned off.

use crate::i18n::tr;
use crate::reg;

/// The tips, in the order they are offered: icon, title, the call to click (short: it sits beside
/// the title on the island), where a click goes: a settings page, or an island tab (TAB | tab).
pub const TIPS: [(char, (&str, &str), (&str, &str), u8); 8] = [
    (crate::remind::IC_EYE, ("Break reminder", "Nhắc nghỉ mắt"), ("Click to turn on", "Bấm để bật"), crate::panel::SP_ALARM),
    ('\u{ECA5}', ("Widgets", "Widget"), ("Click to pin one", "Bấm để ghim"), crate::panel::SP_WIDGETS),
    (crate::remind::IC_ALARM, ("Alarm", "Báo thức"), ("Click to set one", "Bấm để đặt giờ"), crate::panel::SP_ALARM),
    ('\u{E7E8}', ("Start with Windows", "Mở cùng Windows"), ("Click to turn on", "Bấm để bật"), 0),
    ('\u{E72C}', ("Reopen after a crash", "Tự mở lại khi lỗi"), ("Click to turn on", "Bấm để bật"), 0),
    ('\u{E8B8}', ("Mirror: blur behind you", "Gương: làm mờ nền"), ("Click to try", "Bấm để thử"), TAB | crate::panel::T_MIRROR),
    ('\u{E8EA}', ("Phone remote", "Điều khiển bằng điện thoại"), ("Click to set up", "Bấm để cài"), crate::panel::SP_PHONE),
    ('\u{E7E8}', ("Shutdown timer", "Hẹn giờ tắt máy"), ("Click to set", "Bấm để đặt"), TAB | crate::panel::T_CONTROLS),
];

/// The first-run tour, one card after another on the island: icon, title, what to do.
pub const TOUR: [(char, (&str, &str), (&str, &str)); 4] = [
    ('\u{E7C9}', ("Hi, I'm mig", "Chào bạn, mình là mig"), ("Click me to open", "Bấm vào mình để mở bảng")),
    ('\u{E7C2}', ("Move me", "Dời chỗ"), ("Hold and drag sideways", "Giữ và kéo sang ngang")),
    ('\u{E713}', ("In the taskbar", "Vào taskbar"), ("Quick controls → Taskbar", "Tab Điều khiển → Taskbar")),
    ('\u{E8EA}', ("Phone remote", "Điện thoại làm remote"), ("Phone tab → scan the QR", "Tab Điện thoại → quét QR")),
];

/// In TIPS' last field: an island tab, not a settings page.
pub const TAB: u8 = 0x80;

/// No tip in the first minutes after mig starts.
pub const FIRST_AFTER_SECS: u64 = 15 * 60;
/// At least this long between two tips.
const EVERY_SECS: i64 = 24 * 3600;

pub fn enabled() -> bool {
    reg::get_bool("Tips", true)
}

pub fn set(on: bool) {
    reg::set_bool("Tips", on);
}

/// The next tip to show now, given which tips are already on (`on[i]`: TIPS[i] needs no tip),
/// or None (turned off, one shown lately, or nothing left to suggest).
pub fn next(on: &[bool; TIPS.len()], now: i64) -> Option<usize> {
    if !enabled() {
        return None;
    }
    let last = reg::get_string("TipLast").and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
    let seen = reg::get_dword(reg::SETTINGS, "TipsSeen").unwrap_or(0);
    pick(on, seen, last, now)
}

fn pick(on: &[bool; TIPS.len()], seen: u32, last: i64, now: i64) -> Option<usize> {
    if now - last < EVERY_SECS {
        return None;
    }
    (0..TIPS.len()).find(|&i| !on[i] && seen & (1 << i) == 0)
}

/// Remember that tip `i` was shown: it does not come again, and no other tip today.
pub fn shown(i: usize, now: i64) {
    let seen = reg::get_dword(reg::SETTINGS, "TipsSeen").unwrap_or(0);
    reg::set_dword(reg::SETTINGS, "TipsSeen", seen | 1 << i);
    reg::set_string("TipLast", &now.to_string());
}

pub fn title(i: usize) -> &'static str {
    tr(TIPS[i].1 .0, TIPS[i].1 .1)
}

pub fn call(i: usize) -> &'static str {
    tr(TIPS[i].2 .0, TIPS[i].2 .1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tip_skips_what_is_on_or_seen_and_waits_a_day() {
        let none = [false; TIPS.len()];
        assert_eq!(pick(&none, 0, 0, 100_000), Some(0));
        let mut on = none;
        on[0] = true;
        assert_eq!(pick(&on, 0, 0, 100_000), Some(1));
        assert_eq!(pick(&none, 0b11, 0, 100_000), Some(2));
        // one shown an hour ago: none now
        assert_eq!(pick(&none, 0, 100_000 - 3600, 100_000), None);
        // all on or seen: nothing left
        assert_eq!(pick(&[true; TIPS.len()], 0, 0, 100_000), None);
        assert_eq!(pick(&none, 0xFF, 0, 100_000), None);
    }
}
