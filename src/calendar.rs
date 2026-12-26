use crate::{i18n::tr, reg, widgets};

pub type Date = (u16, u16, u16);
pub const EDIT: u8 = 91;

pub fn days(y: u16, m: u16) -> u16 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

pub fn month((y, m, d): Date, delta: i32) -> Date {
    let n = (y as i32 * 12 + m as i32 - 1 + delta).clamp(1900 * 12, 9999 * 12 + 11);
    let (y, m) = ((n / 12) as u16, (n % 12 + 1) as u16);
    (y, m, d.min(days(y, m)))
}

pub fn tomorrow((y, m, d): Date) -> Date {
    if d == days(y, m) {
        month((y, m, 1), 1)
    } else {
        (y, m, d + 1)
    }
}

// Monday = 0. The Unix epoch was a Thursday.
pub fn weekday((y, m, d): Date) -> u16 {
    (widgets::days_from_civil(y.into(), m.into(), d.into()) + 3).rem_euclid(7) as u16
}

pub fn weekends(y: u16, m: u16) -> (usize, usize) {
    let count = |w| {
        (1..=days(y, m))
            .filter(|&d| weekday((y, m, d)) == w)
            .count()
    };
    (count(5), count(6))
}

// Selected fixed dates from https://www.un.org/observances/list-days-weeks
pub fn holiday((_, m, d): Date) -> Option<&'static str> {
    Some(match (m, d) {
        (1, 1) => tr("New Year’s Day", "Tết Dương lịch"),
        (1, 24) => tr("International Day of Education", "Ngày Quốc tế Giáo dục"),
        (2, 14) => tr("Valentine’s Day", "Lễ Tình nhân"),
        (2, 21) => tr(
            "International Mother Language Day",
            "Ngày Quốc tế Tiếng mẹ đẻ",
        ),
        (3, 8) => tr("International Women’s Day", "Ngày Quốc tế Phụ nữ"),
        (3, 20) => tr("International Day of Happiness", "Ngày Quốc tế Hạnh phúc"),
        (3, 22) => tr("World Water Day", "Ngày Nước thế giới"),
        (4, 7) => tr("World Health Day", "Ngày Sức khỏe thế giới"),
        (4, 22) => tr("Earth Day", "Ngày Trái Đất"),
        (5, 1) => tr("Labour Day", "Ngày Quốc tế Lao động"),
        (5, 15) => tr("International Day of Families", "Ngày Quốc tế Gia đình"),
        (6, 5) => tr("World Environment Day", "Ngày Môi trường thế giới"),
        (7, 30) => tr("International Day of Friendship", "Ngày Quốc tế Tình bạn"),
        (8, 12) => tr("International Youth Day", "Ngày Quốc tế Thanh niên"),
        (9, 21) => tr("International Day of Peace", "Ngày Quốc tế Hòa bình"),
        (10, 5) => tr("World Teachers’ Day", "Ngày Nhà giáo thế giới"),
        (10, 10) => tr("World Mental Health Day", "Ngày Sức khỏe tâm thần thế giới"),
        (10, 24) => tr("United Nations Day", "Ngày Liên Hợp Quốc"),
        (11, 20) => tr("World Children’s Day", "Ngày Trẻ em thế giới"),
        (12, 10) => tr("Human Rights Day", "Ngày Nhân quyền"),
        (12, 25) => tr("Christmas", "Giáng sinh"),
        _ => return None,
    })
}

/// `n` days after a date.
pub fn ahead(date: Date, n: u16) -> Date {
    (0..n).fold(date, |d, _| tomorrow(d))
}

pub fn key((y, m, d): Date) -> String {
    format!("CalendarEvent{y:04}{m:02}{d:02}")
}

/// How a day the user named comes back: a birthday every year, a death anniversary (giỗ) every
/// year of the lunar calendar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Repeat {
    Once,
    Year,
    Lunar,
    /// one of the couple's days (love.rs): theirs to change too
    Couple,
}

/// The days that come back, in one setting: "S0308" (8 March) or "L0115" (the 15th of the first
/// lunar month), MID, the name; SEP between two of them. (One that does not is under `key`.)
const YEARLY: &str = "YearlyDays";
const SEP: char = '\u{1E}';
const MID: char = '\u{1F}';

fn yearly() -> Vec<(String, String)> {
    let kept = reg::get_string(YEARLY).unwrap_or_default();
    kept.split(SEP).filter_map(|s| s.split_once(MID)).map(|(k, n)| (k.into(), n.into())).collect()
}

fn save_yearly(list: &[(String, String)]) {
    let all: Vec<String> = list.iter().map(|(k, n)| format!("{k}{MID}{n}")).collect();
    reg::set_string(YEARLY, &all.join(&SEP.to_string()));
}

/// A date in the lunar calendar: (day, month, year, leap month).
pub fn lunar((y, m, d): Date) -> (i64, i64, i64, bool) {
    crate::lunar::to_lunar(d.into(), m.into(), y.into())
}

fn slot(date: Date, repeat: Repeat) -> String {
    let (d, m, ..) = lunar(date);
    match repeat {
        Repeat::Lunar => format!("L{m:02}{d:02}"),
        _ => format!("S{:02}{:02}", date.1, date.2),
    }
}

/// Whether the yearly day `slot` falls on a date. The 29th of February, and the 30th of a lunar
/// month that has 29 days this time, are kept a day early; a leap lunar month has none (they were
/// in the month before).
fn falls(slot: &str, date: Date) -> bool {
    let Some((m, d)) = slot.get(1..3).zip(slot.get(3..5)).and_then(|(m, d)| Some((m.parse::<u16>().ok()?, d.parse::<u16>().ok()?))) else { return false };
    if slot.starts_with('S') {
        return (m, d) == (date.1, date.2) || ((m, d) == (2, 29) && (date.1, date.2) == (2, 28) && days(date.0, 2) == 28);
    }
    let (ld, lm, _, leap) = lunar(date);
    !leap && lm == m as i64 && (ld == d as i64 || (d == 30 && ld == 29 && lunar(tomorrow(date)).0 == 1))
}

/// The user's names for a date: how each comes back, the name, where it is kept.
fn names(date: Date) -> Vec<(Repeat, String, String)> {
    let once = reg::get_string(&key(date)).filter(|n| !n.is_empty()).map(|n| (Repeat::Once, n, key(date)));
    let back = yearly().into_iter().filter(|(k, _)| falls(k, date)).map(|(k, n)| (if k.starts_with('L') { Repeat::Lunar } else { Repeat::Year }, n, k));
    once.into_iter().chain(back).collect()
}

/// What the user named a date in the calendar.
pub fn own(date: Date) -> String {
    names(date).into_iter().map(|n| n.1).collect::<Vec<_>>().join(" · ")
}

/// ... with what the couple has on it.
pub fn note(date: Date) -> String {
    let love = crate::love::on(std::iter::once(date)).into_iter().map(|l| l.1);
    names(date).into_iter().map(|n| n.1).chain(love).collect::<Vec<_>>().join(" · ")
}

/// The name shown to be changed, and how it comes back.
pub fn entry(date: Date) -> (Repeat, String) {
    names(date).into_iter().next().map(|n| (n.0, n.1))
        .or_else(|| crate::love::own_on(date).map(|n| (Repeat::Couple, n)))
        .unwrap_or((Repeat::Once, String::new()))
}

/// Give the date's entry another name (empty: remove it).
pub fn rename(date: Date, name: &str) {
    let name: String = name.chars().filter(|c| !c.is_control()).collect();
    match names(date).into_iter().next() {
        Some((r, _, k)) if r != Repeat::Once => {
            let mut list = yearly();
            if let Some(i) = list.iter().position(|e| e.0 == k) {
                if name.is_empty() {
                    list.remove(i);
                } else {
                    list[i].1 = name;
                }
            }
            save_yearly(&list);
        }
        None if crate::love::own_on(date).is_some() => crate::love::rename_on(date, &name),
        _ => reg::set_string(&key(date), &name),
    }
}

/// The date's entry: once, then every year, then every lunar year, then once again.
pub fn cycle(date: Date) {
    let Some((repeat, name, at)) = names(date).into_iter().next() else { return };
    let mut list = yearly();
    let next = match repeat {
        Repeat::Once => Repeat::Year,
        // (a leap month's day has no lunar year of its own: `falls`)
        Repeat::Year if !lunar(date).3 => Repeat::Lunar,
        _ => Repeat::Once,
    };
    if repeat == Repeat::Once {
        reg::set_string(&at, "");
    } else if let Some(i) = list.iter().position(|e| e.0 == at && e.1 == name) {
        list.remove(i);
    }
    if next == Repeat::Once {
        reg::set_string(&key(date), &name);
    } else {
        // (first: it stays the one shown)
        list.insert(0, (slot(date, next), name));
    }
    save_yearly(&list);
}

pub fn title(date: Date) -> String {
    with_holiday(note(date), date)
}

pub fn with_holiday(name: String, date: Date) -> String {
    match holiday(date) {
        Some(day) if !name.is_empty() => format!("{name} · {day}"),
        Some(day) => day.to_owned(),
        None => name,
    }
}

pub fn pin((y, m, d): Date) {
    let name = title((y, m, d));
    if !name.is_empty() {
        reg::set_string("CountName", &name);
        reg::set_string(
            "CountDate",
            &widgets::date_text((y.into(), m.into(), d.into())),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_that_come_back() {
        // Christmas Eve 2026 is 16/11 in the lunar calendar
        assert_eq!(slot((2026, 12, 24), Repeat::Year), "S1224");
        assert_eq!(slot((2026, 12, 24), Repeat::Lunar), "L1116");
        assert!(falls("S1224", (2030, 12, 24)) && !falls("S1224", (2030, 12, 25)));
        // Tết and mid-autumn
        assert!(falls("L0101", (2026, 2, 17)) && falls("L0101", (2025, 1, 29)) && !falls("L0101", (2026, 1, 1)));
        assert!(falls("L0815", (2025, 10, 6)));
        // born on a 29 February
        assert!(falls("S0229", (2028, 2, 29)) && !falls("S0229", (2028, 2, 28)) && falls("S0229", (2027, 2, 28)));
        assert!(!falls("S02", (2027, 2, 28)) && !falls("", (2027, 2, 28)));
        // every lunar day of the year, the 30th too, comes exactly once in each lunar year
        // (2025 had a leap month, its sixth)
        for (from, to) in [((2025, 1, 29), (2026, 2, 17)), ((2026, 2, 17), (2027, 2, 6))] {
            for s in ["L0101", "L0130", "L0230", "L0610", "L0630", "L0730", "L1130", "L1223"] {
                let (mut d, mut n) = (from, 0);
                while d != to {
                    n += falls(s, d) as u32;
                    d = tomorrow(d);
                }
                assert_eq!(n, 1, "{s} from {from:?}");
            }
        }
    }

    #[test]
    fn month_edges() {
        assert_eq!(tomorrow((2024, 2, 28)), (2024, 2, 29));
        assert_eq!(tomorrow((2026, 12, 31)), (2027, 1, 1));
        assert_eq!(month((2025, 3, 31), -1), (2025, 2, 28));
        assert_eq!(weekends(2026, 12), (4, 4));
        assert_eq!(weekends(2026, 8), (5, 5));
        assert_eq!(weekends(2026, 2), (4, 4));
        assert_eq!(weekends(2026, 5), (5, 5));
        assert_eq!(weekends(2026, 1), (5, 4));
        assert!(holiday(tomorrow((2026, 3, 7))).is_some());
    }
}
