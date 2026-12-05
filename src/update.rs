//! Update check: asks GitHub for the latest release of mig at start and twice a day, and
//! remembers it when it is newer than this build.

use std::sync::Mutex;
use std::time::Duration;

use crate::events::{Event, emit};

const LATEST: &str = "https://api.github.com/repos/nameisminh/mig/releases/latest";
pub const RELEASES: &str = "https://github.com/nameisminh/mig/releases/latest";

/// A newer release: (version without the "v", page to download it from).
static NEWER: Mutex<Option<(String, String)>> = Mutex::new(None);
/// Set once the newer release has been announced on the island.
static ANNOUNCED: Mutex<Option<String>> = Mutex::new(None);

pub fn spawn() {
    std::thread::spawn(|| {
        // let the island settle first
        std::thread::sleep(Duration::from_secs(20));
        loop {
            check();
            std::thread::sleep(Duration::from_secs(12 * 3600));
        }
    });
}

fn check() {
    let Some((200, body)) = crate::net::get(LATEST) else { return };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else { return };
    let Some(tag) = json["tag_name"].as_str() else { return };
    let tag = tag.trim_start_matches(['v', 'V']).to_string();
    if newer(&tag, env!("CARGO_PKG_VERSION")) {
        let url = json["html_url"].as_str().unwrap_or(RELEASES).to_string();
        *NEWER.lock().unwrap() = Some((tag, url));
        emit(Event::Redraw);
    }
}

/// The newer release, if there is one.
pub fn available() -> Option<(String, String)> {
    NEWER.lock().unwrap().clone()
}

/// The newer version, the first time it is asked for (to announce it once).
pub fn take_announcement() -> Option<String> {
    let v = available()?.0;
    let mut done = ANNOUNCED.lock().unwrap();
    if done.as_deref() == Some(v.as_str()) {
        return None;
    }
    *done = Some(v.clone());
    Some(v)
}

/// Is version `a` newer than `b` ("0.13.1" > "0.13.0")?
fn newer(a: &str, b: &str) -> bool {
    let parse = |s: &str| -> Vec<u32> { s.split(['.', '-']).map(|p| p.parse().unwrap_or(0)).collect() };
    let (a, b) = (parse(a), parse(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x > y;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("0.13.1", "0.13.0"));
        assert!(newer("1.0.0", "0.99.9"));
        assert!(!newer("0.13.0", "0.13.0"));
        assert!(!newer("0.12.9", "0.13.0"));
    }
}
