//! Current weather from Open-Meteo (free, no key). Location: the Windows location service
//! (Wi-Fi / GPS, street level) when it is on and desktop apps may use it, named with
//! OpenStreetMap's Nominatim; otherwise the public IP (ip-api.com, city level). A city picked on
//! the Weather page (found by name with Open-Meteo's geocoding) goes before all of them.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::net;

#[derive(Clone, Debug)]
pub struct Weather {
    pub temp: f32,
    pub code: u32,
    pub day: bool,
    pub hi: f32,
    pub lo: f32,
    pub city: String,
    /// today's sunrise and sunset, minutes after midnight (the place's own time)
    pub sun: Option<(u32, u32)>,
    /// today and the days after it: the weekday (0 = Monday), its weather code, low, high
    pub days: Vec<(u16, u32, f32, f32)>,
    /// the place's clock, seconds ahead of UTC
    pub offset: i64,
    /// the hours to come: when each starts (the place's own time, s since 1970), the chance of
    /// rain in it (percent) and how much (mm)
    pub rain: Vec<(i64, u8, f32)>,
}

/// Settings → General → "Warn before it rains".
pub fn rain_on() -> bool {
    crate::reg::get_bool("RainWarn", true)
}

impl Weather {
    /// The first hour it will likely rain in, when it is dry now: its start on the clock
    /// (minutes; the hour under way too), seconds until then, the chance.
    pub fn rain_ahead(&self, now: i64) -> Option<(u32, i64, u8)> {
        let now = now + self.offset;
        if self.code >= 51 {
            return None;
        }
        let (at, chance, _) = *self.rain.iter().find(|r| r.0 + 3600 > now && r.1 >= 60 && r.2 >= 0.2)?;
        Some(((at.rem_euclid(86400) / 60) as u32, (at - now).max(0), chance))
    }
}

/// Open-Meteo's hours: each one's rain is what fell in the hour before its time.
fn hours(v: &serde_json::Value) -> Option<Vec<(i64, u8, f32)>> {
    let h = v.get("hourly")?;
    let list = |k: &str| h.get(k)?.as_array();
    let (time, chance, much) = (list("time")?, list("precipitation_probability")?, list("precipitation")?);
    Some(time.iter().zip(chance).zip(much).filter_map(|((t, p), mm)| {
        // "2026-12-24T14:00"
        let (date, clock) = t.as_str()?.split_once('T')?;
        let mut d = date.split('-').map(|n| n.parse::<i64>().ok());
        let (y, m, d) = (d.next()??, d.next()??, d.next()??);
        let hour: i64 = clock.get(..2)?.parse().ok()?;
        Some((crate::widgets::days_from_civil(y as i32, m as u32, d as u32) * 86400 + (hour - 1) * 3600, p.as_f64()?.clamp(0.0, 100.0) as u8, mm.as_f64()? as f32))
    }).collect())
}

/// Hit::WEdit's id for the city search on the Weather page: its list is open while typing there.
pub const EDIT: u8 = 94;

/// A city to show the weather of.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub lat: f64,
    pub lon: f64,
    pub name: String,
    /// where that is: "Thành phố Đà Nẵng, Việt Nam"
    pub area: String,
}

impl Spot {
    fn line(&self) -> String {
        let clean = |s: &str| s.replace(['|', '\n', '\r'], " ");
        format!("{:.4}|{:.4}|{}|{}", self.lat, self.lon, clean(&self.name), clean(&self.area))
    }
    fn read(line: &str) -> Option<Spot> {
        let mut p = line.split('|');
        let (lat, lon) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        Some(Spot { lat, lon, name: p.next().filter(|n| !n.is_empty())?.into(), area: p.next().unwrap_or_default().into() })
    }
}

/// The city picked, None: wherever this computer is.
pub fn chosen() -> Option<Spot> {
    Spot::read(&crate::reg::get_string("WeatherPlace")?)
}

/// The last cities picked, the newest first.
fn recent() -> Vec<Spot> {
    crate::reg::get_string("WeatherPlaces").unwrap_or_default().lines().filter_map(Spot::read).collect()
}

/// Show this city from now on (None: wherever this computer is) and fetch its weather at once.
pub fn choose(spot: Option<Spot>) {
    crate::reg::set_string("WeatherPlace", &spot.as_ref().map(Spot::line).unwrap_or_default());
    if let Some(s) = spot {
        let mut list = recent();
        list.retain(|o| (&o.name, &o.area) != (&s.name, &s.area));
        list.insert(0, s);
        list.truncate(5);
        crate::reg::set_string("WeatherPlaces", &list.iter().map(Spot::line).collect::<Vec<_>>().join("\n"));
    }
    *KICK.0.lock().unwrap() = true;
    KICK.1.notify_all();
}

/// Another place was picked: do not wait for the next round.
static KICK: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

#[derive(Default)]
struct Search {
    query: String,
    /// None: still asking; Err: no connection
    found: Option<Result<Vec<Spot>, ()>>,
}
static SEARCH: Mutex<Option<Search>> = Mutex::new(None);

/// What is typed in the city field: look it up once typing pauses (the same text: nothing to do).
pub fn search(typed: &str) {
    let q = typed.trim().to_string();
    {
        let mut s = SEARCH.lock().unwrap();
        if s.as_ref().map_or("", |s| s.query.as_str()) == q {
            return;
        }
        *s = Some(Search { query: q.clone(), found: None });
    }
    if q.chars().count() < 2 {
        return;
    }
    std::thread::spawn(move || {
        let still = |s: &Option<Search>| s.as_ref().is_some_and(|s| s.query == q);
        std::thread::sleep(Duration::from_millis(350));
        if !still(&SEARCH.lock().unwrap()) {
            return;
        }
        let found = find(&q);
        let mut s = SEARCH.lock().unwrap();
        if still(&s) {
            *s = Some(Search { query: q.clone(), found: Some(found) });
            drop(s);
            crate::events::emit(crate::events::Event::Redraw);
        }
    });
}

/// What the city list shows under what is typed: the cities, and a word when there are none.
pub fn listed(typed: &str) -> (Vec<Spot>, &'static str) {
    use crate::i18n::tr;
    let q = typed.trim();
    if q.is_empty() {
        return (recent(), "");
    }
    match SEARCH.lock().unwrap().as_ref().filter(|s| s.query == q).and_then(|s| s.found.as_ref()) {
        Some(Ok(v)) if v.is_empty() => (Vec::new(), tr("No city by that name", "Không thấy thành phố này")),
        Some(Ok(v)) => (v.clone(), ""),
        Some(Err(())) => (Vec::new(), tr("No connection", "Không kết nối được")),
        None if q.chars().count() < 2 => (Vec::new(), tr("Keep typing…", "Gõ thêm chút nữa…")),
        None => (Vec::new(), tr("Searching…", "Đang tìm…")),
    }
}

fn find(q: &str) -> Result<Vec<Spot>, ()> {
    let lang = if crate::i18n::is_vi() { "vi" } else { "en" };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={lang}&format=json", crate::ask::url_encode(q));
    match net::get(&url) {
        Some((200, body)) => spots(&body).ok_or(()),
        _ => Err(()),
    }
}

/// The cities in Open-Meteo's answer (it leaves "results" out when there are none).
fn spots(body: &str) -> Option<Vec<Spot>> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let list = v.get("results").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    Some(list.iter().filter_map(|r| {
        let s = |k: &str| r.get(k).and_then(|x| x.as_str()).unwrap_or_default();
        let name = short_name(s("name"));
        let area = [s("admin1"), s("country")].into_iter().filter(|a| !a.is_empty() && *a != name).collect::<Vec<_>>().join(", ");
        // towns only: the answer has airports and hills by that name too
        (!name.is_empty() && r.get("feature_code").and_then(|f| f.as_str()).is_none_or(|f| f.starts_with("PPL"))).then_some(())?;
        Some(Spot { lat: r.get("latitude")?.as_f64()?, lon: r.get("longitude")?.as_f64()?, name: name.into(), area })
    }).collect())
}

pub type Shared = Arc<Mutex<Option<Weather>>>;

type Place = (f64, f64, String);

pub fn spawn() -> Shared {
    let shared: Shared = Arc::new(Mutex::new(None));
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut ip_loc: Option<Place> = None;
        // the last named device position: no new name lookup while the machine stays put
        let mut named: Option<Place> = None;
        let mut n = 0u32;
        loop {
            *KICK.0.lock().unwrap() = false;
            let pick = chosen();
            let loc = match pick.is_none().then(device_position).flatten() {
                _ if pick.is_some() => pick.clone().map(|p| (p.lat, p.lon, p.name)),
                Some((lat, lon)) => {
                    let near = named.as_ref().is_some_and(|(a, b, _)| (a - lat).abs() < 0.01 && (b - lon).abs() < 0.01);
                    if !near {
                        let name = place_name(lat, lon)
                            .or_else(|| ip_loc.as_ref().map(|p| p.2.clone()))
                            .unwrap_or_default();
                        named = Some((lat, lon, name));
                    }
                    let name = named.as_ref().map(|p| p.2.clone()).unwrap_or_default();
                    Some((lat, lon, name))
                }
                None => {
                    if ip_loc.is_none() || n % 12 == 0 {
                        ip_loc = locate_ip().or(ip_loc.take());
                    }
                    ip_loc.clone()
                }
            };
            if let Some((lat, lon, name)) = &loc {
                crate::events::log(&format!("weather place: {name} ({lat:.2}, {lon:.2})"));
            }
            let ok = match &loc {
                Some((lat, lon, city)) => match fetch(*lat, *lon, city) {
                    Some(w) => {
                        // (another place picked meanwhile: this one is not shown)
                        if pick == chosen() {
                            *s.lock().unwrap() = Some(w);
                            crate::events::emit(crate::events::Event::Redraw);
                        }
                        true
                    }
                    None => false,
                },
                None => false,
            };
            n += 1;
            let wait = Duration::from_secs(if ok { 30 * 60 } else { 3 * 60 });
            let kicked = KICK.1.wait_timeout_while(KICK.0.lock().unwrap(), wait, |k| !*k).is_ok_and(|(k, _)| *k);
            if kicked {
                // the old place's weather under the new name would be wrong
                *s.lock().unwrap() = None;
                crate::events::emit(crate::events::Event::Redraw);
            }
        }
    });
    shared
}

/// Where the machine is, from the Windows location service. None when location is off
/// (Settings → Privacy & security → Location) or no fix comes within 15 s.
fn device_position() -> Option<(f64, f64)> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy};
    use windows::Foundation::TimeSpan;
    let access = Geolocator::RequestAccessAsync().ok()?.join().ok()?;
    crate::events::log(&format!("location access: {}", access.0));
    if access != GeolocationAccessStatus::Allowed {
        return None;
    }
    let g = Geolocator::new().ok()?;
    let _ = g.SetDesiredAccuracy(PositionAccuracy::Default);
    // a fix up to 10 minutes old is fine; give up after 15 s (TimeSpan counts 100 ns)
    let age = TimeSpan { duration: 10 * 60 * 10_000_000 };
    let timeout = TimeSpan { duration: 15 * 10_000_000 };
    let pos = g.GetGeopositionAsyncWithAgeAndTimeout(age, timeout).ok()?.join().ok()?;
    let p = pos.Coordinate().ok()?.Point().ok()?.Position().ok()?;
    Some((p.Latitude, p.Longitude))
}

/// The district or town at a position ("Kiến An"), from OpenStreetMap.
fn place_name(lat: f64, lon: f64) -> Option<String> {
    let lang = if crate::i18n::is_vi() { "vi" } else { "en" };
    let url = format!(
        "https://nominatim.openstreetmap.org/reverse?lat={lat:.4}&lon={lon:.4}&format=jsonv2&zoom=12&accept-language={lang}"
    );
    let (status, body) = net::get(&url)?;
    if status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let addr = v.get("address")?;
    let name = ["city_district", "suburb", "town", "village", "county", "city", "state"]
        .iter()
        .find_map(|k| addr.get(*k).and_then(|x| x.as_str()))?;
    Some(short_name(name).to_string())
}

/// "Phường Kiến An" → "Kiến An", "Thành phố Hải Phòng" → "Hải Phòng".
fn short_name(name: &str) -> &str {
    const PREFIXES: [&str; 9] =
        ["Thành phố ", "Thị xã ", "Thị trấn ", "Phường ", "Quận ", "Huyện ", "Xã ", "Tỉnh ", "City of "];
    PREFIXES.iter().find_map(|p| name.strip_prefix(p)).filter(|s| !s.is_empty()).unwrap_or(name)
}

fn locate_ip() -> Option<Place> {
    let (status, body) = net::get("http://ip-api.com/json/?fields=status,lat,lon,city")?;
    if status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    if v.get("status")?.as_str()? != "success" {
        return None;
    }
    Some((v.get("lat")?.as_f64()?, v.get("lon")?.as_f64()?, v.get("city")?.as_str()?.to_string()))
}

fn fetch(lat: f64, lon: f64, city: &str) -> Option<Weather> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat:.3}&longitude={lon:.3}\
         &current=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset\
         &hourly=precipitation_probability,precipitation&forecast_hours=12\
         &timezone=auto&forecast_days=5"
    );
    let (status, body) = net::get(&url)?;
    if status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let cur = v.get("current")?;
    let daily = v.get("daily")?;
    let first = |k: &str| daily.get(k)?.as_array()?.first()?.as_f64();
    // "2026-12-09T06:22" → minutes after midnight
    let minutes = |k: &str| -> Option<u32> {
        let t = daily.get(k)?.as_array()?.first()?.as_str()?;
        let hm = t.split('T').nth(1)?;
        let (h, m) = hm.split_once(':')?;
        Some(h.parse::<u32>().ok()? * 60 + m.get(..2)?.parse::<u32>().ok()?)
    };
    let days = (0..5).map_while(|i| {
        let at = |k: &str| daily.get(k)?.as_array()?.get(i);
        let mut date = at("time")?.as_str()?.split('-').map(|p| p.parse::<u16>());
        let (y, m, d) = (date.next()?.ok()?, date.next()?.ok()?, date.next()?.ok()?);
        Some((crate::calendar::weekday((y, m, d)), at("weather_code")?.as_u64()? as u32, at("temperature_2m_min")?.as_f64()? as f32, at("temperature_2m_max")?.as_f64()? as f32))
    }).collect();
    Some(Weather {
        days,
        temp: cur.get("temperature_2m")?.as_f64()? as f32,
        code: cur.get("weather_code")?.as_u64()? as u32,
        day: cur.get("is_day").and_then(|d| d.as_u64()).unwrap_or(1) == 1,
        hi: first("temperature_2m_max")? as f32,
        lo: first("temperature_2m_min")? as f32,
        city: city.to_string(),
        offset: v.get("utc_offset_seconds").and_then(|o| o.as_i64()).unwrap_or_else(crate::ai::local_offset),
        sun: minutes("sunrise").zip(minutes("sunset")),
        rain: hours(&v).unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cities_found_and_kept() {
        let body = r#"{"results":[{"name":"Đà Nẵng","latitude":16.06778,"longitude":108.22083,"admin1":"Da Nang","country":"Việt Nam"},{"name":"Singapore","latitude":1.28967,"longitude":103.85007,"country":"Singapore"},{"name":"broken"},{"name":"Bạch Mai","latitude":21.0,"longitude":105.8,"feature_code":"AIRF"}],"generationtime_ms":0.5}"#;
        let got = spots(body).unwrap();
        assert_eq!(got.iter().map(|s| (s.name.as_str(), s.area.as_str())).collect::<Vec<_>>(), [("Đà Nẵng", "Da Nang, Việt Nam"), ("Singapore", "")]);
        assert_eq!(spots(r#"{"generationtime_ms":0.5}"#), Some(vec![]));
        assert_eq!(spots("<html>"), None);
        let back = Spot::read(&got[0].line()).unwrap();
        assert_eq!((back.name.as_str(), back.area.as_str(), back.lat), ("Đà Nẵng", "Da Nang, Việt Nam", 16.0678));
        assert_eq!(Spot::read(""), None);
    }

    #[test]
    fn rain_ahead_of_time() {
        let v: serde_json::Value = serde_json::from_str(r#"{"hourly":{"time":["2026-12-24T14:00","2026-12-24T15:00","2026-12-24T16:00","2026-12-24T17:00"],"precipitation_probability":[10,40,85,null],"precipitation":[0.0,0.1,2.4,1.0]}}"#).unwrap();
        let mut w = Weather { temp: 27.0, code: 3, day: true, hi: 30.0, lo: 24.0, city: String::new(), sun: None, days: vec![], offset: 7 * 3600, rain: hours(&v).unwrap() };
        assert_eq!(w.rain.len(), 3);
        // 13:40 there: the rain between 15:00 and 16:00 is 80 minutes away
        let now = crate::widgets::days_from_civil(2026, 12, 24) * 86400 + (13 * 60 + 40) * 60 - w.offset;
        assert_eq!(w.rain_ahead(now), Some((15 * 60, 80 * 60, 85)));
        assert_eq!(w.rain_ahead(now + 100 * 60), Some((15 * 60, 0, 85)));
        assert_eq!(w.rain_ahead(now + 150 * 60), None);
        // raining already
        w.code = 61;
        assert_eq!(w.rain_ahead(now), None);
        assert!(hours(&serde_json::json!({})).is_none());
    }

    #[test]
    #[ignore = "asks Open-Meteo"]
    fn the_hours_come_too() {
        let w = fetch(21.03, 105.85, "Hà Nội").unwrap();
        println!("{:?}", w.rain);
        let now = crate::ai::unix_now() + w.offset;
        assert!(w.rain.len() >= 11 && (w.rain[0].0 - now).abs() <= 2 * 3600);
    }

    #[test]
    #[ignore = "asks Open-Meteo"]
    fn finds_a_city() {
        let got = find("Hanoi").unwrap();
        assert!(got.iter().any(|s| (s.lat - 21.0).abs() < 0.3 && (s.lon - 105.8).abs() < 0.3), "{got:?}");
        // typed with its marks
        let got = find("Đà Lạt").unwrap();
        assert!(got.iter().any(|s| (s.lat - 11.9).abs() < 0.3 && (s.lon - 108.4).abs() < 0.3), "{got:?}");
    }

    #[test]
    fn short_names() {
        assert_eq!(short_name("Phường Kiến An"), "Kiến An");
        assert_eq!(short_name("Thành phố Hải Phòng"), "Hải Phòng");
        assert_eq!(short_name("Hanoi"), "Hanoi");
    }
}
