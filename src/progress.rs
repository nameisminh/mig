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
    total: Option<f64>,
    checked:Option<Instant>,
}

pub fn spawn() {
    std::thread::spawn(|| {
        let dir = downloads_dir();
        let mut growing: HashMap<PathBuf, Growing> = HashMap::new();
        let mut op: Option<Job> = None;
        // UI Automation, to read what Explorer's progress window is doing
        let ua = unsafe {
            use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance::<_, windows::Win32::UI::Accessibility::IUIAutomation>(&windows::Win32::UI::Accessibility::CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
        };
        loop {
            if let Some(dir) = &dir {
                watch_downloads(dir, &mut growing, ua.as_ref());
            }
            op = watch_copy(op, ua.as_ref());
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

pub(crate) fn downloads_dir() -> Option<PathBuf> {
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

// Only accept a progress bar whose accessible name or download row identifies this file.
fn download_fraction(ua:&windows::Win32::UI::Accessibility::IUIAutomation, name:&str)->Option<f32>{
    use windows::Win32::{System::Variant::VARIANT, UI::{Accessibility::*,WindowsAndMessaging::GetForegroundWindow}};
    if !crate::foreground_exe().is_some_and(|p|crate::is_browser(&p)) {return None}
    unsafe {
        let root=ua.ElementFromHandle(GetForegroundWindow()).ok()?;
        let cond=ua.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_ProgressBarControlTypeId.0)).ok()?;
        let all=root.FindAll(TreeScope_Descendants,&cond).ok()?;
        let walker=ua.ControlViewWalker().ok()?;
        for i in 0..all.Length().ok()?.min(32){
            let bar=all.GetElement(i).ok()?;
            if bar.CurrentIsOffscreen().unwrap_or_default().as_bool(){continue}
            let mut row=bar.clone();
            for _ in 0..3{
                let label=String::from_utf16_lossy(&row.CurrentName().unwrap_or_default());
                if label.split([' ', '\n', ',', '·']).any(|s|s==name) || label==name || label.starts_with(&format!("{name} ")) {
                    if let Ok(p)=bar.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId){
                        let low=p.CurrentMinimum().ok()?;
                        let v=(p.CurrentValue().ok()?-low)/(p.CurrentMaximum().ok()?-low);
                        if v>0. && v<1. {return Some(v as f32)}
                    }
                    if let Some(p)=percent(&label){return Some(p/100.)}
                }
                let Ok(parent)=walker.GetParentElement(&row) else{break};
                row=parent;
            }
        }
    }
    None
}

pub(crate) fn download_detail(size:u64,speed:f64,pct:Option<f32>)->String{
    let mut detail=bytes(size);
    if let Some(p)=pct.filter(|p|*p>0. && *p<1.) {
        detail.push_str(&format!(" / ≈{}",bytes((size as f64/p as f64).round() as u64)));
    }
    if speed>1.{
        detail.push_str(&format!(" · {}/s",bytes(speed as u64)));
        if let Some(seconds)=pct.and_then(|p|eta(size,speed,p)){
            detail.push_str(&format!(" · {} {}:{:02}",tr("left","còn"),seconds/60,seconds%60));
        }
    }
    detail
}
#[test]
fn detailed_download(){
    let line=download_detail(42_000_000,3_100_000.,Some(0.42));
    assert!(line.contains("42.0 MB / ≈100.0 MB")&&line.contains("3.1 MB/s")&&line.ends_with("0:19"));
    assert_eq!(download_detail(42_000_000,0.,None),"42.0 MB");
}
fn eta(size:u64,speed:f64,fraction:f32)->Option<u64>{
    if speed<=1. || !(fraction>0. && fraction<1.) {return None}
    Some((size as f64*(1./fraction as f64-1.)/speed).ceil() as u64)
}

#[test]
fn download_time(){
    assert_eq!(eta(1000,100.,0.25),Some(30));
    assert_eq!(eta(1000,0.,0.5),None);
    assert_eq!(eta(1000,100.,0.),None);
}

fn watch_downloads(dir: &Path, growing: &mut HashMap<PathBuf, Growing>,ua:Option<&windows::Win32::UI::Accessibility::IUIAutomation>) {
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
        let g = growing.entry(path.clone()).or_insert(Growing { size: *size, at: Instant::now(), speed: 0.0, total: None, checked:None });
        let dt = g.at.elapsed().as_secs_f64().max(0.2);
        if *size<g.size {g.total=None;g.speed=0.;g.checked=None;}
        if *size != g.size || dt > 2.5 {
            let v = size.saturating_sub(g.size) as f64 / dt;
            g.speed = if v==0. || g.speed == 0.0 { v } else { g.speed * 0.6 + v * 0.4 };
            g.size = *size;
            g.at = Instant::now();
        }
        // a file only just created (an empty placeholder) is not worth a line yet
        if *size > 0 {
            let name=shown_name(path);
            // UI Automation walks a browser tree. Once the size is known, sample less often.
            let interval=if g.total.is_some(){5}else{2};
            if g.checked.is_none_or(|t|t.elapsed().as_secs()>=interval) {
                g.checked=Some(Instant::now());
                if let Some(p)=ua.and_then(|u|download_fraction(u,&name)).filter(|p|*p>0. && *p<1.) {
                    g.total=Some(*size as f64/p as f64);
                }
            }
            let pct=g.total.filter(|t|*t>*size as f64).map(|t|(*size as f64/t) as f32);
            let detail=download_detail(*size,g.speed,pct);
            emit(Event::Progress { kind: DOWNLOAD, name, pct, detail, done: false, path: None });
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
    if unnamed(&base) { tr("Downloading…", "Đang tải…").to_string() } else { base }
}

/// Chrome / Edge's placeholder for a download not named yet: "Unconfirmed 1234", worded in the
/// browser's language ("Chưa xác nhận 638640", "Nicht bestätigt 1234"…): words, a space, then
/// only digits, and no file extension.
fn unnamed(base: &str) -> bool {
    if base.is_empty() {
        return true;
    }
    if base.contains('.') {
        return false;
    }
    match base.rsplit_once(' ') {
        Some((head, num)) => !head.trim().is_empty() && !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()),
        None => false,
    }
}

/// The file a finished download became: its name without the temp ending, or (Chrome names it
/// only at the end) the newest file written in the last few seconds.
fn finished(dir: &Path, temp: &Path) -> Option<PathBuf> {
    let name = temp.file_name()?.to_string_lossy().to_string();
    let base = &name[..name.len() - temp_end(&name)?.len()];
    let direct = dir.join(base);
    if !unnamed(base) && direct.is_file() {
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

/// An Explorer job going on: its kind, and (copy or move) the folder the files go to.
#[derive(Clone)]
struct Job {
    kind: u8,
    dest: Option<String>,
}

/// Explorer's progress window (copy, move, delete…): its title carries the percent, its text
/// what it does. Returns what is going on, None once it has closed.
fn watch_copy(was: Option<Job>, ua: Option<&windows::Win32::UI::Accessibility::IUIAutomation>) -> Option<Job> {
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
    let read = ua.and_then(|ua| op_kind(ua, h));
    let kind = match &read {
        Some(r) => r.0,
        None => was.as_ref().map_or(FILES, |j| j.kind),
    };
    // where the files go, once read (kept: the window drops it as it closes)
    let dest = read.as_ref().and_then(|r| r.2.clone()).or_else(|| was.as_ref().and_then(|j| j.dest.clone()));
    let job = Job { kind, dest };
    let Some(pct) = pct else { return was.map(|_| job) };
    // with the time left when Explorer knows it ("57% · 12 seconds")
    let detail = match read.and_then(|r| r.1) {
        Some(left) => format!("{pct:.0}% · {left}"),
        None => format!("{pct:.0}%"),
    };
    emit(Event::Progress { kind, name: op_name(kind, false), pct: Some(pct / 100.0), detail, done: false, path: None });
    Some(job)
}

/// The window has closed: done. A copy or move says where the files went (a click opens it).
fn end_copy(was: Option<Job>) -> Option<Job> {
    if let Some(j) = was {
        let dest = j.dest.filter(|d| matches!(j.kind, COPY | MOVE) && Path::new(d).is_dir());
        let detail = dest.as_ref().and_then(|d| Path::new(d).file_name()).map(|n| format!("{} {}", tr("to", "vào"), n.to_string_lossy())).unwrap_or_default();
        emit(Event::Progress { kind: j.kind, name: op_name(j.kind, true), pct: Some(1.0), detail, done: true, path: dest });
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
/// ("Copying 3 items from A to B", "Deleting 12 items", "Đang xóa…"), and the time it says is
/// left (shown with more details only; not while it is still working it out), and the folder
/// the files go to (the link's help text holds its full path).
fn op_kind(ua: &windows::Win32::UI::Accessibility::IUIAutomation, h: windows::Win32::Foundation::HWND) -> Option<(u8, Option<String>, Option<String>)> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{TreeScope_Descendants, UIA_AutomationIdPropertyId};
    let root = unsafe { ua.ElementFromHandle(h).ok()? };
    let texts = |id: &str| -> Vec<String> {
        unsafe {
            let Ok(cond) = ua.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(windows::core::BSTR::from(id))) else { return Vec::new() };
            let Ok(all) = root.FindAll(TreeScope_Descendants, &cond) else { return Vec::new() };
            (0..all.Length().unwrap_or(0)).filter_map(|i| all.GetElement(i).ok()?.CurrentName().ok().map(|s| String::from_utf16_lossy(&s))).collect()
        }
    };
    let help = |id: &str| -> Option<String> {
        unsafe {
            let cond = ua.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(windows::core::BSTR::from(id))).ok()?;
            let e = root.FindFirst(TreeScope_Descendants, &cond).ok()?;
            let s = String::from_utf16_lossy(&e.CurrentHelpText().ok()?);
            (!s.is_empty()).then_some(s)
        }
    };
    let lines = texts("eltStartText");
    let kinds: Vec<u8> = lines.iter().map(|l| kind_of(l)).collect();
    let first = *kinds.first()?;
    let kind = if kinds.iter().all(|k| *k == first) { first } else { FILES };
    // one job: its time left (several: none, which would it be?)
    let left = if lines.len() == 1 { texts("eltTimeRemaining").into_iter().next().and_then(|t| time_left(&t)) } else { None };
    let dest = if lines.len() == 1 && matches!(kind, COPY | MOVE) { help("eltSecondLocation") } else { None };
    Some((kind, left, dest))
}

/// Explorer's "About 1 minute and 45 seconds" (or "Khoảng 2 phút") made short: "1:45 left",
/// "25 s left"; nothing while Explorer is still working it out.
fn time_left(s: &str) -> Option<String> {
    let low = s.trim().to_lowercase();
    if low.contains("calculat") || low.contains("đang tính") {
        return None;
    }
    // each number with the word after it: hours, minutes or seconds
    let words: Vec<&str> = low.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    let mut secs = 0u64;
    let mut any = false;
    for (i, w) in words.iter().enumerate() {
        let Ok(n) = w.parse::<u64>() else { continue };
        let unit = words.get(i + 1).copied().unwrap_or("");
        let mul = if unit.starts_with("hour") || unit.starts_with("giờ") {
            3600
        } else if unit.starts_with("min") || unit.starts_with("phút") {
            60
        } else if unit.starts_with("sec") || unit.starts_with("giây") {
            1
        } else {
            continue;
        };
        secs += n * mul;
        any = true;
    }
    if !any {
        return None;
    }
    Some(if secs < 60 {
        format!("{} {secs} {}", tr("", "còn"), tr("s left", "giây")).trim().to_string()
    } else if secs < 3600 {
        format!("{} {}:{:02} {}", tr("", "còn"), secs / 60, secs % 60, tr("left", "")).trim().to_string()
    } else {
        format!("{} {}:{:02}:{:02} {}", tr("", "còn"), secs / 3600, secs / 60 % 60, secs % 60, tr("left", "")).trim().to_string()
    })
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
    fn times_left() {
        assert!(super::time_left("About 12 seconds").is_some_and(|t| t.contains("12")));
        assert!(super::time_left("1 minute and 45 seconds").is_some_and(|t| t.contains("1:45")));
        assert!(super::time_left("Khoảng 2 phút").is_some_and(|t| t.contains("2:00")));
        assert!(super::time_left("2 hours, 5 minutes").is_some_and(|t| t.contains("2:05:00")));
        assert_eq!(super::time_left("Calculating..."), None);
    }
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
        let downloading = crate::i18n::tr("Downloading…", "Đang tải…").to_string();
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/Unconfirmed 1234.crdownload")), downloading);
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/Chưa xác nhận 638640.crdownload")), downloading);
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/Nicht bestätigt 77.crdownload")), downloading);
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/report 2024.pdf.crdownload")), "report 2024.pdf");
        assert_eq!(super::shown_name(std::path::Path::new("C:/d/setup.exe.part")), "setup.exe");
    }
}

