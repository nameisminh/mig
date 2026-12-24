//! Drives: which ones came in by USB and taking one out safely (the same request Explorer's
//! "Eject" makes), and a disk that is almost full, with emptying its Recycle Bin.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::DEVPROPTYPE;
use windows::Win32::Foundation::{CloseHandle, DEVPROPKEY, HANDLE};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::*;
use windows::core::{GUID, HSTRING, PCWSTR};

use crate::events::{self, Event};
use crate::i18n::tr;

struct Device(HANDLE);

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

impl Device {
    /// Opened only to ask about it (no right to read or write: needs no admin).
    fn open(path: &str) -> Option<Device> {
        unsafe { CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }.ok().map(Device)
    }

    fn ask<I, O: Default>(&self, code: u32, input: Option<&I>) -> Option<O> {
        let mut out = O::default();
        let mut n = 0u32;
        let (p, len) = input.map_or((None, 0), |i| (Some(i as *const I as *const _), size_of::<I>() as u32));
        unsafe { DeviceIoControl(self.0, code, p, len, Some(&mut out as *mut O as *mut _), size_of::<O>() as u32, Some(&mut n), None) }.ok()?;
        Some(out)
    }

    /// How it is connected.
    fn bus(&self) -> Option<STORAGE_BUS_TYPE> {
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        self.ask::<_, STORAGE_DEVICE_DESCRIPTOR>(IOCTL_STORAGE_QUERY_PROPERTY, Some(&q)).map(|d| d.BusType)
    }

    fn usb(&self) -> bool {
        self.bus() == Some(BusTypeUsb)
    }

    /// Something is in it (a card reader keeps its letter when empty).
    fn loaded(&self) -> bool {
        self.ask::<(), u32>(IOCTL_STORAGE_CHECK_VERIFY2, None).is_some()
    }

    /// Which disk it is (or lies on).
    fn number(&self) -> Option<(u32, u32)> {
        self.ask::<(), STORAGE_DEVICE_NUMBER>(IOCTL_STORAGE_GET_DEVICE_NUMBER, None).map(|n| (n.DeviceType, n.DeviceNumber))
    }
}

fn volume(letter: char) -> Option<Device> {
    Device::open(&format!(r"\\.\{letter}:"))
}

pub fn is_usb(letter: char) -> bool {
    volume(letter).is_some_and(|d| d.usb())
}

/// "KINGSTON (E:)", or "Drive E:" without a label.
pub fn name(letter: char) -> String {
    let mut label = [0u16; 64];
    let root = HSTRING::from(format!("{letter}:\\"));
    if unsafe { GetVolumeInformationW(&root, Some(&mut label), None, None, None, None) }.is_ok() {
        let l = String::from_utf16_lossy(&label);
        let l = l.trim_end_matches('\0');
        if !l.is_empty() {
            return format!("{l} ({letter}:)");
        }
    }
    format!("{} {letter}:", tr("Drive", "Ổ"))
}

fn letters() -> Vec<char> {
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|b| bits & (1 << b) != 0).map(|b| (b'A' + b) as char).collect()
}

/// 2: removable, 3: fixed (a USB hard disk says so too).
fn kind(letter: char) -> u32 {
    unsafe { GetDriveTypeW(&HSTRING::from(format!("{letter}:\\"))) }
}

type Usb = Vec<(char, String)>;
static USB: Mutex<(Usb, Option<Instant>)> = Mutex::new((Vec::new(), None));
static READING: AtomicBool = AtomicBool::new(false);

/// The USB drives as last read; reads them again (in the background) when that is over 3 s old.
pub fn usb() -> Usb {
    let (list, at) = USB.lock().unwrap().clone();
    if at.is_none_or(|t| t.elapsed() > Duration::from_secs(3)) && !READING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| {
            let now = read_usb();
            let changed = {
                let mut u = USB.lock().unwrap();
                let changed = u.0 != now;
                *u = (now, Some(Instant::now()));
                changed
            };
            READING.store(false, Ordering::Release);
            if changed {
                events::emit(Event::Redraw);
            }
        });
    }
    list
}

/// A drive came or went: read them again the next time they are asked for.
pub fn changed() {
    USB.lock().unwrap().1 = None;
}

/// Take a USB drive out safely (every drive letter on it goes). Event::Ejected says how it went.
pub fn eject(letter: char) {
    std::thread::spawn(move || {
        let name = name(letter);
        let done = eject_now(letter);
        if let Err(e) = &done {
            events::log(&format!("eject: {e}"));
        }
        changed();
        events::emit(Event::Ejected(name, done.is_ok()));
    });
}

/// The one USB drive there is; more: Event::UsbMany, to choose; none: said so.
pub fn eject_any() {
    std::thread::spawn(|| {
        let now = read_usb();
        match now.as_slice() {
            [] => events::emit(Event::Ejected(String::new(), false)),
            // (several letters can lie on one stick: any of them takes it out)
            [one] => eject(one.0),
            _ => events::emit(Event::UsbMany),
        }
        *USB.lock().unwrap() = (now, Some(Instant::now()));
    });
}

fn read_usb() -> Usb {
    letters().into_iter().filter(|&l| matches!(kind(l), 2 | 3) && volume(l).is_some_and(|d| d.usb() && d.loaded())).map(|l| (l, name(l))).collect()
}

fn eject_now(letter: char) -> Result<(), String> {
    let number = {
        let v = volume(letter).ok_or("no such drive")?;
        if !v.usb() {
            return Err("not a USB drive".into());
        }
        v.number().ok_or("no device number")?
        // (closed here: our own open handle must not hold it back)
    };
    let node = disk_node(number).ok_or("disk not found")?;
    let mut parent = 0u32;
    if unsafe { CM_Get_Parent(&mut parent, node, 0) } != CR_SUCCESS {
        return Err("no parent".into());
    }
    // the first request often fails while Windows is still writing to it
    let mut why = String::new();
    for i in 0..4 {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(400));
        }
        let mut veto = PNP_VETO_TYPE::default();
        let mut who = [0u16; 260];
        let r = unsafe { CM_Request_Device_EjectW(parent, Some(&mut veto), Some(&mut who), 0) };
        if r == CR_SUCCESS && veto == PNP_VetoTypeUnknown {
            return Ok(());
        }
        why = format!("{r:?} {veto:?}");
    }
    Err(why)
}

/// The disk with this number, as a device node.
fn disk_node(number: (u32, u32)) -> Option<u32> {
    // DEVPKEY_Device_InstanceId
    const INSTANCE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x78c34fc8_104a_4aca_9ea4_524d52996e57), pid: 256 };
    let mut len = 0u32;
    let mut list;
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut len, &GUID_DEVINTERFACE_DISK, PCWSTR::null(), CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
        list = vec![0u16; len as usize];
        if CM_Get_Device_Interface_ListW(&GUID_DEVINTERFACE_DISK, PCWSTR::null(), &mut list, CM_GET_DEVICE_INTERFACE_LIST_PRESENT) != CR_SUCCESS {
            return None;
        }
    }
    let path = list.split(|c| *c == 0).filter(|p| !p.is_empty()).map(String::from_utf16_lossy).find(|p| Device::open(p).and_then(|d| d.number()) == Some(number))?;
    let mut id = [0u16; 400];
    let mut size = size_of_val(&id) as u32;
    let mut kind = DEVPROPTYPE::default();
    let mut node = 0u32;
    unsafe {
        if CM_Get_Device_Interface_PropertyW(&HSTRING::from(path), &INSTANCE, &mut kind, Some(id.as_mut_ptr() as *mut u8), &mut size, 0) != CR_SUCCESS {
            return None;
        }
        (CM_Locate_DevNodeW(&mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL) == CR_SUCCESS).then_some(node)
    }
}

// ---------------------------------------------------------------- almost full

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Low {
    pub letter: char,
    pub free: u64,
    pub total: u64,
    /// what its Recycle Bin holds
    pub bin: u64,
}

/// Under a tenth free, and under 20 GB (a tenth of a big disk is still plenty).
fn is_low(free: u64, total: u64) -> bool {
    free < total / 10 && free < 20_000_000_000
}

pub fn warn_on() -> bool {
    crate::reg::get_bool("DiskWarn", true)
}

/// A drive is told about once a week at most.
const AGAIN: i64 = 7 * 86_400;

fn told() -> Vec<(char, i64)> {
    let s = crate::reg::get_string("DiskWarned").unwrap_or_default();
    s.split(',').filter_map(|p| Some((p.chars().next()?, p.get(1..)?.parse().ok()?))).collect()
}

/// It was shown: not again for a week.
pub fn mark(letter: char, now: i64) {
    let mut t = told();
    t.retain(|(l, _)| *l != letter);
    t.push((letter, now));
    crate::reg::set_string("DiskWarned", &t.iter().map(|(l, at)| format!("{l}{at}")).collect::<Vec<_>>().join(","));
}

static LOW: Mutex<Option<Low>> = Mutex::new(None);

/// Look at the disks in this computer (in the background: a sleeping one takes a while).
pub fn look() {
    let (told, now) = (told(), crate::ai::unix_now());
    std::thread::spawn(move || {
        let found = letters().into_iter().filter(|&l| kind(l) == 3 && !is_usb(l)).find_map(|letter| {
            // (a clock set back does not keep it quiet for ever)
            if told.iter().any(|(l, at)| *l == letter && (0..AGAIN).contains(&(now - at))) {
                return None;
            }
            let (mut free, mut total) = (0u64, 0u64);
            unsafe { GetDiskFreeSpaceExW(&HSTRING::from(format!("{letter}:\\")), Some(&mut free), Some(&mut total), None) }.ok()?;
            is_low(free, total).then(|| Low { letter, free, total, bin: bin(letter) })
        });
        *LOW.lock().unwrap() = found;
    });
}

/// The drive found almost full, once.
pub fn take_low() -> Option<Low> {
    LOW.lock().unwrap().take()
}

/// Bytes in a drive's Recycle Bin (this user's).
fn bin(letter: char) -> u64 {
    use windows::Win32::UI::Shell::{SHQUERYRBINFO, SHQueryRecycleBinW};
    let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    match unsafe { SHQueryRecycleBinW(&HSTRING::from(format!("{letter}:\\")), &mut q) } {
        Ok(()) => q.i64Size.max(0) as u64,
        Err(_) => 0,
    }
}

/// Empty a drive's Recycle Bin for good (the user confirmed it on the island). Event::BinEmptied
/// carries how much went.
pub fn empty_bin(letter: char) {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND, SHEmptyRecycleBinW};
    std::thread::spawn(move || unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let before = bin(letter);
        let r = SHEmptyRecycleBinW(None, &HSTRING::from(format!("{letter}:\\")), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND);
        if let Err(e) = &r {
            events::log(&format!("recycle bin: {e}"));
        }
        let gone = before.saturating_sub(bin(letter));
        if com {
            CoUninitialize();
        }
        events::emit(Event::BinEmptied(gone));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_only_when_really_little_is_left() {
        const GB: u64 = 1_000_000_000;
        assert!(is_low(9 * GB, 100 * GB));
        assert!(!is_low(11 * GB, 100 * GB));
        assert!(!is_low(150 * GB, 2000 * GB)); // 7.5 %, but plenty
        assert!(is_low(19 * GB, 2000 * GB));
        assert!(!is_low(0, 0));
    }

    #[test]
    fn a_drive_is_told_once_a_week() {
        let saved = crate::reg::get_string("DiskWarned").unwrap_or_default();
        crate::reg::set_string("DiskWarned", "");
        mark('C', 100);
        mark('D', 200);
        mark('C', 300);
        assert_eq!(told(), [('D', 200), ('C', 300)]);
        crate::reg::set_string("DiskWarned", &saved);
    }

    /// Finds the disk behind each drive of this computer as a device; ejects nothing.
    #[test]
    #[ignore = "asks the real disks"]
    fn finds_the_disks() {
        for l in letters().into_iter().filter(|&l| kind(l) == 3) {
            let n = volume(l).and_then(|d| d.number());
            let (bus, loaded) = volume(l).map(|d| (d.bus(), d.loaded())).unwrap();
            println!("{l}: bus {bus:?} loaded {loaded} number {n:?} node {:?} bin {}", n.and_then(disk_node), bin(l));
            assert!(bus.is_some() && loaded);
            assert!(n.and_then(disk_node).is_some());
            if !is_usb(l) {
                assert_eq!(eject_now(l), Err("not a USB drive".into()));
            }
        }
    }
}
