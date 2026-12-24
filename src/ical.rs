//! A Google or Outlook calendar, read from its private iCal link (Settings → Alarms): fetched
//! every 15 minutes, and 5 minutes before an event starts the island says so. Read only; the
//! link stays in the settings file and goes nowhere but to the calendar's own server.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, TzSpecificLocalTimeToSystemTimeEx};
use windows::core::{s, w};

use crate::events::{Event, emit};
use crate::lunar::civil_from_days;
use crate::widgets::days_from_civil;

pub const KEY: &str = "IcalUrl";
/// the text field's id (panel::widget::edit_text)
pub const EDIT: u8 = 93;
/// how long before an event the island tells (s)
pub const AHEAD: i64 = 5 * 60;

#[derive(Clone, Debug)]
pub struct Item {
    pub start: When,
    /// how many days an all-day event lasts (1 for any other)
    pub days: i64,
    pub title: String,
    /// its online meeting (Meet, Zoom, Teams, Webex)
    pub link: Option<String>,
    pub repeat: Option<Repeat>,
    /// the series it belongs to, and the times of it that were deleted or moved
    pub uid: String,
    pub skip: Vec<i64>,
}

/// A day (since 1970) and a time on it as they were written: a repeat keeps its hour in its own
/// zone, over a daylight-saving change too.
#[derive(Clone, Debug)]
pub struct When {
    day: i64,
    /// None: the whole day
    secs: Option<i64>,
    zone: Zone,
}

#[derive(Clone, Debug)]
enum Zone {
    Utc,
    /// the computer's own
    Here,
    Named(Arc<DYNAMIC_TIME_ZONE_INFORMATION>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Freq {
    Daily,
    Weekly,
    Monthly,
    Yearly,
}

#[derive(Clone, Debug)]
pub struct Repeat {
    freq: Freq,
    /// days, weeks, months or years between
    every: i64,
    /// (which one in the month, from its end when below 0; 0: every one, day of the week)
    days: Vec<(i64, i64)>,
    mdays: Vec<i64>,
    months: Vec<i64>,
    pos: Vec<i64>,
    /// the day a week begins on
    week_from: i64,
    /// Unix s
    until: Option<i64>,
}

/// An event on a day.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// when it starts (Unix s)
    pub at: i64,
    pub all_day: bool,
    pub title: String,
    pub link: Option<String>,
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

/// The events of a month: the day each falls on here, and the event.
pub fn month(y: u16, m: u16) -> Vec<(crate::calendar::Date, Found)> {
    let items = ITEMS.lock().unwrap();
    if items.is_empty() {
        return Vec::new();
    }
    let first = days_from_civil(y.into(), m.into(), 1);
    let begins = |day: i64| When { day, secs: None, zone: Zone::Here }.unix();
    let next = first + crate::calendar::days(y, m) as i64;
    occurrences(&items, begins(first) - 1, begins(next) - 1)
        .into_iter()
        .map(|f| ((y, m, ((f.at + local_offset(f.at)).div_euclid(86400) - first + 1) as u16), f))
        .collect()
}

/// Today's all-day events, then what is still to come within a week, soonest first; the days the
/// user named are among them.
pub fn upcoming() -> Vec<Found> {
    let now = crate::ai::unix_now();
    let mut out = soon(&ITEMS.lock().unwrap(), now);
    let today = (now + local_offset(now)).div_euclid(86400);
    let (y, m, d) = civil_from_days(today);
    let mut date = (y as u16, m as u16, d as u16);
    for day in today..today + 7 {
        let title = crate::calendar::note(date);
        if !title.is_empty() {
            out.push(Found { at: When { day, secs: None, zone: Zone::Here }.unix(), all_day: true, title, link: None });
        }
        date = crate::calendar::tomorrow(date);
    }
    out.sort_by_key(|f| (f.at, !f.all_day));
    out
}

fn soon(items: &[Item], now: i64) -> Vec<Found> {
    let (from, _) = day_of(now);
    let mut out = occurrences(items, from, from + 7 * 86400);
    out.retain(|f| f.all_day || f.at >= now);
    out
}

/// A moment near `now`, short: "09:00" today, "Mai 09:00", "T5 09:00", "3 ngày trước".
pub fn short_when(t: i64, now: i64) -> String {
    use crate::i18n::tr;
    let day = |t: i64| (t + local_offset(t)).div_euclid(86400);
    match day(t) - day(now) {
        0 => hhmm(t),
        1 => format!("{} {}", tr("Tmr", "Mai"), hhmm(t)),
        n if n > 0 => format!("{} {}", crate::i18n::weekday_heads()[weekday(day(t)) as usize], hhmm(t)),
        -1 => tr("Yesterday", "Hôm qua").into(),
        n => format!("{} {}", -n, tr("days ago", "ngày trước")),
    }
}

/// Debug (ISLAND_TODAY): these events instead of a calendar.
pub fn demo(ics: &str) {
    *ITEMS.lock().unwrap() = parse(ics);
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
            for Found { at: start, title, link, .. } in occurrences(&ITEMS.lock().unwrap(), now, now + AHEAD).into_iter().filter(|f| !f.all_day) {
                if told.insert((start, title.clone())) {
                    emit(Event::CalendarSoon { title, start, link });
                }
            }
            // a meeting to join: again when it begins (this looks every 30 s)
            for Found { at: start, title, link, .. } in occurrences(&ITEMS.lock().unwrap(), now - 45, now).into_iter().filter(|f| f.link.is_some()) {
                if told.insert((start, format!("{title}\n"))) {
                    emit(Event::CalendarSoon { title, start, link });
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

/// The events of an .ics file.
pub fn parse(text: &str) -> Vec<Item> {
    // long lines go on in lines that start with a space or a tab
    let mut lines: Vec<String> = Vec::new();
    for l in text.lines() {
        match (l.strip_prefix(' ').or_else(|| l.strip_prefix('\t')), lines.last_mut()) {
            (Some(more), Some(last)) => last.push_str(more),
            _ => lines.push(l.to_string()),
        }
    }
    let mut zones = Zones::default();
    let mut out: Vec<Item> = Vec::new();
    // one time of a series changed or cancelled: (the series, the time it was to be)
    let mut moved: Vec<(String, i64)> = Vec::new();
    let mut cur: Option<Draft> = None;
    let mut alarm = false;
    for l in &lines {
        let Some((name, value)) = split_value(l) else { continue };
        let (key, params) = name.split_once(';').unwrap_or((name, ""));
        match (key, &mut cur) {
            ("BEGIN", _) if value == "VEVENT" => cur = Some(Draft::default()),
            // an event's own reminder has a title and times of its own
            ("BEGIN", _) if value == "VALARM" => alarm = true,
            ("END", _) if value == "VALARM" => alarm = false,
            _ if alarm => {}
            ("END", Some(_)) if value == "VEVENT" => {
                let Some(d) = cur.take() else { continue };
                if let Some(at) = &d.instead_of {
                    moved.push((d.uid.clone(), at.unix()));
                }
                let (Some(start), false) = (d.start, d.cancelled) else { continue };
                // (an all-day event ends on the day after its last)
                let days = match (&d.end, start.all_day()) {
                    (Some(e), true) => (e.day - start.day).clamp(1, 366),
                    _ => 1,
                };
                let repeat = d.rule.and_then(|r| rule(&r, &start));
                out.push(Item { start, days, title: d.title, link: d.link, repeat, uid: d.uid, skip: d.skip.iter().map(When::unix).collect() });
            }
            ("DTSTART", Some(e)) => e.start = when(value, params, &mut zones),
            ("DTEND", Some(e)) => e.end = when(value, params, &mut zones),
            ("SUMMARY", Some(e)) => e.title = value.replace("\\,", ",").replace("\\;", ";").replace("\\n", " ").replace("\\N", " ").replace("\\\\", "\\"),
            ("LOCATION" | "DESCRIPTION" | "URL" | "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL", Some(e)) if e.link.is_none() => e.link = meeting(value),
            ("RRULE", Some(e)) => e.rule = Some(value.to_string()),
            ("UID", Some(e)) => e.uid = value.to_string(),
            ("EXDATE", Some(e)) => e.skip.extend(value.split(',').filter_map(|v| when(v, params, &mut zones))),
            ("RECURRENCE-ID", Some(e)) => e.instead_of = when(value, params, &mut zones),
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
    start: Option<When>,
    end: Option<When>,
    title: String,
    link: Option<String>,
    rule: Option<String>,
    uid: String,
    skip: Vec<When>,
    /// it replaces the series' time that was to be then
    instead_of: Option<When>,
    cancelled: bool,
}

/// The first link to an online meeting in an event's text. Only the sites of the meeting apps:
/// anyone can send an invitation, and its other links are not for a button of the island.
fn meeting(text: &str) -> Option<String> {
    text.match_indices("https://").find_map(|(i, _)| {
        let end = text[i..].find(|c: char| c.is_whitespace() || c.is_control() || "\\\"'<>()[]{},;".contains(c)).map_or(text.len(), |n| i + n);
        let mut link = &text[i..end];
        // (inside another address: what comes after "&" is that one's)
        if !link.contains('?') {
            link = link.split('&').next().unwrap_or(link);
        }
        let link = link.trim_end_matches('.');
        let (host, path) = link["https://".len()..].split_once('/')?;
        let host = host.to_ascii_lowercase();
        let ours = match host.as_str() {
            "meet.google.com" => true,
            "teams.microsoft.com" | "teams.live.com" => path.starts_with("l/meetup-join") || path.starts_with("meet"),
            h if h == "zoom.us" || h.ends_with(".zoom.us") => ["j/", "my/", "w/", "s/"].iter().any(|p| path.starts_with(p)),
            h => h.ends_with(".webex.com"),
        };
        (ours && path.len() > 2).then(|| link.to_string())
    })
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

/// "20261221T090000Z" (UTC), "20261221T090000" (in the zone of its TZID, else here), "20261221".
fn when(v: &str, params: &str, zones: &mut Zones) -> Option<When> {
    let num = |a: usize, b: usize| v.get(a..b)?.parse::<u32>().ok();
    let (y, m, d) = (num(0, 4)?, num(4, 6)?, num(6, 8)?);
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y as i32, m, d);
    if v.len() < 15 {
        return Some(When { day, secs: None, zone: Zone::Here });
    }
    let (hh, mm, ss) = (num(9, 11)?, num(11, 13)?, num(13, 15)?);
    if hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let zone = if v.ends_with('Z') {
        Zone::Utc
    } else {
        params.split(';').find_map(|p| p.strip_prefix("TZID=")).map_or(Zone::Here, |id| zones.get(id.trim_matches('"')))
    };
    Some(When { day, secs: Some(hh as i64 * 3600 + mm as i64 * 60 + ss.min(59) as i64), zone })
}

/// The zones named in a calendar, looked up once each.
#[derive(Default)]
struct Zones {
    known: HashMap<String, Zone>,
    all: Vec<DYNAMIC_TIME_ZONE_INFORMATION>,
}

impl Zones {
    /// A zone by Windows' name for it (Outlook) or the IANA one (Google); unknown: here.
    fn get(&mut self, id: &str) -> Zone {
        if let Some(z) = self.known.get(id) {
            return z.clone();
        }
        if self.all.is_empty() {
            self.all = (0..400u32)
                .map_while(|n| {
                    let mut d = DYNAMIC_TIME_ZONE_INFORMATION::default();
                    (unsafe { EnumDynamicTimeZoneInformation(n, &mut d) } == 0).then_some(d)
                })
                .collect();
        }
        let named = |name: &str| {
            let want: Vec<u16> = name.encode_utf16().chain([0]).collect();
            self.all.iter().find(|d| d.TimeZoneKeyName.starts_with(&want)).map(|d| Zone::Named(Arc::new(*d)))
        };
        let zone = named(id).or_else(|| named(&windows_zone(id)?)).unwrap_or(Zone::Here);
        self.known.insert(id.to_string(), zone.clone());
        zone
    }
}

/// "Asia/Ho_Chi_Minh" → "SE Asia Standard Time" (Windows' own ICU knows).
fn windows_zone(iana: &str) -> Option<String> {
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    type Get = unsafe extern "C" fn(*const u16, i32, *mut u16, i32, *mut i32) -> i32;
    let id: Vec<u16> = iana.encode_utf16().collect();
    let mut buf = [0u16; 128];
    unsafe {
        let dll = LoadLibraryExW(w!("icu.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let get: Get = std::mem::transmute(GetProcAddress(dll, s!("ucal_getWindowsTimeZoneID"))?);
        let mut err = 0;
        let n = get(id.as_ptr(), id.len() as i32, buf.as_mut_ptr(), buf.len() as i32, &mut err);
        // (above 0: an error)
        (err <= 0 && n > 0).then(|| String::from_utf16_lossy(&buf[..(n as usize).min(buf.len())]))
    }
}

fn system_time(day: i64, secs: i64) -> SYSTEMTIME {
    let (y, m, d) = civil_from_days(day);
    SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (secs / 3600) as u16, wMinute: (secs / 60 % 60) as u16, wSecond: (secs % 60) as u16, ..Default::default() }
}

fn unix_of(t: &SYSTEMTIME) -> i64 {
    days_from_civil(t.wYear.into(), t.wMonth.into(), t.wDay.into()) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}

impl When {
    fn all_day(&self) -> bool {
        self.secs.is_none()
    }

    /// Its Unix time; an all-day one: when the day begins here.
    fn unix(&self) -> i64 {
        self.on(self.day)
    }

    /// The same time of day, on another day.
    fn on(&self, day: i64) -> i64 {
        let secs = self.secs.unwrap_or(0);
        let zone = match &self.zone {
            Zone::Utc => return day * 86400 + secs,
            Zone::Here => None,
            Zone::Named(z) => Some(&**z as *const _),
        };
        let mut utc = SYSTEMTIME::default();
        match unsafe { TzSpecificLocalTimeToSystemTimeEx(zone, &system_time(day, secs), &mut utc) } {
            Ok(()) => unix_of(&utc),
            Err(_) => day * 86400 + secs,
        }
    }
}

/// How far ahead of UTC the computer's clock is at (about) that time (s).
pub fn local_offset(at: i64) -> i64 {
    use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let mut local = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(None, &system_time(at.div_euclid(86400), at.rem_euclid(86400)), &mut local) } {
        Ok(()) => unix_of(&local) - at,
        Err(_) => 0,
    }
}

/// The time of day `t` (Unix s) shows on this computer, "09:00".
pub fn hhmm(t: i64) -> String {
    let s = (t + local_offset(t)).rem_euclid(86400);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

/// Monday = 0.
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// A repeat: every day, week, month or year, on days of the week ("2TU": the second Tuesday), of
/// the month, in some months, a number of times or until a day. What is not followed (weeks of
/// the year, hours) gives None: only the first time is known then.
fn rule(v: &str, start: &When) -> Option<Repeat> {
    let mut r = Repeat { freq: Freq::Daily, every: 1, days: Vec::new(), mdays: Vec::new(), months: Vec::new(), pos: Vec::new(), week_from: 0, until: None };
    let (mut freq, mut count) = (None, None);
    let list = |val: &str| val.split(',').map(|n| n.parse::<i64>().ok()).collect::<Option<Vec<_>>>();
    let name = |d: &str| ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|n| *n == d).map(|i| i as i64);
    for part in v.split(';').filter(|p| !p.is_empty()) {
        let (k, val) = part.split_once('=')?;
        match k {
            "FREQ" => freq = Some(match val { "DAILY" => Freq::Daily, "WEEKLY" => Freq::Weekly, "MONTHLY" => Freq::Monthly, "YEARLY" => Freq::Yearly, _ => return None }),
            "INTERVAL" => r.every = val.parse().ok().filter(|n| (1..10_000).contains(n))?,
            "BYDAY" => {
                for d in val.split(',') {
                    let at = d.len().checked_sub(2).filter(|at| d.is_char_boundary(*at))?;
                    let nth = if at == 0 { 0 } else { d[..at].parse().ok()? };
                    r.days.push((nth, name(&d[at..])?));
                }
            }
            "BYMONTHDAY" => r.mdays = list(val)?,
            "BYMONTH" => r.months = list(val)?,
            "BYSETPOS" => r.pos = list(val)?,
            "WKST" => r.week_from = name(val)?,
            "COUNT" => count = Some(val.parse::<usize>().ok()?),
            "UNTIL" => {
                let mut end = when(val, "", &mut Zones::default())?;
                if start.all_day() {
                    end = When { secs: None, zone: Zone::Here, ..end };
                } else if end.all_day() {
                    end.secs = Some(86399);
                }
                r.until = Some(end.unix());
            }
            _ => return None,
        }
    }
    r.freq = freq?;
    // the second Tuesday of a year, not of a month in it
    if r.freq == Freq::Yearly && r.months.is_empty() && r.days.iter().any(|d| d.0 != 0) {
        return None;
    }
    if let Some(n) = count {
        // the last one, found by counting them (none counts for more than 60 years)
        let last = (start.day..start.day + 60 * 366).filter(|d| r.falls(start.day, *d)).nth(n.checked_sub(1)?);
        r.until = last.map(|d| start.on(d)).or(r.until);
    }
    Some(r)
}

impl Repeat {
    /// Whether it comes on `day`, for a series that began on `start` (UNTIL aside).
    fn falls(&self, start: i64, day: i64) -> bool {
        if day == start {
            return true; // the first one always counts
        }
        if day < start {
            return false;
        }
        let ((y0, m0, _), (y, m, _)) = (civil_from_days(start), civil_from_days(day));
        if !self.months.is_empty() && !self.months.contains(&m) {
            return false;
        }
        let on_weekday = |none: bool| if self.days.is_empty() { none } else { self.days.iter().any(|d| d.1 == weekday(day)) };
        match self.freq {
            Freq::Daily => (day - start) % self.every == 0 && on_weekday(true) && (self.mdays.is_empty() || self.of_month(start, day)),
            Freq::Weekly => {
                let week = |d: i64| (d + 3 - self.week_from).div_euclid(7);
                (week(day) - week(start)) % self.every == 0 && on_weekday(weekday(day) == weekday(start))
            }
            Freq::Monthly => ((y - y0) * 12 + m - m0) % self.every == 0 && self.of_month(start, day),
            Freq::Yearly => (y - y0) % self.every == 0 && (!self.months.is_empty() || m == m0) && self.of_month(start, day),
        }
    }

    /// Whether `day` is one of the days the rule picks in its month.
    fn of_month(&self, start: i64, day: i64) -> bool {
        let (y, m, _) = civil_from_days(day);
        let first = days_from_civil(y as i32, m as u32, 1);
        let len = crate::calendar::days(y as u16, m as u16) as i64;
        let picked = |day: i64| {
            let d = day - first + 1;
            if self.mdays.is_empty() && self.days.is_empty() {
                return d == civil_from_days(start).2;
            }
            (self.mdays.is_empty() || self.mdays.iter().any(|n| *n == d || *n == d - len - 1))
                && (self.days.is_empty() || self.days.iter().any(|(nth, wd)| *wd == weekday(day) && match nth {
                    0 => true,
                    1.. => (d - 1) / 7 + 1 == *nth,
                    _ => (len - d) / 7 + 1 == -nth,
                }))
        };
        if self.pos.is_empty() {
            return picked(day);
        }
        // "the last working day": a place among the days picked
        let all: Vec<i64> = (first..first + len).filter(|d| picked(*d)).collect();
        all.iter().position(|d| *d == day).is_some_and(|i| self.pos.iter().any(|p| *p == i as i64 + 1 || *p == i as i64 - all.len() as i64))
    }
}

/// The events starting in (from, to], soonest first; an all-day one is there on each of its days,
/// before the others.
pub fn occurrences(items: &[Item], from: i64, to: i64) -> Vec<Found> {
    let mut out = Vec::new();
    // (a day either side: zones)
    let (first, last) = (from.div_euclid(86400) - 1, to.div_euclid(86400) + 1);
    for it in items {
        let begin = it.start.day;
        let end = if it.repeat.is_some() { last } else { begin.min(last) };
        for day in begin.max(first - it.days + 1)..=end {
            if it.repeat.as_ref().is_some_and(|r| !r.falls(begin, day)) {
                continue;
            }
            let t = it.start.on(day);
            if it.skip.contains(&t) || it.repeat.as_ref().is_some_and(|r| r.until.is_some_and(|u| t > u)) {
                continue;
            }
            for n in 0..it.days {
                let at = if n == 0 { t } else { it.start.on(day + n) };
                if at > from && at <= to {
                    out.push(Found { at, all_day: it.start.all_day(), title: it.title.clone(), link: it.link.clone() });
                }
            }
        }
    }
    out.sort_by(|a, b| (a.at, !a.all_day, &a.title).cmp(&(b.at, !b.all_day, &b.title)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_meetings_own_link() {
        let link = |s: &str| meeting(s).unwrap_or_default();
        assert_eq!(link("Vào đây: https://meet.google.com/abc-defg-hij\\nHẹn gặp"), "https://meet.google.com/abc-defg-hij");
        assert_eq!(link("https://us02web.zoom.us/j/8912345678?pwd=aB3.1."), "https://us02web.zoom.us/j/8912345678?pwd=aB3.1");
        assert_eq!(link("<https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0?context=%7b%7d>"), "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0?context=%7b%7d");
        assert_eq!(link("https://www.google.com/url?q=https://meet.google.com/abc-defg-hij&sa=D"), "https://meet.google.com/abc-defg-hij");
        // not theirs, or no meeting
        for bad in ["https://meet.google.com@evil.com/abc", "https://meet.google.com.evil.com/abc", "https://evilzoom.us/j/1234", "https://zoom.us/pricing", "http://meet.google.com/abc-defg-hij", "https://meet.google.com/", "https://drive.google.com/x", "Phòng 302"] {
            assert_eq!(link(bad), "", "{bad}");
        }
        let ics = "BEGIN:VEVENT\r\nDTSTART:20261221T090000Z\r\nSUMMARY:Họp\r\nLOCATION:Phòng 302\r\nDESCRIPTION:Link https://meet.goo\r\n gle.com/abc-defg-hij\\nMang máy\r\nEND:VEVENT\r\n";
        assert_eq!(parse(ics)[0].link.as_deref(), Some("https://meet.google.com/abc-defg-hij"));
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261221T090000Z\r\nSUMMARY:Họp nhóm\\, tuần\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261222\r\nSUMMARY:Cả ngày\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261201T020000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nSUMMARY:Stand\r\n  up\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261221T100000Z\r\nSTATUS:CANCELLED\r\nSUMMARY:Huỷ\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn what_is_still_to_come() {
        let ev = |at: i64, all_day: bool, title: &str| {
            let d = at + local_offset(at);
            let (y, m, day) = crate::lunar::civil_from_days(d.div_euclid(86400));
            let s = d.rem_euclid(86400);
            let t = if all_day { String::new() } else { format!("T{:02}{:02}00", s / 3600, s / 60 % 60) };
            format!("BEGIN:VEVENT\r\nDTSTART{}:{y:04}{m:02}{day:02}{t}\r\nSUMMARY:{title}\r\nEND:VEVENT\r\n", if all_day { ";VALUE=DATE" } else { "" })
        };
        // noon here, on a Tuesday
        let noon = crate::widgets::days_from_civil(2026, 12, 22) * 86400 + 12 * 3600;
        let noon = noon - local_offset(noon);
        let ics = [ev(noon - 3600, false, "past"), ev(noon + 3600, false, "soon"), ev(noon, true, "all day"), ev(noon + 86400, false, "tomorrow"), ev(noon + 9 * 86400, false, "far")].concat();
        let got = soon(&parse(&format!("BEGIN:VCALENDAR\r\n{ics}END:VCALENDAR\r\n")), noon);
        assert_eq!(got.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["all day", "soon", "tomorrow"]);
        assert_eq!(short_when(noon + 3600, noon), "13:00");
        assert!(short_when(noon + 86400, noon).ends_with(" 12:00"));
        assert_eq!(short_when(noon + 2 * 86400, noon), format!("{} 12:00", crate::i18n::weekday_heads()[3]));
        assert!(!short_when(noon - 86400, noon).contains(':'));
    }

    #[test]
    fn reads_events_and_weekly_repeats() {
        let items = parse(ICS);
        assert_eq!(items.len(), 3);
        let items: Vec<Item> = items.into_iter().filter(|i| !i.start.all_day()).collect();
        assert_eq!(items[0].title, "Họp nhóm, tuần");
        assert_eq!(items[1].title, "Stand up");
        // 1 Dec 2026 was a Tuesday, the first time; from then on Mondays and Wednesdays
        let mon = crate::widgets::days_from_civil(2026, 12, 21) * 86400; // a Monday
        let day: Vec<_> = occurrences(&items, mon, mon + 86400).into_iter().map(|f| (f.at, f.title)).collect();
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
        let at: Vec<i64> = occurrences(&parse(ics), mon, mon + 5 * 86400).into_iter().inspect(|e| assert_eq!(e.title, "Họp")).map(|e| (e.at - mon) / 3600).collect();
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
        assert_eq!(dates("20261201T000000Z", "FREQ=DAILY;INTERVAL=2;UNTIL=20261205T000000Z", 9), ["2026-12-01", "2026-12-03", "2026-12-05"]);
    }

    #[test]
    fn all_day_events_and_a_day_each() {
        // a birthday every year, and a trip of three days
        let items = parse("BEGIN:VEVENT\nDTSTART;VALUE=DATE:20001224\nDTEND;VALUE=DATE:20001225\nRRULE:FREQ=YEARLY\nSUMMARY:Sinh nhật\nEND:VEVENT\n\
BEGIN:VEVENT\nDTSTART;VALUE=DATE:20261230\nDTEND;VALUE=DATE:20270102\nSUMMARY:Đi chơi\nEND:VEVENT");
        let day = |y, m, d| When { day: days_from_civil(y, m, d), secs: None, zone: Zone::Here }.unix();
        let on = |y, m, d| occurrences(&items, day(y, m, d) - 1, day(y, m, d) + 3600).into_iter().map(|f| { assert!(f.all_day); f.title }).collect::<Vec<_>>();
        assert_eq!(on(2026, 12, 24), ["Sinh nhật"]);
        assert!(on(2026, 12, 23).is_empty() && on(2026, 12, 25).is_empty() && on(1999, 12, 24).is_empty());
        assert!(on(2026, 12, 29).is_empty() && on(2027, 1, 2).is_empty());
        assert!([(2026, 12, 30), (2026, 12, 31), (2027, 1, 1)].iter().all(|d| on(d.0, d.1, d.2) == ["Đi chơi"]));
    }

    /// The dates (UTC) of the first `n` times of a rule.
    fn dates(start: &str, r: &str, n: usize) -> Vec<String> {
        let items = parse(&format!("BEGIN:VEVENT\nRRULE:{r}\nDTSTART:{start}\nSUMMARY:x\nEND:VEVENT"));
        let from = items[0].start.unix() - 1;
        occurrences(&items, from, from + 86400 * 366 * 12).iter().take(n).map(|f| {
            let (y, m, d) = civil_from_days(f.at.div_euclid(86400));
            format!("{y}-{m:02}-{d:02}")
        }).collect()
    }

    #[test]
    fn months_years_and_counts() {
        // the 31st: only where there is one
        assert_eq!(dates("20260131T090000Z", "FREQ=MONTHLY", 4), ["2026-01-31", "2026-03-31", "2026-05-31", "2026-07-31"]);
        assert_eq!(dates("20260113T090000Z", "FREQ=MONTHLY;BYDAY=2TU", 3), ["2026-01-13", "2026-02-10", "2026-03-10"]);
        assert_eq!(dates("20260130T090000Z", "FREQ=MONTHLY;BYDAY=-1FR;INTERVAL=2", 3), ["2026-01-30", "2026-03-27", "2026-05-29"]);
        assert_eq!(dates("20260130T090000Z", "FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1", 3), ["2026-01-30", "2026-02-27", "2026-03-31"]);
        assert_eq!(dates("20260131T090000Z", "FREQ=MONTHLY;BYMONTHDAY=-1", 3), ["2026-01-31", "2026-02-28", "2026-03-31"]);
        // 29 February; Mother's Day
        assert_eq!(dates("20240229T090000Z", "FREQ=YEARLY", 3), ["2024-02-29", "2028-02-29", "2032-02-29"]);
        assert_eq!(dates("20260510T090000Z", "FREQ=YEARLY;BYMONTH=5;BYDAY=2SU", 2), ["2026-05-10", "2027-05-09"]);
        assert_eq!(dates("20261221T090000Z", "FREQ=WEEKLY;COUNT=3;BYDAY=MO,WE", 9), ["2026-12-21", "2026-12-23", "2026-12-28"]);
        // every other week, a week beginning on Sunday
        assert_eq!(dates("20261222T090000Z", "FREQ=WEEKLY;INTERVAL=2;WKST=SU;BYDAY=SU,TU", 4), ["2026-12-22", "2027-01-03", "2027-01-05", "2027-01-17"]);
        // what is not followed: only the first
        assert_eq!(dates("20261221T090000Z", "FREQ=YEARLY;BYWEEKNO=20", 3), ["2026-12-21"]);
        assert_eq!(dates("20261221T090000Z", "FREQ=DAILY;BYDAY=é", 3), ["2026-12-21"]);
    }

    #[test]
    fn a_zone_of_its_own_keeps_its_hour() {
        // 9:00 in New York: 14:00 UTC in winter, 13:00 in summer; by Google's and Outlook's names
        for id in ["America/New_York", "\"Eastern Standard Time\""] {
            let items = parse(&format!("BEGIN:VEVENT\nDTSTART;TZID={id}:20260301T090000\nRRULE:FREQ=MONTHLY\nSUMMARY:x\nEND:VEVENT"));
            let from = days_from_civil(2026, 3, 1) * 86400;
            let hours: Vec<i64> = occurrences(&items, from, from + 40 * 86400).iter().map(|f| f.at.rem_euclid(86400) / 3600).collect();
            assert_eq!(hours, [14, 13], "{id}");
        }
        assert!(matches!(Zones::default().get("Nowhere/At all"), Zone::Here));
    }

    // Asked every frame while the calendar shows.
    #[test]
    fn a_big_calendar_is_quick() {
        let one = "BEGIN:VEVENT\nDTSTART;TZID=Asia/Ho_Chi_Minh:20150105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO\nSUMMARY:x\nEND:VEVENT\nBEGIN:VEVENT\nDTSTART:20200105T090000Z\nSUMMARY:y\nEND:VEVENT\n";
        let t = Instant::now();
        let items = parse(&one.repeat(1000));
        let read = t.elapsed();
        let from = days_from_civil(2026, 12, 1) * 86400;
        let t = Instant::now();
        let n = occurrences(&items, from, from + 31 * 86400).len();
        println!("read {read:?}, month {:?}: {n}", t.elapsed());
        assert_eq!(n, 4000);
        assert!(t.elapsed() < Duration::from_millis(200));
    }
}
