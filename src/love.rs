//! Counting days together or days single: since when, the names and pictures, and the days
//! worth a party (every hundredth, the anniversaries, the couple's own). Only on this computer,
//! until the two are joined (together.rs).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::calendar::{self, Date};
use crate::i18n::tr;
use crate::{discord, net, reg, sys, together, video_link};
use crate::widgets::{date_text, days_from_civil, parse_date};

/// Text fields on the page (Hit::WEdit): the two names, the day each count began.
pub const NAME_A: u8 = 95;
pub const NAME_B: u8 = 96;
pub const SINCE_LOVE: u8 = 97;
pub const SINCE_SINGLE: u8 = 98;
/// ... a day to remember, typed as "First kiss 20/3/2023".
pub const NEW_DAY: u8 = 99;
/// ... words of one's own for the other one.
pub const MESSAGE: u8 = 85;
/// ... what the two are to each other, in their own words (BONDS has the usual ones).
pub const BOND: u8 = 84;
/// ... what one calls oneself, and the other one.
pub const CALL_ME: u8 = 83;
pub const CALL_YOU: u8 = 82;

pub const COLOR: [u8; 3] = [255, 96, 134];
pub const IC_HEART: char = '\u{EB52}';
const KEYS: [&str; 4] = ["LoveA", "LoveB", "LoveSince", "SingleSince"];

/// Counts worth a party besides every hundredth.
const FUN: [i64; 8] = [520, 999, 1111, 1234, 1314, 2222, 3333, 9999];

/// The days of the year for the two of them (day, month).
pub const FESTS: [(u16, u16, &str, &str); 5] = [
    (14, 2, "Valentine 14/2", "Valentine 14/2"),
    (8, 3, "Women's Day 8/3", "Quốc tế Phụ nữ 8/3"),
    (14, 3, "White Day 14/3", "Valentine Trắng 14/3"),
    (20, 10, "Vietnamese Women's Day 20/10", "Phụ nữ Việt Nam 20/10"),
    (24, 12, "Christmas Eve 24/12", "Đêm Giáng sinh 24/12"),
];
/// ... and for one.
const ALONE: [(u16, u16, &str, &str); 1] = [(11, 11, "Singles' Day 11/11", "Ngày độc thân 11/11")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Love,
    Single,
}

impl Kind {
    pub fn field(self) -> u8 {
        if self == Kind::Love { SINCE_LOVE } else { SINCE_SINGLE }
    }
    pub fn color(self) -> [u8; 3] {
        if self == Kind::Love { COLOR } else { [100, 190, 255] }
    }
    pub fn icon(self) -> char {
        if self == Kind::Love { IC_HEART } else { '\u{E77B}' }
    }
    /// "1.500 ngày …"
    pub fn word(self) -> &'static str {
        match self {
            Kind::Love if lovers() => tr("together", "yêu"),
            Kind::Love => tr("together", "bên nhau"),
            Kind::Single => tr("single", "độc thân"),
        }
    }
    /// The day it began (or will).
    pub fn since(self) -> Option<Date> {
        let (y, m, d) = parse_date(&text(self.field()))?;
        Some((y as u16, m as u16, d as u16))
    }
    /// The count today.
    pub fn now(self, today: Date) -> Option<i64> {
        Some(count(self.since()?, today, from_one()))
    }
}

/// What the two are to each other: lovers unless they say otherwise. The other words are kept in
/// Vietnamese, or as typed, the same for both of the two.
pub const BONDS: [(&str, &str); 2] = [("Lovers", "Người yêu"), ("Married", "Vợ chồng")];
pub const MAX_BOND: usize = 20;

/// Which of BONDS it is (none: their own words).
pub fn bond_at() -> Option<usize> {
    let kept = reg::get_string("LoveBond").unwrap_or_default();
    if kept.is_empty() { Some(0) } else { BONDS.iter().position(|b| b.1 == kept) }
}

pub fn bond() -> String {
    bond_at().map_or_else(|| reg::get_string("LoveBond").unwrap_or_default(), |i| tr(BONDS[i].0, BONDS[i].1).into())
}

/// "Days in love" (else: days together).
pub fn lovers() -> bool {
    bond_at() == Some(0)
}

pub fn set_bond(typed: &str) {
    let typed: String = typed.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(MAX_BOND).collect();
    let low = typed.to_lowercase();
    let new = match BONDS.iter().position(|b| b.0.to_lowercase() == low || b.1.to_lowercase() == low) {
        Some(0) => "",
        Some(i) => BONDS[i].1,
        None => typed.trim(),
    };
    if new != reg::get_string("LoveBond").unwrap_or_default() {
        reg::set_string("LoveBond", new);
        // (what they call each other goes with it, unless they chose something else)
        let (me, you) = call();
        match CALLS.iter().position(|c| *c == (&me, &you)) {
            Some(0) if new == BONDS[1].1 => set_call(CALLS[3].0, CALLS[3].1),
            Some(3 | 4) if new.is_empty() => set_call(CALLS[0].0, CALLS[0].1),
            _ => {}
        }
        together::changed(true);
    }
}

/// One of the fields on the card about the two.
pub fn is_bond(which: u8) -> bool {
    matches!(which, BOND | CALL_ME | CALL_YOU)
}

/// What is counted: 0 the days together, 1 the days single. One of them only.
pub fn mode() -> u8 {
    // (until 1.7.0 a 2 was kept here for both at once: that is together now)
    (reg::get_dword(reg::SETTINGS, "LoveMode") == Some(1)) as u8
}

pub fn set_mode(m: u8) {
    reg::set_dword(reg::SETTINGS, "LoveMode", (m == 1) as u32);
}

pub fn kind() -> Kind {
    if mode() == 1 { Kind::Single } else { Kind::Love }
}

pub fn is_field(which: u8) -> bool {
    (NAME_A..=NEW_DAY).contains(&which) || which == MESSAGE || is_bond(which) || together::is_field(which)
}
static OWN_WORDS: Mutex<String> = Mutex::new(String::new());

/// A new day that could not be read: kept, to be put right.
static DRAFT: Mutex<String> = Mutex::new(String::new());

pub fn text(which: u8) -> String {
    if which == NEW_DAY {
        return DRAFT.lock().unwrap().clone();
    }
    if which == MESSAGE {
        return OWN_WORDS.lock().unwrap().clone();
    }
    // (always typed anew)
    if which == BOND {
        return String::new();
    }
    if is_bond(which) {
        let (me, you) = call();
        return if which == CALL_ME { me } else { you };
    }
    if together::is_field(which) {
        return together::typed(which);
    }
    reg::get_string(KEYS[(which - NAME_A).min(3) as usize]).unwrap_or_default()
}

/// What was typed: kept, and told to the other computer (if there is one).
pub fn save(which: u8, typed: &str) -> Result<(), &'static str> {
    if together::is_field(which) {
        together::type_in(which, typed);
        return Ok(());
    }
    if is_bond(which) {
        // (left empty: as it was)
        let was = call();
        match which {
            _ if typed.trim().is_empty() => {}
            BOND => set_bond(typed),
            CALL_ME => set_call(typed, &was.1),
            _ => set_call(&was.0, typed),
        }
        if call() != was { together::changed(true); }
        return Ok(());
    }
    let shared = || (text(SINCE_LOVE), reg::get_string("LoveDays"));
    let (was, name) = (shared(), text(NAME_A));
    keep(which, typed)?;
    let new = shared() != was;
    if new || text(NAME_A) != name {
        together::changed(new);
    }
    Ok(())
}

/// Keep what was typed; what is wrong with it otherwise. An empty day stops the counting.
pub fn keep(which: u8, typed: &str) -> Result<(), &'static str> {
    let typed = typed.trim();
    if which == MESSAGE {
        *OWN_WORDS.lock().unwrap() = typed.chars().filter(|c| !c.is_control()).take(200).collect();
        return Ok(());
    }
    if which == NEW_DAY {
        let day = read_day(typed);
        *DRAFT.lock().unwrap() = if day.is_none() { typed.chars().take(60).collect() } else { String::new() };
        return match day {
            Some(day) => add_day(day),
            // (only a name: its date is picked in the calendar)
            None if !dated(typed) => Ok(()),
            None => Err(tr(NOT_READ.0, NOT_READ.1)),
        };
    }
    let value = if which < SINCE_LOVE {
        typed.chars().filter(|c| !c.is_control()).take(24).collect::<String>()
    } else if typed.is_empty() {
        String::new()
    } else {
        date_text(parse_date(typed).ok_or(tr("Use dd/mm/yyyy", "Nhập dạng dd/mm/yyyy"))?)
    };
    reg::set_string(KEYS[(which - NAME_A).min(3) as usize], &value);
    Ok(())
}

/// The first day counts as day 1 (else as day 0).
pub fn from_one() -> bool {
    reg::get_bool("LoveFromOne", true)
}

fn number((y, m, d): Date) -> i64 {
    days_from_civil(y as i32, m as u32, d as u32)
}

fn date_of(n: i64) -> Date {
    let (y, m, d) = crate::lunar::civil_from_days(n);
    (y as u16, m as u16, d as u16)
}

/// The day `years` and `months` after `from` (a month too short: its last day).
fn later((y, m, d): Date, years: u16, months: u16) -> Date {
    let k = y as u32 * 12 + m as u32 - 1 + years as u32 * 12 + months as u32;
    let (y, m) = ((k / 12) as u16, (k % 12) as u16 + 1);
    (y, m, d.min(calendar::days(y, m)))
}

/// Which day of it this is; under nought: so many days until it begins.
pub fn count(since: Date, today: Date, one: bool) -> i64 {
    let n = number(today) - number(since);
    if n < 0 { n } else { n + one as i64 }
}

/// Whole years, months and days since.
pub fn span(since: Date, today: Date) -> (u16, u16, u16) {
    let mut months = (today.0 as i32 * 12 + today.1 as i32) - (since.0 as i32 * 12 + since.1 as i32);
    if number(later(since, 0, months.max(0) as u16)) > number(today) {
        months -= 1;
    }
    let months = months.max(0) as u16;
    let rest = number(today) - number(later(since, 0, months));
    (months / 12, months % 12, rest.max(0) as u16)
}

/// "3 years 10 months 10 days".
pub fn span_text(since: Date, today: Date) -> String {
    let (y, m, d) = span(since, today);
    let part = |n: u16, one: &'static str, more: &'static str, vi: &'static str| (n > 0).then(|| format!("{n} {}", tr(if n == 1 { one } else { more }, vi)));
    [part(y, "year", "years", "năm"), part(m, "month", "months", "tháng"), part(d, "day", "days", "ngày")].into_iter().flatten().collect::<Vec<_>>().join(" ")
}

/// A day to celebrate: what, when, days until then.
pub type Party = (String, Date, i64);

/// The coming ones, today's first.
pub fn coming(kind: Kind, since: Date, today: Date, one: bool) -> Vec<Party> {
    let mut out: Vec<Party> = Vec::new();
    let mut add = |what: String, day: Date| {
        let left = number(day) - number(today);
        // (two on one day: the first said)
        if left >= 0 && !out.iter().any(|o| o.2 == left) {
            out.push((what, day, left));
        }
    };
    let word = kind.word();
    let now = count(since, today, one);
    if now < 0 {
        add(tr("The first day", "Ngày bắt đầu").into(), since);
        return out;
    }
    let (years, months, _) = span(since, today);
    let whole = |n: u16, one: &'static str, more: &'static str, vi: &'static str| format!("{}{n} {} {word}", tr("", "Tròn "), tr(if n == 1 { one } else { more }, vi));
    for k in (years..=years + 1).filter(|k| *k > 0) {
        add(whole(k, "year", "years", "năm"), later(since, k, 0));
    }
    let hundred = (now.max(1) + 99) / 100 * 100;
    for n in [hundred, hundred + 100].into_iter().chain(FUN.into_iter().filter(|n| *n >= now && *n < now + 200)) {
        add(format!("{} {} {word}", grouped(n), tr("days", "ngày")), date_of(number(since) + n - one as i64));
    }
    // the months, in the first year
    if years == 0 {
        for k in (months..=months + 1).filter(|k| (1..12).contains(k)) {
            add(whole(k, "month", "months", "tháng"), later(since, 0, k));
        }
    }
    // the days of the year for them
    for (d, m, en, vi) in if kind == Kind::Love { &FESTS[..] } else { &ALONE } {
        let y = today.0 + ((*m, *d) < (today.1, today.2)) as u16;
        add(tr(en, vi).into(), (y, *m, *d));
    }
    out.sort_by_key(|o| o.2);
    out
}

/// The coming ones of what is counted, the nearest first.
pub fn all_coming(today: Date) -> Vec<Party> {
    let kind = kind();
    let mut all = if kind == Kind::Love { days().iter().map(|d| d.party(today)).collect() } else { Vec::new() };
    if let Some(since) = kind.since() {
        all.extend(coming(kind, since, today, from_one()));
    }
    all.sort_by_key(|p| p.2);
    all
}

/// What the two of them have on each of these dates, for the calendar: their own days and the
/// anniversaries (the days of the year for everyone are in the calendar as it is).
pub fn on(dates: impl Iterator<Item = Date>) -> Vec<(Date, String)> {
    if kind() != Kind::Love {
        return Vec::new();
    }
    let (own, since, one) = (days(), Kind::Love.since(), from_one());
    dates.flat_map(|date| on_a(date, &own, since, one).into_iter().map(move |what| (date, what))).collect()
}

fn on_a(date: Date, own: &[Day], since: Option<Date>, one: bool) -> Vec<String> {
    let mut out: Vec<String> = own.iter().map(|d| d.party(date)).filter(|p| p.2 == 0).map(|p| p.0).collect();
    match since {
        Some(s) if s == date => out.push(tr("The first day", "Ngày bắt đầu").into()),
        Some(s) if s < date => out.extend(coming(Kind::Love, s, date, one).into_iter().filter(|p| p.2 == 0 && !fest(&p.0)).map(|p| p.0)),
        _ => {}
    }
    out
}

fn fest(what: &str) -> bool {
    FESTS.iter().any(|f| tr(f.2, f.3) == what)
}

// ---------------------------------------------------------------- the couple's own days

/// A day to remember: it comes back every year. With its year known, that many years are told.
#[derive(Clone, Debug, PartialEq)]
pub struct Day {
    pub name: String,
    on: (u16, u16),
    year: Option<u16>,
}

const MAX_DAYS: usize = 40;

impl Day {
    /// When it comes next, and which year that is (0: the day itself, or not known).
    fn next(&self, today: Date) -> (Date, u16) {
        let (m, d) = self.on;
        if let Some(y) = self.year.filter(|y| (*y, m, d) >= today) {
            return ((y, m, d), 0);
        }
        // (born on a 29 February: the 28th in the other years)
        let on = |y: u16| (y, m, d.min(calendar::days(y, m)));
        let next = if on(today.0) >= today { on(today.0) } else { on(today.0 + 1) };
        (next, self.year.map_or(0, |y| next.0 - y))
    }
    pub fn party(&self, today: Date) -> Party {
        let (on, years) = self.next(today);
        let vi = if birthday(&self.name) { "tuổi" } else { "năm" };
        let what = if years == 0 { self.name.clone() } else { format!("{} · {years} {}", self.name, tr(if years == 1 { "year" } else { "years" }, vi)) };
        (what, on, number(on) - number(today))
    }
    /// Only the day and the month are known.
    pub fn yearly(&self) -> bool {
        self.year.is_none()
    }
    /// "20/03/2023", "20/03".
    pub fn date(&self) -> String {
        format!("{:02}/{:02}{}", self.on.1, self.on.0, self.year.map_or(String::new(), |y| format!("/{y}")))
    }
}

/// Names to begin a new day with (a click, then only the date is left to type).
pub const NAMES: [(&str, &str); 5] = [
    ("First kiss", "Nụ hôn đầu"),
    ("First date", "Hẹn hò đầu tiên"),
    ("Their birthday", "Sinh nhật người ấy"),
    ("Wedding day", "Ngày cưới"),
    ("The proposal", "Ngày cầu hôn"),
];

pub fn names() -> [&'static str; 5] {
    NAMES.map(|(en, vi)| tr(en, vi))
}

/// "First kiss 20/3/2023", "20/3 her birthday": the date may stand anywhere in it.
fn read_day(typed: &str) -> Option<Day> {
    let words: Vec<&str> = typed.split_whitespace().collect();
    let date = |w: &str| {
        let w = w.trim_matches(|c: char| !c.is_ascii_digit());
        // (2000: any day there is, the 29th of February too)
        parse_date(w).map(|d| (d, true)).or_else(|| Some((parse_date(&format!("{w}/2000"))?, false)))
    };
    let (at, ((y, m, d), known)) = words.iter().enumerate().rev().find_map(|(i, w)| Some((i, date(w)?)))?;
    let mut name: Vec<&str> = words.iter().enumerate().filter(|w| w.0 != at).map(|w| *w.1).collect();
    while name.last().is_some_and(|w| matches!(w.to_lowercase().as_str(), "ngày" | "vào" | "on" | "-" | ":" | "=" | "·")) {
        name.pop();
    }
    let name: String = name.join(" ").chars().filter(|c| !c.is_control()).take(40).collect();
    // (cut at a space, it would read a little shorter the next time)
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(Day { name, on: (m as u16, d as u16), year: known.then_some(y as u16) })
}

fn birthday(name: &str) -> bool {
    let name = name.to_lowercase();
    name.contains("sinh nhật") || name.contains("birthday")
}

/// Something in it is meant as a date ("20/3", but "31/2/2023" too).
fn dated(typed: &str) -> bool {
    typed.split_whitespace().any(|w| w.split(['/', '.', '-']).filter(|p| p.starts_with(|c: char| c.is_ascii_digit())).count() > 1)
}

const NOT_READ: (&str, &str) = ("Name it, then the date: First kiss 20/3/2023", "Ghi tên rồi tới ngày: Nụ hôn đầu 20/3/2023");

/// The day that "Add" would add: the name typed, on the date typed with it, else on the one picked
/// in the calendar. None: no name yet (or a date that is none).
pub fn drafted(typed: &str, picked: Date, today: Date) -> Option<Day> {
    if dated(typed) {
        return read_day(typed);
    }
    // (a birthday picked in this year's calendar says when it comes, not when they were born)
    let born = !birthday(typed) || picked.0 + 1 < today.0;
    read_day(&format!("{typed} {:02}/{:02}{}", picked.2, picked.1, if born { format!("/{:04}", picked.0) } else { String::new() }))
}

/// The name typed goes on the date picked in the calendar.
pub fn add_picked(picked: Date, today: Date) -> Result<(), &'static str> {
    let typed = text(NEW_DAY);
    if typed.is_empty() {
        return Ok(());
    }
    add_day(drafted(&typed, picked, today).ok_or(tr(NOT_READ.0, NOT_READ.1))?)?;
    DRAFT.lock().unwrap().clear();
    together::changed(true);
    Ok(())
}

/// The love count is deleted from this computer: the day, the days to remember, the other one's
/// name and picture. The days single and one's own name and picture stay.
pub fn wipe() {
    for k in ["LoveSince", "LoveB", "LoveDays", "LoveTouch", "LoveSaid"] {
        reg::set_string(k, "");
    }
    reg::set_string("LoveBond", "");
    DRAFT.lock().unwrap().clear();
    let _ = std::fs::remove_file(picture(true));
    PICTURES.fetch_add(1, Ordering::Relaxed);
}

/// The first of the couple's own days that falls on a date, for the calendar to change it there.
pub fn own_on(date: Date) -> Option<String> {
    if kind() != Kind::Love { None } else { days().into_iter().find(|d| d.party(date).2 == 0).map(|d| d.name) }
}

/// ... another name for it (empty: it is taken away).
pub fn rename_on(date: Date, name: &str) {
    let mut all = days();
    let Some(at) = all.iter().position(|d| d.party(date).2 == 0) else { return };
    let name: String = name.trim().chars().take(40).collect();
    let name = name.trim();
    if name == all[at].name {
        return;
    }
    if name.is_empty() { drop(all.remove(at)) } else { all[at].name = name.into() }
    // (read again: a name twice, or one that would read as a date)
    reg::set_string("LoveDays", &both_days(&days_text(&all), ""));
    together::changed(true);
}

/// The days added, as they were added.
pub fn days() -> Vec<Day> {
    // (kept as "name TAB date", a line each: read the way they are typed)
    reg::get_string("LoveDays").unwrap_or_default().lines().filter_map(read_day).collect()
}

/// The list as the room of the two has it.
pub fn take_days(text: &str) {
    reg::set_string("LoveDays", &both_days(text, ""));
}

/// Two lists in one (a name twice: the first one counts).
pub fn both_days(a: &str, b: &str) -> String {
    let mut all: Vec<Day> = Vec::new();
    for d in a.lines().chain(b.lines()).filter_map(read_day) {
        if all.len() < MAX_DAYS && !all.iter().any(|o| o.name.to_lowercase() == d.name.to_lowercase()) {
            all.push(d);
        }
    }
    days_text(&all)
}

fn days_text(days: &[Day]) -> String {
    days.iter().map(|d| format!("{}\t{}", d.name, d.date())).collect::<Vec<_>>().join("\n")
}

fn save_days(days: &[Day]) {
    reg::set_string("LoveDays", &days_text(days));
}

fn add_day(day: Day) -> Result<(), &'static str> {
    let mut all = days();
    // (the same name again: its date put right)
    all.retain(|d| d.name.to_lowercase() != day.name.to_lowercase());
    if all.len() >= MAX_DAYS {
        return Err(tr("The list is full", "Danh sách đã đầy"));
    }
    all.push(day);
    save_days(&all);
    Ok(())
}

pub fn remove_day(at: usize) {
    let mut all = days();
    if at < all.len() {
        all.remove(at);
        save_days(&all);
        together::changed(true);
    }
}

/// What its notifications are called.
pub fn app() -> &'static str {
    tr("Love days", "Ngày yêu")
}

/// The other one did this (HEART, KISS, HUG, MISS), so many times: "sent you 3 kisses".
pub fn got_text(what: u8, n: u32) -> String {
    let (one, more, vi) = match what {
        KISS => ("sent you a kiss", "kisses", ("hôn bạn một cái", "hôn bạn", "cái")),
        HUG => ("sent you a hug", "hugs", ("ôm bạn một cái", "ôm bạn", "cái")),
        MISS => ("is thinking of you", "", ("đang nhớ bạn", "nhớ bạn", "lần")),
        _ => ("sent you a heart", "hearts", ("thả tim cho bạn", "thả tim cho bạn", "lần")),
    };
    match (n, what) {
        (0..=1, _) => tr(one, vi.0).into(),
        (_, MISS) => format!("{} {n} {}", tr("missed you", vi.1), tr("times", vi.2)),
        _ => format!("{} {n} {}", tr("sent you", vi.1), tr(more, vi.2)),
    }
}

/// "Hôn × 3": in the list of what went between the two.
pub fn felt_text(what: u8, n: u32) -> String {
    let (sign, en, vi) = [("\u{2764}", "A heart", "Thả tim"), ("\u{1F48B}", "A kiss", "Hôn"), ("\u{1F917}", "A hug", "Ôm"), ("\u{1F4AD}", "Miss you", "Nhớ")][(what as usize).min(3)];
    format!("{sign} {}{}", tr(en, vi), if n > 1 { format!(" × {n}") } else { String::new() })
}

/// "Lan sent you a song": over what came from the other one.
pub fn sent_text(who: &str, what: u8, song: bool) -> String {
    let did = match what {
        IDEA => tr("has an idea", "rủ bạn"),
        PIC => tr("sent you a picture", "gửi bạn một tấm ảnh"),
        _ if song => tr("sent you a song", "gửi bạn một bài hát"),
        _ => tr("says", "nhắn cho bạn"),
    };
    format!("{who} {did}")
}

// ---------------------------------------------------------------- kisses, hugs, sweet words

/// What a click on the love page does (Hit::LoveTouch): the first four are only felt, the last
/// two say something.
pub const HEART: u8 = 0;
pub const KISS: u8 = 1;
pub const HUG: u8 = 2;
pub const MISS: u8 = 3;
pub const WORDS: u8 = 4;
pub const IDEA: u8 = 5;
/// The song that plays here. It goes over as words, so any mig or phone can read it:
/// "🎵 Title · Artist https://youtu.be/…".
pub const SONG: u8 = 6;
/// What to eat, a question, words of one's own: over there they are an idea or words (`wire`).
pub const EAT: u8 = 7;
pub const ASK: u8 = 8;
pub const OWN: u8 = 9;
/// A picture (love_pic.rs). Its text here is its number at the server; over the line it is words
/// (`pic_words`) with "pic", so a mig from before there were pictures says at least that.
pub const PIC: u8 = 10;

pub fn pic_words() -> &'static str {
    tr("📷 Picture", "📷 Ảnh")
}

pub fn wire(what: u8) -> u8 {
    match what {
        EAT => IDEA,
        ASK | OWN | SONG => WORDS,
        _ => what,
    }
}
const NOTE: &str = "🎵";

fn song_words(title: &str, artist: &str, video: Option<&str>) -> String {
    let short = |t: &str, n| t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>().trim_end().to_string();
    let mut words = format!("{NOTE} {}", short(title, 100));
    let artist = short(artist, 40);
    if !artist.is_empty() {
        words += &format!(" · {artist}");
    }
    if let Some((_, id)) = video.and_then(video_link::youtube).as_deref().and_then(|u| u.split_once("?v=")) {
        words += &format!(" https://youtu.be/{id}");
    }
    words
}

/// What plays now, as words for the other one: a song, or a video on YouTube (a reel has no name).
pub fn now_playing(m: Option<&sys::Media>) -> Option<String> {
    let m = m.filter(|m| !m.title.trim().is_empty() && !["TikTok", "Facebook", "Instagram"].iter().any(|p| m.source.starts_with(p)))?;
    Some(song_words(&m.title, &discord::artist(&m.artist), m.video_url.as_deref()))
}

/// Words that are a song: what to show of them, and where it plays. (Always YouTube, the address
/// made here: what comes from over there opens nothing else.)
pub fn song(words: &str) -> Option<(String, String)> {
    let mut url = None;
    let rest: Vec<&str> = words.split_whitespace().filter(|w| {
        let found = if url.is_none() { video_link::youtube(&w.replacen("://music.", "://www.", 1)) } else { None };
        let keep = found.is_none();
        url = found.or(url.take());
        keep
    }).collect();
    let shown = if rest.is_empty() { words.trim().to_string() } else { rest.join(" ") };
    let search = || shown.strip_prefix(NOTE).map(|t| format!("https://www.youtube.com/results?search_query={}", net::enc(t.trim())));
    let url = url.or_else(search)?;
    Some((shown, url))
}

/// The same with its video looked up, if it is not known yet (this asks YouTube).
pub fn with_video(words: String) -> String {
    match song(&words) {
        Some((shown, url)) if !url.contains("?v=") => match discord::youtube(shown.trim_start_matches(NOTE).trim()) {
            Some((id, _)) => format!("{shown} https://youtu.be/{id}"),
            None => words,
        },
        _ => words,
    }
}

/// How one feels today, from 1 as it is kept and sent (page.html has them too: change both).
pub const MOODS: [(&str, &str, &str); 6] = [
    ("😊", "Happy", "Vui"),
    ("😴", "Tired", "Mệt"),
    ("😘", "Missing you", "Nhớ"),
    ("⏰", "Busy", "Bận"),
    ("😢", "Sad", "Buồn"),
    ("😤", "Sulking", "Dỗi"),
];

pub fn mood_name(mood: u8) -> Option<(&'static str, &'static str)> {
    MOODS.get((mood as usize).checked_sub(1)?).map(|m| (m.0, tr(m.1, m.2)))
}

/// Kisses, hugs and misses: today's, and all there were.
pub fn touches(today: Date) -> ([u32; 3], [u32; 3]) {
    let saved = reg::get_string("LoveTouch").unwrap_or_default();
    let mut parts = saved.split(' ');
    let same = parts.next() == Some(stamp(today).as_str());
    let n: Vec<u32> = parts.map(|p| p.parse().unwrap_or(0)).collect();
    let three = |from: usize| std::array::from_fn(|i| n.get(from + i).copied().unwrap_or(0));
    (if same { three(0) } else { [0; 3] }, three(3))
}

/// One more of them.
pub fn touch(what: u8, today: Date) {
    let Some(i) = [KISS, HUG, MISS].iter().position(|k| *k == what) else { return };
    let (mut now, mut all) = touches(today);
    now[i] = now[i].saturating_add(1);
    all[i] = all[i].saturating_add(1);
    let n = now.iter().chain(&all).map(u32::to_string).collect::<Vec<_>>().join(" ");
    reg::set_string("LoveTouch", &format!("{} {n}", stamp(today)));
}

fn stamp((y, m, d): Date) -> String {
    format!("{y}-{m}-{d}")
}

/// Sweet words to send, and things to do together.
/// Short and plain, the way people text: about the day, a question, a thank you. When each one fits:
/// 0 any time, 1.. the mood the other one chose (MOODS), MORNING, LATE. {me} and {you}: CALLS.
pub const SAY: [(u8, &str, &str); 34] = [
    (0, "Have you eaten yet?", "Ăn gì chưa đó?"),
    (0, "Anything good today? Tell me.", "Nay có gì vui không, kể {me} nghe với."),
    (0, "I just thought of you and missed you.", "Tự nhiên nhớ {you} ghê."),
    (0, "What are you up to? I bet you forgot to drink water again.", "Đang làm gì đó? Chắc lại quên uống nước rồi."),
    (0, "Text me when you get home, okay?", "Về tới nhà thì nhắn {me} một tiếng nha."),
    (0, "Thanks for always listening to my rambling.", "Cảm ơn {you} vì lúc nào cũng chịu nghe {me} nói linh tinh."),
    (0, "Nothing really. I just wanted to text you.", "Không có gì đâu, muốn nhắn cho {you} thôi."),
    (0, "I don't say it much, but I love you a lot.", "{Me} ít nói ra thôi, chứ thương {you} nhiều lắm."),
    (0, "I feel calmer with you around.", "Có {you} bên cạnh, {me} thấy yên tâm hơn nhiều."),
    (0, "Thanks for putting up with me on my grumpy days.", "Mấy hôm {me} khó tính, cảm ơn {you} đã nhịn {me} nha."),
    (0, "I haven't said it in a while: I love you.", "Lâu rồi chưa nói: {me} yêu {you}."),
    (0, "Don't worry too much. We'll figure it out together.", "Đừng lo quá, có gì mình cùng tính."),
    (0, "Just be yourself. That's who I love.", "{You} cứ là {you} thôi, {me} thương vậy đó."),
    (0, "Call me for a bit tonight? I want to hear your voice.", "Tối nay gọi cho {me} chút nha, muốn nghe giọng {you}."),
    (0, "If it gets too much, tell me. Don't carry it alone.", "Có gì mệt thì nói {me} nghe, đừng chịu một mình."),
    (0, "I know how hard you've been trying lately. I see it.", "{Me} biết dạo này {you} cố gắng nhiều. {Me} thấy hết đó."),
    (MORNING, "Up yet? Eat something before you go.", "Dậy chưa? Nhớ ăn sáng rồi hẵng đi nha."),
    (MORNING, "Good morning. Take care on the road.", "Chào buổi sáng. Đi đường cẩn thận nha."),
    (MORNING, "The first thing I wanted to do today was text you.", "Mở mắt ra là muốn nhắn cho {you} rồi."),
    (LATE, "It's late. Put the phone down and sleep. We'll talk tomorrow.", "Khuya rồi, cất điện thoại ngủ đi. Mai nói tiếp."),
    (LATE, "Sleep well. I'll text you again tomorrow.", "Ngủ ngon nha. Mai {me} lại nhắn."),
    (LATE, "You did enough today. Get some rest.", "Hôm nay vậy là nhiều rồi, nghỉ đi nha."),
    (1, "Seeing you happy makes me happy too.", "Thấy {you} vui là {me} cũng vui theo."),
    (1, "What's the good news? Tell me too.", "Có chuyện gì vui vậy, kể {me} nghe ké với."),
    (2, "Tired? Take a break. The work will still be there tomorrow.", "Mệt thì nghỉ chút đi, việc còn đó mai làm."),
    (2, "Rough day? Tell me what you need.", "Hôm nay mệt hả? Cần gì cứ nói {me}."),
    (3, "I miss you too.", "{Me} cũng nhớ {you} nè."),
    (3, "Miss me? Call me.", "Nhớ thì gọi cho {me} đi."),
    (4, "Go on with your work. No need to answer right away.", "Bận thì cứ làm đi, chưa cần trả lời {me} đâu."),
    (4, "Text me when you're done. And don't skip a meal.", "Xong việc thì nhắn {me} nha, đừng bỏ bữa."),
    (5, "What's wrong? Can you tell me about it?", "Sao buồn vậy? Kể {me} nghe được không?"),
    (5, "You don't have to talk about it. I'm here.", "Không muốn kể cũng không sao, có {me} ở đây."),
    (6, "Are you mad at me? I'm sorry.", "Giận {me} hả? Cho {me} xin lỗi nha."),
    (6, "Can we talk for a bit? I don't want us to stay mad.", "Nói chuyện với {me} chút được không? {Me} không muốn giận nhau lâu."),
];
const MORNING: u8 = 10;
const LATE: u8 = 11;
/// What the two call themselves and each other (Vietnamese has no plain "I" and "you").
pub const CALLS: [(&str, &str); 5] = [("mình", "bạn"), ("anh", "em"), ("em", "anh"), ("chồng", "vợ"), ("vợ", "chồng")];
const DO: [(&str, &str); 19] = [
    ("A walk tonight, then ice cream?", "Tối nay đi dạo một vòng rồi ăn kem không?"),
    ("Let's get up early this weekend and have breakfast out.", "Cuối tuần dậy sớm đi ăn sáng với nhau nha."),
    ("Let's go to the market and cook a meal together.", "Đi chợ mua đồ về nấu chung một bữa đi."),
    ("Movie tonight? You pick it, I'll bring the snacks.", "Tối nay xem phim đi, {you} chọn phim, {me} lo đồ ăn vặt."),
    ("Want to just ride around for a while?", "Chạy xe vòng vòng hóng gió không?"),
    ("Coffee somewhere? We can each bring a book.", "Đi cà phê đi, mỗi đứa mang một cuốn sách cũng được."),
    ("Want to catch the sunset today? Somewhere close.", "Chiều nay đi ngắm hoàng hôn không? Gần gần thôi."),
    ("Let's go get that food you've been craving.", "Đi ăn món {you} đang thèm đi."),
    ("Let's tidy up together, then order something.", "Ở nhà dọn dẹp chung rồi gọi gì đó ăn nha."),
    ("Let's look through our old photos. It'll be funny.", "Lôi ảnh cũ ra xem chung đi, chắc buồn cười lắm."),
    ("Let's play something. The loser does the dishes.", "Chơi chung trò gì đi, ai thua thì rửa bát."),
    ("Come grocery shopping with me?", "Đi siêu thị với {me} không? Mua ít đồ rồi về."),
    ("Let's plan a trip. We can take our time saving up for it.", "Mình lên kế hoạch đi xa một chuyến đi, để dành từ từ cũng được."),
    ("Phones away tonight, let's just talk.", "Tối nay cất điện thoại, ngồi nói chuyện thôi nha."),
    ("Night market tonight?", "Tối nay đi lượn chợ đêm không?"),
    ("Let's go take some new pictures of us.", "Đi chụp vài tấm ảnh mới của hai đứa đi."),
    ("Let's try cooking something new. If it's bad, we order in.", "Thử nấu một món mới đi, dở thì gọi đồ ăn."),
    ("Can't meet? Let's start the same movie and stay on the phone.", "Chưa gặp được thì mở phim cùng lúc rồi gọi cho nhau nha."),
    ("Let's go back to a place from when we first met. I wonder if it's still there.", "Quay lại chỗ hồi mới quen đi, không biết giờ còn không."),
];
/// Dishes, for when neither can think of any.
const EATS: [(&str, &str); 32] = [
    ("pho", "phở"),
    ("bun cha", "bún chả"),
    ("bun bo Hue", "bún bò Huế"),
    ("tofu and noodles with shrimp paste", "bún đậu mắm tôm"),
    ("crab noodle soup", "bún riêu"),
    ("mi Quang", "mì Quảng"),
    ("hu tieu", "hủ tiếu"),
    ("thick noodle soup", "bánh canh"),
    ("banh xeo", "bánh xèo"),
    ("banh mi", "bánh mì"),
    ("broken rice", "cơm tấm"),
    ("chicken rice", "cơm gà"),
    ("grilled pork noodles", "bún thịt nướng"),
    ("nem nuong", "nem nướng"),
    ("fresh spring rolls", "gỏi cuốn"),
    ("Thai hotpot", "lẩu Thái"),
    ("beef hotpot", "lẩu bò"),
    ("barbecue", "đồ nướng"),
    ("snails", "ốc"),
    ("rice paper salad", "bánh tráng trộn"),
    ("sticky rice", "xôi"),
    ("rice porridge", "cháo"),
    ("spicy noodles", "mì cay"),
    ("tokbokki", "tokbokki"),
    ("fried chicken", "gà rán"),
    ("pizza", "pizza"),
    ("sushi", "sushi"),
    ("spaghetti", "mì Ý"),
    ("dim sum", "dimsum"),
    ("fried rice", "cơm chiên"),
    ("instant noodles with two eggs", "mì gói thêm hai quả trứng"),
    ("something sweet", "chè"),
];
/// Questions to get to know each other better.
const ASKS: [(&str, &str); 20] = [
    ("Is there something on your mind lately that you haven't told me?", "Dạo này có chuyện gì {you} lo mà chưa nói không?"),
    ("Which meal of ours do you remember best?", "Bữa nào hai đứa đi ăn mà {you} nhớ nhất?"),
    ("What do I do that makes you feel most loved?", "{Me} làm gì thì {you} thấy được thương nhất?"),
    ("Is there something you'd like me to change? Be honest.", "Có điều gì {you} muốn {me} sửa không? Nói thật nha."),
    ("If tomorrow were a day off, how would you spend it?", "Nếu mai được nghỉ, {you} muốn làm gì cả ngày?"),
    ("Which song makes you think of me?", "Bài hát nào làm {you} nhớ tới {me}?"),
    ("What did you want to be as a child?", "Hồi nhỏ {you} thích lớn lên làm gì?"),
    ("What would you like us to get done next year?", "Năm sau {you} muốn hai đứa mình làm được chuyện gì?"),
    ("What was the hardest part of today?", "Chuyện gì hôm nay làm {you} mệt nhất?"),
    ("What made you laugh today?", "Hôm nay có chuyện gì làm {you} cười không?"),
    ("When you're sad, should I talk or just sit with you?", "Lúc buồn {you} muốn {me} nói chuyện hay chỉ ngồi cạnh thôi?"),
    ("Where would you most like to go with me?", "{You} muốn đi đâu cùng {me} nhất?"),
    ("Which habit of mine makes you laugh most?", "Tật nào của {me} làm {you} buồn cười nhất?"),
    ("When were you proudest of us?", "Lúc nào {you} thấy tự hào về hai đứa mình nhất?"),
    ("Is there a day of ours you'd live again?", "Có ngày nào của hai đứa mà {you} muốn sống lại một lần nữa không?"),
    ("After a fight, who should make up first?", "Cãi nhau xong thì theo {you} ai nên làm lành trước?"),
    ("What little thing makes your whole day?", "Điều nhỏ xíu nào làm {you} vui cả ngày?"),
    ("Have I forgotten something that matters to you lately?", "Dạo này {me} có quên điều gì quan trọng với {you} không?"),
    ("What did you think of me when we first met?", "Hồi mới quen, {you} nghĩ gì về {me}?"),
    ("What do you want most in our future home?", "Nhà sau này {you} muốn có cái gì nhất?"),
];


/// What one calls oneself and the other in these lines: one of CALLS, or as typed. The other one
/// has it the other way round.
pub fn call() -> (String, String) {
    let kept = reg::get_string("LoveCall").unwrap_or_default();
    let (me, you) = kept.split_once('\t').unwrap_or(CALLS[0]);
    (me.into(), you.into())
}

pub fn set_call(me: &str, you: &str) {
    let tidy = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(MAX_CALL).collect::<String>().trim().to_string();
    let (me, you) = (tidy(me), tidy(you));
    if !me.is_empty() && !you.is_empty() {
        reg::set_string("LoveCall", &format!("{me}\t{you}"));
    }
}
pub const MAX_CALL: usize = 16;

/// Words for "I" that anyone says of oneself: with them the pair is the same from both sides
/// (else the other one has it the other way round).
pub const SELF: [&str; 6] = ["mình", "tớ", "tôi", "tui", "tao", "ta"];

/// ... said by the other one: as it is from here.
pub fn set_call_from(me: &str, you: &str) {
    if SELF.contains(&me.trim().to_lowercase().as_str()) { set_call(me, you) } else { set_call(you, me) }
}

pub fn next_call() {
    let (me, you) = call();
    let next = CALLS.iter().position(|c| *c == (&me, &you)).map_or(0, |at| (at + 1) % CALLS.len());
    set_call(CALLS[next].0, CALLS[next].1);
    together::changed(true);
}

fn called(line: &str, (me, you): (&str, &str)) -> String {
    let big = |w: &str| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1)).collect::<String>();
    line.replace("{me}", me).replace("{you}", you).replace("{Me}", &big(me)).replace("{You}", &big(you))
}

/// The first sweet words on a day to celebrate are about it.
fn wish(today: Date) -> Option<String> {
    let what = all_coming(today).into_iter().find(|p| p.2 == 0)?.0;
    let own = days().iter().any(|d| d.party(today).0 == what);
    wish_for(&what, own, &text(NAME_B))
}

fn wish_for(what: &str, own: bool, mate: &str) -> Option<String> {
    let line = if birthday(what) {
        // (one's own, or a child's: not for this)
        let lower = what.to_lowercase();
        let theirs = ["người ấy", "their"].iter().any(|w| lower.contains(w)) || !mate.is_empty() && lower.contains(&mate.to_lowercase());
        if !theirs {
            return None;
        }
        tr("Happy birthday! I hope this year is kind to you. I love you.", "Chúc mừng sinh nhật {you}! Tuổi mới bớt lo, nhiều chuyện vui nha. {Me} thương {you} lắm.").into()
    } else if own {
        format!("{} “{what}” {}", tr("Today is", "Hôm nay là ngày"), tr("day. Do you remember?", "đó, {you} nhớ không?"))
    } else if fest(what) {
        let name = what.rsplit_once(' ').map_or(what, |w| w.0);
        format!("{}{name}{}", tr("Happy ", ""), tr("! I love you.", " vui vẻ nha {you}. {Me} thương {you}."))
    } else {
        format!("{} {}{}", tr("Today it is", "Hôm nay"), what.replacen("Tròn", "tròn", 1), tr(". Thank you for all of it.", " rồi đó. Cảm ơn {you} đã ở cạnh {me}."))
    };
    Some(line)
}

/// Stands for the wish among the lines.
const WISH: usize = usize::MAX;

/// The line that is `at` in its list, with what the two call each other.
pub fn line_at(what: u8, at: usize) -> String {
    let of = |all: &[(&'static str, &'static str)]| { let l = all[at % all.len()]; tr(l.0, l.1).to_string() };
    let line = match what {
        IDEA => of(&DO),
        ASK => of(&ASKS),
        EAT => {
            let (en, vi) = match hour() {
                4..=9 => ("this morning", "Sáng nay"),
                10..=13 => ("for lunch", "Trưa nay"),
                14..=16 => ("this afternoon", "Chiều nay"),
                _ => ("tonight", "Tối nay"),
            };
            if crate::i18n::is_vi() { format!("{vi} ăn {} không?", of(&EATS)) } else { format!("How about {} {en}?", of(&EATS)) }
        }
        _ if at == WISH => wish(today()).unwrap_or_default(),
        _ => tr(SAY[at % SAY.len()].1, SAY[at % SAY.len()].2).into(),
    };
    let (me, you) = call();
    called(&line, (&me, &you))
}

fn today() -> Date {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    (t.wYear, t.wMonth, t.wDay)
}

pub fn hour() -> u16 {
    unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour
}

/// Another line than the `last` one: (which, the line). The first is for today if there is
/// something to celebrate, else for how the other one feels, else for the hour.
pub fn line(what: u8, last: Option<usize>) -> (usize, String) {
    let other = |n: usize| any((0..n).filter(|i| Some(*i) != last));
    let at = match what {
        IDEA => other(DO.len()),
        EAT => other(EATS.len()),
        ASK => other(ASKS.len()),
        _ if last.is_none() && wish(today()).is_some() => WISH,
        _ => any(fitting(hour(), together::mood(true), last).into_iter()),
    };
    (at, line_at(what, at))
}

fn any(all: impl Iterator<Item = usize>) -> usize {
    let all: Vec<usize> = all.collect();
    all[crate::ask_more::random(all.len() as u32) as usize]
}

/// The sweet words that fit now; at first only the ones that fit best.
fn fitting(hour: u16, mood: Option<u8>, last: Option<usize>) -> Vec<usize> {
    let time = match hour {
        5..=9 => MORNING,
        22.. | 0..=3 => LATE,
        _ => 0,
    };
    let of = |when: &[u8]| (0..SAY.len()).filter(|i| Some(*i) != last && when.contains(&SAY[*i].0)).collect::<Vec<_>>();
    let mood = mood.unwrap_or(0);
    if last.is_some() { of(&[0, time, mood]) } else { of(&[if mood > 0 { mood } else { time }]) }
}

/// "1.411": a thousand's mark the way the language writes it.
pub fn grouped(n: i64) -> String {
    crate::peek::group(n.unsigned_abs())
}

/// "today", "tomorrow", "in 52 days".
pub fn left_text(n: i64) -> String {
    match n {
        0 => tr("today", "hôm nay").into(),
        1 => tr("tomorrow", "ngày mai").into(),
        n => format!("{} {n} {}", tr("in", "còn"), tr("days", "ngày")),
    }
}

/// The cards for days to celebrate: today's, and the ones a day and a week ahead (but not a
/// holiday the calendar has a card for).
pub fn news(today: Date) -> Vec<Party> {
    let told = |p: &Party| p.2 < 2 && calendar::holiday(p.1).is_some() && fest(&p.0);
    all_coming(today).into_iter().filter(|p| matches!(p.2, 0 | 1 | 7) && !told(p)).collect()
}

/// What the closed island and the widget show: (kind, the count, what it says in full).
pub fn pin(today: Date) -> Option<(Kind, String, String)> {
    let k = kind();
    let n = k.now(today)?;
    let who = if k == Kind::Love { [text(NAME_A), text(NAME_B)].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" & ") } else { String::new() };
    let says = if n < 0 { left_text(-n) } else { format!("{} {} {}", grouped(n), tr("days", "ngày"), k.word()) };
    Some((k, if n < 0 { format!("−{}", grouped(n)) } else { grouped(n) }, if who.is_empty() { says } else { format!("{who} · {says}") }))
}

// ---------------------------------------------------------------- what went between the two

/// A kiss or words, from here (or another device of one's own) or from over there: so many times,
/// last when (Unix).
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub me: bool,
    pub what: u8,
    pub n: u32,
    pub at: i64,
    pub text: String,
}
const MAX_LOG: usize = 40;

fn read_log(kept: &str) -> Vec<Said> {
    kept.lines().filter_map(|l| {
        let mut p = l.splitn(5, '\t');
        Some(Said { me: p.next()? == "1", what: p.next()?.parse().ok()?, n: p.next()?.parse().ok()?, at: p.next()?.parse().ok()?, text: p.next()?.into() })
    }).collect()
}

/// The newest first; a kiss soon after a kiss counts with it.
fn logged(kept: &str, mut new: Said) -> String {
    new.text = new.text.replace(['\t', '\n', '\r'], " ");
    let mut all = read_log(kept);
    match all.first_mut().filter(|l| new.what < WORDS && (l.me, l.what) == (new.me, new.what) && (new.at - l.at).abs() < 600) {
        Some(l) => (l.n, l.at) = (l.n + 1, new.at),
        // (words that did not come over)
        None if new.what >= WORDS && new.text.is_empty() => {}
        None => all.insert(0, new),
    }
    all.truncate(MAX_LOG);
    all.iter().map(|s| format!("{}\t{}\t{}\t{}\t{}", s.me as u8, s.what, s.n, s.at, s.text)).collect::<Vec<_>>().join("\n")
}

/// Something came over that no one looked at yet.
pub static UNREAD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn log(new: Said) {
    reg::set_string("LoveLog", &logged(&reg::get_string("LoveLog").unwrap_or_default(), new));
}

pub fn log_all() -> Vec<Said> {
    read_log(&reg::get_string("LoveLog").unwrap_or_default())
}

/// "09:12" today, "24/12" before.
pub fn said_when(at: i64) -> String {
    let (y, m, d) = date_of((at + crate::ical::local_offset(at)).div_euclid(86400));
    if (y, m, d) == today() { crate::ical::hhmm(at) } else { format!("{d:02}/{m:02}") }
}

// ---------------------------------------------------------------- the two pictures

/// Goes up when a picture changes (its place in the picture cache).
pub static PICTURES: AtomicU32 = AtomicU32::new(0);

pub fn picture(second: bool) -> PathBuf {
    reg::settings_path().with_file_name(if second { "love-2.png" } else { "love-1.png" })
}

/// Keep a small square copy of the picture (its middle), so the original may go.
pub fn keep_picture(second: bool, path: &str) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // (at most 1280 px a side)
    let (w, h, px) = crate::convert::decode(&bytes, 3).or_else(|e| crate::convert::decode_webp(&bytes, 3).ok_or(e)).map_err(|e| e.to_string())?;
    let side = w.min(h);
    if side == 0 {
        return Err("empty picture".into());
    }
    let (x0, y0) = (((w - side) / 2) as usize, ((h - side) / 2) as usize);
    let (s, w) = (side as usize, w as usize);
    let square: Vec<u8> = (0..s).flat_map(|y| &px[((y0 + y) * w + x0) * 4..][..s * 4]).copied().collect();
    let small = side.min(256);
    let mut px = if small < side { crate::convert::shrink(side, side, &square, small, small) } else { square };
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        p[..3].iter_mut().for_each(|v| *v = (*v as u32 * a / 255) as u8);
    }
    let size = tiny_skia::IntSize::from_wh(small, small).ok_or("no size")?;
    tiny_skia::Pixmap::from_vec(px, size).ok_or("no picture")?.save_png(picture(second)).map_err(|e| e.to_string())?;
    PICTURES.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_together() {
        let since = (2023, 2, 14);
        assert_eq!(count(since, since, true), 1);
        assert_eq!(count(since, (2026, 12, 24), true), 1410);
        assert_eq!(count(since, (2026, 12, 24), false), 1409);
        // a day still to come counts down, whichever way days are counted
        assert_eq!((count((2027, 1, 1), (2026, 12, 24), true), count((2027, 1, 1), (2026, 12, 24), false)), (-8, -8));
        assert_eq!(span(since, (2026, 12, 24)), (3, 10, 10));
        assert_eq!(span(since, (2027, 2, 14)), (4, 0, 0));
        assert_eq!(span((2024, 1, 31), (2024, 2, 29)), (0, 1, 0));
        assert_eq!(span((2024, 1, 31), (2024, 3, 1)), (0, 1, 1));
        assert_eq!(span(since, since), (0, 0, 0));
        // began on a 29 February: the 28th in the other years
        assert_eq!(later((2024, 2, 29), 1, 0), (2025, 2, 28));
    }

    #[test]
    fn a_wish_on_the_day() {
        assert!(wish_for("Tròn 4 năm yêu", false, "").unwrap().contains(" tròn 4 năm yêu"));
        assert!(wish_for("Nụ hôn đầu · 4 năm", true, "").unwrap().contains("“Nụ hôn đầu · 4 năm”"));
        let valentine = tr(FESTS[0].2, FESTS[0].3);
        assert!(!wish_for(valentine, false, "").unwrap().contains("14/2"));
        assert!(wish_for("Sinh nhật người ấy · 24 tuổi", true, "").is_some() && wish_for("Sinh nhật Lan", true, "lan").is_some());
        assert!(wish_for("Sinh nhật mẹ", true, "Lan").is_none() && wish_for("Sinh nhật mình", true, "").is_none());
    }

    #[test]
    fn sweet_words_fit_the_moment() {
        let when = |v: Vec<usize>| v.into_iter().map(|i| SAY[i].0).collect::<std::collections::BTreeSet<_>>().into_iter().collect::<Vec<_>>();
        // the first: how the other one feels, else the hour
        assert_eq!((when(fitting(23, Some(5), None)), when(fitting(23, None, None)), when(fitting(7, None, None)), when(fitting(14, None, None))), (vec![5], vec![LATE], vec![MORNING], vec![0]));
        // then all that fit, never the same one again
        let next = fitting(23, Some(5), Some(0));
        assert!(!next.contains(&0) && when(next) == [0, 5, LATE]);
        for mood in 1..=MOODS.len() as u8 {
            assert!(fitting(12, Some(mood), None).len() > 1);
        }
        assert_eq!(called("{Me} cũng nhớ {you} nè.", ("anh", "em")), "Anh cũng nhớ em nè.");
        for (_, _, vi) in SAY {
            for c in CALLS {
                // (200 letters go over whole)
                let line = called(vi, c);
                assert!(!line.contains('{') && line.chars().count() < 120, "{line}");
            }
        }
        assert!(DO.iter().chain(&ASKS).chain(&EATS).all(|d| !called(d.1, CALLS[0]).contains('{') && !d.0.contains('{')));
        for what in [WORDS, IDEA, EAT, ASK] {
            let (at, first) = line(what, None);
            assert!(!first.is_empty() && line(what, Some(at)).1 != first);
        }
    }

    #[test]
    fn what_was_said_is_kept() {
        let mut log = String::new();
        for (me, what, text, at) in [(false, KISS, "", 1000), (false, KISS, "", 1300), (true, KISS, "", 1400), (true, WORDS, "Ăn gì\tchưa", 1500), (true, WORDS, "", 1501), (false, KISS, "", 9000)] {
            log = logged(&log, Said { me, what, n: 1, at, text: text.into() });
        }
        let all: Vec<_> = read_log(&log).into_iter().map(|s| (s.me, s.what, s.n, s.at, s.text)).collect();
        assert_eq!(all, [(false, KISS, 1, 9000, String::new()), (true, WORDS, 1, 1500, "Ăn gì chưa".into()), (true, KISS, 1, 1400, String::new()), (false, KISS, 2, 1300, String::new())]);
        for i in 0..100 {
            log = logged(&log, Said { me: true, what: WORDS, n: 1, at: i, text: "x".into() });
        }
        assert_eq!(read_log(&log).len(), MAX_LOG);
        assert!(read_log("x\ny\t1\t2\n").is_empty());
    }

    #[test]
    fn a_day_picked_in_the_calendar() {
        let today = (2026, 12, 25);
        let day = |typed, picked| drafted(typed, picked, today).map(|d| (d.name.clone(), d.date()));
        let is = |n: &str, d: &str| Some((n.to_string(), d.to_string()));
        assert_eq!(day(" Nụ hôn đầu ", (2023, 3, 5)), is("Nụ hôn đầu", "05/03/2023"));
        // a date typed goes first; one that is none is no name
        assert_eq!(day("Nụ hôn đầu 20/3/2023", (2026, 1, 1)), is("Nụ hôn đầu", "20/03/2023"));
        assert_eq!((day("Cưới 31/2/2027", (2026, 1, 1)), day("  ", (2026, 1, 1))), (None, None));
        // numbers that are no date are part of the name
        assert_eq!(day("100 ngày yêu", (2024, 2, 29)), is("100 ngày yêu", "29/02/2024"));
        // a birthday: the year only if they could be born in it
        assert_eq!(day("Sinh nhật Lan", (2026, 3, 20)), is("Sinh nhật Lan", "20/03"));
        assert_eq!(day("Sinh nhật Lan", (2027, 3, 20)), is("Sinh nhật Lan", "20/03"));
        assert_eq!(day("Sinh nhật Lan", (2002, 3, 20)), is("Sinh nhật Lan", "20/03/2002"));
    }

    #[test]
    fn what_the_calendar_shows_of_them() {
        let own = [read_day("Hôn 29/2/2024").unwrap(), read_day("Lan 20/3").unwrap()];
        let on = |date| on_a(date, &own, Some((2023, 2, 14)), true);
        assert_eq!((on((2024, 2, 29)), on((2025, 2, 28))), (vec!["Hôn".to_string()], vec![format!("Hôn · 1 {}", tr("year", "năm"))]));
        assert!(on((2023, 2, 28)).is_empty() && on((2020, 3, 20)) == ["Lan"] && on((2027, 3, 20)) == ["Lan"]);
        // the day it began, its anniversaries, the hundredth day; not before, and no Valentine's
        assert_eq!((on((2023, 2, 14)).len(), on((2024, 2, 14)).len(), on((2023, 5, 24)).len()), (1, 1, 1));
        assert!(on((2022, 2, 14)).is_empty() && on((2023, 3, 8)).is_empty());
    }

    #[test]
    fn a_song_goes_over_as_words() {
        let id = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";
        let w = song_words(" Nơi này\ncó anh ", "Sơn Tùng M-TP", Some(id));
        assert_eq!(w, "🎵 Nơi này có anh · Sơn Tùng M-TP https://youtu.be/dQw4w9WgXcQ");
        assert_eq!(song(&w), Some(("🎵 Nơi này có anh · Sơn Tùng M-TP".into(), id.into())));
        // no video known (or a reel's): the search
        for v in [None, Some("https://www.tiktok.com/@a/video/123456789012345678")] {
            let w = song_words("Lạc trôi", "", v);
            assert_eq!(song(&w), Some(("🎵 Lạc trôi".into(), "https://www.youtube.com/results?search_query=L%E1%BA%A1c%20tr%C3%B4i".into())));
        }
        // the longest still goes over whole (200 letters are taken there)
        let long = song_words(&"ộ ".repeat(300), &"ạ".repeat(300), Some(id));
        assert!(long.chars().count() <= 200 && song(&long).unwrap().1 == id);
        // pasted on a phone, with words around it or alone
        assert_eq!(song("nghe nè https://music.youtube.com/watch?v=dQw4w9WgXcQ&si=x nha"), Some(("nghe nè nha".into(), id.into())));
        assert_eq!(song("https://youtu.be/dQw4w9WgXcQ?si=abc"), Some(("https://youtu.be/dQw4w9WgXcQ?si=abc".into(), id.into())));
        // only words, or a link to somewhere else: nothing to open
        for no in ["", "Yêu bạn", "https://example.com/watch?v=dQw4w9WgXcQ", "https://www.youtube.com.example.com/watch?v=dQw4w9WgXcQ", "file:///C:/x.exe", "https://youtu.be/short", "http://youtu.be@example.com/dQw4w9WgXcQ"] {
            assert_eq!(song(no), None, "{no}");
        }
        // (a note before it makes it a search, not a way out)
        assert!(song("🎵 https://example.com/x.exe").unwrap().1.starts_with("https://www.youtube.com/results?search_query=https%3A%2F%2F"));
    }

    #[test]
    #[ignore = "asks YouTube"]
    fn a_songs_video_is_found() {
        let words = with_video(song_words("Nơi này có anh", "Sơn Tùng M-TP", None));
        println!("{words}");
        assert!(song(&words).unwrap().1.contains("/watch?v="), "{words}");
    }

    #[test]
    fn a_day_typed_as_a_line() {
        let read = |s| read_day(s).map(|d| (d.name.clone(), d.date()));
        let is = |n: &str, d: &str| Some((n.to_string(), d.to_string()));
        assert_eq!(read("Nụ hôn đầu 20/3/2023"), is("Nụ hôn đầu", "20/03/2023"));
        assert_eq!(read("  12/5  Sinh nhật Lan "), is("Sinh nhật Lan", "12/05"));
        assert_eq!(read("Cưới ngày 20-10-2027."), is("Cưới", "20/10/2027"));
        assert_eq!(read("Lan 29/2"), is("Lan", "29/02"));
        // (two dates: the last one is meant; kept and read again, it is the same)
        assert_eq!(read("Bên nhau 24/7 1/1/2025"), is("Bên nhau 24/7", "01/01/2025"));
        assert_eq!(read("Bên nhau 24/7\t01/01/2025"), is("Bên nhau 24/7", "01/01/2025"));
        for bad in ["", "Nụ hôn đầu", "20/3/2023", "Lan 31/2", "Lan 5", "Lan 1/13/2020"] {
            assert_eq!(read(bad), None, "{bad}");
        }
        // the list as kept reads as itself, however long a name was
        let kept = both_days(&format!("{} mai sau 20/3/2023", "mãi ".repeat(9)), "");
        assert_eq!(both_days(&kept, ""), kept);
    }

    #[test]
    fn own_days_come_back_every_year() {
        let _one = crate::i18n::LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
        let next = |typed: &str, today| { let (what, on, left) = read_day(typed).unwrap().party(today); (what, on, left) };
        let today = (2026, 12, 24);
        assert_eq!(next("Kiss 20/3/2023", today), ("Kiss · 4 years".into(), (2027, 3, 20), 86));
        assert_eq!(next("Kiss 24/12/2025", today), ("Kiss · 1 year".into(), today, 0));
        // that very day, one still to come, one with no year known
        assert_eq!(next("Kiss 24/12/2026", today), ("Kiss".into(), today, 0));
        assert_eq!(next("Wedding 20/10/2027", today), ("Wedding".into(), (2027, 10, 20), 300));
        assert_eq!(next("Lan 23/12", today), ("Lan".into(), (2027, 12, 23), 364));
        // a 29 February
        assert_eq!((next("Lan 29/2/2004", today).1, next("Lan 29/2", (2027, 3, 1)).1), ((2027, 2, 28), (2028, 2, 29)));
    }

    #[test]
    fn another_line_each_time() {
        for what in [WORDS, IDEA] {
            let mut last = None;
            for _ in 0..200 {
                let (i, text) = line(what, last);
                assert!(last != Some(i) && !text.is_empty());
                last = Some(i);
            }
        }
    }

    #[test]
    fn a_picture_kept_small_and_square() {
        // a wide picture: red left and right, green in the middle
        let (w, h) = (900u32, 300u32);
        let mut p = tiny_skia::Pixmap::new(w, h).unwrap();
        for (i, px) in p.pixels_mut().iter_mut().enumerate() {
            let x = i as u32 % w;
            *px = tiny_skia::ColorU8::from_rgba(if (300..600).contains(&x) { 0 } else { 255 }, if (300..600).contains(&x) { 255 } else { 0 }, 0, 255).premultiply();
        }
        let file = std::env::temp_dir().join(format!("mig-love-{}.png", std::process::id()));
        p.save_png(&file).unwrap();
        let kept = keep_picture(true, file.to_str().unwrap());
        std::fs::remove_file(&file).unwrap();
        kept.unwrap();
        let got = tiny_skia::Pixmap::load_png(picture(true)).unwrap();
        std::fs::remove_file(picture(true)).unwrap();
        assert_eq!((got.width(), got.height()), (256, 256));
        assert!(got.pixels().iter().all(|c| c.green() > 200 && c.red() < 60));
        assert!(keep_picture(true, "C:\\no such picture.png").is_err());
    }

    #[test]
    fn days_to_celebrate() {
        let _one = crate::i18n::LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
        let days = |kind, since, today, one| coming(kind, since, today, one).into_iter().map(|c| (c.0, c.2)).collect::<Vec<_>>();
        // (the anniversary falls on Valentine's day: told once)
        let d = days(Kind::Love, (2023, 2, 14), (2026, 12, 24), true);
        let d: Vec<(&str, i64)> = d.iter().map(|d| (d.0.as_str(), d.1)).collect();
        assert_eq!(d[..5], [("Christmas Eve 24/12", 0), ("4 years together", 52), ("Women's Day 8/3", 74), ("White Day 14/3", 80), ("1,500 days together", 90)]);
        // the hundredth day itself, counted from one; the fourth month comes before the next hundred
        let d = days(Kind::Single, (2026, 1, 1), (2026, 4, 10), true);
        assert_eq!((d[0].0.as_str(), d[0].1), ("100 days single", 0));
        assert_eq!((d[1].0.as_str(), d[1].1), ("4 months single", 21));
        assert!(d.iter().any(|c| c.0 == "Singles' Day 11/11" && c.1 == 215));
        // counted from nought it is a day later
        assert_eq!(days(Kind::Love, (2026, 1, 1), (2026, 4, 10), false)[0].1, 1);
        // the first day, a fun number near, and a beginning still to come
        assert!(days(Kind::Love, (2026, 1, 1), (2026, 1, 1), true).iter().any(|c| c.0 == "1 month together" && c.1 == 31));
        assert!(days(Kind::Love, (2026, 1, 1), (2027, 6, 1), true).iter().any(|c| c.0 == "520 days together"));
        assert_eq!(days(Kind::Love, (2027, 1, 1), (2026, 12, 24), true), [("The first day".to_string(), 8)]);
    }
}
