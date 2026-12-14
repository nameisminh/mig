//! Update check: asks GitHub for the latest release of mig at start and every 6 hours, and
//! remembers it when it is newer than this build. `install` downloads its installer and runs
//! it silently: the installer closes mig, puts the new one in and starts it again.
//! With "Update automatically" on (the default) the island does that by itself once the user
//! is away (`App::step_auto_update`).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::events::{Event, emit};

const LATEST: &str = "https://api.github.com/repos/nameisminh/mig/releases/latest";
pub const RELEASES: &str = "https://github.com/nameisminh/mig/releases/latest";
/// The installer's name among the release's files.
const SETUP: &str = "mig-Setup.exe";
/// How often GitHub is asked for a newer release, and how soon again when it could not be reached.
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);
const RETRY_AFTER: Duration = Duration::from_secs(30 * 60);

/// A newer release: (version without the "v", page to download it from).
static NEWER: Mutex<Option<(String, String)>> = Mutex::new(None);
/// ... and its installer's download link (None: the release has no installer).
static SETUP_URL: Mutex<Option<String>> = Mutex::new(None);
/// An update is downloading or installing: a second click does nothing.
static BUSY: AtomicBool = AtomicBool::new(false);
/// Set once the newer release has been announced on the island.
static ANNOUNCED: Mutex<Option<String>> = Mutex::new(None);
/// An automatic update of this version failed: it is not tried again (a click still can).
static AUTO_FAILED: Mutex<Option<String>> = Mutex::new(None);

/// Install a newer release by itself, when the user is away (Settings → General, on by default).
pub fn auto_on() -> bool {
    crate::reg::get_bool("AutoUpdate", true)
}

pub fn set_auto(on: bool) {
    crate::reg::set_bool("AutoUpdate", on);
}

/// A newer release that may be installed by itself now (not already on its way, not failed).
pub fn auto_due() -> bool {
    let Some((v, _)) = available() else { return false };
    auto_on() && !BUSY.load(Ordering::SeqCst) && SETUP_URL.lock().unwrap().is_some() && AUTO_FAILED.lock().unwrap().as_deref() != Some(v.as_str())
}

pub fn spawn() {
    std::thread::spawn(|| {
        // the installer of the last update is done with: clear it from Temp
        if let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) {
            for e in dir.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("mig-Setup-") && n.ends_with(".exe") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        // let the island settle first
        std::thread::sleep(Duration::from_secs(if std::env::var_os("ISLAND_FAKE_VERSION").is_some() { 3 } else { 20 }));
        // every 6 hours by the clock on the wall (a sleeping PC's hours count too: a sleep()
        // alone would not see them); a check that could not reach GitHub is tried again sooner
        loop {
            let due = match *LAST.lock().unwrap() {
                None => true,
                Some((t, ok, _)) => {
                    let gone = t.elapsed().unwrap_or(Duration::MAX);
                    gone >= CHECK_EVERY || (!ok && gone >= RETRY_AFTER)
                }
            };
            if due {
                check_counted();
            }
            std::thread::sleep(Duration::from_secs(10 * 60));
        }
    });
}

/// The last check: when, whether GitHub answered, and the local time it was ("20:51").
static LAST: Mutex<Option<(std::time::SystemTime, bool, String)>> = Mutex::new(None);
/// A check is on its way now.
static CHECKING: AtomicBool = AtomicBool::new(false);

/// Check once (not while another check runs), and note when.
fn check_counted() {
    if CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    emit(Event::Redraw);
    let ok = check();
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    *LAST.lock().unwrap() = Some((std::time::SystemTime::now(), ok, format!("{:02}:{:02}", t.wHour, t.wMinute)));
    CHECKING.store(false, Ordering::SeqCst);
    emit(Event::Redraw);
}

/// Ask GitHub now, in the background ("Check for updates").
pub fn check_now() {
    std::thread::spawn(check_counted);
}

/// Ask GitHub now unless it was asked a few minutes ago (Settings opening).
pub fn check_soon() {
    let recent = LAST.lock().unwrap().as_ref().is_some_and(|(t, ok, _)| *ok && t.elapsed().is_ok_and(|g| g < Duration::from_secs(5 * 60)));
    if !recent && !CHECKING.load(Ordering::SeqCst) {
        check_now();
    }
}

/// For Settings: a check is running, and the last one (the time it was, whether it got through).
pub fn status() -> (bool, Option<(String, bool)>) {
    (CHECKING.load(Ordering::SeqCst), LAST.lock().unwrap().as_ref().map(|(_, ok, at)| (at.clone(), *ok)))
}

/// Ask GitHub once; false when it could not be reached (or answered something unreadable).
fn check() -> bool {
    let Some((200, body)) = crate::net::get(LATEST) else { return false };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else { return false };
    let Some(tag) = json["tag_name"].as_str() else { return false };
    let tag = tag.trim_start_matches(['v', 'V']).to_string();
    // debug: ISLAND_FAKE_VERSION=0.1.0 makes this build count as that version (to try updating)
    let me = std::env::var("ISLAND_FAKE_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    if newer(&tag, &me) {
        let url = json["html_url"].as_str().unwrap_or(RELEASES).to_string();
        let setup = json["assets"].as_array().and_then(|a| {
            a.iter().find(|f| f["name"].as_str() == Some(SETUP)).and_then(|f| f["browser_download_url"].as_str()).map(str::to_string)
        });
        *SETUP_URL.lock().unwrap() = setup;
        *NEWER.lock().unwrap() = Some((tag.clone(), url));
        emit(Event::Redraw);
    }
    crate::events::log(&format!("update: checked, latest v{tag}, this v{me}"));
    true
}

/// Download the newer release's installer and run it silently; mig then closes (the island
/// shows how far the download got through `Event::Updating`). Without an installer, or when the
/// download fails, the release page opens instead (`auto`: started by itself, it just stops).
pub fn install(auto: bool) {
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
            if auto {
                *AUTO_FAILED.lock().unwrap() = Some(v);
            } else {
                crate::controls::open_url(&page);
            }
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

/// This version runs for the first time after an update: the version it came from (once; the
/// next start says nothing). A first install says nothing either.
pub fn just_updated() -> Option<String> {
    let now = env!("CARGO_PKG_VERSION");
    let last = crate::reg::get_string("LastVersion");
    if last.as_deref() != Some(now) {
        crate::reg::set_string("LastVersion", now);
    }
    // debug: ISLAND_JUST_UPDATED=1 says it as if just updated
    if std::env::var_os("ISLAND_JUST_UPDATED").is_some() {
        return Some(last.unwrap_or_default());
    }
    last.filter(|l| newer(now, l))
}

/// What is new since version `from` (exclusive) up to this one, from the CHANGELOG built in:
/// each version's heading, then its entries ("• Mới · …" and their lines). `from` empty or not
/// known: this version alone.
pub fn whats_new(from: &str) -> String {
    whats_new_in(include_str!("../CHANGELOG.md"), from, env!("CARGO_PKG_VERSION"))
}

fn whats_new_in(log: &str, from: &str, now: &str) -> String {
    let mut out = String::new();
    let mut keep = false;
    for line in log.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            // "Phiên bản 0.25.8 · Mới nhất" → "0.25.8"
            let v = head.split_whitespace().find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit())).unwrap_or("");
            keep = !newer(v, now) && (if from.is_empty() { v == now } else { newer(v, from) });
            if keep {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(&format!("{} {v}\n", crate::i18n::tr("Version", "Bản")));
            }
            continue;
        }
        let t = line.trim();
        if !keep || t.is_empty() || t == "---" || t.starts_with("**") && t.ends_with("**") && !line.starts_with('-') {
            continue;
        }
        let t = t.replace("**", "");
        if let Some(item) = t.strip_prefix("- ") {
            out.push_str(&format!("• {item}\n"));
        } else {
            out.push_str(&format!("   {t}\n"));
        }
    }
    out.trim_end().to_string()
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
    fn notes() {
        let log = "# Có gì mới\n\n## Phiên bản 0.3.0 · Mới nhất\n\n**1 tháng 1, 2027**\n\n- **Mới · A**\n  Câu A.\n\n---\n\n## Phiên bản 0.2.0\n\n- **Sửa lỗi · B**\n  Câu B.\n\n---\n\n## Phiên bản 0.1.0\n\n- C\n";
        let n = whats_new_in(log, "0.1.0", "0.3.0");
        assert!(n.contains("0.3.0") && n.contains("• Mới · A") && n.contains("Câu B.") && !n.contains("• C") && !n.contains("tháng"));
        let n = whats_new_in(log, "", "0.3.0");
        assert!(n.contains("Câu A.") && !n.contains("Câu B."));
    }

    #[test]
    fn versions() {
        assert!(newer("0.13.1", "0.13.0"));
        assert!(newer("1.0.0", "0.99.9"));
        assert!(!newer("0.13.0", "0.13.0"));
        assert!(!newer("0.12.9", "0.13.0"));
    }
}
