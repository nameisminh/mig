//! Current weather from Open-Meteo (free, no key). Location: the Windows location service
//! (Wi-Fi / GPS, street level) when it is on and desktop apps may use it, named with
//! OpenStreetMap's Nominatim; otherwise the public IP (ip-api.com, city level).

use std::sync::{Arc, Mutex};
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
            let loc = match device_position() {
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
                        *s.lock().unwrap() = Some(w);
                        true
                    }
                    None => false,
                },
                None => false,
            };
            n += 1;
            std::thread::sleep(Duration::from_secs(if ok { 30 * 60 } else { 3 * 60 }));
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
         &current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,sunrise,sunset\
         &timezone=auto&forecast_days=1"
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
    Some(Weather {
        temp: cur.get("temperature_2m")?.as_f64()? as f32,
        code: cur.get("weather_code")?.as_u64()? as u32,
        day: cur.get("is_day").and_then(|d| d.as_u64()).unwrap_or(1) == 1,
        hi: first("temperature_2m_max")? as f32,
        lo: first("temperature_2m_min")? as f32,
        city: city.to_string(),
        sun: minutes("sunrise").zip(minutes("sunset")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names() {
        assert_eq!(short_name("Phường Kiến An"), "Kiến An");
        assert_eq!(short_name("Thành phố Hải Phòng"), "Hải Phòng");
        assert_eq!(short_name("Hanoi"), "Hanoi");
    }
}
