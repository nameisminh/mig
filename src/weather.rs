//! Current weather from Open-Meteo (free, no key). Location comes from the public IP
//! (ip-api.com, city level), so no location permission is needed.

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
}

pub type Shared = Arc<Mutex<Option<Weather>>>;

pub fn spawn() -> Shared {
    let shared: Shared = Arc::new(Mutex::new(None));
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut loc: Option<(f64, f64, String)> = None;
        let mut n = 0u32;
        loop {
            if loc.is_none() || n % 12 == 0 {
                loc = locate().or(loc);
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

fn locate() -> Option<(f64, f64, String)> {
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
         &current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min\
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
    Some(Weather {
        temp: cur.get("temperature_2m")?.as_f64()? as f32,
        code: cur.get("weather_code")?.as_u64()? as u32,
        day: cur.get("is_day").and_then(|d| d.as_u64()).unwrap_or(1) == 1,
        hi: first("temperature_2m_max")? as f32,
        lo: first("temperature_2m_min")? as f32,
        city: city.to_string(),
    })
}
