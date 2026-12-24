//! Two UI languages: English and Vietnamese. Every user-facing string goes through `tr`.

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Globalization::GetUserDefaultUILanguage;

static VI: AtomicBool = AtomicBool::new(false);

/// Tests that switch the language hold this while they do.
#[cfg(test)]
pub static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub fn is_vi() -> bool {
    VI.load(Ordering::Relaxed)
}

pub fn set_vi(on: bool) {
    VI.store(on, Ordering::Relaxed);
}

/// Vietnamese when Windows itself is in Vietnamese, otherwise English.
pub fn system_is_vi() -> bool {
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x2a }
}

pub fn tr(en: &'static str, vi: &'static str) -> &'static str {
    if is_vi() { vi } else { en }
}

/// `dow`: 0 = Sunday … 6 = Saturday (as Windows reports it).
pub fn weekday(dow: u16) -> &'static str {
    const EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const VI: [&str; 7] = ["Chủ nhật", "Thứ hai", "Thứ ba", "Thứ tư", "Thứ năm", "Thứ sáu", "Thứ bảy"];
    let i = dow as usize % 7;
    if is_vi() { VI[i] } else { EN[i] }
}

/// Column headers for a Monday-first calendar.
pub fn weekday_heads() -> [&'static str; 7] {
    if is_vi() {
        ["T2", "T3", "T4", "T5", "T6", "T7", "CN"]
    } else {
        ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"]
    }
}

pub fn month_title(month: u16, year: u16) -> String {
    const EN: [&str; 12] = [
        "January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
        "November", "December",
    ];
    if is_vi() {
        format!("Tháng {month}, {year}")
    } else {
        format!("{} {year}", EN[(month as usize).clamp(1, 12) - 1])
    }
}

pub fn date_line(year: u16, month: u16, day: u16, dow: u16) -> String {
    const EN: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    if is_vi() {
        format!("{}, {day:02}/{month:02}/{year}", weekday(dow))
    } else {
        format!("{}, {} {day}, {year}", weekday(dow), EN[(month as usize).clamp(1, 12) - 1])
    }
}

/// Short text for a WMO weather code (Open-Meteo).
pub fn weather_text(code: u32) -> &'static str {
    match code {
        0 => tr("Clear", "Trời quang"),
        1 | 2 => tr("Partly cloudy", "Có mây"),
        3 => tr("Overcast", "Nhiều mây"),
        45 | 48 => tr("Fog", "Sương mù"),
        51..=57 => tr("Drizzle", "Mưa phùn"),
        61..=67 | 80..=82 => tr("Rain", "Mưa"),
        71..=77 | 85 | 86 => tr("Snow", "Tuyết"),
        95..=99 => tr("Thunderstorm", "Dông"),
        _ => tr("Weather", "Thời tiết"),
    }
}
