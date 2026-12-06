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
    /// album art, square RGBA (premultiplied), COVER_PX on each side
    pub cover: Option<Arc<Vec<u8>>>,
}

pub const COVER_PX: u32 = 96;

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
    /// jump to this many seconds into the track
    Seek(f64),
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
    let mut cover_cache: (String, Option<Arc<Vec<u8>>>, u8) = (String::new(), None, 0);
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
        if let (Some(m), Some(md)) = (&manager, info.media.as_mut()) {
            md.cover = cover_for(m, &format!("{}|{}", md.title, md.artist), &mut cover_cache);
        }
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

/// Only music apps on the island (Settings → Music): a web browser's tab (a video, a
/// social feed) is skipped, an installed web app (YouTube Music, Spotify web as an app) is not.
pub static MUSIC_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Is this player (its AppUserModelID) a music app rather than a browser tab?
pub fn is_music_app(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    if id.contains("_crx_") {
        return true; // a web app installed from Chrome/Edge
    }
    !["chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "thebrowsercompany", "browser.exe", "zen.exe", "308046b0af4a39cb"]
        .iter()
        .any(|b| id.contains(b))
}

/// The player the island follows: Windows' current one, or with MUSIC_ONLY the first
/// music app (a playing one first).
fn session(m: &Manager) -> windows::core::Result<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    let cur = m.GetCurrentSession();
    if !MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return cur;
    }
    let ok = |s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession| {
        s.SourceAppUserModelId().map(|id| is_music_app(&id.to_string_lossy())).unwrap_or(false)
    };
    let playing = |s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession| {
        s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing)
    };
    if let Ok(c) = &cur {
        if ok(c) && playing(c) {
            return cur;
        }
    }
    let all: Vec<_> = m.GetSessions()?.into_iter().filter(|s| ok(s)).collect();
    if let Some(s) = all.iter().find(|s| playing(s)).or(all.first()) {
        return Ok(s.clone());
    }
    Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

fn send_cmd(m: &Manager, cmd: MediaCmd) -> windows::core::Result<()> {
    let s = session(m)?;
    let op = match cmd {
        MediaCmd::Toggle => s.TryTogglePlayPauseAsync()?,
        MediaCmd::Next => s.TrySkipNextAsync()?,
        MediaCmd::Prev => s.TrySkipPreviousAsync()?,
        MediaCmd::Seek(secs) => {
            let start = s.GetTimelineProperties()?.StartTime()?.duration;
            s.TryChangePlaybackPositionAsync(start + (secs.max(0.0) * 10_000_000.0) as i64)?
        }
    };
    op.join()?;
    Ok(())
}

fn media(m: &Manager) -> windows::core::Result<Option<Media>> {
    let Ok(s) = session(m) else {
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
        cover: None,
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

/// Running on battery, or Battery saver is on: animate at a lower frame rate. Checked at
/// most every 2 s (it is asked every frame).
pub fn power_saving() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((at, v)) = *c {
        if at.elapsed() < Duration::from_secs(2) {
            return v;
        }
    }
    let mut st = SYSTEM_POWER_STATUS::default();
    let v = unsafe { GetSystemPowerStatus(&mut st).is_ok() }
        // ACLineStatus 0 = on battery; SystemStatusFlag 1 = Battery saver on
        && (st.ACLineStatus == 0 || st.SystemStatusFlag == 1);
    *c = Some((Instant::now(), v));
    v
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

/// Is a Shift key currently held (global).
pub fn shift_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
    unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000 != 0 }
}

/// Seconds since the last keyboard / mouse input anywhere.
pub fn idle_secs() -> u32 {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    unsafe {
        if !GetLastInputInfo(&mut li).as_bool() {
            return 0;
        }
        GetTickCount().wrapping_sub(li.dwTime) / 1000
    }
}

/// The local hour, 0..23.
pub fn local_hour() -> u16 {
    unsafe { GetLocalTime().wHour }
}

/// Album art of the current track, read once per track (title + artist) and kept.
fn cover_for(m: &Manager, key: &str, cache: &mut (String, Option<Arc<Vec<u8>>>, u8)) -> Option<Arc<Vec<u8>>> {
    if cache.0 != key {
        *cache = (key.to_string(), None, 0);
    }
    // players often set the art a moment after the title: retry a few times (every ~2 s)
    if cache.1.is_none() && cache.2 < 24 {
        if cache.2 % 4 == 0 {
            cache.1 = read_cover(m).ok().flatten().map(Arc::new);
        }
        cache.2 += 1;
    }
    cache.1.clone()
}

fn read_cover(m: &Manager) -> windows::core::Result<Option<Vec<u8>>> {
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
        ColorManagementMode, ExifOrientationMode,
    };
    let s = session(m)?;
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let Ok(thumb) = props.Thumbnail() else { return Ok(None) };
    let stream = thumb.OpenReadAsync()?.join()?;
    let dec = BitmapDecoder::CreateAsync(&stream)?.join()?;
    // center-crop to a square, then scale down
    let (w, h) = (dec.PixelWidth()?, dec.PixelHeight()?);
    let side = w.min(h);
    if side == 0 {
        return Ok(None);
    }
    let k = COVER_PX as f64 / side as f64;
    let t = BitmapTransform::new()?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetScaledWidth((w as f64 * k).round() as u32)?;
    t.SetScaledHeight((h as f64 * k).round() as u32)?;
    let (sw, sh) = ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32);
    t.SetBounds(windows::Graphics::Imaging::BitmapBounds {
        X: (sw - COVER_PX.min(sw)) / 2,
        Y: (sh - COVER_PX.min(sh)) / 2,
        Width: COVER_PX.min(sw),
        Height: COVER_PX.min(sh),
    })?;
    let data = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Premultiplied,
            &t,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    let px = data.DetachPixelData()?.to_vec();
    Ok((px.len() == (COVER_PX * COVER_PX * 4) as usize).then_some(px))
}

#[cfg(test)]
mod music_app_tests {
    #[test]
    fn browsers_are_not_music_apps() {
        assert!(!super::is_music_app("MSEdge"));
        assert!(!super::is_music_app("chrome.exe"));
        assert!(!super::is_music_app("308046B0AF4A39CB")); // Firefox, by its id
        assert!(super::is_music_app("Spotify.exe"));
        assert!(super::is_music_app("ytm-rs.exe"));
        assert!(super::is_music_app("Chrome._crx_cinhimbnkkaeohfgghhklpknlkffjgod")); // an installed web app
    }
}
