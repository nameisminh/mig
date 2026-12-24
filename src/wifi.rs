//! The Wi-Fi this computer is on, as the QR code phones read to join it. The password goes into
//! the picture on the island and nowhere else: not kept, not logged, not sent.
//! (wlanapi.dll is loaded when asked for: a Windows without Wi-Fi may not have it.)

use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::WiFi::{
    WLAN_API_VERSION_2_0, WLAN_CONNECTION_ATTRIBUTES, WLAN_INTERFACE_INFO_LIST, WLAN_PROFILE_GET_PLAINTEXT_KEY, wlan_interface_state_connected,
    wlan_intf_opcode_current_connection,
};
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};

use crate::i18n::tr;

#[derive(Clone)]
pub struct Net {
    pub name: String,
    /// what the QR code says
    pub code: String,
}

impl std::fmt::Debug for Net {
    /// (never the code: the password is in it)
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Net({})", self.name)
    }
}

/// The network in use, in the background (Event::WifiCode).
pub fn read() {
    std::thread::spawn(|| {
        let com = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) }.is_ok();
        let r = current();
        if com {
            unsafe { windows::Win32::System::Com::CoUninitialize() };
        }
        crate::events::emit(crate::events::Event::WifiCode(r));
    });
}

type Open = unsafe extern "system" fn(u32, *const core::ffi::c_void, *mut u32, *mut HANDLE) -> u32;
type Close = unsafe extern "system" fn(HANDLE, *const core::ffi::c_void) -> u32;
type Enum = unsafe extern "system" fn(HANDLE, *const core::ffi::c_void, *mut *mut WLAN_INTERFACE_INFO_LIST) -> u32;
type Query = unsafe extern "system" fn(HANDLE, *const GUID, i32, *const core::ffi::c_void, *mut u32, *mut *mut core::ffi::c_void, *mut i32) -> u32;
type Profile = unsafe extern "system" fn(HANDLE, *const GUID, PCWSTR, *const core::ffi::c_void, *mut PWSTR, *mut u32, *mut u32) -> u32;
type Free = unsafe extern "system" fn(*const core::ffi::c_void);

struct Wlan {
    h: HANDLE,
    close: Close,
    enumerate: Enum,
    query: Query,
    profile: Profile,
    free: Free,
}

impl Drop for Wlan {
    fn drop(&mut self) {
        unsafe { (self.close)(self.h, std::ptr::null()) };
    }
}

impl Wlan {
    fn open() -> Option<Wlan> {
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        use windows::core::{s, w};
        unsafe {
            let dll = LoadLibraryExW(w!("wlanapi.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let open: Open = std::mem::transmute(GetProcAddress(dll, s!("WlanOpenHandle"))?);
            let mut w = Wlan {
                h: HANDLE::default(),
                close: std::mem::transmute::<_, Close>(GetProcAddress(dll, s!("WlanCloseHandle"))?),
                enumerate: std::mem::transmute::<_, Enum>(GetProcAddress(dll, s!("WlanEnumInterfaces"))?),
                query: std::mem::transmute::<_, Query>(GetProcAddress(dll, s!("WlanQueryInterface"))?),
                profile: std::mem::transmute::<_, Profile>(GetProcAddress(dll, s!("WlanGetProfile"))?),
                free: std::mem::transmute::<_, Free>(GetProcAddress(dll, s!("WlanFreeMemory"))?),
            };
            let (mut ver, mut h) = (0u32, HANDLE::default());
            let ok = open(WLAN_API_VERSION_2_0, std::ptr::null(), &mut ver, &mut h) == 0;
            w.h = h;
            ok.then_some(w)
        }
    }

    /// The Wi-Fi adapters: which, and whether each is connected.
    fn adapters(&self) -> Vec<(GUID, bool)> {
        unsafe {
            let mut list: *mut WLAN_INTERFACE_INFO_LIST = std::ptr::null_mut();
            if (self.enumerate)(self.h, std::ptr::null(), &mut list) != 0 || list.is_null() {
                return Vec::new();
            }
            let all = std::slice::from_raw_parts((*list).InterfaceInfo.as_ptr(), (*list).dwNumberOfItems as usize);
            let out = all.iter().map(|i| (i.InterfaceGuid, i.isState == wlan_interface_state_connected)).collect();
            (self.free)(list as _);
            out
        }
    }

    /// The saved profile it is connected with. (Windows 11 may keep this back while Location is off.)
    fn connected(&self, id: &GUID) -> Option<String> {
        unsafe {
            let (mut size, mut data, mut kind) = (0u32, std::ptr::null_mut(), 0i32);
            if (self.query)(self.h, id, wlan_intf_opcode_current_connection.0, std::ptr::null(), &mut size, &mut data, &mut kind) != 0 || data.is_null() {
                return None;
            }
            let name = (size as usize >= size_of::<WLAN_CONNECTION_ATTRIBUTES>()).then(|| {
                let c = std::ptr::read_unaligned(data as *const WLAN_CONNECTION_ATTRIBUTES);
                let n = c.strProfileName.iter().position(|c| *c == 0).unwrap_or(c.strProfileName.len());
                String::from_utf16_lossy(&c.strProfileName[..n])
            });
            (self.free)(data);
            name.filter(|n| !n.is_empty())
        }
    }

    fn xml(&self, id: &GUID, profile: &str) -> Option<String> {
        unsafe {
            let mut out = PWSTR::null();
            let mut flags = WLAN_PROFILE_GET_PLAINTEXT_KEY;
            if (self.profile)(self.h, id, PCWSTR(HSTRING::from(profile).as_ptr()), std::ptr::null(), &mut out, &mut flags, std::ptr::null_mut()) != 0 || out.is_null() {
                return None;
            }
            let s = out.to_string().ok();
            (self.free)(out.0 as _);
            s
        }
    }
}

/// The names of the Wi-Fi networks connected now, as Windows' own network list has them (it
/// needs no Location).
fn named() -> Vec<String> {
    use windows::Networking::Connectivity::{NetworkConnectivityLevel, NetworkInformation};
    let Ok(all) = NetworkInformation::GetConnectionProfiles() else { return Vec::new() };
    (0..all.Size().unwrap_or(0))
        .filter_map(|i| all.GetAt(i).ok())
        .filter(|p| p.IsWlanConnectionProfile().unwrap_or(false) && p.GetNetworkConnectivityLevel().is_ok_and(|l| l != NetworkConnectivityLevel::None))
        .filter_map(|p| Some(p.ProfileName().ok()?.to_string_lossy()))
        .collect()
}

fn current() -> Result<Net, &'static str> {
    let off = tr("Not on Wi-Fi", "Chưa nối Wi-Fi");
    let w = Wlan::open().ok_or(off)?;
    let id = w.adapters().into_iter().find(|a| a.1).ok_or(off)?.0;
    let xml = w.connected(&id).into_iter().chain(named()).find_map(|n| w.xml(&id, &n));
    net(&xml.ok_or(tr("Turn on Location in Windows", "Bật Vị trí trong Windows"))?)
}

/// The text of the first <name>, its entities back to what they stand for.
fn tag(xml: &str, name: &str) -> Option<String> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let s = &xml[from..from + xml[from..].find(&format!("</{name}>"))?];
    Some(s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"))
}

/// A saved profile as a QR code's text.
fn net(xml: &str) -> Result<Net, &'static str> {
    let bad = tr("Can't read this Wi-Fi", "Không đọc được Wi-Fi này");
    // the name as bytes (<hex>) is exact; the readable one is not always there
    let hex = tag(xml, "hex").and_then(|h| (0..h.len() / 2).map(|i| u8::from_str_radix(h.get(i * 2..i * 2 + 2)?, 16).ok()).collect::<Option<Vec<u8>>>());
    let ssid = tag(xml, "SSID").and_then(|s| tag(&s, "name"));
    let name = hex.and_then(|b| String::from_utf8(b).ok()).or(ssid).filter(|n| !n.is_empty()).ok_or(bad)?;
    let hidden = tag(xml, "nonBroadcast").as_deref() == Some("true");
    let auth = tag(xml, "authentication").unwrap_or_default();
    let wep = tag(xml, "encryption").as_deref() == Some("WEP");
    let kind = match auth.as_str() {
        "open" | "shared" if wep => "WEP",
        "open" | "OWE" => "nopass",
        // WPA2 and WPA3 with a password: phones take both as "WPA"
        a if a.ends_with("PSK") || a.ends_with("SAE") => "WPA",
        _ => return Err(tr("It signs in by account", "Wi-Fi này đăng nhập bằng tài khoản")),
    };
    let key = if kind == "nopass" { None } else { tag(xml, "keyMaterial") };
    if kind != "nopass" && (key.as_ref().is_none_or(|k| k.is_empty()) || tag(xml, "protected").as_deref() == Some("true")) {
        return Err(tr("Run mig as administrator", "Cần chạy mig quyền admin"));
    }
    let code = code(&name, kind, key.as_deref(), hidden);
    Ok(Net { name, code })
}

fn code(name: &str, kind: &str, key: Option<&str>, hidden: bool) -> String {
    let plain = |s: &str| s.chars().flat_map(|c| matches!(c, '\\' | ';' | ',' | ':' | '"').then_some('\\').into_iter().chain([c])).collect::<String>();
    let mut out = format!("WIFI:T:{kind};S:{};", plain(name));
    if let Some(k) = key {
        out += &format!("P:{};", plain(k));
    }
    if hidden {
        out += "H:true;";
    }
    out + ";"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(ssid: &str, auth: &str, enc: &str, key: &str) -> String {
        format!("<?xml version=\"1.0\"?><WLANProfile><name>p</name><SSIDConfig><SSID>{ssid}</SSID><nonBroadcast>false</nonBroadcast></SSIDConfig><MSM><security><authEncryption><authentication>{auth}</authentication><encryption>{enc}</encryption></authEncryption>{key}</security></MSM></WLANProfile>")
    }

    #[test]
    fn a_profile_as_a_code() {
        let key = |p: bool, k: &str| format!("<sharedKey><keyType>passPhrase</keyType><protected>{p}</protected><keyMaterial>{k}</keyMaterial></sharedKey>");
        let home = "<hex>4E68C3A0</hex><name>Nh?</name>"; // "Nhà"
        let n = net(&profile(home, "WPA2PSK", "AES", &key(false, "a;b&amp;c"))).unwrap();
        assert_eq!((n.name.as_str(), n.code.as_str()), ("Nhà", "WIFI:T:WPA;S:Nhà;P:a\\;b&c;;"));
        assert_eq!(net(&profile("<name>x</name>", "WPA3SAE", "AES", &key(false, "k"))).unwrap().code, "WIFI:T:WPA;S:x;P:k;;");
        assert_eq!(net(&profile("<name>cafe</name>", "open", "none", "")).unwrap().code, "WIFI:T:nopass;S:cafe;;");
        // the password kept back, an office network, nothing to read
        assert!(net(&profile("<name>x</name>", "WPA2PSK", "AES", &key(true, "01000000D08C"))).is_err());
        assert!(net(&profile("<name>x</name>", "WPA2PSK", "AES", "")).is_err());
        assert!(net(&profile("<name>x</name>", "WPA2", "AES", "")).is_err());
        assert!(net("").is_err());
        assert_eq!(code("a:b", "WPA", Some("\\\""), true), "WIFI:T:WPA;S:a\\:b;P:\\\\\\\";H:true;;");
    }

    /// Reads what Windows says, prints no name and no password.
    #[test]
    #[ignore = "asks the real Wi-Fi"]
    fn asks_windows() {
        let w = Wlan::open().unwrap();
        println!("adapters: {:?}", w.adapters().iter().map(|a| a.1).collect::<Vec<_>>());
        println!("connected: {:?}", current().map(|n| n.code.len()));
    }
}
