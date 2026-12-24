//! Two love pages joined: a kiss clicked on one shows on the other, and both count from the same
//! day with the same list of days. The other one is a computer with mig, or a phone's browser.
//!
//! One computer makes an invitation, a link with a code in it: a phone opens it, another mig takes
//! it pasted. The one that made it holds a room on the relay (see relay.rs), the other comes in
//! there as a phone does; for a browser it also hands out the page (love_page.html). What goes
//! between them is sealed with a key only the two have (it comes from the code, which a browser
//! does not send: it stands after the #): the relay passes it on unread.
//!
//! What is said, as JSON: "hi" (who, and the state) when they meet, "state" after a change,
//! "do" (a kiss…) answered by "ok", "bye" when one leaves, "no" to a third one with the code.
//! (love_page.html speaks it too: change both.)

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use windows::Win32::Security::Cryptography::*;

use crate::events::{self, Event};
use crate::i18n::tr;
use crate::{love, reg, relay};

/// The field the other's code is typed in (Hit::WEdit).
pub const CODE: u8 = 89;

/// Who a browser says it is: any browser with the link is the same one. (The link opened in a chat
/// app first and in the phone's own browser later must not shut the second out.)
const PHONE: &str = "phone-web";

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// the other one did this (love::KISS…), with these words
    Got { what: u8, text: String },
    /// joined for the first time; gone; the code was used by another
    Joined,
    Left,
    Refused,
    /// the shared day or the days changed, or the other came or went
    Changed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// alone
    Off,
    /// a code was made, no one came yet
    Waiting,
    /// joined, but the other is not there now
    Away,
    Online,
}

pub fn status() -> Status {
    if code().is_none() {
        Status::Off
    } else if ONLINE.load(Ordering::Relaxed) {
        Status::Online
    } else if reg::get_string("LoveMate").is_some_and(|m| !m.is_empty()) {
        Status::Away
    } else {
        Status::Waiting
    }
}

/// The other one is a phone's browser.
pub fn on_phone() -> bool {
    reg::get_string("LoveMate").as_deref() == Some(PHONE)
}

/// What the other one is called here (always at the start of what is said).
pub fn mate() -> String {
    Some(love::text(love::NAME_B)).filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Your love", "Người ấy").into())
}

// ---------------------------------------------------------------- the code

/// The code kept here: 32 hex digits, everything else comes from it.
fn code() -> Option<String> {
    reg::get_string("LoveCode").filter(|c| c.len() == 32 && c.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The invitation, from the one who made it: "https://relay/r/<room>/#mig-1234abcd-…".
pub fn link() -> Option<String> {
    let c = code().filter(|_| reg::get_bool("LoveHost", false))?;
    Some(format!("{}/r/{}/#mig-{}-{}-{}-{}", relay::url()?, Keys::of(&c).room, &c[..8], &c[8..16], &c[16..24], &c[24..]))
}

/// The code in an invitation pasted here, maybe with words around it.
fn read_code(typed: &str) -> Option<String> {
    let low = typed.to_lowercase();
    // (the last one: the relay's own name may begin like that)
    let from = low.rfind("mig-").map_or(0, |i| i + 4);
    let hex: String = low[from..].chars().take_while(|c| c.is_ascii_hexdigit() || *c == '-').filter(|c| *c != '-').collect();
    (hex.len() == 32).then_some(hex)
}

struct Keys {
    room: String,
    /// proves to the relay that the room is ours
    owner: String,
    key: [u8; 32],
}

impl Keys {
    fn of(code: &str) -> Keys {
        let part = |name: &str| {
            let mut out = [0u8; 32];
            let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, format!("mig love {name} {code}").as_bytes(), &mut out) };
            out
        };
        Keys { room: hex(&part("room")[..12]), owner: hex(&part("owner")[..12]), key: part("key") }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn random<const N: usize>() -> Option<[u8; N]> {
    let mut b = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_ok().then_some(b)
}

/// AES-256-GCM over `data`, either way. What each side says is bound to that side, so nothing can
/// be sent back to the one who said it.
fn gcm(key: &[u8; 32], from_host: bool, nonce: &mut [u8], tag: &mut [u8], data: &[u8], seal: bool) -> Option<Vec<u8>> {
    let mut who = *if from_host { b"mig love 1 host " } else { b"mig love 1 guest" };
    let mut out = vec![0u8; data.len()];
    let mut n = 0u32;
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut k, None, key, 0).ok().ok()?;
        let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: 1,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: nonce.len() as u32,
            pbAuthData: who.as_mut_ptr(),
            cbAuthData: who.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: tag.len() as u32,
            ..Default::default()
        };
        let info = Some(&info as *const _ as *const _);
        let done = if seal {
            BCryptEncrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
        } else {
            BCryptDecrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0))
        };
        let _ = BCryptDestroyKey(k);
        done.is_ok().then_some(out)
    }
}

fn seal(key: &[u8; 32], from_host: bool, text: &str) -> Option<String> {
    let mut nonce = random::<12>()?;
    let mut tag = [0u8; 16];
    let body = gcm(key, from_host, &mut nonce, &mut tag, text.as_bytes(), true)?;
    Some(hex(&nonce) + &hex(&tag) + &hex(&body))
}

fn unseal(key: &[u8; 32], from_host: bool, sealed: &str) -> Option<String> {
    let mut all = unhex(sealed)?;
    if all.len() < 28 {
        return None;
    }
    let (nonce, rest) = all.split_at_mut(12);
    let (tag, body) = rest.split_at_mut(16);
    String::from_utf8(gcm(key, from_host, nonce, tag, body, false)?).ok()
}

// ---------------------------------------------------------------- joining and leaving

/// Make an invitation; the room waits from now on.
pub fn invite() -> Option<String> {
    let c = hex(&random::<16>()?);
    begin(&c, true);
    link()
}

/// Take the other's code.
pub fn join(typed: &str) -> Result<(), &'static str> {
    if typed.trim().is_empty() {
        return Ok(());
    }
    let c = read_code(typed).ok_or(tr("That is not an invitation from mig", "Đây không phải link mời của mig"))?;
    // (its own code typed back in: it stays the one who made it)
    if code().as_deref() != Some(c.as_str()) {
        begin(&c, false);
    }
    Ok(())
}

fn begin(code: &str, host: bool) {
    stop();
    forget();
    reg::set_string("LoveCode", code);
    reg::set_bool("LoveHost", host);
    if let Some(me) = random::<8>() {
        reg::set_string("LoveMe", &hex(&me));
    }
    start();
}

/// Alone again: the other is told if it is there. The days stay.
pub fn leave() {
    say(&json!({ "t": "bye" }));
    // (let it go out first)
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(600));
        if code().is_none() {
            stop();
        }
    });
    forget();
}

fn forget() {
    for k in ["LoveCode", "LoveMate", "LoveMateName", "LoveOut", "LoveSeen"] {
        reg::set_string(k, "");
    }
}

// ---------------------------------------------------------------- the connection

static RUN: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
static ONLINE: AtomicBool = AtomicBool::new(false);
/// To the other one, while it is there: the key, which side this is, the writer.
static LINE: Mutex<Option<([u8; 32], bool, Sender<String>)>> = Mutex::new(None);
/// Set to try the relay at once.
static WAKE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Keep in touch with the other computer, if there is one.
pub fn start() {
    let Some(code) = code() else { return };
    let mut run = RUN.lock().unwrap();
    if run.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *run = Some(stop.clone());
    let (keys, host) = (Keys::of(&code), reg::get_bool("LoveHost", false));
    std::thread::spawn(move || {
        let mut failures = 0;
        while !stop.load(Ordering::Relaxed) {
            let Some(base) = relay::url() else { break };
            let target = if host { format!("{base}/h/{}?s={}", keys.room, keys.owner) } else { format!("{base}/r/{}/love", keys.room) };
            if let Some(ws) = unsafe { relay::Ws::connect(&target) } {
                let opened = Instant::now();
                talk(Arc::new(ws), host, &keys.key, &stop);
                if opened.elapsed() >= Duration::from_secs(10) {
                    failures = 0;
                }
            }
            nap(pause(failures), &stop);
            failures += 1;
        }
    });
}

/// Seconds until the next try. (Each one wakes the relay: while the other computer is off for
/// the night, once in two minutes will do; a click on the page tries at once.)
fn pause(failures: u32) -> u64 {
    (2u64 << failures.min(6)).min(120)
}

fn nap(secs: u64, stop: &AtomicBool) {
    let (flag, bell) = &WAKE;
    let mut woken = flag.lock().unwrap();
    *woken = false;
    let end = Instant::now() + Duration::from_secs(secs);
    while !*woken && !stop.load(Ordering::Relaxed) {
        let Some(left) = end.checked_duration_since(Instant::now()) else { break };
        woken = bell.wait_timeout(woken, left).unwrap().0;
    }
}

/// Try the relay now instead of later (something is to be sent, the page was opened).
pub fn wake() {
    *WAKE.0.lock().unwrap() = true;
    WAKE.1.notify_all();
}

fn stop() {
    if let Some(r) = RUN.lock().unwrap().take() {
        r.store(true, Ordering::Relaxed);
    }
    *LINE.lock().unwrap() = None;
    ONLINE.store(false, Ordering::Relaxed);
    wake();
}

/// One connection, until it is over.
fn talk(ws: Arc<relay::Ws>, host: bool, key: &[u8; 32], stop: &Arc<AtomicBool>) {
    let alive = Arc::new(AtomicBool::new(true));
    let last = Arc::new(Mutex::new(Instant::now()));
    relay::watch(ws.clone(), alive.clone(), last.clone(), vec![stop.clone()], relay::STALE_AFTER);
    // the host's side: the relay's number of the connection the other one came in on
    let guest = Arc::new(AtomicU32::new(0));
    let (tx, rx) = channel::<String>();
    {
        let (ws, alive, guest) = (ws.clone(), alive.clone(), guest.clone());
        std::thread::spawn(move || {
            while alive.load(Ordering::Relaxed) {
                let sent = match rx.recv_timeout(relay::PING) {
                    Ok(t) if host => ws.send(&relay::frame(relay::WSMSG, guest.load(Ordering::Relaxed), t.as_bytes()), true),
                    Ok(t) => ws.send(t.as_bytes(), false),
                    Err(RecvTimeoutError::Timeout) => ws.send(b"ping", false),
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if !sent {
                    ws.close();
                    break;
                }
            }
        });
    }
    if !host {
        // (the one who came in speaks first)
        if let Some(s) = seal(key, host, &hello().to_string()) {
            let _ = tx.send(s);
        }
    }
    let mut met = false;
    while let Some(msg) = ws.recv() {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        *last.lock().unwrap() = Instant::now();
        let mut from = 0;
        let text = if host {
            match relay::unframe(&msg) {
                Some((relay::WSMSG, cid, body)) => {
                    from = cid;
                    body
                }
                Some((relay::CLOSE, cid, _)) if cid == guest.load(Ordering::Relaxed) => {
                    met = false;
                    gone();
                    continue;
                }
                // a browser at the room's address
                Some((relay::OPEN, cid, head)) => {
                    ws.send(&relay::frame(relay::DATA, cid, &answer(head)), true);
                    ws.send(&relay::frame(relay::CLOSE, cid, &[]), true);
                    continue;
                }
                _ => continue,
            }
        } else {
            &msg[..]
        };
        // (only who has the key is heard)
        let Some(v) = std::str::from_utf8(text).ok().and_then(|t| unseal(key, !host, t)).and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        if v["t"] == "hi" {
            let id = v["id"].as_str().unwrap_or_default();
            let known = reg::get_string("LoveMate").unwrap_or_default();
            if !(8..=32).contains(&id.len()) || !known.is_empty() && known != id {
                // a third one with the code
                if let (true, Some(s)) = (host, seal(key, host, r#"{"t":"no"}"#)) {
                    ws.send(&relay::frame(relay::WSMSG, from, s.as_bytes()), true);
                }
                continue;
            }
            guest.store(from, Ordering::Relaxed);
            merge(&v, known.is_empty(), host);
            reg::set_string("LoveMate", id);
            *LINE.lock().unwrap() = Some((*key, host, tx.clone()));
            ONLINE.store(true, Ordering::Relaxed);
            met = true;
            if host {
                say(&hello());
            }
            // what was sent while the other was away
            waiting().iter().for_each(|w| say(w));
            events::emit(Event::Love(if known.is_empty() { News::Joined } else { News::Changed }));
        } else if v["t"] == "no" && !met && !host {
            forget();
            stop.store(true, Ordering::Relaxed);
            *RUN.lock().unwrap() = None;
            events::emit(Event::Love(News::Refused));
            break;
        } else if met && from == guest.load(Ordering::Relaxed) {
            heard(&v, host, stop);
        }
    }
    alive.store(false, Ordering::Relaxed);
    ws.close();
    // (a newer connection may be in its place already)
    if !stop.load(Ordering::Relaxed) {
        gone();
    }
}

const PAGE: &str = include_str!("love_page.html");

/// The page for a phone's browser, as a whole HTTP answer. (Nothing of the two is in it: what it
/// shows comes sealed, once it has shown it knows the key.)
fn answer(head: &[u8]) -> Vec<u8> {
    let head = String::from_utf8_lossy(head);
    let mut first = head.split(' ');
    let known = matches!(first.next(), Some("GET" | "HEAD")) && first.next().is_some_and(|p| p.split('?').next() == Some("/"));
    let (status, body) = if known {
        let page = PAGE
            .replace("{{LANG}}", if crate::i18n::is_vi() { "vi" } else { "en" })
            .replace("{{SAY}}", &json!(love::sayings()).to_string().replace('<', "\\u003c"));
        ("200 OK", page)
    } else {
        ("404 Not Found", String::new())
    };
    let rules = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; connect-src 'self' ws: wss:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: {rules}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

/// The other is not there any more.
fn gone() {
    *LINE.lock().unwrap() = None;
    if ONLINE.swap(false, Ordering::Relaxed) {
        events::emit(Event::Love(News::Changed));
    }
}

fn heard(v: &Value, host: bool, stop: &Arc<AtomicBool>) {
    match v["t"].as_str().unwrap_or_default() {
        "state" => {
            merge(v, false, host);
            events::emit(Event::Love(News::Changed));
        }
        "do" => {
            let id = clean(&v["i"], 16);
            say(&json!({ "t": "ok", "i": id }));
            // (sent again because the answer was lost: once is enough)
            let seen = reg::get_string("LoveSeen").unwrap_or_default();
            if id.is_empty() || seen.split(' ').any(|s| s == id) {
                return;
            }
            let last: Vec<&str> = seen.split(' ').filter(|s| !s.is_empty()).collect();
            reg::set_string("LoveSeen", &format!("{} {id}", last[last.len().saturating_sub(63)..].join(" ")));
            if let Some(what) = v["w"].as_u64().filter(|w| *w <= love::IDEA as u64) {
                events::emit(Event::Love(News::Got { what: what as u8, text: clean(&v["x"], 200) }));
            }
        }
        "ok" => {
            let left: Vec<Value> = waiting().into_iter().filter(|w| w["i"] != v["i"]).collect();
            keep(&left);
        }
        "bye" => {
            forget();
            stop.store(true, Ordering::Relaxed);
            *RUN.lock().unwrap() = None;
            *LINE.lock().unwrap() = None;
            ONLINE.store(false, Ordering::Relaxed);
            events::emit(Event::Love(News::Left));
        }
        _ => {}
    }
}

/// Words from the other computer: as short as they should be, on one line.
fn clean(v: &Value, max: usize) -> String {
    v.as_str().unwrap_or_default().chars().map(|c| if c.is_control() { ' ' } else { c }).take(max).collect::<String>().trim().to_string()
}

fn say(v: &Value) {
    if let Some((key, host, tx)) = &*LINE.lock().unwrap() {
        if let Some(s) = seal(key, *host, &v.to_string()) {
            let _ = tx.send(s);
        }
    }
}

// ---------------------------------------------------------------- kisses on their way

const MAX_WAITING: usize = 50;

/// What the other has not answered yet.
fn waiting() -> Vec<Value> {
    reg::get_string("LoveOut").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn keep(all: &[Value]) {
    reg::set_string("LoveOut", &if all.is_empty() { String::new() } else { json!(all).to_string() });
}

/// A kiss, a hug, words: to the other now, or once it is there again.
pub fn send(what: u8, text: &str) {
    if status() == Status::Off || status() == Status::Waiting {
        return;
    }
    let Some(id) = random::<6>() else { return };
    let v = json!({ "t": "do", "i": hex(&id), "w": what, "x": text });
    let mut all = waiting();
    if all.len() >= MAX_WAITING {
        all.remove(0);
    }
    all.push(v.clone());
    keep(&all);
    say(&v);
    if status() == Status::Away {
        wake();
    }
}

// ---------------------------------------------------------------- the same day on both

fn state() -> Value {
    let mut v = json!({
        "t": "state",
        "name": love::text(love::NAME_A),
        "since": love::text(love::SINCE_LOVE),
        "one": love::from_one(),
        "days": reg::get_string("LoveDays").unwrap_or_default(),
        "at": edited(),
    });
    if on_phone() {
        // (a browser has no calendar of its own: the days that come, worked out here)
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        let next = love::all_coming((t.wYear, t.wMonth, t.wDay)).into_iter().filter(|d| d.0 == love::Kind::Love);
        v["next"] = next.take(12).map(|(_, (what, (y, m, d), _))| json!([what, format!("{y}-{m}-{d}")])).collect();
        v["you"] = love::text(love::NAME_B).into();
    }
    v
}

fn hello() -> Value {
    let mut v = state();
    v["t"] = "hi".into();
    v["id"] = reg::get_string("LoveMe").unwrap_or_default().into();
    v
}

/// How many times the shared day or the days were changed, on either computer. (Not the time:
/// two clocks are never the same.)
fn edited() -> u64 {
    reg::get_string("LoveEdited").and_then(|s| s.parse().ok()).unwrap_or(0)
}

/// Something on the page changed here: the other is told. `shared`: the day or the days.
pub fn changed(shared: bool) {
    if code().is_none() {
        return;
    }
    if shared {
        reg::set_string("LoveEdited", &edited().saturating_add(1).to_string());
    }
    say(&state());
}

/// Take what the other has where it is newer (both changed it while apart: what the one who made
/// the code has). `first`: they just joined, so nothing is lost: the day of the one who made the
/// code (if there is one), the days of both.
fn merge(v: &Value, first: bool, host: bool) {
    let name = clean(&v["name"], 24);
    let here = love::text(love::NAME_B);
    // (a pet name given here stays)
    if !name.is_empty() && (here.is_empty() || Some(here) == reg::get_string("LoveMateName")) {
        let _ = love::keep(love::NAME_B, &name);
    }
    reg::set_string("LoveMateName", &name);
    let (since, days) = (clean(&v["since"], 10), v["days"].as_str().unwrap_or_default());
    let at = v["at"].as_u64().unwrap_or(0);
    if first {
        let mine = love::text(love::SINCE_LOVE);
        if !since.is_empty() && (!host || mine.is_empty()) {
            let _ = love::keep(love::SINCE_LOVE, &since);
            reg::set_bool("LoveFromOne", v["one"].as_bool().unwrap_or(true));
        }
        let own = reg::get_string("LoveDays").unwrap_or_default();
        love::take_days(&if host { [&own, days] } else { [days, &own] }.join("\n"));
        reg::set_string("LoveEdited", &at.max(edited()).to_string());
    } else if at > edited() || at == edited() && !host {
        let _ = love::keep(love::SINCE_LOVE, &since);
        reg::set_bool("LoveFromOne", v["one"].as_bool().unwrap_or(true));
        love::take_days(days);
        reg::set_string("LoveEdited", &at.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_and_what_is_sealed_with_it() {
        let c = "00112233445566778899aabbccddeeff";
        for typed in ["mig-00112233-44556677-8899aabb-ccddeeff", " dán mã này nhé: MIG-00112233-44556677-8899AABB-CCDDEEFF ", c] {
            assert_eq!(read_code(typed).as_deref(), Some(c), "{typed}");
        }
        for bad in ["", "mig-", "mig-00112233", "hello", "mig-00112233-44556677-8899aabb-ccddeeff00", "https://mig-relay.example.dev/r/00112233445566778899aabb/"] {
            assert_eq!(read_code(bad), None, "{bad}");
        }
        let link = "https://mig-relay.example.dev/r/00112233445566778899aabb/#mig-00112233-44556677-8899aabb-ccddeeff nhé";
        assert_eq!(read_code(link).as_deref(), Some(c));
        let k = Keys::of(c);
        assert!(k.room.len() == 24 && k.owner.len() == 24 && k.room != k.owner && Keys::of("ff112233445566778899aabbccddeeff").key != k.key);
        let s = seal(&k.key, true, "hôn 💋").unwrap();
        assert_eq!(unseal(&k.key, true, &s).as_deref(), Some("hôn 💋"));
        assert_ne!(seal(&k.key, true, "hôn 💋").unwrap(), s, "never the same twice");
        // sent back to who said it, changed on the way, another key, cut short
        assert_eq!(unseal(&k.key, false, &s), None);
        let mut bent = s.clone().into_bytes();
        *bent.last_mut().unwrap() ^= 1;
        assert_eq!(unseal(&k.key, true, std::str::from_utf8(&bent).unwrap()), None);
        assert_eq!(unseal(&Keys::of("ff").key, true, &s), None);
        for cut in ["", "00", "zz", "ộ", &s[..40]] {
            assert_eq!(unseal(&k.key, true, cut), None);
        }
    }

    #[test]
    fn the_page_for_a_browser() {
        let get = |line: &str| String::from_utf8(answer(format!("{line} HTTP/1.1\r\nHost: relay\r\n\r\n").as_bytes())).unwrap();
        for line in ["GET /", "HEAD /", "GET /?fbclid=1"] {
            let all = get(line);
            let (head, body) = all.split_once("\r\n\r\n").unwrap();
            assert!(head.starts_with("HTTP/1.1 200 OK\r\n") && head.contains(&format!("Content-Length: {}\r\n", body.len())), "{head}");
            assert!(body.contains("const HEART=0") && !body.contains("{{"), "a place left empty");
        }
        for line in ["GET /love", "GET /favicon.ico", "POST /", "", "GET"] {
            assert!(get(line).starts_with("HTTP/1.1 404"), "{line}");
        }
        // the two sides must call things by the same numbers and names
        for same in [format!("KISS={},HUG={},MISS={},WORDS={},IDEA={}", love::KISS, love::HUG, love::MISS, love::WORDS, love::IDEA), format!("id:'{PHONE}'"), "'mig love key '".into(), "'mig love 1 host ':'mig love 1 guest'".into()] {
            assert!(PAGE.contains(&same), "{same}");
        }
    }

    #[test]
    fn tries_less_and_less_often() {
        assert_eq!([0, 1, 5, 6, 40].map(pause), [2, 4, 64, 120, 120]);
    }

    /// The relay of relay/src/index.js, as much of it as two migs need: a host's frames, a
    /// guest's plain messages.
    fn relay() -> u16 {
        use tungstenite::Message;
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        type Host = Arc<Mutex<Option<Sender<Message>>>>;
        type Guests = Arc<Mutex<std::collections::HashMap<u32, Sender<Message>>>>;
        let (host, guests): (Host, Guests) = Default::default();
        std::thread::spawn(move || {
            for (n, s) in listener.incoming().flatten().enumerate() {
                let (host, guests) = (host.clone(), guests.clone());
                std::thread::spawn(move || {
                    let mut path = String::new();
                    #[allow(clippy::result_large_err)]
                    let shake = |req: &tungstenite::handshake::server::Request, res| {
                        path = req.uri().path().to_string();
                        if path.starts_with("/r/") && host.lock().unwrap().is_none() {
                            let mut no = tungstenite::handshake::server::ErrorResponse::new(None);
                            *no.status_mut() = tungstenite::http::StatusCode::SERVICE_UNAVAILABLE;
                            return Err(no);
                        }
                        Ok(res)
                    };
                    let Ok(mut ws) = tungstenite::accept_hdr(s, shake) else { return };
                    let is_host = path.starts_with("/h/");
                    let cid = n as u32 + 1;
                    let (tx, rx) = channel();
                    if is_host { *host.lock().unwrap() = Some(tx) } else { guests.lock().unwrap().insert(cid, tx); }
                    ws.get_ref().set_read_timeout(Some(Duration::from_millis(20))).unwrap();
                    loop {
                        while let Ok(m) = rx.try_recv() {
                            if ws.send(m).is_err() { break }
                        }
                        let m = match ws.read() {
                            Ok(m) => m,
                            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => continue,
                            Err(_) => break,
                        };
                        match m {
                            Message::Text(t) if t.as_str() == "ping" => { let _ = ws.send(Message::text("pong")); }
                            Message::Binary(b) if is_host => {
                                let (kind, to, body) = relay::unframe(&b).unwrap();
                                assert!(kind == relay::WSMSG && to > 0);
                                if let Some(g) = guests.lock().unwrap().get(&to) { let _ = g.send(Message::text(String::from_utf8(body.to_vec()).unwrap())); }
                            }
                            Message::Text(t) => if let Some(h) = &*host.lock().unwrap() { let _ = h.send(Message::binary(relay::frame(relay::WSMSG, cid, t.as_bytes()))); },
                            _ => {}
                        }
                    }
                    if is_host {
                        *host.lock().unwrap() = None;
                    } else if let Some(h) = &*host.lock().unwrap() {
                        let _ = h.send(Message::binary(relay::frame(relay::CLOSE, cid, &[])));
                    }
                });
            }
        });
        port
    }

    /// Two migs, each a process of its own with its own settings, through a relay on this
    /// computer. (Run by itself: `two_computers`, which starts this one as the other computer.)
    #[test]
    #[ignore = "starts itself again as the second computer"]
    fn two_computers() {
        let dir = std::env::temp_dir().join(format!("mig-love-{}", std::process::id()));
        if std::env::var_os("LOVE_SECOND").is_some() {
            return second();
        }
        std::fs::create_dir(&dir).unwrap();
        // (LOVE_RELAY=https://…: a real one instead)
        let at = std::env::var("LOVE_RELAY").unwrap_or_else(|_| format!("http://127.0.0.1:{}", relay()));
        unsafe { std::env::set_var("ISLAND_SETTINGS", dir.join("one.ini")) };
        reg::set_string("RelayUrl", &at);
        for (k, v) in [("LoveA", "Minh"), ("LoveSince", "14/02/2023"), ("LoveDays", "Kiss\t20/03/2023")] {
            reg::set_string(k, v);
        }
        let news = events::init();
        let next = || loop {
            match news.recv_timeout(Duration::from_secs(15)).expect("no news") {
                Event::Love(News::Changed) => {}
                Event::Love(n) => return n,
                _ => {}
            }
        };
        let code = invite().unwrap();
        assert_eq!(status(), Status::Waiting);
        let start = |name: &str| std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "together::tests::two_computers", "--nocapture"])
            .env("LOVE_SECOND", &code).env("LOVE_RELAY", &at).env("ISLAND_SETTINGS", dir.join(name)).spawn().unwrap();
        let mut other = start("two.ini");
        assert_eq!(next(), News::Joined);
        assert_eq!((status(), mate().as_str()), (Status::Online, "Lan"));
        // the days of both, this one's first
        assert_eq!(reg::get_string("LoveDays").unwrap(), "Kiss\t20/03/2023\nLan\t12/05");
        send(love::KISS, "");
        // the other answers a kiss with words
        assert_eq!(next(), News::Got { what: love::WORDS, text: "Nhớ bạn".into() });
        // it goes away; a hug waits for it, a change too
        let from = Instant::now();
        while status() == Status::Online && from.elapsed() < Duration::from_secs(10) { std::thread::sleep(Duration::from_millis(50)); }
        assert_eq!(status(), Status::Away);
        send(love::HUG, "");
        assert_eq!(waiting().len(), 1);
        love::keep(love::SINCE_LOVE, "15/2/2023").unwrap();
        changed(true);
        assert_eq!(next(), News::Got { what: love::HUG, text: "15/02/2023".into() });
        assert!(waiting().is_empty());
        // a third one with the code is turned away, and nothing changes here
        let mut third = start("three.ini");
        assert!(third.wait().unwrap().success());
        assert_eq!((status(), mate().as_str()), (Status::Online, "Lan"));
        leave();
        assert!(other.wait().unwrap().success());
        assert_eq!((status(), waiting().len(), love::text(love::SINCE_LOVE).as_str()), (Status::Off, 0, "15/02/2023"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn second() {
        reg::set_string("RelayUrl", &std::env::var("LOVE_RELAY").unwrap());
        let third = std::env::var("ISLAND_SETTINGS").unwrap().ends_with("three.ini");
        for (k, v) in [("LoveA", "Lan"), ("LoveSince", "01/01/2020"), ("LoveDays", "Lan\t12/05\nKISS\t01/01/2001")] {
            reg::set_string(k, v);
        }
        let news = events::init();
        let next = || loop {
            match news.recv_timeout(Duration::from_secs(15)).expect("no news") {
                Event::Love(News::Changed) => {}
                Event::Love(n) => return n,
                _ => {}
            }
        };
        join(&std::env::var("LOVE_SECOND").unwrap()).unwrap();
        if third {
            assert_eq!(next(), News::Refused);
            assert_eq!((status(), love::text(love::SINCE_LOVE).as_str()), (Status::Off, "01/01/2020"));
            return;
        }
        assert_eq!(next(), News::Joined);
        assert_eq!((mate().as_str(), love::text(love::SINCE_LOVE).as_str()), ("Minh", "14/02/2023"));
        assert_eq!(reg::get_string("LoveDays").unwrap(), "Kiss\t20/03/2023\nLan\t12/05");
        assert_eq!(next(), News::Got { what: love::KISS, text: String::new() });
        send(love::WORDS, "Nhớ\nbạn");
        std::thread::sleep(Duration::from_millis(500));
        stop();
        // (changed on both while apart: the first computer's stays)
        love::save(love::SINCE_LOVE, "16/02/2023").unwrap();
        assert_eq!(love::text(love::SINCE_LOVE), "16/02/2023");
        std::thread::sleep(Duration::from_millis(2500));
        start();
        assert_eq!(next(), News::Got { what: love::HUG, text: String::new() });
        send(love::HUG, &love::text(love::SINCE_LOVE));
        assert_eq!(next(), News::Left);
        assert_eq!((status(), love::text(love::SINCE_LOVE).as_str()), (Status::Off, "15/02/2023"));
    }
}
