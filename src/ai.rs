//! Widget page 3: what the AI coding tools have used, read from the files they keep on this
//! computer (nothing is sent anywhere, no sign-in), and the ping (to the modem, a public server
//! or an address typed in), with a warning when it stays high.
//!
//! - Claude Code writes every reply to `~/.claude/projects/**/*.jsonl` with its token counts.
//!   The files are read only from where the last read stopped, so a big history costs one pass
//!   and then a few new lines; only the last 8 days are kept (two numbers per reply).
//! - Codex writes `~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl`; its last `token_count` event
//!   carries the plan's limits (the 5-hour and weekly windows, in %).
//!
//! Its own thread runs only while the page shows or an item is pinned (`want`).

use std::collections::HashMap;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Claude Code's use: the 5-hour window it is in (its limits reset 5 h after the window's first
/// message), today, and the last 7 days.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Claude {
    /// Claude Code's history was found on this computer
    pub found: bool,
    /// tokens in the current 5-hour window, and when it ends (unix seconds; None: no window open)
    pub block: u64,
    pub block_end: Option<i64>,
    pub block_start: i64,
    /// tokens and replies today
    pub today: u64,
    pub replies: u32,
    /// tokens a day, the oldest first, today last
    pub days: [u64; 7],
}

/// One of Codex's limit windows: how much is used (%) and when it resets (unix seconds).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Window {
    pub used: f32,
    pub resets: i64,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Codex {
    pub found: bool,
    /// the 5-hour window and the weekly one
    pub five: Option<Window>,
    pub week: Option<Window>,
}

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Usage {
    pub claude: Claude,
    pub codex: Codex,
    /// round trip to the chosen target in ms (None: no answer)
    pub ping: Option<u32>,
    /// what it pings ("Modem 192.168.1.1", "1.1.1.1")
    pub ping_to: String,
    /// the last few pings, oldest first (0: lost)
    pub ping_hist: Vec<u32>,
}

static USAGE: Mutex<Option<Usage>> = Mutex::new(None);
static WANTED: AtomicU64 = AtomicU64::new(0);
/// when the AI use was last wanted (the ping alone is lighter: no history to read)
static WANTED_USE: AtomicU64 = AtomicU64::new(0);
static STARTED: AtomicBool = AtomicBool::new(false);
static START: Mutex<Option<Instant>> = Mutex::new(None);

fn now_ms() -> u64 {
    START.lock().unwrap().get_or_insert_with(Instant::now).elapsed().as_millis() as u64
}

/// Something shows the ping (and with `full` the AI use too): keep reading (for the next few
/// seconds).
pub fn want(full: bool) {
    let now = now_ms().max(1);
    WANTED.store(now, Ordering::Relaxed);
    if full {
        WANTED_USE.store(now, Ordering::Relaxed);
    }
    if !STARTED.swap(true, Ordering::Relaxed) {
        std::thread::Builder::new().name("ai-usage".into()).spawn(worker).ok();
    }
}

/// The latest reading (None before the first one).
pub fn usage() -> Option<Usage> {
    USAGE.lock().unwrap().clone()
}

pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// The local time zone's offset from UTC, in seconds.
pub fn local_offset() -> i64 {
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let secs = |t: windows::Win32::Foundation::SYSTEMTIME| {
        crate::widgets::days_from_civil(t.wYear as i32, t.wMonth as u32, t.wDay as u32) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60
    };
    // whole quarter hours (the two reads may straddle a minute)
    ((secs(l) - secs(u)) as f64 / 900.0).round() as i64 * 900
}

// ---------------------------------------------------------------- ping settings

/// Where the ping goes: the modem / router (is the Wi-Fi or the cable the problem?), a public
/// server (is the internet slow?), or an address typed in (a game server).
pub const PING_TARGETS: [&str; 4] = ["Modem", "1.1.1.1", "8.8.8.8", "custom"];
/// Warn when the ping stays at or above this many ms (0: never).
pub const PING_ALERTS: [u32; 4] = [0, 100, 150, 200];

/// The chosen target (index into PING_TARGETS) and the typed address.
pub fn ping_target() -> (usize, String) {
    let t = crate::reg::get_string("PingTarget").and_then(|s| s.parse().ok()).unwrap_or(1usize).min(PING_TARGETS.len() - 1);
    (t, crate::reg::get_string("PingHost").unwrap_or_default())
}

pub fn ping_alert() -> u32 {
    crate::reg::get_string("PingAlert").and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// The address to ping and what to call it ("Modem 192.168.1.1"); None when it can't be found
/// (no network, a name that doesn't resolve).
fn resolve((t, host): &(usize, String)) -> Option<(u32, String)> {
    use std::net::{Ipv4Addr, ToSocketAddrs};
    let ip: Ipv4Addr = match t {
        0 => gateway()?,
        1 => Ipv4Addr::new(1, 1, 1, 1),
        2 => Ipv4Addr::new(8, 8, 8, 8),
        _ => {
            let h = host.trim();
            match h.parse::<Ipv4Addr>() {
                Ok(ip) => ip,
                Err(_) if !h.is_empty() => (h, 0).to_socket_addrs().ok()?.find_map(|a| match a.ip() {
                    std::net::IpAddr::V4(v) => Some(v),
                    _ => None,
                })?,
                Err(_) => return None,
            }
        }
    };
    let label = match t {
        0 => format!("Modem {ip}"),
        3 if host.trim().parse::<Ipv4Addr>().is_err() => host.trim().to_string(),
        _ => ip.to_string(),
    };
    Some((u32::from_ne_bytes(ip.octets()), label))
}

/// The router this computer goes out through.
fn gateway() -> Option<std::net::Ipv4Addr> {
    use windows::Win32::NetworkManagement::IpHelper::{GetBestRoute, MIB_IPFORWARDROW};
    let mut row = MIB_IPFORWARDROW::default();
    let dest = u32::from_ne_bytes([8, 8, 8, 8]);
    if unsafe { GetBestRoute(dest, Some(0), &mut row) } != 0 {
        return None;
    }
    let hop = row.dwForwardNextHop.to_ne_bytes();
    (hop != [0, 0, 0, 0]).then(|| std::net::Ipv4Addr::from(hop))
}

fn worker() {
    let mut claude = ClaudeLog::default();
    let mut last_scan: Option<Instant> = None;
    let mut out = Usage::default();
    let mut icmp = Icmp::open();
    // the target: the setting it was worked out for, the address, and when (redone every minute)
    let mut target: Option<((usize, String), Option<(u32, String)>, Instant)> = None;
    // the alert: high pings in a row, and whether it has warned (until the ping is good again)
    let (mut high, mut good, mut warned) = (0u32, 0u32, false);
    loop {
        if now_ms().saturating_sub(WANTED.load(Ordering::Relaxed)) > 4000 {
            // nobody looks: just wait (the history read so far is kept: a few KB)
            out.ping_hist.clear();
            (high, good, warned) = (0, 0, false);
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        let full = now_ms().saturating_sub(WANTED_USE.load(Ordering::Relaxed)) <= 4000;
        if full && last_scan.is_none_or(|t| t.elapsed() > Duration::from_secs(20)) {
            claude.scan();
            out.claude = claude.summary(unix_now(), local_offset());
            out.codex = codex();
            last_scan = Some(Instant::now());
        }
        let want = ping_target();
        if target.as_ref().is_none_or(|(k, _, at)| *k != want || at.elapsed() > Duration::from_secs(60)) {
            let r = resolve(&want);
            target = Some((want, r, Instant::now()));
        }
        let dest = target.as_ref().and_then(|t| t.1.clone());
        out.ping_to = dest.as_ref().map(|d| d.1.clone()).unwrap_or_default();
        out.ping = match (&icmp, &dest) {
            (Some(i), Some((addr, _))) => i.ping(*addr),
            _ => None,
        };
        // 0 marks a lost one: an answer under 1 ms (the modem) counts as 1
        out.ping_hist.push(out.ping.map_or(0, |ms| ms.max(1)));
        if out.ping_hist.len() > 20 {
            out.ping_hist.remove(0);
        }
        // a ping high (or lost) three times in a row (~6 s): warn once, until it is good again
        let limit = ping_alert();
        if limit > 0 && dest.is_some() {
            if out.ping.is_none_or(|ms| ms >= limit) {
                high += 1;
                good = 0;
            } else {
                good += 1;
                high = 0;
            }
            if high >= 3 && !warned {
                warned = true;
                crate::events::emit(crate::events::Event::PingHigh(out.ping.unwrap_or(0)));
            }
            if good >= 5 {
                warned = false;
            }
        }
        *USAGE.lock().unwrap() = Some(out.clone());
        crate::events::emit(crate::events::Event::Redraw);
        std::thread::sleep(Duration::from_millis(2000));
        if icmp.is_none() {
            icmp = Icmp::open();
        }
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

/// "2026-12-04T16:12:10.899Z" → unix seconds.
pub fn parse_ts(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[10] != b'T' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let days = crate::widgets::days_from_civil(n(0..4)? as i32, n(5..7)? as u32, n(8..10)? as u32);
    Some(days * 86400 + n(11..13)? * 3600 + n(14..16)? * 60 + n(17..19)?)
}

// ---------------------------------------------------------------- Claude Code

const KEEP: i64 = 8 * 86400;
const BLOCK: i64 = 5 * 3600;

#[derive(Default)]
struct ClaudeLog {
    /// how far each file has been read
    read: HashMap<PathBuf, u64>,
    /// one entry a reply (a reply is written several times as it streams: counted once, by its
    /// id's hash): when, and its tokens
    replies: HashMap<u64, (i64, u64)>,
    found: bool,
}

impl ClaudeLog {
    fn scan(&mut self) {
        let Some(root) = home().map(|h| h.join(".claude").join("projects")) else { return };
        self.found = root.is_dir();
        if !self.found {
            return;
        }
        let since = SystemTime::now() - Duration::from_secs(KEEP as u64);
        let mut files = Vec::new();
        walk(&root, 4, &mut |p, modified| {
            if p.extension().is_some_and(|e| e == "jsonl") && modified >= since {
                files.push(p.to_path_buf());
            }
        });
        let mut line = Vec::with_capacity(64 * 1024);
        for f in &files {
            let at = self.read.get(f).copied().unwrap_or(0);
            let Ok(mut file) = std::fs::File::open(f) else { continue };
            let len = file.metadata().map_or(0, |m| m.len());
            let at = if len < at { 0 } else { at }; // the file was rewritten
            if len == at || file.seek(SeekFrom::Start(at)).is_err() {
                self.read.insert(f.clone(), at);
                continue;
            }
            let mut r = std::io::BufReader::with_capacity(256 * 1024, file);
            let mut pos = at;
            loop {
                line.clear();
                let Ok(n) = r.read_until(b'\n', &mut line) else { break };
                if n == 0 || line.last() != Some(&b'\n') {
                    break; // the end, or a line still being written: read it next time
                }
                pos += n as u64;
                self.line(&line);
                if line.capacity() > 4 << 20 {
                    line = Vec::with_capacity(64 * 1024); // let a huge line's buffer go
                }
            }
            self.read.insert(f.clone(), pos);
        }
        // forget files gone or too old, and replies older than KEEP
        let keep: std::collections::HashSet<&PathBuf> = files.iter().collect();
        self.read.retain(|p, _| keep.contains(p));
        let old = unix_now() - KEEP;
        self.replies.retain(|_, (t, _)| *t >= old);
    }

    /// One line of a history file: a reply with its token counts?
    fn line(&mut self, line: &[u8]) {
        let has = |pat: &[u8]| line.windows(pat.len()).any(|w| w == pat);
        if !has(b"\"usage\"") || !has(b"\"assistant\"") {
            return;
        }
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(line) else { return };
        let Some(ts) = v.get("timestamp").and_then(|t| t.as_str()).and_then(parse_ts) else { return };
        let m = &v["message"];
        let u = &m["usage"];
        let n = |k: &str| u.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
        // what the reply cost: its input (new and newly cached) and its output; reading the
        // cache back is left out (it repeats the whole conversation on every turn)
        let tokens = n("input_tokens") + n("cache_creation_input_tokens") + n("output_tokens");
        if tokens == 0 {
            return;
        }
        let id = m.get("id").and_then(|x| x.as_str()).or_else(|| v.get("requestId").and_then(|x| x.as_str())).unwrap_or("");
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            if id.is_empty() { (ts, tokens).hash(&mut h) } else { id.hash(&mut h) }
            h.finish()
        };
        self.replies.entry(key).or_insert((ts, tokens));
    }

    fn summary(&self, now: i64, offset: i64) -> Claude {
        let mut c = Claude { found: self.found, ..Default::default() };
        let mut list: Vec<(i64, u64)> = self.replies.values().copied().collect();
        list.sort_unstable();
        let today = (now + offset).div_euclid(86400);
        for &(t, n) in &list {
            let day = (t + offset).div_euclid(86400);
            if let Some(i) = (today - day).try_into().ok().filter(|i: &usize| *i < 7) {
                c.days[6 - i] += n;
            }
            if day == today {
                c.today += n;
                c.replies += 1;
            }
        }
        // the 5-hour windows: one starts at the hour of the first message after the last one ended
        let (mut start, mut sum) = (None::<i64>, 0u64);
        for &(t, n) in list.iter().filter(|(t, _)| *t > now - 2 * BLOCK) {
            if start.is_none_or(|s| t >= s + BLOCK) {
                start = Some(t - t.rem_euclid(3600));
                sum = 0;
            }
            sum += n;
        }
        if let Some(s) = start.filter(|s| now < s + BLOCK) {
            c.block = sum;
            c.block_start = s;
            c.block_end = Some(s + BLOCK);
        }
        c
    }
}

/// Every file under `dir`, `depth` levels down at most, with when it last changed.
fn walk(dir: &Path, depth: u32, f: &mut dyn FnMut(&Path, SystemTime)) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        let p = e.path();
        if md.is_dir() {
            if depth > 0 {
                walk(&p, depth - 1, f);
            }
        } else {
            f(&p, md.modified().unwrap_or(UNIX_EPOCH));
        }
    }
}

// ---------------------------------------------------------------- Codex

fn codex() -> Codex {
    let root = std::env::var_os("CODEX_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".codex")));
    let Some(root) = root else { return Codex::default() };
    let sessions = root.join("sessions");
    let mut c = Codex { found: root.is_dir(), ..Default::default() };
    // the newest session: newest year → month → day folder, newest file in it
    let newest = |d: &Path, dirs: bool| -> Option<PathBuf> {
        let mut v: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(d)
            .ok()?
            .flatten()
            .filter_map(|e| {
                let md = e.metadata().ok()?;
                (md.is_dir() == dirs).then(|| (md.modified().unwrap_or(UNIX_EPOCH), e.path()))
            })
            .collect();
        if dirs {
            v.sort_by(|a, b| a.1.cmp(&b.1)); // folders by name (2026 / 12 / 08)
        } else {
            v.sort_by(|a, b| a.0.cmp(&b.0));
        }
        v.pop().map(|x| x.1)
    };
    let Some(file) = newest(&sessions, true).and_then(|y| newest(&y, true)).and_then(|m| newest(&m, true)).and_then(|d| newest(&d, false)) else {
        return c;
    };
    // the end of the file holds the latest event
    let Ok(mut f) = std::fs::File::open(&file) else { return c };
    let len = f.metadata().map_or(0, |m| m.len());
    let from = len.saturating_sub(512 * 1024);
    if f.seek(SeekFrom::Start(from)).is_err() {
        return c;
    }
    let mut buf = Vec::new();
    if f.take(512 * 1024).read_to_end(&mut buf).is_err() {
        return c;
    }
    let text = String::from_utf8_lossy(&buf);
    let Some(line) = text.lines().rev().find(|l| l.contains("\"rate_limits\"")) else { return c };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { return c };
    let at = v.get("timestamp").and_then(|t| t.as_str()).and_then(parse_ts).unwrap_or_else(unix_now);
    let limits = v.get("payload").and_then(|p| p.get("rate_limits")).or_else(|| v.get("rate_limits"));
    let Some(limits) = limits else { return c };
    let window = |w: &serde_json::Value| -> Option<Window> {
        let used = w.get("used_percent")?.as_f64()? as f32;
        let resets = w
            .get("resets_at")
            .and_then(|x| x.as_i64())
            .or_else(|| w.get("resets_in_seconds").and_then(|x| x.as_i64()).map(|s| at + s))
            .unwrap_or(0);
        // the window has rolled over since: nothing used yet
        let used = if resets > 0 && resets <= unix_now() { 0.0 } else { used };
        Some(Window { used, resets })
    };
    c.five = limits.get("primary").and_then(window);
    c.week = limits.get("secondary").and_then(window);
    c
}

// ---------------------------------------------------------------- ping

struct Icmp(windows::Win32::Foundation::HANDLE);

impl Icmp {
    fn open() -> Option<Icmp> {
        use windows::Win32::NetworkManagement::IpHelper::IcmpCreateFile;
        unsafe { IcmpCreateFile() }.ok().map(Icmp)
    }

    /// One echo to `dest` (an IPv4 address as Windows takes it; the packet carries 8 bytes of nothing).
    fn ping(&self, dest: u32) -> Option<u32> {
        use windows::Win32::NetworkManagement::IpHelper::{ICMP_ECHO_REPLY, IcmpSendEcho};
        let data = [0u8; 8];
        let mut reply = [0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + 8 + 8];
        let n = unsafe {
            IcmpSendEcho(self.0, dest, data.as_ptr() as _, data.len() as u16, None, reply.as_mut_ptr() as _, reply.len() as u32, 1000)
        };
        if n == 0 {
            return None;
        }
        let r = unsafe { &*(reply.as_ptr() as *const ICMP_ECHO_REPLY) };
        (r.Status == 0).then_some(r.RoundTripTime)
    }
}

impl Drop for Icmp {
    fn drop(&mut self) {
        let _ = unsafe { windows::Win32::NetworkManagement::IpHelper::IcmpCloseHandle(self.0) };
    }
}

// ---------------------------------------------------------------- text

/// 1234567 → "1.2M", 45200 → "45K".
pub fn tokens_text(n: u64) -> String {
    match n {
        n if n >= 1_000_000_000 => format!("{:.1}B", n as f64 / 1e9),
        n if n >= 10_000_000 => format!("{:.0}M", n as f64 / 1e6),
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.0}K", n as f64 / 1e3),
        n => n.to_string(),
    }
}

/// Seconds until something: "2:05" (h:mm) or "3 days".
pub fn until_text(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 86400 {
        format!("{} {}", (s + 43200) / 86400, crate::i18n::tr("d", "ngày"))
    } else {
        format!("{}:{:02}", s / 3600, s / 60 % 60)
    }
}

/// A unix time as the local "hh:mm".
pub fn clock_text(t: i64, offset: i64) -> String {
    let s = (t + offset).rem_euclid(86400);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_claude_lines() {
        let mut log = ClaudeLog::default();
        let line = br#"{"type":"assistant","timestamp":"2026-12-08T10:15:00.000Z","message":{"id":"msg_1","role":"assistant","usage":{"input_tokens":10,"cache_creation_input_tokens":1000,"cache_read_input_tokens":50000,"output_tokens":200}}}"#;
        log.line(line);
        log.line(line); // the same reply written again while streaming
        let line2 = br#"{"type":"assistant","timestamp":"2026-12-08T12:30:00.000Z","message":{"id":"msg_2","role":"assistant","usage":{"input_tokens":5,"output_tokens":95}}}"#;
        log.line(line2);
        assert_eq!(log.replies.len(), 2);
        let now = parse_ts("2026-12-08T13:00:00Z").unwrap();
        let s = log.summary(now, 7 * 3600);
        assert_eq!(s.today, 1310);
        assert_eq!(s.replies, 2);
        assert_eq!(s.block, 1310);
        assert_eq!(s.block_start, parse_ts("2026-12-08T10:00:00Z").unwrap());
        assert_eq!(s.days[6], 1310);
        // a later message after the window ended opens a new one
        let s = log.summary(parse_ts("2026-12-08T16:00:00Z").unwrap(), 0);
        assert_eq!(s.block, 0);
        assert_eq!(tokens_text(1_234_567), "1.2M");
    }
}
