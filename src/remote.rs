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
    pub url: String,
    pub qr: Vec<bool>,
    pub qr_size: usize,
    ip: std::net::IpAddr,
    port: u16,
    stop: Arc<AtomicBool>,
}

static SERVER: Mutex<Option<Arc<Info>>> = Mutex::new(None);
static CLIENTS: AtomicUsize = AtomicUsize::new(0);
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
    grants.push((t.clone(), count.max(1), Instant::now() + Duration::from_secs(30 * 60)));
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
            true
        }
        None => false,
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
    if let Some(i) = SERVER.lock().unwrap().take() {
        i.stop.store(true, Ordering::Relaxed);
    }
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
    let mut server = SERVER.lock().unwrap();
    if let Some(old) = server.as_ref() {
        let url = format!("http://{}:{}/?k={k}", old.ip, old.port);
        let (qr, qr_size) = qr(&url);
        *server = Some(Arc::new(Info { url, qr, qr_size, ip: old.ip, port: old.port, stop: old.stop.clone() }));
    }
}

/// At launch: turn the remote back on if it was on when mig last ran. The network may not
/// be up yet right after sign-in, so keep trying for a minute.
pub fn resume() {
    if !crate::reg::get_bool("RemoteOn", false) {
        return;
    }
    std::thread::spawn(|| {
        for _ in 0..30 {
            if start() {
                crate::events::emit(crate::events::Event::Redraw);
                return;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

pub fn start() -> bool {
    if info().is_some() {
        return true;
    }
    let Some(ip) = lan_ip() else { return false };
    let Some((listener, port)) = (8765..8785).find_map(|p| TcpListener::bind(("0.0.0.0", p)).ok().map(|l| (l, p))) else {
        return false;
    };
    let key = saved_key();
    *KEY.lock().unwrap() = key.clone();
    let url = format!("http://{ip}:{port}/?k={key}");
    crate::events::log(&format!("remote: on at {ip}:{port}"));
    let (qr, qr_size) = qr(&url);
    let stop = Arc::new(AtomicBool::new(false));
    let info = Arc::new(Info { url, qr, qr_size, ip, port, stop: stop.clone() });
    *SERVER.lock().unwrap() = Some(info);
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
                    let stop = stop.clone();
                    std::thread::spawn(move || {
                        let _ = s.set_nonblocking(false);
                        let key = KEY.lock().unwrap().clone();
                        handle(s, &key, &stop);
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
    while !stop.load(Ordering::Relaxed) {
        if let Ok((n, from)) = sock.recv_from(&mut buf) {
            if buf[..n].starts_with(b"mig?") {
                let _ = sock.send_to(format!("mig!{port}").as_bytes(), from);
            }
        }
    }
}

/// Local network address (no packet is sent: connect() on UDP only picks the route).
fn lan_ip() -> Option<std::net::IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.168.0.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

fn token() -> String {
    let mut b = [0u8; 12];
    unsafe {
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn qr(text: &str) -> (Vec<bool>, usize) {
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

fn handle(mut s: TcpStream, key: &str, stop: &AtomicBool) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    // Peek the request line to route; the WebSocket handshake reads the request itself.
    let mut peek = [0u8; 1024];
    let n = s.peek(&mut peek).unwrap_or(0);
    let head = String::from_utf8_lossy(&peek[..n]).into_owned();
    let target = head.split_whitespace().nth(1).unwrap_or("/").to_string();
    let path = target.split('?').next().unwrap_or("/");
    if query(&target, "k") != Some(key) {
        return respond(&mut s, "403 Forbidden", "text/plain", b"forbidden", None);
    }
    if path == "/ws" {
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        let Ok(mut ws) = tungstenite::accept(s) else { return };
        CLIENTS.fetch_add(1, Ordering::Relaxed);
        crate::events::emit(crate::events::Event::Phone(true));
        let generation = GEN.load(Ordering::Relaxed);
        let mut pushed = PUSH_SEQ.load(Ordering::Relaxed);
        while !stop.load(Ordering::Relaxed) && GEN.load(Ordering::Relaxed) == generation {
            // files the island sent this way since the last look
            let now = PUSH_SEQ.load(Ordering::Relaxed);
            if now != pushed {
                let ids: Vec<u32> = PUSHES.lock().unwrap().iter().filter(|p| p.0 > pushed).map(|p| p.1).collect();
                pushed = now;
                for item in ids.into_iter().filter_map(shelf::get) {
                    let msg = serde_json::json!({"t": "file", "id": item.id, "name": item.name, "size": item.size});
                    let _ = ws.send(tungstenite::Message::text(msg.to_string()));
                }
            }
            match ws.read() {
                Ok(tungstenite::Message::Text(t)) => command(t.as_str()),
                Ok(tungstenite::Message::Close(_)) => break,
                Ok(_) => {}
                Err(tungstenite::Error::Io(e))
                    if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => break,
            }
        }
        let _ = ws.close(None);
        let _ = ws.flush();
        CLIENTS.fetch_sub(1, Ordering::Relaxed);
        crate::events::emit(crate::events::Event::Phone(false));
        return;
    }
    // plain HTTP: drain the headers first
    let mut r = BufReader::new(match s.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    });
    let mut line = String::new();
    let mut len: Option<u64> = None;
    loop {
        line.clear();
        if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().ok();
            }
        }
    }
    if path == "/ping" {
        respond(&mut s, "200 OK", "text/plain", b"mig", None);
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
    } else if path == "/up" && head.starts_with("POST ") && !use_grant(query(&target, "t")) {
        respond(&mut s, "401 Unauthorized", "text/plain", b"ask first", None);
    } else if path == "/up" && head.starts_with("POST ") {
        let name = query(&target, "n").map(dec).unwrap_or_default();
        let _ = s.set_read_timeout(Some(Duration::from_secs(30)));
        match len.filter(|&n| n <= MAX_UP).map(|n| receive(&mut r, &name, n)) {
            Some(Ok(saved)) => {
                let shown = std::path::Path::new(&saved).file_name().map(|n| n.to_string_lossy().into_owned());
                shelf::add(saved);
                crate::events::emit(crate::events::Event::Received(shown.unwrap_or_default()));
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
            Some(p) => send_file(&mut s, &p, "mig.apk", "application/vnd.android.package-archive"),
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
            Some(item) => send_file(&mut s, &item.path, &item.name, "application/octet-stream"),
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
fn send_file(s: &mut TcpStream, path: impl AsRef<std::path::Path>, name: &str, ctype: &str) {
    let Ok(mut f) = std::fs::File::open(path) else {
        return respond(s, "404 Not Found", "text/plain", b"not found", None);
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let name: String = name.chars().map(|c| if c == '"' || c.is_control() { '_' } else { c }).collect();
    let ascii: String = name.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {len}\r\n\
         Content-Disposition: attachment; filename=\"{ascii}\"; filename*=UTF-8''{}\r\nConnection: close\r\n\r\n",
        crate::net::enc(&name)
    );
    let _ = s.write_all(header.as_bytes());
    let mut buf = vec![0u8; 64 * 1024];
    while let Ok(n) = f.read(&mut buf) {
        if n == 0 || s.write_all(&buf[..n]).is_err() {
            break;
        }
    }
}

/// Largest file the phone may send up (4 GB).
const MAX_UP: u64 = 4 << 30;

/// Write `len` bytes of the request body to Downloads\mig under a safe, unused name.
/// Goes through a .part file, so a cut-off upload never looks like a finished one.
fn receive(r: &mut impl Read, name: &str, len: u64) -> std::io::Result<String> {
    let dir = downloads().ok_or_else(|| std::io::Error::other("no Downloads folder"))?;
    let name = safe_name(name);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a.to_string(), format!(".{b}")),
        _ => (name.clone(), String::new()),
    };
    let tmp = format!("{dir}\\.{}.part", token());
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        let n = std::io::copy(&mut r.take(len), &mut f)?;
        if n != len {
            return Err(std::io::Error::other("upload cut off"));
        }
        drop(f);
        // never overwrite: "x.jpg", "x (2).jpg", "x (3).jpg"...
        for i in 1..1000 {
            let path = if i == 1 { format!("{dir}\\{name}") } else { format!("{dir}\\{stem} ({i}){ext}") };
            if !std::path::Path::new(&path).exists() {
                std::fs::rename(&tmp, &path)?;
                return Ok(path);
            }
        }
        Err(std::io::Error::other("no free name"))
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Downloads\mig, created if needed.
pub fn downloads() -> Option<String> {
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
    let _ = s.write_all(head.as_bytes());
    let _ = s.write_all(body);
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
                        "play" => 0xB3,
                        "next" => 0xB0,
                        "prev" => 0xB1,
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
        // the app finding the computer: "mig?" gets the port back
        let udp = UdpSocket::bind("0.0.0.0:0").unwrap();
        udp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        udp.send_to(b"mig?", ("127.0.0.1", DISCOVERY_PORT)).unwrap();
        let mut buf = [0u8; 32];
        let (n, _) = udp.recv_from(&mut buf).unwrap();
        assert_eq!(&buf[..n], format!("mig!{}", host.rsplit(':').next().unwrap()).as_bytes());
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
    fn query_values_decode() {
        assert_eq!(dec("a%20b+c"), "a b c");
        assert_eq!(dec("%E1%BA%A3nh.jpg"), "ảnh.jpg");
        assert_eq!(dec("100%"), "100%");
        assert_eq!(dec("%zz"), "%zz");
    }
}
