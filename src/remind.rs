//! Reminders: a daily alarm (off out of the box; its time and name are the user's), a break
//! reminder every so many minutes of use, and a short to-do list. All kept in the settings file.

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

#[derive(Clone, Debug, PartialEq)]
pub struct Todo {
    pub text: String,
    pub done: bool,
}

/// The alarm: on, and minutes after midnight. Default: off, 07:00.
pub fn alarm() -> (bool, u32) {
    let on = reg::get_bool("AlarmOn", false);
    let at = reg::get_dword(reg::SETTINGS, "AlarmTime").unwrap_or(7 * 60) % (24 * 60);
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

/// What the alarm is for, as the user named it (click the name on the reminders tab to change it).
pub fn alarm_label() -> String {
    reg::get_string("AlarmLabel")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| crate::i18n::tr("Alarm", "Báo thức").into())
}

pub fn save_alarm_label(s: &str) {
    reg::set_string("AlarmLabel", s.trim());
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

/// When the next soft chime of the ringing alarm is due (None: not ringing).
static NEXT_CHIME: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
/// The alarm tune again every few seconds until it is stopped or snoozed.
const CHIME_EVERY: std::time::Duration = std::time::Duration::from_secs(5);
/// Snooze: minutes until it rings again.
pub const SNOOZE_MIN: u32 = 5;

/// Start or stop the alarm sound.
pub fn ring(on: bool) {
    *NEXT_CHIME.lock().unwrap() = on.then(std::time::Instant::now);
    if on {
        ring_tick();
    } else {
        unsafe {
            let _ = windows::Win32::Media::Audio::PlaySoundW(windows::core::PCWSTR::null(), None, Default::default());
        }
    }
}

/// While ringing: play the next chime when it is due. Call it every frame or so.
pub fn ring_tick() {
    // Debug: env ISLAND_MUTE keeps the alarm silent (screenshots)
    if std::env::var_os("ISLAND_MUTE").is_some() {
        return;
    }
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
    use windows::core::HSTRING;
    let mut next = NEXT_CHIME.lock().unwrap();
    let now = std::time::Instant::now();
    if !next.is_some_and(|t| now >= t) {
        return;
    }
    *next = Some(now + CHIME_EVERY);
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    unsafe {
        // an alarm tune that is hard to miss, then the softer sounds if it is missing
        let played = ["Alarm01.wav", "Windows Notify Calendar.wav", "chimes.wav", "Windows Notify System Generic.wav"].iter().any(|f| {
            let file = HSTRING::from(format!("{windir}\\Media\\{f}"));
            PlaySoundW(&file, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT).as_bool()
        });
        if !played {
            let _ = PlaySoundW(&HSTRING::from("SystemNotification"), None, SND_ALIAS | SND_ASYNC);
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
