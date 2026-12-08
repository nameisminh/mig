//! Live progress on the island: browser downloads (the half-done files growing in Downloads)
//! and Explorer's file copies (its progress window, whose title reads "45% complete").
//! Checked once a second; nothing is hooked or injected.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::events::{Event, emit};
use crate::i18n::tr;

/// What a progress activity is about.
pub const DOWNLOAD: u8 = 0;
pub const COPY: u8 = 1;

/// The endings browsers give a file still being downloaded.
const TEMP: [&str; 4] = [".crdownload", ".part", ".partial", ".opdownload"];

struct Growing {
    size: u64,
    at: Instant,
    speed: f64,
}

pub fn spawn() {
    std::thread::spawn(|| {
        let dir = downloads_dir();
        let mut growing: HashMap<PathBuf, Growing> = HashMap::new();
        let mut copying = false;
        loop {
            if let Some(dir) = &dir {
                watch_downloads(dir, &mut growing);
            }
            copying = watch_copy(copying);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

fn downloads_dir() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

fn temp_end(name: &str) -> Option<&'static str> {
    let low = name.to_lowercase();
    TEMP.iter().find(|e| low.ends_with(*e)).copied()
}

fn watch_downloads(dir: &Path, growing: &mut HashMap<PathBuf, Growing>) {
    let mut now: HashMap<PathBuf, u64> = HashMap::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if temp_end(&name).is_some() {
                now.insert(e.path(), e.metadata().map(|m| m.len()).unwrap_or(0));
            }
        }
    }
    // growing ones: how big, how fast
    for (path, size) in &now {
        let g = growing.entry(path.clone()).or_insert(Growing { size: *size, at: Instant::now(), speed: 0.0 });
        let dt = g.at.elapsed().as_secs_f64().max(0.2);
        if *size != g.size || dt > 2.5 {
            let v = size.saturating_sub(g.size) as f64 / dt;
            g.speed = if g.speed == 0.0 { v } else { g.speed * 0.6 + v * 0.4 };
            g.size = *size;
            g.at = Instant::now();
        }
        // a file only just created (an empty placeholder) is not worth a line yet
        if *size > 0 {
            let detail = if g.speed > 1.0 { format!("{} · {}/s", bytes(*size), bytes(g.speed as u64)) } else { bytes(*size) };
            emit(Event::Progress { kind: DOWNLOAD, name: shown_name(path), pct: None, detail, done: false, path: None });
        }
    }
    // gone: done (the real file is there now), or cancelled
    let gone: Vec<PathBuf> = growing.keys().filter(|p| !now.contains_key(*p)).cloned().collect();
    for path in gone {
        growing.remove(&path);
        if let Some(fin) = finished(dir, &path) {
            let name = fin.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let size = std::fs::metadata(&fin).map(|m| bytes(m.len())).unwrap_or_default();
            let detail = format!("{} · {size}", tr("Done", "Xong"));
            emit(Event::Progress { kind: DOWNLOAD, name, pct: Some(1.0), detail, done: true, path: Some(fin.to_string_lossy().to_string()) });
        }
    }
}

/// "file.zip.crdownload" → "file.zip"; Chrome's "Unconfirmed 1234.crdownload" has no name yet.
fn shown_name(p: &Path) -> String {
    let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let base = temp_end(&name).map_or(name.as_str(), |e| &name[..name.len() - e.len()]).to_string();
    if base.starts_with("Unconfirmed ") || base.is_empty() { tr("Downloading…", "Đang tải…").to_string() } else { base }
}

/// The file a finished download became: its name without the temp ending, or (Chrome names it
/// only at the end) the newest file written in the last few seconds.
fn finished(dir: &Path, temp: &Path) -> Option<PathBuf> {
    let name = temp.file_name()?.to_string_lossy().to_string();
    let base = &name[..name.len() - temp_end(&name)?.len()];
    let direct = dir.join(base);
    if !base.starts_with("Unconfirmed ") && direct.is_file() {
        return Some(direct);
    }
    let recent = |e: &std::fs::DirEntry| -> Option<SystemTime> {
        let m = e.metadata().ok()?;
        let t = m.modified().ok()?;
        (m.is_file() && t.elapsed().ok()? < Duration::from_secs(5)).then_some(t)
    };
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| temp_end(&e.file_name().to_string_lossy()).is_none())
        .filter_map(|e| recent(&e).map(|t| (t, e.path())))
        .max_by_key(|x| x.0)
        .map(|x| x.1)
}

/// Explorer's copy / move window: its title carries the percent. Returns whether one is open.
fn watch_copy(was: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowTextW, IsWindowVisible};
    use windows::core::w;
    let title = unsafe {
        let Ok(h) = FindWindowW(w!("OperationStatusWindow"), None) else { return end_copy(was) };
        if !IsWindowVisible(h).as_bool() {
            return end_copy(was);
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    };
    let Some(pct) = percent(&title) else { return end_copy(was) };
    emit(Event::Progress {
        kind: COPY,
        name: tr("Copying files", "Đang chép file").to_string(),
        pct: Some(pct / 100.0),
        detail: format!("{pct:.0}%"),
        done: false,
        path: None,
    });
    true
}

fn end_copy(was: bool) -> bool {
    if was {
        emit(Event::Progress { kind: COPY, name: tr("Files copied", "Đã chép xong").to_string(), pct: Some(1.0), detail: String::new(), done: true, path: None });
    }
    false
}

/// The number before the first "%" in a title ("45% complete", "Đã hoàn tất 45%").
fn percent(s: &str) -> Option<f32> {
    let i = s.find('%')?;
    let head = s[..i].trim_end();
    let start = head.rfind(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).map_or(0, |j| j + head[j..].chars().next().map_or(1, |c| c.len_utf8()));
    head[start..].replace(',', ".").parse::<f32>().ok().filter(|v| (0.0..=100.0).contains(v))
}

/// 1.2 MB, 830 KB…
pub fn bytes(n: u64) -> String {
    let n = n as f64;
    if n >= 1e9 {
        format!("{:.2} GB", n / 1e9)
    } else if n >= 1e6 {
        format!("{:.1} MB", n / 1e6)
    } else {
        format!("{:.0} KB", (n / 1e3).max(1.0))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn titles() {
        assert_eq!(super::percent("45% complete"), Some(45.0));
        assert_eq!(super::percent("Đã hoàn tất 7%"), Some(7.0));
        assert_eq!(super::percent("Copying"), None);
    }
    #[test]
    fn names() {
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/a.zip.crdownload")), "a.zip");
        assert_eq!(super::temp_end("x.PART"), Some(".part"));
    }
}
