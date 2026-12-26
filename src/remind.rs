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
    /// shown on the closed island (the note widget's place)
    pub pin: bool,
    /// when to remind of it once (seconds since 1970; 0: never): a short message on the
    /// island, not the alarm
    pub at: u64,
    /// ... and again, each time after
    pub every: crate::say_when::Every,
}

/// The "remind me" choices on a to-do, minutes from now; a click steps to the next.
pub const REMIND_IN: [u64; 3] = [15, 60, 180];

/// The next "remind me" from what is set now: off, then 15', 1h, 3h, then off again.
pub fn next_remind(at: u64, now: u64) -> u64 {
    let left = at.saturating_sub(now) / 60;
    // the choice it was set with is the smallest one not under what is left
    let cur = if at == 0 {
        None
    } else {
        REMIND_IN.iter().position(|m| *m >= left)
    };
    match cur.map_or(Some(0), |i| (i + 1 < REMIND_IN.len()).then_some(i + 1)) {
        Some(i) => now + REMIND_IN[i] * 60,
        None => 0,
    }
}

/// How long until it: "12'" , "1h05", "3 days".
pub fn left_text(at: u64, now: u64) -> String {
    let m = at.saturating_sub(now).div_ceil(60);
    if m >= 48 * 60 {
        format!("{} {}", m / (24 * 60), crate::i18n::tr("days", "ngày"))
    } else if m >= 60 {
        format!("{}h{:02}", m / 60, m % 60)
    } else {
        format!("{m}'")
    }
}

pub fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub const ALARM_COUNT: usize = 5;

// Older builds stored each alarm independently, without an explicit count.
fn slot_count(saved: u32, used: impl Fn(usize) -> bool) -> usize {
    let count = (saved as usize).clamp(1, ALARM_COUNT);
    (count..ALARM_COUNT)
        .rev()
        .find(|&i| used(i))
        .map_or(count, |i| i + 1)
}

pub fn load_count() -> usize {
    slot_count(
        reg::get_dword(reg::SETTINGS, "AlarmCount").unwrap_or(1),
        |slot| SLOT_KEYS.iter().any(|base| reg::get_string(&key(base, slot)).is_some()),
    )
}

pub fn add_slot(count: &mut usize) -> Option<usize> {
    if *count >= ALARM_COUNT {
        return None;
    }
    let slot = *count;
    *count += 1;
    Some(slot)
}

const SLOT_KEYS: [&str; 7] = ["AlarmOn", "AlarmTime", "AlarmLabel", "AlarmDelay", "AlarmTone", "AlarmRepeat", "AlarmStill"];

// The slots after `slot` move up one; the freed last one loses its keys (or it comes back
// through `load_count`). The only slot left is cleared instead. Returns the new count.
fn remove_slot_in(m: &mut std::collections::BTreeMap<String, String>, slot: usize, count: usize) -> usize {
    for i in slot..count {
        for base in SLOT_KEYS {
            match m.remove(&key(base, i + 1)).filter(|_| i + 1 < count) {
                Some(v) => m.insert(key(base, i), v),
                None => m.remove(&key(base, i)),
            };
        }
    }
    let count = count.saturating_sub(1).max(1);
    m.insert("AlarmCount".into(), count.to_string());
    count
}

pub fn remove_slot(slot: usize, count: usize) -> usize {
    reg::edit(|m| remove_slot_in(m, slot, count))
}

pub fn key(base: &str, slot: usize) -> String {
    if slot == 0 {
        base.into()
    } else {
        format!("{base}{}", slot + 1)
    }
}

#[derive(Clone, Copy)]
pub struct Alarm {
    pub repeat: u8, // Monday first, zero means once
    pub delay: u32,
    pub tone: usize,
    pub still: bool, // the words across the screen stand in the middle (else they run)
    pub on: bool,
    pub at: u32,
    fired: (u16, u16, u16),
    pub snooze: Option<std::time::Instant>,
    pending: bool,
}

impl Default for Alarm {
    fn default() -> Self {
        Self {
            on: false,
            at: 0,
            fired: (0, 0, 0),
            snooze: None,
            pending: false,
            repeat: 127,
            delay: 5,
            tone: 0,
            still: false,
        }
    }
}

pub const TONES: [&str; 4] = [
    "Alarm01.wav",
    "Alarm04.wav",
    "chimes.wav",
    "Windows Notify Calendar.wav",
];

impl Alarm {
    pub fn save_options(&self, slot: usize) {
        for (base, value) in [
            ("AlarmRepeat", self.repeat as u32),
            ("AlarmDelay", self.delay),
            ("AlarmTone", self.tone as u32),
            ("AlarmStill", self.still as u32),
        ] {
            reg::set_dword(reg::SETTINGS, &key(base, slot), value);
        }
    }

    pub fn remaining(
        &self,
        day: crate::calendar::Date,
        minute: u32,
        now: std::time::Instant,
    ) -> Option<u32> {
        if let Some(t) = self.snooze {
            return Some(t.saturating_duration_since(now).as_secs().div_ceil(60) as u32);
        }
        if !self.on || day.0 == 0 {
            return None;
        }
        let weekday = crate::calendar::weekday(day) as u32;
        (0..=7).find_map(|n| {
            if n == 0 && (minute > self.at || day == self.fired) {
                return None;
            }
            let allowed = self.repeat == 0 || self.repeat & (1 << ((weekday + n) % 7)) != 0;
            allowed.then(|| n * 1440 + self.at - minute)
        })
    }

    pub fn load(slot: usize) -> Self {
        Self {
            on: reg::get_bool(&key("AlarmOn", slot), false),
            repeat: reg::get_dword(reg::SETTINGS, &key("AlarmRepeat", slot))
                .unwrap_or(127)
                .min(127) as u8,
            delay: reg::get_dword(reg::SETTINGS, &key("AlarmDelay", slot))
                .filter(|v| matches!(v, 5 | 10 | 15))
                .unwrap_or(5),
            tone: reg::get_dword(reg::SETTINGS, &key("AlarmTone", slot)).unwrap_or(0) as usize
                % TONES.len(),
            still: reg::get_bool(&key("AlarmStill", slot), false),
            at: reg::get_dword(reg::SETTINGS, &key("AlarmTime", slot)).unwrap_or(420) % 1440,
            ..Self::default()
        }
    }

    pub fn set(&mut self, slot: usize, on: bool, at: u32) {
        if at != self.at {
            self.fired = (0, 0, 0);
        }
        if !on || at != self.at {
            self.pending = false;
            self.snooze = None;
        }
        self.on = on;
        self.at = at;
        reg::set_bool(&key("AlarmOn", slot), on);
        reg::set_dword(reg::SETTINGS, &key("AlarmTime", slot), at);
    }
}

// Remember every due slot even when another alarm occupies the banner.
pub fn next_alarm(
    alarms: &mut [Alarm],
    day: (u16, u16, u16),
    minute: Option<u32>,
    now: std::time::Instant,
    ringing: bool,
) -> Option<usize> {
    for alarm in alarms.iter_mut() {
        if alarm.on
            && day.0 > 0
            && (alarm.repeat == 0 || alarm.repeat & (1 << crate::calendar::weekday(day)) != 0)
            && minute == Some(alarm.at)
            && alarm.fired != day
        {
            alarm.fired = day;
            alarm.pending = true;
        }
        if alarm.snooze.is_some_and(|t| now >= t) {
            alarm.snooze = None;
            alarm.pending = true;
        }
    }
    if ringing {
        return None;
    }
    let slot = alarms.iter().position(|a| a.pending)?;
    alarms[slot].pending = false;
    if alarms[slot].repeat == 0 {
        alarms[slot].on = false;
    }
    Some(slot)
}

/// Minutes between break reminders (0 = off).
pub fn break_every() -> u32 {
    let v = reg::get_dword(reg::SETTINGS, "BreakEvery").unwrap_or(0);
    if BREAKS.contains(&v) { v } else { 0 }
}

pub fn save_break_every(m: u32) {
    reg::set_dword(reg::SETTINGS, "BreakEvery", m);
}

/// Minutes between the water and the stand-up reminders (0 = off); NUDGE_KEY names them.
pub const NUDGES: [u32; 5] = [0, 30, 45, 60, 90];
const NUDGE_KEY: [&str; 2] = ["WaterEvery", "StandEvery"];
pub const WATER: usize = 0;
pub const STAND: usize = 1;
pub const IC_WATER: char = '\u{EB42}';
pub const IC_STAND: char = '\u{E805}';

pub fn nudge_every(kind: usize) -> u32 {
    let v = reg::get_dword(reg::SETTINGS, NUDGE_KEY[kind]).unwrap_or(0);
    if NUDGES.contains(&v) { v } else { 0 }
}

pub fn save_nudge_every(kind: usize, m: u32) {
    reg::set_dword(reg::SETTINGS, NUDGE_KEY[kind], m);
}

/// What the reminder says: (title, what to do).
pub fn nudge_text(kind: usize) -> (&'static str, &'static str) {
    use crate::i18n::tr;
    if kind == WATER {
        (tr("Drink some water", "Uống nước nhé"), tr("A few sips", "Vài ngụm thôi"))
    } else {
        (tr("Stand up and stretch", "Đứng dậy vận động"), tr("Walk 2 min", "Đi lại 2 phút"))
    }
}

/// The to-do list: one item per line, "1\t" (done) or "0\t" before the text, then (newer)
/// "\t1" when pinned, "\t<when>" to remind of it and "\t<Every::code>" when that comes back.
pub fn todos() -> Vec<Todo> {
    reg::get_string("Todos")
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut f = l.split('\t');
            let (flag, text) = (f.next()?, f.next()?);
            let pin = f.next() == Some("1");
            let at = f.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let every = f.next().map(crate::say_when::Every::read).unwrap_or_default();
            (!text.is_empty()).then(|| Todo {
                text: text.to_string(),
                done: flag == "1",
                pin,
                at,
                every,
            })
        })
        .take(MAX_TODOS)
        .collect()
}

pub fn save_todos(list: &[Todo]) {
    let s: Vec<String> = list
        .iter()
        .map(|t| {
            format!(
                "{}\t{}\t{}\t{}\t{}",
                t.done as u8,
                t.text.replace(['\t', '\n', '\r'], " "),
                t.pin as u8,
                t.at,
                t.every.code()
            )
        })
        .collect();
    reg::set_string("Todos", &s.join("\n"));
}

/// What the alarm is for, as the user named it (click the name on the reminders tab to change it).
pub fn alarm_label(slot: usize) -> String {
    reg::get_string(&key("AlarmLabel", slot))
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| crate::i18n::tr("Alarm", "Báo thức").into())
}

pub fn save_alarm_label(slot: usize, s: &str) {
    reg::set_string(&key("AlarmLabel", slot), s.trim());
}

pub fn break_label() -> &'static str {
    crate::i18n::tr("Rest your eyes", "Nghỉ mắt")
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

/// Start or stop the alarm sound.
pub fn ring(on: bool, tone: usize) {
    *NEXT_CHIME.lock().unwrap() = on.then(std::time::Instant::now);
    if on {
        ring_tick(tone);
    } else {
        unsafe {
            let _ = windows::Win32::Media::Audio::PlaySoundW(
                windows::core::PCWSTR::null(),
                None,
                Default::default(),
            );
        }
    }
}

/// While ringing: play the next chime when it is due. Call it every frame or so.
pub fn ring_tick(tone: usize) {
    // Debug: env ISLAND_MUTE keeps the alarm silent (screenshots)
    if std::env::var_os("ISLAND_MUTE").is_some() {
        return;
    }
    use windows::Win32::Media::Audio::{
        PlaySoundW, SND_ALIAS, SND_ASYNC, SND_FILENAME, SND_NODEFAULT,
    };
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
        let played = [
            TONES[tone],
            "Windows Notify Calendar.wav",
            "chimes.wav",
            "Windows Notify System Generic.wav",
        ]
        .iter()
        .any(|f| {
            let file = HSTRING::from(format!("{windir}\\Media\\{f}"));
            PlaySoundW(&file, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT).as_bool()
        });
        if !played {
            let _ = PlaySoundW(
                &HSTRING::from("SystemNotification"),
                None,
                SND_ALIAS | SND_ASYNC,
            );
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

#[cfg(test)]
mod alarm_tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn alarm_repeat_once_and_remaining() {
        let now = Instant::now();
        let mut a = [Alarm {
            on: true,
            at: 420,
            repeat: 1,
            ..Alarm::default()
        }];
        let sun = (2026, 12, 20);
        assert_eq!(a[0].remaining(sun, 421, now), Some(1439));
        assert_eq!(next_alarm(&mut a, sun, Some(420), now, false), None);
        assert_eq!(
            next_alarm(&mut a, (2026, 12, 21), Some(420), now, false),
            Some(0)
        );
        assert_eq!(a[0].remaining((2026, 12, 21), 420, now), Some(10080));
        a[0].repeat = 0;
        assert_eq!(
            next_alarm(&mut a, (2026, 12, 22), Some(420), now, false),
            Some(0)
        );
        assert!(!a[0].on);
        a[0].snooze = Some(now);
        assert_eq!(
            next_alarm(&mut a, (2026, 12, 22), Some(430), now, false),
            Some(0)
        );
        assert_eq!(
            next_alarm(&mut a, (2026, 12, 23), Some(420), now, false),
            None
        );
    }

    #[test]
    fn alarm_add_and_restore() {
        let mut count = slot_count(0, |_| false);
        assert_eq!(count, 1);
        for slot in 1..5 {
            assert_eq!(add_slot(&mut count), Some(slot));
            assert_eq!(slot_count(count as u32, |_| false), slot + 1);
        }
        assert_eq!(add_slot(&mut count), None);
        assert_eq!(count, 5);
        assert_eq!(slot_count(1, |slot| slot == 3), 4);
        assert_eq!(slot_count(99, |_| false), 5);
    }

    #[test]
    fn alarm_remove_shifts_names_and_times() {
        let mut m = std::collections::BTreeMap::new();
        for i in 0..3 {
            m.insert(key("AlarmLabel", i), format!("n{i}"));
            m.insert(key("AlarmTime", i), format!("{i}"));
        }
        m.insert(key("AlarmOn", 2), "1".into());
        assert_eq!(remove_slot_in(&mut m, 0, 3), 2);
        assert_eq!(m.get("AlarmLabel").unwrap(), "n1");
        assert_eq!(m.get("AlarmLabel2").unwrap(), "n2");
        assert_eq!(m.get("AlarmOn2").unwrap(), "1");
        assert!(m.get("AlarmOn").is_none());
        assert!(m.keys().all(|k| !k.ends_with('3')));
        // the last one: cleared back to a new alarm, still one slot
        assert_eq!(remove_slot_in(&mut m, 1, 2), 1);
        assert_eq!(remove_slot_in(&mut m, 0, 1), 1);
        assert!(m.keys().all(|k| k == "AlarmCount"));
        assert_eq!(slot_count(1, |s| m.contains_key(&key("AlarmTime", s))), 1);
    }

    #[test]
    fn alarm_keys_keep_original_slot() {
        for base in ["AlarmOn", "AlarmTime", "AlarmLabel"] {
            assert_eq!(key(base, 0), base);
            for slot in 1..ALARM_COUNT {
                assert_eq!(key(base, slot), format!("{base}{}", slot + 1));
            }
        }
    }

    #[test]
    fn alarm_queue_survives_minute_change_and_repeats_next_day() {
        let now = Instant::now();
        let day = (2026, 12, 17);
        let mut a = [Alarm::default(); ALARM_COUNT];
        a[0].on = true;
        a[4].on = true;
        assert_eq!(next_alarm(&mut a, day, Some(0), now, false), Some(0));
        assert_eq!(next_alarm(&mut a, day, Some(0), now, true), None);
        assert_eq!(next_alarm(&mut a, day, Some(1), now, false), Some(4));
        assert_eq!(next_alarm(&mut a, day, Some(0), now, false), None);
        assert_eq!(
            next_alarm(&mut a, (2026, 12, 18), Some(0), now, false),
            Some(0)
        );
    }

    #[test]
    fn alarm_snooze_is_independent() {
        let now = Instant::now();
        let day = (2026, 12, 17);
        let mut a = [Alarm::default(); ALARM_COUNT];
        a[2].on = true;
        a[2].snooze = Some(now + Duration::from_secs(300));
        a[1].on = true;
        a[1].at = 420;
        assert_eq!(next_alarm(&mut a, day, Some(420), now, false), Some(1));
        assert_eq!(
            next_alarm(
                &mut a,
                day,
                Some(425),
                now + Duration::from_secs(300),
                false
            ),
            Some(2)
        );
        assert!(a[2].snooze.is_none());
    }
}
