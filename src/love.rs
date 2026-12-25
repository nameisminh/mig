//! Counting days together, days single, or both: since when, the names and pictures, and the days
//! worth a party (every hundredth, the anniversaries, the couple's own). Only on this computer,
//! until the two are joined (together.rs).

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::calendar::{self, Date};
use crate::i18n::tr;
use crate::{reg, together};
use crate::widgets::{date_text, days_from_civil, parse_date};

/// Text fields on the page (Hit::WEdit): the two names, the day each count began.
pub const NAME_A: u8 = 95;
pub const NAME_B: u8 = 96;
pub const SINCE_LOVE: u8 = 97;
pub const SINCE_SINGLE: u8 = 98;
/// ... a day to remember, typed as "First kiss 20/3/2023".
pub const NEW_DAY: u8 = 99;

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
        if self == Kind::Love { tr("together", "yêu") } else { tr("single", "độc thân") }
    }
    /// The day it began (or will).
    pub fn since(self) -> Option<Date> {
        let (y, m, d) = parse_date(&text(self.field()))?;
        Some((y as u16, m as u16, d as u16))
    }
    /// When this count ends: both are counted, and the other begins later (one is either).
    pub fn until(self) -> Option<Date> {
        let other = if self == Kind::Love { Kind::Single } else { Kind::Love };
        if mode() == 2 { ends(self, self.since()?, other.since()?) } else { None }
    }
    /// The count today, and the day it ended on if it has.
    pub fn now(self, today: Date) -> Option<(i64, Option<Date>)> {
        let since = self.since()?;
        Some(match self.until().filter(|end| *end <= today) {
            // (the day the other begins is the other's)
            Some(end) => (number(end) - number(since), Some(end)),
            None => (count(since, today, from_one()), None),
        })
    }
}

fn ends(kind: Kind, mine: Date, other: Date) -> Option<Date> {
    (other > mine || other == mine && kind == Kind::Single).then_some(other)
}

/// What is counted: 0 the days together, 1 the days single, 2 both.
pub fn mode() -> u8 {
    reg::get_dword(reg::SETTINGS, "LoveMode").map_or(0, |m| m.min(2) as u8)
}

pub fn set_mode(m: u8) {
    reg::set_dword(reg::SETTINGS, "LoveMode", m.min(2) as u32);
}

pub fn kinds() -> &'static [Kind] {
    [&[Kind::Love][..], &[Kind::Single], &[Kind::Love, Kind::Single]][mode() as usize]
}

pub fn is_field(which: u8) -> bool {
    (NAME_A..=NEW_DAY).contains(&which) || together::is_field(which)
}

/// A new day that could not be read: kept, to be put right.
static DRAFT: Mutex<String> = Mutex::new(String::new());

pub fn text(which: u8) -> String {
    if which == NEW_DAY {
        return DRAFT.lock().unwrap().clone();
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
    if which == NEW_DAY {
        let day = read_day(typed);
        *DRAFT.lock().unwrap() = if day.is_none() { typed.chars().take(60).collect() } else { String::new() };
        return match day {
            Some(day) => add_day(day),
            None if typed.is_empty() => Ok(()),
            None => Err(tr("Name it, then the date: First kiss 20/3/2023", "Ghi tên rồi tới ngày: Nụ hôn đầu 20/3/2023")),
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

/// The coming ones of all that is counted, the nearest first, each with whose it is.
pub fn all_coming(today: Date) -> Vec<(Kind, Party)> {
    let mut all = Vec::new();
    for kind in kinds() {
        // (nothing to celebrate once it ended)
        let end = kind.until();
        if end.is_some_and(|e| e <= today) {
            continue;
        }
        if *kind == Kind::Love {
            all.extend(days().iter().map(|d| (Kind::Love, d.party(today))));
        }
        if let Some(since) = kind.since() {
            all.extend(coming(*kind, since, today, from_one()).into_iter().filter(|p| end.is_none_or(|e| p.1 < e)).map(|p| (*kind, p)));
        }
    }
    all.sort_by_key(|p| p.1.2);
    all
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
        let lower = self.name.to_lowercase();
        let vi = if lower.contains("sinh nhật") || lower.contains("birthday") { "tuổi" } else { "năm" };
        let what = if years == 0 { self.name.clone() } else { format!("{} · {years} {}", self.name, tr(if years == 1 { "year" } else { "years" }, vi)) };
        (what, on, number(on) - number(today))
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

// ---------------------------------------------------------------- kisses, hugs, sweet words

/// What a click on the love page does (Hit::LoveTouch): the first four are only felt, the last
/// two say something.
pub const HEART: u8 = 0;
pub const KISS: u8 = 1;
pub const HUG: u8 = 2;
pub const MISS: u8 = 3;
pub const WORDS: u8 = 4;
pub const IDEA: u8 = 5;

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
pub const SAY: [(&str, &str); 18] = [
    ("You are my favourite part of today.", "Hôm nay có nhiều chuyện, vui nhất vẫn là có bạn."),
    ("Just checking: have you eaten yet?", "Ăn gì chưa đó? Đừng bỏ bữa nha."),
    ("I saw something funny and wanted to tell you first.", "Có chuyện gì vui là mình nghĩ tới bạn đầu tiên."),
    ("Thank you for being so patient with me.", "Cảm ơn vì đã kiên nhẫn với mình nhiều đến vậy."),
    ("Next to you, an ordinary day feels like a holiday.", "Ở cạnh nhau thì ngày thường cũng thành ngày lễ."),
    ("I'd choose you again tomorrow.", "Ngày mai chọn lại, mình vẫn chọn bạn."),
    ("Save me a hug for tonight.", "Để dành cho mình một cái ôm tối nay nhé."),
    ("Your laugh is my favourite sound.", "Tiếng cười của bạn là âm thanh mình thích nhất."),
    ("Tired? Lean on me for a while.", "Mệt thì dựa vào mình một lát nha."),
    ("I am proud of you, today too.", "Hôm nay mình cũng tự hào về bạn lắm."),
    ("I miss you, and it is not even evening.", "Mới có nửa ngày mà đã nhớ rồi."),
    ("The best plan is any plan with you in it.", "Kế hoạch nào có bạn cũng là kế hoạch hay."),
    ("Sleep well tonight. I'll see you in my dreams.", "Tối nay ngủ ngon nhé, hẹn gặp trong mơ."),
    ("You make hard days shorter.", "Ngày khó mấy, có bạn là thấy ngắn lại."),
    ("Of all the messages, yours is the one I wait for.", "Bao nhiêu tin nhắn, mình chỉ chờ tin của bạn."),
    ("I love you. That is the whole message.", "Yêu bạn. Tin nhắn chỉ có vậy thôi."),
    ("Dress warmly, I can't keep you warm from here.", "Mặc ấm vào nhé, ở xa mình không ủ ấm được."),
    ("Let's grow old and still argue about dinner.", "Sau này già rồi vẫn cãi nhau xem tối ăn gì nhé."),
];
const DO: [(&str, &str); 18] = [
    ("Cook a dish neither of you has made before", "Cùng nấu một món cả hai chưa từng làm"),
    ("Walk for half an hour, phones left at home", "Đi dạo nửa tiếng, để điện thoại ở nhà"),
    ("Look through your first photos together", "Mở lại những tấm ảnh đầu tiên của hai đứa"),
    ("Write each other a letter to open in a year", "Viết cho nhau một lá thư, một năm sau mới mở"),
    ("Go back to where you first met", "Quay lại nơi gặp nhau lần đầu"),
    ("Each picks a film; toss a coin for which", "Mỗi người chọn một phim rồi tung đồng xu"),
    ("Breakfast somewhere new this weekend", "Cuối tuần đi ăn sáng ở một quán mới"),
    ("Draw each other in five minutes, no laughing", "Vẽ chân dung nhau trong 5 phút, cấm cười"),
    ("Make a playlist of songs that are about you two", "Lập danh sách những bài hát của riêng hai đứa"),
    ("Watch the sunset, wherever you can see it", "Đi ngắm hoàng hôn, chỗ nào thấy được là được"),
    ("Ask each other ten questions you never asked", "Hỏi nhau 10 câu chưa từng hỏi"),
    ("Plant something and give it a name", "Trồng chung một cái cây và đặt tên cho nó"),
    ("Plan a trip, even if it is for next year", "Lên kế hoạch một chuyến đi, dù là cho năm sau"),
    ("Play a game as a team", "Chơi chung một trò, cùng một đội"),
    ("Eat street food until you are both full", "Đi ăn vặt vỉa hè tới khi no căng"),
    ("Dance to one song in the kitchen", "Bật một bài và nhảy trong bếp"),
    ("Tell each other three good things about today", "Kể cho nhau ba điều vui của hôm nay"),
    ("Do the other's favourite thing for an evening", "Dành một buổi tối làm điều người kia thích"),
];


/// Another line than the `last` one: (which, the line).
pub fn line(idea: bool, last: Option<usize>) -> (usize, &'static str) {
    let all = if idea { &DO } else { &SAY };
    let n = all.len();
    let i = match last {
        Some(l) => (l + 1 + crate::ask_more::random(n as u32 - 1) as usize) % n,
        None => crate::ask_more::random(n as u32) as usize,
    };
    (i, tr(all[i].0, all[i].1))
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
pub fn news(today: Date) -> Vec<(Kind, Party)> {
    let told = |p: &Party| p.2 < 2 && calendar::holiday(p.1).is_some() && FESTS.iter().any(|f| tr(f.2, f.3) == p.0);
    all_coming(today).into_iter().filter(|(_, p)| matches!(p.2, 0 | 1 | 7) && !told(p)).collect()
}

/// What the closed island and the widget show, of the counts that go on: (kind, the count, what
/// it says in full).
pub fn pins(today: Date) -> Vec<(Kind, String, String)> {
    kinds().iter().filter_map(|k| {
        let n = k.now(today).filter(|n| n.1.is_none())?.0;
        let who = if *k == Kind::Love { [text(NAME_A), text(NAME_B)].into_iter().filter(|n| !n.is_empty()).collect::<Vec<_>>().join(" & ") } else { String::new() };
        let says = if n < 0 { left_text(-n) } else { format!("{} {} {}", grouped(n), tr("days", "ngày"), k.word()) };
        Some((*k, if n < 0 { format!("−{}", grouped(n)) } else { grouped(n) }, if who.is_empty() { says } else { format!("{who} · {says}") }))
    }).collect()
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
    fn one_ends_as_the_other_begins() {
        let (first, then) = ((2023, 2, 14), (2024, 9, 1));
        // single after the love, love after the single days
        assert_eq!((ends(Kind::Love, first, then), ends(Kind::Single, then, first)), (Some(then), None));
        assert_eq!((ends(Kind::Single, first, then), ends(Kind::Love, then, first)), (Some(then), None));
        // on the same day: the love goes on
        assert_eq!((ends(Kind::Love, first, first), ends(Kind::Single, first, first)), (None, Some(first)));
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
        for idea in [false, true] {
            let mut last = None;
            for _ in 0..200 {
                let (i, text) = line(idea, last);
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
