//! Windows system info: clock, battery, now-playing media (GSMTC) and cursor position.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Clone, Default)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
}

#[derive(Clone, Copy)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Default)]
pub struct SysInfo {
    pub clock: String,
    pub date: String,
    pub battery: Option<Battery>,
    pub media: Option<Media>,
}

pub type Shared = Arc<Mutex<SysInfo>>;

#[derive(Clone, Copy)]
pub enum MediaCmd {
    Toggle,
    Next,
    Prev,
}

pub fn spawn() -> (Shared, Sender<MediaCmd>) {
    let shared: Shared = Arc::new(Mutex::new(SysInfo::default()));
    let (tx, rx) = mpsc::channel();
    let s = shared.clone();
    std::thread::spawn(move || worker(s, rx));
    (shared, tx)
}

fn worker(shared: Shared, rx: Receiver<MediaCmd>) {
    let manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
    loop {
        // handle queued commands quickly
        while let Ok(cmd) = rx.try_recv() {
            if let Some(m) = &manager {
                let _ = send_cmd(m, cmd);
            }
        }

        let mut info = SysInfo::default();
        let (clock, date) = now();
        info.clock = clock;
        info.date = date;
        info.battery = battery();
        info.media = manager.as_ref().and_then(|m| media(m).ok().flatten());
        *shared.lock().unwrap() = info;

        // wait up to 500ms, but wake early for a command
        if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(500)) {
            if let Some(m) = &manager {
                let _ = send_cmd(m, cmd);
            }
            std::thread::sleep(Duration::from_millis(150)); // let the player update
        }
    }
}

fn send_cmd(m: &Manager, cmd: MediaCmd) -> windows::core::Result<()> {
    let s = m.GetCurrentSession()?;
    let op = match cmd {
        MediaCmd::Toggle => s.TryTogglePlayPauseAsync()?,
        MediaCmd::Next => s.TrySkipNextAsync()?,
        MediaCmd::Prev => s.TrySkipPreviousAsync()?,
    };
    op.join()?;
    Ok(())
}

fn media(m: &Manager) -> windows::core::Result<Option<Media>> {
    let Ok(s) = m.GetCurrentSession() else {
        return Ok(None);
    };
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = props.Title()?.to_string_lossy();
    if title.is_empty() {
        return Ok(None);
    }
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
    Ok(Some(Media {
        title,
        artist: props.Artist()?.to_string_lossy(),
        playing,
    }))
}

fn battery() -> Option<Battery> {
    let mut st = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut st).ok()? };
    // 128 = no system battery, 255 = unknown
    if st.BatteryFlag & 128 != 0 || st.BatteryLifePercent == 255 {
        return None;
    }
    Some(Battery {
        percent: st.BatteryLifePercent,
        charging: st.ACLineStatus == 1,
    })
}

fn now() -> (String, String) {
    let t = unsafe { GetLocalTime() };
    const DAYS: [&str; 7] = ["Chủ nhật", "Thứ hai", "Thứ ba", "Thứ tư", "Thứ năm", "Thứ sáu", "Thứ bảy"];
    (
        format!("{:02}:{:02}", t.wHour, t.wMinute),
        format!("{}, {:02}/{:02}/{}", DAYS[t.wDayOfWeek as usize % 7], t.wDay, t.wMonth, t.wYear),
    )
}

/// Global cursor position in physical pixels.
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? };
    Some((p.x, p.y))
}

/// Is the left mouse button currently held (global, works under click-through).
pub fn left_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 }
}
