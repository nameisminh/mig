//! Settings (a file, see below), registry helpers: "start with Windows", and mic/camera in-use detection.

use windows::Win32::Foundation::MAX_PATH;
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_SZ, RRF_RT_REG_DWORD, RRF_RT_REG_QWORD, RRF_RT_REG_SZ,
    RegCloseKey, RegDeleteKeyValueW, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PWSTR};

pub const SETTINGS: &str = r"Software\RustDynamicIsland";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "mig";
/// the Run value name before the app was renamed to mig
const OLD_RUN_NAME: &str = "Dynamic Island";

pub fn get_bool(name: &str, default: bool) -> bool {
    get_dword(SETTINGS, name).map(|v| v != 0).unwrap_or(default)
}

/// Read a DWORD under HKCU.
pub fn get_dword(key: &str, name: &str) -> Option<u32> {
    if key == SETTINGS {
        return store_get(name).and_then(|v| v.trim().parse().ok());
    }
    let mut v = 0u32;
    let mut size = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    if r.is_ok() { Some(v) } else { None }
}

/// Read a string setting.
pub fn get_string(name: &str) -> Option<String> {
    store_get(name)
}

/// Write a string setting.
pub fn set_string(name: &str, value: &str) {
    store_set(name, value.to_string());
}

pub fn set_bool(name: &str, value: bool) {
    set_dword(SETTINGS, name, value as u32);
}

/// Write a DWORD under HKCU.
pub fn set_dword(key: &str, name: &str, v: u32) {
    if key == SETTINGS {
        return store_set(name, v.to_string());
    }
    unsafe {
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(key),
            &HSTRING::from(name),
            REG_DWORD.0,
            Some(&v as *const u32 as *const _),
            4,
        );
    }
}

pub fn autostart() -> bool {
    let mut size = 0u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN),
            &HSTRING::from(RUN_NAME),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
    }
}

/// The app used to be called "Dynamic Island" (rust-dynamic-island.exe): move its
/// start-with-Windows entry to the new name, and point it at mig.exe once that is what runs.
pub fn migrate_autostart() {
    move_old_run_value();
    // the entry still names the old exe while this is mig.exe: follow the rename
    let mut buf = [0u16; MAX_PATH as usize * 2];
    let mut size = (buf.len() * 2) as u32;
    let cur = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN),
            &HSTRING::from(RUN_NAME),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if cur.is_err() {
        return;
    }
    let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let value = String::from_utf16_lossy(&buf[..n]).to_lowercase();
    let exe = std::env::current_exe().map(|p| p.display().to_string().to_lowercase()).unwrap_or_default();
    // only when mig.exe sits where the old exe was (a dev build elsewhere must not take over)
    let same_dir = exe.strip_suffix("mig.exe").is_some_and(|dir| value.contains(&format!("{dir}rust-dynamic-island.exe")));
    if same_dir {
        set_autostart(true);
    }
}

fn move_old_run_value() {
    unsafe {
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let mut size = (buf.len() * 2) as u32;
        let old = RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN),
            &HSTRING::from(OLD_RUN_NAME),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        );
        if old.is_err() {
            return;
        }
        let n = (size as usize / 2).min(buf.len());
        let _ = RegSetKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN),
            &HSTRING::from(RUN_NAME),
            REG_SZ.0,
            Some(buf.as_ptr() as *const _),
            (n * 2) as u32,
        );
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &HSTRING::from(OLD_RUN_NAME));
    }
}

pub fn set_autostart(on: bool) {
    unsafe {
        if on {
            let mut buf = [0u16; MAX_PATH as usize * 2];
            let n = GetModuleFileNameW(None, &mut buf) as usize;
            let cmd = format!("\"{}\"", String::from_utf16_lossy(&buf[..n]));
            let wide: Vec<u16> = cmd.encode_utf16().chain(Some(0)).collect();
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN),
                &HSTRING::from(RUN_NAME),
                REG_SZ.0,
                Some(wide.as_ptr() as *const _),
                (wide.len() * 2) as u32,
            );
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &HSTRING::from(RUN_NAME));
        }
    }
}

/// Explorer's right-click entry "Convert with mig" on images, for this user (HKCU, no admin).
/// `image` covers what Windows calls a picture; WEBP / HEIC / AVIF are named too, since their
/// perceived type depends on the codecs installed. Each chosen file starts `mig.exe --convert
/// <file>`, which hands it to the running island. A cargo build (under `target\`) leaves the
/// entry alone, so a test run never points it at a build folder.
pub fn register_convert_menu(label: &str) {
    unsafe {
        let mut buf = [0u16; MAX_PATH as usize * 2];
        let n = GetModuleFileNameW(None, &mut buf) as usize;
        let exe = String::from_utf16_lossy(&buf[..n]);
        if exe.to_ascii_lowercase().contains(r"\target\") {
            return;
        }
        let set = |key: &str, name: Option<&str>, value: &str| {
            let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
            let name = name.map(HSTRING::from);
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(key),
                name.as_ref().map_or(windows::core::PCWSTR::null(), |n| windows::core::PCWSTR(n.as_ptr())),
                REG_SZ.0,
                Some(wide.as_ptr() as *const _),
                (wide.len() * 2) as u32,
            );
        };
        for kind in CONVERT_MENU_KINDS {
            let key = format!(r"Software\Classes\SystemFileAssociations\{kind}\shell\mig.convert");
            set(&key, Some("MUIVerb"), label);
            set(&key, Some("Icon"), &format!("\"{exe}\""));
            set(&format!(r"{key}\command"), None, &format!("\"{exe}\" --convert \"%1\""));
        }
    }
}

/// File kinds that get the "Convert with mig" entry (see `register_convert_menu`).
pub const CONVERT_MENU_KINDS: [&str; 5] = ["image", ".webp", ".heic", ".heif", ".avif"];

/// Games Windows knows about (the list Game Bar / Game Mode use): lowercased exe paths.
pub fn game_exes() -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(r"System\GameConfigStore\Children"), Some(0), KEY_READ, &mut key)
            .is_err()
        {
            return out;
        }
        let mut i = 0;
        loop {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            i += 1;
            let sub = String::from_utf16_lossy(&name[..len as usize]);
            let mut buf = [0u16; 1024];
            let mut size = (buf.len() * 2) as u32;
            let ok = RegGetValueW(
                key,
                &HSTRING::from(sub),
                &HSTRING::from("MatchedExeFullPath"),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
            .is_ok();
            if ok {
                let n = (size as usize / 2).saturating_sub(1); // size counts the trailing NUL
                let path = String::from_utf16_lossy(&buf[..n]).to_lowercase();
                if !path.is_empty() {
                    out.push(path);
                }
            }
        }
        let _ = RegCloseKey(key);
    }
    out
}

/// Is any app using the microphone ("microphone") or camera ("webcam") right now?
/// Windows records this per app under CapabilityAccessManager\ConsentStore:
/// LastUsedTimeStop == 0 while the device is in use.
pub fn device_in_use(kind: &str) -> bool {
    let base = format!(r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{kind}");
    scan(&base) || scan(&format!(r"{base}\NonPackaged"))
}

fn scan(path: &str) -> bool {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(path), Some(0), KEY_READ, &mut key).is_err() {
            return false;
        }
        let mut found = false;
        let mut i = 0;
        loop {
            let mut name = [0u16; 512];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            i += 1;
            let sub = String::from_utf16_lossy(&name[..len as usize]);
            // mig itself (recording with the mic) is not a call
            if sub == "NonPackaged" || sub.to_lowercase().ends_with("#mig.exe") {
                continue;
            }
            let start = qword(key, &sub, "LastUsedTimeStart").unwrap_or(0);
            let stop = qword(key, &sub, "LastUsedTimeStop");
            if start > 0 && stop == Some(0) {
                found = true;
                break;
            }
        }
        let _ = RegCloseKey(key);
        found
    }
}

fn qword(key: HKEY, sub: &str, value: &str) -> Option<u64> {
    let mut data = 0u64;
    let mut size = 8u32;
    unsafe {
        RegGetValueW(
            key,
            &HSTRING::from(sub),
            &HSTRING::from(value),
            RRF_RT_REG_QWORD,
            None,
            Some(&mut data as *mut u64 as *mut _),
            Some(&mut size),
        )
        .ok()
        .ok()?;
    }
    Some(data)
}

// ---------------------------------------------------------------- settings file
//
// All of mig's own settings live in one text file, %APPDATA%\mig\settings.ini ("Name=value"
// lines), so they are easy to find, back up or reset. The first run with this file copies
// whatever an older version kept in the registry key, so nothing is lost.

use std::collections::BTreeMap;
use std::sync::Mutex;

static STORE: Mutex<Option<BTreeMap<String, String>>> = Mutex::new(None);

/// %APPDATA%\mig\settings.ini (ISLAND_SETTINGS overrides it, for testing)
pub fn settings_path() -> std::path::PathBuf {
    if let Ok(p) = std::env::var("ISLAND_SETTINGS") {
        return p.into();
    }
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    std::path::Path::new(&base).join("mig").join("settings.ini")
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace('\n', "\\n").replace('\t', "\\t").replace('\r', "")
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn with_store<T>(f: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> T {
    let mut g = STORE.lock().unwrap();
    let map = g.get_or_insert_with(|| match std::fs::read(settings_path()) {
        // lossy: a file saved in another encoding by hand keeps every other setting
        Ok(bytes) => String::from_utf8_lossy(&bytes)
            .trim_start_matches('\u{FEFF}')
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), unescape(v)))
            .collect(),
        // only a missing file is a first run: bring the old registry values over
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let m = import_registry();
            write_file(&m);
            m
        }
        // can't read it now (locked by an editor or a backup tool): never write over it
        Err(e) => {
            crate::events::log(&format!("settings: can't read {}: {e}", settings_path().display()));
            BTreeMap::new()
        }
    });
    f(map)
}

fn write_file(m: &BTreeMap<String, String>) {
    if RESET_DONE.load(std::sync::atomic::Ordering::Acquire) { return; }
    if let Err(e) = save_map(&settings_path(), m) {
        crate::events::log(&format!("settings write failed: {e}"));
    }
}

// Prevent shutdown callbacks saving stale window positions after a reset.
static RESET_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn save_map(path: &std::path::Path, m: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut s = String::from("# mig settings. Edit while mig is closed; delete this file to reset.\n");
    for (k, v) in m {
        s.push_str(&format!("{k}={}\n", escape(v)));
    }
    // write beside it, then swap in, so a crash never leaves half a file
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, s)?;
    std::fs::rename(&tmp, path)
}

fn reset_map(path: &std::path::Path, map: &mut BTreeMap<String, String>) -> std::io::Result<()> {
    use std::io::Write;
    let (keep, reset): (BTreeMap<_, _>, BTreeMap<_, _>) = map.clone().into_iter().partition(|(k, _)| {
        LOCAL_ONLY.contains(&k.as_str()) || k.starts_with("Alarm") || k.starts_with("CalendarEvent") || matches!(k.as_str(),
            "Todos" | "Snippets" | "YearlyDays" | "LoveSince" | "SingleSince" | "LoveMode" | "LoveA" | "LoveB" | "LoveFromOne" | "LoveBond" | "LoveCall" | "LoveDays" | "LoveTouch" | "WidgetNote" | "ClipPins" | "QrHistory" | "ColorHistory" |
            "RemoteOn" | "RelayOn" | "RelayUrl" | "RunAsAdmin" | "LastVersion")
    });
    // Use a separate, importable backup per reset. Never overwrite an earlier backup.
    if !reset.is_empty() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default().as_millis();
        let backup = path.with_file_name(format!("settings-before-reset-{stamp}.ini"));
        let mut file = std::fs::File::create_new(backup)?;
        for (key, value) in &reset {
            writeln!(file, "{key}={}", escape(value))?;
        }
        file.sync_all()?;
    }
    save_map(path, &keep)?;
    *map = keep;
    Ok(())
}

pub fn reset_defaults() -> std::io::Result<()> {
    with_store(|map| {
        reset_map(&settings_path(), map)?;
        RESET_DONE.store(true, std::sync::atomic::Ordering::Release);
        Ok(())
    })
}

pub fn resume_writes() {
    RESET_DONE.store(false, std::sync::atomic::Ordering::Release);
}

fn store_get(name: &str) -> Option<String> {
    with_store(|m| m.get(name).cloned())
}

/// Change several settings at once, written in one go.
pub fn edit<T>(f: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> T {
    with_store(|m| {
        let out = f(m);
        write_file(m);
        out
    })
}

pub fn set_numbers(pairs: &[(&str,u32)]) {
    with_store(|m| {
        for &(key,value) in pairs { m.insert(key.to_string(), value.to_string()); }
        write_file(m);
    });
}

fn store_set(name: &str, v: String) {
    with_store(|m| {
        if m.get(name) != Some(&v) {
            m.insert(name.to_string(), v);
            write_file(m);
        }
    });
}

/// Every value an older mig kept under HKCU\Software\RustDynamicIsland.
fn import_registry() -> BTreeMap<String, String> {
    use windows::Win32::System::Registry::RegEnumValueW;
    let mut out = BTreeMap::new();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(SETTINGS), Some(0), KEY_READ, &mut key).is_err() {
            return out;
        }
        let mut i = 0;
        loop {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let mut kind = 0u32;
            let mut data = vec![0u8; 64 * 1024];
            let mut size = data.len() as u32;
            if RegEnumValueW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut len, None, Some(&mut kind as *mut u32), Some(data.as_mut_ptr()), Some(&mut size))
                .is_err()
            {
                break;
            }
            i += 1;
            let n = String::from_utf16_lossy(&name[..len as usize]);
            let v = if kind == REG_DWORD.0 && size >= 4 {
                u32::from_le_bytes([data[0], data[1], data[2], data[3]]).to_string()
            } else if kind == REG_SZ.0 {
                let w: Vec<u16> = data[..size as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
                String::from_utf16_lossy(&w[..end])
            } else {
                continue;
            };
            out.insert(n, v);
        }
        let _ = RegCloseKey(key);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_preserves_data_and_backs_up_only_preferences() {
        let dir = std::env::temp_dir().join(format!("mig-reset-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.ini");
        let mut map = BTreeMap::from([
            ("WidgetNote".into(), "note".into()), ("RelaySecret".into(), "private".into()),
            ("HotkeyMic".into(), "0,121".into()), ("Theme".into(), "4".into()),
        ]);
        let before = map.clone();
        assert!(reset_map(&dir.join("missing/settings.ini"), &mut map).is_err());
        assert_eq!(map, before);
        save_map(&path, &map).unwrap();
        reset_map(&path, &mut map).unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map["WidgetNote"], "note");
        assert_eq!(map["RelaySecret"], "private");
        let backup = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
            .find(|p| p != &path).unwrap();
        assert_eq!(std::fs::read_to_string(&backup).unwrap(), "HotkeyMic=0,121\nTheme=4\n");
        assert!(!std::fs::read_to_string(&path).unwrap().contains("Theme="));
        std::fs::remove_file(backup).unwrap();
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn an_export_keeps_secrets_out() {
        let path = std::env::temp_dir().join(format!("mig-export-{}.ini", std::process::id()));
        set_string("IcalUrl", "secret-value");
        set_string("ExportTest", "kept");
        export_to(&path).unwrap();
        let s = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        edit(|m| { m.remove("IcalUrl"); m.remove("ExportTest"); });
        assert!(!s.contains("secret-value") && s.contains("ExportTest=kept"), "{s}");
    }

    #[test]
    fn escape_round_trip() {
        let s = "0\tbuy milk\n1\tC:\\path\\x";
        assert!(!escape(s).contains('\n'));
        assert_eq!(unescape(&escape(s)), s);
    }
}

// never brought in from (or sent to) another PC: who reaches this one, and with what
// rights, and the calendar's secret address (whoever has it can read the calendar)
const LOCAL_ONLY: [&str; 28] = ["LoveLog", "LoveMood", "LoveMateMood", "LoveUrl", "LoveUser", "LoveAuth", "LoveBox", "LoveBoxV", "LoveRec", "LoveAid", "LoveHelp", "LoveLate", "LoveMe", "LoveCode", "LoveInv", "LoveMate", "LoveMateName", "LoveOut", "LoveAfter", "LoveDirty", "RecentPins", "IcalUrl", "RemoteKey", "RelayRoom", "RelaySecret", "RelayUrl", "RemoteOn", "RunAsAdmin"];

/// Save every setting (but the phone's key) to `path`, to bring them to another PC.
pub fn export_to(path: &std::path::Path) -> std::io::Result<()> {
    let mut s = String::from("# mig settings (Settings → General → Import on another PC)\n");
    with_store(|m| {
        for (k, v) in m.iter().filter(|(k, _)| !LOCAL_ONLY.contains(&k.as_str())) {
            s.push_str(&format!("{k}={}\n", escape(v)));
        }
    });
    std::fs::write(path, s)
}

/// Take the settings in a file saved by `export_to` (over the ones here). How many were read;
/// mig starts over afterwards so every part picks them up.
pub fn import_from(path: &std::path::Path) -> std::io::Result<usize> {
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let pairs: Vec<(String, String)> = text
        .trim_start_matches('\u{FEFF}')
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), unescape(v)))
        .filter(|(k, _)| !k.is_empty() && !LOCAL_ONLY.contains(&k.as_str()))
        .collect();
    if pairs.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "no settings"));
    }
    let n = pairs.len();
    with_store(|m| apply_import(&settings_path(),m,pairs))?;
    Ok(n)
}

// A failed backup or write leaves the active in-memory settings untouched.
fn apply_import(path:&std::path::Path,current:&mut BTreeMap<String,String>,pairs:Vec<(String,String)>)->std::io::Result<()> {
    use std::io::Write;
    let mut next=current.clone();
    next.extend(pairs);
    if next==*current{return Ok(())}
    let backup=path.with_file_name(format!("settings-before-import-{}.ini",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
    let mut file=std::fs::File::create_new(backup)?;
    for (k,v) in current.iter().filter(|(k,_)|!LOCAL_ONLY.contains(&k.as_str())){
        writeln!(file,"{k}={}",escape(v))?;
    }
    file.sync_all()?;
    save_map(path,&next)?;
    *current=next;
    Ok(())
}
#[test]
fn import_backup_without_secrets(){
    let d=std::env::temp_dir().join(crate::remote::token());
    let path=d.join("settings.ini");
    let mut current=BTreeMap::from([("Theme".to_owned(),"1".to_owned()),("RemoteKey".to_owned(),"local".to_owned())]);
    let changes=vec![("Theme".to_owned(),"2".to_owned())];
    assert!(apply_import(&path,&mut current,changes.clone()).is_err());
    assert_eq!(current["Theme"],"1");
    std::fs::create_dir(&d).unwrap();
    apply_import(&path,&mut current,changes).unwrap();
    assert_eq!(current["Theme"],"2");
    let backup=std::fs::read_dir(&d).unwrap().flatten().map(|e|e.path()).find(|p|p!=&path).unwrap();
    assert_eq!(std::fs::read_to_string(&backup).unwrap(),"Theme=1\n");
    std::fs::remove_file(path).unwrap();std::fs::remove_file(backup).unwrap();std::fs::remove_dir(d).unwrap();
}
