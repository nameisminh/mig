//! The recovery codes of the love days accounts, in a file of their own (settings.dat beside
//! settings.ini): out of sight, and sealed by Windows for this user, so no one else can read it and
//! it says nothing on another PC. It stays when one signs out: that is when a password is forgotten.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM, SetFileAttributesW};
use windows::core::{HSTRING, PCWSTR};

type Codes = BTreeMap<String, String>;

/// As in the file, once it was read (the sheet asks with every frame).
static CODES: Mutex<Option<Codes>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::reg::settings_path().with_extension("dat")
}

/// The code kept here for this account.
pub fn get(user: &str) -> Option<String> {
    let mut all = CODES.lock().unwrap();
    if all.is_none() {
        *all = load(&file()).ok();
    }
    all.as_ref()?.get(user).cloned()
}

/// Keep an account's code, or forget it; false when that did not work.
pub fn put(user: &str, code: Option<&str>) -> bool {
    let mut all = CODES.lock().unwrap();
    let path = file();
    // (there, but not to be read now: never write over it)
    let Some(mut next) = all.clone().or_else(|| load(&path).ok()) else { return false };
    match code {
        Some(c) => next.insert(user.into(), c.into()),
        None => next.remove(user),
    };
    let ok = save(&path, &next).is_ok() && load(&path).is_ok_and(|m| m == next);
    if ok {
        *all = Some(next);
    }
    ok
}

fn load(path: &Path) -> io::Result<Codes> {
    let raw = match std::fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Codes::new()),
        r => r?,
    };
    // (sealed for another user or on another PC: as good as empty)
    let text = sealed(&raw, false).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    Ok(text.lines().filter_map(|l| l.split_once(' ')).map(|(u, c)| (u.into(), c.into())).collect())
}

fn save(path: &Path, all: &Codes) -> io::Result<()> {
    let gone = |p: &Path| std::fs::remove_file(p).or_else(|e| if e.kind() == io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
    if all.is_empty() {
        return gone(path);
    }
    let text: String = all.iter().map(|(u, c)| format!("{u} {c}\n")).collect();
    let raw = sealed(text.as_bytes(), true).ok_or_else(io::Error::last_os_error)?;
    // written beside it, hidden, then swapped in (a hidden file can not be written over as it is)
    let tmp = path.with_extension("new");
    gone(&tmp)?;
    std::fs::write(&tmp, raw)?;
    unsafe { SetFileAttributesW(&HSTRING::from(tmp.as_os_str()), FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) }?;
    std::fs::rename(&tmp, path)
}

/// Sealed by Windows with this user's own key, or opened again.
fn sealed(data: &[u8], seal: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to)
        }
        .ok()?;
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData as _)));
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::MetadataExt;

    #[test]
    fn kept_hidden_and_unreadable() {
        let dir = std::env::temp_dir().join(format!("mig-keep-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.dat");
        assert!(load(&path).unwrap().is_empty());
        let mut all = Codes::from([("minh".into(), "01234567890123456789".into())]);
        save(&path, &all).unwrap();
        // written over, though hidden
        all.insert("lan".into(), "98765432109876543210".into());
        save(&path, &all).unwrap();
        assert_eq!(load(&path).unwrap(), all);
        assert_eq!(std::fs::metadata(&path).unwrap().file_attributes() & 6, 6, "hidden, and not shown with the hidden ones either");
        let raw = std::fs::read(&path).unwrap();
        for secret in ["minh", "0123456789", "9876543210"] {
            assert!(!raw.windows(secret.len()).any(|w| w == secret.as_bytes()), "{secret} can be read");
        }
        // damaged, or from another PC: nothing, and it can be written anew
        let broken = dir.join("broken.dat");
        std::fs::write(&broken, &raw[..raw.len() - 9]).unwrap();
        assert!(load(&broken).unwrap().is_empty());
        save(&path, &Codes::new()).unwrap();
        assert!(!path.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
