//! Update check: asks GitHub for the latest release of mig at start and twice a day, and
//! remembers it when it is newer than this build. `install` downloads its installer and runs
//! it silently: the installer closes mig, puts the new one in and starts it again.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::events::{Event, emit};

const LATEST: &str = "https://api.github.com/repos/nameisminh/mig/releases/latest";
pub const RELEASES: &str = "https://github.com/nameisminh/mig/releases/latest";
/// The installer's name among the release's files.
const SETUP: &str = "mig-Setup.exe";

/// A newer release: (version without the "v", page to download it from).
static NEWER: Mutex<Option<(String, String)>> = Mutex::new(None);
/// ... and its installer's download link (None: the release has no installer).
static SETUP_URL: Mutex<Option<String>> = Mutex::new(None);
/// An update is downloading or installing: a second click does nothing.
static BUSY: AtomicBool = AtomicBool::new(false);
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
        let setup = json["assets"].as_array().and_then(|a| {
            a.iter().find(|f| f["name"].as_str() == Some(SETUP)).and_then(|f| f["browser_download_url"].as_str()).map(str::to_string)
        });
        *SETUP_URL.lock().unwrap() = setup;
        *NEWER.lock().unwrap() = Some((tag, url));
        emit(Event::Redraw);
    }
}

/// Download the newer release's installer and run it silently; mig then closes (the island
/// shows how far the download got through `Event::Updating`). Without an installer, or when the
/// download fails, the release page opens instead.
pub fn install() {
    let Some((v, page)) = available() else { return };
    let Some(url) = SETUP_URL.lock().unwrap().clone() else {
        crate::controls::open_url(&page);
        return;
    };
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join(format!("mig-Setup-{v}.exe"));
        emit(Event::Updating(Some(0)));
        let mut shown = (0u8, Instant::now());
        let ok = crate::net::download(&url, &path, &mut |got, total| {
            if total == 0 {
                return;
            }
            let pct = (got * 100 / total).min(99) as u8;
            // a few times a second is enough for the island
            if pct != shown.0 && shown.1.elapsed() > Duration::from_millis(150) {
                shown = (pct, Instant::now());
                emit(Event::Updating(Some(pct)));
            }
        });
        if ok && run_setup(&path) {
            emit(Event::Updating(Some(100)));
        } else {
            crate::events::log(&format!("update: download or start failed: {url}"));
            let _ = std::fs::remove_file(&path);
            BUSY.store(false, Ordering::SeqCst);
            emit(Event::Updating(None));
            crate::controls::open_url(&page);
        }
    });
}

/// Start the installer with no windows. mig closes itself right after (on `Updating(Some(100))`);
/// should it still be running, the installer closes it. It installs with the choices of last
/// time and starts the new mig (setup.iss: the silent-only [Run] line).
fn run_setup(path: &std::path::Path) -> bool {
    std::process::Command::new(path)
        .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS", "/FORCECLOSEAPPLICATIONS"])
        .spawn()
        .is_ok()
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
