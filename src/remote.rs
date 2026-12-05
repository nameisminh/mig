//! Phone remote: a tiny web server on the local network. Scan the QR code in the island,
//! and the phone gets a touchpad, a keyboard box, media keys and the shelf files to download.
//! Off by default; every start makes a new random key that the phone must present.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};

use crate::{input, shelf};

pub struct Info {
    pub url: String,
    pub qr: Vec<bool>,
    pub qr_size: usize,
    stop: Arc<AtomicBool>,
}

static SERVER: Mutex<Option<Arc<Info>>> = Mutex::new(None);
static CLIENTS: AtomicUsize = AtomicUsize::new(0);

pub fn info() -> Option<Arc<Info>> {
    SERVER.lock().unwrap().clone()
}

pub fn clients() -> usize {
    CLIENTS.load(Ordering::Relaxed)
}

pub fn stop() {
    if let Some(i) = SERVER.lock().unwrap().take() {
        i.stop.store(true, Ordering::Relaxed);
    }
}

pub fn start() -> bool {
    if info().is_some() {
        return true;
    }
    let Some(ip) = lan_ip() else { return false };
    let Some((listener, port)) = (8765..8785).find_map(|p| TcpListener::bind(("0.0.0.0", p)).ok().map(|l| (l, p))) else {
        return false;
    };
    let key = token();
    let url = format!("http://{ip}:{port}/?k={key}");
    crate::events::log(&format!("remote: {url}"));
    let (qr, qr_size) = qr(&url);
    let stop = Arc::new(AtomicBool::new(false));
    let info = Arc::new(Info { url, qr, qr_size, stop: stop.clone() });
    *SERVER.lock().unwrap() = Some(info);
    let _ = listener.set_nonblocking(true);
    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            match listener.accept() {
                Ok((s, _)) => {
                    let key = key.clone();
                    let stop = stop.clone();
                    std::thread::spawn(move || {
                        let _ = s.set_nonblocking(false);
                        handle(s, &key, &stop);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(120)),
            }
        }
    });
    true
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

fn query_key(target: &str) -> Option<&str> {
    let q = target.split_once('?')?.1;
    q.split('&').find_map(|kv| kv.strip_prefix("k="))
}

fn handle(mut s: TcpStream, key: &str, stop: &AtomicBool) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
    // Peek the request line to route; the WebSocket handshake reads the request itself.
    let mut peek = [0u8; 1024];
    let n = s.peek(&mut peek).unwrap_or(0);
    let head = String::from_utf8_lossy(&peek[..n]).into_owned();
    let target = head.split_whitespace().nth(1).unwrap_or("/").to_string();
    let path = target.split('?').next().unwrap_or("/");
    if query_key(&target) != Some(key) {
        return respond(&mut s, "403 Forbidden", "text/plain", b"forbidden", None);
    }
    if path == "/ws" {
        let _ = s.set_read_timeout(Some(Duration::from_millis(500)));
        let Ok(mut ws) = tungstenite::accept(s) else { return };
        CLIENTS.fetch_add(1, Ordering::Relaxed);
        crate::events::emit(crate::events::Event::Phone(true));
        while !stop.load(Ordering::Relaxed) {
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
    loop {
        line.clear();
        if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" || line == "\n" {
            break;
        }
    }
    if path == "/" {
        let page = PAGE.replace("{{LANG}}", if crate::i18n::is_vi() { "vi" } else { "en" });
        respond(&mut s, "200 OK", "text/html; charset=utf-8", page.as_bytes(), None);
    } else if path == "/files" {
        let list: Vec<serde_json::Value> = shelf::items()
            .iter()
            .map(|i| serde_json::json!({"id": i.id, "name": i.name, "size": i.size}))
            .collect();
        let body = serde_json::to_vec(&list).unwrap_or_default();
        respond(&mut s, "200 OK", "application/json", &body, None);
    } else if let Some(id) = path.strip_prefix("/f/").and_then(|x| x.parse::<u32>().ok()) {
        match shelf::get(id).and_then(|i| std::fs::File::open(&i.path).ok().map(|f| (i, f))) {
            Some((item, mut f)) => {
                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                let name: String = item.name.chars().map(|c| if c == '"' || c.is_control() { '_' } else { c }).collect();
                let ascii: String = name.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {len}\r\n\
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
            None => respond(&mut s, "404 Not Found", "text/plain", b"not found", None),
        }
    } else {
        respond(&mut s, "404 Not Found", "text/plain", b"not found", None);
    }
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

const PAGE: &str = r##"<!doctype html><html><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no">
<meta name="theme-color" content="#000"><title>Island Remote</title>
<style>
*{box-sizing:border-box;-webkit-tap-highlight-color:transparent;-webkit-user-select:none;user-select:none}
html,body{margin:0;background:#000;color:#fff;font:15px -apple-system,system-ui,Segoe UI,Roboto,sans-serif;overscroll-behavior:none}
body{padding:max(12px,env(safe-area-inset-top)) 12px max(12px,env(safe-area-inset-bottom));display:flex;flex-direction:column;gap:10px;min-height:100dvh}
#st{font-size:12px;opacity:.55;text-align:center}
#pad{flex:1;min-height:42dvh;border-radius:22px;background:#1c1c1e;touch-action:none;display:flex;align-items:center;justify-content:center;color:#555;font-size:13px}
.row{display:flex;gap:8px}.row>*{flex:1}
button{border:0;border-radius:14px;background:#2c2c2e;color:#fff;font:inherit;padding:13px 4px;touch-action:manipulation}
button:active{background:#48484a}
input{flex:4;border:0;border-radius:14px;background:#1c1c1e;color:#fff;font:inherit;padding:12px 14px;-webkit-user-select:text;user-select:text}
h3{margin:6px 2px 0;font-size:13px;font-weight:600;opacity:.6}
a.f{display:flex;justify-content:space-between;gap:8px;padding:12px 14px;border-radius:14px;background:#1c1c1e;color:#fff;text-decoration:none}
a.f span:last-child{opacity:.5;font-size:13px;white-space:nowrap}
</style></head><body>
<div id="st"></div>
<div id="pad"></div>
<div class="row"><button data-c="0" id="lc"></button><button data-c="1" id="rc"></button></div>
<div class="row"><input id="tx" autocomplete="off" autocapitalize="off"><button id="send" style="flex:1.4"></button></div>
<div class="row"><button data-k="back">⌫</button><button data-k="enter">⏎</button><button data-k="esc">Esc</button><button data-k="tab">Tab</button><button data-k="alttab">Alt⇥</button></div>
<div class="row"><button data-k="left">◀</button><button data-k="up">▲</button><button data-k="down">▼</button><button data-k="right">▶</button><button data-k="space">␣</button></div>
<div class="row"><button data-k="prev">⏮</button><button data-k="play">⏯</button><button data-k="next">⏭</button><button data-k="voldown">🔉</button><button data-k="volup">🔊</button><button data-k="mute">🔇</button></div>
<h3 id="fh"></h3><div id="files" style="display:flex;flex-direction:column;gap:6px"></div>
<script>
const L={en:{on:"Connected",off:"Reconnecting…",pad:"Touchpad · tap to click · 2 fingers to scroll",lc:"Left click",rc:"Right click",send:"Send",ph:"Type here…",fh:"Files on the island shelf",nf:"Drop files on the island to send them here"},
vi:{on:"Đã kết nối",off:"Đang kết nối lại…",pad:"Bàn di chuột · chạm để click · 2 ngón để cuộn",lc:"Chuột trái",rc:"Chuột phải",send:"Gửi",ph:"Nhập chữ…",fh:"File trên kệ của island",nf:"Thả file vào island để gửi sang đây"}}["{{LANG}}"];
const K=new URLSearchParams(location.search).get("k");const $=id=>document.getElementById(id);
$("pad").textContent=L.pad;$("lc").textContent=L.lc;$("rc").textContent=L.rc;$("send").textContent=L.send;$("tx").placeholder=L.ph;$("fh").textContent=L.fh;
let ws;function conn(){ws=new WebSocket(`ws://${location.host}/ws?k=${K}`);ws.onopen=()=>$("st").textContent=L.on;ws.onclose=()=>{$("st").textContent=L.off;setTimeout(conn,1500)}}conn();
const S=o=>{if(ws&&ws.readyState==1)ws.send(JSON.stringify(o))};
document.querySelectorAll("[data-k]").forEach(b=>b.onclick=()=>S({t:"key",k:b.dataset.k}));
document.querySelectorAll("[data-c]").forEach(b=>b.onclick=()=>S({t:"click",b:+b.dataset.c}));
$("send").onclick=()=>{const v=$("tx").value;if(v){S({t:"text",s:v});$("tx").value=""}};
$("tx").onkeydown=e=>{if(e.key=="Enter"){$("send").onclick();S({t:"key",k:"enter"})}};
const pad=$("pad");let pts=new Map(),moved=0,t0=0,acc=[0,0],sacc=0;
pad.onpointerdown=e=>{pad.setPointerCapture(e.pointerId);pts.set(e.pointerId,[e.clientX,e.clientY]);if(pts.size==1){moved=0;t0=Date.now()}};
pad.onpointermove=e=>{const p=pts.get(e.pointerId);if(!p)return;const dx=e.clientX-p[0],dy=e.clientY-p[1];pts.set(e.pointerId,[e.clientX,e.clientY]);moved+=Math.abs(dx)+Math.abs(dy);
 if(pts.size>=2){sacc+=dy;if(Math.abs(sacc)>=4){S({t:"scroll",y:Math.round(sacc*-6)});sacc=0}return}
 const sp=Math.hypot(dx,dy),g=sp>12?2.6:sp>5?1.9:1.3;acc[0]+=dx*g;acc[1]+=dy*g;const mx=Math.trunc(acc[0]),my=Math.trunc(acc[1]);if(mx||my){S({t:"move",x:mx,y:my});acc[0]-=mx;acc[1]-=my}};
pad.onpointerup=pad.onpointercancel=e=>{const n=pts.size;pts.delete(e.pointerId);if(n==1&&moved<8&&Date.now()-t0<300)S({t:"click",b:0});if(n==2&&moved<10&&Date.now()-t0<300)S({t:"click",b:1})};
function sz(b){return b>1e9?(b/1e9).toFixed(1)+" GB":b>1e6?(b/1e6).toFixed(1)+" MB":Math.max(1,Math.round(b/1e3))+" KB"}
async function files(){try{const r=await fetch(`/files?k=${K}`);const l=await r.json();const box=$("files");box.innerHTML="";
 if(!l.length){const d=document.createElement("div");d.style.cssText="opacity:.4;font-size:13px;padding:4px 2px";d.textContent=L.nf;box.appendChild(d)}
 for(const f of l){const a=document.createElement("a");a.className="f";a.href=`/f/${f.id}?k=${K}`;a.download=f.name;const n=document.createElement("span");n.textContent=f.name;const s=document.createElement("span");s.textContent=sz(f.size);a.append(n,s);box.appendChild(a)}}catch(e){}}
files();setInterval(files,4000);
</script></body></html>"##;
