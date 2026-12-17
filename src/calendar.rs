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

pub fn key((y, m, d): Date) -> String {
    format!("CalendarEvent{y:04}{m:02}{d:02}")
}
pub fn note(date: Date) -> String {
    reg::get_string(&key(date)).unwrap_or_default()
}
pub fn title(date: Date) -> String {
    let name = note(date);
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
