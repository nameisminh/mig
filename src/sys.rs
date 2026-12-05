//! Windows system info: clock, battery, now-playing media (GSMTC) and cursor position.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::events::{Event, emit};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Win32::Foundation::POINT;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

#[derive(Clone)]
pub struct Media {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// playback position (s) at `sampled`, and track length (s; 0 = unknown)
    pub position: f64,
    pub duration: f64,
    pub sampled: std::time::Instant,
}

impl Media {
    /// Current position, advanced by the time since it was sampled while playing.
    pub fn position_now(&self) -> f64 {
        let p = if self.playing { self.position + self.sampled.elapsed().as_secs_f64() } else { self.position };
        if self.duration > 0.0 { p.clamp(0.0, self.duration) } else { p.max(0.0) }
    }
}

#[derive(Clone, Copy)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Default)]
pub struct SysInfo {
    pub clock: String,
    /// (year, month, day, day of week with 0 = Sunday)
    pub ymd: (u16, u16, u16, u16),
    pub battery: Option<Battery>,
    pub media: Option<Media>,
    pub mic: bool,
    pub cam: bool,
}

pub type Shared = Arc<Mutex<SysInfo>>;

#[derive(Clone, Copy, PartialEq, Debug)]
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
    let mut last_power: Option<bool> = None;
    loop {
        // handle queued commands quickly
        while let Ok(cmd) = rx.try_recv() {
            if let Some(m) = &manager {
                let _ = send_cmd(m, cmd);
            }
        }

        let mut info = SysInfo::default();
        let (clock, ymd) = now();
        info.clock = clock;
        info.ymd = ymd;
        info.battery = battery();
        if let Some(b) = info.battery {
            if last_power.is_some_and(|c| c != b.charging) {
                emit(Event::Power { charging: b.charging, percent: b.percent });
            }
            last_power = Some(b.charging);
        }
        info.mic = crate::reg::device_in_use("microphone");
        info.cam = crate::reg::device_in_use("webcam");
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
    let (position, duration) = timeline(&s, playing).unwrap_or((0.0, 0.0));
    Ok(Some(Media {
        title,
        artist: props.Artist()?.to_string_lossy(),
        playing,
        position,
        duration,
        sampled: std::time::Instant::now(),
    }))
}

/// (position now, length) in seconds. Players update the timeline only now and then,
/// so extrapolate from its LastUpdatedTime while playing.
fn timeline(s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession, playing: bool) -> windows::core::Result<(f64, f64)> {
    let t = s.GetTimelineProperties()?;
    let secs = |ticks: i64| ticks as f64 / 10_000_000.0;
    let start = secs(t.StartTime()?.duration);
    let end = secs(t.EndTime()?.duration);
    let mut pos = secs(t.Position()?.duration) - start;
    if playing {
        let updated = t.LastUpdatedTime()?.universal_time;
        let now = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        let now = ((now.dwHighDateTime as i64) << 32) | now.dwLowDateTime as i64;
        let since = secs(now - updated);
        if (0.0..6.0 * 3600.0).contains(&since) {
            pos += since;
        }
    }
    Ok((pos, (end - start).max(0.0)))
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

fn now() -> (String, (u16, u16, u16, u16)) {
    let t = unsafe { GetLocalTime() };
    (format!("{:02}:{:02}", t.wHour, t.wMinute), (t.wYear, t.wMonth, t.wDay, t.wDayOfWeek))
}

/// Global cursor position in physical pixels.
pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p).ok()? };
    Some((p.x, p.y))
}

/// Is a Ctrl key currently held (global).
pub fn ctrl_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL};
    unsafe { GetAsyncKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000 != 0 }
}

/// Is the left mouse button currently held (global, works under click-through).
pub fn left_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000 != 0 }
}
