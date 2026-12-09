//! The Vietnamese lunar calendar (âm lịch), for the Widget tab: Hồ Ngọc Đức's well-known
//! astronomical method, in Vietnam's time zone (UTC+7).

use std::f64::consts::PI;

const TZ: f64 = 7.0;

fn jd_from_date(d: i64, m: i64, y: i64) -> i64 {
    let a = (14 - m) / 12;
    let y = y + 4800 - a;
    let m = m + 12 * a - 3;
    let jd = d + (153 * m + 2) / 5 + 365 * y + y / 4 - y / 100 + y / 400 - 32045;
    if jd < 2299161 { d + (153 * m + 2) / 5 + 365 * y + y / 4 - 32083 } else { jd }
}

/// The day (Julian day number) of the k-th new moon after 1900-01-01.
fn new_moon_day(k: i64) -> i64 {
    let k = k as f64;
    let t = k / 1236.85;
    let t2 = t * t;
    let t3 = t2 * t;
    let dr = PI / 180.0;
    let mut jd1 = 2415020.75933 + 29.53058868 * k + 0.0001178 * t2 - 0.000000155 * t3;
    jd1 += 0.00033 * ((166.56 + 132.87 * t - 0.009173 * t2) * dr).sin();
    let m = 359.2242 + 29.10535608 * k - 0.0000333 * t2 - 0.00000347 * t3;
    let mpr = 306.0253 + 385.81691806 * k + 0.0107306 * t2 + 0.00001236 * t3;
    let f = 21.2964 + 390.67050646 * k - 0.0016528 * t2 - 0.00000239 * t3;
    let mut c1 = (0.1734 - 0.000393 * t) * (m * dr).sin() + 0.0021 * (2.0 * dr * m).sin();
    c1 -= 0.4068 * (mpr * dr).sin() - 0.0161 * (dr * 2.0 * mpr).sin();
    c1 -= 0.0004 * (dr * 3.0 * mpr).sin();
    c1 += 0.0104 * (dr * 2.0 * f).sin() - 0.0051 * (dr * (m + mpr)).sin();
    c1 -= 0.0074 * (dr * (m - mpr)).sin() - 0.0004 * (dr * (2.0 * f + m)).sin();
    c1 -= 0.0004 * (dr * (2.0 * f - m)).sin() - 0.0006 * (dr * (2.0 * f + mpr)).sin();
    c1 += 0.0010 * (dr * (2.0 * f - mpr)).sin() + 0.0005 * (dr * (2.0 * mpr + m)).sin();
    let dt = if t < -11.0 {
        0.001 + 0.000839 * t + 0.0002261 * t2 - 0.00000845 * t3 - 0.000000081 * t * t3
    } else {
        -0.000278 + 0.000265 * t + 0.000262 * t2
    };
    (jd1 + c1 - dt + 0.5 + TZ / 24.0).floor() as i64
}

/// The sun's longitude at a day's start, as one of 12 sectors (0..11).
fn sun_longitude(jdn: i64) -> i64 {
    let t = (jdn as f64 - 2451545.5 - TZ / 24.0) / 36525.0;
    let t2 = t * t;
    let dr = PI / 180.0;
    let m = 357.52910 + 35999.05030 * t - 0.0001559 * t2 - 0.00000048 * t * t2;
    let l0 = 280.46645 + 36000.76983 * t + 0.0003032 * t2;
    let mut dl = (1.914600 - 0.004817 * t - 0.000014 * t2) * (dr * m).sin();
    dl += (0.019993 - 0.000101 * t) * (dr * 2.0 * m).sin() + 0.000290 * (dr * 3.0 * m).sin();
    let l = (l0 + dl) * dr;
    let l = l - PI * 2.0 * (l / (PI * 2.0)).floor();
    (l / PI * 6.0).floor() as i64
}

/// The day the 11th lunar month of year `y` starts.
fn month11(y: i64) -> i64 {
    let off = jd_from_date(31, 12, y) - 2415021;
    let k = (off as f64 / 29.530588853).floor() as i64;
    let nm = new_moon_day(k);
    if sun_longitude(nm) >= 9 { new_moon_day(k - 1) } else { nm }
}

fn leap_offset(a11: i64) -> i64 {
    let k = ((a11 as f64 - 2415021.076998695) / 29.530588853 + 0.5).floor() as i64;
    let mut last;
    let mut i = 1;
    let mut arc = sun_longitude(new_moon_day(k + i));
    loop {
        last = arc;
        i += 1;
        arc = sun_longitude(new_moon_day(k + i));
        if arc == last || i >= 14 {
            break;
        }
    }
    i - 1
}

/// A solar date as the lunar one: (day, month, year, leap month).
pub fn to_lunar(d: i64, m: i64, y: i64) -> (i64, i64, i64, bool) {
    let day = jd_from_date(d, m, y);
    let k = ((day as f64 - 2415021.076998695) / 29.530588853).floor() as i64;
    let mut start = new_moon_day(k + 1);
    if start > day {
        start = new_moon_day(k);
    }
    let mut a11 = month11(y);
    let mut b11 = a11;
    let mut ly;
    if a11 >= start {
        ly = y;
        a11 = month11(y - 1);
    } else {
        ly = y + 1;
        b11 = month11(y + 1);
    }
    let ld = day - start + 1;
    let diff = (start - a11) / 29;
    let mut leap = false;
    let mut lm = diff + 11;
    if b11 - a11 > 365 {
        let lo = leap_offset(a11);
        if diff >= lo {
            lm = diff + 10;
            if diff == lo {
                leap = true;
            }
        }
    }
    if lm > 12 {
        lm -= 12;
    }
    if lm >= 11 && diff < 4 {
        ly -= 1;
    }
    (ld, lm, ly, leap)
}

/// The year's name: "Bính Ngọ".
pub fn year_name(y: i64) -> String {
    const CAN: [&str; 10] = ["Canh", "Tân", "Nhâm", "Quý", "Giáp", "Ất", "Bính", "Đinh", "Mậu", "Kỷ"];
    const CHI: [&str; 12] = ["Thân", "Dậu", "Tuất", "Hợi", "Tý", "Sửu", "Dần", "Mão", "Thìn", "Tỵ", "Ngọ", "Mùi"];
    format!("{} {}", CAN[y.rem_euclid(10) as usize], CHI[y.rem_euclid(12) as usize])
}

/// Today in the lunar calendar, and the days until the next full moon (Rằm, the 15th) and the
/// next new month (Mùng 1). Worked out once a day.
pub fn today(ymd: (u16, u16, u16)) -> Option<((i64, i64, i64, bool), i64, i64)> {
    use std::sync::Mutex;
    type Day = ((u16, u16, u16), ((i64, i64, i64, bool), i64, i64));
    static CACHE: Mutex<Option<Day>> = Mutex::new(None);
    if ymd.0 == 0 {
        return None;
    }
    let mut c = CACHE.lock().unwrap();
    if let Some((k, v)) = c.as_ref().filter(|(k, _)| *k == ymd) {
        let _ = k;
        return Some(*v);
    }
    let (y, m, d) = (ymd.0 as i64, ymd.1 as i64, ymd.2 as i64);
    let now = to_lunar(d, m, y);
    let base = crate::widgets::days_from_civil(y as i32, m as u32, d as u32);
    let (mut full, mut new) = (-1, -1);
    for n in 0..32 {
        let (yy, mm, dd) = civil_from_days(base + n);
        let l = to_lunar(dd, mm, yy);
        if full < 0 && l.0 == 15 {
            full = n;
        }
        if new < 0 && l.0 == 1 {
            new = n;
        }
        if full >= 0 && new >= 0 {
            break;
        }
    }
    let v = (now, full.max(0), new.max(0));
    *c = Some((ymd, v));
    Some(v)
}

/// Days since 1970-01-01 → (year, month, day).
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lunar_dates() {
        // Tết (1/1 lunar) of a few years
        assert_eq!(to_lunar(17, 2, 2026), (1, 1, 2026, false));
        assert_eq!(to_lunar(29, 1, 2025), (1, 1, 2025, false));
        assert_eq!(to_lunar(10, 2, 2024), (1, 1, 2024, false));
        // Mid-autumn 2025 (15/8 lunar) was 6 October
        assert_eq!(to_lunar(6, 10, 2025), (15, 8, 2025, false));
        assert_eq!(year_name(2026), "Bính Ngọ");
        assert_eq!(year_name(2025), "Ất Tỵ");
        assert_eq!(civil_from_days(crate::widgets::days_from_civil(2026, 12, 8)), (2026, 12, 8));
    }
}
