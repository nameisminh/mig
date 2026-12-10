//! "Camera ảo" (the Mirror page): the Mirror's picture, background blur or picture included, as
//! a webcam called "mig Camera" that Meet, Zoom, Discord or the Camera app can pick (Windows 11).
//!
//! The camera itself is `mig_vcam.dll` (the `vcam/` crate): a media source that Windows' Frame
//! Server loads when an app opens the camera. Switching on registers it once, machine-wide,
//! which needs admin rights (Windows asks, UAC): an elevated `mig --vcam-install` copies the
//! DLL to Program Files (where the Frame Server service may read it), registers its COM class
//! under HKLM and makes the virtual camera with `MFCreateVirtualCamera`. Switching off undoes
//! it the same way (`--vcam-remove`).
//!
//! Frames travel through shared memory (`vcam/src/proto.rs`, compiled in here too): mig writes
//! each Mirror frame after its background is applied; the camera marks when an app last took
//! one, and while that is recent mig keeps its own camera on, Mirror page open or not.

#[path = "../vcam/src/proto.rs"]
#[allow(dead_code)]
mod proto;

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Memory::{
    FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW,
    UnmapViewOfFile,
};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
use windows::Win32::UI::Shell::{
    SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
use windows::core::{HSTRING, PCWSTR, w};

pub use proto::CAMERA_NAME;

pub const INSTALL_ARG: &str = "--vcam-install";
pub const REMOVE_ARG: &str = "--vcam-remove";
const DLL: &str = "mig_vcam.dll";
const SETTING: &str = "VirtualCam";

fn clsid_key() -> String {
    format!(r"SOFTWARE\Classes\CLSID\{}", proto::CLSID_STR)
}

fn now_ms() -> u64 {
    unsafe { GetTickCount64() }
}

/// Virtual cameras came with Windows 11 (build 22000).
pub fn supported() -> bool {
    static S: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *S.get_or_init(|| {
        hklm_string(
            r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "CurrentBuildNumber",
        )
        .and_then(|b| b.trim().parse::<u32>().ok())
        .is_some_and(|b| b >= 22000)
    })
}

/// The setting: feed the virtual camera.
pub fn enabled() -> bool {
    crate::reg::get_bool(SETTING, false)
}

/// Is the camera registered, its DLL where the registry says?
pub fn installed() -> bool {
    hklm_string(&format!(r"{}\InprocServer32", clsid_key()), "")
        .is_some_and(|p| std::path::Path::new(&p).exists())
}

fn hklm_string(key: &str, name: &str) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let name = HSTRING::from(name);
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(key),
            if name.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(name.as_ptr())
            },
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    if r.is_err() {
        return None;
    }
    let n = (size as usize / 2).saturating_sub(1).min(buf.len());
    Some(
        String::from_utf16_lossy(&buf[..n])
            .trim_end_matches('\0')
            .to_string(),
    )
}

// ---------------------------------------------------------------- frames to the camera

/// The shared block, once the camera has made it.
struct Map {
    h: HANDLE,
    s: proto::Shared,
}

unsafe impl Send for Map {}

impl Drop for Map {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS {
                Value: self.s.base() as *mut _,
            });
            let _ = CloseHandle(self.h);
        }
    }
}

static MAP: Mutex<(Option<Map>, Option<Instant>)> = Mutex::new((None, None));

/// Run `f` on the shared block, opening it first (at most once a second while it is missing).
fn with_map<R>(f: impl FnOnce(&proto::Shared) -> R) -> Option<R> {
    let mut m = MAP.lock().unwrap();
    if m.0.is_none() && m.1.is_none_or(|t| t.elapsed() > Duration::from_secs(1)) {
        m.1 = Some(Instant::now());
        m.0 = open_map();
    }
    m.0.as_ref().map(|map| f(&map.s))
}

fn open_map() -> Option<Map> {
    unsafe {
        let h = OpenFileMappingW(
            (FILE_MAP_READ | FILE_MAP_WRITE).0,
            false,
            &HSTRING::from(proto::MAP_NAME),
        )
        .ok()?;
        let v = MapViewOfFile(h, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, proto::MAP_SIZE);
        if v.Value.is_null() {
            let _ = CloseHandle(h);
            return None;
        }
        Some(Map {
            h,
            s: proto::Shared::new(v.Value as *mut u8),
        })
    }
}

/// The camera (camera.rs) made a frame: mirrored RGBA, its background already applied.
pub fn push(w: u32, h: u32, rgba: &[u8]) {
    if enabled() {
        with_map(|s| s.write(w, h, proto::MIRRORED, rgba, now_ms()));
    }
}

/// Is an app taking frames from "mig Camera" right now?
pub fn in_use() -> bool {
    enabled() && with_map(|s| s.in_use(now_ms())).unwrap_or(false)
}

/// At start: watch for apps using the camera, and keep mig's own camera on while they do.
pub fn start() {
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if in_use() {
                crate::camera::keep_on();
            }
        }
    });
}

// ---------------------------------------------------------------- the switch

/// what the last switch did
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    /// waiting for Windows (UAC) and the elevated mig
    Busy,
    /// Windows said no, or registering failed
    Failed,
}

static BUSY: AtomicBool = AtomicBool::new(false);
static FAILED: AtomicU8 = AtomicU8::new(0);

pub fn status() -> Status {
    if BUSY.load(Ordering::SeqCst) {
        Status::Busy
    } else if FAILED.load(Ordering::SeqCst) != 0 {
        Status::Failed
    } else {
        Status::Idle
    }
}

/// The switch: on registers the camera (Windows asks once), off takes it away again.
pub fn toggle() {
    if BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    FAILED.store(0, Ordering::SeqCst);
    let on = !enabled();
    crate::reg::set_bool(SETTING, on);
    if on == installed() {
        BUSY.store(false, Ordering::SeqCst);
        return;
    }
    std::thread::spawn(move || {
        let ok = run_elevated(if on { INSTALL_ARG } else { REMOVE_ARG });
        if !ok {
            crate::events::log(&format!(
                "vcam: {} did not finish",
                if on { "install" } else { "remove" }
            ));
            FAILED.store(1, Ordering::SeqCst);
            if on {
                crate::reg::set_bool(SETTING, false);
            }
        }
        BUSY.store(false, Ordering::SeqCst);
        crate::events::emit(crate::events::Event::Redraw);
    });
}

/// Start this exe as administrator with `arg` and wait for it. True when it ran and succeeded.
fn run_elevated(arg: &str) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(arg);
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info).is_err() || info.hProcess.is_invalid() {
            return false;
        }
        let done = WaitForSingleObject(info.hProcess, 120_000) == WAIT_OBJECT_0;
        let mut code = 1u32;
        let _ = GetExitCodeProcess(info.hProcess, &mut code);
        let _ = CloseHandle(info.hProcess);
        done && code == 0
    }
}

// ---------------------------------------------------------------- the elevated part

/// `mig --vcam-install` / `--vcam-remove` (run elevated by the switch): do it and say how it went.
pub fn run_if_asked(args: &[String]) -> Option<i32> {
    let r = if args.iter().any(|a| a == INSTALL_ARG) {
        install()
    } else if args.iter().any(|a| a == REMOVE_ARG) {
        remove()
    } else {
        return None;
    };
    Some(match r {
        Ok(()) => 0,
        Err(e) => {
            crate::events::log(&format!("vcam: {e}"));
            1
        }
    })
}

/// Where the DLL lives for Frame Server: Program Files, which every service may read.
fn dll_home() -> PathBuf {
    let pf = std::env::var_os("ProgramW6432")
        .or_else(|| std::env::var_os("ProgramFiles"))
        .unwrap_or_else(|| r"C:\Program Files".into());
    PathBuf::from(pf).join("mig").join("vcam")
}

fn install() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let src = exe.with_file_name(DLL);
    if !src.exists() {
        return Err(format!("{} is missing next to mig.exe", DLL));
    }
    let dir = dll_home();
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let dest = dir.join(DLL);
    if std::fs::copy(&src, &dest).is_err() {
        // Frame Server still holds the old one: move it aside (allowed while loaded), then copy
        let old = dir.join(format!("{DLL}.{}.old", now_ms()));
        std::fs::rename(&dest, &old).map_err(|e| format!("{}: {e}", dest.display()))?;
        delete_later(&old);
        std::fs::copy(&src, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    }
    // the COM class, machine-wide: Frame Server (a service) reads HKLM
    let key = clsid_key();
    set_hklm(&key, "", CAMERA_NAME)?;
    set_hklm(
        &format!(r"{key}\InprocServer32"),
        "",
        &dest.display().to_string(),
    )?;
    set_hklm(&format!(r"{key}\InprocServer32"), "ThreadingModel", "Both")?;
    // the camera, for everyone, kept across restarts
    with_mf(|| unsafe {
        let cam = MFCreateVirtualCamera(
            MFVirtualCameraType_SoftwareCameraSource,
            MFVirtualCameraLifetime_System,
            MFVirtualCameraAccess_AllUsers,
            &HSTRING::from(CAMERA_NAME),
            &HSTRING::from(proto::CLSID_STR),
            None,
        )?;
        cam.Start(None)?;
        let _ = cam.Shutdown();
        Ok(())
    })
}

fn remove() -> Result<(), String> {
    let r = with_mf(|| unsafe {
        let cam = MFCreateVirtualCamera(
            MFVirtualCameraType_SoftwareCameraSource,
            MFVirtualCameraLifetime_System,
            MFVirtualCameraAccess_AllUsers,
            &HSTRING::from(CAMERA_NAME),
            &HSTRING::from(proto::CLSID_STR),
            None,
        )?;
        cam.Remove()?;
        let _ = cam.Shutdown();
        Ok(())
    });
    unsafe {
        let _ = RegDeleteTreeW(HKEY_LOCAL_MACHINE, &HSTRING::from(clsid_key()));
    }
    // the DLL may still be loaded: then it goes at the next restart
    let dir = dll_home();
    if let Ok(list) = std::fs::read_dir(&dir) {
        for f in list.flatten() {
            if std::fs::remove_file(f.path()).is_err() {
                delete_later(&f.path());
            }
        }
    }
    let _ = std::fs::remove_dir(&dir);
    let _ = std::fs::remove_dir(dir.parent().unwrap_or(&dir));
    r
}

fn with_mf(f: impl FnOnce() -> windows::core::Result<()>) -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let r = match MFStartup(MF_VERSION, MFSTARTUP_FULL) {
            Ok(()) => {
                let r = f();
                let _ = MFShutdown();
                r
            }
            Err(e) => Err(e),
        };
        CoUninitialize();
        r.map_err(|e| format!("virtual camera: {}", e.message()))
    }
}

fn set_hklm(key: &str, name: &str, value: &str) -> Result<(), String> {
    let data: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
    let name = HSTRING::from(name);
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            &HSTRING::from(key),
            if name.is_empty() {
                PCWSTR::null()
            } else {
                PCWSTR(name.as_ptr())
            },
            REG_SZ.0,
            Some(bytes.as_ptr() as *const _),
            bytes.len() as u32,
        )
    };
    r.ok().map_err(|e| format!(r"HKLM\{key}: {}", e.message()))
}

/// Delete a file at the next restart (it is in use now).
fn delete_later(p: &std::path::Path) {
    use windows::Win32::Storage::FileSystem::{MOVEFILE_DELAY_UNTIL_REBOOT, MoveFileExW};
    unsafe {
        let _ = MoveFileExW(
            &HSTRING::from(p.as_os_str()),
            PCWSTR::null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_clsid_string_matches_the_number() {
        let g = windows::core::GUID::from_u128(super::proto::CLSID);
        assert_eq!(format!("{{{g:?}}}"), super::proto::CLSID_STR);
    }

    #[test]
    fn the_dll_goes_to_program_files() {
        let p = super::dll_home();
        assert!(p.ends_with(r"mig\vcam"));
        assert!(
            !p.starts_with(std::env::var("USERPROFILE").unwrap_or_else(|_| "?".into())),
            "Frame Server can't read the user's folders"
        );
    }
}
