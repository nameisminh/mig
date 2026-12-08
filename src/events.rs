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
    Volume { level: f32, muted: bool },
    AudioDevice(String),
    Power { charging: bool, percent: u8 },
    /// `icon`: the app's logo, square premultiplied RGBA, notify::ICON_PX on each side
    Notification { app: String, title: String, body: String, icon: Option<std::sync::Arc<Vec<u8>>>, aumid: String },
    /// a phone remote connected (true) or left (false)
    Phone(bool),
    /// the phone sent a file up (its saved name); it is already on the shelf
    Received(String),
    /// the phone wants to send files: ask on the island (answer with remote::answer)
    Offer { id: u32, name: String, count: usize, size: u64 },
    /// that offer was declined or timed out
    OfferClosed(u32),
    /// text or a link shared from the phone, for the clipboard
    PhoneText(String),
    /// the phone's play / next / prev buttons (sent to the media session)
    PhoneMedia(String),
    /// images converted (convert.rs): the new files, how many failed, the format
    Converted { done: Vec<String>, failed: usize, format: &'static str },
    /// screenshot finished (saved or copied)
    Screenshot(bool),
    /// a Bluetooth device's battery dropped below bt::LOW
    BtLow { name: String, percent: u8 },
    /// a Bluetooth audio device just connected, and its battery
    BtLevel { name: String, percent: u8 },
    /// a download or a file copy going on (progress::DOWNLOAD / COPY); pct None when the size is not known
    Progress { kind: u8, name: String, pct: Option<f32>, detail: String, done: bool, path: Option<String> },
    /// settings were saved to a file (true) or read from one and mig should start over (false); Err: why not
    SettingsFile(bool, Result<usize, String>),
    /// the alarm banner across the screen was clicked: stop the alarm
    AlarmStop,
    /// background data changed: just redraw
    Redraw,
    /// the screen-region picker closed: the area (x, y, w, h in the monitor's pixels), or None
    RegionPicked(crate::select::Purpose, Option<(i32, i32, i32, i32)>),
    /// the text read from a picked region (None: reading failed)
    TextFound(Option<String>),
    /// a screen recording ended: the saved file, or None if it failed
    Recorded(Option<String>),
    /// a frame of a just-recorded video for its tray card: (path, premultiplied RGBA of CLIP_W x CLIP_H)
    ClipThumb(String, Vec<u8>),
    /// mig's own update: download percent (100: the installer started, mig should close),
    /// or None when it failed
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
