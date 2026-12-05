//! Time-synced lyrics from LRCLIB (free, no key). Only the track title / artist / length are sent.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use crate::net;

pub struct Lyrics {
    pub key: String,
    pub lines: Vec<(f64, String)>, // (start seconds, text), sorted; empty = none found
}

pub type Shared = Arc<Mutex<Option<Lyrics>>>;

pub struct Request {
    pub key: String,
    pub title: String,
    pub artist: String,
    pub duration: f64,
}

pub fn spawn() -> (Shared, Sender<Request>) {
    let shared: Shared = Arc::new(Mutex::new(None));
    let (tx, rx) = channel::<Request>();
    let s = shared.clone();
    std::thread::spawn(move || {
        let mut cache: HashMap<String, Vec<(f64, String)>> = HashMap::new();
        while let Ok(mut req) = rx.recv() {
            while let Ok(newer) = rx.try_recv() {
                req = newer; // only the latest track matters
            }
            let lines = match cache.get(&req.key) {
                Some(l) => l.clone(),
                None => {
                    let l = fetch(&req).unwrap_or_default();
                    if cache.len() > 200 {
                        cache.clear();
                    }
                    cache.insert(req.key.clone(), l.clone());
                    l
                }
            };
            *s.lock().unwrap() = Some(Lyrics { key: req.key, lines });
        }
    });
    (shared, tx)
}

/// Current line index for a playback position.
pub fn line_at(lines: &[(f64, String)], pos: f64) -> Option<usize> {
    let i = lines.partition_point(|(t, _)| *t <= pos + 0.25);
    i.checked_sub(1)
}

fn fetch(req: &Request) -> Option<Vec<(f64, String)>> {
    let mut tries: Vec<(String, String)> = vec![(req.title.clone(), req.artist.clone())];
    let clean = clean_title(&req.title);
    if clean != req.title {
        tries.push((clean.clone(), req.artist.clone()));
    }
    // YouTube style "Artist - Song"
    if let Some((a, t)) = clean.split_once(" - ") {
        tries.push((t.trim().to_string(), a.trim().to_string()));
    }
    for (title, artist) in &tries {
        let mut url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            net::enc(title),
            net::enc(artist)
        );
        if req.duration > 0.0 {
            url.push_str(&format!("&duration={}", req.duration.round() as u64));
        }
        if let Some((200, body)) = net::get(&url) {
            if let Some(l) = synced(&serde_json::from_str(&body).ok()?) {
                return Some(l);
            }
        }
    }
    // loose search as a last resort
    let q = format!("{} {}", tries.last().map(|t| t.0.as_str()).unwrap_or(""), tries.last().map(|t| t.1.as_str()).unwrap_or(""));
    let (status, body) = net::get(&format!("https://lrclib.net/api/search?q={}", net::enc(q.trim())))?;
    if status != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    for item in v.as_array()? {
        let dur = item.get("duration").and_then(|d| d.as_f64()).unwrap_or(0.0);
        if req.duration > 0.0 && dur > 0.0 && (dur - req.duration).abs() > 6.0 {
            continue;
        }
        if let Some(l) = synced(item) {
            return Some(l);
        }
    }
    None
}

fn synced(v: &serde_json::Value) -> Option<Vec<(f64, String)>> {
    let text = v.get("syncedLyrics")?.as_str()?;
    let lines = parse_lrc(text);
    if lines.is_empty() { None } else { Some(lines) }
}

/// Drop "(Official Video)", "[Lyrics]", "| ..." and similar decorations.
fn clean_title(t: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for ch in t.chars() {
        match ch {
            '(' | '[' | '【' => depth += 1,
            ')' | ']' | '】' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    let out = out.split('|').next().unwrap_or("").to_string();
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn parse_lrc(s: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    for line in s.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            if let Some((m, sec)) = tag.split_once(':') {
                if let (Ok(m), Ok(sec)) = (m.parse::<f64>(), sec.parse::<f64>()) {
                    stamps.push(m * 60.0 + sec);
                }
            }
            rest = r[end + 1..].trim_start();
        }
        for t in stamps {
            out.push((t, rest.to_string()));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
