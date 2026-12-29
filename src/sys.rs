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
    pub video_url: Option<String>,
    /// the account's picture (a link), for a video read from its page (TikTok, a Facebook reel)
    pub avatar: Option<String>,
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
    pub fn is_tiktok(&self) -> bool {
        self.source == "TikTok" || self.source.starts_with("TikTok · ")
    }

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
    /// every player that plays stops (the sleep timer)
    Pause,
}

#[path="player_shuffle.rs"]
pub mod shuffle;

pub fn spawn() -> (Shared, Sender<MediaCmd>) {
    let shared: Shared = Arc::new(Mutex::new(SysInfo::default()));
    let (tx, rx) = mpsc::channel();
    let s = shared.clone();
    std::thread::spawn(move || worker(s, rx));
    (shared, tx)
}

fn worker(shared: Shared, rx: Receiver<MediaCmd>) {
    let mut manager = None;
    let mut retry_manager = std::time::Instant::now();
    let mut last_power: Option<bool> = None;
    let mut cover_cache = CoverCache::default();
    let mut watcher=shuffle::Watch::default();
    // UI Automation (a page's own link) needs COM on this thread
    let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
    loop {
        if manager.is_none() && std::time::Instant::now() >= retry_manager {
            manager = Manager::RequestAsync().and_then(|op| op.join()).ok();
            retry_manager = std::time::Instant::now() + Duration::from_secs(5);
        }
        // handle queued commands quickly
        while let Ok(cmd) = rx.try_recv() {
            dispatch(manager.as_ref(),cmd);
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
        info.media = manager.as_ref().and_then(|m| media(m,&mut watcher).ok().flatten());
        if let (Some(m), Some(md)) = (&manager, info.media.as_mut()) {
            md.cover = cover_for(m, &format!("{}|{}|{}", md.source, md.title, md.artist), &mut cover_cache);
            // a video read from its page: the account's picture, not the page's
            if let Some(url) = md.avatar.clone() {
                if let Some(px) = avatar_pixels(&url) {
                    md.cover = Some(px);
                }
            }
        }
        // Edge often tells Windows nothing about a Facebook reel: read it from the page then
        let from_page = info.media.as_ref().is_none_or(|m| !m.playing) && !MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed);
        let page = from_page.then(|| facebook_reel(false)).flatten().filter(|r| r.playing);
        PAGE_REEL.store(page.is_some(), std::sync::atomic::Ordering::Relaxed);
        if let Some(r) = page {
            info.media = Some(r.media());
        }
        *shared.lock().unwrap() = info;
        crate::events::thread_cpu("sys");

        // wait up to 500ms, but wake early for a command
        if let Ok(cmd) = rx.recv_timeout(Duration::from_millis(500)) {
            dispatch(manager.as_ref(),cmd);
            std::thread::sleep(Duration::from_millis(150)); // let the player update
        }
    }
}

#[cfg(test)]
#[test]
fn a_pause_the_player_keeps_quiet_about() {
    let t0 = std::time::Instant::now();
    let at = |s: u64| t0 + Duration::from_secs(s);
    let mut c = None;
    assert_eq!(steady(&mut c, "a", (0, 1), 0.0, true, at(0)), 0.0);
    assert_eq!(steady(&mut c, "a", (0, 1), 10.0, false, at(10)), 10.0); // paused at 10
    assert_eq!(steady(&mut c, "a", (0, 1), 0.0, false, at(50)), 10.0);
    assert_eq!(steady(&mut c, "a", (0, 1), 60.0, true, at(60)), 10.0);
    assert_eq!(steady(&mut c, "a", (0, 1), 65.0, true, at(65)), 15.0);
    assert_eq!(steady(&mut c, "a", (90, 2), 90.0, true, at(66)), 90.0); // it spoke: believed
    assert_eq!(steady(&mut c, "b", (90, 2), 3.0, true, at(67)), 3.0); // another song
}

/// Only music apps on the island (Settings → Music): a web browser's tab (a video, a
/// social feed) is skipped, an installed web app (YouTube Music, Spotify web as an app) is not.
pub static MUSIC_ONLY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Is this player (its AppUserModelID) a music app rather than a browser tab?
pub fn is_music_app(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    if id.contains("tiktok") {
        return false;
    }
    if id.contains("_crx_") {
        return true; // a web app installed from Chrome/Edge
    }
    !["chrome", "msedge", "microsoftedge", "firefox", "opera", "brave", "vivaldi", "coccoc", "thebrowsercompany", "browser.exe", "zen.exe", "308046b0af4a39cb"]
        .iter()
        .any(|b| id.contains(b))
}

type Session = windows::Media::Control::GlobalSystemMediaTransportControlsSession;

/// The player the user picked on the music card (its AppUserModelID; empty: follow Windows).
static PICK: Mutex<String> = Mutex::new(String::new());

fn app_id(s: &Session) -> String {
    s.SourceAppUserModelId().map(|id| id.to_string_lossy()).unwrap_or_default()
}

fn ignored_player(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    id.contains("riot") || id.contains("leagueclient")
}

fn is_browser(id: &str) -> bool {
    let id = id.to_ascii_lowercase();
    !id.contains("tiktok") && !id.contains("_crx_") && !is_music_app(&id)
}

/// A player the island may follow. With MUSIC_ONLY a browser tab counts only when it plays
/// music: Spotify and YouTube Music on the web tell the album, a video or a feed does not.
fn allowed(s: &Session) -> bool {
    // a game launcher's own background video and music (Riot Client) is not something played
    if ignored_player(&app_id(s)) {
        return false;
    }
    if !MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return true;
    }
    let id = app_id(s);
    let low = id.to_ascii_lowercase();
    if low.contains("tiktok") {
        return false;
    }
    let web_app = low.contains("_crx_");
    if !web_app && is_music_app(&id) {
        return true;
    }
    let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|op| op.join()) else { return web_app };
    let album = p.AlbumTitle().unwrap_or_default().to_string_lossy();
    if !web_app && album.is_empty() {
        return false;
    }
    !tiktok_metadata(&p.Title().unwrap_or_default().to_string_lossy(), &p.Artist().unwrap_or_default().to_string_lossy(), &album)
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
            match m.GetSessions()?.into_iter().find(|s| app_id(s) == *pick && allowed(s)) {
                Some(s) => return Ok(s),
                None => pick.clear(), // that player closed: back to following Windows
            }
        }
    }
    let cur = m.GetCurrentSession();
    let playing = |s: &Session| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing);
    if let Ok(c) = &cur {
        if allowed(c) && playing(c) {
            return cur;
        }
    }
    let all = players(m);
    // Windows sometimes keeps a paused session current after Edge starts.
    if let Some(s) = all.iter().find(|s| playing(s)) {
        return Ok(s.clone());
    }
    if let Ok(c) = &cur {
        if allowed(c) { return cur; }
    }
    if let Some(s) = all.first() { return Ok(s.clone()); }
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

fn tiktok_metadata(title: &str, artist: &str, album: &str) -> bool {
    let t = title.trim().to_ascii_lowercase();
    [artist, album].iter().any(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "tiktok" | "tiktok.com" | "www.tiktok.com"))
        || t == "tiktok" || t.starts_with("tiktok - ") || t.starts_with("tiktok · ")
        || [" | tiktok", " - tiktok", " on tiktok", " trên tiktok", " • tiktok"].iter().any(|suffix| t.ends_with(suffix))
}

/// A browser can have many windows. Require the playing video's own title in the
/// TikTok window, not just a TikTok tab somewhere on the desktop.
fn tiktok_window(window: &str, title: &str, browser: &str) -> bool {
    let w = window.to_lowercase();
    let title = title.trim().to_lowercase();
    if title.chars().count() < 4 || !w.contains(&title) {
        return false;
    }
    let page = if browser.is_empty() {
        w.as_str()
    } else {
        let Some((page, suffix)) = w.rsplit_once(" - ").or_else(|| w.rsplit_once(" — ")) else { return false };
        if !suffix.contains(&browser.to_ascii_lowercase()) {
            return false;
        }
        page
    };
    tiktok_metadata(page, "", "")
}

/// What to call the player on the card: Spotify / YouTube Music (the app, or on the web in a
/// browser, told by the browser window's title), else the app's own name.
fn source_name(id: &str, title: &str, artist: &str, album: &str) -> String {
    let low = id.to_ascii_lowercase();
    if low.contains("tiktok") {
        return "TikTok".into();
    }
    if low.contains("spotify") {
        return "Spotify".into();
    }
    if low.contains("youtube") && !low.contains("music") {return "YouTube".into()}
    if low.contains("cinhimbnkkaeohfgghhklpknlkffjgod") || low.contains("youtube") || low.contains("ytm") {
        return "YouTube Music".into();
    }
    let tiktok = tiktok_metadata(title, artist, album);
    let youtube=title.trim().to_lowercase().ends_with(" - youtube") || album.eq_ignore_ascii_case("YouTube") || crate::video_link::youtube(album).is_some();
    if low.contains("_crx_") {
        if tiktok || window_titles().iter().any(|w| tiktok_window(w, title, "")) {
            return "TikTok".into();
        }
        if youtube || window_titles().iter().any(|w|crate::video_link::youtube_page(w,title,"")){return "YouTube".into()}
        return "Web app".into();
    }
    if is_browser(id) {
        let browser = [("msedge", "Edge"), ("microsoftedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("308046b0af4a39cb", "Firefox"), ("opera", "Opera"), ("brave", "Brave"), ("vivaldi", "Vivaldi"), ("coccoc", "Cốc Cốc")]
            .iter()
            .find(|(k, _)| low.contains(k))
            .map_or("Web", |(_, n)| n);
        let windows = window_titles();
        if tiktok || windows.iter().any(|w| tiktok_window(w, title, browser)) {
            return format!("TikTok · {browser}");
        }
        if youtube || windows.iter().any(|w|crate::video_link::youtube_page(w,title,browser)){
            return format!("YouTube · {browser}");
        }
        if let Some(site) = windows.iter().find_map(|w| crate::video_link::reels_page(w, title, browser)) {
            return format!("{site} · {browser}");
        }
        // SoundCloud's tab shows the playing track ("▶ Song by Artist | … SoundCloud")
        if title.chars().count() >= 2 && windows.iter().any(|w| { let w = w.to_lowercase(); w.contains("soundcloud") && w.contains(&title.to_lowercase()) }) {
            return format!("SoundCloud · {browser}");
        }
        // only a tab that plays music (it tells the album) can be one of them
        // Spotify's tab reads "Song • Artist", YouTube Music's ends in "YouTube Music"
        let spotify = format!("{title} \u{2022} {artist}");
        let mut web = None;
        for t in windows.iter().filter(|_| !album.is_empty()) {
            if t.contains("YouTube Music") && t.contains(title) {
                web = Some("YouTube Music");
            } else if !title.is_empty() && t.starts_with(&spotify) {
                web = Some("Spotify");
            }
            if web.is_some() {
                break;
            }
        }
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
pub(crate) fn window_titles() -> Vec<String> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let out = unsafe { &mut *(l.0 as *mut Vec<String>) };
        if unsafe { IsWindowVisible(h) }.as_bool() {
            let mut buf = [0u16; 1024];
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

/// The island shows a Facebook reel read from its page (no Windows player): its commands go there.
static PAGE_REEL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Pause everything Windows says is playing, whether or not the island follows it.
fn pause_all(m: &Manager) {
    for s in m.GetSessions().into_iter().flatten() {
        if s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).is_ok_and(|st| st == Status::Playing) {
            let _ = s.TryPauseAsync().and_then(|op| op.join());
        }
    }
}

fn dispatch(manager:Option<&Manager>,cmd:MediaCmd){
    if cmd == MediaCmd::Pause {
        if let Some(m) = manager { pause_all(m); }
        // (the flag is only up while the reel plays)
        if PAGE_REEL.load(std::sync::atomic::Ordering::Relaxed) { facebook_toggle(); }
        return;
    }
    if PAGE_REEL.load(std::sync::atomic::Ordering::Relaxed) {
        if cmd == MediaCmd::Toggle {
            facebook_toggle();
        }
        return;
    }
    if cmd!=MediaCmd::Shuffle {
        if let Some(m)=manager{let _=send_cmd(m,cmd);}
        return;
    }
    use std::sync::atomic::{AtomicBool,Ordering};
    static BUSY:AtomicBool=AtomicBool::new(false);
    let Some(s)=manager.and_then(|m|session(m).ok())else{shuffle::feedback(shuffle::Notice::Unavailable);return;};
    if BUSY.swap(true,Ordering::AcqRel){return;}
    shuffle::feedback(shuffle::Notice::Pending);
    std::thread::spawn(move||{
        shuffle::feedback(shuffle::request(&s));
        BUSY.store(false,Ordering::Release);
    });
}
fn send_cmd(m: &Manager, cmd: MediaCmd) -> windows::core::Result<()> {
    use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
    if cmd == MediaCmd::Switch {
        switch_player(m);
        return Ok(());
    }
    let s = session(m)?;
    if matches!(cmd, MediaCmd::Next | MediaCmd::Prev) {
        crate::music_motion::skipped(cmd==MediaCmd::Prev);
        // TikTok on the web has no next for Windows: its page's own arrow does it
        let tiktok = is_browser(&app_id(&s)) && s.TryGetMediaPropertiesAsync()?.join()?.Title().is_ok_and(|t| tiktok_metadata(&t.to_string_lossy(), "", ""));
        if tiktok && tiktok_skip(cmd == MediaCmd::Prev) {
            return Ok(());
        }
    }
    let ok = match cmd {
        MediaCmd::Toggle => s.TryTogglePlayPauseAsync()?.join()?,
        MediaCmd::Next => s.TrySkipNextAsync()?.join()?,
        MediaCmd::Prev => s.TrySkipPreviousAsync()?.join()?,
        MediaCmd::Seek(secs) => {
            let start = s.GetTimelineProperties()?.StartTime()?.duration;
            {
                let ok = s.TryChangePlaybackPositionAsync(start + (secs.max(0.0) * 10_000_000.0) as i64)?.join()?;
                if let Some(c) = CLOCK.lock().unwrap().as_mut().filter(|_| ok) {
                    (c.pos, c.at) = (secs.max(0.0), std::time::Instant::now());
                }
                ok
            }
        }
        MediaCmd::Shuffle | MediaCmd::Pause => unreachable!("handled by dispatch"),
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

// A media session often updates before the browser caption. Retry unresolved
// sources, but keep an identified player when the user switches to another tab.
fn retry_source(source: &str, elapsed: Duration) -> bool {
    elapsed >= Duration::from_secs(2) && matches!(source,
        "Chrome" | "Edge" | "Firefox" | "Brave" | "Opera" | "Vivaldi" | "Cốc Cốc" | "Web" | "Web app")
}

fn media(m: &Manager,watcher:&mut shuffle::Watch) -> windows::core::Result<Option<Media>> {
    use std::time::Instant;
    static SOURCE: Mutex<Option<(String, String, Instant)>> = Mutex::new(None);
    let Ok(s) = session(m) else {
        return Ok(None);
    };
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let id = app_id(&s);
    let mut title = props.Title()?.to_string_lossy();
    let artist = props.Artist()?.to_string_lossy();
    let album = props.AlbumTitle().unwrap_or_default().to_string_lossy();
    if title.trim().is_empty() && (id.to_ascii_lowercase().contains("tiktok") || tiktok_metadata("", &artist, &album)) {
        title = "TikTok".into();
    }
    if title.trim().is_empty() {
        return Ok(None);
    }
    let info = s.GetPlaybackInfo()?;
    let playing = info.PlaybackStatus()? == Status::Playing;
    let (told, raw, duration) = timeline(&s, playing).unwrap_or((0.0, (0, 0), 0.0));
    let position = steady(&mut CLOCK.lock().unwrap(), &format!("{id}|{title}|{artist}"), raw, told, playing, Instant::now());
    let source = {
        let mut c = SOURCE.lock().unwrap();
        let key = format!("{id}|{title}|{artist}|{album}");
        if c.as_ref().is_none_or(|(old, name, at)| old != &key || retry_source(name, at.elapsed())) {
            *c = Some((key, source_name(&id, &title, &artist, &album), Instant::now()));
        }
        c.as_ref().unwrap().1.clone()
    };
    if (source.starts_with("TikTok") || source=="YouTube" || source.starts_with("YouTube · ") || source.starts_with("Facebook · ") || source.starts_with("Instagram · ")) && MUSIC_ONLY.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(None);
    }
    // TikTok in a browser: the page's title stands for every video; the page tells which one
    let mut artist = artist;
    let mut page_link = None;
    let mut avatar = None;
    if source.starts_with("TikTok · ") && tiktok_metadata(&title, "", "") {
        if let Some((caption, account, link)) = tiktok_video(playing) {
            avatar = Some(avatar_url(&account));
            (title, artist, page_link) = (caption, account, link);
        }
    }
    if source.starts_with("Facebook · ") {
        if let Some(r) = facebook_reel(playing) {
            (title, artist, page_link) = (r.caption, r.account, r.link);
        }
    }
    let ctl = info.Controls()?;
    let shuffle = watcher.read(&id,&title).or_else(||info.IsShuffleActive().and_then(|v|v.Value()).ok());
    // (ytm-rs tells Windows where the song is once, but tells its remotes every second)
    let position = watcher.position(&title, playing).inspect(|p| {
        // (the count goes on from there should that line drop)
        if let Some(c) = CLOCK.lock().unwrap().as_mut() { c.pos = *p; }
    }).unwrap_or(position);
    let repeat = if ctl.IsRepeatEnabled().unwrap_or(false) {
        Some(info.AutoRepeatMode().and_then(|v| v.Value()).map_or(0, |r| r.0.clamp(0, 2) as u8))
    } else {
        None
    };
    let players = m.GetSessions().map_or(1, |v| v.into_iter().filter(allowed).count()).min(9) as u8;
    let video_url=if source.starts_with("TikTok") {
        page_link.or_else(|| [&album,&title,&artist].into_iter().find_map(|s|crate::video_link::canonical(s)))
    } else if source=="YouTube" || source.starts_with("YouTube · "){
        [&album,&title,&artist].into_iter().find_map(|s|crate::video_link::youtube(s)).or_else(|| page_link_of(&title, &source))
    } else if source.starts_with("Facebook · ") {
        page_link
    } else if source.starts_with("YouTube Music · ") || source.starts_with("Instagram · ") {
        page_link_of(&title, &source)
    } else {None};
    Ok(Some(Media {
        video_url,
        avatar,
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

/// Where the song is, by mig's own count while the player says nothing new.
struct Clock {
    song: String,
    raw: (i64, i64),
    pos: f64,
    at: std::time::Instant,
    playing: bool,
}
static CLOCK: Mutex<Option<Clock>> = Mutex::new(None);

/// The position to believe. Some players tell it once per song and stay silent through a pause: what
/// Windows works out from that (`told`) then counts the pause too. Until the player's own words
/// (`raw`) change, only the time it played counts.
fn steady(clock: &mut Option<Clock>, song: &str, raw: (i64, i64), told: f64, playing: bool, now: std::time::Instant) -> f64 {
    let pos = match clock {
        Some(c) if c.song == song && c.raw == raw => c.pos + if c.playing { (now - c.at).as_secs_f64() } else { 0.0 },
        _ => told,
    };
    *clock = Some(Clock { song: song.into(), raw, pos, at: now, playing });
    pos
}

/// (position now, the player's own words: position and when it said so, length), in seconds. Players update the timeline only now and then,
/// so extrapolate from its LastUpdatedTime while playing.
fn timeline(s: &windows::Media::Control::GlobalSystemMediaTransportControlsSession, playing: bool) -> windows::core::Result<(f64, (i64, i64), f64)> {
    let t = s.GetTimelineProperties()?;
    let secs = |ticks: i64| ticks as f64 / 10_000_000.0;
    let start = secs(t.StartTime()?.duration);
    let end = secs(t.EndTime()?.duration);
    let raw = (t.Position()?.duration, t.LastUpdatedTime()?.universal_time);
    let mut pos = secs(raw.0) - start;
    if playing {
        let updated = raw.1;
        let now = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        let now = ((now.dwHighDateTime as i64) << 32) | now.dwLowDateTime as i64;
        let since = secs(now - updated);
        if (0.0..6.0 * 3600.0).contains(&since) {
            pos += since;
        }
    }
    Ok((pos, raw, (end - start).max(0.0)))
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

/// Settings → General → "Battery saver": 0 by itself (on battery), 1 always, 2 never.
pub const SAVER: &str = "PowerSaver";

/// Running on battery, or Battery saver is on: animate at a lower frame rate. Fewer
/// effects and readings too, unless the user chose otherwise. Checked at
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
    let v = match crate::reg::get_dword(crate::reg::SETTINGS, SAVER) {
        Some(1) => true,
        Some(2) => false,
        // ACLineStatus 0 = on battery; SystemStatusFlag 1 = Battery saver on
        _ => unsafe { GetSystemPowerStatus(&mut st) }.is_ok() && (st.ACLineStatus == 0 || st.SystemStatusFlag == 1),
    };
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

/// The current track's album art and the one before it.
#[derive(Default)]
struct CoverCache {
    key: String,
    cover: Option<Arc<Vec<u8>>>,
    tries: u8,
    // the last track's art: a player that sets the new title first still shows it for a moment
    prev: Option<Arc<Vec<u8>>>,
}

/// Album art of the current track (title + artist). Players often set the art a moment after
/// the title, and until then still give the last track's: that one is not taken, and the art is
/// read again every ~2 s for the first ~12 s of a track, so a late change still shows.
fn cover_for(m: &Manager, key: &str, cache: &mut CoverCache) -> Option<Arc<Vec<u8>>> {
    if cache.key != key {
        let prev = cache.cover.take().or(cache.prev.take());
        *cache = CoverCache { key: key.to_string(), prev, ..Default::default() };
    }
    if cache.tries < 24 {
        // Catch late art at the next poll while switching, then back off.
        if (cache.cover.is_none() && cache.tries < 4) || cache.tries % 4 == 0 {
            if let Some(px) = read_cover(m, COVER_PX).ok().flatten() {
                // the last track's art still there: wait (taken anyway after ~6 s: two tracks
                // of one album share their art)
                let stale = cache.prev.as_deref().is_some_and(|p| *p == px) && cache.tries < 12;
                if !stale && cache.cover.as_deref() != Some(&px) {
                    cache.cover = Some(Arc::new(px));
                }
            }
        }
        cache.tries += 1;
    }
    cache.cover.clone()
}

/// The playing song's cover, `side` px square (asked by the full-screen lyrics, on a thread of its own).
pub fn big_cover(side: u32) -> Option<Vec<u8>> {
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
    }
    read_cover(&Manager::RequestAsync().ok()?.join().ok()?, side).ok().flatten()
}

fn read_cover(m: &Manager, side_px: u32) -> windows::core::Result<Option<Vec<u8>>> {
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
    let k = side_px as f64 / side as f64;
    let t = BitmapTransform::new()?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetScaledWidth((w as f64 * k).round() as u32)?;
    t.SetScaledHeight((h as f64 * k).round() as u32)?;
    let (sw, sh) = ((w as f64 * k).round() as u32, (h as f64 * k).round() as u32);
    t.SetBounds(windows::Graphics::Imaging::BitmapBounds {
        X: (sw - side_px.min(sw)) / 2,
        Y: (sh - side_px.min(sh)) / 2,
        Width: side_px.min(sw),
        Height: side_px.min(sh),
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
    Ok((px.len() == (side_px * side_px * 4) as usize).then_some(px))
}

#[cfg(test)]
mod music_app_tests {
    #[test]
    #[ignore = "requires a local Windows media session"]
    fn check_media_kind_only() {
        use super::*;
        let manager = Manager::RequestAsync().and_then(|op| op.join()).expect("media service unavailable");
        for s in players(&manager){
            let id=app_id(&s).to_ascii_lowercase();
            println!("ytm_id={} spotify={} shuffle_supported={}",shuffle::is_ytm(&id),id.contains("spotify"),s.GetPlaybackInfo().and_then(|p|p.Controls()).and_then(|c|c.IsShuffleEnabled()).unwrap_or(false));
        }
        let Some(m) = media(&manager,&mut shuffle::Watch::default()).unwrap() else { println!("no media"); return };
        println!("playing={} youtube={} generic={} title={}", m.playing, m.source.split(" · ").next()==Some("YouTube"),
            retry_source(&m.source,Duration::from_secs(2)), !m.title.is_empty());
    }

    #[test]
    fn delayed_browser_caption_is_rechecked() {
        use super::*;
        assert!(!retry_source("Edge", Duration::from_millis(500)));
        assert!(retry_source("Edge", Duration::from_secs(2)));
        assert!(retry_source("Chrome", Duration::from_secs(5)));
        assert!(!retry_source("YouTube · Edge", Duration::from_secs(60)));
        assert!(!retry_source("YouTube Music", Duration::from_secs(60)));
    }

    #[test]
    fn tiktok_matches_the_playing_video_only() {
        use super::*;
        assert!(!is_music_app("Bytedance.TikTok_123!App"));
        assert_eq!(source_name("TikTok.exe", "Clip", "", ""), "TikTok");
        assert!(tiktok_metadata("Mèo con | TikTok", "", ""));
        assert!(tiktok_metadata("Clip", "TikTok", ""));
        assert!(!tiktok_metadata("Top TikTok songs", "Artist", "Album"));
        let w = "Mèo con | TikTok - Google Chrome";
        assert!(tiktok_window(w, "Mèo con", "Chrome"));
        assert!(!tiktok_window(w, "Mèo con", "Edge"));
        assert!(!tiktok_window(w, "Một bài hát", "Chrome"));
        assert!(!tiktok_window("TikTok review - YouTube - Google Chrome", "TikTok review", "Chrome"));
    }

    #[test]
    fn browsers_are_not_music_apps() {
        assert!(!super::is_music_app("MSEdge"));
        assert!(!super::is_music_app("Microsoft.MicrosoftEdge.Stable_8wekyb3d8bbwe!App"));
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


/// TikTok on the web tells Windows only the page's title ("… | TikTok"), not the video. The page
/// itself names it: the video is the big picture in the middle (its name is the caption) and the
/// small picture inside it is the account. Read through UI Automation from the browser window
/// whose shown tab is TikTok, at most once a second: (caption, account, the video's link when the
/// address bar shows it: a video opened on its own, not the feed).
/// A YouTube (Music) tab's own link, read from its window's address bar: once per title, and
/// again every 2 s while not found (the page may still be loading).
fn page_link_of(title: &str, source: &str) -> Option<String> {
    use std::time::Instant;
    static LAST: Mutex<Option<(String, Instant, Option<String>)>> = Mutex::new(None);
    let key = format!("{source}|{title}");
    let mut last = LAST.lock().unwrap();
    if let Some((k, at, v)) = last.as_ref() {
        // a reels tab keeps its title from reel to reel: read its address again each second
        let reels = source.starts_with("Facebook") || source.starts_with("Instagram");
        if *k == key && (if reels { at.elapsed() < Duration::from_secs(1) } else { v.is_some() || at.elapsed() < Duration::from_secs(2) }) {
            return v.clone();
        }
    }
    let v = crate::video_link::current(title, source);
    *last = Some((key, Instant::now(), v.clone()));
    v
}

fn tiktok_video(playing: bool) -> Option<(String, String, Option<String>)> {
    use std::time::Instant;
    static LAST: Mutex<Option<(Instant, Option<(String, String, Option<String>)>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    // playing: every poll (a scroll to the next video shows at once); paused: now and then
    let fresh = Duration::from_millis(if playing { 400 } else { 3000 });
    if let Some((_, v)) = last.as_ref().filter(|(at, _)| at.elapsed() < fresh) {
        return v.clone();
    }
    let v = unsafe { read_tiktok_page() };
    *last = Some((Instant::now(), v.clone()));
    v
}

/// A browser window's caption when its shown tab is TikTok ("… | TikTok và 3 trang khác - Cá nhân - Microsoft Edge").
fn tiktok_caption(t: &str) -> bool {
    t.contains("| tiktok") || t.starts_with("tiktok - ")
}

/// … or Facebook ("Facebook", "(3) Facebook", "Reels | Facebook").
fn facebook_caption(t: &str) -> bool {
    t.split(" - ").next().is_some_and(|tab| tab.contains("facebook"))
}

/// The browser window whose shown tab `is` (told by its lowercased caption), as UI Automation
/// sees it: `f` gets the automation and the window's element (None: no such window).
unsafe fn browser_page<T>(is: fn(&str) -> bool, f: impl FnOnce(&windows::Win32::UI::Accessibility::IUIAutomation, &windows::Win32::UI::Accessibility::IUIAutomationElement) -> Option<T>) -> Option<T> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx};
    use windows::Win32::UI::Accessibility::*;
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowTextW, IsWindowVisible};
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        let want = unsafe { &mut *(l.0 as *mut (fn(&str) -> bool, HWND)) };
        let mut buf = [0u16; 1024];
        let n = unsafe { GetWindowTextW(h, &mut buf) } as usize;
        let t = String::from_utf16_lossy(&buf[..n]).to_lowercase();
        if unsafe { IsWindowVisible(h) }.as_bool() && (want.0)(&t) {
            want.1 = h;
            return false.into();
        }
        true.into()
    }
    thread_local!(static UA: Option<IUIAutomation> = unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()
    });
    unsafe {
        let mut want = (is, HWND::default());
        let _ = EnumWindows(Some(each), LPARAM(&mut want as *mut _ as isize));
        let h = want.1;
        if h.is_invalid() {
            return None;
        }
        UA.with(|ua| {
            let ua = ua.as_ref()?;
            f(ua, &ua.ElementFromHandle(h).ok()?)
        })
    }
}

/// TikTok's own "next / previous video" button on its page, pressed (TikTok tells Windows no
/// next or previous): true when there was one.
fn tiktok_skip(back: bool) -> bool {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;
    unsafe {
        browser_page(tiktok_caption, |ua, page| {
            let buttons = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
            let found = page.FindAll(TreeScope_Descendants, &buttons).ok()?;
            let el = (0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()).find(|el| {
                !el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) && skip_button(&String::from_utf16_lossy(&el.CurrentName().unwrap_or_default()), back)
            })?;
            el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok()
        })
        .is_some()
    }
}

/// A button's name that moves to the next (or, `back`, the previous) video, in English or Vietnamese.
fn skip_button(name: &str, back: bool) -> bool {
    let n = name.to_lowercase();
    let words: &[&str] = if back { &["previous video", "video trước"] } else { &["next video", "video tiếp theo", "video kế tiếp"] };
    words.iter().any(|w| n.contains(w))
}

unsafe fn read_tiktok_page() -> Option<(String, String, Option<String>)> {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;
    unsafe {
        browser_page(tiktok_caption, |ua, page| {
            let images = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ImageControlTypeId.0)).ok()?;
            let found = page.FindAll(TreeScope_Descendants, &images).ok()?;
            let mut shown = Vec::new();
            for i in 0..found.Length().ok()?.min(300) {
                let Ok(el) = found.GetElement(i) else { continue };
                if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let name = el.CurrentName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default();
                let r = el.CurrentBoundingRectangle().unwrap_or_default();
                if !name.trim().is_empty() {
                    shown.push((name.trim().to_string(), r));
                }
            }
            let (caption, account) = pick_tiktok(&shown)?;
            // the address bar (an edit box whose value is the page's address): that video's own link
            let edits = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0)).ok()?;
            let found = page.FindAll(TreeScope_Descendants, &edits).ok()?;
            let video = (0..found.Length().ok()?.min(20)).find_map(|i| {
                let v = found.GetElement(i).ok()?.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok()?.CurrentValue().ok()?;
                crate::video_link::canonical(&String::from_utf16_lossy(&v)).filter(|u| u.contains(&format!("/@{account}/")))
            });
            Some((caption, account, video))
        })
    }
}

/// From the page's pictures (name, box): the biggest is the video, its name the caption; a
/// small one inside it the account ("Avatar for x" names it too).
fn pick_tiktok(shown: &[(String, windows::Win32::Foundation::RECT)]) -> Option<(String, String)> {
    let size = |r: &windows::Win32::Foundation::RECT| ((r.right - r.left).max(0), (r.bottom - r.top).max(0));
    let (caption, v) = shown.iter().filter(|(_, r)| size(r).0 >= 200 && size(r).1 >= 200).max_by_key(|(_, r)| size(r).0 * size(r).1)?;
    let account = shown
        .iter()
        .filter(|(_, r)| size(r).0 <= 64 && r.left >= v.left && r.right <= v.right && r.top >= v.top && r.bottom <= v.bottom)
        .map(|(n, _)| n.strip_prefix("Avatar for ").unwrap_or(n).to_string())
        .next()
        .unwrap_or_else(|| "TikTok".into());
    Some((caption.clone(), account))
}

/// A Facebook reel on the page shown in a browser.
#[derive(Clone)]
struct Reel {
    caption: String,
    account: String,
    link: Option<String>,
    /// the video's position and length (s), from its seek bar
    clock: Option<(f64, f64)>,
    playing: bool,
    browser: String,
}

impl Reel {
    fn media(self) -> Media {
        let (position, duration) = self.clock.unwrap_or((0.0, 0.0));
        Media {
            video_url: self.link,
            avatar: None,
            title: self.caption,
            artist: self.account,
            playing: self.playing,
            position,
            duration,
            sampled: std::time::Instant::now(),
            cover: None,
            source: format!("Facebook · {}", self.browser),
            players: 1,
            shuffle: None,
            repeat: None,
        }
    }
}

/// Read at most every 0.4 s while playing (else 1.5 s). (No picture: Facebook gives none
/// without signing in.) Playing: its pause button shows, or else its seek bar moved.
fn facebook_reel(playing: bool) -> Option<Reel> {
    use std::time::Instant;
    static LAST: Mutex<Option<(Instant, Option<Reel>)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap();
    let was = last.as_ref().and_then(|(_, v)| v.clone());
    let fresh = Duration::from_millis(if playing || was.as_ref().is_some_and(|r| r.playing) { 400 } else { 1500 });
    if let Some((_, v)) = last.as_ref().filter(|(at, _)| at.elapsed() < fresh) {
        return v.clone();
    }
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;
    let v = unsafe {
        browser_page(facebook_caption, |ua, page| {
            let kind = |t: UIA_CONTROLTYPE_ID| ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(t.0)).ok();
            let or = |a: IUIAutomationCondition, b: IUIAutomationCondition| ua.CreateOrCondition(&a, &b).ok();
            let cond = or(kind(UIA_HyperlinkControlTypeId)?, or(kind(UIA_TextControlTypeId)?, or(kind(UIA_EditControlTypeId)?, or(kind(UIA_SliderControlTypeId)?, kind(UIA_ButtonControlTypeId)?)?)?)?)?;
            let found = page.FindAll(TreeScope_Descendants, &cond).ok()?;
            let mut shown = Vec::new();
            for i in 0..found.Length().ok()?.min(800) {
                let Ok(el) = found.GetElement(i) else { continue };
                if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
                    continue;
                }
                let t = el.CurrentControlType().unwrap_or_default();
                let name = el.CurrentName().map(|s| String::from_utf16_lossy(&s)).unwrap_or_default();
                let value = if t == UIA_TextControlTypeId || t == UIA_ButtonControlTypeId { String::new() } else {
                    el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).ok().and_then(|p| p.CurrentValue().ok()).map(|s| String::from_utf16_lossy(&s)).unwrap_or_default()
                };
                shown.push((t.0, name, el.CurrentBoundingRectangle().unwrap_or_default(), value));
            }
            let (caption, account, link) = pick_reel(&shown)?;
            let clock = shown.iter().filter(|(t, ..)| *t == UIA_SliderControlTypeId.0).find_map(|(.., v)| reel_clock(v));
            let button = shown.iter().filter(|(t, ..)| *t == UIA_ButtonControlTypeId.0).find_map(|(_, n, ..)| play_button(n));
            let window = String::from_utf16_lossy(&page.CurrentName().unwrap_or_default());
            Some(Reel { caption, account, link, clock, playing: button.unwrap_or(false), browser: browser_of(&window) })
        })
    };
    let v = v.map(|mut r| {
        // no pause button to tell: playing when the seek bar moved since the last read of this reel
        if !r.playing {
            let before = was.filter(|w| w.link == r.link).and_then(|w| w.clock);
            r.playing = matches!((before, r.clock), (Some((a, _)), Some((b, _))) if b > a);
        }
        r
    });
    *last = Some((Instant::now(), v.clone()));
    v
}

/// A video player's play/pause button: Some(true) when it offers to pause (so it plays).
fn play_button(name: &str) -> Option<bool> {
    match name.trim().to_lowercase().as_str() {
        "pause" | "tạm dừng" => Some(true),
        "play" | "phát" => Some(false),
        _ => None,
    }
}

/// Press the reel's own play/pause button on its page.
fn facebook_toggle() {
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::*;
    unsafe {
        browser_page(facebook_caption, |ua, page| {
            let buttons = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
            let found = page.FindAll(TreeScope_Descendants, &buttons).ok()?;
            let el = (0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()).find(|el| {
                !el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) && play_button(&String::from_utf16_lossy(&el.CurrentName().unwrap_or_default())).is_some()
            })?;
            el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok()
        });
    }
}

/// A seek bar's value ("0:03 trên 1:45:21", "0:03 of 1:45", "0:03 / 1:45"): (position, length) in seconds.
fn reel_clock(v: &str) -> Option<(f64, f64)> {
    let secs = |t: &str| t.split(':').try_fold(0.0, |s, p| p.parse::<u32>().ok().map(|n| s * 60.0 + n as f64)).filter(|_| t.contains(':'));
    let times: Vec<f64> = v.split_whitespace().filter_map(secs).collect();
    match times[..] {
        [p, d] if d > 0.0 => Some((p.min(d), d)),
        _ => None,
    }
}

/// The browser, from its window's caption ("… - Cá nhân - Microsoft Edge").
fn browser_of(caption: &str) -> String {
    let c = caption.to_lowercase();
    let tail = c.rsplit(" - ").next().unwrap_or("");
    [("edge", "Edge"), ("chrome", "Chrome"), ("cốc cốc", "Cốc Cốc"), ("firefox", "Firefox"), ("opera", "Opera"), ("brave", "Brave"), ("vivaldi", "Vivaldi")]
        .iter()
        .find(|(k, _)| tail.contains(k))
        .map_or("Web", |(_, n)| n)
        .to_string()
}

/// From a Facebook page's links, texts and address bar (type, name, box, value): the reel's
/// author is the link to their reels tab, its caption the text just under it.
fn pick_reel(shown: &[(i32, String, windows::Win32::Foundation::RECT, String)]) -> Option<(String, String, Option<String>)> {
    use windows::Win32::UI::Accessibility::{UIA_EditControlTypeId, UIA_HyperlinkControlTypeId, UIA_TextControlTypeId};
    let (_, account, at, href) = shown.iter().find(|(t, n, _, v)| *t == UIA_HyperlinkControlTypeId.0 && !n.trim().is_empty() && v.contains("sk=reels_tab"))?;
    facebook_profile(href)?;
    let caption = shown
        .iter()
        .filter(|(t, n, r, _)| *t == UIA_TextControlTypeId.0 && r.top > at.top && r.top <= at.bottom + 80 && n.trim().chars().count() >= 2 && n.trim() != account.trim())
        .map(|(_, n, _, _)| n.trim().to_string())
        .next()
        .unwrap_or_else(|| "Reels".into());
    let link = shown.iter().filter(|(t, ..)| *t == UIA_EditControlTypeId.0).find_map(|(.., v)| crate::video_link::reel(v));
    Some((caption, account.trim().to_string(), link))
}

/// The profile a facebook.com link points to: its number (profile.php?id=) or its name.
fn facebook_profile(href: &str) -> Option<String> {
    let url = href.trim().strip_prefix("https://").unwrap_or(href.trim());
    let path = ["www.facebook.com/", "facebook.com/", "web.facebook.com/", "m.facebook.com/"].iter().find_map(|h| url.strip_prefix(h))?;
    let who = if let Some(q) = path.strip_prefix("profile.php?") {
        q.split('&').find_map(|kv| kv.strip_prefix("id="))?
    } else {
        path.split(['/', '?', '#']).next()?
    };
    let ok = (2..=64).contains(&who.len()) && who.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.') && !matches!(who, "reel" | "watch" | "profile.php");
    ok.then(|| who.to_string())
}

#[cfg(test)]
mod tiktok_page_tests {
    #[test]
    fn reads_a_facebook_reel() {
        use windows::Win32::UI::Accessibility::{UIA_EditControlTypeId as E, UIA_HyperlinkControlTypeId as L, UIA_TextControlTypeId as T};
        let s = |t: i32, n: &str, y: i32, v: &str| (t, n.to_string(), r(300, y, 100, 20), v.to_string());
        let shown = [
            s(E.0, "Thanh địa chỉ và tìm kiếm", 48, "https://www.facebook.com/reel/1140989558585661"),
            s(L.0, "Trang chủ", 114, "https://www.facebook.com/"),
            s(T.0, "Hà Nhân Vietsub", 938, ""),
            s(L.0, "Hà Nhân Vietsub", 937, "https://www.facebook.com/profile.php?id=100069466502472&sk=reels_tab&__cft__[0]=x"),
            s(T.0, " ", 937, ""),
            s(T.0, "Xem Full tại YT - Hà Nhân", 974, ""),
        ];
        assert_eq!(super::pick_reel(&shown), Some((
            "Xem Full tại YT - Hà Nhân".into(),
            "Hà Nhân Vietsub".into(),
            Some("https://www.facebook.com/reel/1140989558585661".into()),
        )));
        assert_eq!(super::facebook_profile("https://www.facebook.com/some.page?sk=reels_tab").as_deref(), Some("some.page"));
        assert!(super::facebook_caption("(3) facebook - cá nhân - microsoft edge") && !super::facebook_caption("song - youtube - facebook fans"));
        assert!(super::ignored_player("Riot Client.exe") && super::ignored_player("RiotClientServices.exe") && super::ignored_player("LeagueClientUx.exe"));
        assert!(!super::ignored_player("Spotify.exe") && !super::ignored_player("MSEdge"));
        assert_eq!(super::reel_clock("0:03 trên 1:45:21"), Some((3.0, 6321.0)));
        assert_eq!(super::reel_clock("1:02 of 2:00"), Some((62.0, 120.0)));
        assert_eq!(super::reel_clock("Change Position"), None);
        assert_eq!(super::browser_of("Facebook - Cá nhân - Microsoft Edge"), "Edge");
        assert_eq!(super::browser_of("Reels | Facebook - Cốc Cốc"), "Cốc Cốc");
        assert_eq!((super::play_button("Tạm dừng"), super::play_button("Play"), super::play_button("Thích")), (Some(true), Some(false), None));
    }
    use windows::Win32::Foundation::RECT;
    fn r(x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT { left: x, top: y, right: x + w, bottom: y + h }
    }
    #[test]
    fn knows_the_skip_buttons() {
        assert!(super::skip_button("Go to next video", false) && super::skip_button("Chuyển đến video tiếp theo", false));
        assert!(super::skip_button("Go to previous video", true) && !super::skip_button("Go to previous video", false));
        assert!(!super::skip_button("Like video", false));
    }

    #[test]
    fn picks_the_video_and_its_account() {
        // as Edge shows a TikTok video (the left bar's avatars are outside the video)
        let shown = [
            ("Avatar for mtrang1003".to_string(), r(24, 322, 32, 32)),
            ("Bomman ứng xử nơi công cộng".to_string(), r(260, 130, 1240, 882)),
            ("recap.qu.kh".to_string(), r(280, 876, 24, 24)),
            ("Avatar for magazellee".to_string(), r(26, 732, 36, 37)),
        ];
        assert_eq!(super::pick_tiktok(&shown), Some(("Bomman ứng xử nơi công cộng".into(), "recap.qu.kh".into())));
        let feed = [("Video".to_string(), r(400, 120, 540, 900)), ("Avatar for abc".to_string(), r(420, 900, 32, 32))];
        assert_eq!(super::pick_tiktok(&feed), Some(("Video".into(), "abc".into())));
        assert_eq!(super::pick_tiktok(&[("x".to_string(), r(0, 0, 40, 40))]), None);
    }

    /// live: a TikTok video playing in a browser. cargo test --release -- --ignored reads_live_tiktok --nocapture
    #[test]
    #[ignore]
    fn reads_live_tiktok() {
        let t = std::time::Instant::now();
        println!("{:?} in {:?}", super::tiktok_video(true), t.elapsed());
    }
}

/// An account's picture (its link) as a cover (COVER_PX square, premultiplied RGBA), fetched once
/// on a thread of its own.
/// None until it has come, or when there is none.
fn avatar_pixels(url: &str) -> Option<Arc<Vec<u8>>> {
    use std::collections::HashMap;
    static GOT: Mutex<Option<HashMap<String, Option<Arc<Vec<u8>>>>>> = Mutex::new(None);
    let mut got = GOT.lock().unwrap();
    let map = got.get_or_insert_with(HashMap::new);
    if let Some(v) = map.get(url) {
        return v.clone();
    }
    if map.len() > 64 {
        map.clear();
    }
    map.insert(url.to_string(), None);
    let url = url.to_string();
    std::thread::spawn(move || {
        // TikTok's own link first: the avatar service allows only a few pictures a day
        let from = url.strip_prefix("https://unavatar.io/tiktok/").and_then(tiktok_avatar).unwrap_or_else(|| url.clone());
        let px = crate::net::get_bytes(&from, 4 << 20)
            .and_then(|b| crate::convert::bytes_rgba(&b).ok())
            .map(|(w, h, rgba)| Arc::new(square_cover(w, h, &rgba)));
        if let Some(map) = GOT.lock().unwrap().as_mut() {
            map.insert(url, px);
        }
    });
    None
}

/// Where a TikTok account's picture is (Discord shows it from there too).
pub fn avatar_url(account: &str) -> String {
    format!("https://unavatar.io/tiktok/{}", crate::net::enc(account))
}

/// A TikTok account's picture on TikTok's own image servers (Discord loads it from there).
/// Each source in turn, the next when one fails:
/// 1. the avatar service asked from this computer for the original link (large; a few a day),
/// 2. TikTok's public profile embed (100 x 100, no daily limit).
/// None leaves the avatar service's own link. Blocking; kept 6 hours per account (the
/// links expire after a few days).
pub fn tiktok_avatar(account: &str) -> Option<String> {
    use std::time::Instant;
    static GOT: Mutex<Vec<(String, Instant, Option<String>)>> = Mutex::new(Vec::new());
    let mut got = GOT.lock().unwrap();
    got.retain(|(_, at, _)| at.elapsed() < Duration::from_secs(6 * 3600));
    if let Some((_, _, v)) = got.iter().find(|(a, ..)| a == account) {
        return v.clone();
    }
    drop(got);
    let page = |url: String| crate::net::get(&url).filter(|(status, _)| *status == 200).map(|(_, body)| body);
    let found = page(format!("{}?json", avatar_url(account)))
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .and_then(|v| v["url"].as_str().and_then(short_cdn))
        .or_else(|| page(format!("https://www.tiktok.com/embed/@{}", crate::net::enc(account))).and_then(|p| embed_avatar(&p)));
    let mut got = GOT.lock().unwrap();
    if got.len() > 50 {
        got.remove(0);
    }
    got.push((account.to_string(), Instant::now(), found.clone()));
    found
}

/// The picture link in a profile embed page.
fn embed_avatar(page: &str) -> Option<String> {
    let at = page.find("\"avatarThumbUrl\":\"")? + 18;
    let raw = &page[at..at + page[at..].find('"')?];
    short_cdn(&raw.replace("\\u0026", "&").replace("\\u002F", "/").replace("\\/", "/"))
}

/// A link on TikTok's image servers cut to what it needs (its expiry and signature): in full
/// it is too long for Discord (256 characters at most).
fn short_cdn(url: &str) -> Option<String> {
    let (base, query) = url.split_once('?')?;
    let keep: Vec<&str> = query.split('&').filter(|p| p.starts_with("x-expires=") || p.starts_with("x-signature=")).collect();
    let short = format!("{base}?{}", keep.join("&"));
    (base.starts_with("https://") && base.contains(".tiktokcdn") && keep.len() == 2 && short.len() <= 256).then_some(short)
}

/// Straight RGBA, center-cropped and scaled (box mean) to COVER_PX square, premultiplied.
fn square_cover(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let side = w.min(h).max(1);
    let (x0, y0) = ((w - side.min(w)) / 2, (h - side.min(h)) / 2);
    let n = COVER_PX as usize;
    let mut out = vec![0u8; n * n * 4];
    for ty in 0..n {
        for tx in 0..n {
            let (sx0, sx1) = (x0 + tx * side / n, x0 + ((tx + 1) * side / n).max(tx * side / n + 1));
            let (sy0, sy1) = (y0 + ty * side / n, y0 + ((ty + 1) * side / n).max(ty * side / n + 1));
            let mut acc = [0u32; 4];
            let mut cnt = 0;
            for y in sy0..sy1.min(h) {
                for x in sx0..sx1.min(w) {
                    let p = (y * w + x) * 4;
                    for c in 0..4 {
                        acc[c] += rgba[p + c] as u32;
                    }
                    cnt += 1;
                }
            }
            let cnt = cnt.max(1);
            let a = acc[3] / cnt;
            let o = (ty * n + tx) * 4;
            for c in 0..3 {
                out[o + c] = (acc[c] / cnt * a / 255) as u8;
            }
            out[o + 3] = a as u8;
        }
    }
    out
}

#[cfg(test)]
mod avatar_tests {
    #[test]
    fn square_cover_crops_and_premultiplies() {
        // 4x2: left half red (opaque), right half half-transparent white
        let mut px = Vec::new();
        for _ in 0..2 {
            px.extend([[255u8, 0, 0, 255], [255, 0, 0, 255], [255, 255, 255, 128], [255, 255, 255, 128]].concat());
        }
        let c = super::square_cover(4, 2, &px);
        let n = super::COVER_PX as usize;
        assert_eq!(c.len(), n * n * 4);
        assert_eq!(&c[..4], &[255, 0, 0, 255]); // the middle 2x2: red on the left
        let r = (n - 1) * 4;
        assert_eq!(&c[r..r + 4], &[128, 128, 128, 128]); // white at half, premultiplied
    }

    /// network: cargo test --release -- --ignored fetches_an_avatar --nocapture
    #[test]
    fn reads_the_avatar_from_a_profile_embed() {
        let page = r#"x"avatarThumbUrl":"https://p19-common-sign.tiktokcdn.com/tos-maliva-avt-0068/ba67~tplv-tiktokx-cropcenter:100:100.jpeg?dr=14579\u0026refresh_token=6cd\u0026x-expires=1797865200\u0026x-signature=b6Hs%3D\u0026t=4d5b\u0026idc=my2","x"#;
        assert_eq!(super::embed_avatar(page).as_deref(), Some("https://p19-common-sign.tiktokcdn.com/tos-maliva-avt-0068/ba67~tplv-tiktokx-cropcenter:100:100.jpeg?x-expires=1797865200&x-signature=b6Hs%3D"));
        assert_eq!(super::embed_avatar(r#""avatarThumbUrl":"https://evil.example/a.jpg?x-expires=1&x-signature=2""#), None);
        assert_eq!(super::embed_avatar("no picture"), None);
    }

    #[test]
    #[ignore]
    fn fetches_an_avatar() {
        let url = super::tiktok_avatar("tiktok").expect("link");
        println!("{} chars", url.len());
        let b = crate::net::get_bytes(&url, 4 << 20).expect("picture");
        let (w, h, _) = crate::convert::bytes_rgba(&b).expect("decodes");
        println!("{} bytes, {w}x{h}", b.len());
    }
}

/// One of Windows' own folders (Downloads, wherever the user keeps it); `make`: made if missing.
pub fn known_folder(id: &windows::core::GUID, make: bool) -> Option<String> {
    use windows::Win32::UI::Shell::{KF_FLAG_CREATE, KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(id, if make { KF_FLAG_CREATE } else { KF_FLAG_DEFAULT }, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// mig's own folder in one of them, made if missing.
pub fn own_folder(id: &windows::core::GUID) -> Option<String> {
    let dir = format!("{}\\mig", known_folder(id, true)?);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

/// A picture as Windows' drawing calls are told of it: 4 bytes a pixel, the top row first.
pub fn picture(w: i32, h: i32) -> windows::Win32::Graphics::Gdi::BITMAPINFO {
    use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER};
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    }
}

/// A bitmap to draw such a picture in, and where its pixels are.
pub unsafe fn bitmap(dc: Option<windows::Win32::Graphics::Gdi::HDC>, w: i32, h: i32) -> Option<(windows::Win32::Graphics::Gdi::HBITMAP, *mut u8)> {
    let mut bits = std::ptr::null_mut();
    let bmp = unsafe { windows::Win32::Graphics::Gdi::CreateDIBSection(dc, &picture(w, h), windows::Win32::Graphics::Gdi::DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    Some((bmp, bits as *mut u8))
}
