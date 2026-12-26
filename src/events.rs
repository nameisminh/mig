//! Events produced by background threads (audio, power, notifications) for the UI thread.
//! `emit` also posts a message to the island window so the UI wakes up immediately.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_WAKE: u32 = WM_APP + 1;

#[derive(Clone, Debug)]
pub enum Event {
    /// from the other computer's love page
    Love(crate::together::News),
    MicChanged(Option<bool>),
    Volume { level: f32, muted: bool },
    AudioDevice(String),
    Power { charging: bool, percent: u8 },
    /// `icon`: the app's logo, square premultiplied RGBA, notify::ICON_PX on each side
    Notification { app: String, title: String, body: String, icon: Option<std::sync::Arc<Vec<u8>>>, aumid: String },
    /// a phone remote connected (true) or left (false)
    Phone(bool),
    /// a file finished copying onto the shelf: draw it again
    ShelfChanged,
    /// the phone sent a file up (its saved name); it is already on the shelf
    Received(String),
    /// the phone wants to send files: ask on the island (answer with remote::answer)
    Offer { id: u32, name: String, count: usize, size: u64 },
    /// that offer was declined or timed out
    OfferClosed(u32),
    /// text or a link shared from the phone, for the clipboard
    PhoneText(String),
    /// a notification on the phone; `reply`: it can be answered (remote::reply with `id`)
    PhoneNotif { id: u32, app: String, title: String, body: String, reply: bool },
    /// the phone's play / next / prev buttons (sent to the media session)
    PhoneMedia(String),
    /// images converted (convert.rs): the new files, how many failed, the format
    Converted { done: Vec<String>, failed: usize, format: &'static str, why: Option<&'static str> },
    /// screenshot finished (saved or copied)
    Screenshot(bool),
    /// a page captured whole (its height, px); None: it could not be scrolled
    LongShot(Option<u32>),
    /// the picture of the love days: whether it is saved, whether it is copied
    LovePhoto(bool, bool),
    /// a calendar event (ical) starts within ical::AHEAD, or now; `link`: its meeting
    CalendarSoon { title: String, start: i64, link: Option<String> },
    /// an app was used as long today (s) as the limit set for it (minutes), or well past it
    AppLimit { app: String, used: u64, limit: u32 },
    /// a Bluetooth device's battery dropped below bt::LOW
    BtLow { name: String, percent: u8 },
    /// a Bluetooth audio device just connected, and its battery
    BtLevel { name: String, percent: u8 },
    /// a download or a file copy going on (progress::DOWNLOAD / COPY); pct None when the size is not known
    Progress { kind: u8, name: String, pct: Option<f32>, detail: String, done: bool, path: Option<String> },
    /// settings were saved to a file (true) or read from one and mig should start over (false); Err: why not
    SettingsFile(bool, Result<usize, String>),
    ResetConfirmed,
    /// the alarm banner across the screen was clicked: stop the alarm
    AlarmStop,
    /// background data changed: just redraw
    Redraw,
    LocalAction(&'static str,bool),
    Sharing,
    RecentResult(bool),
    /// the color picker read a pixel (None: it could not)
    ColorPicked(Option<[u8; 3]>),
    /// the screen-region picker closed: the area (x, y, w, h in the monitor's pixels), or None
    RegionPicked(crate::select::Purpose, Option<(i32, i32, i32, i32)>),
    /// the text read from a picked region (None: reading failed)
    TextFound(Option<String>),
    /// a picked region read and translated: Ok((text read, translation, from, to)); Err(what went wrong)
    Translated(Result<(String, String, String, String), &'static str>),
    /// the text of a QR code read from the screen and a small RGBA picture of the area (None: none found)
    QrFound(Option<(String, u32, u32, Vec<u8>)>),
    /// the phone started watching the screen (remote /shot)
    PhoneWatching,
    /// a copied picture made crisper (w, h, top-down BGRA), to put on the clipboard; None: unreadable
    Sharpened(Option<(u32, u32, Vec<u8>)>),
    /// text read from a picture just copied, and the picture's preview (clip::THUMB square)
    ImageText(String, (u32, u32, std::sync::Arc<Vec<u8>>)),
    /// a screen recording ended: the saved file, or None if it failed
    Recorded(Option<String>),
    /// a voice note ended: the file and its length in seconds (None: it failed)
    VoiceSaved(Option<(String, u64)>),
    /// a frame of a just-recorded video for its tray card: (path, premultiplied RGBA of CLIP_W x CLIP_H)
    ClipThumb(String, Vec<u8>),
    /// a USB drive was asked out: its name (empty: there is none), and whether it can be unplugged
    Ejected(String, bool),
    /// several USB drives are in: which one?
    UsbMany,
    /// a Recycle Bin was emptied: how many bytes went
    BinEmptied(u64),
    /// the Wi-Fi's QR code, or why not
    WifiCode(Result<crate::wifi::Net, &'static str>),
    /// the video being cut: its length in seconds (0: it can't be read)
    TrimLen(String, f32),
    /// a picture of it (RGBA): its place in the strip, or None for the big one
    TrimFrame(String, Option<usize>, Vec<u8>),
    /// the cut was saved as this file (None: it failed)
    Trimmed(Option<String>),
    /// the ping stayed at or above the warning level (ms; 0: no answer at all)
    PingHigh(u32),
    UpdateReady { path: std::path::PathBuf, locked: std::sync::Arc<std::fs::File>, auto: bool, version: String },
    /// Download progress, or None on a download or launch error.
    Updating(Option<u8>),
}

static TX: OnceLock<Sender<Event>> = OnceLock::new();
static WAKE: AtomicIsize = AtomicIsize::new(0);

pub fn init() -> Receiver<Event> {
    let (tx, rx) = channel();
    let _ = TX.set(tx);
    rx
}

pub fn set_wake_window(h: HWND) {
    WAKE.store(h.0 as isize, Ordering::Relaxed);
}

pub fn emit(e: Event) {
    if let Some(tx) = TX.get() {
        let _ = tx.send(e);
    }
    let h = WAKE.load(Ordering::Relaxed);
    if h != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_WAKE, WPARAM(0), LPARAM(0));
        }
    }
}

/// Debug: with env ISLAND_LOG=<file>, append a line to that file.
pub fn log(msg: &str) {
    if let Ok(path) = std::env::var("ISLAND_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{msg}");
        }
    }
}

/// A debug switch (env ISLAND_...) as it was when first asked for. Several are asked for on every
/// frame, and Windows takes a while to look one up.
pub fn debug(name: &str) -> Option<&'static str> {
    static ALL: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        let text = |s: std::ffi::OsString| s.to_string_lossy().into_owned();
        std::env::vars_os().map(|(k, v)| (text(k), text(v))).filter(|(k, _)| k.starts_with("ISLAND_")).collect()
    });
    all.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// Debug: with env ISLAND_PROF set, a thread that calls this in its loop logs how much CPU it
/// used, every 10 seconds ("cpu main: 412 ms / 10 s").
pub fn thread_cpu(name: &str) {
    use std::cell::Cell;
    use std::time::Instant;
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("ISLAND_PROF").is_some()) {
        return;
    }
    thread_local! { static LAST: Cell<Option<(Instant, u64)>> = const { Cell::new(None) }; }
    let used = unsafe {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
        let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let _ = GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u);
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        (n(k) + n(u)) / 10_000
    };
    LAST.with(|l| match l.get() {
        Some((t, ms)) if t.elapsed().as_secs() >= 10 => {
            log(&format!("cpu {name}: {} ms / {:.0} s", used - ms, t.elapsed().as_secs_f32()));
            l.set(Some((Instant::now(), used)));
        }
        None => l.set(Some((Instant::now(), used))),
        _ => {}
    });
}
