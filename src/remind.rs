//! Reminders: a daily alarm (23:00 "brush your teeth" out of the box), a break reminder
//! every so many minutes of use, and a short to-do list. All kept in the registry.

use crate::reg;

/// Break reminder choices, minutes (0 = off).
pub const BREAKS: [u32; 4] = [0, 30, 45, 60];
/// Alarm time step for the - / + buttons, minutes.
pub const ALARM_STEP: u32 = 5;
/// How long the alarm rings if nobody dismisses it.
pub const RING_SECS: u64 = 60;
pub const MAX_TODOS: usize = 30;

/// Segoe icons: alarm clock, eye (break), download (update), checklist (the tab).
pub const IC_ALARM: char = '\u{E823}';
pub const IC_EYE: char = '\u{E7B3}';
pub const IC_UPDATE: char = '\u{E896}';
pub const IC_TODO: char = '\u{E762}';

#[derive(Clone, Debug, PartialEq)]
pub struct Todo {
    pub text: String,
    pub done: bool,
}

/// The alarm: on, and minutes after midnight. Default: on, 23:00.
pub fn alarm() -> (bool, u32) {
    let on = reg::get_bool("AlarmOn", true);
    let at = reg::get_dword(reg::SETTINGS, "AlarmTime").unwrap_or(23 * 60) % (24 * 60);
    (on, at)
}

pub fn save_alarm(on: bool, at: u32) {
    reg::set_bool("AlarmOn", on);
    reg::set_dword(reg::SETTINGS, "AlarmTime", at % (24 * 60));
}

/// Minutes between break reminders (0 = off).
pub fn break_every() -> u32 {
    let v = reg::get_dword(reg::SETTINGS, "BreakEvery").unwrap_or(0);
    if BREAKS.contains(&v) { v } else { 0 }
}

pub fn save_break_every(m: u32) {
    reg::set_dword(reg::SETTINGS, "BreakEvery", m);
}

/// The to-do list: one item per line, "1\t" (done) or "0\t" before the text.
pub fn todos() -> Vec<Todo> {
    reg::get_string("Todos")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (flag, text) = l.split_once('\t')?;
            (!text.is_empty()).then(|| Todo { text: text.to_string(), done: flag == "1" })
        })
        .take(MAX_TODOS)
        .collect()
}

pub fn save_todos(list: &[Todo]) {
    let s: Vec<String> = list
        .iter()
        .map(|t| format!("{}\t{}", if t.done { 1 } else { 0 }, t.text.replace(['\t', '\n', '\r'], " ")))
        .collect();
    reg::set_string("Todos", &s.join("\n"));
}

pub fn alarm_label() -> &'static str {
    crate::i18n::tr("Brush your teeth", "Đánh răng")
}

pub fn stop_hint() -> &'static str {
    crate::i18n::tr("Click to stop", "Bấm để tắt")
}

pub fn break_label() -> &'static str {
    crate::i18n::tr("Rest your eyes, drink water", "Nghỉ mắt, uống nước")
}

pub fn break_state() -> &'static str {
    crate::i18n::tr("Look far 20 s", "Nhìn xa 20 giây")
}

pub fn update_label() -> &'static str {
    crate::i18n::tr("New version of mig", "Có bản mig mới")
}

/// "23:00"
pub fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

/// Start (looping) or stop the alarm sound.
pub fn ring(on: bool) {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_LOOP, SND_NODEFAULT};
    use windows::core::HSTRING;
    unsafe {
        if on {
            let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let file = HSTRING::from(format!("{windir}\\Media\\Alarm01.wav"));
            if !PlaySoundW(&file, None, SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT).as_bool() {
                // no alarm sound on this machine: the system's notification sound once
                let _ = PlaySoundW(&HSTRING::from("SystemNotification"), None, windows::Win32::Media::Audio::SND_ALIAS | SND_ASYNC);
            }
        } else {
            let _ = PlaySoundW(windows::core::PCWSTR::null(), None, Default::default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times() {
        assert_eq!(hhmm(23 * 60), "23:00");
        assert_eq!(hhmm(5), "00:05");
        assert_eq!(hhmm(24 * 60 + 65), "01:05");
    }
}
