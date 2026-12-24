//! Phone remote: a tiny web server on the local network. Scan the QR code in the island,
//! and the phone gets a touchpad, a keyboard box, media keys and the shelf files to download.
//! The phone can also send files up: they land in Downloads\mig and on the shelf.
//! Off by default. The phone must present a random key; it is kept in the settings so the
//! mig phone app stays paired, and "New code" replaces it (cutting off every phone).
//!
//! Borrowed from LocalSend: the app finds the computer again on its own when its Wi-Fi address
//! changes (a UDP "mig?" to a multicast group and the broadcast address, answered with the
//! port), and files from the phone wait for a yes on the island first (`/ask`, then `/up` with
//! the token it gave). The other way, the island can push a shelf file to the open phone page.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use crate::{input, shelf};

pub struct Info {
    /// What the QR code holds: the relay address when that is on, else the Wi-Fi one.
    #[allow(dead_code)]
    pub url: String,
    /// "192.168.1.5:8765"
    pub lan: String,
    pub qr: Vec<bool>,
    pub qr_size: usize,
    ip: std::net::IpAddr,
    port: u16,
    stop: Arc<AtomicBool>,
}

static SERVER: Mutex<Option<Arc<Info>>> = Mutex::new(None);
static CLIENTS: AtomicUsize = AtomicUsize::new(0);
static PHONE_POWER: Mutex<Vec<(usize, u8)>> = Mutex::new(Vec::new());
static NEXT_PHONE: AtomicUsize = AtomicUsize::new(0);

mod sessions;
pub use sessions::{devices,disconnect,history,ring};
pub fn clear_clip(){
    let mut c=CLIP.lock().unwrap();
    c.0+=1;
    c.1.clear();
}
pub fn battery() -> Option<u8> {
    PHONE_POWER.lock().unwrap().last().map(|p| p.1)
}
static TRANSFERS: AtomicUsize = AtomicUsize::new(0);
struct Transfer;
impl Drop for Transfer {
    fn drop(&mut self) { TRANSFERS.fetch_sub(1, Ordering::Relaxed); }
}
pub fn transferring() -> bool { TRANSFERS.load(Ordering::Relaxed) > 0 }
/// The key the phone must present (read by every request, so a new one applies at once).
static KEY: Mutex<String> = Mutex::new(String::new());
/// Bumped by new_key(): open WebSocket connections see it and drop.
static GEN: AtomicUsize = AtomicUsize::new(0);

/// Discovery: the app sends "mig?" here (and to the broadcast address); the answer is "mig!<port>".
pub const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 77, 73);
pub const DISCOVERY_PORT: u16 = 8765;

/// Ask before taking files from the phone: 0 no, 1 yes, 2 not read yet.
static ASK: AtomicU8 = AtomicU8::new(2);
/// Offers waiting for a yes / no on the island.
static OFFERS: Mutex<Vec<(u32, Sender<bool>)>> = Mutex::new(Vec::new());
/// Phone notifications that can be answered: the phone's request waits here for the reply typed
/// on the island (like /ask), at most this long.
static REPLIES: Mutex<Vec<(u32, Sender<String>)>> = Mutex::new(Vec::new());
// under the relay's own 90 s limit for one request, so a late reply still gets through
const REPLY_SECS: u64 = 75;

/// Send the reply typed on the island back to the phone (false: it stopped waiting).
pub fn reply(id: u32, text: String) -> bool {
    let tx = REPLIES.lock().unwrap().iter().find(|r| r.0 == id).map(|r| r.1.clone());
    tx.is_some_and(|tx| tx.send(text).is_ok())
}
static OFFER_ID: AtomicU32 = AtomicU32::new(0);
/// Accepted offers: (token, files still allowed, until).
static GRANTS: Mutex<Vec<(String, usize, Instant)>> = Mutex::new(Vec::new());
/// How long the island waits for an answer.
pub const OFFER_SECS: u64 = 60;

/// Shelf files pushed to the phone: (number, shelf id). Open pages pick up the new ones.
static PUSHES: Mutex<Vec<(usize, u32)>> = Mutex::new(Vec::new());
static PUSH_SEQ: AtomicUsize = AtomicUsize::new(0);

pub fn ask_first() -> bool {
    match ASK.load(Ordering::Relaxed) {
        2 => {
            let on = crate::reg::get_bool("RemoteAsk", true);
            ASK.store(on as u8, Ordering::Relaxed);
            on
        }
        v => v == 1,
    }
}

pub fn set_ask_first(on: bool) {
    ASK.store(on as u8, Ordering::Relaxed);
    crate::reg::set_bool("RemoteAsk", on);
}

/// The island's answer to an offer.
pub fn answer(id: u32, yes: bool) {
    let mut offers = OFFERS.lock().unwrap();
    if let Some(i) = offers.iter().position(|o| o.0 == id) {
        let _ = offers.remove(i).1.send(yes);
    }
}

/// /ask: may the phone send `count` files? Waits for the island when ask_first() is on.
fn offer(name: String, count: usize, size: u64) -> Option<String> {
    if ask_first() {
        let (tx, rx) = channel();
        let id = OFFER_ID.fetch_add(1, Ordering::Relaxed) + 1;
        OFFERS.lock().unwrap().push((id, tx));
        crate::events::emit(crate::events::Event::Offer { id, name, count, size });
        let yes = rx.recv_timeout(Duration::from_secs(OFFER_SECS)).unwrap_or(false);
        OFFERS.lock().unwrap().retain(|o| o.0 != id);
        if !yes {
            crate::events::emit(crate::events::Event::OfferClosed(id));
            return None;
        }
    }
    let t = token();
    let mut grants = GRANTS.lock().unwrap();
    grants.retain(|g| g.2 > Instant::now());
    grants.push((t.clone(), count.max(1), Instant::now() + GRANT));
    Some(t)
}

/// One file of an accepted offer (no token needed while asking is off).
fn use_grant(t: Option<&str>) -> bool {
    if !ask_first() {
        return true;
    }
    let Some(t) = t else { return false };
    let mut grants = GRANTS.lock().unwrap();
    grants.retain(|g| g.2 > Instant::now() && g.1 > 0);
    match grants.iter_mut().find(|g| g.0 == t) {
        Some(g) => {
            g.1 -= 1;
            g.2 = Instant::now() + GRANT;
            true
        }
        None => false,
    }
}

/// A yes lasts this long after the last piece that came under it: many files over a slow line
/// take longer than any fixed time from the yes itself.
const GRANT: Duration = Duration::from_secs(30 * 60);

fn renew_grant(t: Option<&str>) {
    if let Some(g) = GRANTS.lock().unwrap().iter_mut().find(|g| Some(g.0.as_str()) == t) {
        g.2 = Instant::now() + GRANT;
    }
}

/// Send a shelf file to the phones that have mig open. False when none is connected.
pub fn push(id: u32) -> bool {
    if clients() == 0 {
        return false;
    }
    let n = PUSH_SEQ.fetch_add(1, Ordering::Relaxed) + 1;
    let mut p = PUSHES.lock().unwrap();
    p.push((n, id));
    let len = p.len();
    if len > 20 {
        p.drain(..len - 20);
    }
    true
}

pub fn info() -> Option<Arc<Info>> {
    SERVER.lock().unwrap().clone()
}

pub fn clients() -> usize {
    CLIENTS.load(Ordering::Relaxed)
}

/// Turn the remote off (and keep it off at the next start).
pub fn stop() {
    crate::relay::stop();
    if let Some(i) = SERVER.lock().unwrap().take() {
        i.stop.store(true, Ordering::Relaxed);
    }
    GEN.fetch_add(1, Ordering::Relaxed);
    KEY.lock().unwrap().clear();
    sessions::close_all();
    clear_clip();
    crate::reg::set_bool("RemoteOn", false);
}

/// The saved key, or a new one saved for next time.
fn saved_key() -> String {
    match crate::reg::get_string("RemoteKey") {
        Some(k) if k.len() == 24 && k.bytes().all(|b| b.is_ascii_hexdigit()) => k,
        _ => {
            let k = token();
            crate::reg::set_string("RemoteKey", &k);
            k
        }
    }
}

/// Replace the key: phones paired with the old one (app or browser) are cut off and
/// have to scan the new QR code.
pub fn new_key() {
    let k = token();
    crate::reg::set_string("RemoteKey", &k);
    *KEY.lock().unwrap() = k.clone();
    GEN.fetch_add(1, Ordering::Relaxed);
    sessions::close_all();
    refresh();
}

/// Build the QR code again (a new key, the relay turned on or off).
pub fn refresh() {
    let mut server = SERVER.lock().unwrap();
    if let Some(old) = server.clone() {
        *server = Some(make_info(old.ip, old.port, old.stop.clone()));
        crate::relay::start(old.port, old.stop.clone());
    }
}

fn make_info(ip: std::net::IpAddr, port: u16, stop: Arc<AtomicBool>) -> Arc<Info> {
    let key = KEY.lock().unwrap().clone();
    let lan = format!("{ip}:{port}");
    let url = crate::relay::phone_url(&key, &lan).unwrap_or_else(|| format!("http://{lan}/?k={key}"));
    let (qr, qr_size) = qr(&url);
    Arc::new(Info { url, lan, qr, qr_size, ip, port, stop })
}

/// At launch: turn the remote back on if it was on when mig last ran. The network may not
/// be up yet (right after sign-in, or a weak one that comes and goes), so keep trying: every
/// 2 s for the first minute, then every 15 s, for as long as the remote is meant to be on.
pub fn resume() {
    if !crate::reg::get_bool("RemoteOn", false) {
        return;
    }
    std::thread::spawn(|| {
        for i in 0u32.. {
            if !crate::reg::get_bool("RemoteOn", false) {
                return;
            }
            if start() {
                crate::events::emit(crate::events::Event::Redraw);
                return;
            }
            std::thread::sleep(Duration::from_secs(if i < 30 { 2 } else { 15 }));
        }
    });
}

pub fn start() -> bool {
    if info().is_some() {
        return true;
    }
    // no Wi-Fi address (a weak or odd network): run the server anyway, so the phone can get
    // in over the internet (the relay), and the switch for that shows
    let ip = lan_ip().unwrap_or(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST));
    let Some((listener, port)) = (8765..8785).find_map(|p| TcpListener::bind(("0.0.0.0", p)).ok().map(|l| (l, p))) else {
        return false;
    };
    let key = saved_key();
    *KEY.lock().unwrap() = key.clone();
    crate::events::log(&format!("remote: on at {ip}:{port}"));
    let stop = Arc::new(AtomicBool::new(false));
    *SERVER.lock().unwrap() = Some(make_info(ip, port, stop.clone()));
    crate::relay::start(port, stop.clone());
    crate::reg::set_bool("RemoteOn", true);
    {
        let stop = stop.clone();
        std::thread::spawn(move || discovery(ip, port, &stop));
    }
    let _ = listener.set_nonblocking(true);
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((s, _)) => {
                    let Ok(guard)=sessions::track(&s) else {continue};
                    if stop.load(Ordering::Relaxed){break}
                    std::thread::spawn(move || {
                        let _guard=guard;
                        let _ = s.set_nonblocking(false);
                        let key = KEY.lock().unwrap().clone();
                        handle(s, &key);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(120)),
            }
        }
    });
    true
}

/// Answer the app's "mig?" with "mig!<port>", so it finds this computer after the Wi-Fi gave it
/// a new address. Says nothing else: the app still needs the key to use the remote.
fn discovery(ip: std::net::IpAddr, port: u16, stop: &AtomicBool) {
    // a remote turned off and on again: the old thread lets go of the port within a second
    let sock = (0..10).find_map(|_| {
        UdpSocket::bind(("0.0.0.0", DISCOVERY_PORT)).ok().or_else(|| {
            std::thread::sleep(Duration::from_millis(300));
            None
        })
    });
    let Some(sock) = sock else {
        crate::events::log("remote: discovery port busy");
        return;
    };
    if let std::net::IpAddr::V4(v4) = ip {
        let _ = sock.join_multicast_v4(&GROUP, &v4);
    }
    let _ = sock.set_read_timeout(Some(Duration::from_secs(1)));
    let mut buf = [0u8; 64];
    let mut last=Instant::now();
    let mut current=ip;
    while !stop.load(Ordering::Relaxed) {
        if last.elapsed()>=Duration::from_secs(5) {
            last=Instant::now();
            let next=lan_ip().unwrap_or_else(||std::net::Ipv4Addr::LOCALHOST.into());
            if current!=next {
                if let std::net::IpAddr::V4(addr)=current {let _=sock.leave_multicast_v4(&GROUP,&addr);}
                if let std::net::IpAddr::V4(addr)=next {let _=sock.join_multicast_v4(&GROUP,&addr);}
                current=next;
                let mut server=SERVER.lock().unwrap();
                if let Some(old)=server.clone().filter(|s|std::ptr::eq(s.stop.as_ref(),stop)){
                    *server=Some(make_info(next,port,old.stop.clone()));
                    crate::events::emit(crate::events::Event::Redraw);
                }
            }
        }
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            if buf[..n].starts_with(b"mig?") {
                let _ = sock.send_to(format!("mig!{port}").as_bytes(), from);
            }
        }
    }
}

/// Local network address (no packet is sent: connect() on UDP only picks the route). Tries the
/// usual home ranges and the internet, so a network with no route to one of them (a phone
/// hotspot, a 10.x office, a flaky link) still finds its address.
fn lan_ip() -> Option<std::net::IpAddr> {
    ["192.168.0.1:9", "10.0.0.1:9", "172.16.0.1:9", "8.8.8.8:9", "1.1.1.1:9"].iter().find_map(|t| {
        let s = UdpSocket::bind("0.0.0.0:0").ok()?;
        s.connect(t).ok()?;
        let ip = s.local_addr().ok()?.ip();
        (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
    })
}

pub(crate) fn token() -> String {
    let mut b = [0u8; 12];
    unsafe {
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn qr(text: &str) -> (Vec<bool>, usize) {
    use qrcodegen::{QrCode, QrCodeEcc};
    match QrCode::encode_text(text, QrCodeEcc::Medium) {
        Ok(q) => {
            let n = q.size() as usize;
            let mut v = Vec::with_capacity(n * n);
            for y in 0..n as i32 {
                for x in 0..n as i32 {
                    v.push(q.get_module(x, y));
                }
            }
            (v, n)
        }
        Err(_) => (Vec::new(), 0),
    }
}

/// A raw query value: query(target, "k").
fn query<'a>(target: &'a str, name: &str) -> Option<&'a str> {
    let q = target.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.split_once('=').filter(|(k, _)| *k == name).map(|(_, v)| v))
}

/// A request target for `path` carrying the current key (relayed WebSockets are checked here).
pub fn accepts(target: &str, path: &str) -> bool {
    let key = KEY.lock().unwrap().clone();
    target.split('?').next() == Some(path) && !key.is_empty() && query(target, "k") == Some(key.as_str())
}

/// One open phone page, on the Wi-Fi (tungstenite) or through the relay.
pub trait Link {
    fn send(&mut self, text: &str) -> bool;
    /// The next message: Some(Some(text)), Some(None) when nothing came in about half a second,
    /// None once the phone is gone.
    fn recv(&mut self) -> Option<Option<String>>;
}

struct Lan(tungstenite::WebSocket<TcpStream>);

impl Link for Lan {
    fn send(&mut self, text: &str) -> bool {
        self.0.send(tungstenite::Message::text(text)).is_ok()
    }

    fn recv(&mut self) -> Option<Option<String>> {
        match self.0.read() {
            Ok(tungstenite::Message::Text(t)) => Some(Some(t.as_str().to_string())),
            Ok(tungstenite::Message::Close(_)) => None,
            Ok(_) => Some(None),
            Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                Some(None)
            }
            Err(_) => None,
        }
    }
}


/// What the computer plays, for the phone's music tab: (change number, JSON message).
static NOW: Mutex<(usize, String)> = Mutex::new((0, String::new()));

/// The song (title, artist, playing, the player, how many players are open) now; only a change
/// goes out to the phones.
pub fn now_playing(m: Option<(&str, &str, bool, &str, u8)>) {
    let msg = match m {
        Some((t, a, p, so, n)) => serde_json::json!({"t": "np", "ti": t, "ar": a, "pl": p, "so": so, "n": n}).to_string(),
        None => r#"{"t":"np"}"#.to_string(),
    };
    let mut n = NOW.lock().unwrap();
    if n.1 != msg {
        n.0 += 1;
        n.1 = msg;
    }
}
/// The computer's clipboard for the phone page: (change number, text).
static CLIP: Mutex<(usize, String)> = Mutex::new((0, String::new()));

/// The computer's clipboard changed (text only; never what apps mark private, see clip.rs).
/// Phones that asked for it get it on their page, ready to copy.
pub fn clip_changed(text: &str) {
    if crate::extras::private() || text.trim().is_empty() {
        return;
    }
    let mut c = CLIP.lock().unwrap();
    c.0 += 1;
    c.1 = text.chars().take(100_000).collect();
}

/// The life of one phone page: its commands in, the island's files and clipboard out.
pub fn session(link: &mut dyn Link) {
    let phone = NEXT_PHONE.fetch_add(1, Ordering::Relaxed);
    CLIENTS.fetch_add(1, Ordering::Relaxed);
    crate::events::emit(crate::events::Event::Phone(true));
    let generation = GEN.load(Ordering::Relaxed);
    let mut pushed = PUSH_SEQ.load(Ordering::Relaxed);
    // the page asks for the clipboard ({"t":"clipsub"}); usize::MAX: not asked
    let mut clip_seen = usize::MAX;
    let mut now_seen = 0usize;
    let mut ring_seen = sessions::join(phone);
    while info().is_some() && GEN.load(Ordering::Relaxed) == generation {
        if !sessions::poll(phone,&mut ring_seen,link){break}
        // files the island sent this way since the last look
        let now = PUSH_SEQ.load(Ordering::Relaxed);
        if now != pushed {
            let ids: Vec<u32> = PUSHES.lock().unwrap().iter().filter(|p| p.0 > pushed).map(|p| p.1).collect();
            pushed = now;
            for item in ids.into_iter().filter_map(shelf::get) {
                let msg = serde_json::json!({"t": "file", "id": item.id, "name": item.name, "size": item.size});
                link.send(&msg.to_string());
            }
        }
        {
            let n = NOW.lock().unwrap();
            if n.0 != now_seen {
                now_seen = n.0;
                let msg = n.1.clone();
                drop(n);
                link.send(&msg);
            }
        }
        if clip_seen != usize::MAX && !crate::extras::private() {
            let c = CLIP.lock().unwrap();
            if c.0 != clip_seen {
                clip_seen = c.0;
                let msg = serde_json::json!({"t": "clip", "s": c.1}).to_string();
                drop(c);
                link.send(&msg);
            }
        }
        let received=link.recv();
        if generation!=GEN.load(Ordering::Relaxed) || !sessions::poll(phone,&mut ring_seen,link){break}
        match received {
            None => break,
            Some(None) => {}
            // keepalive from the page (on the relay the worker answers it itself)
            Some(Some(t)) if t == "ping" => {
                link.send("pong");
            }
            // the page's ping meter: back the same way, so it counts the whole line to here
            Some(Some(t)) if t.starts_with("{\"t\":\"ping\"") => {
                link.send(&t.replacen("\"ping\"", "\"pong\"", 1));
            }
            Some(Some(t)) if t.starts_with("{\"t\":\"device\"") => sessions::identify(phone,&t),
            Some(Some(t)) if t.starts_with("{\"t\":\"battery\"") => {
                if let Some(level) = serde_json::from_str::<serde_json::Value>(&t).ok()
                    .and_then(|v| v["level"].as_u64()).filter(|n| *n <= 100) {
                    let mut phones = PHONE_POWER.lock().unwrap();
                    phones.retain(|p| p.0 != phone);
                    phones.push((phone, level as u8));
                    crate::events::emit(crate::events::Event::Redraw);
                }
            }
            Some(Some(t)) if t.starts_with("{\"t\":\"clipsub\"") => {
                // 0 never matches a change number, so the current clipboard goes out at once
                clip_seen = if t.contains("false") { usize::MAX } else { 0 };
            }
            Some(Some(t)) => command(&t),
        }
    }
    PHONE_POWER.lock().unwrap().retain(|p| p.0 != phone);
    sessions::leave(phone);
    CLIENTS.fetch_sub(1, Ordering::Relaxed);
    crate::events::emit(crate::events::Event::Phone(false));
}

fn handle(mut s: TcpStream, key: &str) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    // Peek the request line to route; the WebSocket handshake reads the request itself.
    let mut peek = [0u8; 1024];
    let n = s.peek(&mut peek).unwrap_or(0);
    let head = String::from_utf8_lossy(&peek[..n]).into_owned();
    let target = head.split_whitespace().nth(1).unwrap_or("/").to_string();
    let path = target.split('?').next().unwrap_or("/");
    if key.is_empty() || query(&target, "k") != Some(key) {
        // take the request off the line first: closing with it unread resets the connection,
        // and the answer can be lost on the way (the relay saw half of it)
        let _ = s.read(&mut peek[..n]);
        return respond(&mut s, "403 Forbidden", "text/plain", b"forbidden", None);
    }
    if path == "/ws" {
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        let Ok(ws) = tungstenite::accept(s) else { return };
        let mut link = Lan(ws);
        session(&mut link);
        let _ = link.0.close(None);
        let _ = link.0.flush();
        return;
    }
    let _transfer = (path == "/ask" || path == "/up" || path.starts_with("/f/")).then(|| {
        TRANSFERS.fetch_add(1, Ordering::Relaxed);
        Transfer
    });
    // plain HTTP: drain the headers first
    let mut r = BufReader::new(match s.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    let mut line = String::new();
    let mut len: Option<u64> = None;
    let mut range: Option<String> = None;
    loop {
        line.clear();
        if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok();
            } else if k.trim().eq_ignore_ascii_case("range") {
                range = Some(v.trim().to_string());
            }
        }
    }
    if path == "/ping" {
        respond(&mut s, "200 OK", "text/plain", b"mig", None);
    } else if path == "/state" {
        // the app's home screen: this computer's name, its volume and what plays
        let a = crate::audio::state();
        let np: serde_json::Value = serde_json::from_str(&NOW.lock().unwrap().1).unwrap_or_default();
        let body = serde_json::json!({
            "name": std::env::var("COMPUTERNAME").unwrap_or_default(),
            "vol": (a.level * 100.0).round() as u32,
            "mute": a.muted,
            "np": np,
        });
        respond(&mut s, "200 OK", "application/json", body.to_string().as_bytes(), None);
    } else if path == "/do" && head.starts_with("POST ") {
        // a button of that screen (POST only: nothing that merely opens a link can press one)
        if act(query(&target, "a").unwrap_or(""), query(&target, "v")) {
            respond(&mut s, "200 OK", "application/json", b"{\"ok\":true}", None);
        } else {
            respond(&mut s, "400 Bad Request", "text/plain", b"unknown", None);
        }
    } else if path == "/shot" {
        // the computer's screen, a picture a request: on the Wi-Fi only (relayed requests come from
        // this computer itself), never over the internet
        if crate::extras::private() || s.peer_addr().map_or(true, |a| a.ip().is_loopback()) {
            respond(&mut s, "403 Forbidden", "text/plain", b"wifi only", None);
        } else {
            let max = query(&target, "w").and_then(|w| w.parse::<u32>().ok()).unwrap_or(1280).clamp(320, 1920);
            match screen_shot(max) {
                Some(b) => respond(&mut s, "200 OK", "image/webp", &b, None),
                None => respond(&mut s, "500 Internal Server Error", "text/plain", b"no picture", None),
            }
        }
    } else if path == "/ask" {
        // ?n=<first file>&c=<count>&s=<total bytes>: the island asks, the phone waits
        let name = query(&target, "n").map(dec).unwrap_or_default();
        let count = query(&target, "c").and_then(|c| c.parse().ok()).unwrap_or(1usize);
        let size = query(&target, "s").and_then(|c| c.parse().ok()).unwrap_or(0u64);
        match offer(name, count, size) {
            Some(t) => respond(&mut s, "200 OK", "application/json", format!("{{\"t\":\"{t}\"}}").as_bytes(), None),
            None => respond(&mut s, "409 Conflict", "text/plain", b"declined", None),
        }
    } else if path == "/text" && head.starts_with("POST ") {
        // text or a link shared from the phone: onto the clipboard
        let mut body = Vec::new();
        let n = len.unwrap_or(0).min(256 * 1024);
        let _ = (&mut r).take(n).read_to_end(&mut body);
        let text = String::from_utf8_lossy(&body).trim().to_string();
        if text.is_empty() {
            respond(&mut s, "400 Bad Request", "text/plain", b"empty", None);
        } else {
            crate::events::emit(crate::events::Event::PhoneText(text));
            respond(&mut s, "200 OK", "application/json", b"{\"ok\":true}", None);
        }
    } else if path == "/notif" && head.starts_with("POST ") {
        // a notification on the phone ({"app","ti","tx","re"}): shown on the island; with "re"
        // (it has a reply box) the request waits for an answer typed there
        let mut body = Vec::new();
        let _ = (&mut r).take(len.unwrap_or(0).min(16 * 1024)).read_to_end(&mut body);
        let v: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        let s_of = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").chars().take(300).collect::<String>();
        let can_reply = v.get("re").and_then(|x| x.as_bool()).unwrap_or(false);
        let id = OFFER_ID.fetch_add(1, Ordering::Relaxed) + 1;
        let rx = can_reply.then(|| {
            let (tx, rx) = channel();
            REPLIES.lock().unwrap().push((id, tx));
            rx
        });
        crate::events::emit(crate::events::Event::PhoneNotif { id, app: s_of("app"), title: s_of("ti"), body: s_of("tx"), reply: can_reply });
        let answer = rx.and_then(|rx| rx.recv_timeout(Duration::from_secs(REPLY_SECS)).ok());
        REPLIES.lock().unwrap().retain(|r| r.0 != id);
        match answer {
            Some(t) => respond(&mut s, "200 OK", "application/json", serde_json::json!({ "r": t }).to_string().as_bytes(), None),
            None => respond(&mut s, "200 OK", "application/json", b"{}", None),
        }
    } else if path == "/up" && query(&target, "u").is_some() {
        piece(&mut s, &mut r, &target, head.starts_with("POST "), len.unwrap_or(0));
    } else if path == "/up" && head.starts_with("POST ") && !use_grant(query(&target, "t")) {
        respond(&mut s, "401 Unauthorized", "text/plain", b"ask first", None);
    } else if path == "/up" && head.starts_with("POST ") {
        let name = query(&target, "n").map(dec).unwrap_or_default();
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        match len.filter(|&n| n <= MAX_UP).map(|n| receive(&mut r, &name, n)) {
            Some(Ok(saved)) => {
                let shown = std::path::Path::new(&saved).file_name().map(|n| n.to_string_lossy().into_owned());
                shelf::add(saved);
                if let Some(name)=shown {sessions::finished(&name,true); crate::events::emit(crate::events::Event::Received(name));}
                respond(&mut s, "200 OK", "application/json", b"{\"ok\":true}", None)
            }
            Some(Err(e)) => {
                crate::events::log(&format!("remote: upload {e}"));
                respond(&mut s, "500 Internal Server Error", "text/plain", b"failed", None)
            }
            None => respond(&mut s, "413 Payload Too Large", "text/plain", b"too large", None),
        }
    } else if path == "/" {
        let page = PAGE
            .replace("{{LANG}}", if crate::i18n::is_vi() { "vi" } else { "en" })
            .replace("{{APK}}", if apk().is_some() { "1" } else { "" });
        respond(&mut s, "200 OK", "text/html; charset=utf-8", page.as_bytes(), None);
    } else if path == "/mig.apk" {
        match apk() {
            Some(p) => send_file(&mut s, &p, "mig.apk", "application/vnd.android.package-archive", None, false),
            None => respond(&mut s, "404 Not Found", "text/plain", b"not found", None),
        }
    } else if path == "/files" {
        let list: Vec<serde_json::Value> = shelf::items()
            .iter()
            .map(|i| serde_json::json!({"id": i.id, "name": i.name, "size": i.size}))
            .collect();
        let body = serde_json::to_vec(&list).unwrap_or_default();
        respond(&mut s, "200 OK", "application/json", &body, None);
    } else if let Some(id) = path.strip_prefix("/f/").and_then(|x| x.parse::<u32>().ok()) {
        match shelf::get(id) {
            // ?v=1: to watch on the page (video, picture, music): its real type, and parts of it
            // (Range) so the player can jump around without loading the whole file
            Some(item) if query(&target, "v").is_some() => {
                send_file(&mut s, &item.path, &item.name, mime(&item.name), range.as_deref(), true)
            }
            Some(item) => send_file(&mut s, &item.path, &item.name, "application/octet-stream", range.as_deref(), false),
            None => respond(&mut s, "404 Not Found", "text/plain", b"not found", None),
        }
    } else {
        respond(&mut s, "404 Not Found", "text/plain", b"not found", None);
    }
}

/// The Android app, when the installer put it next to mig.exe.
fn apk() -> Option<std::path::PathBuf> {
    let p = std::env::current_exe().ok()?.parent()?.join("mig.apk");
    p.is_file().then_some(p)
}

/// Stream a file as a download named `name` (UTF-8 names via filename*).
/// `inline`: to show on the page rather than save. `range`: the Range header (one range).
fn send_file(s: &mut TcpStream, path: impl AsRef<std::path::Path>, name: &str, ctype: &str, range: Option<&str>, inline: bool) {
    use std::io::{Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else {
        return respond(s, "404 Not Found", "text/plain", b"not found", None);
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let name: String = name.chars().map(|c| if c == '"' || c.is_control() { '_' } else { c }).collect();
    let ascii: String = name.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
    let (status, from, to) = match range.map(|r| byte_range(r, len)) {
        None => ("200 OK", 0, len),
        Some(Some((a, b))) => ("206 Partial Content", a, b + 1),
        Some(None) => {
            let extra = format!("Content-Range: bytes */{len}\r\n");
            return respond(s, "416 Range Not Satisfiable", "text/plain", b"bad range", Some(&extra));
        }
    };
    let part = if status.starts_with("206") { format!("Content-Range: bytes {from}-{}/{len}\r\n", to - 1) } else { String::new() };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\n{part}\
         Content-Disposition: {}; filename=\"{ascii}\"; filename*=UTF-8''{}\r\nConnection: close\r\n\r\n",
        to - from,
        if inline { "inline" } else { "attachment" },
        crate::net::enc(&name)
    );
    let _ = s.write_all(header.as_bytes());
    if from > 0 && f.seek(SeekFrom::Start(from)).is_err() {
        return;
    }
    let mut left = to - from;
    let mut report=Instant::now();
    let mut buf = vec![0u8; 64 * 1024];
    while left > 0 {
        let want = (left as usize).min(buf.len());
        match f.read(&mut buf[..want]) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if s.write_all(&buf[..n]).is_err() {
                    break;
                }
                left -= n as u64;
                if !inline && to==len && left>0 && report.elapsed()>=Duration::from_millis(350){
                    sessions::progress(&name,to-left,len,false);
                    report=Instant::now();
                }
            }
        }
    }
    if left==0 && to==len && !inline {sessions::finished(&name,false);}
}

/// "bytes=a-b", "bytes=a-", "bytes=-n" of a file of `len` bytes: (first, last), inclusive.
/// None when it falls outside the file.
fn byte_range(h: &str, len: u64) -> Option<(u64, u64)> {
    let spec = h.trim().strip_prefix("bytes=")?.split(',').next()?.trim();
    let (a, b) = spec.split_once('-')?;
    let (a, b) = (a.trim(), b.trim());
    if len == 0 {
        return None;
    }
    let (first, last) = if a.is_empty() {
        let n: u64 = b.parse().ok()?;
        (len.saturating_sub(n), len - 1)
    } else {
        let first: u64 = a.parse().ok()?;
        let last = if b.is_empty() { len - 1 } else { b.parse::<u64>().ok()?.min(len - 1) };
        (first, last)
    };
    (first <= last && first < len).then_some((first, last))
}

/// The type a phone's player needs for a file it shows on the page.
fn mime(name: &str) -> &'static str {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "3gp" => "video/3gpp",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "wav" => "audio/wav",
        "flac" => "audio/flac",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "txt" | "md" | "log" | "csv" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Largest file the phone may send up (4 GB).
const MAX_UP: u64 = 4 << 30;

/// Write `len` bytes of the request body to Downloads\mig under a safe, unused name.
/// Goes through a .part file, so a cut-off upload never looks like a finished one.
fn receive(r: &mut impl Read, name: &str, len: u64) -> std::io::Result<String> {
    let dir = downloads().ok_or_else(|| std::io::Error::other("no Downloads folder"))?;
    let name = safe_name(name);
    let tmp = format!("{dir}\\.{}.part", token());
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        let n = std::io::copy(&mut r.take(len), &mut f)?;
        if n != len {
            return Err(std::io::Error::other("upload cut off"));
        }
        drop(f);
        place(&tmp, &dir, &name)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Move a finished upload to Downloads\mig under `name`, never overwriting:
/// "x.jpg", "x (2).jpg", "x (3).jpg"...
fn place(tmp: &str, dir: &str, name: &str) -> std::io::Result<String> {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
        _ => (name.to_string(), String::new()),
    };
    for i in 1..1000 {
        let path = if i == 1 { format!("{dir}\\{name}") } else { format!("{dir}\\{stem} ({i}){ext}") };
        if !std::path::Path::new(&path).exists() {
            std::fs::rename(tmp, &path)?;
            return Ok(path);
        }
    }
    Err(std::io::Error::other("no free name"))
}

/// An upload that comes in pieces: each request is a few MB, so a weak line only resends the
/// piece it lost, and the relay's request size limit never matters.
struct Part {
    id: String,
    tmp: String,
    name: String,
    total: u64,
    got: u64,
    at: Instant,
}

static PARTS: Mutex<Vec<Part>> = Mutex::new(Vec::new());

/// POST /up?u=<upload id>&o=<offset>&z=<total>&n=<name>&t=<token>: one piece.
/// GET  /up?u=<upload id>: how much has arrived. Both answer {"o": bytes so far}.
fn piece(s: &mut TcpStream, r: &mut impl Read, target: &str, post: bool, len: u64) {
    let json = |s: &mut TcpStream, status: &str, got: u64, done: bool| {
        let body = format!("{{\"o\":{got},\"ok\":{done}}}");
        respond(s, status, "application/json", body.as_bytes(), None)
    };
    let id = query(target, "u").unwrap_or("").to_string();
    if id.is_empty() || id.len() > 40 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return respond(s, "400 Bad Request", "text/plain", b"bad id", None);
    }
    let off: u64 = query(target, "o").and_then(|v| v.parse().ok()).unwrap_or(0);
    let total: u64 = query(target, "z").and_then(|v| v.parse().ok()).unwrap_or(0);
    let tmp = {
        let mut parts = PARTS.lock().unwrap();
        // forgotten uploads go after half an hour
        parts.retain(|p| {
            let keep = p.at.elapsed() < Duration::from_secs(30 * 60);
            if !keep {
                let _ = std::fs::remove_file(&p.tmp);
            }
            keep
        });
        let found = parts.iter().position(|p| p.id == id);
        if !post {
            let got = found.map_or(0, |i| parts[i].got);
            drop(parts);
            return json(s, "200 OK", got, false);
        }
        let i = match found {
            Some(i) => i,
            None if off != 0 => {
                drop(parts);
                return json(s, "409 Conflict", 0, false);
            }
            None if total > MAX_UP => {
                drop(parts);
                return respond(s, "413 Payload Too Large", "text/plain", b"too large", None);
            }
            None => {
                if !use_grant(query(target, "t")) {
                    drop(parts);
                    return respond(s, "401 Unauthorized", "text/plain", b"ask first", None);
                }
                let Some(dir) = downloads() else {
                    drop(parts);
                    return respond(s, "500 Internal Server Error", "text/plain", b"no Downloads", None);
                };
                let tmp = format!("{dir}\\.{}.part", token());
                if std::fs::File::create(&tmp).is_err() {
                    drop(parts);
                    return respond(s, "500 Internal Server Error", "text/plain", b"failed", None);
                }
                let name = safe_name(&query(target, "n").map(dec).unwrap_or_default());
                parts.push(Part { id: id.clone(), tmp, name, total, got: 0, at: Instant::now() });
                parts.len() - 1
            }
        };
        let p = &mut parts[i];
        p.at = Instant::now();
        if p.total != total || off != p.got || off + len > total {
            let got = p.got;
            drop(parts);
            return json(s, "409 Conflict", got, false);
        }
        p.tmp.clone()
    };
    renew_grant(query(target, "t"));
    // A piece cut off halfway still keeps the bytes that came. Written at its own place, never
    // appended: after a lost line the phone sends again while the old request may still be
    // waiting here with bytes written and not counted, and both must land on the same spot.
    let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
    let mut wrote = 0u64;
    if let Ok(mut f) = std::fs::OpenOptions::new().write(true).open(&tmp).and_then(|mut f| {
        std::io::Seek::seek(&mut f, std::io::SeekFrom::Start(off))?;
        Ok(f)
    }) {
        let mut buf = vec![0u8; 64 * 1024];
        let mut body = r.take(len);
        loop {
            match body.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if f.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    wrote += n as u64;
                }
            }
        }
    }
    let mut parts = PARTS.lock().unwrap();
    let Some(i) = parts.iter().position(|p| p.id == id) else {
        drop(parts);
        return respond(s, "409 Conflict", "text/plain", b"gone", None);
    };
    parts[i].got = parts[i].got.max(off + wrote);
    parts[i].at = Instant::now();
    let got = parts[i].got;
    if got < parts[i].total {
        sessions::progress(&parts[i].name,got,parts[i].total,true);
        drop(parts);
        return json(s, if wrote == len { "200 OK" } else { "500 Internal Server Error" }, got, false);
    }
    let p = parts.remove(i);
    drop(parts);
    let dir = downloads().unwrap_or_default();
    match place(&p.tmp, &dir, &p.name) {
        Ok(saved) => {
            let shown = std::path::Path::new(&saved).file_name().map(|n| n.to_string_lossy().into_owned());
            shelf::add(saved);
            if let Some(name)=shown {sessions::finished(&name,true); crate::events::emit(crate::events::Event::Received(name));}
            json(s, "200 OK", got, true)
        }
        Err(e) => {
            crate::events::log(&format!("remote: upload {e}"));
            let _ = std::fs::remove_file(&p.tmp);
            respond(s, "500 Internal Server Error", "text/plain", b"failed", None)
        }
    }
}


/// When the phone last asked for the screen: a new watch (after a pause) shows on the island.
static LAST_SHOT: Mutex<Option<Instant>> = Mutex::new(None);

/// The main screen at most `max` px wide, as WebP for the phone page.
fn screen_shot(max: u32) -> Option<Vec<u8>> {
    {
        let mut last = LAST_SHOT.lock().unwrap();
        if last.is_none_or(|t| t.elapsed() > Duration::from_secs(5)) {
            crate::events::emit(crate::events::Event::PhoneWatching);
        }
        *last = Some(Instant::now());
    }
    let (w, h, px) = crate::controls::capture_main_screen()?;
    let (pw, ph, rgba) = shrink(w, h, &px, max);
    // the fastest method: a frame sooner matters more here than a few KB
    let mut cfg = webp::WebPConfig::new().ok()?;
    cfg.quality = 62.0;
    cfg.method = 0;
    Some(webp::Encoder::from_rgba(&rgba, pw, ph).encode_advanced(&cfg).ok()?.to_vec())
}

/// A top-down BGRA picture at most `max` px wide, as RGBA: each pixel the mean of 4 samples
/// (sharp enough for text, much cheaper than a full average).
fn shrink(w: u32, h: u32, bgra: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let k = (w as f32 / max as f32).max(1.0);
    let (pw, ph) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
    let at = |x: f32, y: f32| ((y as u32).min(h - 1) * w + (x as u32).min(w - 1)) as usize * 4;
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        for x in 0..pw {
            let (sx, sy, d) = (x as f32 * k, y as f32 * k, k / 2.0);
            let p = [at(sx, sy), at(sx + d, sy), at(sx, sy + d), at(sx + d, sy + d)];
            for c in [2, 1, 0] {
                out.push((p.iter().map(|&i| bgra[i + c] as u32).sum::<u32>() / 4) as u8);
            }
            out.push(255);
        }
    }
    (pw, ph, out)
}
#[cfg(test)]
pub(crate) static TEST_DOWNLOADS: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Downloads\mig, created if needed.
pub fn downloads() -> Option<String> {
    #[cfg(test)]
    if let Some(dir) = TEST_DOWNLOADS.get() {
        return Some(dir.to_string_lossy().into_owned());
    }
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s?
    };
    let dir = format!("{dir}\\mig");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A file name the phone sent, made safe for Windows: no folders, no reserved
/// characters or device names, not too long, never empty.
fn safe_name(raw: &str) -> String {
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = base.chars().map(|c| if c.is_control() || "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let mut s = s.trim().trim_start_matches('.').trim_end_matches(['.', ' ']).to_string();
    if s.chars().count() > 120 {
        let (stem, ext) = match s.rsplit_once('.') {
            Some((a, b)) if b.chars().count() <= 10 => (a.to_string(), format!(".{b}")),
            _ => (s.clone(), String::new()),
        };
        s = stem.chars().take(120 - ext.chars().count()).collect::<String>() + &ext;
    }
    let stem = s.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() {
        "file".into()
    } else if reserved {
        format!("_{s}")
    } else {
        s
    }
}

/// Percent-decode a query value (`+` is a space).
fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match (b[i], hex) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
                continue;
            }
            (b'+', _) => out.push(b' '),
            (c, _) => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn respond(s: &mut TcpStream, status: &str, ctype: &str, body: &[u8], extra: Option<&str>) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{}Connection: close\r\n\r\n",
        body.len(),
        extra.unwrap_or("")
    );
    // one write: head and body in separate packets wait on each other (Nagle, delayed ACK)
    let mut all = head.into_bytes();
    all.extend_from_slice(body);
    let _ = s.write_all(&all);
}

/// One command of the app's home screen; false when it is not one (or the value makes no sense).
fn act(what: &str, value: Option<&str>) -> bool {
    match what {
        "play" | "next" | "prev" => crate::events::emit(crate::events::Event::PhoneMedia(what.to_string())),
        "mute" => crate::audio::send(crate::audio::Cmd::ToggleMute),
        "vol" => match value.and_then(|v| v.parse::<u8>().ok()).filter(|v| *v <= 100) {
            Some(v) => crate::audio::send(crate::audio::Cmd::SetVolume(v as f32 / 100.0)),
            None => return false,
        },
        "lock" => return unsafe { windows::Win32::System::Shutdown::LockWorkStation() }.is_ok(),
        _ => return false,
    }
    true
}

fn command(msg: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(msg) else { return };
    let num = |k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);
    match v.get("t").and_then(|t| t.as_str()).unwrap_or("") {
        "move" => input::mouse_move(num("x").round() as i32, num("y").round() as i32),
        "click" => input::click(num("b") as u8),
        "down" => input::button(true),
        "up" => input::button(false),
        "scroll" => input::scroll(num("y").round() as i32),
        "text" => {
            if let Some(s) = v.get("s").and_then(|s| s.as_str()) {
                input::text(&s.chars().take(2000).collect::<String>());
            }
        }
        // the typing box's other button: onto the computer's clipboard instead of typed
        "clip" => {
            if let Some(s) = v.get("s").and_then(|s| s.as_str()).filter(|s| !s.trim().is_empty()) {
                crate::events::emit(crate::events::Event::PhoneText(s.chars().take(100_000).collect()));
            }
        }
        "key" => {
            let k = v.get("k").and_then(|k| k.as_str()).unwrap_or("");
            match k {
                "alttab" => input::combo(&[0x12, 0x09]),
                "desktop" => input::combo(&[0x5B, b'D' as u16]),
                "close" => input::combo(&[0x12, 0x73]),
                "fullscreen" => input::key(0x7A),
                _ => {
                    let vk = match k {
                        "enter" => 0x0D,
                        "back" => 0x08,
                        "esc" => 0x1B,
                        "tab" => 0x09,
                        "space" => 0x20,
                        "left" => 0x25,
                        "up" => 0x26,
                        "right" => 0x27,
                        "down" => 0x28,
                        "win" => 0x5B,
                        // play / next / previous: through Windows' media session like the island's own
                        // buttons (a faked media key never reaches some players); the key only
                        // when there is no media session (main.rs: Event::PhoneMedia)
                        "play" | "next" | "prev" | "player" => {
                            crate::events::emit(crate::events::Event::PhoneMedia(k.to_string()));
                            0
                        }
                        "volup" => 0xAF,
                        "voldown" => 0xAE,
                        "mute" => 0xAD,
                        _ => 0,
                    };
                    if vk != 0 {
                        input::key(vk);
                    }
                }
            }
        }
        _ => {}
    }
}

/// The phone remote page (a card UI; {{LANG}} and {{APK}} are filled in per request).
const PAGE: &str = include_str!("remote_page.html");

#[cfg(test)]
mod tests {
    use super::*;

    /// How long each step of a frame takes on this computer.
    #[test]
    #[ignore]
    fn screen_frame_timing() {
        for _ in 0..5 {
            let t = Instant::now();
            let (w, h, px) = crate::controls::capture_main_screen().unwrap();
            let a = t.elapsed();
            let (pw, ph, rgba) = shrink(w, h, &px, 1280);
            let b = t.elapsed();
            let mut cfg = webp::WebPConfig::new().unwrap();
            cfg.quality = 62.0;
            cfg.method = 0;
            let n = webp::Encoder::from_rgba(&rgba, pw, ph).encode_advanced(&cfg).unwrap().len();
            println!("{w}x{h} grab {a:?} shrink {:?} encode {:?} ({n} B)", b - a, t.elapsed() - b);
        }
    }

    #[test]
    fn the_screen_is_shrunk_to_rgba() {
        // 4 x 2 BGRA, blue on the left half, red on the right: halved, then as RGBA
        let px: Vec<u8> = (0..8).flat_map(|i| if i % 4 < 2 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
        let (w, h, out) = shrink(4, 2, &px, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(out, [0, 0, 255, 255, 255, 0, 0, 255]);
        // never larger than it is
        assert_eq!(shrink(4, 2, &px, 1000).0, 4);
    }

    #[test]
    fn names_from_the_phone_are_made_safe() {
        assert_eq!(safe_name("IMG_0001.jpg"), "IMG_0001.jpg");
        assert_eq!(safe_name("../../Windows/evil.exe"), "evil.exe");
        assert_eq!(safe_name(r"C:\x\a.txt"), "a.txt");
        assert_eq!(safe_name("a<b>:c?.png"), "a_b__c_.png");
        assert_eq!(safe_name("  .hidden. "), "hidden");
        assert_eq!(safe_name(""), "file");
        assert_eq!(safe_name(".."), "file");
        assert_eq!(safe_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_name("com1"), "_com1");
        assert_eq!(safe_name("ảnh đẹp.jpg"), "ảnh đẹp.jpg");
        let long = format!("{}.mp4", "x".repeat(300));
        let s = safe_name(&long);
        assert_eq!(s.chars().count(), 120);
        assert!(s.ends_with(".mp4"));
    }

    /// Real upload over the LAN address, the way the phone page does it.
    #[test]
    #[ignore]
    fn phone_upload_lands_in_downloads_and_on_the_shelf() {
        // keep the real settings.ini out of it (start / stop / new_key write to it)
        let ini = std::env::temp_dir().join(format!("mig-test-{}.ini", token()));
        unsafe { std::env::set_var("ISLAND_SETTINGS", &ini) };
        crate::relay::set_on(false); // the Wi-Fi address, and no line to the real relay
        assert!(start());
        let url = info().unwrap().url.clone();
        let (host, key) = url.trim_start_matches("http://").split_once("/?k=").unwrap();
        let body = "xin chào từ điện thoại".repeat(50_000).into_bytes(); // ~1.3 MB
        let raw = |req: String, body: &[u8]| {
            let mut s = TcpStream::connect(host).unwrap();
            s.write_all(req.as_bytes()).unwrap();
            let _ = s.write_all(body);
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        let post = |name: &str, k: &str, t: &str, body: &[u8]| {
            let req = format!(
                "POST /up?k={k}&n={}&t={t} HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\r\n",
                crate::net::enc(name),
                body.len()
            );
            raw(req, body)
        };
        let get = |path: &str| raw(format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n"), &[]);
        assert!(post("x.txt", "wrong", "", b"").starts_with("HTTP/1.1 403"));
        assert!(get(&format!("/ping?k={key}")).ends_with("mig"));
        // the app's home screen
        let state = get(&format!("/state?k={key}"));
        assert!(state.starts_with("HTTP/1.1 200") && state.contains("\"vol\":") && state.contains("\"np\":"), "{state}");
        assert!(get("/state?k=wrong").starts_with("HTTP/1.1 403"));
        assert!(get(&format!("/do?k={key}&a=mute")).starts_with("HTTP/1.1 404"), "a GET must not press anything");
        let press = |q: &str| raw(format!("POST /do?k={key}&{q} HTTP/1.1\r\nHost: {host}\r\nContent-Length: 0\r\n\r\n"), &[]);
        assert!(press("a=nope").starts_with("HTTP/1.1 400"));
        assert!(press("a=vol&v=101").starts_with("HTTP/1.1 400"));
        assert!(press("a=vol&v=50").starts_with("HTTP/1.1 200")); // no audio thread here: nothing changes
        // the app finding the computer: "mig?" gets the port back
        let udp = UdpSocket::bind("0.0.0.0:0").unwrap();
        udp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        udp.send_to(b"mig?", ("127.0.0.1", DISCOVERY_PORT)).unwrap();
        let mut buf = [0u8; 32];
        let (n, _) = udp.recv_from(&mut buf).unwrap();
        // (a mig already running here holds the port and answers with its own number)
        let said = String::from_utf8_lossy(&buf[..n]).into_owned();
        assert!(said.strip_prefix("mig!").is_some_and(|p| p.parse::<u16>().is_ok()), "{said}");
        // asking first (the default): no token, no upload; a "no" on the island, no token
        set_ask_first(true);
        assert!(post("x.txt", key, "", b"").starts_with("HTTP/1.1 401"));
        let island = |yes: bool| {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                answer(OFFER_ID.load(Ordering::Relaxed), yes);
            })
        };
        island(false);
        assert!(get(&format!("/ask?k={key}&n=a.txt&c=2&s=10")).starts_with("HTTP/1.1 409"));
        island(true);
        let r = get(&format!("/ask?k={key}&n=a.txt&c=2&s=10"));
        assert!(r.starts_with("HTTP/1.1 200"), "{r}");
        let t = r.split("\"t\":\"").nth(1).unwrap().trim_end_matches("\"}").to_string();
        let name = format!("mig test {} ảnh.txt", token());
        let a = post(&name, key, &t, &body);
        let b = post(&name, key, &t, &body);
        assert!(a.starts_with("HTTP/1.1 200") && b.starts_with("HTTP/1.1 200"), "{a}\n{b}");
        // the token was for two files
        assert!(post("x.txt", key, &t, b"").starts_with("HTTP/1.1 401"));
        let dir = downloads().unwrap();
        let first = format!("{dir}\\{name}");
        let second = format!("{dir}\\{} (2).txt", name.trim_end_matches(".txt"));
        assert_eq!(std::fs::read(&first).unwrap(), body);
        assert_eq!(std::fs::read(&second).unwrap(), body);
        let shelf: Vec<String> = shelf::items().into_iter().map(|i| i.path).collect();
        assert_eq!(shelf[..2], [second.clone(), first.clone()]);
        let _ = std::fs::remove_file(first);
        let _ = std::fs::remove_file(second);
        // the key is kept for the phone app, and a new code locks out the old one
        assert_eq!(crate::reg::get_string("RemoteKey").as_deref(), Some(key));
        assert!(crate::reg::get_bool("RemoteOn", false));
        new_key();
        let fresh = info().unwrap().url.clone();
        assert_ne!(fresh, url);
        assert!(fresh.starts_with(&format!("http://{host}/?k=")), "same port: {fresh}");
        let files = |k: &str| {
            let mut s = TcpStream::connect(host).unwrap();
            s.write_all(format!("GET /files?k={k} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        assert!(files(key).starts_with("HTTP/1.1 403"));
        assert!(files(fresh.split("?k=").nth(1).unwrap()).starts_with("HTTP/1.1 200"));
        stop();
        assert!(!crate::reg::get_bool("RemoteOn", true));
        let _ = std::fs::remove_file(ini);
    }

    #[test]
    fn phone_notification_waits_for_the_reply_typed_on_the_island() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                std::thread::spawn(move || handle(s, "abc"));
            }
        });
        let post = |key: &str, body: &str| {
            let mut s = TcpStream::connect(addr).unwrap();
            let req = format!("POST /notif?k={key} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}", body.len());
            s.write_all(req.as_bytes()).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        assert!(post("wrong", "{}").starts_with("HTTP/1.1 403"));
        // no reply box: answered at once
        assert!(post("abc", r#"{"app":"Zalo","ti":"Lan","tx":"hi"}"#).ends_with("{}"));
        // a reply box: the request waits until the island answers
        std::thread::spawn(|| loop {
            let id = REPLIES.lock().unwrap().first().map(|r| r.0);
            if let Some(id) = id {
                assert!(reply(id, "ok nhé".into()));
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        });
        let out = post("abc", r#"{"app":"Zalo","ti":"Lan","tx":"đi ăn?","re":true}"#);
        assert!(out.ends_with(r#"{"r":"ok nhé"}"#), "{out}");
        assert!(REPLIES.lock().unwrap().is_empty());
        assert!(!reply(999_999, "late".into()));
    }

    /// A line lost in the middle of a piece: the phone sends it again while the first request
    /// still hangs here. The file must come out as it was.
    #[test]
    fn a_piece_sent_twice_does_not_spoil_the_file() {
        let dir = std::env::temp_dir().join(format!("mig-up-{}", token()));
        std::fs::create_dir_all(&dir).unwrap();
        let dir = TEST_DOWNLOADS.get_or_init(|| dir).clone();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                std::thread::spawn(move || handle(s, "abc"));
            }
        });
        let grant = token();
        GRANTS.lock().unwrap().push((grant.clone(), 1, Instant::now() + GRANT));
        let body: Vec<u8> = (0..600_000u32).map(|i| (i * 7 + i / 251) as u8).collect();
        let (id, name) = (token(), format!("{}.bin", token()));
        let open = |off: usize, len: usize| {
            let mut s = TcpStream::connect(addr).unwrap();
            let q = format!("/up?k=abc&t={grant}&u={id}&z={}&n={name}&o={off}", body.len());
            s.write_all(format!("POST {q} HTTP/1.1\r\nHost: x\r\nContent-Length: {len}\r\n\r\n").as_bytes()).unwrap();
            s
        };
        let answer = |mut s: TcpStream| {
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        // 200 KB of a 400 KB piece, then silence
        let mut hung = open(0, 400_000);
        hung.write_all(&body[..200_000]).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        // the phone gave up on it and starts that piece again
        let mut again = open(0, 400_000);
        again.write_all(&body[..400_000]).unwrap();
        let r = answer(again);
        assert!(r.contains("\"o\":400000"), "{r}");
        drop(hung);
        std::thread::sleep(Duration::from_millis(300));
        let mut last = open(400_000, 200_000);
        last.write_all(&body[400_000..]).unwrap();
        let r = answer(last);
        assert!(r.contains("\"ok\":true"), "{r}");
        let saved = dir.join(&name);
        assert!(std::fs::read(&saved).unwrap() == body, "the file is not what was sent");
        let _ = std::fs::remove_file(saved);
    }

    #[test]
    fn byte_ranges() {
        assert_eq!(byte_range("bytes=0-", 100), Some((0, 99)));
        assert_eq!(byte_range("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(byte_range("bytes=90-500", 100), Some((90, 99)));
        assert_eq!(byte_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(byte_range("bytes=100-", 100), None);
        assert_eq!(byte_range("bytes=5-2", 100), None);
        assert_eq!(byte_range("items=0-1", 100), None);
        assert_eq!(mime("Phim Tết.MP4"), "video/mp4");
    }

    #[test]
    fn query_values_decode() {
        assert_eq!(dec("a%20b+c"), "a b c");
        assert_eq!(dec("%E1%BA%A3nh.jpg"), "ảnh.jpg");
        assert_eq!(dec("100%"), "100%");
        assert_eq!(dec("%zz"), "%zz");
    }
}
