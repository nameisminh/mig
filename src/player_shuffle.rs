//! Shuffle routes for the media worker. A successful send alone isn't a state change.
use super::{Session, app_id};
use std::{
    io::ErrorKind,
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};
use tungstenite::{Message, WebSocket};
type Socket = WebSocket<TcpStream>;
const ENDPOINT: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST), 26540);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    Pending,
    On,
    Off,
    NeedRemote,
    Unavailable,
    Sent,
}
impl Notice {
    pub fn text(self) -> &'static str {
        use crate::i18n::tr;
        match self {
            Self::Pending => tr("Switching…", "Đang đổi…"),
            Self::On => tr("Shuffle on", "Đã bật trộn bài"),
            Self::Off => tr("Shuffle off", "Đã tắt trộn bài"),
            Self::NeedRemote => tr("Reopen ytm-rs · Stream Deck", "Mở lại ytm-rs · Stream Deck"),
            Self::Unavailable => tr("Player can't shuffle", "Trình phát chưa hỗ trợ"),
            Self::Sent => tr("Shuffle requested", "Đã gửi lệnh trộn bài"),
        }
    }
}
static NOTICE: std::sync::Mutex<Option<(Notice, Instant)>> = std::sync::Mutex::new(None);
pub fn feedback(n: Notice) {
    *NOTICE.lock().unwrap() = Some((n, Instant::now()));
    crate::events::emit(crate::events::Event::Redraw);
}
pub fn notice() -> Option<Notice> {
    NOTICE
        .lock()
        .unwrap()
        .filter(|(_, at)| at.elapsed() < Duration::from_millis(2400))
        .map(|v| v.0)
}
pub(super) fn is_ytm(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.contains("ytm-rs") || id.contains("ytm_rs") || id == "yt music"
}
#[derive(Debug, PartialEq)]
struct State {
    title: String,
    on: bool,
    /// whole seconds into the song, told every second
    position: Option<u32>,
}
fn parse(msg: Message) -> Option<State> {
    let v: serde_json::Value = serde_json::from_str(msg.to_text().ok()?).ok()?;
    Some(State {
        title: v.get("title")?.as_str()?.to_owned(),
        on: v.get("shuffle")?.as_bool()?,
        position: v.get("position").and_then(|p| p.as_f64()).map(|p| p as u32),
    })
}
fn connect(addr: SocketAddr) -> Option<Socket> {
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_millis(150)).ok()?;
    let limit = Some(Duration::from_millis(450));
    tcp.set_read_timeout(limit).ok()?;
    tcp.set_write_timeout(limit).ok()?;
    let config = tungstenite::protocol::WebSocketConfig::default()
        .max_message_size(Some(1 << 20)) // (the queue comes along, 50 songs)
        .max_frame_size(Some(1 << 20));
    let (ws, _) =
        tungstenite::client::client_with_config(format!("ws://{addr}/"), tcp, Some(config)).ok()?;
    Some(ws)
}
fn toggle(addr: SocketAddr, title: &str) -> Notice {
    // A fresh connection gives us a snapshot immediately before the toggle.
    let Some(mut ws) = connect(addr) else {
        return Notice::NeedRemote;
    };
    let Some(before) = ws.read().ok().and_then(parse) else {
        return Notice::Unavailable;
    };
    if title.trim().is_empty() || before.title.trim() != title.trim() {
        return Notice::Unavailable;
    }
    if ws.send(Message::text(r#"{"cmd":"shuffle"}"#)).is_err() {
        return Notice::Unavailable;
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(900) {
        let Ok(msg) = ws.read() else { break };
        if let Some(now) = parse(msg) {
            if now.title != before.title {
                break;
            }
            if now.on != before.on {
                return if now.on { Notice::On } else { Notice::Off };
            }
        }
    }
    Notice::Sent
}

/// Where the song is, finer than the whole seconds ytm-rs tells: each new one says the song passed
/// it since the last look, and mig's own count is kept inside that.
struct Spot {
    told: u32,
    pos: f64,
    at: Instant,
    playing: bool,
}
impl Spot {
    fn now(&self, now: Instant) -> f64 {
        let run = if self.playing { (now - self.at).as_secs_f64() } else { 0.0 };
        // (no next second in time: it is loading, and the count waits)
        (self.pos + run).min(self.told as f64 + 1.7)
    }
    /// `told` was read just now; the last look was `gap` seconds ago.
    fn hear(old: Option<&Self>, told: u32, gap: f64, playing: bool, now: Instant) -> Self {
        let t = told as f64;
        let gap = if old.is_some_and(|o| o.told == told) { 1.0 } else { gap.min(1.0) };
        let pos = old.map_or(t + gap / 2.0, |o| o.now(now)).clamp(t, t + gap);
        Self { told, pos, at: now, playing }
    }
}

#[derive(Default)]
pub struct Watch {
    spot: Option<Spot>,
    looked: Option<Instant>,
    link: Option<Socket>,
    last: Option<State>,
    attempt: Option<Instant>,
}
impl Watch {
    pub fn read(&mut self, id: &str, title: &str) -> Option<bool> {
        if !is_ytm(id) {
            *self = Self::default();
            return None;
        }
        if self.link.is_none() {
            if self
                .attempt
                .is_some_and(|a| a.elapsed() < Duration::from_secs(4))
            {
                return None;
            }
            self.attempt = Some(Instant::now());
            let ws = connect(ENDPOINT)?;
            ws.get_ref().set_nonblocking(true).ok()?;
            self.link = Some(ws);
        }
        let ws = self.link.as_mut()?;
        let now = Instant::now();
        let gap = self.looked.replace(now).map_or(1.0, |t| (now - t).as_secs_f64());
        for _ in 0..16 {
            match ws.read() {
                Ok(msg) => {
                    if let Some(s) = parse(msg) {
                        let same = self.last.as_ref().is_some_and(|l| l.title == s.title);
                        let playing = self.spot.as_ref().is_none_or(|p| p.playing);
                        self.spot = s.position.map(|p| Spot::hear(self.spot.as_ref().filter(|_| same), p, gap, playing, now));
                        self.last = Some(s);
                    }
                }
                Err(tungstenite::Error::Io(e)) if e.kind() == ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.link = None;
                    self.last = None;
                    self.spot = None;
                    return None;
                }
            }
        }
        self.last
            .as_ref()
            .filter(|s| s.title.trim() == title.trim())
            .map(|s| s.on)
    }
}
impl Watch {
    /// Seconds into this song, as ytm-rs itself counts them (after `read`).
    pub fn position(&mut self, title: &str, playing: bool) -> Option<f64> {
        self.last.as_ref().filter(|s| s.title.trim() == title.trim())?;
        let spot = self.spot.as_mut()?;
        let now = Instant::now();
        (spot.pos, spot.at, spot.playing) = (spot.now(now), now, playing);
        Some(spot.pos)
    }
}
pub fn request(s: &Session) -> Notice {
    let id = app_id(s);
    let Ok(props) = s.TryGetMediaPropertiesAsync().and_then(|p| p.join()) else {
        return Notice::Unavailable;
    };
    let title = props.Title().unwrap_or_default().to_string_lossy();
    if is_ytm(&id) {
        return toggle(ENDPOINT, &title);
    }
    let current = || {
        s.GetPlaybackInfo()
            .and_then(|info| info.IsShuffleActive())
            .and_then(|x| x.Value())
            .ok()
    };
    let Some(initial) = current() else {
        return if invoke_player(&id, &title) {
            Notice::Sent
        } else {
            Notice::Unavailable
        };
    };
    if s.TryChangeShuffleActiveAsync(!initial)
        .and_then(|p| p.join())
        .unwrap_or(false)
    {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_millis(60));
            if let Some(on) = current().filter(|&v| v != initial) {
                return if on { Notice::On } else { Notice::Off };
            }
        }
        return Notice::Sent;
    }
    if invoke_player(&id, &title) {
        Notice::Sent
    } else {
        Notice::Unavailable
    }
}

fn player_button(label: &str) -> bool {
    matches!(
        label.trim().to_lowercase().as_str(),
        "shuffle"
            | "shuffle queue"
            | "shuffle off"
            | "shuffle on"
            | "enable shuffle"
            | "disable shuffle"
            | "turn on shuffle"
            | "turn off shuffle"
            | "trộn bài"
            | "trộn danh sách phát"
            | "trộn hàng đợi"
            | "phát ngẫu nhiên"
            | "bật chế độ phát ngẫu nhiên"
            | "tắt chế độ phát ngẫu nhiên"
            | "bật phát ngẫu nhiên"
            | "tắt phát ngẫu nhiên"
    )
}
// Only consider a matching music window and a single visible shuffle control.
fn invoke_player(id: &str, title: &str) -> bool {
    use windows::Win32::{
        Foundation::{HWND, LPARAM},
        System::{Com::*, Variant::VARIANT},
        UI::{Accessibility::*, WindowsAndMessaging::*},
    };
    use windows::core::BOOL;
    let id = id.to_ascii_lowercase();
    let expected = if id.contains("spotify") {
        "spotify"
    } else if id.contains("msedge") || id.contains("microsoftedge") {
        "microsoft edge"
    } else if id.contains("chrome") {
        "google chrome"
    } else if id.contains("firefox") {
        "firefox"
    } else {
        return false;
    };
    if title.trim().is_empty() {
        return false;
    }
    unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() {
                (*(l.0 as *mut Vec<HWND>)).push(h);
            }
        }
        true.into()
    }
    unsafe {
        let mut windows: Vec<HWND> = Vec::new();
        let _ = EnumWindows(Some(collect), LPARAM(&mut windows as *mut _ as isize));
        let caption = |h| {
            let mut b = [0; 1024];
            let n = GetWindowTextW(h, &mut b) as usize;
            String::from_utf16_lossy(&b[..n]).to_lowercase()
        };
        let title = title.to_lowercase();
        let mut found = windows.into_iter().filter(|&h| {
            let name = caption(h);
            if !name.contains(&title) {
                return false;
            }
            if expected == "spotify" {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                crate::usage::exe_path(pid).is_some_and(|p| p.to_ascii_lowercase().ends_with("\\spotify.exe"))
            } else {
                name.contains(expected)
                    && (name.contains("youtube music")
                        || name.contains("spotify")
                        || name.contains(" - youtube"))
            }
        });
        let Some(h) = found.next() else { return false };
        if found.next().is_some() {
            return false;
        }
        let before = caption(h);
        let init = CoInitializeEx(None, COINIT_MULTITHREADED).is_ok();
        let result = (|| -> Option<()> {
            let ua: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let root = ua.ElementFromHandle(h).ok()?;
            let filter = ua
                .CreatePropertyCondition(
                    UIA_ControlTypePropertyId,
                    &VARIANT::from(UIA_ButtonControlTypeId.0),
                )
                .ok()?;
            let buttons = root.FindAll(TreeScope_Descendants, &filter).ok()?;
            let mut match_one = None;
            for i in 0..buttons.Length().ok()?.min(400) {
                let Ok(el) = buttons.GetElement(i) else {
                    continue;
                };
                if el
                    .CurrentName()
                    .is_ok_and(|s| player_button(&String::from_utf16_lossy(&s)))
                    && el.CurrentIsEnabled().ok()?.as_bool()
                    && !el.CurrentIsOffscreen().ok()?.as_bool()
                {
                    if match_one.is_some() {
                        return None;
                    }
                    match_one = Some(el);
                }
            }
            let button = match_one?;
            if before != caption(h) {
                return None;
            }
            button
                .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
                .ok()?
                .Invoke()
                .ok()
        })();
        if init {
            CoUninitialize();
        }
        result.is_some()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fake(initial: bool, wrong_track: bool) -> (SocketAddr, std::thread::JoinHandle<()>) {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let handle = std::thread::spawn(move || {
            let tcp = server.accept().unwrap().0;
            tcp.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut socket = tungstenite::accept(tcp).unwrap();
            let send = |flag: bool| {
                Message::text(serde_json::json!({"title":"Hills","shuffle":flag}).to_string())
            };
            socket.send(send(initial)).unwrap();
            if wrong_track {
                assert!(socket.read().is_err());
                return;
            }
            assert_eq!(
                socket.read().unwrap().to_text().unwrap(),
                r#"{"cmd":"shuffle"}"#
            );
            socket.send(send(initial)).unwrap();
            socket.send(send(!initial)).unwrap();
        });
        (addr, handle)
    }
    #[test]
    fn ytm_round_trip() {
        for (initial, wrong, expected) in [
            (false, false, Notice::On),
            (true, false, Notice::Off),
            (false, true, Notice::Unavailable),
        ] {
            let (addr, t) = fake(initial, wrong);
            assert_eq!(
                toggle(addr, if wrong { "Other" } else { "Hills" }),
                expected
            );
            t.join().unwrap();
        }
    }
    #[test]
    #[ignore = "requires ytm-rs with Stream Deck enabled"]
    fn live_snapshot() {
        let mut ws = connect(ENDPOINT).expect("Stream Deck unavailable");
        let state = parse(ws.read().unwrap()).expect("invalid snapshot");
        let mut watcher = Watch::default();
        for _ in 0..20 {
            if watcher.read("ytm-rs.exe", &state.title) == Some(state.on) {
                assert_eq!(watcher.read("msedge.exe", &state.title), None);
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("watcher did not synchronize");
    }
    #[test]
    fn whole_seconds_become_a_steady_clock() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        // the song is at ms / 1000 + 10; a new second is seen up to half a second late
        let mut spot = Spot::hear(None, 10, 1.0, true, at(300));
        for (ms, told) in [(1450, 11), (2000, 12), (3400, 13), (4100, 14), (5050, 15)] {
            spot = Spot::hear(Some(&spot), told, 0.5, true, at(ms));
        }
        assert!((spot.now(at(5500)) - 15.5).abs() < 0.1, "{}", spot.now(at(5500)));
        // loading: it waits; a jump is followed at once; a pause stands still
        assert_eq!(spot.now(at(20_000)), 16.7);
        let spot = Spot::hear(Some(&spot), 90, 0.5, false, at(20_100));
        assert!((90.0..=90.5).contains(&spot.pos) && spot.now(at(60_000)) == spot.pos);
    }
    #[test]
    #[ignore = "requires ytm-rs playing with Stream Deck enabled"]
    fn live_position() {
        let mut ws = connect(ENDPOINT).expect("Stream Deck unavailable");
        let title = parse(ws.read().unwrap()).unwrap().title;
        let mut watch = Watch::default();
        for i in 0..24 {
            watch.read("ytm-rs.exe", &title);
            let ours = watch.position(&title, true);
            if i > 14 && i % 3 == 0 { println!("mig {ours:?}, ytm-rs told {:?}", watch.last.as_ref().and_then(|l| l.position)); }
            std::thread::sleep(Duration::from_millis(520));
        }
    }
    #[test]
    fn identify_controls() {
        assert!(is_ytm("ytm-rs.exe"));
        assert!(!is_ytm("msedge.exe"));
        assert!(player_button("Trộn hàng đợi"));
        assert!(!player_button("Shuffle another playlist"));
    }
}
