//! Private to mig. One record contains a bounded header and optional file bytes.
//! No path from a record is ever used to remove a file.
use crate::{extras, i18n::tr, reg, shelf};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock,
        mpsc::{SyncSender, sync_channel},
    },
    time::Duration,
};
const TTL: u64 = 48 * 3600;
const MAX: u64 = 64 * 1024 * 1024;
const BUDGET: u64 = 512 * 1024 * 1024;
#[derive(Clone)]
pub struct Entry {
    pub id: u64,
    pub at: u64,
    pub kind: u8,
    pub name: String,
    pub copy: bool,
    size: u64,
}
static ITEMS: Mutex<Vec<Entry>> = Mutex::new(Vec::new());
static TX: OnceLock<SyncSender<Job>> = OnceLock::new();
enum Job {
    Add(u8, String, Option<File>),
    Restore(u64),
}
pub fn enabled() -> bool {
    reg::get_bool("Recent48", true) && !extras::private()
}
pub fn get(id: u64) -> Option<Entry> {
    if !enabled() {
        return None;
    }
    ITEMS
        .lock()
        .unwrap()
        .iter()
        .find(|r| r.id == id && shelf::now().saturating_sub(r.at) < TTL)
        .cloned()
}
// Pinning changes order only. Copies still expire at the original 48-hour deadline.
fn pins() -> Vec<u64> {
    reg::get_string("RecentPins")
        .unwrap_or_default()
        .split(',')
        .filter_map(|s| s.parse().ok())
        .collect()
}
pub fn pinned(id: u64) -> bool {
    pins().contains(&id)
}
pub fn toggle_pin(id: u64) {
    if get(id).is_none() {
        return;
    }
    let mut ids = pins();
    let add = !ids.contains(&id);
    let rows = ITEMS.lock().unwrap();
    ids.retain(|n| *n != id && rows.iter().any(|r| r.id == *n));
    drop(rows);
    if add {
        ids.insert(0, id)
    }
    reg::set_string(
        "RecentPins",
        &ids.iter().map(u64::to_string).collect::<Vec<_>>().join(","),
    );
}
fn local_day(at: u64) -> i64 {
    use windows::Win32::{Foundation::FILETIME, Storage::FileSystem::FileTimeToLocalFileTime};
    let t = at.saturating_add(11644473600).saturating_mul(10_000_000);
    let utc = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let mut local = FILETIME::default();
    if unsafe { FileTimeToLocalFileTime(&utc, &mut local) }.is_err() {
        local = utc
    }
    (((local.dwHighDateTime as u64) << 32 | local.dwLowDateTime as u64) / 864000000000) as i64
}
fn matches_type(r: &Entry, kind: u8) -> bool {
    let ext = Path::new(&r.name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let file = matches!(r.kind, 1 | 2 | 5);
    match kind {
        1 => file,
        2 => {
            file && matches!(
                ext.as_str(),
                "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "heic"
            )
        }
        3 => {
            file && matches!(
                ext.as_str(),
                "mp3" | "mp4" | "mkv" | "webm" | "wav" | "mov" | "m4a"
            )
        }
        4 => {
            file && matches!(
                ext.as_str(),
                "pdf" | "doc" | "docx" | "txt" | "xlsx" | "pptx" | "md" | "csv"
            )
        }
        5 => !file,
        _ => true,
    }
}
pub fn page(filter: &str, offset: usize, day: u8, kind: u8) -> (Vec<Entry>, usize, usize) {
    if !enabled() {
        return Default::default();
    }
    let now = shelf::now();
    let low = filter.trim().to_lowercase();
    let rows = ITEMS.lock().unwrap();
    let today = local_day(now);
    let mut found: Vec<_> = rows
        .iter()
        .filter(|r| {
            now.saturating_sub(r.at) < TTL
                && (day == 0 || today - local_day(r.at) == day as i64 - 1)
                && matches_type(r, kind)
                && (low.is_empty()
                    || r.name.to_lowercase().contains(&low)
                    || label(r.kind).to_lowercase().contains(&low))
        })
        .collect();
    let pinned: std::collections::HashSet<_> = pins().into_iter().collect();
    if !pinned.is_empty() {
        found.sort_by_key(|r| !pinned.contains(&r.id));
    }
    let total = found.len();
    let first = offset.min(total.saturating_sub(1) / 4 * 4);
    (
        found.into_iter().skip(first).take(4).cloned().collect(),
        total,
        first,
    )
}
pub fn preview() {
    let now = shelf::now();
    *ITEMS.lock().unwrap() = [
        (2, "mig-demo.zip", true),
        (0, "15% của 200", false),
        (3, "Định dạng JSON", false),
        (5, "Ghi chú.txt", true),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (kind, name, copy))| Entry {
        id: i as u64,
        at: now - 120 - i as u64 * 600,
        kind,
        name: name.into(),
        copy,
        size: 0,
    })
    .collect()
}
pub fn log(kind: u8, text: &str) {
    if let Some(tx) = TX.get().filter(|_| enabled() && !text.trim().is_empty()) {
        let _ = tx.try_send(Job::Add(
            kind,
            text.trim().chars().take(512).collect(),
            None,
        ));
    }
}
pub fn file(path: &str, kind: u8) {
    let Some(tx) = TX.get().filter(|_| enabled()) else {
        return;
    };
    let p = Path::new(path);
    let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    // Keep a read handle so a subsequent removal cannot redirect the snapshot.
    let src = if regular(p) { File::open(p).ok() } else { None };
    let _ = tx.try_send(Job::Add(kind, name.to_string(), src));
}
fn regular(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    p.symlink_metadata()
        .is_ok_and(|m| m.is_file() && m.file_attributes() & 0x400 == 0)
}
fn ready(dir: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    dir.symlink_metadata()
        .is_ok_and(|m| m.is_dir() && m.file_attributes() & 0x400 == 0)
}
fn record(dir: &Path, id: u64) -> PathBuf {
    dir.join(format!("mig-{id:016x}.snapshot"))
}
fn header(r: &Entry) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(&(r.at, r.kind, &r.name, r.copy, r.size)).unwrap();
    bytes.push(10);
    bytes
}
fn read_record(dir: &Path, id: u64) -> Option<(Entry, File)> {
    use std::io::BufRead;
    let path = record(dir, id);
    if !regular(&path) {
        return None;
    }
    let mut f = File::open(path).ok()?;
    let mut line = Vec::new();
    std::io::BufReader::new((&mut f).take(8192))
        .read_until(10, &mut line)
        .ok()?;
    let (at, kind, name, copy, size) = serde_json::from_slice(&line).ok()?;
    let r = Entry {
        id,
        at,
        kind,
        name,
        copy,
        size,
    };
    if header(&r) != line {
        return None;
    }
    use std::io::Seek;
    f.seek(io::SeekFrom::Start(line.len() as u64)).ok()?;
    Some((r, f))
}
fn load(dir: &Path, now: u64) -> Vec<Entry> {
    let mut out = vec![];
    if !ready(dir) {
        return out;
    }
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = file.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix("mig-")?.strip_suffix(".snapshot"))
            .filter(|s| s.len() == 16)
            .and_then(|s| u64::from_str_radix(s, 16).ok())
        else {
            continue;
        };
        if let Some((r, _)) = read_record(dir, id) {
            if now.saturating_sub(r.at) >= TTL {
                let _ = fs::remove_file(record(dir, id));
            } else {
                out.push(r)
            }
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r.at));
    out
}
fn save(
    dir: &Path,
    items: &[Entry],
    kind: u8,
    name: String,
    src: Option<File>,
) -> io::Result<Entry> {
    let id = u64::from_str_radix(&crate::remote::token()[..16], 16).unwrap();
    let size = src
        .as_ref()
        .and_then(|f| f.metadata().ok())
        .map(|m| m.len())
        .unwrap_or(u64::MAX);
    let copy =
        size <= MAX && items.iter().fold(size, |sum, r| sum.saturating_add(r.size)) <= BUDGET;
    let r = Entry {
        id,
        at: shelf::now(),
        kind,
        name,
        copy,
        size: if copy { size } else { 0 },
    };
    let path = record(dir, id);
    let mut f = File::create_new(&path)?;
    let result = (|| {
        f.write_all(&header(&r))?;
        if let Some(src) = src.filter(|_| copy) {
            if io::copy(&mut src.take(size), &mut f)? != size {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
        }
        f.flush()
    })();
    drop(f);
    if result.is_err() {
        let _ = fs::remove_file(path);
    }
    result.map(|_| r)
}
fn recover(dir: &Path, id: u64, to: &Path) -> Option<String> {
    let (r, mut f) = read_record(dir, id)?;
    if !r.copy
        || r.size > MAX
        || f.metadata().ok()?.len() != r.size + header(&r).len() as u64
        || shelf::now().saturating_sub(r.at) >= TTL
        || r.name.contains(['/', '\\', ':'])
        || r.name.is_empty()
    {
        return None;
    }
    let dest = to.join(format!("mig-{}-{}", &crate::remote::token()[..6], r.name));
    let mut out = File::create_new(&dest).ok()?;
    // Restored files may have come from the internet. Keep Windows' download warning.
    let marked = fs::write(
        format!("{}:Zone.Identifier", dest.display()),
        b"[ZoneTransfer]\r\nZoneId=3\r\n",
    );
    if marked.is_err() || io::copy(&mut f, &mut out).ok() != Some(r.size) {
        drop(out);
        let _ = fs::remove_file(dest);
        return None;
    }
    Some(dest.to_string_lossy().into_owned())
}
pub fn restore(id: u64) -> bool {
    enabled()
        && TX
            .get()
            .is_some_and(|t| t.try_send(Job::Restore(id)).is_ok())
}
pub fn start() {
    let (tx, rx) = sync_channel(32);
    if TX.set(tx).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let dir = if std::env::var_os("ISLAND_SETTINGS").is_some() {
            reg::settings_path().with_extension("recent48")
        } else if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            PathBuf::from(local).join("mig").join("recent48")
        } else {
            return;
        };
        if fs::create_dir_all(&dir).is_err() || !ready(&dir) {
            return;
        }
        let mut entries = load(&dir, shelf::now());
        let mut last = std::time::Instant::now();
        *ITEMS.lock().unwrap() = entries.clone();
        loop {
            let job = rx.recv_timeout(Duration::from_secs(60));
            if !ready(&dir) {
                break;
            }
            if last.elapsed().as_secs() >= 60 {
                let now = shelf::now();
                entries.retain(|r| {
                    if now.saturating_sub(r.at) < TTL {
                        return true;
                    }
                    let path = record(&dir, r.id);
                    fs::remove_file(path).is_err_and(|e| e.kind() != io::ErrorKind::NotFound)
                });
                last = std::time::Instant::now();
                *ITEMS.lock().unwrap() = entries.clone();
            }
            if !enabled() {
                continue;
            }
            match job {
                Ok(Job::Add(kind, name, src)) => {
                    if entries.len() >= 2000 {
                        continue;
                    }
                    if let Ok(r) = save(&dir, &entries, kind, name, src) {
                        ITEMS.lock().unwrap().insert(0, r.clone());
                        entries.insert(0, r);
                    }
                }
                Ok(Job::Restore(id)) => {
                    let restored = shelf::folder().and_then(|d| recover(&dir, id, Path::new(&d)));
                    let ok = restored.is_some();
                    if let Some(p) = restored {
                        shelf::put(p, false);
                    }
                    crate::events::emit(crate::events::Event::RecentResult(ok));
                }
                _ => continue,
            }
            crate::events::emit(crate::events::Event::Redraw);
        }
    });
}
pub fn label(kind: u8) -> &'static str {
    match kind {
        0 => tr("Search", "Tìm kiếm"),
        1 => tr("Shelf", "Kệ"),
        2 => tr("Download", "Tải xuống"),
        3 => tr("Text", "Văn bản"),
        5 => tr("Removed from Shelf", "Gỡ khỏi Kệ"),
        6 => tr("Shortcut", "Lối tắt"),
        7 => tr("Opened", "Đã mở"),
        _ => tr("Settings", "Cài đặt"),
    }
}
#[test]
fn isolated_retention() {
    let dir = std::env::temp_dir().join(crate::remote::token());
    fs::create_dir(&dir).unwrap();
    let original = dir.join("test.txt");
    fs::write(&original, b"sample").unwrap();
    let foreign = dir.join("unrelated.txt");
    fs::write(&foreign, b"keep").unwrap();
    let item = save(
        &dir,
        &[],
        1,
        "test.txt".into(),
        Some(File::open(&original).unwrap()),
    )
    .unwrap();
    fs::remove_file(original).unwrap();
    let restored = recover(&dir, item.id, &dir).unwrap();
    assert_eq!(fs::read(&restored).unwrap(), b"sample");
    assert_eq!(load(&dir, item.at + TTL - 1).len(), 1);
    assert!(load(&dir, item.at + TTL).is_empty());
    assert!(!record(&dir, item.id).exists());
    assert!(Path::new(&restored).exists());
    assert_eq!(fs::read(&foreign).unwrap(), b"keep");
    fs::remove_file(foreign).unwrap();
    fs::remove_file(restored).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn quota_and_incomplete_copy() {
    let dir = std::env::temp_dir().join(crate::remote::token());
    fs::create_dir(&dir).unwrap();
    let source = dir.join("span.txt");
    fs::write(&source, b"abcd").unwrap();
    let mut sample = save(
        &dir,
        &[],
        1,
        "span.txt".into(),
        Some(File::open(&source).unwrap()),
    )
    .unwrap();
    let stored = record(&dir, sample.id);
    File::options()
        .write(true)
        .open(&stored)
        .unwrap()
        .set_len(header(&sample).len() as u64 + 1)
        .unwrap();
    assert!(recover(&dir, sample.id, &dir).is_none());
    sample.size = BUDGET;
    let meta = save(
        &dir,
        &[sample],
        1,
        "span.txt".into(),
        Some(File::open(&source).unwrap()),
    )
    .unwrap();
    assert!(!meta.copy);
    assert!(recover(&dir, meta.id, &dir).is_none());
    for file in [source, stored, record(&dir, meta.id)] {
        fs::remove_file(file).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}

#[test]
fn history_types_and_day() {
    let mut e = Entry {
        id: 1,
        at: 1,
        kind: 2,
        copy: true,
        size: 1,
        name: "Đi chơi.PNG".into(),
    };
    assert!(matches_type(&e, 2) && !matches_type(&e, 3));
    e.kind = 0;
    assert!(!matches_type(&e, 2) && matches_type(&e, 5));
    assert_eq!(local_day(1700000000 + 86400) - local_day(1700000000), 1);
}
