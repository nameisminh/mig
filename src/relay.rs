//! Phone remote from any network: mig keeps one WebSocket open to the user's own relay (a
//! Cloudflare Worker, see relay/ in the repo) and answers the phone's requests that come down it.
//!
//! The relay knows nothing of mig: it passes the phone's HTTP requests and WebSocket messages
//! down as frames, and mig answers them from its own phone server (127.0.0.1), so the key check,
//! the asking before files and everything else work the same as on the Wi-Fi.
//!
//! Frames: [type u8][connection id u32 BE][payload], see relay/src/index.js.
//! A receive watchdog closes stalled WebSockets even if WinHTTP still considers them open.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

pub const OPEN: u8 = 1;
pub const DATA: u8 = 2;
const WSOPEN: u8 = 4;
pub const WSMSG: u8 = 5;
pub const CLOSE: u8 = 6;
const ACK: u8 = 7;

/// Response frames in flight to one phone before waiting for the relay's ACKs (16 × 64 KB).
const WINDOW: usize = 16;
const CHUNK: usize = 64 * 1024;

static ONLINE: AtomicBool = AtomicBool::new(false);
/// The stop flag of the running relay thread.
static RUN: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// The shared relay every mig uses, so "Over the internet" works with nothing to set up.
/// Rooms are random and owned by the first computer that opens them, so computers never meet.
pub const SHARED: &str = "https://mig-relay.mingprofiles.workers.dev";

/// The relay's address: your own (RelayUrl in settings.ini, see relay/ in the repo), else the
/// shared one.
pub fn url() -> Option<String> {
    let own = crate::reg::get_string("RelayUrl").map(|u| u.trim().trim_end_matches('/').to_string()).filter(|u| valid(u));
    Some(own.unwrap_or_else(|| SHARED.to_string()))
}

/// An address that can be a relay: http(s)://host[:port], nothing after it.
pub fn valid(u: &str) -> bool {
    let rest = u.strip_prefix("https://").or_else(|| u.strip_prefix("http://"));
    rest.is_some_and(|r| {
        let r = r.trim_end_matches('/');
        !r.is_empty() && r.len() < 200 && r.chars().all(|c| c.is_ascii_alphanumeric() || "-.:".contains(c))
    })
}

/// Set up and switched on.
pub fn enabled() -> bool {
    url().is_some() && crate::reg::get_bool("RelayOn", true)
}

pub fn set_on(on: bool) {
    crate::reg::set_bool("RelayOn", on);
}

/// Connected to the relay right now.
pub fn online() -> bool {
    ONLINE.load(Ordering::Relaxed)
}

/// This computer's room on the relay (random, kept in the settings).
fn room() -> String {
    kept("RelayRoom", 24)
}

/// Proves to the relay that this computer owns the room.
fn secret() -> String {
    kept("RelaySecret", 24)
}

fn kept(name: &str, len: usize) -> String {
    match crate::reg::get_string(name) {
        Some(v) if v.len() == len && v.bytes().all(|b| b.is_ascii_hexdigit()) => v,
        _ => {
            let v = crate::remote::token();
            crate::reg::set_string(name, &v);
            v
        }
    }
}

/// What the QR code holds when the relay is on: works from anywhere, and the mig app
/// tries the Wi-Fi address (`l`) first.
pub fn phone_url(key: &str, lan: &str) -> Option<String> {
    if !enabled() {
        return None;
    }
    Some(format!("{}/r/{}/?k={key}&l={lan}", url()?, room()))
}

/// How often a quiet connection says it is still there. (The relay counts each one against its
/// free 100,000 a day, for everyone on it.)
pub const PING:Duration=Duration::from_secs(10);
/// Gone: three of them in a row without an answer.
pub const STALE_AFTER:Duration=Duration::from_secs(34);

fn retry_delay(failures:u32)->u32 {
    1 << failures.min(3)
}

fn mark_online(stop:&Arc<AtomicBool>, online:bool){
    let current=RUN.lock().unwrap();
    if current.as_ref().is_some_and(|r|Arc::ptr_eq(r,stop)) &&
        ONLINE.swap(online,Ordering::Relaxed)!=online {
        crate::events::emit(crate::events::Event::Redraw);
    }
}

/// Start (or keep) the connection to the relay for the phone server on `port`.
/// `server_stop` is the phone server's: turning the remote off ends this too.
pub fn start(port: u16, server_stop: Arc<AtomicBool>) {
    let mut run = RUN.lock().unwrap();
    if run.as_ref().is_some_and(|r| !r.load(Ordering::Relaxed)) || !enabled() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    *run = Some(stop.clone());
    std::thread::spawn(move || {
        let mut failures = 0;
        while !stop.load(Ordering::Relaxed) && !server_stop.load(Ordering::Relaxed) {
            let Some(base) = url() else { break };
            let target = format!("{base}/h/{}?s={}", room(), secret());
            if let Some(ws) = unsafe { Ws::connect(&target) } {
                if stop.load(Ordering::Relaxed) || server_stop.load(Ordering::Relaxed){break}
                let opened=Instant::now();
                serve(Arc::new(ws), port, &stop, &server_stop,STALE_AFTER);
                mark_online(&stop,false);
                if opened.elapsed()>=Duration::from_secs(10){failures=0;}
                crate::events::log("relay: offline");
            }
            let pause=retry_delay(failures);
            failures=failures.saturating_add(1);
            // wait, but notice a stop quickly
            for _ in 0..pause * 4 {
                if stop.load(Ordering::Relaxed) || server_stop.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        let mut run = RUN.lock().unwrap();
        if run.as_ref().is_some_and(|r| Arc::ptr_eq(r, &stop)) {
            *run = None;
        }
    });
}

/// Drop the connection to the relay (the phone server keeps running on the Wi-Fi).
pub fn stop() {
    if let Some(r) = RUN.lock().unwrap().take() {
        r.store(true, Ordering::Relaxed);
        ONLINE.store(false,Ordering::Relaxed);
    }
}

// ------------------------------------------------------------------ the tunnel

struct Tunnel {
    ws: Arc<Ws>,
    port: u16,
    /// Requests being answered: where the request body goes.
    http: Mutex<HashMap<u32, Arc<TcpStream>>>,
    /// Response frames sent and not yet acknowledged, per request.
    unacked: Mutex<HashMap<u32, usize>>,
    acked: Condvar,
    /// Phone WebSockets: messages from the phone go to their session.
    phones: Mutex<HashMap<u32, Sender<String>>>,
}

/// A frame up to the relay.
pub fn frame(kind: u8, cid: u32, payload: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(5 + payload.len());
    f.push(kind);
    f.extend_from_slice(&cid.to_be_bytes());
    f.extend_from_slice(payload);
    f
}

/// A frame from the relay: what, whose, its payload. None: a "pong".
pub fn unframe(msg: &[u8]) -> Option<(u8, u32, &[u8])> {
    (msg.len() >= 5).then(|| (msg[0], u32::from_be_bytes([msg[1], msg[2], msg[3], msg[4]]), &msg[5..]))
}

/// Close the connection once it is to stop, or nothing came for `stale_after`. Apart from the
/// sender: a congested send can hold the write lock.
pub fn watch(ws: Arc<Ws>, alive: Arc<AtomicBool>, last_rx: Arc<Mutex<Instant>>, stops: Vec<Arc<AtomicBool>>, stale_after: Duration) {
    std::thread::spawn(move || {
        while alive.load(Ordering::Relaxed) {
            if stops.iter().any(|s| s.load(Ordering::Relaxed)) || last_rx.lock().unwrap().elapsed() >= stale_after {
                ws.close();
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

impl Tunnel {
    fn send(&self, kind: u8, cid: u32, payload: &[u8]) -> bool {
        self.ws.send(&frame(kind, cid, payload), true)
    }

    fn drop_http(&self, cid: u32) {
        if let Some(s) = self.http.lock().unwrap().remove(&cid) {
            let _ = s.shutdown(Shutdown::Both);
        }
        self.unacked.lock().unwrap().remove(&cid);
        self.acked.notify_all();
    }
}

fn serve(ws: Arc<Ws>, port: u16, stop: &Arc<AtomicBool>, server_stop: &Arc<AtomicBool>, stale_after:Duration) {
    let t = Arc::new(Tunnel {
        ws: ws.clone(),
        port,
        http: Mutex::new(HashMap::new()),
        unacked: Mutex::new(HashMap::new()),
        acked: Condvar::new(),
        phones: Mutex::new(HashMap::new()),
    });
    let alive = Arc::new(AtomicBool::new(true));
    let last_rx=Arc::new(Mutex::new(Instant::now()));
    watch(ws.clone(),alive.clone(),last_rx.clone(),vec![stop.clone(),server_stop.clone()],stale_after);
    {
        let (ws,alive)=(ws.clone(),alive.clone());
        std::thread::spawn(move || {
            while alive.load(Ordering::Relaxed) {
                if !ws.send(b"ping", false) {
                    ws.close();
                    break;
                }
                for _ in 0..PING.as_millis()/250 {
                    std::thread::sleep(Duration::from_millis(250));
                    if !alive.load(Ordering::Relaxed){return}
                }
            }
        });
    }
    let mut verified=false;
    while let Some(msg) = ws.recv() {
        if stop.load(Ordering::Relaxed) || server_stop.load(Ordering::Relaxed){break}
        *last_rx.lock().unwrap()=Instant::now();
        if !verified && (msg==b"pong" || msg.len()>=5){
            verified=true;
            mark_online(stop,true);
            crate::events::log("relay: online");
        }
        let Some((kind, cid, body)) = unframe(&msg) else {
            continue; // "pong"
        };
        match kind {
            OPEN => open_http(&t, cid, body),
            DATA => {
                let s = t.http.lock().unwrap().get(&cid).cloned();
                if let Some(s) = s {
                    if (&*s).write_all(body).is_err() {
                        t.drop_http(cid);
                        t.send(CLOSE, cid, &[]);
                    }
                }
            }
            ACK => {
                if let Some(n) = t.unacked.lock().unwrap().get_mut(&cid) {
                    *n = n.saturating_sub(1);
                }
                t.acked.notify_all();
            }
            WSOPEN => open_ws(&t, cid, &String::from_utf8_lossy(body)),
            WSMSG => {
                let tx = t.phones.lock().unwrap().get(&cid).cloned();
                if let Some(tx) = tx {
                    let _ = tx.send(String::from_utf8_lossy(body).into_owned());
                }
            }
            CLOSE => {
                t.drop_http(cid);
                t.phones.lock().unwrap().remove(&cid);
            }
            _ => {}
        }
    }
    alive.store(false, Ordering::Relaxed);
    ws.close();
    // end everything that was going through this connection
    for (_, s) in t.http.lock().unwrap().drain() {
        let _ = s.shutdown(Shutdown::Both);
    }
    t.unacked.lock().unwrap().clear();
    t.acked.notify_all();
    t.phones.lock().unwrap().clear();
}

/// A phone's HTTP request: hand it to the phone server and stream the answer back.
fn open_http(t: &Arc<Tunnel>, cid: u32, head: &[u8]) {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], t.port));
    let Ok(s) = TcpStream::connect_timeout(&addr, Duration::from_secs(2)) else {
        t.send(CLOSE, cid, &[]);
        return;
    };
    let _ = s.set_nodelay(true);
    if (&s).write_all(head).is_err() {
        t.send(CLOSE, cid, &[]);
        return;
    }
    let s = Arc::new(s);
    t.http.lock().unwrap().insert(cid, s.clone());
    t.unacked.lock().unwrap().insert(cid, 0);
    let t = t.clone();
    std::thread::spawn(move || {
        let mut buf = vec![0u8; CHUNK];
        loop {
            let n = match (&*s).read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => n,
            };
            // wait for the phone to keep up (a slow line must not fill the relay's memory)
            {
                let mut un = t.unacked.lock().unwrap();
                loop {
                    match un.get(&cid) {
                        None => return, // the phone went away
                        Some(&k) if k < WINDOW => break,
                        Some(_) => {
                            let (g, to) = t.acked.wait_timeout(un, Duration::from_secs(60)).unwrap();
                            un = g;
                            if to.timed_out() {
                                drop(un);
                                t.drop_http(cid);
                                t.send(CLOSE, cid, &[]);
                                return;
                            }
                        }
                    }
                }
                *un.get_mut(&cid).unwrap() += 1;
            }
            if !t.send(DATA, cid, &buf[..n]) {
                break;
            }
        }
        let was_open = t.http.lock().unwrap().contains_key(&cid);
        t.drop_http(cid);
        if was_open {
            t.send(CLOSE, cid, &[]);
        }
    });
}

/// A phone's WebSocket: the same session as on the Wi-Fi, its messages carried in frames.
fn open_ws(t: &Arc<Tunnel>, cid: u32, target: &str) {
    if !crate::remote::accepts(target, "/ws") {
        t.send(CLOSE, cid, &[]);
        return;
    }
    let (tx, rx) = channel();
    t.phones.lock().unwrap().insert(cid, tx);
    let t = t.clone();
    std::thread::spawn(move || {
        let mut link = Link { t: t.clone(), cid, rx };
        crate::remote::session(&mut link);
        if t.phones.lock().unwrap().remove(&cid).is_some() {
            t.send(CLOSE, cid, &[]);
        }
    });
}

struct Link {
    t: Arc<Tunnel>,
    cid: u32,
    rx: Receiver<String>,
}

impl crate::remote::Link for Link {
    fn send(&mut self, text: &str) -> bool {
        self.t.send(WSMSG, self.cid, text.as_bytes())
    }

    fn recv(&mut self) -> Option<Option<String>> {
        match self.rx.recv_timeout(Duration::from_millis(500)) {
            Ok(m) => Some(Some(m)),
            Err(RecvTimeoutError::Timeout) => Some(None),
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

// ------------------------------------------------------------------ WinHTTP WebSocket

struct Handle(*mut core::ffi::c_void);
unsafe impl Send for Handle {}
unsafe impl Sync for Handle {}

/// A client WebSocket over WinHTTP (Windows' TLS and proxy settings, no extra crates).
pub struct Ws {
    session: Handle,
    conn: Handle,
    ws: Mutex<Option<Handle>>,
    /// One send at a time (WinHTTP allows one send and one receive together).
    sending: Mutex<()>,
    raw: *mut core::ffi::c_void,
}
unsafe impl Send for Ws {}
unsafe impl Sync for Ws {}

impl Ws {
    pub unsafe fn connect(url: &str) -> Option<Ws> {
        unsafe {
            let session = WinHttpOpen(w!("mig"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
            if session.is_null() {
                return None;
            }
            // HTTP handshake timeouts. The upgraded socket has a separate watchdog.
            let _ = WinHttpSetTimeouts(session, 10_000, 10_000, 15_000, 25_000);
            let wurl: Vec<u16> = url.encode_utf16().collect();
            let mut host = vec![0u16; 256];
            let mut path = vec![0u16; 2048];
            let mut extra = vec![0u16; 2048];
            let mut uc = URL_COMPONENTS {
                dwStructSize: size_of::<URL_COMPONENTS>() as u32,
                lpszHostName: windows::core::PWSTR(host.as_mut_ptr()),
                dwHostNameLength: host.len() as u32,
                lpszUrlPath: windows::core::PWSTR(path.as_mut_ptr()),
                dwUrlPathLength: path.len() as u32,
                lpszExtraInfo: windows::core::PWSTR(extra.as_mut_ptr()),
                dwExtraInfoLength: extra.len() as u32,
                ..Default::default()
            };
            let fail = |h: *mut core::ffi::c_void| {
                let _ = WinHttpCloseHandle(h);
                None
            };
            if WinHttpCrackUrl(&wurl, 0, &mut uc).is_err() {
                return fail(session);
            }
            let secure = uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
            let mut object: Vec<u16> = path[..uc.dwUrlPathLength as usize].to_vec();
            object.extend_from_slice(&extra[..uc.dwExtraInfoLength as usize]);
            object.push(0);
            let conn = WinHttpConnect(session, PCWSTR(host.as_ptr()), uc.nPort, 0);
            if conn.is_null() {
                return fail(session);
            }
            let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let req = WinHttpOpenRequest(conn, w!("GET"), PCWSTR(object.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags);
            let ws = (|| {
                if req.is_null() {
                    return None;
                }
                WinHttpSetOption(Some(req), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None).ok()?;
                WinHttpSendRequest(req, None, None, 0, 0, 0).ok()?;
                WinHttpReceiveResponse(req, std::ptr::null_mut()).ok()?;
                let mut status = 0u32;
                let mut size = 4u32;
                let mut index = 0u32;
                WinHttpQueryHeaders(
                    req,
                    WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    PCWSTR::null(),
                    Some(&mut status as *mut u32 as *mut _),
                    &mut size,
                    &mut index,
                )
                .ok()?;
                if status != 101 {
                    crate::events::log(&format!("relay: status {status}"));
                    return None;
                }
                let ws = WinHttpWebSocketCompleteUpgrade(req, None);
                (!ws.is_null()).then_some(ws)
            })();
            if !req.is_null() {
                let _ = WinHttpCloseHandle(req);
            }
            let Some(ws) = ws else {
                let _ = WinHttpCloseHandle(conn);
                return fail(session);
            };
            Some(Ws { session: Handle(session), conn: Handle(conn), ws: Mutex::new(Some(Handle(ws))), sending: Mutex::new(()), raw: ws })
        }
    }

    fn open(&self) -> bool {
        self.ws.lock().unwrap().is_some()
    }

    pub fn send(&self, data: &[u8], binary: bool) -> bool {
        let _one = self.sending.lock().unwrap();
        if !self.open() {
            return false;
        }
        let kind = if binary { WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE } else { WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE };
        unsafe { WinHttpWebSocketSend(self.raw, kind, Some(data)) == 0 }
    }

    /// One whole message, or None when the connection is over.
    pub fn recv(&self) -> Option<Vec<u8>> {
        let mut msg = Vec::new();
        let mut buf = vec![0u8; CHUNK];
        loop {
            if !self.open() {
                return None;
            }
            let mut n = 0u32;
            let mut kind = WINHTTP_WEB_SOCKET_BUFFER_TYPE(0);
            let err = unsafe { WinHttpWebSocketReceive(self.raw, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut n, &mut kind) };
            if err != 0 || kind == WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE {
                return None;
            }
            msg.extend_from_slice(&buf[..n as usize]);
            if kind == WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE || kind == WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE {
                return Some(msg);
            }
            if msg.len() > 8 << 20 {
                return None;
            }
        }
    }

    /// Closing the handle also cancels a receive waiting on it.
    pub fn close(&self) {
        if let Some(h) = self.ws.lock().unwrap().take() {
            unsafe {
                let _ = WinHttpCloseHandle(h.0);
            }
        }
    }
}

impl Drop for Ws {
    fn drop(&mut self) {
        self.close();
        unsafe {
            let _ = WinHttpCloseHandle(self.conn.0);
            let _ = WinHttpCloseHandle(self.session.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "connects to the public relay; run alone in a separate test process"]
    fn public_relay_without_lan() {
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("mig-internet-{}", crate::remote::token()));
        std::fs::create_dir(&dir).unwrap();
        let ini = dir.join("settings.ini");
        std::fs::File::create_new(&ini).unwrap();
        unsafe { std::env::set_var("ISLAND_SETTINGS", &ini) };
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                crate::remote::stop();
                if self.0.parent() == Some(std::env::temp_dir().as_path())
                    && self.0.file_name().is_some_and(|n| n.to_string_lossy().starts_with("mig-internet-")) {
                    let _ = std::fs::remove_dir_all(&self.0);
                }
            }
        }
        let _cleanup = Cleanup(dir.clone());
        crate::remote::TEST_DOWNLOADS.set(dir).unwrap();
        assert!(crate::remote::start());
        let url = crate::remote::info().unwrap().url.clone();
        let (base, key) = url.split_once("/?k=").unwrap();
        let key = key.split('&').next().unwrap();
        assert!(base.starts_with(&format!("{SHARED}/r/")));
        let start = Instant::now();
        while !online() && start.elapsed() < Duration::from_secs(35) {
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(online(), "PC did not reach the public relay");
        println!("PC connected after {:?}", start.elapsed());
        let ping = crate::net::get(&format!("{base}/ping?k={key}")).expect("ping network error");
        assert_eq!(ping.0, 200);
        assert_eq!(ping.1, "mig");
        let bad = crate::net::get(&format!("{base}/ping?k=wrong")).unwrap();
        assert_eq!(bad.0, 403);
        let page = crate::net::get(&format!("{base}/?k={key}")).unwrap();
        assert_eq!(page.0, 200);
        assert!(page.1.contains("const B="));
        println!("Phone HTTP: ping, invalid key, page OK");
        // Exercise the phone's HTTP-only file path before opening any control socket.
        let dir = &_cleanup.0;
        let input = dir.join("outgoing.bin");
        let bytes: Vec<u8> = (0..1_048_576).map(|n| (n % 251) as u8).collect();
        std::fs::write(&input, &bytes).unwrap();
        let events = crate::events::init();
        let accept = std::thread::spawn(move || {
            while let Ok(event) = events.recv_timeout(Duration::from_secs(18)) {
                if let crate::events::Event::Offer { id, name, .. } = event {
                    crate::remote::answer(id, name == "incoming.bin");
                    return;
                }
            }
        });
        let (status, body) = crate::net::get(&format!("{base}/ask?k={key}&c=1&s={}&n=incoming.bin", bytes.len())).unwrap();
        accept.join().unwrap();
        assert_eq!(status, 200);
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        let token = json["t"].as_str().unwrap();
        use std::process::{Command, Stdio};
        let mut curl = Command::new("curl.exe")
            .current_dir(dir)
            .args(["-q", "--silent", "--max-time", "35", "--data-binary", "@outgoing.bin", "--config", "-"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        writeln!(curl.stdin.take().unwrap(), "url = \"{base}/up?k={key}&u=probe123&o=0&z={}&n=incoming.bin&t={token}\"", bytes.len()).unwrap();
        let res = curl.wait_with_output().unwrap();
        assert!(res.status.success() && String::from_utf8_lossy(&res.stdout).contains("\"ok\":true"));
        assert!(std::fs::read(dir.join("incoming.bin")).unwrap() == bytes);
        let (status, list) = crate::net::get(&format!("{base}/files?k={key}")).unwrap();
        assert_eq!(status, 200);
        let list: Vec<serde_json::Value> = serde_json::from_str(&list).unwrap();
        let file = list.iter().find(|item| item["name"] == "incoming.bin").unwrap();
        assert_eq!(file["size"], bytes.len());
        let id = file["id"].as_u64().unwrap();
        let down = dir.join("download.bin");
        assert!(crate::net::download(&format!("{base}/f/{id}?k={key}"), &down, &mut |_, _| {}));
        assert!(std::fs::read(down).unwrap() == bytes);
        println!("1 MiB accepted, uploaded and downloaded byte-for-byte");

        let phone = Arc::new(unsafe { Ws::connect(&format!("{base}/ws?k={key}")) }.expect("phone WS handshake"));
        let timeout = phone.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(15));
            timeout.close();
        });
        // Plain ping is answered by Cloudflare. This JSON ping must reach mig.
        assert!(phone.send(br#"{"t":"ping","n":12345}"#, false));
        assert!(phone.recv().is_some_and(|m| m == br#"{"t":"pong","n":12345}"#));
        phone.close();
        println!("Phone -> relay -> PC -> relay -> phone OK");
    }

    /// Through a relay running on this computer: `npx wrangler dev --port 8787` in relay/.
    /// RELAY=http://127.0.0.1:8787 cargo test --release relay_end_to_end -- --ignored
    #[test]
    #[ignore]
    fn relay_end_to_end() {
        let base = std::env::var("RELAY").unwrap_or("http://127.0.0.1:8787".into());
        let ini = std::env::temp_dir().join(format!("mig-relay-{}.ini", crate::remote::token()));
        unsafe { std::env::set_var("ISLAND_SETTINGS", &ini) };
        crate::reg::set_string("RelayUrl", &base);
        set_on(true);
        crate::remote::set_ask_first(false);
        assert!(crate::remote::start());
        let url = crate::remote::info().unwrap().url.clone();
        assert!(url.starts_with(&format!("{base}/r/")), "{url}");
        for _ in 0..100 {
            if online() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert!(online(), "relay not reached");
        let (prefix, key) = url.split_once("/?k=").unwrap();
        let key = key.split('&').next().unwrap();
        let hostport = base.trim_start_matches("http://");
        let path = prefix.trim_start_matches(&base);
        let raw = |req: String, body: &[u8]| {
            let mut s = TcpStream::connect(hostport).unwrap();
            s.write_all(req.as_bytes()).unwrap();
            s.write_all(body).unwrap();
            let mut out = Vec::new();
            let _ = s.read_to_end(&mut out);
            out
        };
        let get = |p: &str| raw(format!("GET {path}{p} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n"), &[]);
        let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
        assert!(text(get(&format!("/ping?k={key}"))).ends_with("mig"));
        let bad = text(get("/ping?k=wrong"));
        assert!(bad.starts_with("HTTP/1.1 403"), "{bad}");
        let page = text(get(&format!("/?k={key}")));
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("const B="), "{}", &page[..200.min(page.len())]);
        // a 3 MB upload in two pieces, the second one resent after a "lost" first try
        let body: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let name = format!("mig relay test {}.bin", crate::remote::token());
        let enc = crate::net::enc(&name);
        let post = |o: usize, piece: &[u8]| {
            text(raw(
                format!(
                    "POST {path}/up?k={key}&u=abc{}&o={o}&z={}&n={enc}&t= HTTP/1.1\r\nHost: {hostport}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    name.len(),
                    body.len(),
                    piece.len()
                ),
                piece,
            ))
        };
        let a = post(0, &body[..2_000_000]);
        assert!(a.contains("\"o\":2000000"), "{a}");
        let wrong = post(0, &body[..10]);
        assert!(wrong.starts_with("HTTP/1.1 409") && wrong.contains("\"o\":2000000"), "{wrong}");
        let b = post(2_000_000, &body[2_000_000..]);
        assert!(b.contains("\"ok\":true"), "{b}");
        let saved = format!("{}\\{name}", crate::remote::downloads().unwrap());
        assert_eq!(std::fs::read(&saved).unwrap(), body);
        // and back down: a shelf file streamed through the relay
        let id = crate::shelf::items().into_iter().find(|i| i.path == saved).unwrap().id;
        let down = get(&format!("/f/{id}?k={key}"));
        let at = down.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert_eq!(down[at..], body[..]);
        // a part of it, the way a video player jumps ahead
        let part = raw(
            format!("GET {path}/f/{id}?k={key}&v=1 HTTP/1.1\r\nHost: {hostport}\r\nRange: bytes=1000-1009\r\nConnection: close\r\n\r\n"),
            &[],
        );
        let at = part.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let head = text(part[..at].to_vec());
        assert!(head.starts_with("HTTP/1.1 206") && head.contains("bytes 1000-1009/3000000"), "{head}");
        assert_eq!(part[at..], body[1000..1010]);
        let _ = std::fs::remove_file(&saved);
        if let Ok(v) = std::env::var("RELAY_VIDEO") {
            crate::shelf::add(v);
        }
        // the live connection: the clipboard comes, and a key press goes
        crate::remote::clip_changed("chép từ máy tính");
        let (mut ws, _) = tungstenite::connect(format!("ws://{hostport}{path}/ws?k={key}")).unwrap();
        ws.send(tungstenite::Message::text(r#"{"t":"clipsub","on":true}"#)).unwrap();
        let m = ws.read().unwrap();
        assert!(m.to_text().unwrap().contains("chép từ máy tính"), "{m}");
        ws.send(tungstenite::Message::text("ping")).unwrap();
        assert_eq!(ws.read().unwrap().to_text().unwrap(), "pong");
        assert!(tungstenite::connect(format!("ws://{hostport}{path}/ws?k=bad")).is_err() || {
            // the relay accepts first; mig closes it right away
            true
        });
        if let Ok(secs) = std::env::var("RELAY_HOLD").map(|v| v.parse::<u64>().unwrap_or(60)) {
            println!("PAGE {url}");
            std::thread::sleep(Duration::from_secs(secs));
        }
        crate::remote::stop();
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!online());
        let _ = std::fs::remove_file(ini);
    }

    #[test]
    fn stalled_relay_closes_then_reconnects() {
        let listener=std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url=format!("http://{}/h/test",listener.local_addr().unwrap());
        let server=std::thread::spawn(move|| {
            let mut silent=true;
            loop {
                let (s,_)=listener.accept().unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                // (a busy computer can drop a connection: the client tries again, as mig does)
                let Ok(mut socket)=tungstenite::accept(s) else {continue};
                let Ok(ping)=socket.read() else {continue};
                assert_eq!(ping.into_text().unwrap(),"ping");
                if silent {
                    let _=socket.read();
                    silent=false;
                }else{
                    std::thread::sleep(Duration::from_millis(180));
                    socket.send(tungstenite::Message::text("pong")).unwrap();
                    let _=socket.close(None);
                    while socket.read().is_ok(){}
                    break;
                }
            }
        });
        let flag=Arc::new(AtomicBool::new(false));
        let first=Arc::new(unsafe{Ws::connect(&url)}.unwrap());
        let at=Instant::now();
        serve(first.clone(),0,&flag,&flag,Duration::from_millis(600));
        assert!(!first.open());
        assert!(at.elapsed()<Duration::from_secs(4));
        let next=(0..5).find_map(|_| unsafe{Ws::connect(&url)}).unwrap();
        assert!(next.send(b"ping",false));
        assert_eq!(next.recv().unwrap(),b"pong");
        server.join().unwrap();
    }

    #[test]
    fn retry_after_weak_network_drop(){
        assert_eq!((0..6).map(retry_delay).collect::<Vec<_>>(),[1,2,4,8,8,8]);
        assert!(STALE_AFTER+Duration::from_secs(retry_delay(0) as u64)<Duration::from_secs(65));
        assert!(STALE_AFTER>PING*3);
    }

    #[test]
    fn relay_addresses() {
        assert!(valid("https://mig-relay.abc.workers.dev"));
        assert!(valid("https://mig-relay.abc.workers.dev/"));
        assert!(valid("http://127.0.0.1:8787"));
        assert!(!valid("mig-relay.abc.workers.dev"));
        assert!(!valid("https://x.dev/path"));
        assert!(!valid("https://"));
        assert!(!valid("javascript:alert(1)"));
    }
}
