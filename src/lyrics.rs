//! Time-synced lyrics from LRCLIB (free, no key). Only the track title / artist / length are sent.

use std::collections::HashMap;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use crate::net;

pub struct Lyrics {
    pub key: String,
    pub lines: Vec<(f64, String)>, // (start seconds, text), sorted; empty = none found
    /// per line: when each word starts and how far into the line it is (0..1 of its characters),
    /// from word-timed ("enhanced") LRC; empty when the line has only its start time
    pub words: Vec<Vec<(f64, f32)>>,
}

pub type Shared = Arc<Mutex<Option<Lyrics>>>;

/// The lines and their word times (see `Lyrics`).
type Parsed = (Vec<(f64, String)>, Vec<Vec<(f64, f32)>>);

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
        let mut cache: HashMap<String, Parsed> = HashMap::new();
        while let Ok(mut req) = rx.recv() {
            while let Ok(newer) = rx.try_recv() {
                req = newer; // only the latest track matters
            }
            let (lines, words) = match cache.get(&req.key) {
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
            *s.lock().unwrap() = Some(Lyrics { key: req.key, lines, words });
        }
    });
    (shared, tx)
}

/// Current line index for a playback position.
pub fn line_at(lines: &[(f64, String)], pos: f64) -> Option<usize> {
    let i = lines.partition_point(|(t, _)| *t <= pos + 0.25);
    i.checked_sub(1)
}

fn fetch(req: &Request) -> Option<Parsed> {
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

fn synced(v: &serde_json::Value) -> Option<Parsed> {
    let text = v.get("syncedLyrics")?.as_str()?;
    let lines = parse_lrc(text);
    if lines.0.is_empty() { None } else { Some(lines) }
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

fn parse_lrc(s: &str) -> Parsed {
    let stamp = |tag: &str| -> Option<f64> {
        let (m, sec) = tag.split_once(':')?;
        Some(m.trim().parse::<f64>().ok()? * 60.0 + sec.trim().parse::<f64>().ok()?)
    };
    let mut out: Vec<(f64, String, Vec<(f64, f32)>)> = Vec::new();
    for line in s.lines() {
        let mut rest = line.trim();
        let mut stamps = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            if let Some(t) = stamp(&r[..end]) {
                stamps.push(t);
            }
            rest = r[end + 1..].trim_start();
        }
        // word times: "<00:12.34>word <00:12.80>next" (enhanced LRC)
        let mut text = String::new();
        let mut marks: Vec<(f64, usize)> = Vec::new();
        let mut r = rest;
        while let Some(open) = r.find('<') {
            let Some(close) = r[open..].find('>').map(|c| open + c) else { break };
            match stamp(&r[open + 1..close]) {
                Some(t) => {
                    text.push_str(&r[..open]);
                    marks.push((t, text.chars().count()));
                }
                None => text.push_str(&r[..=close]),
            }
            r = &r[close + 1..];
        }
        text.push_str(r);
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let total = text.chars().count().max(1) as f32;
        // offsets were counted before the spaces were squeezed: close enough for a sweep
        let words: Vec<(f64, f32)> = if marks.len() >= 2 { marks.iter().map(|(t, n)| (*t, (*n as f32 / total).min(1.0))).collect() } else { Vec::new() };
        for t in stamps {
            out.push((t, text.clone(), words.clone()));
        }
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    let words = out.iter().map(|l| l.2.clone()).collect();
    (out.into_iter().map(|l| (l.0, l.1)).collect(), words)
}

/// Karaoke from word times: how much of the line is sung at `pos` (None: no word times).
pub fn sung_words(words: &[(f64, f32)], pos: f64) -> Option<f32> {
    let first = words.first()?;
    if pos <= first.0 {
        return Some(0.0);
    }
    let i = words.partition_point(|w| w.0 <= pos) - 1;
    let (t0, k0) = words[i];
    let (t1, k1) = words.get(i + 1).copied().unwrap_or((t0 + 0.6, 1.0));
    let f = ((pos - t0) / (t1 - t0).max(0.05)).clamp(0.0, 1.0) as f32;
    Some(k0 + (k1 - k0) * f)
}

#[cfg(test)]
mod lrc_tests {
    #[test]
    fn word_times() {
        let (lines, words) = super::parse_lrc("[00:01.00]<00:01.00>ab <00:02.00>cd<00:03.00>\n[00:04.00]plain line");
        assert_eq!(lines[0], (1.0, "ab cd".to_string()));
        assert_eq!(words[0].len(), 3);
        assert!(words[1].is_empty());
        assert_eq!(super::sung_words(&words[0], 0.5), Some(0.0));
        assert!((super::sung_words(&words[0], 2.0).unwrap() - 0.6).abs() < 0.01);
        assert_eq!(super::sung_words(&words[0], 3.5), Some(1.0));
    }
}
