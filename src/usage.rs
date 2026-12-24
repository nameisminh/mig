//! How the computer is used, day by day: how long it was on, how long someone was at it, and
//! how long each app was in front. Kept on this computer only, in %APPDATA%\mig\usage.json
//! (the last DAYS days); `report()` writes a readable summary of today, 7 and 30 days beside it.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How often the app in front is looked at, seconds.
const TICK: u64 = 10;
/// Away from the keyboard and mouse this long: not counted as use (still as "on").
const IDLE: u64 = 5 * 60;
/// Days kept in the file.
pub const DAYS: usize = 31;

/// One day: seconds on, seconds in use, and seconds per app (its name as shown).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub on: u64,
    pub active: u64,
    pub apps: BTreeMap<String, u64>,
    /// seconds an app played music or a video while another was in front
    pub behind: BTreeMap<String, u64>,
}

/// app name → its program (for its icon), as seen; kept in the file too
static EXES: Mutex<BTreeMap<String, String>> = Mutex::new(BTreeMap::new());
/// the media app playing now (its name as the system gives it: "Spotify.exe", "MSEdge"…)
static PLAYING: Mutex<Option<String>> = Mutex::new(None);

/// What plays now (music or a video), by the app playing it; None when nothing plays.
pub fn set_playing(source: Option<&str>) {
    let mut p = PLAYING.lock().unwrap();
    if p.as_deref() != source {
        *p = source.map(String::from);
    }
}

/// The program an app (by its name as counted) runs from, if it was seen.
pub fn exe_of(name: &str) -> Option<String> {
    EXES.lock().unwrap().get(name).cloned()
}

/// The program an app runs from, looked for when it wasn't seen in front yet (counted by an
/// older mig, or only heard playing): among the programs running now, then the Start menu's
/// shortcuts. Slow (it reads many programs' descriptions): off the drawing thread only.
pub fn find_exe(name: &str) -> Option<String> {
    if let Some(e) = exe_of(name).filter(|path| std::path::Path::new(path).is_file()) {
        return Some(e);
    }
    let want = name.to_lowercase();
    let fits = |exe: &str| {
        let f = exe.rsplit('\\').next().unwrap_or(exe).to_lowercase();
        let stem = f.strip_suffix(".exe").unwrap_or(&f).to_string();
        stem == want || app_name(exe).to_lowercase() == want
    };
    // running now
    for exe in running_exes() {
        let f = exe.rsplit('\\').next().unwrap_or(&exe).to_lowercase();
        if NOT_APPS.contains(&f.as_str()) || exe.to_lowercase().contains("\\windows\\system32\\") {
            continue;
        }
        if fits(&exe) {
            EXES.lock().unwrap().insert(name.to_string(), exe.clone());
            return Some(exe);
        }
    }
    // a Start menu shortcut by that name ("Discord.lnk"): the program it starts
    let roots = [std::env::var("APPDATA").ok().map(|a| format!("{a}\\Microsoft\\Windows\\Start Menu\\Programs")), std::env::var("ProgramData").ok().map(|a| format!("{a}\\Microsoft\\Windows\\Start Menu\\Programs"))];
    for root in roots.into_iter().flatten() {
        if let Some(exe) = shortcut_named(std::path::Path::new(&root), &want, 0) {
            EXES.lock().unwrap().insert(name.to_string(), exe.clone());
            return Some(exe);
        }
    }
    None
}

/// A program running now by its file name ("pathofexile.exe"): its full path, and its name as
/// shown ("Path of Exile", from its description). Slow: off the drawing thread only.
pub fn running_app(file: &str) -> Option<(String, String)> {
    let file = file.to_lowercase();
    let path = running_exes().into_iter().find(|e| e.rsplit('\\').next().unwrap_or(e).to_lowercase() == file)?;
    let name = app_name(&path);
    Some((path, name))
}

/// A shortcut called `want` (lower case, without ".lnk") under `dir`: the .exe it points at.
fn shortcut_named(dir: &std::path::Path, want: &str, depth: u8) -> Option<String> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                if let Some(x) = shortcut_named(&p, want, depth + 1) {
                    return Some(x);
                }
            }
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))
            && p.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == want)
        {
            if let Some(t) = lnk_target(&p).filter(|t| t.to_lowercase().ends_with(".exe") && std::path::Path::new(t).is_file()) {
                return Some(t);
            }
        }
    }
    None
}

/// The programs running now (full paths, each once).
fn running_exes() -> Vec<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    use windows::Win32::System::Threading::*;
    let mut out: Vec<String> = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let mut buf = [0u16; 520];
                    let mut n = buf.len() as u32;
                    if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok() {
                        let s = String::from_utf16_lossy(&buf[..n as usize]);
                        if !out.contains(&s) {
                            out.push(s);
                        }
                    }
                    let _ = CloseHandle(p);
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// The counted name of the media app called `source` ("Spotify.exe", "MSEdge", "Chrome"): the
/// app seen in front whose program matches, else the source itself, tidied.
fn media_name(source: &str) -> String {
    let s = source.rsplit(['\\', '/', '!']).next().unwrap_or(source).to_ascii_lowercase();
    let s = s.strip_suffix(".exe").unwrap_or(&s).to_string();
    let exes = EXES.lock().unwrap();
    for (name, exe) in exes.iter() {
        let f = exe.rsplit('\\').next().unwrap_or(exe).to_ascii_lowercase();
        let stem = f.strip_suffix(".exe").unwrap_or(&f);
        if stem == s || (s.len() >= 4 && stem.contains(&s)) || (stem.len() >= 4 && s.contains(stem)) {
            return name.clone();
        }
    }
    let mut out = s;
    if let Some(f) = out.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    out
}

/// date "2026-12-13" → that day
static DATA: Mutex<Option<BTreeMap<String, Day>>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    crate::reg::settings_path().with_file_name("usage.json")
}

fn load() -> BTreeMap<String, Day> {
    let Ok(s) = std::fs::read_to_string(path()) else { return BTreeMap::new() };
    let Ok(v) = serde_json::from_str::<Value>(s.trim_start_matches('\u{feff}')) else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    if let Some(days) = v["days"].as_object() {
        for (date, d) in days {
            let map = |k: &str| d[k].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect()).unwrap_or_default();
            out.insert(date.clone(), Day { on: d["on"].as_u64().unwrap_or(0), active: d["active"].as_u64().unwrap_or(0), apps: map("apps"), behind: map("behind") });
        }
    }
    if let Some(m) = v["exes"].as_object() {
        let mut exes = EXES.lock().unwrap();
        for (k, e) in m {
            if let Some(e) = e.as_str() {
                exes.entry(k.clone()).or_insert_with(|| e.to_string());
            }
        }
    }
    out
}

fn save(data: &BTreeMap<String, Day>) {
    let days: serde_json::Map<String, Value> =
        data.iter().map(|(k, d)| (k.clone(), json!({ "on": d.on, "active": d.active, "apps": d.apps, "behind": d.behind }))).collect();
    // the programs of the apps still in the file
    let exes: serde_json::Map<String, Value> = {
        let e = EXES.lock().unwrap();
        e.iter().filter(|(n, _)| data.values().any(|d| d.apps.contains_key(*n) || d.behind.contains_key(*n))).map(|(n, p)| (n.clone(), json!(p))).collect()
    };
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    // written beside and then moved over, so a crash never leaves half a file
    let tmp = p.with_extension("json.tmp");
    if std::fs::write(&tmp, serde_json::to_string(&json!({ "days": days, "exes": exes })).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&tmp, &p);
    }
}

/// Today's date here, "2026-12-13".
pub fn today() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// The date `n` days before `date` ("2026-12-13", 1 → "2026-12-12").
fn days_before(date: &str, n: u32) -> String {
    let p: Vec<i64> = date.split('-').filter_map(|s| s.parse().ok()).collect();
    let (y, m, d) = (p.first().copied().unwrap_or(1970), p.get(1).copied().unwrap_or(1), p.get(2).copied().unwrap_or(1));
    // through the day number since 1970 (civil from days, H. Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let z = era * 146097 + doe - 719468 - n as i64;
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Seconds since the last key press or mouse move.
fn idle_secs() -> u64 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if !unsafe { GetLastInputInfo(&mut li) }.as_bool() {
        return 0;
    }
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    now.wrapping_sub(li.dwTime) as u64 / 1000
}

/// Programs that are Windows itself, not an app someone uses.
const NOT_APPS: [&str; 6] = ["lockapp.exe", "mig.exe", "searchhost.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe", "textinputhost.exe"];

/// The program a process runs.
pub fn exe_path(pid: u32) -> Option<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::*;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]))
    }
}

/// The app in front: its name as shown ("Google Chrome", from the program's description),
/// None for the desktop, the lock screen and Windows' own parts.
fn front_app() -> Option<String> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let h = unsafe { GetForegroundWindow() };
    if h.0.is_null() {
        return None;
    }
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    let exe = exe_path(pid)?;
    let file = exe.rsplit('\\').next().unwrap_or(&exe).to_lowercase();
    if NOT_APPS.contains(&file.as_str()) {
        return None;
    }
    if file == "explorer.exe" {
        // the desktop and the taskbar are Explorer too: only its folder windows count
        let mut cls = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut cls) } as usize;
        let cls = String::from_utf16_lossy(&cls[..n]);
        return (cls == "CabinetWClass").then(|| crate::i18n::tr("File Explorer", "File Explorer").to_string());
    }
    if file == "applicationframehost.exe" {
        // a Store app: its window's title is its name
        let mut t = [0u16; 128];
        let n = unsafe { GetWindowTextW(h, &mut t) } as usize;
        let t = String::from_utf16_lossy(&t[..n]);
        return (!t.is_empty()).then_some(t);
    }
    Some(app_name(&exe))
}

/// A program's name as shown: its description ("Google Chrome"), else its file name.
pub fn app_name(exe: &str) -> String {
    static CACHE: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    if let Some((_, n)) = CACHE.lock().unwrap().iter().find(|(e, _)| e == exe) {
        return n.clone();
    }
    let stem = exe.rsplit('\\').next().unwrap_or(exe).trim_end_matches(".exe").trim_end_matches(".EXE");
    let name = description(exe).filter(|d| !d.trim().is_empty() && d.chars().count() <= 40).unwrap_or_else(|| {
        let mut s = stem.to_string();
        if let Some(f) = s.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        s
    });
    let mut c = CACHE.lock().unwrap();
    if c.len() > 200 {
        c.clear();
    }
    c.push((exe.to_string(), name.clone()));
    EXES.lock().unwrap().insert(name.clone(), exe.to_string());
    name
}

/// The "FileDescription" a program carries in its version information.
fn description(exe: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::*;
    use windows::core::{HSTRING, PCWSTR};
    let path = HSTRING::from(exe);
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, buf.as_mut_ptr() as *mut _).ok()?;
        // the first language the file has
        let (mut p, mut n) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(buf.as_ptr() as *const _, &HSTRING::from("\\VarFileInfo\\Translation"), &mut p, &mut n).as_bool() || n < 4 {
            return None;
        }
        let lang = *(p as *const u16);
        let cp = *(p as *const u16).add(1);
        let key = HSTRING::from(format!("\\StringFileInfo\\{lang:04x}{cp:04x}\\FileDescription"));
        if !VerQueryValueW(buf.as_ptr() as *const _, PCWSTR(key.as_ptr()), &mut p, &mut n).as_bool() || n == 0 {
            return None;
        }
        let s = std::slice::from_raw_parts(p as *const u16, n as usize);
        let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
        Some(String::from_utf16_lossy(&s[..end]).trim().to_string())
    }
}

/// Start counting (a thread, for as long as mig runs). Not in snapshot and test runs.
pub fn start() {
    if std::env::var_os("ISLAND_SNAP").is_some() || cfg!(test) {
        return;
    }
    std::thread::spawn(|| {
        let mut saved = Instant::now();
        let mut last = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(TICK));
            // a sleep or hibernation in between is not time on: count at most a tick or two
            let gone = last.elapsed().as_secs().min(TICK * 2);
            last = Instant::now();
            let here = idle_secs() < IDLE;
            let app = if here { front_app() } else { None };
            let mut g = DATA.lock().unwrap();
            let data = g.get_or_insert_with(load);
            let day = data.entry(today()).or_default();
            day.on += gone;
            if here {
                day.active += gone;
            }
            // music or a video playing from an app behind the one in front: its time behind
            let playing = PLAYING.lock().unwrap().clone();
            if let Some(m) = playing.map(|s| media_name(&s)).filter(|m| app.as_ref() != Some(m)) {
                *day.behind.entry(m).or_default() += gone;
            }
            if let Some(app) = app {
                let used = day.apps.entry(app.clone()).or_default();
                let before = *used;
                *used += gone;
                let limit = limit(&app);
                if over(before, *used, limit as u64 * 60) {
                    crate::events::emit(crate::events::Event::AppLimit { app, used: *used, limit });
                }
            }
            while data.len() > DAYS {
                let first = data.keys().next().cloned().unwrap_or_default();
                data.remove(&first);
            }
            if saved.elapsed() >= Duration::from_secs(60) {
                saved = Instant::now();
                save(data);
            }
        }
    });
}

/// How long an app may be used a day before mig says so, minutes (a click on it in Screen time
/// goes to the next; 0: as long as one likes).
pub const LIMITS: [u32; 6] = [0, 30, 60, 90, 120, 180];
/// ... and again after so long over it.
const OVER: u64 = 15 * 60;

/// The apps with a limit, by name: kept as "name TAB minutes", a line each.
fn limits() -> BTreeMap<String, u32> {
    let s = crate::reg::get_string("AppLimits").unwrap_or_default();
    s.lines().filter_map(|l| l.rsplit_once('\t')).filter_map(|(a, m)| Some((a.to_string(), m.parse().ok().filter(|m| *m > 0)?))).collect()
}

pub fn limit(app: &str) -> u32 {
    limits().get(app).copied().unwrap_or(0)
}

/// The next choice for an app.
pub fn next_limit(app: &str) {
    let mut all = limits();
    let now = all.remove(app).unwrap_or(0);
    let next = LIMITS.iter().copied().find(|m| *m > now).unwrap_or(0);
    if next > 0 {
        all.insert(app.replace(['\t', '\n', '\r'], " "), next);
    }
    crate::reg::set_string("AppLimits", &all.iter().map(|(a, m)| format!("{a}\t{m}")).collect::<Vec<_>>().join("\n"));
}

/// Whether to speak up as an app's time today goes from `before` to `after` (s).
fn over(before: u64, after: u64, limit: u64) -> bool {
    let steps = |t: u64| if t < limit { 0 } else { (t - limit) / OVER + 1 };
    limit > 0 && steps(after) > steps(before)
}

/// Forget what was counted over the last `days` days (1: today).
pub fn forget(days: u32) {
    let mut g = DATA.lock().unwrap();
    let data = g.get_or_insert_with(load);
    let t = today();
    for k in 0..days {
        data.remove(&days_before(&t, k));
    }
    save(data);
}

/// Write what is counted so far (when mig is closing).
pub fn flush() {
    if let Some(d) = DATA.lock().unwrap().as_ref() {
        save(d);
    }
}

/// The last `days` days added up (1: today): on, in use, and the apps, the most used first;
/// with each day's use, oldest first (for the chart).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub on: u64,
    pub active: u64,
    pub apps: Vec<(String, u64)>,
    /// (date "12-13", seconds in use)
    pub per_day: Vec<(String, u64)>,
    /// app → seconds it played behind another
    pub behind: BTreeMap<String, u64>,
}

pub fn summary(days: u32) -> Summary {
    let mut g = DATA.lock().unwrap();
    let data = g.get_or_insert_with(load);
    sum(data, &today(), days)
}

fn sum(data: &BTreeMap<String, Day>, today: &str, days: u32) -> Summary {
    let mut s = Summary::default();
    let mut apps: BTreeMap<&str, u64> = BTreeMap::new();
    for k in (0..days).rev() {
        let date = days_before(today, k);
        let d = data.get(&date);
        s.per_day.push((date.get(5..).unwrap_or(&date).to_string(), d.map_or(0, |d| d.active)));
        if let Some(d) = d {
            s.on += d.on;
            s.active += d.active;
            for (a, t) in &d.apps {
                *apps.entry(a).or_default() += t;
            }
            for (a, t) in &d.behind {
                *s.behind.entry(a.clone()).or_default() += t;
                // played only behind: still listed among the apps
                apps.entry(a.as_str()).or_default();
            }
        }
    }
    s.apps = apps.into_iter().map(|(a, t)| (a.to_string(), t)).collect();
    s.apps.sort_by(|a, b| b.1.cmp(&a.1));
    s
}

/// "3 h 05" / "12 min".
pub fn hm(secs: u64) -> String {
    let m = secs / 60;
    if m >= 60 { format!("{}h{:02}", m / 60, m % 60) } else { format!("{m} {}", crate::i18n::tr("min", "phút")) }
}

/// Write the summary (today, 7 days, 30 days) as text beside the data, and open it.
pub fn report() {
    flush();
    let mut out = String::new();
    for (days, name) in [(1, crate::i18n::tr("Today", "Hôm nay")), (7, crate::i18n::tr("Last 7 days", "7 ngày qua")), (30, crate::i18n::tr("Last 30 days", "30 ngày qua"))] {
        let s = summary(days);
        out += &format!("== {name} ==\r\n");
        out += &format!("{}: {}\r\n", crate::i18n::tr("Computer on", "Máy bật"), hm(s.on));
        out += &format!("{}: {}\r\n", crate::i18n::tr("In use", "Đang dùng"), hm(s.active));
        if days > 1 {
            out += &format!("{}: {}\r\n", crate::i18n::tr("A day on average", "Trung bình mỗi ngày"), hm(s.active / days as u64));
        }
        for (app, t) in s.apps.iter().take(15) {
            out += &format!("  {:<32} {}\r\n", app, hm(*t));
        }
        out += "\r\n";
    }
    let p = path().with_file_name(crate::i18n::tr("usage summary.txt", "tong ket su dung.txt"));
    // with a BOM, so Notepad reads the accents right
    if std::fs::write(&p, [&[0xEF, 0xBB, 0xBF][..], out.as_bytes()].concat()).is_ok() {
        crate::controls::open_url(&p.to_string_lossy());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_up_at_the_limit_and_past_it() {
        let hour = 3600;
        assert!(!over(hour - 20, hour - 10, hour));
        assert!(over(hour - 5, hour + 5, hour) && !over(hour + 5, hour + 15, hour));
        assert!(over(hour + 895, hour + 905, hour) && !over(hour + 905, hour + 915, hour));
        // set when the app was used for long already: not a word until the next quarter
        assert!(!over(5 * hour, 5 * hour + 10, 0));
        assert_eq!((0..7200).step_by(10).filter(|&t| over(t, t + 10, hour)).count(), 5);
    }

    #[test]
    fn dates() {
        assert_eq!(days_before("2026-12-13", 0), "2026-12-13");
        assert_eq!(days_before("2026-12-13", 13), "2026-11-30");
        assert_eq!(days_before("2026-03-01", 1), "2026-02-28");
        assert_eq!(days_before("2024-03-01", 1), "2024-02-29");
        assert_eq!(days_before("2027-01-01", 1), "2026-12-31");
    }

    #[test]
    fn sums() {
        let mut data = BTreeMap::new();
        let day = |on, active, apps: &[(&str, u64)]| Day { on, active, apps: apps.iter().map(|(a, t)| (a.to_string(), *t)).collect(), ..Default::default() };
        data.insert("2026-12-13".to_string(), day(3600, 3000, &[("Chrome", 2000), ("Code", 1000)]));
        data.insert("2026-12-12".to_string(), day(7200, 6000, &[("Code", 5000)]));
        data.insert("2026-11-01".to_string(), day(100, 100, &[("Old", 100)]));
        let t = sum(&data, "2026-12-13", 1);
        assert_eq!((t.on, t.active), (3600, 3000));
        assert_eq!(t.apps[0], ("Chrome".to_string(), 2000));
        let w = sum(&data, "2026-12-13", 7);
        assert_eq!(w.active, 9000);
        assert_eq!(w.apps[0], ("Code".to_string(), 6000));
        assert_eq!(w.per_day.len(), 7);
        assert_eq!(w.per_day[6], ("12-13".to_string(), 3000));
        assert_eq!(sum(&data, "2026-12-13", 30).apps.len(), 2);
    }
}

/// The days the Screen time page adds up: 1 (today), 7 or 30; kept.
pub fn range() -> u32 {
    match crate::reg::get_dword(crate::reg::SETTINGS, "UsageDays") {
        Some(d @ (7 | 30)) => d,
        _ => 1,
    }
}
pub fn set_range(days: u32) {
    crate::reg::set_dword(crate::reg::SETTINGS, "UsageDays", days);
}

#[cfg(test)]
mod name_tests {
    /// Programs are named by their description, as Task Manager does.
    #[test]
    fn names() {
        assert_eq!(super::app_name("C:\\Windows\\System32\\notepad.exe"), "Notepad");
        assert_eq!(super::app_name("C:\\nowhere\\some-tool.exe"), "Some-tool");
    }
}

/// Where a shortcut (.lnk) points (COM must be set up on this thread).
fn lnk_target(p: &std::path::Path) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IPersistFile, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    use windows::core::{HSTRING, Interface};
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(p.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 520];
        link.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        (n > 0).then(|| String::from_utf16_lossy(&buf[..n]))
    }
}

/// A program with this file name ("translucenttb.exe", any case) is running now: the names
/// only, no process opened (cheap enough to ask every few seconds).
pub fn process_running(file: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut found = false;
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(file) {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    found
}
