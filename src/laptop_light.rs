//! The brightness of a laptop's own screen, which takes no DDC/CI: Windows sets it for us (WMI,
//! WmiMonitorBrightness), as its own slider does. Called on the brightness thread (controls.rs).

use std::sync::Mutex;

use windows::Win32::Graphics::Gdi::{DISPLAY_DEVICEW, EnumDisplayDevicesW, GetMonitorInfoW, MONITORINFO, MONITORINFOEXW};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL,
    RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, PCWSTR, Result, w};

fn connect() -> Result<IWbemServices> {
    unsafe {
        // (once per thread; again only counts up)
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let at: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let none = BSTR::new();
        let wmi = at.ConnectServer(&BSTR::from("root\\WMI"), &none, &none, &none, 0, &none, None)?;
        // 10: RPC_C_AUTHN_WINNT
        CoSetProxyBlanket(&wmi, 10, 0, PCWSTR::null(), RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
        Ok(wmi)
    }
}

/// The row of `class` for the screen the island is on.
fn row(wmi: &IWbemServices, class: &str) -> Option<IWbemClassObject> {
    let here = screen_id()?;
    unsafe {
        let all = wmi.ExecQuery(&BSTR::from("WQL"), &BSTR::from(format!("SELECT * FROM {class} WHERE Active = TRUE")), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None).ok()?;
        loop {
            let (mut one, mut n) = ([None], 0);
            // (an error, as with no such screen at all, ends it like the last row)
            if all.Next(3000, &mut one, &mut n).is_err() || n == 0 {
                return None;
            }
            let r = one[0].take()?;
            if text(&r, w!("InstanceName")).is_some_and(|name| same_screen(&name, &here)) {
                return Some(r);
            }
        }
    }
}

fn value(r: &IWbemClassObject, name: PCWSTR) -> Option<VARIANT> {
    let mut v = VARIANT::default();
    unsafe { r.Get(name, 0, &mut v, None, None) }.ok()?;
    Some(v)
}

fn text(r: &IWbemClassObject, name: PCWSTR) -> Option<String> {
    BSTR::try_from(&value(r, name)?).ok().map(|s| String::from_utf16_lossy(&s))
}

/// "\\?\DISPLAY#BOE0ABC#5&1a2b&0&UID256#{…}" of the monitor the island is on.
fn screen_id() -> Option<String> {
    let mut mi = MONITORINFOEXW::default();
    mi.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
    unsafe {
        // 1: EDD_GET_DEVICE_INTERFACE_NAME
        let ok = GetMonitorInfoW(crate::monitors::current(), &mut mi as *mut _ as *mut MONITORINFO).as_bool()
            && EnumDisplayDevicesW(PCWSTR(mi.szDevice.as_ptr()), 0, &mut d, 1).as_bool();
        ok.then(|| String::from_utf16_lossy(&d.DeviceID).trim_end_matches('\0').to_string())
    }
}

/// WMI writes the same screen as "DISPLAY\BOE0ABC\5&1a2b&0&UID256_0".
fn same_screen(wmi: &str, id: &str) -> bool {
    let mut p = id.split('#').skip(1);
    let (Some(kind), Some(place)) = (p.next(), p.next()) else { return false };
    let name = wmi.rsplit_once('_').map_or(wmi, |(n, _)| n);
    let mut q = name.split('\\').skip(1);
    q.next().is_some_and(|k| k.eq_ignore_ascii_case(kind)) && q.next().is_some_and(|k| k.eq_ignore_ascii_case(place))
}

/// Its brightness, 0..100; None: this screen is no laptop's own.
pub fn get() -> Option<u32> {
    // (asking takes Windows most of a second: a screen that has none is not asked again)
    static NONE: Mutex<Option<String>> = Mutex::new(None);
    let here = screen_id();
    if here.is_some() && *NONE.lock().unwrap() == here {
        return None;
    }
    let wmi = connect().ok()?;
    let Some(r) = row(&wmi, "WmiMonitorBrightness") else {
        *NONE.lock().unwrap() = here;
        return None;
    };
    u32::try_from(&value(&r, w!("CurrentBrightness"))?).ok().map(|v| v.min(100))
}

pub fn set(percent: u32) -> Option<()> {
    let wmi = connect().ok()?;
    let r = row(&wmi, "WmiMonitorBrightnessMethods")?;
    let path = BSTR::from(text(&r, w!("__PATH"))?);
    unsafe {
        let (mut class, mut input) = (None, None);
        wmi.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None).ok()?;
        class?.GetMethod(w!("WmiSetBrightness"), 0, &mut input, std::ptr::null_mut()).ok()?;
        let args = input?.SpawnInstance(0).ok()?;
        args.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0).ok()?;
        args.Put(w!("Brightness"), 0, &VARIANT::from(percent.min(100) as u8), 0).ok()?;
        wmi.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), Default::default(), None, &args, None, None).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_screen_by_both_names() {
        let id = r"\\?\DISPLAY#BOE0ABC#5&1a2b&0&UID256#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}";
        assert!(same_screen(r"DISPLAY\BOE0ABC\5&1A2B&0&UID256_0", id));
        assert!(!same_screen(r"DISPLAY\BOE0ABC\5&1a2b&0&UID257_0", id));
        assert!(!same_screen("", id) && !same_screen(r"DISPLAY\A\B_0", ""));
    }

    // WmiMonitorID has every screen, also those whose brightness Windows can't set.
    #[test]
    #[ignore = "asks the real Windows"]
    fn finds_this_screen() {
        crate::monitors::pick();
        let t = std::time::Instant::now();
        let wmi = connect().unwrap();
        println!("{:?}", screen_id());
        let r = row(&wmi, "WmiMonitorID").expect("this screen");
        println!("{:?} in {:?}; brightness {:?}", text(&r, w!("InstanceName")), t.elapsed(), get());
        // the way in to the method, as far as it goes without a laptop
        let (mut class, mut input) = (None, None);
        unsafe {
            wmi.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), Default::default(), None, Some(&mut class), None).unwrap();
            class.unwrap().GetMethod(w!("WmiSetBrightness"), 0, &mut input, std::ptr::null_mut()).unwrap();
            let args = input.unwrap().SpawnInstance(0).unwrap();
            args.Put(w!("Timeout"), 0, &VARIANT::from(1i32), 0).unwrap();
            args.Put(w!("Brightness"), 0, &VARIANT::from(55u8), 0).unwrap();
            assert_eq!(value(&args, w!("Brightness")).and_then(|v| u32::try_from(&v).ok()), Some(55));
        }
    }
}
