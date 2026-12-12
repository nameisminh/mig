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
    /// the player: "Spotify", "YouTube Music · Chrome", …, and how many are open (the card offers a switch)
    pub source: String,
    pub players: u8,
    /// shuffle and repeat (0 off, 1 this song, 2 the list), when the player lets them be changed
    pub shuffle: Option<bool>,
    pub repeat: Option<u8>,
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
    /// shuffle on / off
    Shuffle,
    /// repeat: off → list → track
    Repeat,
    /// follow the next open player (several playing at once)
    Switch,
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
        crate::events::thread_cpu("sys");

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

type Session = windows::Media::Control::GlobalSystemMediaTransportControlsSession;

/// The player the user picked on the music card (its AppUserModelID; empty: follow Windows).
static PICK: Mutex<String> = Mutex::new(String::new());

fn app_id(s: &Session) -> String {
    s.SourceAppUserModelId().map(|id| id.to_string_lossy()).unwrap_or_default()
}

fn is_browser(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    !id.contains("_crx_") && !is_music_app(&id)
}

/// A player the island may follow. With MUSIC_ONLY a browser tab counts only when it plays
/// music: Spotify and YouTube Music on the web tell the album, a video or a feed does not.
fn allowed(s: &Session) -> bool {
    if !MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    let id = app_id(s);
    if is_music_app(&id) {
        return true;
    }
    s.TryGetMediaPropertiesAsync()
        .and_then(|op| op.join())
        .and_then(|p| p.AlbumTitle())
        .is_ok_and(|al| !al.is_empty())
}

fn players(m: &Manager) -> Vec<Session> {
    m.GetSessions().map(|v| v.into_iter().filter(allowed).collect()).unwrap_or_default()
}

/// The player the island follows: the one picked on the music card while it is open, else
/// Windows' current one, or with MUSIC_ONLY the first music player (a playing one first).
fn session(m: &Manager) -> windows::core::Result<Session> {
    {
        let mut pick = PICK.lock().unwrap();
        if !pick.is_empty() {
            match m.GetSessions()?.into_iter().find(|s| app_id(s) == *pick) {
                Some(s) => return Ok(s),
                None => pick.clear(), // that player closed: back to following Windows
            }
        }
    }
    let cur = m.GetCurrentSession();
    if !MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return cur;
    }
    let playing = |s: &Session| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing);
    if let Ok(c) = &cur {
        if allowed(c) && playing(c) {
            return cur;
        }
    }
    let all = players(m);
    if let Some(s) = all.iter().find(|s| playing(s)).or(all.first()) {
        return Ok(s.clone());
    }
    Err(windows::core::Error::from(windows::Win32::Foundation::E_FAIL))
}

/// The music card's player button: on to the next open player (Spotify app → YouTube Music
/// in Chrome → …), and keep to it.
fn switch_player(m: &Manager) {
    let all: Vec<Session> = players(m)
        .into_iter()
        .filter(|s| s.TryGetMediaPropertiesAsync().and_then(|op| op.join()).and_then(|p| p.Title()).is_ok_and(|t| !t.is_empty()))
        .collect();
    if all.len() < 2 {
        return;
    }
    let cur = session(m).map(|s| app_id(&s)).unwrap_or_default();
    let at = all.iter().position(|s| app_id(s) == cur).map_or(0, |i| i + 1);
    *PICK.lock().unwrap() = app_id(&all[at % all.len()]);
}

/// What to call the player on the card: Spotify / YouTube Music (the app, or on the web in a
/// browser, told by the browser window's title), else the app's own name.
fn source_name(id: &str, title: &str, artist: &str, album: bool) -> String {
    let low = id.to_ascii_lowercase();
    if low.contains("spotify") {
        return "Spotify".into();
    }
    if low.contains("cinhimbnkkaeohfgghhklpknlkffjgod") || low.contains("youtube") || low.contains("ytm") {
        return "YouTube Music".into();
    }
    if low.contains("_crx_") {
        return "Web app".into();
    }
    if is_browser(id) {
        // only a tab that plays music (it tells the album) can be one of them
        // Spotify's tab reads "Song • Artist", YouTube Music's ends in "YouTube Music"
        let spotify = format!("{title} \u{2022} {artist}");
        let mut web = None;
        for t in if album { window_titles() } else { Vec::new() } {
            if t.contains("YouTube Music") {
                web = Some("YouTube Music");
            } else if !title.is_empty() && t.starts_with(&spotify) {
                web = Some("Spotify");
            }
            if web.is_some() {
                break;
            }
        }
        let browser = [("msedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("308046b0af4a39cb", "Firefox"), ("opera", "Opera"), ("brave", "Brave"), ("vivaldi", "Vivaldi")]
            .iter()
            .find(|(k, _)| low.contains(k))
            .map_or("Web", |(_, n)| n);
        return match web {
            Some(w) => format!("{w} \u{00B7} {browser}"),
            None => browser.to_string(),
        };
    }
    // a desktop app: its exe or package name, made readable
    let name = id.rsplit(|c| c == '\\' || c == '!').next().unwrap_or(id);
    let name = name.trim_end_matches(".exe").trim_end_matches(".EXE");
    let name = name.split('.').next_back().unwrap_or(name);
    let mut c = name.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The titles of the visible top-level windows.
fn window_titles() -> Vec<String> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let out = unsafe { &mut *(l.0 as *mut Vec<String>) };
        if unsafe { IsWindowVisible(h) }.as_bool() {
            let mut buf = [0u16; 256];
            let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
            if n > 0 {
                out.push(String::from_utf16_lossy(&buf[..n]));
            }
        }
        true.into()
    }
    let mut out: Vec<String> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

fn send_cmd(m: &Manager, cmd: MediaCmd) -> windows::core::Result<()> {
    use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
    if cmd == MediaCmd::Switch {
        switch_player(m);
        return Ok(());
    }
    let s = session(m)?;
    let ok = match cmd {
        MediaCmd::Toggle => s.TryTogglePlayPauseAsync()?.join()?,
        MediaCmd::Next => s.TrySkipNextAsync()?.join()?,
        MediaCmd::Prev => s.TrySkipPreviousAsync()?.join()?,
        MediaCmd::Seek(secs) => {
            let start = s.GetTimelineProperties()?.StartTime()?.duration;
            s.TryChangePlaybackPositionAsync(start + (secs.max(0.0) * 10_000_000.0) as i64)?.join()?
        }
        MediaCmd::Shuffle => {
            let on = s.GetPlaybackInfo()?.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false);
            s.TryChangeShuffleActiveAsync(!on)?.join()?
        }
        MediaCmd::Repeat => {
            // off → the whole list → this song → off, like the players' own button
            let now = s.GetPlaybackInfo()?.AutoRepeatMode().and_then(|v| v.Value()).unwrap_or(Repeat::None);
            let next = match now {
                Repeat::None => Repeat::List,
                Repeat::List => Repeat::Track,
                _ => Repeat::None,
            };
            s.TryChangeAutoRepeatModeAsync(next)?.join()?
        }
        MediaCmd::Switch => true,
    };
    let _ = ok;
    Ok(())
}

fn media(m: &Manager) -> windows::core::Result<Option<Media>> {
    // the player's name, worked out once per player and song (it reads the window titles)
    static SOURCE: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
    let Ok(s) = session(m) else {
        return Ok(None);
    };
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let title = props.Title()?.to_string_lossy();
    if title.is_empty() {
        return Ok(None);
    }
    let artist = props.Artist()?.to_string_lossy();
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let (position, duration) = timeline(&s, playing).unwrap_or((0.0, 0.0));
    let id = app_id(&s);
    let source = {
        let mut c = SOURCE.lock().unwrap();
        let key = format!("{id}|{title}");
        if c.0 != key {
            let album = props.AlbumTitle().is_ok_and(|a| !a.is_empty());
            *c = (key, source_name(&id, &title, &artist, album));
        }
        c.1.clone()
    };
    let ctl = info.Controls()?;
    let shuffle = if ctl.IsShuffleEnabled().unwrap_or(false) {
        Some(info.IsShuffleActive().and_then(|v| v.Value()).unwrap_or(false))
    } else {
        None
    };
    let repeat = if ctl.IsRepeatEnabled().unwrap_or(false) {
        Some(info.AutoRepeatMode().and_then(|v| v.Value()).map_or(0, |r| r.0.clamp(0, 2) as u8))
    } else {
        None
    };
    let players = m.GetSessions().map_or(1, |v| v.into_iter().filter(allowed).count()).min(9) as u8;
    Ok(Some(Media {
        title,
        artist,
        playing,
        position,
        duration,
        sampled: std::time::Instant::now(),
        cover: None,
        source,
        players,
        shuffle,
        repeat,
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

/// Is the primary mouse button held right now (global; left, or right when they are swapped).
pub fn primary_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    let vk = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
    let state = unsafe { GetAsyncKeyState(vk.0 as i32) };
    state < 0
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


/// Windows' "Animation effects" is off (Settings → Accessibility → Visual effects): the island
/// changes at once instead of moving. Read once, again on `refresh_motion` (WM_SETTINGCHANGE).
/// Debug: env ISLAND_NO_MOTION=1 acts as if it were off.
pub fn reduce_motion() -> bool {
    use std::sync::atomic::Ordering;
    match REDUCE.load(Ordering::Relaxed) {
        0 => refresh_motion(),
        v => v == 2,
    }
}

static REDUCE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn refresh_motion() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW};
    let mut on = windows::core::BOOL(1);
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    let reduce = !on.as_bool() || std::env::var_os("ISLAND_NO_MOTION").is_some();
    REDUCE.store(if reduce { 2 } else { 1 }, std::sync::atomic::Ordering::Relaxed);
    reduce
}
