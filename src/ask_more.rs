//! More of what Quick ask answers by itself, without the network: how many days until something,
//! the lunar calendar, ages, the time in another city, a password, a throw of the dice.

use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use crate::i18n::tr;
use crate::lunar::{civil_from_days, to_lunar, year_name};
use crate::panel::fold;
use crate::widgets::days_from_civil;

#[derive(Clone, PartialEq, Debug)]
pub enum More {
    Text(String),
    /// copied, and kept out of the clipboard's histories
    Secret(String),
    /// the time there (index into widgets::CITIES)
    City(usize),
}

/// Days since 1970.
type Day = i64;

pub fn answer(q: &str, today: (u16, u16, u16)) -> Option<More> {
    let q = q.trim().trim_end_matches(['?', '!', '.']).trim();
    let plain = fold(q);
    let words: Vec<&str> = plain.split_whitespace().collect();
    let today = day((today.0 as i64, today.1 as i64, today.2 as i64));
    password(&words).map(More::Secret)
        .or_else(|| chance(q, &plain, &words).or_else(|| years(&words, today)).or_else(|| lunar(&words, today)).or_else(|| counted(&words, today)).or_else(|| until(&plain, &words, today)).map(More::Text))
        .or_else(|| city(&plain, &words).map(More::City))
}

fn day((y, m, d): (i64, i64, i64)) -> Day {
    days_from_civil(y as i32, m as u32, d as u32)
}

fn has(plain: &str, any: &[&str]) -> bool {
    // (whole words)
    let padded = format!(" {plain} ");
    any.iter().any(|w| padded.contains(&format!(" {w} ")))
}

/// "Saturday, 20/02/2027".
fn full(day: Day) -> String {
    let (y, m, d) = civil_from_days(day);
    crate::i18n::date_line(y as u16, m as u16, d as u16, (day + 4).rem_euclid(7) as u16)
}

fn lunar_text(day: Day) -> String {
    let (y, m, d) = civil_from_days(day);
    let (ld, lm, ly, leap) = to_lunar(d, m, y);
    format!("{ld}/{lm}{} {} · {}", if leap { tr(" leap", " nhuận") } else { "" }, tr("lunar", "âm lịch"), year_name(ly))
}

/// "in 44 days", "today", "3 days ago".
fn away(n: i64) -> String {
    match n {
        0 => tr("today", "hôm nay").into(),
        1 => tr("tomorrow", "ngày mai").into(),
        n if n > 0 => format!("{} {n} {}", tr("in", "còn"), tr("days", "ngày")),
        n => format!("{} {}", -n, tr("days ago", "ngày trước")),
    }
}

/// The next day (from `from` on) with this lunar date; the 30th of a month of 29 is its last.
fn lunar_day(d: i64, m: i64, from: Day) -> Option<Day> {
    (from..from + 800).find(|&n| {
        let lunar = |n: Day| { let (y, m, d) = civil_from_days(n); to_lunar(d, m, y) };
        let (ld, lm, _, leap) = lunar(n);
        !leap && lm == m && (ld == d || (d == 30 && ld == 29 && lunar(n + 1).0 == 1))
    })
}

/// "25/12", "25/12/2027" as (day, month, year).
fn numbers(w: &str) -> Option<(i64, i64, Option<i64>)> {
    let p: Vec<i64> = w.split(['/', '-']).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let (d, m, y) = match p[..] {
        [d, m] => (d, m, None),
        [d, m, y] if (1000..=3000).contains(&y) => (d, m, Some(y)),
        _ => return None,
    };
    let most = if (1..=12).contains(&m) { crate::calendar::days(y.unwrap_or(2028) as u16, m as u16) as i64 } else { 0 };
    (d >= 1 && d <= most).then_some((d, m, y))
}

/// The day a number date is: this year's or the next one there is.
fn solar((d, m, y): (i64, i64, Option<i64>), today: Day) -> Option<Day> {
    let now = civil_from_days(today).0;
    match y {
        Some(y) => (d <= crate::calendar::days(y as u16, m as u16) as i64).then(|| day((y, m, d))),
        None => (now..now + 9).filter(|&y| d <= crate::calendar::days(y as u16, m as u16) as i64).map(|y| day((y, m, d))).find(|&n| n >= today),
    }
}

// ---------------------------------------------------------------- how long until

/// A day by its name: when it is next.
fn named(plain: &str, today: Day) -> Option<Day> {
    // (the longer names first: "tet trung thu" is not Tết)
    const DAYS: [(&[&str], (i64, i64), bool); 15] = [
        (&["tet duong lich", "tet tay", "nam moi", "new year", "new year's day"], (1, 1), false),
        (&["trung thu", "mid-autumn"], (15, 8), true),
        (&["gio to", "hung vuong"], (10, 3), true),
        (&["vu lan"], (15, 7), true),
        (&["doan ngo"], (5, 5), true),
        (&["phat dan"], (15, 4), true),
        (&["ong tao", "ong cong"], (23, 12), true),
        (&["giao thua"], (30, 12), true),
        (&["tet", "nguyen dan", "lunar new year", "tet am lich"], (1, 1), true),
        (&["giang sinh", "noel", "christmas", "xmas"], (25, 12), false),
        (&["valentine", "le tinh nhan"], (14, 2), false),
        (&["halloween"], (31, 10), false),
        (&["quoc khanh"], (2, 9), false),
        (&["nha giao"], (20, 11), false),
        (&["cuoi nam", "het nam", "year end", "end of the year"], (31, 12), false),
    ];
    // ("lunar new year" holds "new year")
    if has(plain, &["lunar new year"]) {
        return lunar_day(1, 1, today);
    }
    let (_, (d, m), is_lunar) = DAYS.iter().find(|x| has(plain, x.0))?;
    if *is_lunar { lunar_day(*d, *m, today) } else { solar((*d, *m, None), today) }
}

/// A date anywhere in the words: a number one ("15/8", lunar when "âm" follows), or a day's name.
fn any_day(plain: &str, words: &[&str], today: Day) -> Option<Day> {
    match words.iter().enumerate().find_map(|(i, w)| Some((i, numbers(w)?))) {
        Some((i, (d, m, None))) if words.get(i + 1) == Some(&"am") => lunar_day(d, m, today),
        Some((_, n)) => solar(n, today),
        None => named(plain, today),
    }
}

fn until(plain: &str, words: &[&str], today: Day) -> Option<String> {
    let dates: Vec<_> = words.iter().filter_map(|w| numbers(w)).collect();
    // from one date to another
    if let ([a, b], true) = (&dates[..], has(plain, &["den", "toi", "to", "until"])) {
        let from = solar(*a, today)?;
        // (without its year the second is the first of them after the first)
        let to = solar(*b, if b.2.is_none() { from } else { today })?;
        return Some(format!("{} {} · {} → {}", to - from, tr("days", "ngày"), full(from), full(to)));
    }
    // ("tết nghỉ mấy ngày" asks for something else)
    let asks = has(plain, &["bao nhieu ngay", "may ngay", "bao lau", "bao gio", "khi nao", "ngay nao", "how many days", "how long", "when is", "days until", "days to", "days till"]) && !has(plain, &["nghi", "off"]);
    let which = has(plain, &["thu may", "ngay thu may", "what day is", "what day"]);
    if !(asks || which && !dates.is_empty()) {
        return None;
    }
    let at = any_day(plain, words, today)?;
    let left = away(at - today);
    let left = left[..1].to_uppercase() + &left[1..];
    Some(if which { full(at) + &format!(" · {}", away(at - today)) } else { format!("{left} · {}", full(at)) })
}

/// "100 ngày nữa là ngày mấy", "2 tuần trước", "30 days from now", "90 ngày sau 1/1/2027".
fn counted(words: &[&str], today: Day) -> Option<String> {
    let first = matches!(words.first(), Some(&"sau" | &"in")) as usize;
    let n: i64 = words.get(first)?.parse().ok().filter(|n| (1..=100_000).contains(n))?;
    let (days, months) = match *words.get(first + 1)? {
        "ngay" | "day" | "days" => (n, 0),
        "tuan" | "week" | "weeks" => (n * 7, 0),
        "thang" | "month" | "months" => (0, n),
        "nam" | "year" | "years" if n < 1000 => (0, n * 12),
        _ => return None,
    };
    let mut rest = &words[first + 2..];
    let (sign, used) = match rest {
        ["nua" | "sau" | "toi" | "after", ..] => (1, 1),
        ["from", "now", ..] => (1, 2),
        ["truoc" | "ago" | "before", ..] => (-1, 1),
        _ if first == 1 => (1, 0),
        _ => return None,
    };
    rest = &rest[used..];
    let mut from = today;
    if let Some(d) = rest.first().and_then(|w| numbers(w)) {
        from = solar(d, today)?;
        rest = &rest[1..];
    }
    // the rest only asks what day that is
    if !rest.iter().all(|w| matches!(*w, "la" | "ngay" | "thu" | "may" | "nao" | "gi" | "bao" | "nhieu" | "ke" | "tu" | "hom" | "nay" | "what" | "day" | "date" | "is" | "that")) {
        return None;
    }
    let to = if months > 0 {
        let (y, m, d) = civil_from_days(from);
        let k = y * 12 + m - 1 + sign * months;
        let (y, m) = (k.div_euclid(12), k.rem_euclid(12) + 1);
        if !(1900..=2500).contains(&y) {
            return None;
        }
        day((y, m, d.min(crate::calendar::days(y as u16, m as u16) as i64)))
    } else {
        from + sign * days
    };
    (civil_from_days(to).0 >= 1).then(|| full(to))
}

// ---------------------------------------------------------------- the lunar calendar, years

/// "hôm nay âm lịch", "15/8 âm là ngày nào", "20/11 sang âm lịch".
fn lunar(words: &[&str], today: Day) -> Option<String> {
    let said = words.iter().position(|w| matches!(*w, "am" | "lunar"))?;
    let solar_too = words.contains(&"duong") || words.windows(2).any(|w| matches!(w, ["sang" | "ra" | "to", "am" | "lunar"]));
    match words.iter().enumerate().find_map(|(i, w)| Some((i, numbers(w)?))) {
        // the 15/8 of the lunar calendar: when that is
        Some((i, (d, m, y))) if !solar_too && (said == i + 1 || said < i) => {
            let from = y.map_or(today, |y| day((y, 1, 20)));
            let at = lunar_day(d, m, from)?;
            Some(format!("{d}/{m} {} = {} · {}", tr("lunar", "âm lịch"), full(at), away(at - today)))
        }
        Some((_, n)) => {
            let at = solar(n, today)?;
            Some(format!("{} = {}", full(at), lunar_text(at)))
        }
        // today's, unless more is asked
        None if words.iter().all(|w| matches!(*w, "hom" | "nay" | "am" | "lich" | "ngay" | "may" | "bao" | "nhieu" | "la" | "lunar" | "date" | "today" | "calendar" | "xem")) => Some(format!("{} = {}", full(today), lunar_text(today))),
        None => None,
    }
}

/// "2027 là năm con gì", "tuổi 1995", "sinh 15/3/1995 bao nhiêu tuổi", "age 1995".
fn years(words: &[&str], today: Day) -> Option<String> {
    let plain = words.join(" ");
    let year = |w: &str| w.parse::<i64>().ok().filter(|y| w.len() == 4 && (1900..=2199).contains(y));
    let now = civil_from_days(today).0;
    if has(&plain, &["con gi", "tuoi gi", "can chi"]) {
        let y = words.iter().find_map(|w| year(w)).or_else(|| has(&plain, &["nam nay"]).then_some(now)).or_else(|| has(&plain, &["nam sau", "sang nam"]).then_some(now + 1))?;
        const VI: [&str; 12] = ["Khỉ", "Gà", "Chó", "Lợn", "Chuột", "Trâu", "Hổ", "Mèo", "Rồng", "Rắn", "Ngựa", "Dê"];
        const EN: [&str; 12] = ["Monkey", "Rooster", "Dog", "Pig", "Rat", "Ox", "Tiger", "Cat", "Dragon", "Snake", "Horse", "Goat"];
        let k = y.rem_euclid(12) as usize;
        return Some(format!("{y} · {} · {}", year_name(y), tr(EN[k], VI[k])));
    }
    if !has(&plain, &["tuoi", "sinh", "age", "born"]) || words.len() > 7 {
        return None;
    }
    if let Some((d, m, Some(y))) = words.iter().find_map(|w| numbers(w)) {
        let born = solar((d, m, Some(y)), today).filter(|b| *b <= today)?;
        let next = solar((d, m, None), today)?;
        let age = civil_from_days(next).0 - y - (next > today) as i64;
        return Some(format!("{age} {} · {} {} · {} {}", tr("years old", "tuổi"), tr("birthday", "sinh nhật"), away(next - today), today - born, tr("days lived", "ngày tuổi")));
    }
    let y = words.iter().find_map(|w| year(w)).filter(|y| *y <= now)?;
    Some(format!("{} {} · {}", now - y, tr("years old this year", "tuổi (tính đến năm nay)"), year_name(y)))
}

// ---------------------------------------------------------------- another city

/// "giờ tokyo", "mấy giờ ở new york", "time in london".
fn city(plain: &str, words: &[&str]) -> Option<usize> {
    if !words.iter().any(|w| matches!(*w, "gio" | "time")) {
        return None;
    }
    crate::widgets::CITIES.iter().position(|c| has(plain, &[&fold(c.0), &fold(c.1)]))
}

// ---------------------------------------------------------------- chance

/// A number under `n`, each as likely.
pub fn random(n: u32) -> u32 {
    loop {
        let mut b = [0u8; 4];
        let ok = unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok();
        let v = u32::from_ne_bytes(b);
        // (the last, unfinished round of n would make the small ones likelier)
        if ok && v < u32::MAX - u32::MAX % n {
            return v % n;
        }
    }
}

/// "mật khẩu", "mật khẩu 20", "password 16": a new one.
fn password(words: &[&str]) -> Option<String> {
    let rest = match words {
        ["mat", "khau", rest @ ..] | ["tao", "mat", "khau", rest @ ..] | ["password", rest @ ..] | ["new", "password", rest @ ..] => rest,
        _ => return None,
    };
    let len = match rest {
        [] | ["moi"] => 16,
        [n] | [n, "ky" | "ki", "tu"] | [n, "characters" | "chars"] => n.parse::<usize>().ok()?.clamp(8, 64),
        _ => return None,
    };
    // (without the ones that look alike: l 1 I, O 0)
    const KINDS: [&[u8]; 4] = [b"abcdefghijkmnopqrstuvwxyz", b"ABCDEFGHJKLMNPQRSTUVWXYZ", b"23456789", b"!@#$%&*?-_+="];
    let all = KINDS.concat();
    loop {
        let p: Vec<u8> = (0..len).map(|_| all[random(all.len() as u32) as usize]).collect();
        if KINDS.iter().all(|k| p.iter().any(|c| k.contains(c))) {
            return String::from_utf8(p).ok();
        }
    }
}

fn chance(q: &str, plain: &str, words: &[&str]) -> Option<String> {
    if matches!(plain, "tung xuc xac" | "xuc xac" | "do xuc xac" | "dice" | "roll a dice" | "roll dice" | "roll a die") {
        return Some(format!("{} {}", tr("You rolled a", "Ra mặt"), random(6) + 1));
    }
    if matches!(plain, "tung dong xu" | "dong xu" | "sap ngua" | "sap hay ngua" | "flip a coin" | "coin flip" | "flip coin") {
        return Some(if random(2) == 0 { tr("Heads", "Sấp") } else { tr("Tails", "Ngửa") }.into());
    }
    // "số ngẫu nhiên 1 đến 50", "random 1-100"
    let after = |head: &[&str]| words.starts_with(head).then(|| words[head.len()..].join(" "));
    if let Some(rest) = after(&["so", "ngau", "nhien"]).or_else(|| after(&["ngau", "nhien"])).or_else(|| after(&["random", "number"])).or_else(|| after(&["random"])) {
        let n: Vec<u32> = rest.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect::<Option<_>>()?;
        if rest.split(|c: char| c.is_ascii_digit() || " -".contains(c)).any(|w| !matches!(w, "" | "tu" | "den" | "toi" | "to" | "from")) {
            return None;
        }
        let (a, b) = match n[..] {
            [] => (1, 100),
            [b] => (1, b),
            [a, b] => (a.min(b), a.max(b)),
            _ => return None,
        };
        return (b > a && b < 1_000_000_000).then(|| (a + random(b - a + 1)).to_string());
    }
    // "chọn phở, bún, cơm": one of them
    if matches!(words.first(), Some(&"chon" | &"pick")) {
        let rest = q.split_once(char::is_whitespace)?.1;
        let of: Vec<&str> = rest.split([',', ';']).flat_map(|p| p.split(" hay ")).flat_map(|p| p.split(" hoặc ")).flat_map(|p| p.split(" or ")).map(str::trim).filter(|p| !p.is_empty()).collect();
        if of.len() >= 2 {
            return Some(of[random(of.len() as u32) as usize].to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(q: &str) -> String {
        match answer(q, (2026, 12, 24)) {
            Some(More::Text(t)) => t,
            Some(More::City(i)) => format!("@{}", crate::widgets::CITIES[i].0),
            Some(More::Secret(s)) => format!("#{}", s.len()),
            None => "-".into(),
        }
    }

    #[test]
    fn days_and_dates() {
        let _one = crate::i18n::LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
        let vi = crate::i18n::is_vi();
        crate::i18n::set_vi(false);
        for (q, want) in [
            ("còn bao nhiêu ngày đến tết?", "In 44 days · Saturday, Feb 6, 2027"),
            ("bao lâu nữa tới 30/4", "In 127 days · Friday, Apr 30, 2027"),
            ("bao giờ trung thu", "In 265 days · Wednesday, Sep 15, 2027"),
            ("mấy ngày nữa giáng sinh", "Tomorrow · Friday, Dec 25, 2026"),
            ("days until christmas", "Tomorrow · Friday, Dec 25, 2026"),
            ("tết nghỉ mấy ngày", "-"),
            ("2/9/2027 là thứ mấy", "Thursday, Sep 2, 2027 · in 252 days"),
            ("từ 1/1/2026 đến 31/12/2026", "364 days · Thursday, Jan 1, 2026 → Thursday, Dec 31, 2026"),
            ("100 ngày nữa là ngày mấy", "Saturday, Apr 3, 2027"),
            ("2 tuần trước", "Thursday, Dec 10, 2026"),
            ("90 ngày sau 1/1/2027", "Thursday, Apr 1, 2027"),
            ("in 2 months", "Wednesday, Feb 24, 2027"),
            ("3 ngày sau phim gì", "-"),
            // the lunar calendar
            ("hôm nay âm lịch", "Thursday, Dec 24, 2026 = 16/11 lunar · Bính Ngọ"),
            ("15/8 âm là ngày nào", "15/8 lunar = Wednesday, Sep 15, 2027 · in 265 days"),
            ("20/11/2027 sang âm lịch", "Saturday, Nov 20, 2027 = 23/10 lunar · Đinh Mùi"),
            ("âm nhạc hôm nay", "-"),
            // years
            ("2027 là năm con gì", "2027 · Đinh Mùi · Goat"),
            ("tuổi 1995", "31 years old this year · Ất Hợi"),
            ("sinh 25/12/1995 bao nhiêu tuổi", "30 years old · birthday tomorrow · 11322 days lived"),
            ("học sinh 2005 làm gì hôm nay vậy nhỉ", "-"),
            // cities, and what is not asked
            ("mấy giờ ở tokyo", "@Tokyo"),
            ("giờ new york", "@New York"),
            ("tokyo", "-"),
            ("mấy giờ", "-"),
            ("mật khẩu wifi nhà tôi", "-"),
            ("mật khẩu", "#16"),
            ("password 24", "#24"),
            ("mật khẩu 4", "#8"),
            ("random access memory", "-"),
            ("chọn nghề", "-"),
        ] {
            assert_eq!(ask(q), want, "{q}");
        }
        crate::i18n::set_vi(vi);
    }

    #[test]
    fn chance_is_fair_enough() {
        let mut seen = [0; 6];
        for _ in 0..600 {
            seen[random(6) as usize] += 1;
        }
        assert!(seen.iter().all(|n| *n > 40), "{seen:?}");
        for _ in 0..50 {
            let n: u32 = ask("số ngẫu nhiên 5 đến 9").parse().unwrap();
            assert!((5..=9).contains(&n));
            assert!(["phở", "bún bò", "cơm"].contains(&ask("chọn phở, bún bò hay cơm").as_str()));
        }
        assert_ne!(answer("password", (2026, 12, 24)), answer("password", (2026, 12, 24)));
    }
}
