//! Time-synced lyrics from LRCLIB (free, no key); for a song it lacks, from NetEase Music, then QQ
//! Music. LRCLIB gets the track title / artist / length, the other two its title and artist.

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
                    // (none found: maybe only offline just then, so the next play asks again)
                    if !l.0.is_empty() {
                        cache.insert(req.key.clone(), l.clone());
                    }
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
    let l = lrclib(req).or_else(|| {
        let (title, artist) = names(req);
        netease(&title, &artist, req.duration).or_else(|| qq(&title, &artist))
    });
    l.filter(|l| !l.0.is_empty())
}

/// The song and who sings it, without what a video's title adds.
fn names(req: &Request) -> (String, String) {
    let clean = clean_title(&req.title);
    match clean.split_once(" - ") {
        Some((a, t)) => (t.trim().to_string(), a.trim().to_string()),
        None => (clean, crate::discord::artist(&req.artist)),
    }
}

/// Is what a search found this song? Its name and one of its singers, letters and digits only
/// (another song's words would be worse than none).
fn same_song((title, artist): (&str, &str), found: &str, singers: &[&str]) -> bool {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let like = |a: &str, b: &str| {
        let (a, b) = (plain(a), plain(b));
        !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
    };
    plain(title) == plain(&clean_title(found)) && singers.iter().any(|s| like(artist, s))
}

/// Lyrics worth showing: more than "no lyrics yet", without who wrote and mixed the song.
fn worded(text: &str) -> Option<Parsed> {
    let text: String = text
        .lines()
        .filter(|l| {
            let words = l.rsplit(']').next().unwrap_or_default().trim_start();
            !["作词", "作詞", "作曲", "编曲", "編曲", "制作", "混音", "Lyrics by", "Composed by", "Produced by", "Written by"].iter().any(|c| words.starts_with(c))
        })
        .flat_map(|l| [l, "\n"])
        .collect();
    Some(parse_lrc(&text)).filter(|l| l.0.iter().filter(|x| !x.1.is_empty()).count() >= 4)
}

fn json(url: &str) -> Option<serde_json::Value> {
    net::get(url).filter(|r| r.0 == 200).and_then(|r| serde_json::from_str(&r.1).ok())
}

fn netease(title: &str, artist: &str, duration: f64) -> Option<Parsed> {
    let q = net::enc(&format!("{title} {artist}"));
    let v = json(&format!("https://music.163.com/api/search/get?s={q}&type=1&offset=0&limit=5"))?;
    let song = v["result"]["songs"].as_array()?.iter().find(|s| {
        let singers: Vec<&str> = s["artists"].as_array().into_iter().flatten().filter_map(|a| a["name"].as_str()).collect();
        let long = s["duration"].as_f64().unwrap_or(0.0) / 1000.0;
        same_song((title, artist), s["name"].as_str().unwrap_or_default(), &singers) && (duration <= 0.0 || (long - duration).abs() <= 6.0)
    })?;
    let v = json(&format!("https://music.163.com/api/song/lyric?tv=-1&kv=-1&lv=-1&os=pc&id={}", song["id"].as_u64()?))?;
    worded(v["lrc"]["lyric"].as_str()?)
}

fn qq(title: &str, artist: &str) -> Option<Parsed> {
    const HOST: &str = "https://c.y.qq.com";
    let q = net::enc(&format!("{title} {artist}"));
    let v = json(&format!("{HOST}/splcloud/fcgi-bin/smartbox_new.fcg?inCharset=utf-8&outCharset=utf-8&key={q}"))?;
    let song = v["data"]["song"]["itemlist"].as_array()?.iter().find(|s| same_song((title, artist), s["name"].as_str().unwrap_or_default(), &[s["singer"].as_str().unwrap_or_default()]))?;
    let v = json(&format!("{HOST}/lyric/fcgi-bin/fcg_query_lyric_new.fcg?g_tk=5381&format=json&inCharset=utf-8&outCharset=utf-8&songmid={}", net::enc(song["mid"].as_str()?)))?;
    let text = crate::workbench::base64(v["lyric"].as_str()?, true)?;
    worded(&text.replace("&apos;", "'").replace("&#39;", "'").replace("&quot;", "\"").replace("&amp;", "&"))
}

fn lrclib(req: &Request) -> Option<Parsed> {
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
    // "[offset:+250]": the whole song's words come that many ms sooner
    let sooner = s.lines().find_map(|l| l.trim().strip_prefix("[offset:")?.strip_suffix(']')?.trim().parse::<f64>().ok()).unwrap_or(0.0) / 1000.0;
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
            out.push(((t - sooner).max(0.0), text.clone(), words.iter().map(|w| (w.0 - sooner, w.1)).collect()));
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
    fn the_offset_a_file_brings() {
        let (lines, words) = super::parse_lrc("[ti:x]\n[offset:+500]\n[00:00.20]a\n[00:02.00]<00:02.00>b <00:03.00>c");
        assert_eq!((lines[0].0, lines[1].0, words[1][1].0), (0.0, 1.5, 2.5));
        assert_eq!(super::parse_lrc("[offset:-500]\n[00:01.00]a").0[0].0, 1.5);
        assert_eq!(super::parse_lrc("[offset:]\n[00:01.00]a").0[0].0, 1.0);
    }

    #[test]
    fn only_the_same_song_will_do() {
        let is = |found, singers: &[&str]| super::same_song(("Lạc Trôi", "Sơn Tùng M-TP"), found, singers);
        assert!(is("Lạc trôi", &["Someone", "Sơn Tùng M-TP"]) && is("LẠC TRÔI (Official)", &["Sơn Tùng"]));
        assert!(!is("Lạc Trôi", &["Someone"]) && !is("Lạc Trôi Remix", &["Sơn Tùng M-TP"]) && !is("Lạc Trôi", &[""]) && !is("", &["Sơn Tùng M-TP"]));
        let req = |title: &str| super::Request { key: String::new(), title: title.into(), artist: "GREY D - Topic".into(), duration: 0.0 };
        assert_eq!(super::names(&req("Song (Official MV)")), ("Song".into(), "GREY D".into()));
        assert_eq!(super::names(&req("Singer - Song | MV")), ("Song".into(), "Singer".into()));
        // a placeholder is no lyrics; the credits go
        assert!(super::worded("[00:00.00]暂无歌词").is_none());
        let l = super::worded("[00:00.00] 作词 : X\n[00:01.00]a\n[00:02.00]b\n[00:03.00]c\n[00:04.00]d").unwrap();
        assert_eq!((l.0.len(), l.0[0].1.as_str()), (4, "a"));
    }

    /// Asks NetEase and QQ Music for real (a well-known song's name).
    #[test]
    #[ignore = "goes to the network"]
    fn the_other_sources_answer() {
        for (title, artist) in [("Yesterday", "The Beatles"), ("Lạc Trôi", "Sơn Tùng M-TP"), ("Someone Like You", "Adele"), ("晴天", "周杰伦")] {
            let n = |l: Option<super::Parsed>| l.map(|l| l.0.len());
            println!("{title}: NetEase {:?}, QQ {:?} lines", n(super::netease(title, artist, 0.0)), n(super::qq(title, artist)));
        }
    }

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
