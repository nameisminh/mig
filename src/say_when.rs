//! A reminder typed as a sentence: "nhắc 20p lấy đồ", "nhắc mai 8h họp", "remind me friday 5pm
//! call mum". What it says about the time is taken out of it; the rest is what to remind of.

use crate::i18n::tr;
use crate::panel::fold;
use crate::widgets::days_from_civil;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// The bell of a reminder, set and due.
pub const IC_BELL: char = '\u{EA8F}';

/// The line without its first word, when that asks for a reminder. (Not "nhạc", music: with the
/// accents typed it has to be "nhắc".)
pub fn asked(line: &str) -> Option<&str> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    matches!(word.trim_start_matches('/').to_lowercase().as_str(), "nhắc" | "nhac" | "remind").then(|| rest.trim())
}

/// How it is used (nothing about a time was found).
pub fn usage() -> String {
    tr("remind 20 min tea · remind friday 5pm call mum · remind every day 9pm pills", "nhắc 20p lấy đồ · nhắc mai 8h họp · nhắc mỗi ngày 21h uống thuốc").into()
}

/// The reminder typed: its words, when (Unix s), and how it comes back.
pub fn typed(line: &str) -> Option<(String, i64, Every)> {
    let now = crate::ai::unix_now();
    let off = crate::ical::local_offset(now);
    let (text, at, every) = parse(asked(line)?, now + off)?;
    // (its own offset: the clocks may change before then)
    Some((text, at - crate::ical::local_offset(at - off), every))
}

/// How a reminder comes back.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Every {
    #[default]
    No,
    Day,
    /// Monday to Friday
    Workday,
    Week,
    /// on this day of the month (the last one, in a shorter month)
    Month(u8),
}

impl Every {
    /// As it is kept in the settings: "", "d", "k", "w", "m31".
    pub fn code(self) -> String {
        match self {
            Every::No => String::new(),
            Every::Day => "d".into(),
            Every::Workday => "k".into(),
            Every::Week => "w".into(),
            Every::Month(d) => format!("m{d}"),
        }
    }

    pub fn read(s: &str) -> Every {
        match s {
            "d" => Every::Day,
            "k" => Every::Workday,
            "w" => Every::Week,
            _ => s.strip_prefix('m').and_then(|d| d.parse().ok()).filter(|d| (1..=31).contains(d)).map_or(Every::No, Every::Month),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Every::No => "",
            Every::Day => tr("every day", "hằng ngày"),
            Every::Workday => tr("Mon to Fri", "thứ 2 đến thứ 6"),
            Every::Week => tr("every week", "hằng tuần"),
            Every::Month(_) => tr("every month", "hằng tháng"),
        }
    }

    /// The first time after `now` it comes back, from one time it does (local s, both).
    fn next(self, at: i64, now: i64) -> i64 {
        let mut t = at;
        loop {
            t = match self {
                Every::No => return at,
                Every::Day => t + DAY,
                Every::Workday => t + [1, 1, 1, 1, 3, 2, 1][weekday(t.div_euclid(DAY)) as usize] * DAY,
                Every::Week => t + 7 * DAY,
                Every::Month(d) => {
                    let (y, m, _) = crate::lunar::civil_from_days(t.div_euclid(DAY));
                    let (y, m) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                    let d = (d as u16).min(crate::calendar::days(y as u16, m as u16));
                    days_from_civil(y as i32, m as u32, d as u32) * DAY + t.rem_euclid(DAY)
                }
            };
            if t > now {
                return t;
            }
        }
    }

    /// The same in Unix seconds: at the same time on the clock, whatever the clocks do.
    pub fn after(self, at: i64, now: i64) -> i64 {
        let off = crate::ical::local_offset;
        let t = self.next(at + off(at), now + off(now));
        t - off(t - off(at))
    }
}

/// "mỗi ngày", "hằng tuần", "every monday", "daily": taken out of the line, and what it says.
/// ("mỗi tối" leaves "tối nay": the first one, and the part of the day its hour is in.)
fn comes_back(line: &str) -> (String, Every) {
    let w = Words::new(line);
    let is = |i: usize, words: &[&str]| words.iter().enumerate().all(|(k, s)| s.split('|').any(|s| s == w.at(i + k)));
    let cut = |i: usize, n: usize, instead: &[&str]| {
        let (a, b) = (&w.raw[..i], &w.raw[i + n..]);
        a.iter().map(String::as_str).chain(instead.iter().copied()).chain(b.iter().map(String::as_str)).collect::<Vec<_>>().join(" ")
    };
    for i in 0..w.raw.len() {
        for (words, every) in [
            (&["moi|cac", "ngay", "thuong"][..], Every::Workday),
            (&["ngay", "thuong"], Every::Workday),
            (&["cac", "ngay", "trong", "tuan"], Every::Workday),
            (&["thu", "2|hai", "den|toi", "thu", "6|sau"], Every::Workday),
            (&["every", "weekday"], Every::Workday),
            (&["t2-t6|weekdays"], Every::Workday),
            (&["every", "day"], Every::Day),
            (&["daily"], Every::Day),
            (&["every", "week"], Every::Week),
            (&["weekly"], Every::Week),
            (&["every", "month"], Every::Month(0)),
            (&["monthly"], Every::Month(0)),
        ] {
            if is(i, words) {
                return (cut(i, words.len(), &[]), every);
            }
        }
        let each = matches!(w.low(i), "mỗi" | "moi" | "every");
        // ("hàng" are goods too: "nhận hàng ngày mai", "giao hàng tuần sau", "đặt hàng ngày 5")
        let hang = matches!(w.low(i), "hằng" | "hàng" | "hang") && {
            let then = w.at(i + 2);
            (then.is_empty() || !then.chars().all(|c| c.is_ascii_digit() || c == '/')) && !matches!(then, "mai" | "kia" | "mot" | "nay" | "sau" | "toi" | "truoc")
        };
        if each || hang {
            let every = match w.at(i + 1) {
                "ngay" => Every::Day,
                "tuan" => Every::Week,
                "thang" => Every::Month(0),
                p if each && Part::of(p).is_some() => return (cut(i, 2, &[w.raw[i + 1].as_str(), "nay"]), Every::Day),
                _ if each && matches!(w.day(i + 1), Some((_, Which::Week(..), _))) => return (cut(i, 1, &[]), Every::Week),
                _ => continue,
            };
            return (cut(i, 2, &[]), every);
        }
    }
    (line.to_string(), Every::No)
}

/// "today 17:30", "tomorrow 08:00", "Fri 20:00", "25/01 08:00".
pub fn say(at: i64) -> String {
    let now = crate::ai::unix_now();
    let day = |t: i64| (t + crate::ical::local_offset(t)).div_euclid(DAY);
    let (y, m, d) = crate::lunar::civil_from_days(day(at));
    let which = match day(at) - day(now) {
        0 => tr("today", "hôm nay").to_string(),
        1 => tr("tomorrow", "mai").to_string(),
        2..=6 => crate::i18n::weekday_heads()[weekday(day(at)) as usize].to_string(),
        _ if day(at) - day(now) < 300 => format!("{d:02}/{m:02}"),
        _ => format!("{d:02}/{m:02}/{y}"),
    };
    format!("{which} {}", crate::ical::hhmm(at))
}

/// ... "tomorrow 08:00 · every day".
pub fn say_every(at: i64, every: Every) -> String {
    if every == Every::No { say(at) } else { format!("{} · {}", say(at), every.name()) }
}

/// Monday = 0. (1970 began on a Thursday.)
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// Part of the day, as it is said after an hour or before "nay", "mai".
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Morning,
    Noon,
    Afternoon,
    Evening,
    Night,
}

impl Part {
    fn of(w: &str) -> Option<Part> {
        Some(match w {
            "sang" | "morning" | "am" => Part::Morning,
            "trua" | "noon" => Part::Noon,
            "chieu" | "afternoon" => Part::Afternoon,
            "toi" | "evening" | "tonight" => Part::Evening,
            "dem" | "khuya" | "night" => Part::Night,
            _ => return None,
        })
    }

    /// The hour when none is said.
    fn usual(self) -> i64 {
        [8, 12, 15, 20, 22][self as usize]
    }

    /// `h` on a 12-hour clock in this part of the day, on the 24-hour one (24: the midnight after).
    fn hour(self, h: i64) -> i64 {
        match (self, h) {
            (Part::Morning, 12) => 0,
            (Part::Noon, 1..=3) => h + 12,
            (Part::Afternoon, 1..=11) => h + 12,
            (Part::Evening, 5..=11) | (Part::Night, 8..=11) => h + 12,
            (Part::Evening | Part::Night, 12) => 24,
            _ => h,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Which {
    /// so many days from now
    In(i64),
    /// the next such day of the week, or the one of next week
    Week(i64, bool),
    Date(i64, Option<i64>, Option<i64>),
}

/// The words of the line: as typed in lower case, and without accents.
struct Words {
    raw: Vec<String>,
    low: Vec<String>,
    plain: Vec<String>,
}

impl Words {
    fn new(line: &str) -> Words {
        let raw: Vec<String> = line.split_whitespace().map(str::to_string).collect();
        let low: Vec<String> = raw.iter().map(|w| w.trim_matches([',', '.', ';', '!', '?']).to_lowercase()).collect();
        let plain = low.iter().map(|w| fold(w)).collect();
        Words { raw, low, plain }
    }

    fn at(&self, i: usize) -> &str {
        self.plain.get(i).map_or("", |s| s)
    }

    fn low(&self, i: usize) -> &str {
        self.low.get(i).map_or("", |s| s)
    }

    /// A number: digits, or a small one in words ("năm phút", "an hour").
    fn number(&self, i: usize) -> Option<i64> {
        const VI: [&str; 10] = ["một", "hai", "ba", "bốn", "năm", "sáu", "bảy", "tám", "chín", "mười"];
        let w = self.low(i);
        if let Some(n) = VI.iter().position(|v| *v == w) {
            return Some(n as i64 + 1);
        }
        if matches!(w, "a" | "an") {
            return Some(1);
        }
        (w.len() <= 4).then(|| w.parse().ok()).flatten()
    }

    /// How long from now, at word `i`: (words, seconds). `loose`: "2h", "2 giờ" are hours here,
    /// not two o'clock.
    fn span(&self, i: usize, loose: bool) -> Option<(usize, i64)> {
        let unit = |w: &str| match w {
            "p" | "ph" | "phut" | "'" | "min" | "mins" | "minute" | "minutes" => Some(60),
            // ("remind me 30m"; anywhere else it may be metres)
            "m" if loose || i == 0 || self.at(i - 1) == "me" => Some(60),
            "tieng" | "hour" | "hours" | "hr" | "hrs" => Some(HOUR),
            "h" | "gio" if loose => Some(HOUR),
            "giay" | "sec" | "second" | "seconds" => Some(1),
            "ngay" | "day" | "days" if loose => Some(DAY),
            "tuan" | "week" | "weeks" if loose => Some(7 * DAY),
            _ => None,
        };
        // half an hour
        if self.at(i) == "nua" && matches!(self.at(i + 1), "tieng" | "gio") {
            return Some((2, HOUR / 2));
        }
        if self.at(i) == "half" && self.at(i + 1) == "an" && self.at(i + 2) == "hour" {
            return Some((3, HOUR / 2));
        }
        let w = self.at(i);
        let digits = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (mut n, mut secs, size) = if digits > 0 && digits < w.len() {
            let (num, rest) = w.split_at(digits);
            // "1h30", "1h30p"
            if let Some(m) = rest.strip_prefix('h').filter(|m| loose && !m.is_empty()) {
                let m: i64 = m.trim_end_matches(|c: char| c.is_ascii_alphabetic()).parse().ok()?;
                return (m < 60 && num.len() < 4).then(|| Some((1, num.parse::<i64>().ok()? * HOUR + m * 60)))?;
            }
            let u = unit(rest).filter(|_| num.len() <= 4)?;
            (1, num.parse::<i64>().ok()? * u, u)
        } else {
            let u = unit(self.at(i + 1))?;
            (2, self.number(i)? * u, u)
        };
        if size == HOUR {
            if self.at(i + n) == "ruoi" {
                return Some((n + 1, secs + HOUR / 2));
            }
            // "1 tiếng 30 phút"
            if let Some((k, more)) = self.span(i + n, false).filter(|m| m.1 < HOUR) {
                (n, secs) = (n + k, secs + more);
            }
        }
        Some((n, secs))
    }

    /// A time on the clock at word `i`: (words, its minute of the day, said beyond doubt: not
    /// "5h", which may be the morning's or the afternoon's).
    fn clock(&self, i: usize) -> Option<(usize, i64, bool)> {
        let w = self.at(i);
        let digits = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 || digits > 2 {
            return None;
        }
        let h: i64 = w[..digits].parse().ok()?;
        let mut rest = &w[digits..];
        let mut n = 1;
        let mut m = 0;
        let mut told = false; // an hour, not just a number
        if let Some(r) = rest.strip_prefix([':', 'h', 'g']) {
            let len = r.len() - r.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            if len > 0 {
                m = r[..len].parse().ok()?;
            } else if rest.starts_with(':') {
                return None;
            }
            told = true;
            rest = &r[len..];
        } else if rest.is_empty() && self.at(i + 1) == "gio" {
            (n, told) = (2, true);
            if let Some(v) = self.at(i + 2).parse::<i64>().ok().filter(|v| self.at(i + 2).len() == 2 && *v < 60) {
                // ("8 giờ 30 phút")
                (n, m) = (if self.at(i + 3) == "phut" { 4 } else { 3 }, v);
            }
        }
        if told && m == 0 && self.at(i + n) == "ruoi" {
            (n, m) = (n + 1, 30);
        }
        let mut hour = h;
        let mut sure = told && (w.starts_with('0') || h == 0 || h > 12);
        // am / pm, on the number or after it
        let half = if !rest.is_empty() { rest } else { self.at(i + n) };
        if matches!(half, "am" | "pm") && (1..=12).contains(&h) {
            if rest.is_empty() {
                n += 1;
            }
            hour = h % 12 + if half == "pm" { 12 } else { 0 };
            (told, sure) = (true, true);
        } else if !rest.is_empty() {
            return None;
        } else if told && h <= 12 {
            let skip = (self.at(i + n) == "buoi") as usize;
            if let Some(p) = Part::of(self.at(i + n + skip)) {
                hour = p.hour(h);
                sure = true;
                n += 1 + skip;
            }
        }
        // a bare number only after "at" / "lúc"
        if !told && !(i > 0 && matches!(self.at(i - 1), "at" | "luc")) {
            return None;
        }
        (hour <= 24 && m < 60).then_some((n, hour * 60 + m, sure))
    }

    /// A day at word `i`: (words, which, the part of it).
    fn day(&self, i: usize) -> Option<(usize, Which, Option<Part>)> {
        // "tối nay", "sáng mai", "chiều thứ 6"
        if let Some(p) = Part::of(self.at(i)) {
            if self.at(i) == "tonight" {
                return Some((1, Which::In(0), Some(p)));
            }
            if self.at(i + 1) == "nay" {
                return Some((2, Which::In(0), Some(p)));
            }
            let (n, d, _) = self.day(i + 1)?;
            return Some((n + 1, d, Some(p)));
        }
        let ngay = (self.at(i) == "ngay") as usize;
        let k = i + ngay;
        let one = |d: Which| Some((ngay + 1, d, None));
        match (self.at(k), self.low(k)) {
            // (a person may be called Mai)
            ("mai", _) if self.raw[k].starts_with('M') && k > 0 => return None,
            ("mai" | "tomorrow" | "tmr", _) => return one(Which::In(1)),
            (_, "mốt" | "kia") if ngay == 1 || self.low(k) == "mốt" => return one(Which::In(2)),
            ("today", _) => return one(Which::In(0)),
            ("tuan", _) if matches!(self.at(k + 1), "sau" | "toi") => return Some((2, Which::In(7), None)),
            ("next", _) if self.at(k + 1) == "week" => return Some((2, Which::In(7), None)),
            ("hom", _) if self.at(k + 1) == "nay" => return Some((ngay + 2, Which::In(0), None)),
            // "8h sáng nay"
            ("nay", _) if i > 0 && Part::of(self.at(i - 1)).is_some() => return one(Which::In(0)),
            _ => {}
        }
        let week = |n: usize, d: i64| {
            let after = (self.at(i + n), self.at(i + n + 1));
            Some(match after {
                ("tuan", "sau" | "toi") => (n + 2, Which::Week(d, true), None),
                ("tuan", "nay") => (n + 2, Which::Week(d, false), None),
                ("nay", _) => (n + 1, Which::Week(d, false), None),
                _ => (n, Which::Week(d, false), None),
            })
        };
        if self.at(i) == "thu" {
            const NAMES: [&str; 6] = ["hai", "ba", "tu", "nam", "sau", "bay"];
            let w = self.at(i + 1);
            if let Some(d) = NAMES.iter().position(|n| *n == w).or_else(|| w.parse::<usize>().ok().filter(|n| (2..=7).contains(n)).map(|n| n - 2)) {
                return week(2, d as i64);
            }
        }
        if self.at(i) == "chu" && self.at(i + 1) == "nhat" {
            return week(2, 6);
        }
        const SHORT: [&str; 7] = ["t2", "t3", "t4", "t5", "t6", "t7", "cn"];
        const EN: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
        let w = self.at(i);
        if let Some(d) = SHORT.iter().position(|s| *s == w).or_else(|| EN.iter().position(|s| *s == w)) {
            return week(1, d as i64);
        }
        // "25/12", "25/12/2027", "ngày 25", "ngày 25 tháng 12"
        let mut p = self.at(k).split('/').map(|s| s.parse::<i64>().ok().filter(|_| s.len() <= 4));
        let (d, m, y) = (p.next()??, p.next(), p.next());
        if p.next().is_some() || !(1..=31).contains(&d) {
            return None;
        }
        match (m, y) {
            (None, _) if ngay == 1 => {
                if self.at(k + 1) == "thang" {
                    if let Some(m) = self.number(k + 2).filter(|m| (1..=12).contains(m)) {
                        return Some((4, Which::Date(d, Some(m), None), None));
                    }
                }
                one(Which::Date(d, None, None))
            }
            (Some(Some(m)), None) if (1..=12).contains(&m) => one(Which::Date(d, Some(m), None)),
            (Some(Some(m)), Some(Some(y))) if (1..=12).contains(&m) && (2000..=9999).contains(&y) => one(Which::Date(d, Some(m), Some(y))),
            _ => None,
        }
    }
}

/// The day `which` says (days since 1970), from `today`.
fn day_number(which: Which, today: i64) -> Option<i64> {
    let len = |y: i64, m: i64| crate::calendar::days(y as u16, m as u16) as i64;
    match which {
        Which::In(n) => Some(today + n),
        Which::Week(d, true) => Some(today - weekday(today) + 7 + d),
        Which::Week(d, false) => Some(today + (d - weekday(today)).rem_euclid(7)),
        Which::Date(d, m, y) => {
            let (ty, tm, _) = crate::lunar::civil_from_days(today);
            // the next one there is: this year or later, this month or later
            let first = ty * 12 + m.unwrap_or(tm) - 1;
            let step = if m.is_some() { 12 } else { 1 };
            (0..9).map(|k| first + k * step).find_map(|n| {
                let (yy, mm) = (n.div_euclid(12), n.rem_euclid(12) + 1);
                let day = days_from_civil(y.unwrap_or(yy) as i32, mm as u32, d as u32);
                (d <= len(y.unwrap_or(yy), mm) && day >= today).then_some(day)
            })
        }
    }
}

/// What `line` asks to be reminded of and when; `now` and the answer in seconds on the local
/// clock. None: nothing in it says when, or that is over.
fn parse(line: &str, now: i64) -> Option<(String, i64, Every)> {
    let (line, mut every) = comes_back(line);
    let again = every != Every::No;
    let w = Words::new(&line);
    let n = w.raw.len();
    let mut used = vec![false; n];
    // "nhắc tôi", "remind me"
    if n > 0 && matches!(w.low(0), "tôi" | "toi" | "mình" | "minh" | "tớ" | "me") && w.at(1) != "nay" {
        used[0] = true;
    }
    let begin = used.iter().take_while(|u| **u).count();
    // (not "tuần sau 9h", at nine next week)
    let after = |i: usize| i > begin && matches!((w.low(i - 1), w.at(i - 1)), ("sau", _) | (_, "in")) && !(i > 1 && w.at(i - 2) == "tuan");
    // so long from now: right at the start, or said with "sau" / "nữa"; else, when no clock and
    // no day is there, wherever it is
    let span = |i: usize, any: bool| {
        let marked = after(i) || w.span(i, true).is_some_and(|(k, _)| w.low(i + k) == "nữa" || (w.low(i + k) == "nua" && w.at(i + k + 1) != "tieng"));
        let (k, secs) = w.span(i, marked)?;
        (secs > 0 && (marked || any || (i == begin && !again))).then_some((k, secs))
    };
    let mark = |used: &mut Vec<bool>, i: usize, k: usize, lead: &[&str], tail: &[&str]| {
        used[i..i + k].fill(true);
        if i > begin && lead.contains(&w.at(i - 1)) {
            used[i - 1] = true;
        }
        if tail.contains(&w.at(i + k)) {
            used[i + k] = true;
        }
    };
    let mut at = None;
    if let Some((i, (k, secs))) = (begin..n).find_map(|i| Some((i, span(i, false)?))) {
        mark(&mut used, i, k, &["sau", "in", "khoang"], &["nua"]);
        at = Some(now + secs);
    }
    if at.is_none() {
        let (mut clock, mut day) = (None, None);
        let mut i = begin;
        while i < n {
            if let Some((k, m, sure)) = w.clock(i).filter(|_| clock.is_none()) {
                clock = Some((m, sure));
                mark(&mut used, i, k, &["luc", "vao", "at", "by"], &[]);
                i += k;
            } else if let Some((k, d, p)) = w.day(i).filter(|_| day.is_none()) {
                day = Some((d, p));
                mark(&mut used, i, k, &["vao", "on"], &[]);
                i += k;
            } else {
                i += 1;
            }
        }
        let today = now.div_euclid(DAY);
        // "5h": this morning's is over, so this afternoon's
        // (every day at 7h is what it says)
        let later = |t: i64, m: i64, sure: bool| (!sure && !again && m < 12 * 60 && t + 12 * HOUR > now).then_some(t + 12 * HOUR);
        at = match (day, clock) {
            (Some((d, part)), clock) => {
                if d == Which::In(0) && part.is_none() && clock.is_none() {
                    return None;
                }
                let (m, sure) = match (clock, part) {
                    (Some((m, false)), Some(p)) => (p.hour(m / 60) * 60 + m % 60, true),
                    (Some(c), _) => c,
                    (None, p) => (p.map_or(8, Part::usual) * 60, true),
                };
                let t = day_number(d, today)? * DAY + m * 60;
                if t > now || again {
                    Some(t)
                } else if let Some(t) = later(t, m, sure) {
                    Some(t)
                } else if matches!(d, Which::Week(..)) {
                    Some(t + 7 * DAY)
                } else {
                    return None;
                }
            }
            (None, Some((m, sure))) => {
                let t = today * DAY + m * 60;
                Some(if t > now { t } else { later(t, m, sure).unwrap_or(t + DAY) })
            }
            (None, None) => again.then_some((today * 24 + 8) * HOUR),
        };
        if let (Every::Month(d), Some(t)) = (&mut every, at) {
            // ("ngày 31 hằng tháng" stays the 31st, also when set in a month of 30)
            *d = match day {
                Some((Which::Date(said, ..), _)) => said as u8,
                _ => crate::lunar::civil_from_days(t.div_euclid(DAY)).2 as u8,
            };
        }
        if let Some(t) = at.as_mut().filter(|t| **t <= now || (every == Every::Workday && weekday(t.div_euclid(DAY)) > 4)) {
            *t = every.next(*t, now);
        }
    }
    if at.is_none() {
        let (i, (k, secs)) = (begin..n).find_map(|i| Some((i, span(i, true)?)))?;
        mark(&mut used, i, k, &["khoang"], &[]);
        at = Some(now + secs);
    }
    // what is left, without a word that only led to it
    let mut left: Vec<&str> = (0..n).filter(|i| !used[*i]).map(|i| w.raw[i].as_str()).collect();
    if left.first().is_some_and(|f| matches!(f.to_lowercase().as_str(), "to" | "that" | "là" | "rằng")) {
        left.remove(0);
    }
    let text = left.join(" ").trim_matches([',', ' ', '-', ':']).to_string();
    let text = if text.is_empty() { tr("Reminder", "Nhắc việc").to_string() } else { text };
    // ("nhắc 20p nữa hằng tháng …": from that day on)
    if let (Every::Month(d @ 0), Some(t)) = (&mut every, at) {
        *d = crate::lunar::civil_from_days(t.div_euclid(DAY)).2 as u8;
    }
    Some((text.chars().take(200).collect(), at?, every))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Thursday 24/12/2026, 14:00.
    fn now() -> i64 {
        days_from_civil(2026, 12, 24) * DAY + 14 * HOUR
    }

    /// "text @ dd/mm hh:mm"
    fn read(line: &str) -> String {
        match asked(line).and_then(|l| parse(l, now())) {
            None => "-".into(),
            Some((text, at, every)) => format!("{text} @ {}{}", date(at), if every == Every::No { String::new() } else { format!(" {}", every.code()) }),
        }
    }

    fn date(at: i64) -> String {
        let (y, m, d) = crate::lunar::civil_from_days(at.div_euclid(DAY));
        let s = at.rem_euclid(DAY);
        format!("{d:02}/{m:02}{} {:02}:{:02}", if y == 2026 { String::new() } else { format!("/{y}") }, s / HOUR, s / 60 % 60)
    }

    #[test]
    fn again_and_again() {
        for (line, want) in [
            ("nhắc mỗi ngày 21h uống thuốc", "uống thuốc @ 24/12 21:00 d"),
            ("nhắc uống thuốc hằng ngày lúc 7h", "uống thuốc @ 25/12 07:00 d"),
            ("nhắc mỗi tối 9h uống thuốc", "uống thuốc @ 24/12 21:00 d"),
            ("nhắc mỗi sáng tập thể dục", "tập thể dục @ 25/12 08:00 d"),
            ("nhắc mỗi ngày chạy 30 phút", "chạy 30 phút @ 25/12 08:00 d"),
            ("nhắc mỗi ngày 30 phút đọc sách", "30 phút đọc sách @ 25/12 08:00 d"),
            ("nhắc mỗi thứ hai 9h họp", "họp @ 28/12 09:00 w"),
            ("nhắc thứ 5 hằng tuần 10h đổ rác", "đổ rác @ 31/12 10:00 w"),
            ("nhắc ngày thường 17h30 đón con", "đón con @ 24/12 17:30 k"),
            ("nhắc các ngày trong tuần 8h chấm công", "chấm công @ 25/12 08:00 k"),
            ("nhắc thứ 2 đến thứ 6 17h30 đón con", "đón con @ 24/12 17:30 k"),
            ("nhắc ngày 5 hằng tháng đóng tiền nhà", "đóng tiền nhà @ 05/01/2027 08:00 m5"),
            ("nhắc mỗi tháng ngày 31 chốt sổ", "chốt sổ @ 31/12 08:00 m31"),
            ("remind every monday 9am standup", "standup @ 28/12 09:00 w"),
            ("remind me daily at 9 pm to read", "read @ 24/12 21:00 d"),
            ("remind weekdays 8am bus", "bus @ 25/12 08:00 k"),
            // goods, and an invitation
            ("nhắc nhận hàng ngày mai", "nhận hàng @ 25/12 08:00"),
            ("nhắc giao hàng tuần sau 9h", "giao hàng @ 31/12 09:00"),
            ("nhắc đặt hàng ngày 5", "đặt hàng @ 05/01/2027 08:00"),
            ("nhắc mai 8h mời Lan", "mời Lan @ 25/12 08:00"),
        ] {
            assert_eq!(read(line), want, "{line}");
        }
        // from Thursday 24/12/2026: how it goes on, a week later too
        let go = |e: Every, from: i64, to: i64| date(e.next(from, to));
        let at = now();
        assert_eq!(go(Every::Day, at, at), "25/12 14:00");
        assert_eq!(go(Every::Day, at, at + 9 * DAY + HOUR), "03/01/2027 14:00");
        assert_eq!(go(Every::Workday, at + DAY, at + DAY), "28/12 14:00");
        assert_eq!(go(Every::Week, at, at + 8 * DAY), "07/01/2027 14:00");
        let last = days_from_civil(2026, 12, 31) * DAY;
        assert_eq!(go(Every::Month(31), last, last), "31/01/2027 00:00");
        assert_eq!(go(Every::Month(31), last, last + 40 * DAY), "28/02/2027 00:00");
        assert_eq!(go(Every::Month(31), last, last + 70 * DAY), "31/03/2027 00:00");
        for e in [Every::No, Every::Day, Every::Workday, Every::Week, Every::Month(31)] {
            assert_eq!(Every::read(&e.code()), e);
        }
        assert_eq!(Every::read("m0"), Every::No);
    }

    #[test]
    fn so_long_from_now() {
        for (line, want) in [
            ("nhắc 20p lấy đồ", "lấy đồ @ 24/12 14:20"),
            ("Nhắc tôi 20 phút nữa tắt bếp", "tắt bếp @ 24/12 14:20"),
            ("nhac 5' uong nuoc", "uong nuoc @ 24/12 14:05"),
            ("nhắc sau 2h đi họp", "đi họp @ 24/12 16:00"),
            ("nhắc 2 giờ nữa đi họp", "đi họp @ 24/12 16:00"),
            ("nhắc 1 tiếng 30 phút gọi Lan", "gọi Lan @ 24/12 15:30"),
            ("nhắc nửa tiếng xem nồi canh", "xem nồi canh @ 24/12 14:30"),
            ("nhắc 1 tiếng rưỡi xem nồi canh", "xem nồi canh @ 24/12 15:30"),
            ("nhắc sau 1h30 xem nồi canh", "xem nồi canh @ 24/12 15:30"),
            ("nhắc xem nồi canh sau mười phút", "xem nồi canh @ 24/12 14:10"),
            ("nhắc sau 3 ngày trả sách", "trả sách @ 27/12 14:00"),
            ("nhắc lấy đồ 20p", "lấy đồ @ 24/12 14:20"),
            ("remind me in 20 minutes to call mum", "call mum @ 24/12 14:20"),
            ("remind half an hour tea", "tea @ 24/12 14:30"),
            ("remind in an hour tea", "tea @ 24/12 15:00"),
        ] {
            assert_eq!(read(line), want, "{line}");
        }
    }

    #[test]
    fn at_a_time_and_on_a_day() {
        for (line, want) in [
            // a clear time, later today or else tomorrow
            ("nhắc 17:30 gọi mẹ", "gọi mẹ @ 24/12 17:30"),
            ("nhắc 09:00 họp", "họp @ 25/12 09:00"),
            ("nhắc gọi mẹ lúc 17h30", "gọi mẹ @ 24/12 17:30"),
            // "5h": this morning's is over
            ("nhắc 5h đón con", "đón con @ 24/12 17:00"),
            ("nhắc 5h sáng dậy", "dậy @ 25/12 05:00"),
            ("nhắc 8 giờ tối xem phim", "xem phim @ 24/12 20:00"),
            ("nhắc 8 giờ rưỡi tối xem phim", "xem phim @ 24/12 20:30"),
            ("nhắc 12h đêm đi ngủ", "đi ngủ @ 25/12 00:00"),
            // days
            ("nhắc mai 8h họp", "họp @ 25/12 08:00"),
            ("nhắc họp 8h sáng mai", "họp @ 25/12 08:00"),
            ("nhắc sáng mai họp", "họp @ 25/12 08:00"),
            ("nhắc ngày mai mua sữa", "mua sữa @ 25/12 08:00"),
            ("nhắc tối nay 8h xem phim", "xem phim @ 24/12 20:00"),
            ("nhắc tối thứ 6 gọi mẹ", "gọi mẹ @ 25/12 20:00"),
            ("nhắc thứ 5 13h họp", "họp @ 31/12 13:00"),
            ("nhắc thứ hai tuần sau 9h nộp bài", "nộp bài @ 28/12 09:00"),
            ("nhắc cn 10h đi chợ", "đi chợ @ 27/12 10:00"),
            ("nhắc ngày kia 9h khám răng", "khám răng @ 26/12 09:00"),
            ("nhắc 31/12 23h55 đếm ngược", "đếm ngược @ 31/12 23:55"),
            ("nhắc 2/1 mua vé", "mua vé @ 02/01/2027 08:00"),
            ("nhắc ngày 5 đóng tiền nhà", "đóng tiền nhà @ 05/01/2027 08:00"),
            ("nhắc ngày 10 tháng 3 giỗ tổ", "giỗ tổ @ 10/03/2027 08:00"),
            ("remind tomorrow 8am meeting", "meeting @ 25/12 08:00"),
            ("remind me friday at 5 pm to call mum", "call mum @ 25/12 17:00"),
            ("remind at 5 tea", "tea @ 24/12 17:00"),
            // a number that is no time stays in the words
            ("nhắc 17h họp 30 phút", "họp 30 phút @ 24/12 17:00"),
            ("nhắc 20p mua 3 quả trứng", "mua 3 quả trứng @ 24/12 14:20"),
            ("nhắc gọi Mai 17h", "gọi Mai @ 24/12 17:00"),
            ("nhắc 20p", "Nhắc việc @ 24/12 14:20"),
        ] {
            assert_eq!(read(line).replace("Reminder", "Nhắc việc"), want, "{line}");
        }
    }

    #[test]
    fn no_time_no_reminder() {
        for line in ["nhạc 20p thư giãn", "nhắc việc", "nhắc", "nhắc mua 3 quả trứng", "nhắc hôm nay mua sữa", "nhắc 31/2 gì đó", "nhắc 8h sáng nay họp", "nhắc 1/1/2020 xưa rồi", "mai 8h họp", "nhắc 25h họp", "nhắc 8:75 họp"] {
            assert_eq!(read(line), "-", "{line}");
        }
    }
}
