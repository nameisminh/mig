//! Battery of connected Bluetooth devices (headphones, mice, keyboards).
//! Windows keeps the level it shows in Settings as a device property on the device nodes;
//! we read it with SetupAPI once a minute. No admin, no pairing tricks.

use std::collections::HashSet;
use std::sync::Mutex;
use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_ALLCLASSES, DIGCF_PRESENT, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo,
    SetupDiGetClassDevsW, SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW,
};
use windows::Win32::Devices::Properties::{DEVPKEY_Device_FriendlyName, DEVPROPTYPE};
use windows::Win32::Foundation::DEVPROPKEY;
use windows::core::{GUID, PCWSTR};

use crate::events::{self, Event};

/// {104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2: Bluetooth battery level, a byte 0..100.
const BATTERY: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};

/// Warn once when a device drops below this, again only after it was charged.
pub const LOW: u8 = 20;

/// (name, percent), weakest first.
static DEVICES: Mutex<Vec<(String, u8)>> = Mutex::new(Vec::new());

pub fn devices() -> Vec<(String, u8)> {
    DEVICES.lock().unwrap().clone()
}

pub fn spawn() {
    std::thread::spawn(|| {
        let mut warned: HashSet<String> = HashSet::new();
        loop {
            let list = scan();
            for (name, pct) in &list {
                if *pct < LOW && warned.insert(name.clone()) {
                    events::emit(Event::BtLow { name: name.clone(), percent: *pct });
                } else if *pct >= LOW + 5 {
                    warned.remove(name);
                }
            }
            let changed = *DEVICES.lock().unwrap() != list;
            *DEVICES.lock().unwrap() = list;
            if changed {
                events::emit(Event::Redraw);
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}

fn scan() -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = Vec::new();
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(None, PCWSTR::null(), None, DIGCF_ALLCLASSES | DIGCF_PRESENT) else {
            return out;
        };
        let mut i = 0;
        loop {
            let mut dev = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut dev).is_err() {
                break;
            }
            i += 1;
            // only Bluetooth nodes (classic BTHENUM / hands-free BTHHFENUM / low-energy BTHLE)
            let mut id = [0u16; 512];
            if SetupDiGetDeviceInstanceIdW(set, &dev, Some(&mut id), None).is_err() {
                continue;
            }
            let id = String::from_utf16_lossy(&id).to_ascii_uppercase();
            if !id.starts_with("BTH") {
                continue;
            }
            let mut ty = DEVPROPTYPE::default();
            let mut level = [0u8; 1];
            if SetupDiGetDevicePropertyW(set, &dev, &BATTERY, &mut ty, Some(&mut level), None, 0).is_err() {
                continue;
            }
            let mut name = [0u8; 512];
            let mut size = 0u32;
            let name = if SetupDiGetDevicePropertyW(set, &dev, &DEVPKEY_Device_FriendlyName, &mut ty, Some(&mut name), Some(&mut size), 0).is_ok() {
                let wide: Vec<u16> = name[..size as usize].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
                clean_name(&String::from_utf16_lossy(&wide))
            } else {
                "Bluetooth".to_string()
            };
            let pct = level[0].min(100);
            // one headset shows up as several nodes (hands-free, stereo, …): keep one entry per name
            match out.iter_mut().find(|(n, _)| *n == name) {
                Some(e) => e.1 = e.1.min(pct),
                None => out.push((name, pct)),
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out.sort_by_key(|(_, p)| *p);
    out
}

/// "WH-1000XM4 Hands-Free AG" -> "WH-1000XM4".
fn clean_name(s: &str) -> String {
    let mut s = s.trim_end_matches('\0').trim().to_string();
    for suffix in [" Hands-Free AG", " Hands-Free", " Avrcp Transport", " Stereo", " Audio"] {
        if let Some(t) = s.strip_suffix(suffix) {
            s = t.trim().to_string();
        }
    }
    s
}

/// The battery of the Bluetooth device behind an audio output just switched to (its name holds
/// the device's, e.g. "Headphones (AirPods Pro)"). Reads the devices afresh: Windows fills the
/// level in a few seconds after connecting, so call this a little later.
pub fn level_for(output: &str) -> Option<(String, u8)> {
    let out = output.to_lowercase();
    let list = scan();
    let hit = list.into_iter().find(|(n, _)| {
        let n = n.to_lowercase();
        !n.is_empty() && (out.contains(&n) || n.contains(&out))
    });
    if hit.is_some() {
        *DEVICES.lock().unwrap() = scan();
    }
    hit
}
