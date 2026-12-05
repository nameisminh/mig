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
    Notification { app: String, title: String, body: String },
    /// a phone remote connected (true) or left (false)
    Phone(bool),
    /// screenshot finished (saved or copied)
    Screenshot(bool),
    /// a Bluetooth device's battery dropped below bt::LOW
    BtLow { name: String, percent: u8 },
    /// background data changed: just redraw
    Redraw,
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
