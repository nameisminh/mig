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

// Keep the version, checksum and download URL together across concurrent checks.
static NEWER: Mutex<Option<(String, Option<Setup>)>> = Mutex::new(None);
/// An update is downloading or installing: a second click does nothing.
static BUSY: AtomicBool = AtomicBool::new(false);
/// Set once the newer release has been announced on the island.
static ANNOUNCED: Mutex<Option<String>> = Mutex::new(None);
static AUTO_FAILED: Mutex<Option<(String, std::time::SystemTime)>> = Mutex::new(None);
static PROBLEM: Mutex<Option<(&'static str, &'static str)>> = Mutex::new(None);

pub fn problem() -> Option<&'static str> {
    PROBLEM.lock().unwrap().map(|(en, vi)| crate::i18n::tr(en, vi))
}

fn problem_check(en: &'static str, vi: &'static str) -> bool {
    *PROBLEM.lock().unwrap() = Some((en, vi));
    false
}

pub fn retry() {
    if NEWER.lock().unwrap().as_ref().is_some_and(|(_, setup)| setup.is_some()) {
        install(false);
    } else {
        check_now();
    }
}

/// Install a newer release by itself, when the user is away (Settings → General, on by default).
pub fn auto_on() -> bool {
    crate::reg::get_bool("AutoUpdate", true)
}

pub fn set_auto(on: bool) {
    crate::reg::set_bool("AutoUpdate", on);
}

/// A newer release that may be installed by itself now (not already on its way, not failed).
pub fn auto_due() -> bool {
    let Some((v, Some(_))) = NEWER.lock().unwrap().clone() else { return false };
    auto_on() && !busy() && !AUTO_FAILED.lock().unwrap().as_ref().is_some_and(|(failed, at)| {
        *failed == v && at.elapsed().is_ok_and(|t| t < RETRY_AFTER)
    })
}

pub fn spawn() {
    std::thread::spawn(|| {
        // the installer of the last update is done with: clear it from Temp
        if let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) {
            for e in dir.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let ours = n.strip_prefix("mig-Setup-").and_then(|s| s.strip_suffix(".exe"))
                    .and_then(|s| s.split_once('-')).is_some_and(|(version, nonce)| {
                        nonce.len() == 24 && nonce.bytes().all(|c| c.is_ascii_hexdigit())
                            && version.split('.').count() == 3 && version.split('.').all(|v| v.parse::<u32>().is_ok())
                    });
                if ours
                    && e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).is_some_and(|t| t >= Duration::from_secs(3600)) {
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

/// Only accept the official, version-specific Windows asset.
#[derive(Clone, Debug)]
struct Setup {
    url: String,
    size: u64,
    digest: String,
}

fn release(body: &str) -> Option<(String, Option<Setup>)> {
    let j: serde_json::Value = serde_json::from_str(body).ok()?;
    let raw = j["tag_name"].as_str()?;
    let tag = raw.strip_prefix('v')?;
    if tag.len() > 32 || tag.split('.').count() != 3 || !tag.split('.').all(|v| v.parse::<u32>().is_ok() && v.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let setup = j["assets"].as_array()?.iter().find_map(|a| {
        let url = format!("https://github.com/nameisminh/mig/releases/download/{raw}/{SETUP}");
        let size = a["size"].as_u64()?;
        let digest = a["digest"].as_str()?.strip_prefix("sha256:")?;
        (a["name"] == SETUP && a["browser_download_url"] == url && (1..=128*1024*1024).contains(&size)
            && digest.len() == 64 && digest.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| Setup { url, size, digest: digest.to_ascii_lowercase() })
    });
    Some((tag.to_owned(), setup))
}

fn check() -> bool {
    let body = match crate::net::get(LATEST) {
        Some((200, body)) => body,
        Some((403 | 429, _)) => return problem_check("GitHub limited requests", "GitHub giới hạn lượt kiểm tra"),
        Some(_) => return problem_check("GitHub release unavailable", "Không đọc được bản phát hành"),
        None => return problem_check("Cannot reach GitHub", "Không kết nối được GitHub"),
    };
    let Some((tag, setup)) = release(&body) else {
        return problem_check("Invalid release information", "Thông tin phiên bản không hợp lệ");
    };
    let me = std::env::var("ISLAND_FAKE_VERSION").unwrap_or_else(|_| env!("CARGO_PKG_VERSION").to_string());
    let pending = newer(&tag, &me).then_some((tag, setup));
    // GitHub can expose the tag before the installer or its digest is available.
    let complete = !matches!(pending, Some((_, None)));
    *NEWER.lock().unwrap() = pending;
    if !complete { return problem_check("Installer or checksum missing", "Thiếu bộ cài hoặc mã kiểm tra"); }
    *PROBLEM.lock().unwrap() = None;
    true
}

fn verified(path: &std::path::Path, setup: &Setup) -> bool {
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    if !path.metadata().is_ok_and(|m| m.len() == setup.size) { return false; }
    let Ok(bytes) = std::fs::read(path) else { return false };
    let mut hash = [0u8; 32];
    bytes.starts_with(b"MZ") && unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &bytes, &mut hash) }.is_ok()
        && hash.iter().map(|b| format!("{b:02x}")).collect::<String>() == setup.digest
}

pub fn busy() -> bool { BUSY.load(Ordering::SeqCst) }

pub fn install(auto: bool) {
    install_with(auto, crate::net::download);
}

fn install_with(auto: bool, download: impl Fn(&str, &std::path::Path, &mut dyn FnMut(u64, u64)) -> bool + Send + 'static) {
    let Some((version, setup)) = NEWER.lock().unwrap().clone() else { return };
    let Some(setup) = setup else {
        if !auto { crate::controls::open_url(RELEASES); }
        return;
    };
    if BUSY.swap(true, Ordering::SeqCst) { return; }
    *PROBLEM.lock().unwrap() = None;
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join(format!("mig-Setup-{version}-{}.exe", crate::remote::token()));
        let mut shown = Instant::now();
        emit(Event::Updating(Some(0)));
        let mut reason = "download";
        for attempt in 0..3 {
            if attempt > 0 { std::thread::sleep(Duration::from_secs(attempt * 2)); }
            let ok = download(&setup.url, &path, &mut |got, _| {
                if shown.elapsed() > Duration::from_millis(150) {
                    shown = Instant::now();
                    emit(Event::Updating(Some((got.saturating_mul(100) / setup.size).min(99) as u8)));
                }
            });
            // Keep the verified file read-only through CreateProcess, including time in the UI queue.
            if ok {
                reason = "checksum";
                use std::os::windows::fs::OpenOptionsExt;
                let file = std::fs::OpenOptions::new().read(true).share_mode(1).open(&path);
                if let Some(file) = file.ok().filter(|_| verified(&path, &setup)) {
                    emit(Event::UpdateReady { path, locked: std::sync::Arc::new(file), auto, version });
                    return;
                }
            }
            let _ = std::fs::remove_file(&path);
        }
        failed(auto, version, reason);
    });
}

fn failed(_auto: bool, version: String, reason: &str) {
    *PROBLEM.lock().unwrap() = Some(match reason {
        "checksum" => ("Installer verification failed", "Bộ cài không qua xác minh"),
        "download" => ("Download failed", "Không tải được bộ cài"),
        _ if reason.contains("os error 5") => ("Windows denied access", "Windows từ chối quyền chạy"),
        _ => ("Cannot launch installer", "Không khởi chạy được bộ cài"),
    });
    crate::events::log(&format!("update v{version}: {reason}"));
    *AUTO_FAILED.lock().unwrap() = Some((version, std::time::SystemTime::now()));
    BUSY.store(false, Ordering::SeqCst);
    emit(Event::Updating(None));
}

pub fn finish(path: std::path::PathBuf, locked: std::sync::Arc<std::fs::File>, auto: bool, version: String, allowed: bool) -> bool {
    if !allowed || (auto && !auto_on()) || available().as_deref() != Some(version.as_str()) {
        drop(locked);
        let _ = std::fs::remove_file(path);
        BUSY.store(false, Ordering::SeqCst);
        emit(Event::Redraw);
        return false;
    }
    let result = run_setup(&path);
    drop(locked);
    match result {
        Ok(_) => true,
        Err(e) => {
            let _ = std::fs::remove_file(path);
            failed(auto, version, &format!("installer launch: {e}"));
            false
        }
    }
}

// The watcher's job terminates all attached children when mig quits. Never start
// the installer inside that job, or the upgrade dies as soon as it starts.
fn run_setup(path: &std::path::Path) -> std::io::Result<std::process::Child> {
    let mut cmd = std::process::Command::new(path);
    cmd.args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"]);
    if let Some(dir) = std::env::current_exe()?.parent().filter(|d| d.join("unins000.exe").is_file()) {
        cmd.arg(format!("/DIR={}", dir.display()));
    }
    crate::guard::start_installer(&mut cmd)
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
pub fn available() -> Option<String> {
    NEWER.lock().unwrap().as_ref().map(|(v, _)| v.clone())
}

/// The newer version, the first time it is asked for (to announce it once).
pub fn take_announcement() -> Option<String> {
    let v = available()?;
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
    fn only_official_setup_assets() {
        let mut j = serde_json::json!({
            "tag_name":"v1.2.3", "assets":[{
                "name":SETUP, "size":123,
                "digest":format!("sha256:{}", "ab".repeat(32)),
                "browser_download_url":"https://github.com/nameisminh/mig/releases/download/v1.2.3/mig-Setup.exe"
            }]
        });
        assert!(release(&j.to_string()).unwrap().1.is_some());
        j["assets"][0]["browser_download_url"] = "https://example.org/mig-Setup.exe".into();
        assert!(release(&j.to_string()).unwrap().1.is_none());
        j["tag_name"] = "v1.2.3/other".into();
        assert!(release(&j.to_string()).is_none());
    }

    #[test]
    #[ignore = "downloads the public release without running it"]
    fn live_update_check() {
        let (status, body) = crate::net::get(LATEST).unwrap();
        assert_eq!(status, 200);
        let (v, setup) = release(&body).unwrap();
        let setup = setup.unwrap();
        let path = std::env::temp_dir().join(format!("mig-test-{}.bin", crate::remote::token()));
        let ok = crate::net::download(&setup.url, &path, &mut |_, _| {});
        let valid = verified(&path, &setup);
        let mut changed = setup.clone();
        changed.digest = "0".repeat(64);
        let bad_digest = verified(&path, &changed);
        changed = setup.clone();
        changed.size += 1;
        let bad_size = verified(&path, &changed);
        let _ = std::fs::remove_file(&path);
        assert!(ok && valid && !bad_digest && !bad_size);
        println!("Verified setup v{v} ({} bytes)", setup.size);
    }

    #[test]
    #[ignore = "run alone with ISLAND_FAKE_VERSION=0.1.0 and isolated ISLAND_SETTINGS; never launches setup"]
    fn live_update_paths() {
        assert_eq!(std::env::var("ISLAND_FAKE_VERSION").unwrap(), "0.1.0");
        assert!(std::env::var_os("ISLAND_SETTINGS").is_some());
        let rx = crate::events::init();
        assert!(check());
        for auto in [false, true] {
            assert!(auto_due());
            install(auto);
            assert!(busy());
            loop {
                match rx.recv_timeout(Duration::from_secs(90)).unwrap() {
                    Event::UpdateReady { path, locked, auto: mode, version } => {
                        assert_eq!(auto, mode);
                        assert_eq!(Some(version.clone()), available());
                        let protected = std::fs::OpenOptions::new().write(true).open(&path).is_err();
                        assert!(!finish(path.clone(), locked, auto, version, false));
                        assert!(protected && !busy() && !path.exists());
                        break;
                    }
                    Event::Updating(None) => panic!("download failed"),
                    _ => {}
                }
            }
        }
        failed(true, available().unwrap(), "simulated error");
        assert!(!auto_due());
    }

    #[test]
    #[ignore = "isolated Inno launch probe only, run alone"]
    fn isolated_launch() {
        assert!(std::env::var_os("ISLAND_SETTINGS").is_some());
        let dir = std::env::temp_dir().join(format!("mig-probe-{}", crate::remote::token()));
        std::fs::create_dir(&dir).unwrap();
        let script = dir.join("probe.iss");
        std::fs::write(&script, r#"[Setup]
AppName=mig launch probe
AppVersion=1
CreateAppDir=no
Uninstallable=no
PrivilegesRequired=lowest
OutputDir=.
OutputBaseFilename=probe
CloseApplications=no
[Code]
function InitializeSetup(): Boolean;
begin
  Sleep(500);
  if WizardSilent then SaveStringToFile(ExpandConstant('{srcexe}') + '.ok', 'silent', False);
  Result := True;
end;
"#).unwrap();
        let compiler = std::env::var_os("ISCC").unwrap_or_else(|| "ISCC.exe".into());
        assert!(std::process::Command::new(compiler).arg("/Q").arg(&script).status().unwrap().success());
        let probe = dir.join("probe.exe");
        let bytes = std::fs::read(&probe).unwrap();
        use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
        let mut hash = [0; 32];
        unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, &bytes, &mut hash) }.ok().unwrap();
        let rx = crate::events::init();
        let setup = Setup {
            url: String::new(), size: probe.metadata().unwrap().len(),
            digest: hash.iter().map(|b| format!("{b:02x}")).collect(),
        };
        *NEWER.lock().unwrap() = Some(("1.2.3".into(), Some(setup)));
        for auto in [true, false] {
            assert!(auto_due());
            let source = probe.clone();
            let first = AtomicBool::new(true);
            install_with(auto, move |_, path, _| {
                if first.swap(false, Ordering::SeqCst) {
                    return std::fs::write(path, b"MZ incomplete").is_ok();
                }
                std::fs::copy(&source, path).is_ok()
            });
            loop {
                match rx.recv_timeout(Duration::from_secs(20)).unwrap() {
                    Event::UpdateReady { path, locked, auto: mode, version } => {
                        assert_eq!(mode, auto);
                        let marker = path.with_extension("exe.ok");
                        assert!(finish(path.clone(), locked, auto, version, true));
                        for _ in 0..100 {
                            if marker.exists() { break; }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "silent");
                        std::fs::remove_file(marker).unwrap();
                        for _ in 0..100 {
                            if std::fs::remove_file(&path).is_ok() { break; }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        assert!(!path.exists());
                        BUSY.store(false, Ordering::SeqCst);
                        break;
                    }
                    Event::Updating(None) => panic!("probe failed"),
                    _ => {}
                }
            }
        }
        std::fs::remove_file(probe).unwrap();
        std::fs::remove_file(script).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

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
