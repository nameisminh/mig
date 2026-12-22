//! A Google or Outlook calendar, read from its private iCal link (Settings → Alarms): fetched
//! every 15 minutes, and 5 minutes before an event starts the island says so. Read only; the
//! link stays in the settings file and goes nowhere but to the calendar's own server.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::events::{Event, emit};

pub const KEY: &str = "IcalUrl";
/// the text field's id (panel::widget::edit_text)
pub const EDIT: u8 = 93;
/// how long before an event the island tells (s)
pub const AHEAD: i64 = 5 * 60;

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// when it starts (Unix s), and its day where it was written (for weekly repeats)
    pub start: i64,
    pub weekday: u16,
    pub title: String,
    pub repeat: Option<Repeat>,
    /// the series it belongs to, and the times of it that were deleted or moved
    pub uid: String,
    pub skip: Vec<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Repeat {
    /// days between, for a daily one; weeks between, for a weekly one
    pub weekly: bool,
    pub every: i64,
    /// days of the week (Monday = bit 0); 0 = the day it started on
    pub days: u8,
    pub until: Option<i64>,
}

/// The calendar was read, and the last error.
static STATUS: Mutex<(bool, Option<String>)> = Mutex::new((false, None));
static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());

pub fn url() -> String {
    crate::reg::get_string(KEY).unwrap_or_default()
}

/// What the settings page shows: events today (None before the first read), the last error.
pub fn status() -> (Option<usize>, Option<String>) {
    let (read, err) = STATUS.lock().unwrap().clone();
    let count = || {
        let (from, to) = day_of(crate::ai::unix_now());
        occurrences(&ITEMS.lock().unwrap(), from, to).len()
    };
    (read.then(count), err)
}

/// The computer's own day `t` falls in, as `occurrences` wants it: (just before it, its last second).
fn day_of(t: i64) -> (i64, i64) {
    let start = t - (t + local_offset(t)).rem_euclid(86400);
    (start - 1, start + 86399)
}

/// The events of a month: the day each falls on here, when it starts, its title.
pub fn month(y: u16, m: u16) -> Vec<(crate::calendar::Date, i64, String)> {
    let items = ITEMS.lock().unwrap();
    if items.is_empty() {
        return Vec::new();
    }
    let first = crate::widgets::days_from_civil(y.into(), m.into(), 1);
    let from = first * 86400 - local_offset(first * 86400);
    let to = from + crate::calendar::days(y, m) as i64 * 86400;
    occurrences(&items, from - 1, to - 1)
        .into_iter()
        .map(|(t, title)| ((y, m, ((t - from) / 86400 + 1) as u16), t, title))
        .collect()
}

/// Fetch and check in the background, for as long as mig runs.
pub fn spawn() {
    std::thread::spawn(|| {
        let mut told: HashSet<(i64, String)> = HashSet::new();
        let mut fetched: Option<(String, Instant)> = None;
        loop {
            let link = url();
            if fetched.as_ref().is_some_and(|(u, _)| *u != link) {
                // another calendar: nothing of the last one is told
                ITEMS.lock().unwrap().clear();
                *STATUS.lock().unwrap() = (false, None);
            }
            // (no network yet, as after a sleep: again soon)
            let failed = STATUS.lock().unwrap().1.is_some();
            let stale = fetched.as_ref().is_none_or(|(u, at)| *u != link || at.elapsed() >= Duration::from_secs(if failed { 60 } else { 15 * 60 }));
            if link.trim().is_empty() {
                ITEMS.lock().unwrap().clear();
                *STATUS.lock().unwrap() = (false, None);
                fetched = None;
            } else if stale {
                let res = fetch(&link);
                fetched = Some((link, Instant::now()));
                *STATUS.lock().unwrap() = match res {
                    Ok(items) => {
                        *ITEMS.lock().unwrap() = items;
                        (true, None)
                    }
                    Err(e) => (false, Some(e)),
                };
                emit(Event::Redraw);
            }
            let now = crate::ai::unix_now();
            for (start, title) in occurrences(&ITEMS.lock().unwrap(), now, now + AHEAD) {
                if told.insert((start, title.clone())) {
                    emit(Event::CalendarSoon { title, start });
                }
            }
            told.retain(|(s, _)| *s > now - 3600);
            std::thread::sleep(Duration::from_secs(30));
        }
    });
}

fn fetch(link: &str) -> Result<Vec<Item>, String> {
    let link = link.trim();
    let link = match link.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => link.to_string(),
    };
    if !link.starts_with("https://") && !link.starts_with("http://") {
        return Err(crate::i18n::tr("Not a link", "Không phải link").into());
    }
    match crate::net::get(&link) {
        Some((200, body)) if body.contains("BEGIN:VCALENDAR") => Ok(parse(&body)),
        Some((200, _)) => Err(crate::i18n::tr("Not an iCal link", "Không phải link iCal").into()),
        Some((code, _)) => Err(format!("HTTP {code}")),
        None => Err(crate::i18n::tr("No connection", "Không kết nối được").into()),
    }
}

/// The events of an .ics file. All-day events are left out (nothing to warn about).
pub fn parse(text: &str) -> Vec<Item> {
    // long lines go on in lines that start with a space or a tab
    let mut lines: Vec<String> = Vec::new();
    for l in text.lines() {
        match (l.strip_prefix(' ').or_else(|| l.strip_prefix('\t')), lines.last_mut()) {
            (Some(more), Some(last)) => last.push_str(more),
            _ => lines.push(l.to_string()),
        }
    }
    let mut out: Vec<Item> = Vec::new();
    // one time of a series changed or cancelled: (the series, the time it was to be)
    let mut moved: Vec<(String, i64)> = Vec::new();
    let mut cur: Option<Draft> = None;
    let mut alarm = false;
    for l in &lines {
        let Some((name, value)) = split_value(l) else { continue };
        let (key, params) = name.split_once(';').unwrap_or((name, ""));
        let date_only = params.contains("VALUE=DATE") && !params.contains("DATE-TIME");
        match (key, &mut cur) {
            ("BEGIN", _) if value == "VEVENT" => cur = Some(Draft::default()),
            // an event's own reminder has a title and times of its own
            ("BEGIN", _) if value == "VALARM" => alarm = true,
            ("END", _) if value == "VALARM" => alarm = false,
            _ if alarm => {}
            ("END", Some(_)) if value == "VEVENT" => {
                let Some(d) = cur.take() else { continue };
                if let Some(at) = d.instead_of {
                    moved.push((d.uid.clone(), at));
                }
                if let (Some((start, weekday)), false) = (d.start, d.cancelled) {
                    out.push(Item { start, weekday, title: d.title, repeat: d.repeat, uid: d.uid, skip: d.skip });
                }
            }
            ("DTSTART", Some(e)) => e.start = time(value, date_only),
            ("SUMMARY", Some(e)) => e.title = value.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ").replace("\\N", " ").replace("\\\\", "\\"),
            ("RRULE", Some(e)) => e.repeat = rule(value),
            ("UID", Some(e)) => e.uid = value.to_string(),
            ("EXDATE", Some(e)) => e.skip.extend(value.split(',').filter_map(|v| time(v, date_only)).map(|t| t.0)),
            ("RECURRENCE-ID", Some(e)) => e.instead_of = time(value, date_only).map(|t| t.0),
            ("STATUS", Some(e)) if value == "CANCELLED" => e.cancelled = true,
            _ => {}
        }
    }
    for (uid, at) in moved {
        for it in out.iter_mut().filter(|i| i.repeat.is_some() && i.uid == uid) {
            it.skip.push(at);
        }
    }
    out
}

/// An event being read.
#[derive(Default)]
struct Draft {
    start: Option<(i64, u16)>,
    title: String,
    repeat: Option<Repeat>,
    uid: String,
    skip: Vec<i64>,
    /// it replaces the series' time that was to be then
    instead_of: Option<i64>,
    cancelled: bool,
}

/// "NAME;PARAM=...:value" at its colon (one inside quotes, like TZID="(UTC+07:00) Hanoi", is not it).
fn split_value(l: &str) -> Option<(&str, &str)> {
    let mut quoted = false;
    let at = l.bytes().position(|b| {
        quoted ^= b == b'"';
        b == b':' && !quoted
    })?;
    Some((&l[..at], &l[at + 1..]))
}

/// "20261221T090000Z" (UTC) or "20261221T090000" (local), as Unix s and its weekday; None for
/// a date alone.
// shortcut: a time with its own TZID is taken as this computer's local time (a calendar is
// usually in the zone of the one reading it); upgrade if people meet across zones.
fn time(v: &str, date_only: bool) -> Option<(i64, u16)> {
    let num = |a: usize, b: usize| v.get(a..b)?.parse::<u16>().ok();
    let (y, m, d) = (num(0, 4)?, num(4, 6)?, num(6, 8)?);
    if date_only || v.len() < 15 {
        return None;
    }
    let (hh, mm, ss) = (num(9, 11)?, num(11, 13)?, num(13, 15)?);
    let wd = crate::calendar::weekday((y, m, d));
    let utc = crate::widgets::days_from_civil(y.into(), m.into(), d.into()) * 86400 + hh as i64 * 3600 + mm as i64 * 60 + ss as i64;
    Some((if v.ends_with('Z') { utc } else { utc - local_offset(utc) }, wd))
}

/// How far ahead of UTC the computer's clock is at (about) that time (s).
fn local_offset(at: i64) -> i64 {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft = (at + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return 0;
        }
    }
    let secs = |t: &SYSTEMTIME| crate::widgets::days_from_civil(t.wYear.into(), t.wMonth.into(), t.wDay.into()) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60;
    secs(&local) - secs(&utc)
}

/// The time of day `t` (Unix s) shows on this computer, "09:00".
pub fn hhmm(t: i64) -> String {
    let s = (t + local_offset(t)).rem_euclid(86400);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

/// FREQ=DAILY / WEEKLY with INTERVAL, BYDAY and UNTIL. Other repeats (monthly, yearly) and
/// COUNT are not followed: only their first time is.
fn rule(v: &str) -> Option<Repeat> {
    let mut r = Repeat { weekly: false, every: 1, days: 0, until: None };
    let mut freq = false;
    for part in v.split(';') {
        let (k, val) = part.split_once('=')?;
        match k {
            "FREQ" => {
                freq = matches!(val, "DAILY" | "WEEKLY");
                r.weekly = val == "WEEKLY";
            }
            "INTERVAL" => r.every = val.parse().ok().filter(|n| *n > 0)?,
            "BYDAY" => {
                for d in val.split(',') {
                    let i = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|n| d.ends_with(n))?;
                    r.days |= 1 << i;
                }
            }
            "UNTIL" => r.until = time(val, false).map(|t| t.0).or_else(|| time(&format!("{}T235959", val.get(0..8)?), false).map(|t| t.0)),
            "COUNT" => return None,
            _ => {}
        }
    }
    freq.then_some(r)
}

/// The events starting in (from, to], as (start, title), soonest first.
pub fn occurrences(items: &[Item], from: i64, to: i64) -> Vec<(i64, String)> {
    let mut out = Vec::new();
    for it in items {
        match it.repeat {
            None => {
                if it.start > from && it.start <= to {
                    out.push((it.start, it.title.clone()));
                }
            }
            Some(r) => {
                // shortcut: steps of 24 h, so a repeat crossing a daylight-saving change is an hour off
                let first = ((from - it.start) / 86400 - 1).max(0);
                let last = (to - it.start) / 86400 + 1;
                for d in first..=last {
                    let t = it.start + d * 86400;
                    if t <= from || t > to || it.skip.contains(&t) || r.until.is_some_and(|u| t > u) {
                        continue;
                    }
                    let wd = (it.weekday as i64 + d) % 7;
                    let ok = if r.weekly {
                        let week = (d + it.weekday as i64) / 7;
                        week % r.every == 0 && if r.days == 0 { d % 7 == 0 } else { r.days & (1 << wd) != 0 }
                    } else {
                        d % r.every == 0
                    };
                    if ok {
                        out.push((t, it.title.clone()));
                    }
                }
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261221T090000Z\r\nSUMMARY:Họp nhóm\\, tuần\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261222\r\nSUMMARY:Cả ngày\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261201T020000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nSUMMARY:Stand\r\n  up\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261221T100000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Huỷ\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn reads_events_and_weekly_repeats() {
        let items = parse(ICS);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, "Họp nhóm, tuần");
        assert_eq!(items[1].title, "Stand up");
        // 1 Dec 2026 was a Tuesday: the series falls on Mondays and Wednesdays
        assert_eq!(items[1].weekday, 1);
        let mon = crate::widgets::days_from_civil(2026, 12, 21) * 86400; // a Monday
        let day = occurrences(&items, mon, mon + 86400);
        assert_eq!(day, vec![(mon + 2 * 3600, "Stand up".to_string()), (mon + 9 * 3600, "Họp nhóm, tuần".to_string())]);
        let tue = occurrences(&items, mon + 86400, mon + 2 * 86400);
        assert!(tue.is_empty());
        assert_eq!(occurrences(&items, mon + 2 * 86400, mon + 3 * 86400).len(), 1);
    }

    #[test]
    fn one_time_of_a_series_deleted_or_moved() {
        // daily from Monday the 21st: Tuesday deleted, Wednesday moved two hours on, Thursday cancelled
        let ics = "BEGIN:VCALENDAR
BEGIN:VEVENT
UID:a
DTSTART:20261221T020000Z
RRULE:FREQ=DAILY
EXDATE:20261222T020000Z
SUMMARY:Họp
BEGIN:VALARM
SUMMARY:Nhắc
END:VALARM
END:VEVENT
BEGIN:VEVENT
UID:a
RECURRENCE-ID:20261223T020000Z
DTSTART:20261223T040000Z
SUMMARY:Họp
END:VEVENT
BEGIN:VEVENT
UID:a
RECURRENCE-ID:20261224T020000Z
DTSTART:20261224T020000Z
STATUS:CANCELLED
END:VEVENT
END:VCALENDAR";
        let mon = crate::widgets::days_from_civil(2026, 12, 21) * 86400;
        let at: Vec<i64> = occurrences(&parse(ics), mon, mon + 5 * 86400).into_iter().inspect(|e| assert_eq!(e.1, "Họp")).map(|e| (e.0 - mon) / 3600).collect();
        assert_eq!(at, vec![2, 48 + 4, 96 + 2]);
        assert_eq!(split_value("DTSTART;TZID=\"(UTC+07:00) Hanoi\":20261221T090000"), Some(("DTSTART;TZID=\"(UTC+07:00) Hanoi\"", "20261221T090000")));
    }

    #[test]
    fn a_day_is_the_computers_own() {
        let now = crate::ai::unix_now();
        let (from, to) = day_of(now);
        assert!(from < now && now <= to && to - from == 86400);
        assert_eq!((hhmm(from + 1), hhmm(to)), ("00:00".to_string(), "23:59".to_string()));
    }

    #[test]
    fn daily_until_and_intervals() {
        let r = rule("FREQ=DAILY;INTERVAL=2;UNTIL=20261205T000000Z").unwrap();
        let start = crate::widgets::days_from_civil(2026, 12, 1) * 86400;
        let it = Item { start, weekday: 1, title: "x".into(), repeat: Some(r), uid: String::new(), skip: Vec::new() };
        let all = occurrences(&[it], start - 1, start + 10 * 86400);
        assert_eq!(all.len(), 3); // the 1st, 3rd and 5th
        assert!(rule("FREQ=MONTHLY").is_none());
        assert!(rule("FREQ=DAILY;COUNT=3").is_none());
    }
}
