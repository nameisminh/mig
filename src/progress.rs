//! Live progress on the island: browser downloads (the half-done files growing in Downloads)
//! and Explorer's file operations (its progress window, whose title reads "45% complete"; what
//! it does, copy / move / delete, is read off its text through UI Automation).
//! Checked once a second; nothing is hooked or injected.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::events::{Event, emit};
use crate::i18n::tr;

/// What a progress activity is about.
pub const DOWNLOAD: u8 = 0;
pub const COPY: u8 = 1;
pub const MOVE: u8 = 2;
pub const DELETE: u8 = 3;
/// another Explorer operation (extracting, several kinds at once, or not read)
pub const FILES: u8 = 4;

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
        let mut op: Option<u8> = None;
        // UI Automation, to read what Explorer's progress window is doing
        let ua = unsafe {
            use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance::<_, windows::Win32::UI::Accessibility::IUIAutomation>(&windows::Win32::UI::Accessibility::CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        loop {
            if let Some(dir) = &dir {
                watch_downloads(dir, &mut growing);
            }
            op = watch_copy(op, ua.as_ref());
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

/// Explorer's progress window (copy, move, delete…): its title carries the percent, its text
/// what it does. Returns what is going on, None once it has closed.
fn watch_copy(was: Option<u8>, ua: Option<&windows::Win32::UI::Accessibility::IUIAutomation>) -> Option<u8> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowTextW, IsWindowVisible};
    use windows::core::w;
    let (h, title) = unsafe {
        let Ok(h) = FindWindowW(w!("OperationStatusWindow"), None) else { return end_copy(was) };
        if !IsWindowVisible(h).as_bool() {
            return end_copy(was);
        }
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(h, &mut buf);
        (h, String::from_utf16_lossy(&buf[..n.max(0) as usize]))
    };
    // ("Progress" while it is still finding the items: no number yet, but it is on)
    let pct = percent(&title);
    // what it does: read once it can be, kept after (the text may lag behind the window)
    let kind = match ua.and_then(|ua| op_kind(ua, h)) {
        Some(k) => k,
        None => was.unwrap_or(FILES),
    };
    let Some(pct) = pct else { return was.map(|_| kind) };
    emit(Event::Progress { kind, name: op_name(kind, false), pct: Some(pct / 100.0), detail: format!("{pct:.0}%"), done: false, path: None });
    Some(kind)
}

fn end_copy(was: Option<u8>) -> Option<u8> {
    if let Some(kind) = was {
        emit(Event::Progress { kind, name: op_name(kind, true), pct: Some(1.0), detail: String::new(), done: true, path: None });
    }
    None
}

/// "Copying files" / "Files copied", and so on for each kind.
fn op_name(kind: u8, done: bool) -> String {
    match (kind, done) {
        (COPY, false) => tr("Copying files", "Đang chép file"),
        (COPY, true) => tr("Files copied", "Đã chép xong"),
        (MOVE, false) => tr("Moving files", "Đang di chuyển file"),
        (MOVE, true) => tr("Files moved", "Đã di chuyển xong"),
        (DELETE, false) => tr("Deleting files", "Đang xoá file"),
        (DELETE, true) => tr("Files deleted", "Đã xoá xong"),
        (_, false) => tr("Working on files", "Đang xử lý file"),
        (_, true) => tr("Files done", "Xử lý file xong"),
    }
    .to_string()
}

/// What Explorer's progress window is doing, from the first line of each of its tiles
/// ("Copying 3 items from A to B", "Deleting 12 items", "Đang xóa…").
fn op_kind(ua: &windows::Win32::UI::Accessibility::IUIAutomation, h: windows::Win32::Foundation::HWND) -> Option<u8> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_AutomationIdPropertyId};
    let lines: Vec<String> = unsafe {
        let root = ua.ElementFromHandle(h).ok()?;
        let cond = ua.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(windows::core::BSTR::from("eltStartText"))).ok()?;
        let all = root.FindAll(TreeScope_Descendants, &cond).ok()?;
        (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()?.CurrentName().ok().map(|s| String::from_utf16_lossy(&s))).collect()
    };
    let kinds: Vec<u8> = lines.iter().map(|l| kind_of(l)).collect();
    let first = *kinds.first()?;
    Some(if kinds.iter().all(|k| *k == first) { first } else { FILES })
}

/// The kind of operation a progress line names (English or Vietnamese Windows).
fn kind_of(line: &str) -> u8 {
    let l = line.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| l.contains(w));
    if has(&["delet", "recycl", "xóa", "xoá", "thùng rác"]) {
        DELETE
    } else if has(&["moving", "di chuyển"]) {
        MOVE
    } else if has(&["copying", "sao chép", "đang chép"]) {
        COPY
    } else {
        FILES
    }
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
    fn operation_kinds() {
        assert_eq!(super::kind_of("Copying 20.001 items from scratchpad to dst"), super::COPY);
        assert_eq!(super::kind_of("Moving 3 items from A to B"), super::MOVE);
        assert_eq!(super::kind_of("Deleting 12 items from Downloads"), super::DELETE);
        assert_eq!(super::kind_of("Đang xóa 12 mục khỏi Tải xuống"), super::DELETE);
        assert_eq!(super::kind_of("Đang sao chép 3 mục từ A đến B"), super::COPY);
        assert_eq!(super::kind_of("Đang di chuyển 3 mục từ A đến B"), super::MOVE);
        assert_eq!(super::kind_of("Extracting 5 items"), super::FILES);
    }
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

