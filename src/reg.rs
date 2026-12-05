//! Registry helpers: app settings, "start with Windows", and mic/camera in-use detection.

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

pub fn set_bool(name: &str, value: bool) {
    set_dword(SETTINGS, name, value as u32);
}

/// Write a DWORD under HKCU.
pub fn set_dword(key: &str, name: &str, v: u32) {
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

/// The app used to be called "Dynamic Island": move its start-with-Windows entry to the new
/// name, keeping the command it had.
pub fn migrate_autostart() {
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
            if sub == "NonPackaged" {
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
