use super::*;
struct Device {
    id: usize,
    name: &'static str,
    close: bool,
    armed: bool,
}
static DEVICES: Mutex<Vec<Device>> = Mutex::new(Vec::new());
static RING: AtomicUsize = AtomicUsize::new(0);
static SOCKETS: Mutex<Vec<(usize, TcpStream)>> = Mutex::new(Vec::new());
static HISTORY: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub(super) struct Guard(usize);
impl Drop for Guard {
    fn drop(&mut self) {
        SOCKETS.lock().unwrap().retain(|s| s.0 != self.0);
    }
}
pub(super) fn track(s: &TcpStream) -> std::io::Result<Guard> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    SOCKETS.lock().unwrap().push((id, s.try_clone()?));
    Ok(Guard(id))
}
pub(super) fn close_all() {
    GRANTS.lock().unwrap().clear();
    OFFERS.lock().unwrap().clear();
    REPLIES.lock().unwrap().clear();
    for (_, s) in SOCKETS.lock().unwrap().drain(..) {
        let _ = s.shutdown(std::net::Shutdown::Both);
    }
    DEVICES.lock().unwrap().clear();
    PHONE_POWER.lock().unwrap().clear();
}
pub(super) fn join(id: usize) -> usize {
    DEVICES.lock().unwrap().push(Device {
        id,
        name: "Web",
        close: false,
        armed: false,
    });
    RING.load(Ordering::Relaxed)
}
pub(super) fn leave(id: usize) {
    DEVICES.lock().unwrap().retain(|d| d.id != id);
}
pub(super) fn identify(id: usize, text: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else {
        return;
    };
    if let Some(d) = DEVICES.lock().unwrap().iter_mut().find(|d| d.id == id) {
        d.armed = v["ring"].as_bool().unwrap_or(false);
        d.name = match v["os"].as_str() {
            Some("Android") => "Android",
            Some("iOS") => "iOS",
            _ => "Web",
        };
    }
    crate::events::emit(crate::events::Event::Redraw);
}
pub fn devices() -> Vec<(usize, &'static str, bool)> {
    DEVICES
        .lock()
        .unwrap()
        .iter()
        .map(|d| (d.id, d.name, d.armed))
        .collect()
}
pub fn disconnect(id: usize) {
    if let Some(d) = DEVICES.lock().unwrap().iter_mut().find(|d| d.id == id) {
        d.close = true;
    }
}
pub fn ring() {
    RING.fetch_add(1, Ordering::Relaxed);
}
pub(super) fn poll(id: usize, seen: &mut usize, link: &mut dyn Link) -> bool {
    let (close, armed) = DEVICES
        .lock()
        .unwrap()
        .iter()
        .find(|d| d.id == id)
        .map_or((true, false), |d| (d.close, d.armed));
    if close {
        link.send(r#"{"t":"disconnect"}"#);
        return false;
    }
    let now = RING.load(Ordering::Relaxed);
    if now != *seen {
        *seen = now;
        return !armed || link.send(r#"{"t":"ring"}"#);
    }
    true
}
pub fn history() -> Vec<String> {
    if crate::extras::private() {
        Vec::new()
    } else {
        HISTORY.lock().unwrap().clone()
    }
}
pub(super) fn finished(name: &str, incoming: bool) {
    if crate::extras::private() {
        return;
    }
    let mut h = HISTORY.lock().unwrap();
    let file = name.rsplit(['/', '\\']).next().unwrap_or_default();
    h.insert(0, format!("{} {}", if incoming { "↓" } else { "↑" }, file));
    h.truncate(10);
    drop(h);
    if !incoming {
        progress(file, 1, 1, false);
    }
    crate::events::emit(crate::events::Event::Redraw);
}
pub(super) fn progress(name: &str, bytes: u64, total: u64, incoming: bool) {
    if total == 0 || crate::extras::private() {
        return;
    }
    crate::events::emit(crate::events::Event::Progress {
        kind: 0,
        name: name.into(),
        pct: Some((bytes as f32 / total as f32).min(1.)),
        detail: if incoming { "↓ mig" } else { "↑ mig" }.into(),
        done: bytes >= total,
        path: None,
    });
}

#[test]
fn ring_then_disconnect_one_session() {
    #[derive(Default)]
    struct Probe(Vec<String>);
    impl Link for Probe {
        fn send(&mut self, msg: &str) -> bool {
            self.0.push(msg.into());
            true
        }
        fn recv(&mut self) -> Option<Option<String>> {
            None
        }
    }
    let mut p = Probe::default();
    let id = usize::MAX - 1;
    let mut seen = join(id);
    assert!(poll(id, &mut seen, &mut p));
    ring();
    assert!(poll(id, &mut seen, &mut p));
    assert!(p.0.is_empty());
    identify(id, r#"{"t":"device","os":"Android","ring":true}"#);
    ring();
    assert!(poll(id, &mut seen, &mut p));
    assert!(poll(id, &mut seen, &mut p));
    disconnect(id);
    assert!(!poll(id, &mut seen, &mut p));
    assert_eq!(p.0, [r#"{"t":"ring"}"#, r#"{"t":"disconnect"}"#]);
    leave(id);
}
