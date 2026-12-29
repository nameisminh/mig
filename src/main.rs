#![windows_subsystem = "windows"]

//! mig: a Dynamic Island for Windows. Raw Win32 layered window + CPU rendering (tiny-skia),
//! so it needs no GPU driver and stays very light on RAM.

mod ask;
mod ask_more;
mod noise;
mod reader;
mod love;
mod love_pic;
mod pyart;
mod together;
mod keep;
mod ical;
mod audio;
mod backdrop;
mod discord;
mod banner;
mod bt;
mod clip;
mod controls;
mod convert;
mod draw;
mod eyes;
mod fx;
mod events;
mod textbox;
mod saved;
mod guard;
mod greeting;
mod actions;
mod transfer;
mod extras;
mod workbench;
mod recent;
mod undo;
mod i18n;
mod input;
mod laptop_light;
mod keys;
mod longshot;
mod lyrics;
mod mixer;
mod modes;
mod monitors;
mod net;
mod notify;
mod ocr;
mod palette;
mod panel;
mod progress;
mod quick;
mod pins;
mod camera;
mod camera_bg;
mod vcam;
mod segment;
mod tips;
mod peek;
mod record;
mod setwin;
mod voice;
mod reg;
mod remind;
mod calendar;
mod relay;
mod remote;
mod select;
mod snap;
mod shelf;
mod spectrum;
mod stage;
mod sys;
mod taskbar;
mod theme;
mod tray;
mod update;
mod wave;
mod music_motion;
mod studio;
mod video_link;
mod weather;
mod admin;
mod ai;
mod lunar;
mod widget_app;
mod widgets;
mod vsync;
mod usage;
mod act_draw;
mod drives;
mod snippets;
mod trim;
mod wifi;
mod say_when;
mod ontop;
mod otp;
mod fullscreen;
mod glass;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use act_draw::*;
use app_tools::*;
use draw::{BLACK, Canvas, Rgb, WHITE};
use eyes::{Eyes, Mood};
use events::Event;
use fullscreen::*;
use glass::*;
use i18n::tr;
use panel::{Hit, Hits};
use sys::{MediaCmd, SysInfo};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, CreateCompatibleDC,
    BitBlt, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, SRCCOPY,
    MONITORINFO, MonitorFromRect, MonitorFromWindow, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, ReleaseDC, SelectObject,
};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardLayout, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
    VK_CAPITAL,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, w};

// Window canvas (logical px) big enough for the largest state.
const WIN_W: f32 = 600.0; // room for the wide music panel
const WIN_H: f32 = 432.0; // room for the open square above the taskbar, with its wave on top
const LYRIC_ROLL: f32 = 0.45; // seconds a lyric line takes to roll into place
const APPEAR_IN: f32 = 0.32; // seconds the island takes to fade and slide in (start, shown again)
const APPEAR_OUT: f32 = 0.2; // ... and out (hidden from the tray, quitting)
const APPEAR_SLIDE: f32 = 10.0; // ... how far it slides meanwhile (logical px)
const PEEK_FADE: f32 = 0.15; // seconds the Ctrl peek takes to fade
const FLOAT_GAP: f32 = 10.0; // taskbar mode: space between a floating card and the taskbar
const CARD_RADIUS: f32 = 22.0; // taskbar mode: corners of floating cards
/// Pulling the closed island this far from its edge and letting go moves it to the other edge
/// (top ↔ taskbar); a shorter pull opens it.
const DOCK_PULL: f32 = 120.0;
const TOP: f32 = 0.0; // top edge mode: the island hangs from the screen edge as a notch
const SKIN_GAP: f32 = 7.0; // "floating" skin: the island sits this far below the edge

const PILL_H: f32 = 34.0;
const PILL_IDLE_W: f32 = 120.0;
const PILL_MUSIC_W: f32 = 190.0;
const PILL_CALL_W: f32 = 210.0;
const PILL_CTRL_W: f32 = 170.0; // hover: media buttons
/// hold a clip this long (s) before the fill shows, and until it pastes
const HOLD_DELAY: f32 = 0.18;
const HOLD_PASTE: f32 = 0.65;
/// seconds a tab change takes (highlight slide + page ease-in)
const TAB_ANIM: f32 = 0.36;
/// A pinned app's hop when it is opened (seconds), before the panel folds.
pub const HOP_SECS: f32 = 0.6;
/// seconds a setting found by the search glows after the jump to it
const SET_FLASH: f32 = 1.4;
/// "Update automatically" waits for the user to be away this long (s).
const AUTO_UPDATE_IDLE: u32 = 180;
const PILL_MIN_W: f32 = 72.0; // minimal notch: just the eyes while idle
/// "Thin line" over a full-screen video or a browser: its size, and how long it stays up after
/// the cursor leaves it.
const LINE_W: f32 = 64.0;
const LINE_H: f32 = 6.0;
const LINE_STAY_MS: u64 = 700;
/// "Shrink when not in use": the little island (just its two eyes), how long
/// unused before it shrinks, and how long it stays up after the cursor left it
const NAP_IDLE: Duration = Duration::from_secs(8);
const NAP_STAY: Duration = Duration::from_millis(2500);
// a lyric line in the pill: as wide as the line, within these
/// The liquid edge's glow when the album art has no color to give.
const ACCENT: Rgb = [150, 120, 255];
const PILL_LINE_MIN: f32 = 200.0;
const PILL_LINE_MAX: f32 = 360.0;

const DOT_W: f32 = 14.0; // extra pill width per mic/camera dot
const SQUARE: (f32, f32) = (340.0, 358.0);
/// The Home tab while music is on: wide, two columns (player on the left, lyrics on the right)
const MUSIC_WIDE: (f32, f32) = (500.0, 250.0);
/// The wide Home page: music (or more) on the left, tools on the right, pinned apps below
const HOME_WIDE: (f32, f32) = (500.0, 362.0);
const SQUARE_RADIUS: f32 = 48.0;
const IDLE_MS: u32 = 60;
/// How far around the island (logical px) a dragged file is still caught.
const DROP_CATCH_PAD: f32 = 90.0;
/// on battery / Battery saver: animation frames at least this far apart (~60 fps)
const SAVER_FRAME_US: u64 = 15_500;

const GREEN: Rgb = [120, 220, 140];
const CARD_BG: Rgb = [22, 22, 26]; // taskbar mode: floating cards, a touch lighter than the black pill
const MIC_ORANGE: Rgb = [255, 159, 10];
const CAM_GREEN: Rgb = [48, 209, 88];
const RED: Rgb = [255, 69, 58];
/// the phone (its questions on the island)
const BLUE: Rgb = [10, 132, 255];
/// Segoe "video" icon
const IC_VIDEO: char = '\u{E714}';
/// Translate (Segoe Fluent / MDL2 "Translate")
const IC_TRANSLATE: char = '\u{F2B7}';
/// text read from a picture (the Text from screen tool's icon)
const IC_OCR: char = '\u{E8D2}';

const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DEVICECHANGE: u32 = 0x0219;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const DBT_DEVICEARRIVAL: usize = 0x8000;
const DBT_DEVICEREMOVECOMPLETE: usize = 0x8004;
const DBT_DEVTYP_VOLUME: u32 = 2;

#[repr(C)]
struct DevBroadcastVolume {
    size: u32,
    devicetype: u32,
    reserved: u32,
    unitmask: u32,
    flags: u16,
}

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Still,
    Bars,
    /// small motion (a lyric line rolling, the edge pulled by the cursor): on every vsync too
    Soft,
    Shape,
}

/// A small picture (RGBA) on an activity's card. Told apart by where it lies in memory: activities
/// are compared and written into the redraw key every tick, and that must not go through pixels.
#[derive(Clone)]
struct Px(Arc<Vec<u8>>);

impl PartialEq for Px {
    fn eq(&self, o: &Px) -> bool {
        Arc::ptr_eq(&self.0, &o.0)
    }
}

impl std::fmt::Debug for Px {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{:p}", Arc::as_ptr(&self.0))
    }
}

/// A short-lived "activity" the island expands to show.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Volume { level: f32, muted: bool },
    /// `eject`: a USB drive (its letter) that can be taken out again: a button does it
    Device { usb: bool, name: String, state: String, on: bool, eject: Option<char> },
    Power { charging: bool, percent: u8 },
    Key { badge: String, label: String, state: String, on: bool },
    /// a Windows notification: `aumid` opens its app, `count` > 1 when several came from the same sender
    Notif { app: String, title: String, body: String, icon: Option<Arc<Vec<u8>>>, aumid: String, count: u32 },
    Info { icon: char, label: String, state: String, on: bool },
    /// a calendar event about to start: when it does, how long until then, its meeting to join
    Event { title: String, time: String, when: String, link: Option<String> },
    /// a to-do whose time has come: "Reminder · 21:00 · every day"
    Remind { text: String, when: String },
    /// the daily alarm, ringing until clicked
    Alarm { label: String, time: String },
    /// a screen recording is running: seconds so far (click to stop)
    Rec { secs: u64 },
    /// the recording has run for a while: minutes so far (keep going / stop)
    RecLong { mins: u32 },
    /// a voice note is being recorded: seconds so far (click to stop)
    Voice { secs: u64 },
    /// the phone wants to send files: Accept / Decline (remote::answer)
    Offer { id: u32, name: String, count: usize, size: u64 },
    /// a download or a file copy (progress::DOWNLOAD / COPY): pct None = size unknown; done: finished, `path` the file
    Progress { kind: u8, name: String, pct: Option<f32>, detail: String, done: bool, path: Option<String> },
    /// a screen recording (or a cut of a video) just saved: its tray card (a frame of it, open, show in folder, drag it out)
    Clip { path: String, title: &'static str, name: String, info: String, thumb: Option<Px> },
    /// cutting a video: its length (0: not read yet), what is kept (from, to; seconds), the end moved
    /// last (true: the last one), the strip's pictures and the one at that end
    Trim { path: String, len: f32, ends: (f32, f32), last: bool, strip: Vec<Option<Px>>, shot: Option<Px> },
    /// a disk almost full; `sure`: asking whether to empty its Recycle Bin for good
    Disk { low: drives::Low, sure: bool },
    /// files dragged over the closed island: it opens into drop targets (DROP_*), each with how
    /// lit it is (0..1, the one under the pointer); `t` runs on (s) for the moving parts
    Drop { n: usize, first: String, zones: Vec<(u8, f32)>, t: f32 },
    /// a QR code read from the screen: its text; Open (web links only) / Copy / Close
    /// (`ocr`: the text read from a copied picture instead, Copy / Close)
    Qr { text: String, link: bool, pic: Option<(u32, u32, Arc<Vec<u8>>)>, ocr: bool },
}

/// Drop targets the island offers while files are dragged over it.
const DROP_SHELF: u8 = 0;
const DROP_PHONE: u8 = 1;
const DROP_CONVERT: u8 = 2;
const DROP_ZIP:u8=3;
const DROP_SIZE: (f32, f32) = (440.0, 136.0);

/// A drag of files over the closed island: what it carries, the targets, how lit each is.
struct DragUi {
    files: Vec<String>,
    zones: Vec<u8>,
    glow: Vec<f32>,
    hot: Option<usize>,
    since: Instant,
    /// the pointer left (a moment's grace: it may only be passing between mig's windows)
    left_at: Option<Instant>,
}

/// The drop targets inside the island's rect (logical): a row of tiles under a title line.
fn drop_tiles((x, y, w, h): (f32, f32, f32, f32), n: usize) -> Vec<(f32, f32, f32, f32)> {
    let (pad, gap, top) = (12.0, 8.0, 36.0);
    let n = n.max(1);
    let tw = (w - 2.0 * pad - gap * (n - 1) as f32) / n as f32;
    let th = (h - top - pad).max(20.0);
    (0..n).map(|i| (x + pad + i as f32 * (tw + gap), y + top, tw, th)).collect()
}

/// The targets for these files: the shelf and the phone always; converting when they are all
/// pictures, or all video / music.
fn drop_zones(files: &[String]) -> Vec<u8> {
    let conv = !files.is_empty() && (files.iter().all(|f| convert::is_image(f)) || files.iter().all(|f| convert::is_media(f)) || files.iter().all(|f| convert::is_pdf(f)));
    let mut z = vec![DROP_SHELF, DROP_PHONE];
    if !files.is_empty() && files.iter().all(|f|std::path::Path::new(f).is_file()){z.push(DROP_ZIP);}
    if conv {
        z.push(DROP_CONVERT);
    }
    z
}

/// The video frame on a recording's tray card: logical size, and its pixels (2x for sharp screens).
const CLIP_BOX: (f32, f32) = (107.0, 60.0);
/// Icons of the small helpers (app_tools): a speaker with waves, a drop, a cup, a USB plug, a QR code, a disk, a bin, scissors.
pub(crate) const IC_NOISE: char = '\u{E767}';
pub(crate) const IC_RAIN: char = '\u{EB42}';
pub(crate) const IC_AWAKE: char = '\u{EC32}';
pub(crate) const IC_USB: char = '\u{E88E}';
pub(crate) const IC_QR: char = '\u{ED14}';
pub(crate) const IC_DISK: char = '\u{EDA2}';
const IC_BIN: char = '\u{E74D}';
const IC_CUT: char = '\u{E8C6}';
/// The cutting card stays this long after it was last touched.
const TRIM_SECS: u64 = 600;
const CLIP_PX: (u32, u32) = (214, 120);

impl Act {
    fn size(&self) -> (f32, f32) {
        match self {
            Act::Volume { .. } => (300.0, 40.0),
            Act::Device { eject: Some(_), .. } => (400.0, 44.0),
            Act::Device { .. } => (330.0, 40.0),
            Act::Power { .. } => (260.0, 40.0),
            Act::Key { .. } => (250.0, 40.0),
            Act::Notif { .. } => (370.0, 76.0),
            // (long words get more room, about 7 px a letter)
            Act::Info { label, state, .. } => ((94.0 + (label.chars().count() + state.chars().count()) as f32 * 7.0).clamp(290.0, 440.0), 40.0),
            Act::Event { link: Some(_), .. } | Act::Remind { .. } => (440.0, 76.0),
            Act::Event { .. } => (390.0, 76.0),
            Act::Alarm { .. } => (390.0, 76.0),
            Act::Rec { .. } => (270.0, 40.0),
            Act::RecLong { .. } => (440.0, 76.0),
            Act::Voice { .. } => (260.0, 40.0),
            Act::Offer { .. } => (370.0, 44.0), // fits inside WIN_W
            Act::Qr { .. } => (440.0, 64.0),
            Act::Progress { .. } => (360.0, 46.0),
            Act::Clip { .. } => (476.0, 84.0),
            Act::Trim { .. } => (476.0, 134.0),
            Act::Disk { .. } => (460.0, 76.0),
            Act::Drop { .. } => DROP_SIZE,
        }
    }
    fn duration(&self) -> Duration {
        Duration::from_millis(match self {
            Act::Volume { .. } => 1600,
            Act::Notif { .. } => 4500,
            Act::Event { .. } | Act::RecLong { .. } => 10_000,
            Act::Remind { .. } => 15_000,
            Act::Alarm { .. } => remind::RING_SECS * 1000,
            Act::Rec { .. } => 24 * 3600 * 1000,
            Act::Voice { .. } => 24 * 3600 * 1000,
            Act::Offer { .. } => remote::OFFER_SECS * 1000,
            Act::Qr { ocr: true, .. } => 10_000,
            Act::Qr { .. } => 30_000,
            Act::Progress { done: true, .. } => 4000,
            Act::Progress { .. } => 2500,
            Act::Clip { .. } => 9000,
            Act::Trim { .. } => TRIM_SECS * 1000,
            Act::Disk { .. } => 12_000,
            Act::Device { eject: Some(_), .. } => 6000,
            Act::Drop { .. } => 120_000, // as long as the drag lasts (see on_drag)
            _ => 2200,
        })
    }
    fn kind(&self) -> u8 {
        match self {
            Act::Volume { .. } => 0,
            Act::Device { .. } => 1,
            Act::Power { .. } => 2,
            Act::Key { .. } => 3,
            Act::Notif { .. } => 4,
            Act::Info { .. } => 5,
            Act::Alarm { .. } => 6,
            Act::Rec { .. } => 7,
            Act::Offer { .. } => 8,
            Act::Progress { .. } => 9,
            Act::Clip { .. } => 10,
            Act::Voice { .. } => 11,
            Act::Drop { .. } => 12,
            Act::Qr { .. } => 13,
            Act::Event { .. } => 14,
            Act::RecLong { .. } => 15,
            Act::Trim { .. } => 16,
            Act::Disk { .. } => 17,
            Act::Remind { .. } => 18,
        }
    }
}

/// Taskbar mode: the activities (`Act::kind`) that rise off the taskbar like the panel, as they
/// need the room: a video made, drop targets, a QR code's text, cutting a video, a full disk, a
/// reminder.
fn lifts(kind: u8) -> bool {
    matches!(kind, 10 | 12 | 13 | 16 | 17 | 18)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    Pill,
    Call,
    Square,
    Act(u8),
}

struct Spring {
    pos: f32,
    vel: f32,
    /// the target it last set off for (see `aim`)
    to: f32,
}

/// The island's shape moves like a notch's CSS transition, cubic-bezier(0.3, 1.25, 0.4, 1) over
/// 0.5 s: off at once, a soft 2 % overshoot, settled by ~0.45 s. A spring fitted to that curve
/// (stiffness 200, damping 22, set off at 7.5 × the way to go) follows it within 1 % and, unlike
/// a fixed curve, picks up smoothly when the target changes mid-way.
const SHAPE_K: f32 = 200.0;
const SHAPE_C: f32 = 22.0;
const SHAPE_KICK: f32 = 7.5;

impl Spring {
    fn new(v: f32) -> Self {
        Self { pos: v, vel: 0.0, to: v }
    }
    fn step(&mut self, target: f32, dt: f32) {
        // stiffness 380, damping ratio ~0.78: quick with a small, soft overshoot
        self.step_with(target, dt, 380.0, 30.0);
    }
    fn step_with(&mut self, target: f32, dt: f32, k: f32, c: f32) {
        let force = k * (target - self.pos) - c * self.vel;
        self.vel += force * dt;
        self.pos += self.vel * dt;
    }
    /// A new target: set off toward it at once, like a transition starting, instead of
    /// gathering speed from rest (small drifts of the target, a few px, just follow).
    fn aim(&mut self, target: f32) {
        if (target - self.to).abs() < 6.0 {
            self.to = target;
            return;
        }
        self.to = target;
        let kick = SHAPE_KICK * (target - self.pos);
        // already heading there faster: keep it
        if kick.signum() != self.vel.signum() || kick.abs() > self.vel.abs() {
            self.vel = kick;
        }
    }
    /// One sub-step of the shape's motion (see SHAPE_K).
    fn step_shape(&mut self, target: f32, dt: f32) {
        self.step_with(target, dt, SHAPE_K, SHAPE_C);
    }
    fn settled(&self, target: f32) -> bool {
        (self.pos - target).abs() < 0.2 && self.vel.abs() < 0.2
    }
    fn snap(&mut self, target: f32) {
        self.pos = target;
        self.vel = 0.0;
        self.to = target;
    }
}

/// What the image converter sheet converts: files (shelf, a drop, Explorer's menu) or a
/// clipboard image, which has no file.
enum ConvSrc {
    Files(Vec<String>),
    Clip(Arc<clip::Image>),
}

#[derive(Clone, Copy)]
enum DockSwitch {
    Set(bool),
    PullUp,
}

impl DockSwitch {
    fn taskbar(self) -> bool {
        matches!(self, Self::Set(true))
    }
}

struct App {
    hwnd: HWND,
    info: sys::Shared,
    cmd: Sender<MediaCmd>,
    events: Receiver<Event>,
    canvas: Canvas,
    dib_dc: HDC,
    dib_bmp: HBITMAP,
    dib_bits: *mut u8,
    w: Spring,
    h: Spring,
    view: View,
    content_a: f32,
    // where the shape is heading (logical rect) and as what: the content is laid out there at
    // once and shows as the shape grows over it, like a notch revealing its page
    lay_to: (f32, f32, f32, f32),
    lay_view: View,
    lay_was: (f32, f32, f32, f32), // where the content on show was laid out (it stays there while it fades)
    /// frame steps locked to the display's refreshes (`vsync::Clock`)
    clock: vsync::Clock,
    /// how the frame loop waited before the coming frame (set by the loop)
    waited: vsync::Wait,
    start: Instant,
    greeting: Option<greeting::Greeting>,
    open: bool,
    tab: u8,
    was_down: bool,
    mouse: Option<(f32, f32)>, // logical, inside our window
    hits: Hits,
    press: Option<(Hit, (f32, f32))>, // what the left button went down on
    dragging: Option<Hit>,            // slider being dragged
    vol_drag: Option<f32>,
    seek_drag: Option<f32>, // dragging the progress bar: where it will jump to (0..1)
    dirty: bool,
    last_render: Instant,
    last_key: String,
    act: Option<(Act, Instant)>, // activity + when it ends
    act_draw: Option<Act>,       // last activity, kept for drawing while it fades out
    caps: Option<bool>,
    lang: Option<u16>,
    user_hidden: bool,
    fs_hidden: bool,
    fs_game: bool, // a game is in front (full screen, or a known game in a window)
    drag: Option<DragUi>, // files dragged over the closed island: its drop targets
    press_from: Option<((i32, i32), bool)>, // where the held mouse button went down (screen px), and whether the drop catch zone is up for it
    fs_cover: bool, // a full-screen app (or a game) would hide the island now
    fs_popup: bool, // ... but it is up for a moment, to show an activity ("Dynamic over full screen")
    fs_line: bool,  // a full-screen video or a maximised browser: the island is a thin line ("Thin line")
    line_seen: Option<Instant>, // ... the cursor was on it last then (it stays up a moment after)
    line_thin: bool, // ... and it is a line now (not up for the cursor, an activity or the panel)
    nap: bool,                  // "Shrink when not in use": the island is a little pair of eyes now
    nap_used: Instant,          // ... last time it was in use (pointed at, open, showing something)
    nap_seen: Option<Instant>,  // ... last time the cursor was on it (it stays up a while after)
    nap_swallow: bool,          // ... the press that woke it: its release opens nothing
    nap_woke: Option<Instant>,  // ... when it last came back from the little eyes
    fs_show: Vec<String>, // full-screen apps (lowercased exe paths) the island stays up over
    fs_seen: Vec<String>, // full-screen apps the island hid for lately, newest first (for the tray)
    games: Vec<String>, // exe paths Windows lists as games, refreshed every minute
    games_at: Instant,
    click_through: bool,
    peek: bool, // Ctrl on the island: faded and click-through until the cursor leaves
    /// how far the island has appeared, 0 (gone) ..1: it fades and slides in at start and when
    /// shown again, out when hidden from the tray or quitting
    appear: f32,
    /// the peek fade eased, 0 (normal) ..1 (faded)
    peek_k: f32,
    /// Quit asked: fade out, then close
    quitting: bool,
    offset_x: f32, // island position: logical px right of the monitor's center (dragged sideways)
    moving: Option<(i32, i32, f32, bool)>, // dragging the island: start cursor x, y (screen), start offset, moved yet
    pull: f32, // ... pulled away from its edge by this much (px; 0: not pulling): see DOCK_PULL
    taskbar: bool, // taskbar mode: the island lives in the taskbar and opens upward
    lift: Spring,  // taskbar mode: how far the island has risen off the taskbar
    drop: Spring,  // mode switch: how far the island has slid out through its screen edge
    switch: Option<DockSwitch>, // pending until the old island has slid out
    nudge: Spring, // taskbar mode: sideways shift (logical px) that keeps a wide activity off the taskbar buttons
    nudge_px: i32, // the shift applied to the window, physical px
    /// Where the window starts inside the canvas (physical px): present() trims the window to
    /// what is drawn, so screenshot tools (ShareX) snap to the island, not a big clear box.
    crop: std::cell::Cell<(i32, i32)>,
    /// ... and the size of what was last drawn, for `push`
    crop_size: std::cell::Cell<(i32, i32)>,
    /// the last frame's pixels differ from the one on screen
    fresh: std::cell::Cell<bool>,
    /// the rows drawn differently since the last copy to the screen (first, end)
    changed: std::cell::Cell<(i32, i32)>,
    /// what the last UpdateLayeredWindow put up: position, source, size, alpha
    pushed: std::cell::Cell<Option<(i32, i32, i32, i32, i32, i32, u8)>>,
    rows: (usize, usize),      // the pixel rows drawn last frame: only they (and this frame's) get cleared and copied
    rows_now: (usize, usize),  // ... this frame: last frame's and this frame's together
    home: (i32, i32), // window position place() picked, before the shift
    mon_rect: RECT,
    tb_color: Option<Rgb>, // taskbar mode: the taskbar color the island blends into
    tb_light: bool,        // ... and it is a light one: dark content, floating panel card
    tb_clear: bool,        // ... or a see-through one (TranslucentTB): the panel stands on its top edge, dark
    tb_ttb: (bool, Option<Instant>), // TranslucentTB is running (looked for every 15 s)
    tb_sampled: Instant,
    ui_scale: f32, // size setting: 1.0 .. 1.5 on top of the display scale
    minimal: bool, // minimal notch: only the eyes while idle
    drag_lock: bool, // the island can't be dragged sideways (pull-down to open still works)
    settings_page: u8, // settings: 0 = general, 1 = look
    page_order: Vec<u8>, // individual icons, including temporarily hidden groups
    home_layout: panel::home::Layout,
    undo: undo::History,
    tab_hidden: u32, // one bit per page
    chip_drag: Option<(Hit, f32, bool)>, // page icon or settings chip (hit, start x, moved)
    ctrl_order: [u8; keys::CONTROLS],   // Controls tab buttons in the user's order
    ctrl_hidden: u32,                   // hidden Controls buttons, a bit each
    hk_edit: Option<usize>,             // settings: the hotkey slot waiting for a new key press
    hk_fail: Option<(usize, Instant)>,  // a hotkey another app holds: shown for a moment
    menu: Option<u8>,                   // settings: the choice row whose drop-down list is open
    last_page: [u8; panel::GROUPS], // the page last shown in each group
    line_w: Option<f32>, // pill width that fits the current lyric line
    alarms: [remind::Alarm; remind::ALARM_COUNT],
    alarm_slot: usize,
    alarm_count: usize,
    ringing_slot: usize,
    calendar_date: Option<calendar::Date>,
    calendar_checked: Option<calendar::Date>,
    pomodoro: u8,
    ringing: bool, // the alarm sound is playing
    break_every: u32, // break reminder: minutes of use between them (0 = off)
    break_since: Instant, // last break (or reminder)
    nudges: [(u32, Instant); 2], // the water and stand-up reminders (remind::WATER, STAND): minutes, last one
    todos: Vec<remind::Todo>,
    todo_text: String, // the to-do being typed
    alarm_text: String, // the alarm's new name being typed
    hover_fx: Vec<(Hit, f32)>, // hover highlights fading in / out, 0..1
    label_edit: bool,   // typing goes to the alarm's name
    capture: bool, // shown in screenshots, recordings and screen sharing (off: excluded)
    mirror_private: bool,
    tb_row: Vec<Rgb>, // taskbar pixels below its top edge, across the monitor (physical)
    tb_row_x0: i32,
    eye_look: (f32, f32), // idle eyes: where they look, eased toward the cursor
    blink_at: Instant,    // next blink
    liquid: wave::Liquid,         // the liquid edge while music plays
    liquid_on: bool,              // ... drawn this frame
    lyr_times: (Option<f64>, Option<f64>, Option<f64>), // when the shown lyric lines start (old, current, next)
    lyrics_hidden: bool,
    liquid_pref: usize,           // ... how much wave (Settings → Music): 0 off .. 3 a lot
    music: panel::MusicPrefs,     // Settings → Music: effect, its color, which players, the background
    meter: fx::Meter,             // the music's loudness and beats, for the effects
    fx_on: bool,                  // an effect is drawn this frame (a song plays)
    pick_rx: Option<Receiver<String>>,
    /// the mirror's background picture, picked in the file dialog
    mirror_pick_rx: Option<Receiver<String>>,
    /// a picture for the love page: the second of the two, where it comes in
    love_pick_rx: Option<(Option<bool>, Receiver<String>)>, // (None: to send to the other one)
    love_checked: Option<calendar::Date>, // the day it was looked for something to celebrate
    love_in: Vec<(u8, String, u32)>, // from the other computer, not shown yet: love::KISS…, words, how many
    conv_rx: Option<Receiver<String>>, // a picture picked for the converter
    pin_rx: Option<Receiver<String>>,  // an app picked to pin on the wide Home page
    send_rx: Option<Receiver<Vec<String>>>, // files picked (tray menu, the shelf's "To phone") to send to the phone
    shelf_pick_rx: Option<Receiver<Vec<String>>>, // files picked with the shelf's "Add files"
    sheet: Option<peek::Peek>,             // the preview sheet's content (None while a file is read)
    peek_rx: Option<Receiver<peek::Peek>>, // ... a file being read on a worker thread
    peek_src: Option<PeekSrc>,            // what is being looked at (the sheet is open while Some)
    peek_scroll: f32,
    /// the scroll the sheet shows: glides to `peek_scroll` after a wheel notch
    peek_shown: f32,
    peek_glide: bool,
    peek_max: std::cell::Cell<f32>,       // how far the sheet can scroll (the panel measures it)
    peek_stack: Vec<(peek::Peek, f32)>,   // sheets to go back to (an archive, copied files), with their scroll
    peek_zoom: f32,                       // an image: 1 = fitted
    peek_pan: (f32, f32),                 // ... the image point (0..1) at the middle
    /// the zoom and pan on screen: they glide to `peek_zoom` / `peek_pan` after a wheel notch,
    /// keeping `peek_anchor` (the pointer, and the image point under it) where it is
    peek_zoom_shown: f32,
    peek_pan_shown: (f32, f32),
    peek_anchor: Option<((f32, f32), (f32, f32))>,
    peek_geom: std::cell::Cell<[f32; 6]>, // ... where the panel drew it: x, y, w, h, fitted w, fitted h
    peek_drag: Option<((f32, f32), (f32, f32), bool)>, // dragging it: press point, pan then, moved
    phone_zoom: bool,
    peek_qr: Option<(Vec<bool>, usize)>, // the QR code of a clip, shown instead of its text
    peek_fixed: Option<String>,        // that QR says more than this text (the Wi-Fi): no tools for it
    clip_query: String,                   // the clipboard search
    charts: bool,                         // charts on screen flow on (see tick)
    clip_scroll: usize,                   // the first clipboard entry shown
    /// ... as it shows: glides to `clip_scroll` (in rows) after a wheel notch
    clip_shown: f32,
    clip_glide: bool,
    clip_max: std::cell::Cell<usize>,     // ... how far it can go (the panel measures it)
    /// the open panel's frosted glass: the screen behind, blurred, and when it was taken
    glass: Option<(Instant, std::rc::Rc<tiny_skia::Pixmap>)>,
    bd_sprite: (String, Option<(tiny_skia::Pixmap, i32, i32)>), // the background cut to the island's shape (and the shape it was cut for) // the picture picked for the background (the dialog runs on its own thread)
    liquid_dir: f32,              // ... which way it hangs (1 down, -1 up): a flip starts it flat
    liquid_touch: Option<Instant>, // ... when the cursor last pulled a drop
    profiles: studio::Profiles,
    artwork: music_motion::Artwork,
    music_motion: music_motion::Motion,
    wave_amount: f32,
    pill_side: Option<(String, Option<char>)>, // music pill: the time and temperature beside the lyric
    happy_until: Instant, // a passing expression on the idle eyes, until then
    happy_kind: Mood,     // ... which one
    happy_from: Instant,  // ... and since when (it animates)
    waved_at: Instant,    // the last hello wave (the cursor dropping by waves at most once a minute)
    eye_mood: Mood,
    eye_charging: bool,
    ctrl_on: bool, // media buttons on the closed island: off (hovering shows nothing, clicking opens)
    rec_prefs: record::Prefs, // screen recording settings
    pick_mon: RECT,           // the monitor a region is being picked on
    rec_at: Option<(Instant, Option<(i32, i32, i32, i32)>)>, // a recording about to start, and its area
    rec_told: u32, // minutes of the running recording last told (Act::RecLong)
    rec_card: bool, // that card is up (kept out of the video)
    hover_mode: bool, // settings: open the island and switch tabs by hovering (off: by clicking)
    hover_since: Option<Instant>, // hover mode: cursor resting on the closed island since
    hover_opened: bool, // hover mode: opened by hovering, not clicked since: folds back when left
    hover_left: Option<Instant>, // ... the cursor off it since
    tab_hover: Option<(u8, Instant)>, // hover mode: cursor resting on a tab icon since
    tb_line: Option<String>,      // taskbar mode while playing: lyric line or title
    lyr_at: (usize, String, Instant), // the lyric line shown (index, text) and when it came in
    lyr_old: String,                  // the line before it, rolling away
    lyr_shifts: std::collections::HashMap<String, f64>, // lyrics shown this many seconds sooner, per song (title + artist)
    lyr_k: f32,                       // karaoke: how much of the current line is sung (0..1)
    timer: Option<(Instant, Duration, bool)>, // the timer: ends at, length, focus round
    timer_len: (usize, usize), // the timer's focus and break lengths (panel::FOCUS_MIN, BREAK_MIN)
    shutdown_at: Option<Instant>,      // when mig set the computer to shut down
    shutdown_slept: Duration,          // app_timers::slept() when it was set
    awake: Option<app_tools::Awake>,   // the computer is kept from falling asleep
    todo_later: Vec<(String, u64)>,    // reminders that come back, put off for now: which, until when
    rain_after: Instant,               // no word about rain before then
    music_off: Option<Instant>,        // when the music is to stop
    front: isize,                      // the app window last worked in (ontop)
    disk_after: Instant,               // the disks are looked at again then
    trimming: bool,                    // the cutting card was up at the last tick
    shutdown_ask: bool,                // the island shows "shutting down in a minute": a click calls it off
    tip_page: Option<u8>,              // the island shows a tip: the settings page a click opens
    tour: Option<usize>,               // first run: the next card of the tour (tips::TOUR)
    reply: Option<(u32, String)>,      // typing an answer to a phone notification (remote::reply)
    sw_trans: Option<setwin::Trans>,   // a language / light-dark switch to play over the settings window
    update_nudge: bool,
    /// just updated (from the version given): said on the island once it settles; then a click on
    /// the notice opens what is new
    updated_from: Option<String>,
    /// ... the version it came from, while its notice shows (a click lists what is new since)
    updated_nudge: Option<String>,                // the island says a newer mig is out: a click installs it
    shelf_nudge: Option<u8>,           // the island reminds about shelf files: the filter a click opens
    shelf_after: Instant,              // no shelf reminder before this
    shelf_selection: Option<shelf::Selection>,
    shelf_filter: u8,                  // the shelf shows: all, a kind, not opened yet, long unused (shelf::FILTER_*)
    shelf_scroll: f32,                 // ... scrolled this far (px), and as it shows, gliding there
    shelf_shown: f32,
    shelf_glide: bool,
    shelf_max: std::cell::Cell<f32>,   // ... how far it can go (the panel measures it)
    tip_after: Instant,                // no tip before this (a while after mig starts)
    w_pins: [u8; widgets::CARDS],          // Widget tab: how each item shows on the closed island
    w_cities: [usize; widgets::CLOCKS],    // the world clock's cities
    w_note: String,                        // the note
    w_edit: Option<u8>,                    // being typed: the note (0), the countdown's name (1) or date (2)
    w_text: String,                        // ... and what is typed so far
    w_pinned: Vec<widgets::Pinned>,          // what the closed island shows for the pinned items
    w_left: usize,                         // how many of those sit on its left
    w_pinned_at: Instant,                  // when those were last worked out (twice a second at most)
    w_page: u8,                            // the Widget tab's page
    sw: Option<setwin::Win>,               // the settings window, while open
    sw_hwnd: Option<HWND>,                 // its handle (kept here while `sw` is taken out to work on it)
    sw_back: Option<u8>,                   // the island tab it was opened from: open again when it folds away
    sw_fold: bool,                         // asked to fold while its input was handled (the window was lent out then)
    in_sw: bool,                           // handling the settings window's mouse (hits and mouse swapped in)
    sw_typing: bool,                       // typing in the settings window
    /// the settings window's search: what is typed, typing in it, its first result (for Enter),
    /// a setting jumped to (page, y on the page, when: it glows a moment), the scroll to go to
    set_query: String,
    set_find: bool,
    set_first: std::cell::Cell<Option<(u8, f32)>>,
    set_flash: Option<(u8, f32, Instant)>,
    set_jump: Option<f32>,
    w_right: bool,                         // settings → widgets: new pins go to the right of the island
    progress_from: Option<(f32,Instant)>,
    desk: workbench::Desk,
    ask_text: String,   // Ask box: what is typed
    ask_answer: String, // ... and the answer to it
    // the translator (Ask tab): shown, typed, translation, detected language, source / target
    // (panel::TR_LANGS), when typing has paused long enough to translate, the translation coming
    tr_box: textbox::TextBox,
    tr_pick: Option<bool>, // a language list open: the source's (true) or the target's
    tr_out: String,
    tr_from: String,
    tr_sl: usize,
    tr_tl: usize,
    tr_due: Option<Instant>,
    tr_rx: Option<Receiver<Option<(String, String, String)>>>,
    ask_focus: bool,    // ... and whether it takes the keyboard
    pulled: bool,                      // the island was just pulled open: ignore that release
    extras: extras::State,
    wheel_acc: i32,                    // Shift+wheel: delta collected toward one track skip
    /// when the Clipboard list last scrolled: a wheel at its end turns the page only after a pause
    clip_wheel_at: Option<Instant>,
    wheel_vol: Option<(f32, Instant)>, // volume set by the wheel, and when
    tb_h: f32,     // taskbar height (logical px) on the island's monitor
    shown: bool,
    capture_overlay: bool,
    fs_checked: Instant,
    fs_front: isize, // the window in front at that check
    notif_on: Arc<AtomicBool>,
    notif_private: bool,     // notifications: show the app and a count, not what they say
    notif_muted: Vec<String>, // notifications: apps turned off (by their display name)
    msg_mingkey: u32,
    msg_taskbar: u32,
    // features
    lyrics: lyrics::Shared,
    lyrics_tx: Sender<lyrics::Request>,
    lyrics_key: String,
    weather: weather::Shared,
    clips: Vec<clip::Item>,
    /// the image converter sheet: what it converts, and the chosen options
    conv: Option<(ConvSrc, convert::Opts)>,
    press_at: Instant, // when the left button went down (hold a clip to paste it)
    // tab change animation: the tab shown last frame, the one it came from, when it changed
    tab_shown: u8,
    tab_from: u8,
    tab_at: Instant,
    pop_at: Instant, // when the open panel's page came into view (its tiles rise in from then)
    hop: Option<(usize, Instant)>, // a pinned app just opened: it hops, then the panel folds
    pressed: Option<(Hit, Instant)>, // what was just clicked (it bumps / flashes for a moment)
    mic_since: Option<Instant>,
    shot_at: Option<Instant>,
    /// capture & annotate, or the color loupe, once the island is out of the way
    snap_at: Option<(Instant, snap::Mode)>,
    dark: bool,
}

/// What the open panel draws from: the island's state, for `tab` (the settings window passes
/// its own hover and highlights). A macro, so it borrows only the fields it reads and the
/// canvas stays free to draw on.
macro_rules! panel_ctx {
    ($s:expr, $info:expr, $tools:expr, $hover:expr, $lyric:expr, $accent:expr, $fx:expr, $tab:expr) => {{
        let (info, tools, hover, lyric, accent, fx, tab): (&SysInfo, &[u8], Option<Hit>, Option<panel::LyricView>, Rgb, &[(Hit, f32)], u8) = ($info, $tools, $hover, $lyric, $accent, $fx, $tab);
        let audio = audio::state();
        panel::Ctx {
                accent,
                lyrics_hidden: $s.lyrics_hidden,
                liquid: $s.liquid_pref,
                peek: $s.peek_src.as_ref().map(|src| panel::PeekView {
                    peek: $s.sheet.as_ref(),
                    scroll: $s.peek_shown,
                    max: &$s.peek_max,
                    action: match src {
                        PeekSrc::Clip(_) if $s.peek_stack.is_empty() => tr("Copy", "Copy"),
                        _ if $s.sheet.as_ref().is_some_and(|p| p.path.is_some()) => tr("Open", "Mở file"),
                        _ => "",
                    },
                    back: !$s.peek_stack.is_empty(),
                    zoom: $s.peek_zoom_shown,
                    pan: $s.peek_pan_shown,
                    geom: &$s.peek_geom,
                    tools: &tools,
                    qr: $s.peek_qr.as_ref(),
                }),
                music: $s.music.clone(),
                info,
                tab,
                hover,
                lyric,
                weather: if matches!(tab, panel::T_WEATHER | panel::T_HOME | panel::T_WIDGET) { $s.weather.lock().unwrap().clone() } else { None },
                audio,
                volume: $s.vol_drag.unwrap_or(audio.level),
                bright: controls::brightness(),
                seek: $s.seek_drag,
                taskbar: $s.taskbar,
                timer_len: $s.timer_len,
                calendar_date: $s.calendar_date,
                pomodoro: $s.pomodoro,
                awake: $s.awake_left(),
                music_left: $s.music_off.and_then(|t| t.checked_duration_since(Instant::now())).map(|d| d.as_secs().div_ceil(60) as u32),
                front: if $s.open && $s.tab == panel::T_CONTROLS { ontop::look(HWND($s.front as _)) } else { None },
                shutdown_left: $s.shutdown_at.and_then(|t| t.checked_duration_since(Instant::now())).map(|d| d.as_secs().div_ceil(60) as u32),
                typing: $s.w_edit.map(|k| (k, $s.w_text.clone())),
                widgets: (tab == panel::T_WIDGET || (tab == panel::T_SETTINGS && ($s.settings_page == panel::SP_WIDGETS || !$s.set_query.trim().is_empty()))).then(|| $s.widget_view(info)),
                notif: (if !$s.notif_on.load(Ordering::Relaxed) { 2 } else if $s.notif_private { 1 } else { 0 }, $s.notif_muted.len()),
                settings: if tab == panel::T_SETTINGS {
                    ($s.notif_on.load(Ordering::Relaxed), reg::autostart(), $s.capture)
                } else {
                    (false, false, false)
                },
                ui: (($s.ui_scale * 100.0).round() as u32, $s.minimal),
                timer: $s.timer_left(),
                desk: &$s.desk,
                ask: (&$s.ask_text, &$s.ask_answer, $s.ask_focus),
                tr: panel::TrView { edit: &$s.tr_box, out: &$s.tr_out, from: &$s.tr_from, sl: $s.tr_sl, tl: $s.tr_tl, busy: $s.tr_rx.is_some(), pick: $s.tr_pick },
                alarms: &$s.alarms,
                alarm_slot: $s.alarm_slot,
                alarm_count: $s.alarm_count,
                break_every: $s.break_every,
                nudges: [$s.nudges[0].0, $s.nudges[1].0],
                todos: &$s.todos,
                todo: (&$s.todo_text, $s.ask_focus && !$s.label_edit),
                fx,
                alarm_name: if $s.label_edit { ($s.alarm_text.clone(), $s.ask_focus) } else { (remind::alarm_label($s.alarm_slot), false) },
                update: if tab == panel::T_SETTINGS { update::available() } else { None },
                bt: if tab == panel::T_HOME { bt::devices() } else { Vec::new() },
                dark: $s.dark,
                radios: if tab == panel::T_CONTROLS { quick::radios() } else { (None, None) },
                power: if tab == panel::T_CONTROLS && reg::get_bool("ShowPowerMode", true) { quick::power_mode() } else { None },
                clips: &$s.clips,
                mirror: (tab == panel::T_MIRROR && $s.open).then(camera::view),
                pins: if tab == panel::T_HOME && $s.music.home_wide { pins::list() } else { Vec::new() },
                mouse: $s.mouse,
                hop: $s.hop.map(|(i, at)| (i, $s.clock.at.saturating_duration_since(at).as_secs_f32())),
                pressed: $s.pressed.filter(|_| !sys::reduce_motion()).map(|(h, at)| (h, at.elapsed().as_secs_f32()*extras::speed())),
                clip_find: (&$s.clip_query, $s.ask_focus && tab == panel::T_CLIP, $s.clip_shown),
                clip_max: &$s.clip_max,
                shelf_view: ($s.shelf_filter, $s.shelf_shown),
                shelf_selection: $s.shelf_selection.as_ref(),
                shelf_max: &$s.shelf_max,
                set_find: (&$s.set_query, $s.ask_focus && $s.set_find),
                set_first: &$s.set_first,
                set_flash: $s.set_flash.map(|(p, y, at)| (p, y, (1.0 - at.elapsed().as_secs_f32() / SET_FLASH).max(0.0))),
                conv: $s.conv.as_ref().map(|(src, opts)| panel::ConvView {
                    label: match src {
                        ConvSrc::Files(f) if f.len() == 1 => std::path::Path::new(&f[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                        ConvSrc::Files(f) => format!("{} {}", f.len(), tr("files", "tệp")),
                        ConvSrc::Clip(img) => format!("{} · {}×{}", tr("Clipboard image", "Ảnh trong clipboard"), img.w, img.h),
                    },
                    opts: *opts,
                    to_downloads: matches!(src, ConvSrc::Clip(_)),
                    trim: matches!(src, ConvSrc::Files(f) if f.len() == 1 && trim::can(&f[0])),
                    media: matches!(src, ConvSrc::Files(f) if !f.is_empty() && f.iter().all(|p| convert::is_media(p))),
                    pdf: matches!(src, ConvSrc::Files(f) if !f.is_empty() && f.iter().all(|p| convert::is_pdf(p))),
                }),
                hold: $s.clip_hold(),
                tab_anim: ($s.tab_from, $s.tab_progress()),
                pop_t: if sys::reduce_motion() { 99.0 } else { $s.clock.at.saturating_duration_since($s.pop_at.max($s.tab_at)).as_secs_f32()*extras::speed() },
                place: ($s.align_index(), $s.drag_lock),
                settings_page: $s.settings_page,
                hover_mode: $s.hover_mode,
                rec: (record::elapsed().map(|t| t.as_secs()), $s.rec_prefs),
                voice: voice::since().map(|t| t.elapsed().as_secs()),
                page_order: &$s.page_order,
                home: &$s.home_layout,
                dragged_page: match $s.chip_drag { Some((Hit::Tab(p), _, true)) => Some(p), _ => None },
                hidden_pages: $s.tab_hidden,
                dragging_chip: $s.chip_drag.filter(|d| d.2).and_then(|d| match d.0 {
                    Hit::TabChip(g) => Some(g),
                    _ => None,
                }),
                ctrls: ($s.ctrl_order, $s.ctrl_hidden, $s.chip_drag.filter(|d| d.2).and_then(|d| match d.0 {
                    Hit::CtrlChip(g) => Some(g),
                    _ => None,
                })),
                hotkeys: std::array::from_fn(|i| keys::hotkey(i)),
                hk_edit: $s.hk_edit,
                hk_fail: $s.hk_fail.filter(|f| f.1.elapsed() < Duration::from_secs(3)).map(|f| f.0),
                menu: if tab == panel::T_SETTINGS { $s.menu } else { None },
                shelf: if tab != panel::T_SHELF {
                    Vec::new()
                } else if std::env::var_os("ISLAND_DEMO_SHELF").is_some() {
                    // Debug: env ISLAND_DEMO_SHELF=1 shows made-up files on the shelf (for screenshots)
                    shelf::demo_items()
                } else {
                    $s.undo.visible(shelf::items())
                },
                phone: remote::info(),
                phone_zoom: $s.phone_zoom,
                clients: remote::clients(),
                w_right: $s.w_right,
        }
    }};
}

// after panel_ctx!, which it uses
mod settings_app;

// (after panel_ctx!, which they use)
mod app_drag;
mod app_events;
mod app_peek;
mod app_place;
mod app_pointer;
mod app_render;
mod app_settings;
mod app_tick;
mod app_timers;
mod app_tools;
mod app_typing;

thread_local! {
    // (boxed, as in stage, snap and longshot: Windows gives each of ~40 threads a copy of what stands here)
    static APP: RefCell<Option<Box<App>>> = const { RefCell::new(None) };
}

fn pomodoro_step(round:u8,focus:bool) -> Option<(u8,bool,u64)> {
    match (round,focus) {
        (1..=3,true)=>Some((round,false,300)),
        (1..=3,false)=>Some((round+1,true,1500)),
        _=>None,
    }
}

#[test]
fn pomodoro_rounds() {
    let mut state=Some((1,true,1500));
    let mut total=0;
    while let Some((round,focus,seconds))=state {
        total+=seconds;
        state=pomodoro_step(round,focus);
    }
    assert_eq!(total,115*60);
}

impl App {
    /// The island's rect once it is `w` × `h` and lifted `lift` (logical).
    fn shape_for(&self, w: f32, h: f32, lift: f32) -> (f32, f32, f32, f32) {
        if self.taskbar {
            ((WIN_W - w) / 2.0, self.pill_bottom() - lift - h, w, h)
        } else {
            let gap = if theme::skin() == theme::SKIN_FLOAT { SKIN_GAP } else { 0.0 };
            ((WIN_W - w) / 2.0, TOP + gap, w, h)
        }
    }

    /// Current island rect (logical): x, y, w, h.
    fn shape(&self) -> (f32, f32, f32, f32) {
        // (the thin line is lower than any pill)
        let (w, h) = (self.w.pos.max(20.0), self.h.pos.max(if self.line_thin || self.h.pos < 19.0 { LINE_H - 1.0 } else { 20.0 }));
        if self.taskbar {
            // the pill sits centered in the taskbar; activities and the panel lift off it
            // and float above the taskbar
            ((WIN_W - w) / 2.0, self.pill_bottom() - self.lift.pos - h + self.drop.pos, w, h)
        } else {
            let gap = if theme::skin() == theme::SKIN_FLOAT { SKIN_GAP } else { 0.0 };
            ((WIN_W - w) / 2.0, TOP + gap - self.drop.pos, w, h)
        }
    }

    /// Mode switch: how far the island must slide to leave the screen through its edge.
    fn hide_dist(&self) -> f32 {
        if self.taskbar { WIN_H - self.pill_bottom() + PILL_H + 2.0 } else { TOP + PILL_H + 2.0 }
    }

    fn contains(&self, p: (f32, f32), pad: f32) -> bool {
        let (x, y, w, h) = self.greeting_bounds().unwrap_or_else(|| self.shape());
        p.0 >= x - pad && p.0 <= x + w + pad && p.1 >= y - pad && p.1 <= y + h + pad
    }

    fn hovered(&self) -> Option<Hit> {
        self.hits.at(self.mouse?).map(|r| r.hit)
    }

    /// Something new on the clipboard: files, text (with its formatting), or an image goes to
    /// the top of the history.
    fn on_clipboard(&mut self) {
        let Some(item) = clip::read(self.hwnd) else { return };
        // the phone page shows the computer's clipboard, ready to copy there
        if item.image.is_none() && !item.files {
            remote::clip_changed(&item.text);
        }
        // a pinned copy stays where it is
        if self.clips.iter().any(|c| c.pinned && c.same(&item)) {
            return;
        }
        // a new picture: read it in the background; if it holds text, offer that (ImageText)
        if let Some(img) = item.image.as_ref().filter(|_| !self.clips.iter().any(|c| c.same(&item))) {
            // one at a time: pictures copied in a burst are not all read
            static READING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !READING.swap(true, Ordering::AcqRel) {
                let (img, pic) = (img.clone(), (clip::THUMB, clip::THUMB, Arc::new(img.thumb.clone())));
                std::thread::spawn(move || {
                    // a few letters at least: a photo often "reads" as a stray mark or two
                    let text = clip::dib_rgba(&img.dib)
                        .and_then(|(w, h, rgba)| ocr::picture_text(w, h, rgba))
                        .map(|t| t.trim().to_string())
                        .filter(|t| t.chars().filter(|c| c.is_alphanumeric()).count() >= 4);
                    READING.store(false, Ordering::Release);
                    if let Some(t) = text {
                        events::emit(Event::ImageText(t, pic));
                    }
                });
            }
        }
        // A new copy can move a different item under the pressed trash button.
        if matches!(self.press, Some((Hit::ClipDelete(_), _))) {
            self.press = None;
        }
        self.clips.retain(|c| !c.same(&item));
        let pins = self.clips.iter().filter(|c| c.pinned).count();
        self.clips.insert(pins, item);
        // keep at most 2 images in memory: a screenshot is tens of MB
        let mut images = 0;
        self.clips.retain(|c| {
            if c.image.is_some() && !c.pinned {
                images += 1;
                images <= 2
            } else {
                true
            }
        });
        self.clips.truncate(clip::MAX_ITEMS.max(pins));
        self.dirty = true;
    }

    /// The phone remote over the internet (the shared relay, or your own): switch it off and on.
    fn toggle_relay(&mut self) {
        let info = |s: &str, on: bool| Act::Info { icon: '\u{E774}', label: tr("Over the internet", "Qua internet").into(), state: s.into(), on };
        if relay::enabled() {
            relay::set_on(false);
            relay::stop();
            remote::refresh();
            self.show(info(tr("Off · same Wi-Fi only", "Đã tắt · chỉ chung Wi-Fi"), false));
        } else {
            relay::set_on(true);
            remote::refresh();
            self.show(info(tr("Connecting to the relay…", "Đang nối relay…"), true));
        }
    }

    /// Put history item `i` back on the clipboard.
    fn copy_clip(&mut self, i: usize) -> bool {
        let Some(item) = self.clips.get(i) else { return false };
        clip::write_item(self.hwnd, item)
    }

    /// Pin or unpin history item `i`; pins stay on top and are saved (text only).
    fn toggle_pin(&mut self, i: usize) {
        let pins = self.clips.iter().filter(|c| c.pinned).count();
        let Some(item) = self.clips.get_mut(i) else { return };
        if !item.pinned && pins >= clip::MAX_PINS {
            return;
        }
        item.pinned = !item.pinned;
        self.clips.sort_by_key(|c| !c.pinned); // stable: order kept within each group
        clip::save_pins(&self.clips);
    }

    /// 0..1 through the last tab change (1 = done).
    fn tab_progress(&self) -> f32 {
        if sys::reduce_motion() {
            return 1.0;
        }
        (self.clock.at.saturating_duration_since(self.tab_at).as_secs_f32() * extras::speed() / TAB_ANIM).min(1.0)
    }

    /// How far a press on a clip has gone toward "hold to paste" (0..1).
    fn clip_hold(&self) -> Option<(usize, f32)> {
        match self.press {
            Some((Hit::Clip(i), _)) if self.hovered() == Some(Hit::Clip(i)) => {
                let t = self.press_at.elapsed().as_secs_f32();
                (t > HOLD_DELAY).then(|| (i, ((t - HOLD_DELAY) / (HOLD_PASTE - HOLD_DELAY)).min(1.0)))
            }
            _ => None,
        }
    }

    /// Held long enough on a clip: copy it and paste it into the app in front.
    fn step_hold(&mut self) {
        let Some((i, k)) = self.clip_hold() else { return };
        self.dirty = true; // the fill grows every frame
        if k < 1.0 {
            return;
        }
        self.press = None; // the release is not a click any more
        self.ask_blur();
        if self.copy_clip(i) {
            self.open = false;
            std::thread::spawn(|| {
                // let the clipboard settle and the button come up first
                std::thread::sleep(Duration::from_millis(120));
                input::combo(&[0x11, 0x56]); // Ctrl+V
            });
            self.show(Act::Info {
                icon: '\u{E77F}',
                label: tr("Pasted", "Đã dán").into(),
                state: String::new(),
                on: true,
            });
        }
    }
    /// The assigned Ask hotkey: open the island on the Ask page, ready to type.
    /// Pressed again while typing there, it folds the island back. Ignored during games.
    /// Moves each hover highlight toward on (under the cursor) or off. True while any moves.
    fn step_hover_fx(&mut self, dt: f32) -> bool {
        let target = if self.mouse.is_some() { self.hovered() } else { None };
        step_fx(&mut self.hover_fx, target, dt)
    }

    /// "Hover" mode (settings: open by hovering): resting the cursor on the closed island opens
    /// it, and it folds back once the cursor has left (unless it was clicked); resting on a tab
    /// icon switches to it.
    fn step_hover_open(&mut self, down: bool) {
        if self.capture_overlay {return;}
        // (not while the settings are open: they stand where the island is, and pointing at them
        // would open the island over them)
        let calm = !self.open && self.greeting.is_none() && self.sw.is_none() && self.act.is_none() && self.switch.is_none() && self.mic_since.is_none() && self.moving.is_none();
        if calm && !down && self.cursor_over(0.0) && cursor_free() {
            if self.hover_since.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(350) {
                self.open = true;
                self.hover_opened = true;
                self.hover_since = None;
                self.hover_left = None;
                self.dirty = true;
            }
        } else {
            self.hover_since = None;
        }
        if self.hover_opened {
            let busy = self.ask_focus || self.dragging.is_some() || self.chip_drag.is_some();
            if !self.open {
                self.hover_opened = false;
            } else if busy || self.cursor_over(10.0) {
                self.hover_left = None;
            } else if self.hover_left.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(450) {
                self.open = false;
                self.hover_opened = false;
                self.hover_left = None;
                self.dirty = true;
            }
        }
        // resting on a tab icon switches to that page
        match self.hovered() {
            // (not the gear: it opens the settings window, a click's job)
            Some(Hit::Group(t)) if self.open && t != panel::group_of(self.tab) && t != panel::G_SETTINGS => match self.tab_hover {
                Some((h, since)) if h == t => {
                    if since.elapsed() > Duration::from_millis(260) {
                        self.go_group(t);
                        self.tab_hover = None;
                        self.dirty = true;
                    }
                }
                _ => self.tab_hover = Some((t, Instant::now())),
            },
            _ => self.tab_hover = None,
        }
    }

    /// What is new since version `from`: the island opens on Home with the notes in its preview
    /// sheet.
    fn show_whats_new(&mut self, from: &str) {
        self.close_peek();
        let title = format!("{} v{}", tr("What's new in mig", "Có gì mới ở mig"), env!("CARGO_PKG_VERSION"));
        let sub = if from.is_empty() { tr("This version", "Bản này").to_string() } else { format!("{} v{from}", tr("Since", "Từ bản")) };
        self.sheet = Some(peek::Peek::notes(title, sub, &update::whats_new(from)));
        self.peek_src = Some(PeekSrc::Notes);
        self.open = true;
        self.tab = panel::T_HOME;
        // the click that brought it may still be held: not a click beside the island
        self.was_down = true;
        self.dirty = true;
    }

    /// "Update automatically": a newer mig is installed by itself once the user has stepped away
    /// for a while and nothing would be cut short (a call, a recording, a timer, a game).
    fn auto_update_window(&self) -> bool {
        let away = sys::idle_secs() >= AUTO_UPDATE_IDLE || std::env::var_os("ISLAND_AUTO_UPDATE_NOW").is_some();
        let quiet = !self.open
            && !transfer::active() && !actions::archiving() && !trim::busy()
            && self.sw.is_none()
            && (self.act.is_none() || (update::busy() && matches!(self.act, Some((Act::Info { icon: remind::IC_UPDATE, .. }, _)))))
            && !self.fs_hidden
            && !self.fs_line
            && !self.ringing
            && self.mic_since.is_none()
            && self.timer.is_none()
            && self.shutdown_at.is_none()
            && self.music_off.is_none()
            && self.awake.is_none()
            && record::since().is_none()
            && voice::since().is_none();
        away && quiet && self.rec_at.is_none() && !select::active() && remote::clients() == 0 && !remote::transferring()
    }

    fn step_auto_update(&mut self) {
        if self.auto_update_window() && update::auto_due() {
            update::install(true);
        }
    }

    fn toggle_recording(&mut self, from_key: bool) {
        self.open = false;
        self.dirty = true;
        if record::since().is_some() {
            if from_key {
                record::stop_from_key();
            } else {
                record::stop();
            }
        } else {
            // Pressing again during the countdown or region selection cancels the request.
            if self.rec_at.take().is_some() || select::cancel_recording() || select::active() {
                return;
            }
            if self.rec_prefs.region {
                select::open(self.mon_rect, select::Purpose::Record);
            } else {
                self.rec_at = Some((Instant::now() + Duration::from_millis(350), None));
            }
        }
    }

    fn toggle_voice(&mut self) {
        self.open = false;
        self.dirty = true;
        if voice::since().is_some() {
            voice::stop();
        } else {
            voice::start();
        }
    }

    fn step_recording(&mut self) {
        if let Some((at, area)) = self.rec_at {
            if Instant::now() >= at {
                self.rec_at = None;
                let mon = unsafe { MonitorFromRect(&self.mon_rect, MONITOR_DEFAULTTONEAREST) };
                record::start(mon.0 as isize, area, self.rec_prefs);
            }
        }
        // (the last minute before a shutdown: how to call it off stays on show)
        let asking = self.shutdown_ask && matches!(self.act, Some((Act::Info { .. }, _)));
        match record::elapsed() {
            Some(t) => {
                let secs = t.as_secs();
                let mins = (secs / 60) as u32;
                // (an open panel, an alarm or a question from the phone goes first: told after it)
                if record::warn_due(mins, self.rec_told, self.rec_prefs.warn) && !self.open {
                    self.show(Act::RecLong { mins });
                    if matches!(self.act, Some((Act::RecLong { .. }, _))) {
                        self.rec_told = mins;
                    }
                }
                let shown = matches!(self.act, Some((Act::Rec { secs: s }, _)) if s == secs);
                // (a question from the phone waits for its answer: covered, it was taken for a "no")
                if !shown && !asking && !matches!(self.act, Some((Act::Alarm { .. } | Act::RecLong { .. } | Act::Offer { .. } | Act::Trim { .. } | Act::Remind { .. }, _))) {
                    self.act = Some((Act::Rec { secs }, Instant::now() + Duration::from_secs(24 * 3600)));
                    self.dirty = true;
                }
            }
            None => {
                self.rec_told = 0;
                if matches!(self.act, Some((Act::Rec { .. } | Act::RecLong { .. }, _))) {
                    self.act = None;
                }
            }
        }
        // (the user's own words are not for the video either)
        let card = matches!(self.act, Some((Act::RecLong { .. }, _))) || record::since().is_some() && matches!(self.act, Some((Act::Remind { .. }, _)));
        if card != self.rec_card {
            self.rec_card = card;
            set_capture(self.hwnd, self.capture && !self.mirror_private && !card);
        }
        // a voice note: its pill with the time and the mic's level, redrawn while it runs
        match voice::since() {
            Some(t) => {
                let secs = t.elapsed().as_secs();
                if !asking && !matches!(self.act, Some((Act::Alarm { .. } | Act::Rec { .. } | Act::RecLong { .. } | Act::Offer { .. } | Act::Trim { .. } | Act::Remind { .. }, _))) {
                    self.act = Some((Act::Voice { secs }, Instant::now() + Duration::from_secs(24 * 3600)));
                    self.dirty = true;
                }
            }
            None => {
                if matches!(self.act, Some((Act::Voice { .. }, _))) {
                    self.act = None;
                }
            }
        }
    }

    /// Fold the island away and cover its monitor with the region picker.
    /// Capture & annotate, or the color loupe: hide the island, then freeze the screen.
    fn start_snap(&mut self, mode: snap::Mode) {
        if select::active() || snap::active() {
            return;
        }
        self.open = false;
        self.dirty = true;
        self.snap_at = Some((Instant::now() + Duration::from_millis(150), mode));
    }

    fn pick_region(&mut self, p: select::Purpose) {
        if select::active() {
            return;
        }
        self.open = false;
        self.dirty = true;
        self.pick_mon = self.mon_rect;
        select::open(self.mon_rect, p);
    }

    /// Files from the tray menu: onto the shelf, and to every phone with mig open. With no phone
    /// connected they wait on the shelf, and the Phone page shows how to connect one.
    fn send_to_phone(&mut self, files: Vec<String>) {
        if files.is_empty() {
            return;
        }
        for f in files.iter().rev() {
            shelf::keep(f.clone());
        }
        let n = files.len();
        let ids: Vec<u32> = shelf::items().iter().filter(|i| files.contains(&i.path)).map(|i| i.id).collect();
        let sent = ids.iter().filter(|id| remote::push(**id)).count();
        self.user_hidden = false;
        if sent > 0 {
            self.show(Act::Info {
                icon: '', // phone
                label: tr("Sent to the phone", "Đã gửi sang điện thoại").into(),
                state: format!("{n} {}", tr("files", "tệp")),
                on: true,
            });
        } else {
            // no phone yet: show how to connect one, the files wait on the shelf
            self.open = true;
            self.tab = panel::T_PHONE;
            self.show(Act::Info {
                icon: '',
                label: tr("Open mig on the phone", "Mở mig trên điện thoại").into(),
                state: format!("{n} {} {}", tr("files", "tệp"), tr("wait on the shelf", "đang chờ trên kệ")),
                on: false,
            });
        }
        self.dirty = true;
    }

    /// A tool tile of the wide Home page (panel::home::TOOLS).
    fn home_tool(&mut self, t: u8) {
        match t {
            0 => self.start_snap(snap::Mode::Shot),
            1 => {
                self.open = false;
                self.shot_at = Some(Instant::now() + Duration::from_millis(350));
            }
            2 => self.pick_region(select::Purpose::Text),
            13 => self.pick_region(select::Purpose::Translate),
            3 => {
                // make one: the QR list on the left, typing in its field (Enter shows the code)
                self.music.home_left = 3;
                reg::set_dword(reg::SETTINGS, "HomeLeft", 3);
                self.widget_edit(panel::home::QR_EDIT);
            }
            4 => self.start_snap(snap::Mode::Color),
            5 => {
                // the clipboard's text again, without its formatting
                let state = match clip::read_text(self.hwnd) {
                    Some(t) if !t.is_empty() && clip::write_text(self.hwnd, &t) => tr("Formatting removed", "Đã bỏ định dạng"),
                    _ => tr("No text on the clipboard", "Clipboard không có chữ"),
                };
                self.show(Act::Info { icon: '', label: tr("Plain text", "Chữ trơn").into(), state: state.into(), on: true });
            }
            6 => self.toggle_recording(false),
            8..=10 => self.tab = panel::T_WIDGET,
            11 => self.tab = panel::T_PHONE,
            panel::home::LOVE => self.tab = panel::T_LOVE,
            _ => {
                self.tab = panel::T_ASK;
                self.ask_focus_on();
            }
        }
    }

    /// What a click on the closed island does (set per mouse button in Settings → Buttons).
    fn skip_five(&self, ahead: bool) {
        if let Some(m) = self.info.lock().unwrap().media.as_ref().filter(|m| m.duration > 0.0) {
            let to = skip_position(m.position_now(), m.duration, ahead);
            let _ = self.cmd.send(MediaCmd::Seek(to));
        }
    }

    fn hide_lyrics(&mut self, hide: bool) {
        self.lyrics_hidden = hide;
        reg::set_bool("HideLyrics", hide);
        self.lyr_old.clear();
        self.lyr_at.0 = usize::MAX;
        self.last_key.clear();
        self.dirty = true;
    }

    /// The idle eyes as they should be drawn now.
    fn eyes(&self) -> Eyes {
        let now = Instant::now();
        let blink = if eyes::blinking() && now >= self.blink_at && matches!(self.eye_mood, Mood::Normal | Mood::Tired) {
            eyes::blink_curve(now.saturating_duration_since(self.blink_at).as_secs_f32() / eyes::blink_len().as_secs_f32())
        } else {
            0.0
        };
        let fx = now < self.happy_until && now >= self.happy_from;
        let mood = if fx { self.happy_kind } else { self.eye_mood };
        let t = now.saturating_duration_since(self.happy_from).as_secs_f32();
        let mut look = self.eye_look;
        if mood == Mood::Normal && eyes::bounce() {
            look.1 -= self.music_motion.lift * 0.5;
        }
        Eyes { look, blink, mood, charging: self.eye_charging, t }
    }

    /// Show a passing expression on the idle eyes for `ms`.
    fn emote(&mut self, mood: Mood, ms: u64) {
        let now = Instant::now();
        self.happy_kind = mood;
        self.happy_from = now;
        self.happy_until = now + Duration::from_millis(ms);
        if mood == Mood::Wave {
            self.waved_at = now;
        }
        self.dirty = true;
    }

    /// The liquid edge: on while music plays, on the closed island and the open Home tab,
    /// on the top edge and in the taskbar. The music keeps it rippling, the cursor near the
    /// edge pulls a drop out. 0: off, 1: rippling (`Motion::Bars`), 2: the cursor is pulling
    /// (every frame).
    fn step_liquid(&mut self, dt: f32, info: &SysInfo, eyes_on: bool) -> u8 {
        let demo = events::debug("ISLAND_LYRICS_DEMO").is_some();
        let playing = demo || info.media.as_ref().is_some_and(|m| m.playing);
        // the open panel keeps it on the music page only: the other pages are for work, and a
        // colored, moving edge under a list or a form only gets in the way
        let calm = (self.view == View::Square && self.tab != panel::T_HOME) || self.line_thin || self.nap;
        let visible = matches!(self.view, View::Pill | View::Square) && self.shown && !calm;
        let showing = playing && visible;
        // (a mode that asks for calm, or the battery: see modes.rs)
        let calm = modes::calm();
        let less = calm || sys::power_saving();
        let enabled = visible && self.liquid_pref > 0 && !calm;
        let reduced = sys::reduce_motion();
        let bounce = showing && !modes::calm() && eyes_on && eyes::bounce() && !reduced && self.eye_mood == Mood::Normal;
        let listen = (enabled && playing) || bounce;
        spectrum::want(listen);
        let bands = listen.then(spectrum::bands);
        let bass = bands.as_ref().filter(|_| bounce).map(|b| b[..4].iter().copied().fold(0.0f32, f32::max));
        self.music_motion.eyes(dt, bass);
        self.wave_amount = self.music_motion.wave(dt, enabled && playing, !enabled || reduced);
        let was_on = self.liquid_on;
        self.liquid_on = self.wave_amount > 0.0;
        self.dirty |= was_on && !self.liquid_on;
        self.fx_on = self.music.fx > 0 && showing && !less;
        if self.fx_on {
            self.meter.step(dt, audio::peak());
        }
        if !self.liquid_on {
            self.liquid.reset();
            return (self.fx_on || bounce || self.music_motion.lift > 0.0) as u8;
        }
        let (x, y, w, h) = self.shape();
        let (edge, dir) = self.liquid_edge((x, y, w, h));
        if dir != self.liquid_dir {
            self.liquid_dir = dir;
            self.liquid.reset();
        }
        // Fade the last waveform in place. A paused player no longer receives audio or pointer input.
        if !playing {
            return 1;
        }
        let r = self.liquid_r(h);
        let cursor = self.local_cursor().and_then(|(cx, cy)| {
            // how far past the edge, outward (inside the island counts as touching)
            let d = (cy - edge) * dir;
            let inside_x = cx > x - 12.0 && cx < x + w + 12.0;
            (inside_x && d > -h && d < 90.0).then(|| (wave::along(cx - x, w, r), 1.0 - d.max(0.0) / 90.0))
        });
        // Debug: the lyrics demo also sweeps a make-believe cursor across, to watch the drop
        let cursor = if demo && events::debug("ISLAND_DEMO_CURSOR").is_some() { Some((0.5 + 0.45 * (self.start.elapsed().as_secs_f32() * 0.7).sin(), 1.0)) } else { cursor };
        let level = audio::peak();
        self.liquid.step(dt, &wave::Pull { cursor, level, width: wave::perimeter(w, r), amount: self.liquid_pref, bands });
        // full frame rate only for the cursor's drop (and while it swings back); the music alone
        // ripples at 30 fps, however deep (it was 60 at the "lots" level, where it ran deep)
        if cursor.is_some() {
            self.liquid_touch = Some(Instant::now());
        }
        let swinging = self.liquid_touch.is_some_and(|t| t.elapsed() < Duration::from_millis(1500)) && self.liquid.pulled();
        if cursor.is_some() || swinging { 2 } else { 1 }
    }

    /// Where along the edge the liquid starts and ends: past the bottom corners (the card
    /// lifted off the taskbar has smaller ones than the notch).
    fn liquid_rb(&self, h: f32) -> f32 {
        if self.taskbar && self.view == View::Square { extras::radius(CARD_RADIUS).min(h / 2.0) - 4.0 } else { liquid_corner(h) }
    }

    /// The island's corner radius where the liquid edge is: the wave runs round those corners too.
    fn liquid_r(&self, h: f32) -> f32 {
        if self.taskbar {
            if self.view == View::Square { extras::radius(CARD_RADIUS).min(h / 2.0) } else { (h / 2.0).min(SQUARE_RADIUS) }
        } else {
            match theme::skin() {
                theme::SKIN_FLOAT => (h / 2.0).min(extras::radius(30.0)),
                theme::SKIN_TAB => liquid_corner(h).min(8.0),
                _ => liquid_corner(h),
            }
        }
    }

    /// Taskbar mode: the open panel stands on the taskbar (rather than floating as a card).
    fn tb_standing(&self) -> bool {
        self.taskbar && self.tb_color.is_some() && !self.tb_card()
    }

    /// Where the liquid hangs: the bottom edge, dripping down; the pill sitting in the taskbar
    /// has the taskbar under it, so there it rises from the top edge.
    fn liquid_edge(&self, (_, y, _, h): (f32, f32, f32, f32)) -> (f32, f32) {
        // the pill in the taskbar, and the panel standing on it, have the taskbar under them
        if self.taskbar && (self.view != View::Square || self.tb_standing()) { (y, -1.0) } else { (y + h, 1.0) }
    }

    /// Eyes: pick a mood, ease toward the cursor, blink now and then. True while they move
    /// (or a blink is about to start), so the frame loop runs at the display rate.
    fn step_eyes(&mut self, dt: f32, info: &SysInfo) -> bool {
        let now = Instant::now();
        let idle = sys::idle_secs();
        let night = (0..5).contains(&sys::local_hour());
        self.eye_charging = info.battery.is_some_and(|b| b.charging);
        let was_asleep = self.eye_mood == Mood::Sleep;
        self.eye_mood = if idle > 180 || (night && idle > 20) {
            Mood::Sleep
        } else if info.battery.is_some_and(|b| b.percent <= 20 && !b.charging) {
            Mood::Tired
        } else {
            Mood::Normal
        };
        if self.eye_mood == Mood::Sleep {
            self.eye_look = (0.0, 0.0);
            return false;
        }
        // hello again: waking up, or the cursor dropping by the closed island now and then
        let dropped_by = !self.open && self.cursor_over(0.0) && now.duration_since(self.waved_at) > Duration::from_secs(60);
        if (was_asleep || dropped_by) && now >= self.happy_until {
            self.emote(Mood::Wave, 2600);
        }
        // a waving hand or beating hearts keep the frames coming
        let fx_moving = now < self.happy_until && self.happy_kind.moving();
        let (x, y, _, h) = self.shape();
        let (ox, oy) = self.origin();
        let s = self.canvas.scale;
        let target = sys::cursor_pos().map_or((0.0, 0.0), |(cx, cy)| {
            let dx = (cx - ox) as f32 / s - (x + 30.0);
            let dy = (cy - oy) as f32 / s - (y + h / 2.0);
            ((dx / 250.0).clamp(-1.0, 1.0), (dy / 150.0).clamp(-1.0, 1.0))
        });
        let k = (dt * eyes::follow_rate()).min(1.0);
        let old = self.eye_look;
        self.eye_look.0 += (target.0 - old.0) * k;
        self.eye_look.1 += (target.1 - old.1) * k;
        let moving = (self.eye_look.0 - target.0).abs() > 0.01 || (self.eye_look.1 - target.1).abs() > 0.01;
        if !eyes::blinking() {
            return fx_moving || moving;
        }
        if now >= self.blink_at + eyes::blink_len() {
            // next blink after a while (how long: the "Blinks" setting); now and then a double blink
            let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
            self.blink_at = now + eyes::blink_gap(n);
        }
        // wake a little early so the blink starts on its first frame
        fx_moving || moving || (now + Duration::from_millis(80) >= self.blink_at && now < self.blink_at + eyes::blink_len())
    }

    /// Taskbar mode: read the taskbar just below its top edge across the whole monitor; keep the
    /// row (for the panel's edge, column by column) and its median under the island.
    fn sample_taskbar_color(&mut self) {
        let r = self.mon_rect;
        let s = self.canvas.scale;
        let y = r.bottom - (self.tb_h * s) as i32 + (4.0 * s) as i32;
        let Some(row) = (unsafe { read_row(r.left, y, r.right - r.left) }) else { return };
        let pw = self.canvas.pm.width() as usize;
        let a = ((self.home.0 + self.nudge_px - r.left).max(0) as usize).min(row.len());
        let b = (a + pw).min(row.len());
        let col = median_rgb(&row[a..b]);
        // a light taskbar gets dark content on the closed island, and the floating card for the panel
        let light = col.is_some_and(|c| (c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10 >= 120);
        // a see-through taskbar (TranslucentTB clear / blur): the desktop just above runs on into it
        let above = unsafe { read_row(r.left, r.bottom - (self.tb_h * s) as i32 - (3.0 * s) as i32, r.right - r.left) };
        // TranslucentTB running: see-through whatever lies behind (a window behind a blurred
        // taskbar reads as one color, and a light one made the island light for a moment)
        if self.tb_ttb.1.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            self.tb_ttb = (usage::process_running("TranslucentTB.exe"), Some(Instant::now()));
        }
        let clear = self.tb_ttb.0 || see_through(&row, above.as_deref().unwrap_or(&[]));
        if col != self.tb_color || light != self.tb_light || clear != self.tb_clear || row != self.tb_row {
            self.dirty = true;
        }
        self.tb_color = col;
        self.tb_light = light;
        self.tb_clear = clear;
        self.tb_row = row;
        self.tb_row_x0 = r.left;
    }

    /// Taskbar mode: the open panel is a floating card instead of growing out of the taskbar,
    /// because the taskbar is light. A see-through one (TranslucentTB) still has the panel
    /// standing on it, dark, its feet curving into the taskbar's top edge.
    fn tb_card(&self) -> bool {
        // through a see-through taskbar "light" is only what lies behind it (a window, the wallpaper)
        self.tb_light && !self.tb_clear
    }

    /// The taskbar color under logical x of the window, from the last sampled row.
    fn tb_at(&self, xl: f32) -> Option<Rgb> {
        let abs = self.home.0 + self.nudge_px + (xl * self.canvas.scale) as i32;
        self.tb_row.get(usize::try_from(abs - self.tb_row_x0).ok()?).copied()
    }

    /// Show or hide the island, fading and sliding: in at start and whenever it comes back, out
    /// when hidden from the tray or quitting. A full-screen game or a screenshot hides it at
    /// once (it must be gone in that very frame). True while it is still moving.
    fn step_appear(&mut self, dt: f32) -> bool {
        let at_once = self.fs_hidden || self.shot_at.is_some() || self.snap_at.is_some() || snap::active();
        if at_once {
            self.appear = 0.0;
            self.set_shown(false);
            return false;
        }
        let want = !self.user_hidden && !self.quitting;
        if want {
            self.set_shown(true);
            if self.appear < 1.0 {
                self.appear = (self.appear + dt / APPEAR_IN).min(1.0);
                return true;
            }
            false
        } else if self.appear > 0.0 {
            self.appear = (self.appear - dt / APPEAR_OUT).max(0.0);
            true
        } else {
            self.set_shown(false);
            false
        }
    }

    /// Quit softly: fade out first, then close the window (see `tick`).
    fn quit(&mut self) {
        self.quitting = true;
        self.open = false;
    }

    fn set_shown(&mut self, show: bool) {
        if show != self.shown {
            self.shown = show;
            if show {
                // the window still holds its last picture at the last fade: start from invisible
                self.fresh.set(true);
                self.push();
            }
            unsafe {
                let _ = ShowWindow(self.hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
            }
            self.last_key.clear();
        }
    }

    /// Over games the strip must never take clicks: make the whole window click-through.
    fn set_click_through(&mut self, on: bool) {
        if on != self.click_through {
            self.click_through = on;
            unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
                let t = WS_EX_TRANSPARENT.0 as isize;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { ex | t } else { ex & !t });
            }
        }
    }

    /// The canvas' top-left corner on the screen (physical px). Not the window's: the window
    /// is trimmed to what is drawn (see crop).
    /// While the island is dragged sideways: the same picture, put at the new place in one
    /// UpdateLayeredWindow, without remeasuring the monitor.
    fn slide_to_offset(&mut self) {
        let r = self.mon_rect;
        let s = self.canvas.scale;
        let pw = self.canvas.pm.width() as i32;
        let mon_w = (r.right - r.left) as f32 / s;
        let max_off = ((mon_w - MUSIC_WIDE.0) / 2.0 - 8.0).max(0.0);
        self.offset_x = self.offset_x.clamp(-max_off, max_off);
        self.home.0 = r.left + (r.right - r.left - pw) / 2 + (self.offset_x * s).round() as i32;
        self.fresh.set(true);
        self.push();
    }

    fn origin(&self) -> (i32, i32) {
        if self.greeting.is_some() && !self.taskbar {
            let r = self.mon_rect;
            return (r.left + (r.right - r.left - self.canvas.pm.width() as i32) / 2, r.top);
        }
        (self.home.0 + self.nudge_px, self.home.1)
    }

    /// The island's outline on screen (px): the settings panel grows out of it.
    fn island_screen(&self) -> RECT {
        let (ox, oy) = self.origin();
        let s = self.canvas.scale;
        let (x, y, w, h) = self.greeting_bounds().unwrap_or_else(|| self.shape());
        let px = |v: f32| (v * s).round() as i32;
        RECT { left: ox + px(x), top: oy + px(y), right: ox + px(x + w), bottom: oy + px(y + h) }
    }

    /// The global cursor in this window's logical coordinates.
    fn local_cursor(&self) -> Option<(f32, f32)> {
        let (ox, oy) = self.origin();
        let s = self.canvas.scale;
        sys::cursor_pos().map(|(x, y)| ((x - ox) as f32 / s, (y - oy) as f32 / s))
    }

    /// Is the global cursor over the island (with `pad` logical px around it)?
    fn cursor_over(&self, pad: f32) -> bool {
        self.local_cursor().is_some_and(|p| self.contains(p, pad))
    }

    /// Hold Ctrl with the cursor on the closed island: it fades and lets clicks through to
    /// what is behind it (browser tabs, close buttons) until the cursor moves away.
    fn update_peek(&mut self) {
        // (Ctrl on the island no longer fades it and lets clicks through: off for good)
        let peek = false
            && self.shown
            && !self.open
            && if self.peek { self.cursor_over(12.0) } else { sys::ctrl_down() && self.cursor_over(0.0) };
        if peek != self.peek {
            self.peek = peek;
            self.mouse = None; // no mouse messages reach us while click-through
            self.dirty = true;
        }
    }

    /// Screenshot: the island hides itself first, then grabs every monitor.
    fn take_shot(&mut self) {
        let grab = controls::capture_screen();
        let Some((w, h, px)) = grab else {
            events::emit(Event::Screenshot(false));
            return;
        };
        let copied = clip::write_image(self.hwnd, w, h, &px);
        std::thread::spawn(move || {
            let saved = controls::save_png(w, h, &px).is_some();
            events::emit(Event::Screenshot(saved || copied));
        });
    }

    /// Ask for lyrics when the track changes; returns the old / current / next lines and how
    /// far the roll between them has gone.
    fn lyric_lines(&mut self, info: &SysInfo) -> Option<panel::LyricView> {
        if self.lyrics_hidden {return None;}
        let (idx, cur, next) = self.lyric_now(info)?;
        if (idx, &cur) != (self.lyr_at.0, &self.lyr_at.1) {
            // a new line rolls in; on a fresh track nothing rolls away, the first line just rises
            self.lyr_old = if self.lyr_at.0 == usize::MAX { String::new() } else { std::mem::take(&mut self.lyr_at.1) };
            self.lyr_at = (idx, cur.clone(), self.clock.at);
            self.dirty = true;
        }
        Some(panel::LyricView { old: self.lyr_old.clone(), cur, next, p: self.lyric_p(), k: self.lyr_k, shift: self.lyr_shifts.get(&self.lyrics_key).copied().unwrap_or(0.0) as f32, jump: self.lyr_times != (None, None, None) })
    }

    /// This song's lyrics come `v` seconds sooner from now on (0: as they are).
    fn shift_lyrics(&mut self, v: f64) {
        let key = self.lyrics_key.clone();
        if v.abs() < 0.01 {
            self.lyr_shifts.remove(&key);
        } else {
            // (a video may open with a scene of half a minute)
            self.lyr_shifts.insert(key, (v.clamp(-60.0, 60.0) * 100.0).round() / 100.0);
        }
        // keep a hundred songs, this one among them
        let key = &self.lyrics_key;
        let all: Vec<String> = self.lyr_shifts.get_key_value(key).into_iter().chain(self.lyr_shifts.iter().filter(|s| s.0 != key)).take(100).map(|(k, v)| format!("{k}\t{v}")).collect();
        reg::set_string("LyricShift", &all.join("\n"));
    }

    /// The line Discord gets: a little ahead, so friends see it as it is sung.
    fn lyric_ahead(&mut self, info: &SysInfo) -> Option<String> {
        self.lyric_now(info)?; // (asks for the lyrics of a new song)
        let pos = info.media.as_ref()?.position_now() + self.lyr_shifts.get(&self.lyrics_key).copied().unwrap_or(0.0);
        let all = self.lyrics.lock().unwrap();
        let l = all.as_ref().filter(|l| l.key == self.lyrics_key)?;
        lyrics::line_at(&l.lines, pos + discord::AHEAD).map(|i| l.lines[i].1.clone())
    }

    /// How far the lyric roll has gone: eased 0..1 over LYRIC_ROLL.
    fn lyric_p(&self) -> f32 {
        let t = (self.clock.at.saturating_duration_since(self.lyr_at.2).as_secs_f32() / LYRIC_ROLL).min(1.0);
        1.0 - (1.0 - t).powi(3)
    }

    /// The lyric line playing now: (index, text, next text). Index usize::MAX - 1 before the first line.
    fn lyric_now(&mut self, info: &SysInfo) -> Option<(usize, String, String)> {
        if info.media.as_ref().is_some_and(sys::Media::is_tiktok) {
            self.lyr_at.0 = usize::MAX;
            self.lyr_times = (None, None, None);
            self.lyr_k = 1.0;
            return None;
        }
        // Debug: env ISLAND_LYRICS_DEMO=1 makes up a line every 2 s (to watch the roll)
        if events::debug("ISLAND_LYRICS_DEMO").is_some() {
            let i = (self.start.elapsed().as_secs() / 2) as usize;
            let line = |i: usize| format!("{} {} {}", tr("Line", "Dòng lời thứ"), i + 1, tr("of the song that is playing", "của bài hát đang phát"));
            // make-believe times (a line every 2 s), so a click on a line can be tried
            self.lyr_times = (i.checked_sub(1).map(|j| 2.0 * j as f64), Some(2.0 * i as f64), Some(2.0 * (i + 1) as f64));
            self.lyr_k = (self.start.elapsed().as_secs_f32() % 2.0 / 1.8).min(1.0);
            return Some((i, line(i), line(i + 1)));
        }
        let m = info.media.as_ref()?;
        let key = format!("{}\u{1}{}", m.title, m.artist);
        if key != self.lyrics_key {
            self.lyrics_key = key.clone();
            let _ = self.lyrics_tx.send(lyrics::Request {
                key: key.clone(),
                title: m.title.clone(),
                artist: m.artist.clone(),
                duration: m.duration,
            });
        }
        let guard = self.lyrics.lock().unwrap();
        let Some(l) = guard.as_ref().filter(|l| l.key == key) else {
            drop(guard);
            self.lyr_at = (usize::MAX, String::new(), Instant::now());
            self.lyr_times = (None, None, None);
            return None;
        };
        let shift = self.lyr_shifts.get(&key).copied().unwrap_or(0.0);
        let pos = m.position_now() + shift;
        match lyrics::line_at(&l.lines, pos) {
            Some(i) => {
                // where each shown line starts, for a click on it
                self.lyr_times = (i.checked_sub(1).map(|j| l.lines[j].0), Some(l.lines[i].0), l.lines.get(i + 1).map(|x| x.0));
                let cur = l.lines[i].1.clone();
                let next = l.lines.get(i + 1).map(|x| x.1.clone()).unwrap_or_default();
                self.lyr_k = l.words.get(i).and_then(|w| lyrics::sung_words(w, pos)).unwrap_or_else(|| sung(&l.lines[i].1, l.lines[i].0, l.lines.get(i + 1).map(|x| x.0), pos));
                Some((i, if cur.is_empty() { "♪".into() } else { cur }, next))
            }
            None => {
                self.lyr_times = (None, None, l.lines.first().map(|x| x.0));
                Some((usize::MAX - 1, "♪".into(), l.lines.first().map(|x| x.1.clone()).unwrap_or_default()))
            }
        }
        .filter(|_| !l.lines.is_empty())
    }

}

// ---------------------------------------------------------------- drawing

/// Show the island in screenshots, recordings and screen sharing, or keep it out (Windows 10 2004+).
fn set_capture(hwnd: HWND, show: bool) {
    let show = show && !extras::private();
    unsafe {
        let _ = SetWindowDisplayAffinity(hwnd, if show { WDA_NONE } else { WDA_EXCLUDEFROMCAPTURE });
    }
}

/// Taskbar mode: one row of screen pixels (physical) starting at (x0, y), `w` wide. The island is
/// excluded from capture, so this shows the taskbar behind it.
unsafe fn read_row(x0: i32, y: i32, w: i32) -> Option<Vec<Rgb>> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let out = match sys::bitmap(Some(mem), w, 1) {
            Some((bmp, bits)) => {
                let old = SelectObject(mem, bmp.into());
                let ok = BitBlt(mem, 0, 0, w, 1, Some(screen), x0, y, SRCCOPY).is_ok();
                let px = std::slice::from_raw_parts(bits as *const u8, w as usize * 4);
                let row = px.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect();
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                ok.then_some(row)
            }
            None => None,
        };
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}

/// Whether a taskbar row shows the wallpaper through it (TranslucentTB and the like) rather
/// than a solid surface: it mostly matches the desktop row just above it, or it is not one
/// even color. A solid taskbar (Windows' own, or TranslucentTB on opaque / normal) is.
fn see_through(row: &[Rgb], above: &[Rgb]) -> bool {
    let near = |a: &Rgb, b: &Rgb, d: i32| a.iter().zip(b).all(|(x, y)| (*x as i32 - *y as i32).abs() <= d);
    if row.len() < 16 {
        return false;
    }
    if above.len() == row.len() {
        let same = row.iter().zip(above).filter(|(a, b)| near(a, b, 10)).count();
        if same * 2 >= row.len() {
            return true;
        }
    }
    let Some(mid) = median_rgb(row) else { return false };
    let even = row.iter().filter(|p| near(p, &mid, 12)).count();
    even * 10 < row.len() * 8
}

/// Per-channel median, so a stray icon pixel does not tint the result.
fn median_rgb(px: &[Rgb]) -> Option<Rgb> {
    if px.is_empty() {
        return None;
    }
    let mut out = [0u8; 3];
    for (ch, o) in out.iter_mut().enumerate() {
        let mut v: Vec<u8> = px.iter().map(|p| p[ch]).collect();
        v.sort_unstable();
        *o = v[v.len() / 2];
    }
    Some(out)
}

fn skip_position(pos:f64,duration:f64,ahead:bool)->f64 {
    (pos+if ahead {5.}else{-5.}).clamp(0.,duration.max(0.))
}
#[test]
fn skip_five_seconds_within_track() {
    assert_eq!(skip_position(24.,60.,false),19.);
    assert_eq!(skip_position(24.,60.,true),29.);
    assert_eq!(skip_position(2.,60.,false),0.);
    assert_eq!(skip_position(0.2,0.4,true),0.4);
}
fn mmss(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn lang_name(lang: u16) -> (String, String) {
    match lang & 0x3ff {
        0x2a => ("VI".into(), "Tiếng Việt".into()),
        0x09 => ("EN".into(), "English".into()),
        0x11 => ("JA".into(), "日本語".into()),
        0x12 => ("KO".into(), "한국어".into()),
        0x04 => ("ZH".into(), "中文".into()),
        0x0c => ("FR".into(), "Français".into()),
        0x07 => ("DE".into(), "Deutsch".into()),
        _ => (format!("{lang:04X}"), tr("Keyboard", "Bàn phím").into()),
    }
}

// ---------------------------------------------------------------- win32 plumbing

#[test]
fn capture_overlay_matching() {
    assert!(is_region_picker(r"C:\Apps\ShareX.exe"));
    assert!(is_region_picker("snippingtool.EXE"));
    assert!(!is_region_picker("other-sharex.exe"));
    assert!(!is_region_picker("game.exe"));
    let style = island_window_style();
    assert!(style.contains(WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TOPMOST));
    assert!(!style.contains(WS_EX_NOACTIVATE));
    assert_eq!(wndproc(HWND::default(), WM_MOUSEACTIVATE, WPARAM(0), LPARAM(0)).0, MA_NOACTIVATE as isize);
}

unsafe fn make_dib(dc: HDC, canvas: &Canvas) -> Option<(HBITMAP, *mut u8)> {
    unsafe { sys::bitmap(Some(dc), canvas.pm.width() as i32, canvas.pm.height() as i32) }
}

/// Debug: with env ISLAND_FRAMELOG=<file>, append the frame intervals (ms) of each animation.
fn frame_log(moving: bool) {
    thread_local! {
        static LOG: RefCell<(Option<String>, Vec<f32>, Option<Instant>)> =
            RefCell::new((std::env::var("ISLAND_FRAMELOG").ok(), Vec::new(), None));
    }
    LOG.with(|l| {
        let (path, frames, last) = &mut *l.borrow_mut();
        let Some(path) = path else { return };
        if moving {
            if let Some(t) = last {
                frames.push(t.elapsed().as_secs_f32() * 1000.0);
            }
            *last = Some(Instant::now());
        } else if !frames.is_empty() {
            let line = frames.iter().map(|f| format!("{f:.1}")).collect::<Vec<_>>().join(" ");
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&*path) {
                let _ = writeln!(f, "{line}");
            }
            frames.clear();
            *last = None;
        } else {
            *last = None;
        }
    });
}

/// The tab-bar order saved as "0,1,2,3,4"; groups added since it was saved go at the end, and
/// anything else that isn't every group once is the default.
fn load_tab_order() -> [u8; panel::GROUPS] {
    // by default Widgets (with the sun) come third, right after Home and Weather
    let mut order: [u8; panel::GROUPS] = panel::DEFAULT_ORDER;
    if let Some(s) = reg::get_string("TabOrder") {
        let mut v: Vec<u8> = s.split(',').filter_map(|n| n.trim().parse().ok()).filter(|g| (*g as usize) < panel::GROUPS).collect();
        for g in 0..panel::GROUPS as u8 {
            if !v.contains(&g) {
                v.push(g);
            }
        }
        let mut seen = v.clone();
        seen.sort();
        if seen == std::array::from_fn::<u8, { panel::GROUPS }, _>(|i| i as u8) {
            order.copy_from_slice(&v);
        }
    }
    order
}

fn save_page_order(order: &[u8]) {
    reg::set_string("PageOrder", &order.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
}

/// Debug: with env ISLAND_SNAP=<file.png>, save what the island shows after every redraw
/// (so the file always holds the last frame, also the one an animation settles on).
/// A `{n}` in the name numbers the frames instead of overwriting one file; "-" saves none.
fn snap(c: &Canvas) {
    thread_local! {
        static PATH: Option<String> = std::env::var("ISLAND_SNAP").ok();
    }
    PATH.with(|p| {
        // ("-": run beside the installed one without saving any, to measure it)
        if let Some(path) = p.as_ref().filter(|p| *p != "-") {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = c.pm.save_png(path.replace("{n}", &format!("{n:05}")));
        }
    });
}

/// Debug: with env ISLAND_DEMO=1, cycle through every activity (for testing / screenshots).
fn spawn_demo() {
    // Debug: env ISLAND_CLIP=<video> acts as if that recording just ended (its tray card)
    if let Ok(p) = std::env::var("ISLAND_CLIP") {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            events::emit(Event::Recorded(Some(p)));
        });
    }
    if std::env::var("ISLAND_DEMO").is_err() {
        return;
    }
    std::thread::spawn(|| {
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        wait(1500);
        loop {
            events::emit(Event::BtLow { name: "WH-1000XM4".into(), percent: 15 });
            wait(3500);
            for l in [0.3f32, 0.45, 0.6] {
                events::emit(Event::Volume { level: l, muted: false });
                wait(250);
            }
            wait(2000);
            events::emit(Event::AudioDevice("Headphones (AirPods Pro)".into()));
            wait(2800);
            events::emit(Event::Power { charging: true, percent: 76 });
            wait(2800);
            events::emit(Event::Notification {
                app: "Discord".into(),
                title: "minh".into(),
                body: "ê tối nay leo rank không? 5 người rồi đó".into(),
                icon: None,
                aumid: String::new(),
            });
            wait(5200);
        }
    });
}

/// Moves each hover highlight toward on (`target`, under the cursor) or off. True while any moves.
fn step_fx(fx: &mut Vec<(Hit, f32)>, target: Option<Hit>, dt: f32) -> bool {
    if let Some(t) = target {
        if !fx.iter().any(|f| f.0 == t) {
            fx.push((t, 0.0));
        }
    }
    let mut moving = false;
    for f in fx.iter_mut() {
        let (goal, speed) = if Some(f.0) == target { (1.0, 1.0 / 0.12) } else { (0.0, 1.0 / 0.24) };
        if f.1 != goal {
            f.1 = if goal > f.1 { (f.1 + dt * speed).min(1.0) } else { (f.1 - dt * speed).max(0.0) };
            moving = true;
        }
    }
    fx.retain(|f| f.1 > 0.0 || Some(f.0) == target);
    moving
}

fn with_app(f: impl FnOnce(&mut App)) {
    // try_with: while the thread ends, windows still get messages after APP is gone
    let _ = APP.try_with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(app) = b.as_mut() {
                f(app);
            }
        }
    });
}

// ShareX 21 skips top-level windows with both TOOLWINDOW and NOACTIVATE.
// Keep TOOLWINDOW for Alt+Tab. Show without activation, and reject implicit
// activation on click. Text fields still request focus explicitly.
fn island_window_style() -> WINDOW_EX_STYLE {
    WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => with_app(|a| {
            // client coordinates start at the trimmed window's corner, not the canvas'
            let (cx, cy) = a.crop.get();
            let x = ((lp.0 & 0xffff) as i16 as i32 + cx) as f32 / a.canvas.scale;
            let y = (((lp.0 >> 16) & 0xffff) as i16 as i32 + cy) as f32 / a.canvas.scale;
            if a.mouse.is_none() {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                unsafe { TrackMouseEvent(&mut tme).ok() };
            }
            a.on_move((x, y));
        }),
        WM_MOUSELEAVE => with_app(|a| {
            if a.dragging.is_none() {
                a.mouse = None;
                a.dirty = true;
            }
        }),
        WM_GETOBJECT => {
            if let Some(r) = reader::on_ask(hwnd, wp, lp) {
                return r;
            }
        }
        reader::WM_READER => with_app(|a| a.reader_press(wp.0 as i32, false)),
        WM_CHAR => if let Some(ch) = app_typing::whole_char(wp.0 as u32) { with_app(|a| a.on_char(ch)) },
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut taken = false;
            with_app(|a| taken = a.on_key(wp.0 as u32));
            if taken {
                return LRESULT(0);
            }
        }
        // files from `mig.exe --convert` (Explorer's right-click entry)
        WM_COPYDATA => {
            let data = unsafe { &*(lp.0 as *const windows::Win32::System::DataExchange::COPYDATASTRUCT) };
            if data.dwData == COPY_CONVERT && !data.lpData.is_null() {
                let units = unsafe { std::slice::from_raw_parts(data.lpData as *const u16, data.cbData as usize / 2) };
                let files: Vec<String> =
                    String::from_utf16_lossy(units).split('\n').filter(|f| (convert::is_image(f) || convert::is_media(f) || convert::is_pdf(f)) && std::path::Path::new(f).is_file()).map(String::from).collect();
                if !files.is_empty() {
                    with_app(|a| a.open_converter(files));
                }
                return LRESULT(1);
            }
            // a drag over the drop helper's zone (an elevated island's drags come that way)
            if data.dwData == shelf::COPY_DRAG && !data.lpData.is_null() {
                let units = unsafe { std::slice::from_raw_parts(data.lpData as *const u16, data.cbData as usize / 2) };
                if let Some(what) = shelf::from_helper(units) {
                    with_app(|a| a.on_drag(what));
                }
                return LRESULT(1);
            }
            if data.dwData == COPY_QUIT {
                with_app(|a| a.quit());
                return LRESULT(1);
            }
        }
        // Alt + a letter: the island has no menu for it, so no "ding"
        WM_SYSCHAR => return LRESULT(0),
        WM_MBUTTONUP => with_app(|a| a.on_other_click(keys::MIDDLE)),
        WM_RBUTTONUP => with_app(|a| a.on_other_click(keys::RIGHT)),
        WM_HOTKEY => with_app(|a| {
            if let Some(shortcut) = keys::shortcut_for_message(wp.0, a.hk_edit.is_some(), keys::hotkey) {
                a.run_shortcut(shortcut);
            }
        }),
        WM_KILLFOCUS => with_app(|a| a.ask_blur()),
        WM_MOUSEWHEEL => with_app(|a| a.on_wheel((wp.0 >> 16) as u16 as i16)),
        WM_LBUTTONDOWN => with_app(|a| a.on_down()),
        WM_LBUTTONUP => with_app(|a| a.on_up()),
        WM_CAPTURECHANGED => with_app(|a| {
            if let Some((_, _, moved)) = a.home_layout.drag.take() {
                if moved { a.home_layout.save(); }
                a.press = None;
            }
            if let Some((chip @ (Hit::Tab(_) | Hit::WCard(..)), _, moved)) = a.chip_drag {
                if moved && matches!(chip, Hit::Tab(_)) { save_page_order(&a.page_order); }
                a.chip_drag = None;
                a.press = None;
                a.dirty = true;
            }
            // our own ReleaseCapture in on_up comes here too, after `moving` was taken
            if a.moving.take().is_some_and(|m| m.3) {
                a.save_offset();
            }
            a.dragging = None;
            a.vol_drag = None;
        }),
        WM_CLIPBOARDUPDATE => with_app(|a| a.on_clipboard()),
        shelf::WM_SHELF => with_app(|a| a.on_drag(wp.0)),
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
            return LRESULT(1);
        }
        tray::WM_TRAY => {
            let m = (lp.0 & 0xffff) as u32;
            if m == WM_RBUTTONUP {
                with_app(|a| a.tray_menu());
            } else if m == WM_LBUTTONUP {
                with_app(|a| a.user_hidden = !a.user_hidden);
            }
            return LRESULT(0);
        }
        WM_DEVICECHANGE => {
            with_app(|a| a.on_device_change(wp, lp));
            return LRESULT(1);
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => with_app(|a| {
            // "Animation effects" may have been switched
            sys::refresh_motion();
            if let Some(sw) = a.sw.as_mut() { sw.place(); sw.dirty = true; }
            a.replace()
        }),
        // Windows is closing. Turned off (not signed out, nor mig closed for an
        // update), it drops the waiting shutdown;
        // with Fast Startup the uptime goes on counting, so that can't tell later.
        WM_ENDSESSION if wp.0 != 0 => {
            usage::flush();
            if lp.0 as u32 & (ENDSESSION_LOGOFF | ENDSESSION_CLOSEAPP) == 0 {
                reg::set_string("ShutdownAt", "");
            }
        }
        WM_DESTROY => {
            reader::closed(hwnd);
            usage::flush();
            tray::remove(hwnd);
            unsafe { PostQuitMessage(0) };
        }
        _ => {
            let mut handled = false;
            with_app(|a| {
                if msg == a.msg_mingkey && msg != 0 {
                    a.on_mingkey(wp.0 != 0);
                    handled = true;
                } else if msg == a.msg_taskbar && msg != 0 {
                    tray::add(hwnd); // Explorer restarted: put the tray icon back
                    handled = true;
                }
            });
            if handled {
                return LRESULT(0);
            }
        }
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// WM_COPYDATA tag for files to convert ("MIGC").
const COPY_CONVERT: usize = 0x4D49_4743;
/// WM_COPYDATA tag asking the island to quit ("MIGQ"): `mig.exe --quit`, e.g. to replace the exe
/// while it runs as admin (a normal process can neither close nor kill it then).
const COPY_QUIT: usize = 0x4D49_4751;

/// `mig.exe --quit`: ask the running island to quit and wait until it has (exit code 0), or
/// give up after 6 s (1). Nothing running: 0.
fn quit_running() -> i32 {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let find = || unsafe { FindWindowW(w!("RustDynamicIsland"), None).ok() };
    let Some(hwnd) = find() else { return 0 };
    let data = COPYDATASTRUCT { dwData: COPY_QUIT, cbData: 0, lpData: std::ptr::null_mut() };
    unsafe {
        let _ = SendMessageW(hwnd, WM_COPYDATA, Some(WPARAM(0)), Some(LPARAM(&data as *const _ as isize)));
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(6) {
        if find().is_none() {
            // the window is gone; give the process (and its crash watcher) a moment to end
            std::thread::sleep(Duration::from_millis(500));
            return 0;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    1
}

/// Send files to the running island's converter (starting mig first if it isn't running).
fn send_to_converter(files: &[String]) {
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    let files: Vec<String> = files.iter().filter(|f| !f.is_empty()).cloned().collect();
    if files.is_empty() {
        return;
    }
    let find = || unsafe { FindWindowW(w!("RustDynamicIsland"), None).ok() };
    let mut hwnd = find();
    if hwnd.is_none() {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
        }
        let start = Instant::now();
        while hwnd.is_none() && start.elapsed() < Duration::from_secs(8) {
            std::thread::sleep(Duration::from_millis(100));
            hwnd = find();
        }
        // let the new island finish starting up
        std::thread::sleep(Duration::from_millis(400));
    }
    let Some(hwnd) = hwnd else { return };
    let text: Vec<u16> = files.join("\n").encode_utf16().collect();
    let data = COPYDATASTRUCT { dwData: COPY_CONVERT, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
    unsafe {
        let _ = SendMessageW(hwnd, WM_COPYDATA, Some(WPARAM(0)), Some(LPARAM(&data as *const _ as isize)));
    }
}

fn main() -> windows::core::Result<()> {
    // `mig.exe --write-icon assets\mig.ico`: export the app icon (used to build the exe's icon)
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--write-icon") {
        if let Some(path) = args.get(i + 1) {
            let _ = std::fs::write(path, draw::app_icon_ico());
        }
        return Ok(());
    }
    // `mig.exe --quit`: ask the running island to leave (installing over it, even when it runs as admin)
    if args.iter().any(|a| a == "--quit") {
        std::process::exit(quit_running());
    }
    // `mig.exe --convert <file>` (Explorer's right-click entry): hand the file to the island
    if let Some(i) = args.iter().position(|a| a == "--convert") {
        send_to_converter(&args[i + 1..]);
        return Ok(());
    }
    // `mig.exe --dropzone <island>`: takes drags for an elevated island (see shelf::helper_main)
    if shelf::helper_main(&args).is_some() {
        return Ok(());
    }
    // `mig.exe --vcam-install` / `--vcam-remove` (elevated, from the Mirror's switch): register
    // or remove the virtual camera, then leave
    if let Some(code) = vcam::run_if_asked(&args) {
        std::process::exit(code);
    }
    // a fresh start after switching "Restart after a crash": let the old mig leave first
    guard::wait_for_previous();
    // "Run as administrator": the elevated start makes its task; a normal start hands over
    if !args.iter().any(|a| a == "--island") && std::env::var_os("ISLAND_SNAP").is_none() {
        admin::setup_if_asked();
        if admin::hand_over() {
            return Ok(());
        }
    }
    // this process may only watch the island (and restart it after a crash)
    if !guard::island_or_watch() {
        return Ok(());
    }
    unsafe {
        // one island at a time. A mig handing over (a restart, switching admin on or off) is
        // still fading out for a moment: wait up to 3 s for it before giving up.
        let mut tries = 0;
        let _mutex = loop {
            let m = CreateMutexW(None, true, w!("Local\\RustDynamicIsland.SingleInstance"));
            // an elevated mig's mutex can't even be opened by a normal one: taken all the same
            let taken = matches!(&m, Err(e) if e.code() == windows::Win32::Foundation::E_ACCESSDENIED)
                || windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
            // (a debug snapshot run, ISLAND_SNAP, goes beside the running one)
            if std::env::var_os("ISLAND_SNAP").is_some() {
                break m.unwrap_or_default();
            }
            if !taken {
                break m?;
            }
            if let Ok(h) = m {
                let _ = windows::Win32::Foundation::CloseHandle(h);
            }
            tries += 1;
            if tries > 15 {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        // how the computer is used today (usage.json)
        let offscreen = ["ISLAND_SNAP","ISLAND_SW_SNAP","ISLAND_SETTINGS","ISLAND_OFFSCREEN"]
            .iter().all(|k|std::env::var_os(k).is_some());
        if !offscreen { usage::start(); discord::badge(); }

        i18n::set_vi(match reg::get_dword(reg::SETTINGS, "Language") {
            Some(v) => v == 1,
            None => i18n::system_is_vi(),
        });
        let _ = OleInitialize(None);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let hinst = GetModuleHandleW(None)?;
        let class = w!("RustDynamicIsland");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let canvas = Canvas::new(WIN_W, WIN_H, 1.0);
        let hwnd = CreateWindowExW(
            island_window_style(),
            class,
            w!("mig"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(hinst.into()),
            None,
        )?;
        // run as admin, the island would hear nothing from normal programs: let through what they
        // send on purpose (files to convert from Explorer's menu, `mig --quit`)
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
        let capture = reg::get_bool("ShowInCapture", true);
        set_capture(hwnd, capture);
        let dib_dc = CreateCompatibleDC(None);
        let (dib_bmp, dib_bits) = make_dib(dib_dc, &canvas).ok_or_else(windows::core::Error::from_thread)?;
        SelectObject(dib_dc, dib_bmp.into());

        let events_rx = events::init();
        events::set_wake_window(hwnd);
        eyes::load();
        extras::load_motion();
        theme::load();
        let notif_on = Arc::new(AtomicBool::new(reg::get_bool("ShowNotifications", true)));
        let (info,cmd,lyrics,lyrics_tx,weather) = if offscreen {
            (sys::Shared::default(),std::sync::mpsc::channel().0,lyrics::Shared::default(),
             std::sync::mpsc::channel().0,weather::Shared::default())
        } else {
            extras::watch_sharing();
            let (info, cmd) = sys::spawn();
            audio::spawn();
            quick::power_mode(); // (known by the time Controls opens: its row would push the tiles)
            spectrum::spawn();
            bt::spawn();
            ical::spawn();
            recent::start();
            progress::spawn();
            reg::migrate_autostart();
            taskbar::spawn();
            update::spawn();
            notify::spawn(notif_on.clone());
            spawn_demo();
            let (lyrics, lyrics_tx) = lyrics::spawn();
            let weather = weather::spawn();
            controls::spawn_brightness();
            (info,cmd,lyrics,lyrics_tx,weather)
        };

        let tab_order = load_tab_order();
        let page_order = panel::page_order(&tab_order, &reg::get_string("PageOrder").unwrap_or_default());
        let tab_hidden = reg::get_dword(reg::SETTINGS, "PageHidden")
            .unwrap_or_else(|| panel::expanded_hidden(reg::get_dword(reg::SETTINGS, "TabHidden").unwrap_or(0) as u8));
        let first_tab = if tab_hidden & (1 << panel::T_HOME) == 0 { panel::T_HOME }
            else { panel::page_list(&page_order, tab_hidden).first().copied().unwrap_or(panel::T_HOME) };
        let app = App {
            hwnd,
            info,
            cmd,
            events: events_rx,
            canvas,
            dib_dc,
            dib_bmp,
            dib_bits,
            w: Spring::new(PILL_IDLE_W),
            h: Spring::new(PILL_H),
            view: View::Pill,
            content_a: 1.0,
            lay_to: (0.0, 0.0, 0.0, 0.0),
            lay_view: View::Pill,
            lay_was: (0.0, 0.0, 0.0, 0.0),
            clock: vsync::Clock::new(),
            waited: vsync::Wait::Idle,
            start: Instant::now(),
            greeting: None,
            open: false,
            tab: first_tab,
            was_down: false,
            mouse: None,
            hits: Hits(Vec::new()),
            press: None,
            dragging: None,
            vol_drag: None,
            seek_drag: None,
            dirty: true,
            last_render: Instant::now(),
            last_key: String::new(),
            act: None,
            act_draw: None,
            caps: None,
            lang: None,
            user_hidden: false,
            fs_hidden: false,
            fs_game: false,
            drag: None,
            press_from: None,
            fs_cover: false,
            fs_popup: false,
            fs_line: false,
            line_seen: None,
            line_thin: false,
            nap: false,
            nap_used: Instant::now(),
            nap_seen: None,
            nap_swallow: false,
            nap_woke: None,
            fs_show: reg_lines("FsShowApps"),
            fs_seen: reg_lines("FsSeenApps"),
            games: Vec::new(),
            games_at: Instant::now() - Duration::from_secs(3600),
            click_through: false,
            peek: false,
            appear: 0.0,
            peek_k: 0.0,
            quitting: false,
            offset_x: {
                let key = if reg::get_bool("Taskbar", false) { "TaskbarX" } else { "IslandX" };
                reg::get_dword(reg::SETTINGS, key).map(|v| v as i32 as f32).unwrap_or(f32::NAN)
            },
            taskbar: reg::get_bool("Taskbar", false),
            lift: Spring::new(0.0),
            drop: Spring::new(0.0),
            switch: None,
            nudge: Spring::new(0.0),
            nudge_px: 0,
            crop: std::cell::Cell::new((0, 0)),
            crop_size: std::cell::Cell::new((1, 1)),
            fresh: std::cell::Cell::new(true),
            changed: std::cell::Cell::new((i32::MAX, 0)),
            pushed: std::cell::Cell::new(None),
            rows: (0, usize::MAX),
            rows_now: (0, usize::MAX),
            home: (0, 0),
            mon_rect: RECT::default(),
            tb_color: None,
            tb_light: false,
            tb_clear: false,
            tb_ttb: (false, None),
            tb_sampled: Instant::now() - Duration::from_secs(10),
            capture,
            mirror_private: false,
            ui_scale: reg::get_dword(reg::SETTINGS, "UiScale").unwrap_or(115).clamp(panel::SIZE_MIN, panel::SIZE_MAX) as f32 / 100.0,
            minimal: reg::get_bool("Minimal", false),
            drag_lock: reg::get_bool("DragLock", false),
            settings_page: 0,
            page_order,
            home_layout: panel::home::Layout::load("HomeSlots".into()),
            undo: undo::History::default(),
            tab_hidden,
            chip_drag: None,
            ctrl_order: keys::control_order(),
            ctrl_hidden: keys::control_hidden(),
            hk_edit: None,
            hk_fail: None,
            menu: None,
            last_page: panel::G_PAGES.map(|p| p[0]),
            line_w: None,
            alarms: std::array::from_fn(remind::Alarm::load),
            alarm_slot: 0,
            alarm_count: remind::load_count(),
            ringing_slot: 0,
            calendar_date: None,
            calendar_checked: None,
            pomodoro: 0,
            ringing: false,
            break_every: remind::break_every(),
            break_since: Instant::now(),
            nudges: [remind::WATER, remind::STAND].map(|k| (remind::nudge_every(k), Instant::now())),
            todos: remind::todos(),
            todo_text: String::new(),
            alarm_text: String::new(),
            hover_fx: Vec::new(),
            label_edit: false,
            tb_row: Vec::new(),
            tb_row_x0: 0,
            eye_look: (0.0, 0.0),
            blink_at: Instant::now() + Duration::from_secs(3),
            // hello: a wave when mig starts
            happy_until: Instant::now() + Duration::from_millis(2600),
            happy_kind: Mood::Wave,
            liquid: wave::Liquid::default(),
            liquid_on: false,
            lyr_times: (None, None, None),
            lyrics_hidden: reg::get_bool("HideLyrics",reg::get_bool("HideMusic",false)),
            // "Liquid" was an on / off switch before the levels came in
            liquid_pref: reg::get_dword(reg::SETTINGS, "LiquidLevel")
                .map_or(if reg::get_bool("Liquid", true) { 2 } else { 0 }, |v| (v as usize).min(wave::LEVELS - 1)),
            liquid_dir: 1.0,
            liquid_touch: None,
            music: {
                let g = |k: &str, n: usize| (reg::get_dword(reg::SETTINGS, k).unwrap_or(0) as usize).min(n - 1);
                let only = reg::get_bool("MusicOnly", false);
                sys::MUSIC_ONLY.store(only, Ordering::Relaxed);
                panel::MusicPrefs { only, fx: g("MusicFx", fx::COUNT), color: g("FxColor", 2), backdrop: g("Backdrop", backdrop::COUNT), file: reg::get_string("BackdropFile").unwrap_or_default(), files: backdrop::own_files(), extras: reg::get_dword(reg::SETTINGS, "LyricExtras").unwrap_or(0) as u8 & 7, home_wide: reg::get_bool("HomeWide", true), home_left: reg::get_dword(reg::SETTINGS, "HomeLeft").unwrap_or(0).min(3) as u8, big: true }
            },
            meter: fx::Meter::default(),
            fx_on: false,
            pick_rx: None,
            mirror_pick_rx: None,
            love_pick_rx: None,
            love_checked: None,
            love_in: Vec::new(),
            conv_rx: None,
            pin_rx: None,
            send_rx: None,
            shelf_pick_rx: None,
            sheet: None,
            peek_rx: None,
            peek_src: None,
            peek_scroll: 0.0,
            peek_shown: 0.0,
            peek_glide: false,
            peek_max: std::cell::Cell::new(0.0),
            peek_stack: Vec::new(),
            peek_zoom: 1.0,
            peek_pan: (0.5, 0.5),
            peek_zoom_shown: 1.0,
            peek_pan_shown: (0.5, 0.5),
            peek_anchor: None,
            peek_geom: std::cell::Cell::new([0.0; 6]),
            peek_drag: None,
            phone_zoom: false,
            peek_qr: None,
            peek_fixed: None,
            clip_query: String::new(),
            charts: false,
            clip_scroll: 0,
            clip_shown: 0.0,
            clip_glide: false,
            clip_max: std::cell::Cell::new(0),
            glass: None,
            bd_sprite: (String::new(), None),
            profiles: studio::Profiles::default(),
            artwork: music_motion::Artwork::default(),
            music_motion: music_motion::Motion::default(),
            wave_amount: 0.0,
            pill_side: None,
            happy_from: Instant::now(),
            waved_at: Instant::now(),
            eye_mood: Mood::Normal,
            eye_charging: false,
            ctrl_on: false,
            rec_prefs: record::prefs(),
            pick_mon: RECT::default(),
            rec_at: None,
            rec_told: 0,
            rec_card: false,
            hover_mode: reg::get_bool("HoverMode", false),
            hover_since: None,
            hover_opened: false,
            hover_left: None,
            tab_hover: None,
            tb_line: None,
            lyr_at: (usize::MAX, String::new(), Instant::now()),
            lyr_old: String::new(),
            lyr_k: 0.0,
            lyr_shifts: load_shifts(),
            timer: None,
            timer_len: timer_lengths(),
            shutdown_at: app_timers::waiting_shutdown(),
            shutdown_slept: app_timers::slept(),
            awake: None,
            todo_later: Vec::new(),
            rain_after: Instant::now() + Duration::from_secs(20),
            music_off: None,
            front: 0,
            disk_after: Instant::now() + Duration::from_secs(240),
            trimming: false,
            shutdown_ask: false,
            tip_page: None,
            shelf_nudge: None,
            update_nudge: false,
            // first run (no version saved yet): the tour; read before just_updated saves one
            tour: (reg::get_string("LastVersion").is_none() || std::env::var_os("ISLAND_FIRST_RUN").is_some()).then_some(0),
            reply: None,
            sw_trans: None,
            updated_from: update::just_updated(),
            updated_nudge: None,
            shelf_after: Instant::now() + Duration::from_secs(if std::env::var_os("ISLAND_SHELF_NUDGE").is_some() { 3 } else { 180 }),
            // debug: ISLAND_SHELF_FILTER=<n> opens the shelf on that filter
            shelf_selection: None,
            shelf_filter: std::env::var("ISLAND_SHELF_FILTER").ok().and_then(|v| v.parse().ok()).unwrap_or(shelf::FILTER_ALL),
            shelf_scroll: 0.0,
            shelf_shown: 0.0,
            shelf_glide: false,
            shelf_max: std::cell::Cell::new(0.0),
            tip_after: Instant::now() + Duration::from_secs(tips::FIRST_AFTER_SECS),
            w_pins: widgets::load_pins(),
            w_cities: widgets::load_cities(),
            w_note: widgets::load_note(),
            w_edit: None,
            w_text: String::new(),
            w_pinned: Vec::new(),
            w_left: 0,
            w_pinned_at: Instant::now(),
            w_page: 0,
            sw: None,
            sw_hwnd: None,
            sw_back: None,
            sw_fold: false,
            in_sw: false,
            sw_typing: false,
            set_query: String::new(),
            set_find: false,
            set_first: std::cell::Cell::new(None),
            set_flash: None,
            set_jump: None,
            w_right: true,
            extras: Default::default(),
            wheel_acc: 0,
            clip_wheel_at: None,
            pulled: false,
            progress_from: None,
            desk: workbench::Desk::load(),
            ask_text: String::new(),
            ask_answer: String::new(),
            tr_box: textbox::TextBox::default(),
            tr_pick: None,
            tr_out: String::new(),
            tr_from: String::new(),
            tr_sl: 0,
            tr_tl: if i18n::is_vi() { 1 } else { 2 },
            tr_due: None,
            tr_rx: None,
            ask_focus: false,
            wheel_vol: None,
            tb_h: 48.0,
            moving: None,
            pull: 0.0,
            shown: false,
            capture_overlay: false,
            fs_checked: Instant::now() - Duration::from_secs(1),
            fs_front: 0,
            notif_on,
            notif_private: reg::get_bool("NotifPrivate", false),
            notif_muted: reg::get_string("NotifMuted").map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default(),
            msg_mingkey: RegisterWindowMessageW(w!("MingKey.Mode")),
            msg_taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            lyrics,
            lyrics_tx,
            lyrics_key: String::new(),
            weather,
            clips: clip::load_pins(),
            conv: None,
            press_at: Instant::now(),
            tab_shown: 0,
            tab_from: first_tab,
            tab_at: Instant::now(),
            pop_at: Instant::now(),
            hop: None,
            pressed: None,
            mic_since: None,
            shot_at: None,
            snap_at: None,
            dark: controls::dark_mode(),
        };
        if offscreen {
            let mut app=app;
            if let Some(log)=std::env::var_os("ISLAND_BOUNDS_PROBE") {
                // Exercise the real layered HWND, never show it or capture the desktop.
                let mut report=String::new();
                let style=GetWindowLongPtrW(hwnd,GWL_EXSTYLE) as u32;
                assert_eq!(style & WS_EX_NOACTIVATE.0,0);
                assert_ne!(style & WS_EX_TOOLWINDOW.0,0);
                assert_eq!(SendMessageW(hwnd,WM_MOUSEACTIVATE,Some(WPARAM(0)),Some(LPARAM(0))).0,MA_NOACTIVATE as isize);
                app.appear=1.;
                app.greeting=None;
                app.nudge_px=0;
                app.home=(-570,30);
                for (left,top,width,height) in [(210,0,180,34),(50,0,500,362),(130,74,340,358),(210,398,180,34)]{
                    app.taskbar=top!=0;
                    app.canvas.clear_rows(0,WIN_H as usize);
                    app.canvas.rrect(left as f32,top as f32,width as f32,height as f32,16.,[20,20,22],1.);
                    app.present();
                    let mut rect=RECT::default();
                    GetWindowRect(hwnd,&mut rect)?;
                    assert!(!IsWindowVisible(hwnd).as_bool());
                    assert_eq!((rect.left,rect.top,rect.right-rect.left,rect.bottom-rect.top),(app.home.0+left,app.home.1+top,width,height));
                    assert_eq!(app.crop.get(),(left,top));
                    assert!(app.pushed.get().is_some());
                    app.present();
                    let mut repeated=RECT::default();
                    GetWindowRect(hwnd,&mut repeated)?;
                    assert_eq!(rect,repeated);
                    report.push_str(&format!("{} {} {} {}\n",rect.left,rect.top,width,height));
                }
                // Render the actual docked panel too. A synthetic rounded rectangle
                // cannot expose transparent hit areas painted by the taskbar renderer.
                app.open = true;
                app.view = View::Square;
                app.content_a = 1.0;
                app.tab = panel::T_ASK;
                app.tab_from = app.tab;
                app.tab_at = app.clock.at - Duration::from_secs(1);
                app.pop_at = app.tab_at;
                app.desk.page = 1;
                app.taskbar = true;
                app.tb_color = Some([24, 24, 26]);
                app.tb_light = false;
                app.capture = true;
                (app.w.pos, app.h.pos) = HOME_WIDE;
                for (clear, height) in [(true, 48.0), (false, 40.0)] {
                    app.tb_clear = clear;
                    app.tb_h = height;
                    app.lift.pos = app.float_lift();
                    app.render(&SysInfo::default());
                    app.present();
                    let mut rect = RECT::default();
                    GetWindowRect(hwnd, &mut rect)?;
                    assert_eq!(rect.bottom, app.home.1 + (WIN_H - height) as i32);
                    assert_eq!(rect.bottom - rect.top, HOME_WIDE.1 as i32);
                    assert_eq!(rect.right - rect.left, HOME_WIDE.0 as i32);
                    report.push_str(&format!("taskbar {height} clear={clear} {rect:?}\n"));
                    if clear {
                        let (x, y) = app.crop.get();
                        let (w, h) = app.crop_size.get();
                        let area = tiny_skia::IntRect::from_xywh(x, y, w as u32, h as u32).unwrap();
                        app.canvas.pm.clone_rect(area).unwrap().save_png(std::path::Path::new(&log).with_extension("png")).unwrap();
                    }
                }
                // Exercise fractional DPI and a monitor left of the primary display.
                let dc=app.dib_dc;
                assert!(app.canvas.resize_with(WIN_W,WIN_H,2.,|_|None::<()>).is_none());
                assert_eq!(app.canvas.scale,1.);
                for scale in [1.25,1.5,1.75,2.]{
                    let (bmp,bits)=app.canvas.resize_with(WIN_W,WIN_H,scale,|c|make_dib(dc,c)).unwrap();
                    SelectObject(dc,bmp.into());
                    let _=DeleteObject(app.dib_bmp.into());
                    (app.dib_bmp,app.dib_bits)=(bmp,bits);
                    app.rows=(0,usize::MAX);
                    app.home=(-1400,-200);
                    app.tb_h=48.;
                    app.lift.pos=app.float_lift();
                    app.render(&SysInfo::default());
                    app.present();
                    let mut rect=RECT::default();
                    GetWindowRect(hwnd,&mut rect)?;
                    assert_eq!(rect.bottom,app.home.1+((WIN_H-app.tb_h)*scale).round() as i32);
                    assert!((rect.right-rect.left-(HOME_WIDE.0*scale).round() as i32).abs()<=1);
                    report.push_str(&format!("scale {scale} {rect:?}\n"));
                }
                std::fs::write(log,report).unwrap();
                return Ok(());
            }
            if let Ok(mode)=std::env::var("ISLAND_DESK_PREVIEW"){
                let (w,h)=if mode=="download"{(360.,46.)}else{HOME_WIDE};
                let mut canvas=Canvas::new(w,h,2.);
                canvas.rrect(0.,0.,w,h,22.,[18,18,21],1.);
                if mode=="2"{recent::preview();}
                let qr_demo=mode=="qr";
                if mode=="download"{
                    draw_act(&mut canvas,&Act::Progress{kind:progress::DOWNLOAD,name:"mig-demo.zip".into(),pct:Some(0.42),detail:progress::download_detail(42_000_000,3_100_000.,Some(0.42)),done:false,path:None},(0.,0.,w,h),1.);
                }else{
                    app.open=true;app.tab=panel::T_ASK;app.desk.page=mode.parse().unwrap_or(1);
                    app.desk.edit.set("Xin chào mig!\n\nHôm nay bạn muốn làm gì?".into());
                    if mode=="transfer"{app.desk.page=0;transfer::preview();}
                    if qr_demo{app.desk.tool(12);}
                    if mode=="langs"{app.desk.picking=Some(false);}
                    if mode=="reverse"{app.desk.pair=workbench::Pair(1,0);}
                    let mut hits=Hits(Vec::new());
                    let info=SysInfo::default();
                    let mut ctx=panel_ctx!(app,&info,&[],None,None,GREEN,&[],panel::T_ASK);
                    ctx.tab_anim=(panel::T_ASK,1.);ctx.pop_t=1.;
                    panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                    if mode=="transfer"{for op in [false,true]{assert!(hits.0.iter().any(|r|r.hit==Hit::Transfer(op)));}}
                    if mode=="2"{assert_eq!(hits.0.iter().filter(|r|matches!(r.hit,Hit::PinRecent(_))).count(),4);}
                    if app.desk.page==1 && !qr_demo && mode!="langs"{for op in (0..=16).chain(21..=26){assert!(hits.0.iter().any(|r|r.hit==Hit::TextTool(op)));}}
                }
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();return Ok(());
            }
            // ISLAND_WHEEL_CHECK=1: the wheel goes through every tab and every Widget page, both ways;
            // a long recording is told over a full-screen game; the cards of app_tools hold.
            // Run it with `--island`: without, the watcher ends with 0 even when a check fails
            if std::env::var_os("ISLAND_WHEEL_CHECK").is_some() {
                // (the clicks below are made up: where they are, not where the cursor is)
                std::env::set_var("ISLAND_POSTED_MOUSE", "1");
                app.greeting = None;
                app.open = true;
                let tabs = panel::page_list(&app.page_order, app.tab_hidden);
                let want: Vec<(u8, u8)> = tabs.iter().flat_map(|&t| if t == panel::T_WIDGET { widgets::pages_on() } else { vec![0] }.into_iter().map(move |p| (t, p))).collect();
                app.tab = tabs[0];
                let at = |a: &App| (a.tab, if a.tab == panel::T_WIDGET { a.w_page } else { 0 });
                for step in [1, -1] {
                    let mut seen = Vec::new();
                    for _ in 0..want.len() {
                        seen.push(at(&app));
                        app.step_page(step);
                    }
                    if step < 0 { seen[1..].reverse(); }
                    assert_eq!(seen, want);
                    assert_eq!(app.tab, tabs[0]);
                }
                // a recording running on over a full-screen game: its card comes up, told once
                set_fs_dynamic(false);
                app.open = false;
                app.fs_cover = true;
                app.rec_prefs.warn = 10;
                record::pretend(Some(40));
                app.step_recording();
                app.settle_fullscreen();
                assert!(matches!(app.act, Some((Act::RecLong { mins: 40 }, _))) && !app.fs_hidden);
                app.act = None;
                app.step_recording();
                app.settle_fullscreen();
                assert!(matches!(app.act, Some((Act::Rec { .. }, _))) && app.fs_hidden);
                // paused, it shows over the game (forgotten, the rest would be missing); a click
                // on its button goes on, and does not stop it
                app.hits = Hits(Vec::new());
                app.hits.add(0., 0., WIN_W, WIN_H, Hit::RecPause);
                let click = |app: &mut App| {
                    let (x, y, w, h) = app.shape();
                    app.mouse = Some((x + w / 2., y + h / 2.));
                    app.on_down();
                    app.on_up();
                };
                click(&mut app);
                app.step_recording();
                app.settle_fullscreen();
                assert!(record::paused() && !app.fs_hidden);
                click(&mut app);
                app.settle_fullscreen();
                assert!(!record::paused() && record::since().is_some() && app.fs_hidden);
                // the last minute before a shutdown (made up: nothing is scheduled): the question
                // stays on show over the game and over the recording
                app.shutdown_at = Some(Instant::now() + Duration::from_secs(50));
                app.step_shutdown();
                app.step_recording();
                app.settle_fullscreen();
                assert!(app.shutdown_ask && matches!(app.act, Some((Act::Info { .. }, _))) && !app.fs_hidden);
                app.shutdown_at = None;
                app.shutdown_ask = false;
                // the phone asks to send a file meanwhile: the timer doesn't cover the question
                app.show(Act::Offer { id: 1, name: "a.txt".into(), count: 1, size: 1 });
                app.step_recording();
                assert!(matches!(app.act, Some((Act::Offer { .. }, _))));
                // cutting a video: a volume change or the recording doesn't cover it, its ends move
                app.act = None;
                app.show(Act::Trim { path: String::new(), len: 10.0, ends: (0.0, 10.0), last: false, strip: Vec::new(), shot: None });
                app.show(Act::Volume { level: 0.5, muted: false });
                app.step_recording();
                app.trim_grab(0.1);
                app.trim_slide(0.2);
                app.trim_grab(0.9);
                app.trim_slide(0.85);
                app.trim_wheel(-240);
                let ends = if let Some((Act::Trim { ends, .. }, _)) = &app.act { *ends } else { panic!("the cutting card is gone") };
                assert!((ends.0 - 2.0).abs() < 0.01 && (ends.1 - 8.3).abs() < 0.01, "{ends:?}");
                app.trim_click(false);
                assert!(app.act.is_none());
                // keeping the computer awake ends on time, hidden under a full-screen film or not
                app.toggle_awake();
                assert_eq!(app.awake_left(), Some(30));
                app.awake_until(Instant::now());
                let over_game = |app: &mut App| {
                    app.fs_cover = true;
                    (app.fs_checked, app.fs_front) = (Instant::now(), GetForegroundWindow().0 as isize);
                    app.tick();
                };
                record::pretend(None);
                over_game(&mut app);
                assert!(!app.shown && app.awake_left().is_none());
                // the real loop, hidden the same way: the shutdown (made up) still asks, an alarm rings
                app.shutdown_at = Some(Instant::now() + Duration::from_secs(50));
                over_game(&mut app);
                assert!(app.shutdown_ask && matches!(app.act, Some((Act::Info { .. }, _))) && !app.fs_hidden);
                app.shutdown_at = None;
                app.shutdown_ask = false;
                app.act = None;
                app.alarms[0].snooze = Some(Instant::now());
                over_game(&mut app);
                assert!(app.ringing && matches!(app.act, Some((Act::Alarm { .. }, _))) && !app.fs_hidden);
                app.stop_alarm();
                // a full disk ('?': none of this computer's): the first click only asks, "Keep" leaves it
                app.show(Act::Disk { low: drives::Low { letter: '?', free: 1, total: 100, bin: 20_000_000 }, sure: false });
                app.disk_click(Some(DISK_BIN));
                assert!(matches!(app.act, Some((Act::Disk { sure: true, .. }, _))));
                app.disk_click(Some(DISK_KEEP));
                assert!(app.act.is_none());
                // two to-dos due at once: one card after the other, neither lost, neither twice
                app.greeting = None;
                let kept = std::mem::take(&mut app.todos);
                app.set_reminder(&format!("{} mig 1", tr("remind 30m", "nhắc 30p")));
                app.set_reminder(&format!("{} mig 2", tr("remind me 45m", "nhắc 45 phút")));
                assert!(app.todos.len() == 2 && app.todos.iter().all(|t| t.at > remind::unix_now() + 1700));
                app.act = None;
                for t in app.todos.iter_mut() { t.at = 1; }
                for (left, name) in [(1, "mig 1"), (1, "mig 1"), (0, "mig 2")] {
                    if left == 0 { app.act = None; }
                    app.step_todos();
                    assert_eq!(app.todos.iter().filter(|t| t.at != 0).count(), left);
                    assert!(matches!(&app.act, Some((Act::Remind { text, .. }, _)) if text == name));
                }
                // ... a volume change doesn't hide it; put off, it comes back; done, it is ticked
                app.show(Act::Volume { level: 0.5, muted: false });
                app.remind_click(Some(REMIND_LATER));
                assert!(app.act.is_none() && app.todos.iter().any(|t| t.text == "mig 2" && !t.done && t.at > remind::unix_now() + 500));
                app.todos.iter_mut().for_each(|t| t.at = (t.text == "mig 2") as u64);
                app.step_todos();
                app.remind_click(Some(REMIND_DONE));
                assert!(app.act.is_none() && app.todos.iter().any(|t| t.text == "mig 2" && t.done && t.at == 0));
                // one that comes back: the next one is set at once, putting this one off leaves it there
                app.set_reminder(&format!("{} mig 3", tr("remind every day 9pm", "nhắc mỗi ngày 21h")));
                (app.todos[2].at, app.todos[2].done) = (remind::unix_now() - 60, true);
                app.step_todos();
                let next = app.todos[2].at;
                assert!(!app.todos[2].done && next > remind::unix_now() + 86000);
                app.remind_click(Some(REMIND_LATER));
                assert!(app.todos[2].at == next && app.todo_later.len() == 1);
                app.todo_later[0].1 = 1;
                app.step_todos();
                assert!(app.todo_later.is_empty() && matches!(&app.act, Some((Act::Remind { text, .. }, _)) if text == "mig 3"));
                app.remind_click(Some(REMIND_DONE));
                assert!(app.todos[2].done && app.todos[2].at == next);
                app.todos.retain(|t| t.text != "mig 3");
                app.act = None;
                app.step_todos();
                assert!(app.act.is_none());
                app.todos = kept;
                remind::save_todos(&app.todos);
                let press = |app: &mut App, hit: Hit| {
                    app.open = true;
                    app.act = None;
                    app.hits = Hits(Vec::new());
                    app.hits.add(0., 0., WIN_W, WIN_H, hit);
                    click(app);
                };
                // a birthday: once, every year, every lunar year, and gone
                let day = (2099, 3, 8);
                calendar::rename(day, "mig");
                for (repeat, next_year) in [(calendar::Repeat::Once, ""), (calendar::Repeat::Year, "mig"), (calendar::Repeat::Lunar, ""), (calendar::Repeat::Once, "")] {
                    assert_eq!(calendar::entry(day), (repeat, "mig".into()));
                    assert_eq!(calendar::note((2100, 3, 8)), next_year);
                    press(&mut app, Hit::CalendarRepeat(day));
                }
                calendar::rename(day, "");
                assert!(calendar::note(day).is_empty() && calendar::note((2100, 3, 8)).is_empty());
                // the music's timer, called off (its end would pause what the user listens to)
                press(&mut app, Hit::OffKind(true));
                press(&mut app, Hit::OffIn(30));
                assert!(app.music_off.is_some() && app.shutdown_at.is_none());
                press(&mut app, Hit::OffIn(0));
                press(&mut app, Hit::OffKind(false));
                assert!(app.music_off.is_none());
                // the days together and single: typed, counted, shown on the closed island
                press(&mut app, Hit::LoveMode(0));
                for (field, day) in [(love::SINCE_LOVE, "1/1/2024"), (love::SINCE_SINGLE, "01.02.2025"), (love::NAME_A, " mig ")] {
                    app.tab = panel::T_LOVE;
                    press(&mut app, Hit::WEdit(field));
                    app.w_text = day.into();
                    app.widget_save();
                }
                assert_eq!((love::Kind::Love.since(), love::Kind::Single.since(), love::text(love::NAME_A).as_str()), (Some((2024, 1, 1)), Some((2025, 2, 1)), "mig"));
                // single, together: one of them at a time, each with its own day
                for (mode, n) in [(1, "10"), (0, "407")] {
                    press(&mut app, Hit::LoveMode(mode));
                    assert_eq!((love::mode(), love::pin((2025, 2, 10)).unwrap().1.as_str()), (mode, n));
                }
                // what the two are: their own words, one of the usual ones (typed or clicked); left empty it stays
                // (with it goes what they call each other, unless they chose that)
                reg::set_string("LoveCall", "");
                let calls = || { let (me, you) = love::call(); format!("{me} {you}") };
                for (typed, hit, at, word, call) in [(" mig  mig ", 9, None, "bên nhau", "mình bạn"), ("", 9, None, "bên nhau", "mình bạn"), ("MARRIED", 9, Some(1), "bên nhau", "chồng vợ"), ("mig", 0, Some(0), "yêu", "mình bạn")] {
                    press(&mut app, Hit::WEdit(love::BOND));
                    assert!(app.w_text.is_empty());
                    app.w_text = typed.into();
                    press(&mut app, Hit::LoveBond(hit));
                    press(&mut app, Hit::LoveBond(9));
                    assert!(app.w_edit.is_none() && love::bond_at() == at && (at.is_some() || love::bond() == "mig mig"));
                    assert_eq!((love::Kind::Love.word(), calls().as_str()), (tr("together", word), call));
                }
                // ... typed, Tab by Tab; left empty it stays; the next of the usual ones
                press(&mut app, Hit::WEdit(love::CALL_ME));
                assert_eq!(app.w_text, "mình");
                app.w_text = "bé  iu".into();
                app.on_char(0x09);
                assert_eq!((app.w_edit, app.w_text.as_str()), (Some(love::CALL_YOU), "bạn"));
                app.w_text = "gấu".into();
                app.on_char(0x09);
                app.w_text.clear();
                app.on_char(0x0D);
                assert!(app.w_edit.is_none() && calls() == "bé iu gấu" && love::line_at(love::ASK, 0).contains("gấu") == crate::i18n::is_vi());
                press(&mut app, Hit::LoveBond(1));
                assert_eq!(calls(), "bé iu gấu");
                press(&mut app, Hit::LoveCall);
                assert_eq!(calls(), "mình bạn");
                // an alarm's words: standing or running, kept
                for still in [true, false] {
                    press(&mut app, Hit::AlarmStill(still));
                    assert!(app.alarms[app.alarm_slot].still == still && remind::Alarm::load(app.alarm_slot).still == still);
                }
                // (heard from the other one: the other way round, unless anyone says so)
                for (me, you, here) in [("anh", "em", "em anh"), ("Tớ", "cậu", "Tớ cậu"), ("mình", "bạn", "mình bạn")] {
                    love::set_call_from(me, you);
                    assert_eq!(calls(), here);
                }
                press(&mut app, Hit::LoveBond(0));
                press(&mut app, Hit::LoveBond(9));
                assert!(panel::love_photo((2025, 2, 10)).is_some_and(|p| (p.0, p.1, p.2.len()) == (1080, 1350, 1080 * 1350 * 4)));
                // deleting it: opened from the page, closed again; without an account a word is asked for
                if together::user().is_none() {
                    press(&mut app, Hit::LoveAside(together::WIPE));
                    for typed in ["", "mig"] {
                        press(&mut app, Hit::WEdit(together::PASS));
                        app.w_text = typed.into();
                        press(&mut app, Hit::LoveWipeDays);
                        assert!(love::Kind::Love.since().is_some() && !together::said().1.is_empty());
                    }
                    press(&mut app, Hit::LoveLink(false));
                    assert_eq!((together::side(), together::typed(together::PASS).as_str()), (together::FRONT, ""));
                }
                // (both at once, as it was kept until 1.7.0: in love)
                reg::set_dword(reg::SETTINGS, "LoveMode", 2);
                assert_eq!(love::mode(), 0);
                press(&mut app, Hit::LoveMode(0));
                // picked in the calendar and named; the calendar has it, and changes it
                app.tab = panel::T_LOVE;
                press(&mut app, Hit::Calendar(Some((2023, 6, 7))));
                press(&mut app, Hit::WEdit(love::NEW_DAY));
                app.w_text = "mig mig".into();
                press(&mut app, Hit::Calendar(Some((2023, 6, 8))));
                press(&mut app, Hit::LoveDayAdd);
                assert_eq!((love::days()[0].date().as_str(), love::text(love::NEW_DAY).as_str()), ("08/06/2023", ""));
                let day = (2025, 6, 8);
                assert!(calendar::note(day).starts_with("mig mig · 2 ") && calendar::own(day).is_empty() && calendar::note((2022, 6, 8)).is_empty());
                assert_eq!(calendar::entry(day), (calendar::Repeat::Couple, "mig mig".into()));
                app.tab = panel::T_WEATHER;
                press(&mut app, Hit::Calendar(Some(day)));
                for (name, left) in [("mig 2", 1), ("", 0)] {
                    press(&mut app, Hit::WEdit(calendar::EDIT));
                    app.w_text = name.into();
                    app.widget_save();
                    assert_eq!((love::days().len(), calendar::entry(day).1.as_str()), (left, name));
                }
                assert!(calendar::note(day).is_empty());
                // the calendar's own name for a day is offered for the couple's list
                calendar::rename(day, "mig 3");
                app.tab = panel::T_LOVE;
                press(&mut app, Hit::LoveDayName(love::NAMES.len() as u8));
                press(&mut app, Hit::LoveDayAdd);
                assert_eq!((love::days().len(), calendar::entry(day)), (1, (calendar::Repeat::Once, "mig 3".into())));
                calendar::rename(day, "");
                press(&mut app, Hit::LoveDayDel(0));
                assert!(love::days().is_empty() && calendar::note(day).is_empty());
                app.calendar_date = None;
                // a day of their own: one that cannot be read is kept to be put right
                press(&mut app, Hit::LoveDayName(0));
                assert_eq!(app.w_edit, Some(love::NEW_DAY));
                app.w_text += "20.3";
                app.w_text += "x3";
                press(&mut app, Hit::LoveDayAdd);
                assert!(love::days().is_empty() && app.w_text.ends_with("20.3x3"));
                app.w_text = "mig 20/3/2023".into();
                press(&mut app, Hit::LoveDayAdd);
                assert!(app.w_text.is_empty() && love::days().len() == 1 && love::all_coming((2026, 3, 19)).iter().any(|p| p.0.starts_with("mig") && p.2 == 1));
                assert!(love::news((2026, 3, 19)).iter().any(|p| p.0.starts_with("mig")));
                press(&mut app, Hit::LoveDayDel(0));
                assert!(love::days().is_empty());
                press(&mut app, Hit::LoveDays(false));
                // a kiss is counted; sweet words are copied only when asked to
                let today = { let (y, m, d, _) = app.info.lock().unwrap().ymd; (y, m, d) };
                let was = love::touches(today);
                press(&mut app, Hit::LoveTouch(love::KISS));
                press(&mut app, Hit::LoveTouch(love::HEART));
                assert_eq!(love::touches(today), ([was.0[0] + 1, was.0[1], was.0[2]], [was.1[0] + 1, was.1[1], was.1[2]]));
                press(&mut app, Hit::LoveTouch(love::WORDS));
                assert!(panel::love_line(false).is_some() && panel::love_line(true).is_none());
                // on the closed island and off again
                press(&mut app, Hit::LovePin);
                assert!(widgets::load_pins()[widgets::LOVE] == widgets::NUMBER && widgets::left() & (1 << widgets::LOVE) != 0);
                press(&mut app, Hit::LovePin);
                assert!(widgets::load_pins()[widgets::LOVE] == widgets::OFF);
                // the account: what is typed is looked at first (the server is not there)
                use together::Status;
                let settle = || while together::said().0 { std::thread::sleep(Duration::from_millis(20)) };
                reg::set_string("LoveUrl", "http://127.0.0.1:9");
                assert_eq!(together::status(), Status::Out);
                press(&mut app, Hit::LoveLink(true));
                press(&mut app, Hit::WEdit(together::USER));
                for (keys, enter) in [("Minh", 0x0D), ("short", 0x0D)] {
                    keys.chars().for_each(|c| app.on_char(c as u32));
                    app.on_char(enter);
                }
                assert!(app.w_edit.is_none() && together::typed(together::USER) == "Minh" && together::typed(together::PASS) == "short");
                assert!(!together::said().1.is_empty() && !together::password_shown());
                together::type_in(together::PASS, "long enough");
                press(&mut app, Hit::LoveSign(true));
                assert!(together::password_shown() && !together::said().0, "read first, made with the second click");
                press(&mut app, Hit::LoveSign(true));
                settle();
                assert!(!together::said().1.is_empty() && together::status() == Status::Out);
                // forgotten: the name, the recovery code, the new password, Enter by Enter
                press(&mut app, Hit::LoveAside(together::ACCOUNT));
                assert!(together::side() == together::ACCOUNT && together::typed(together::PASS).is_empty() && together::said().1.is_empty());
                press(&mut app, Hit::WEdit(together::USER));
                for keys in ["", "1234 5678", "short"] {
                    keys.chars().for_each(|c| app.on_char(c as u32));
                    app.on_char(0x0D);
                }
                assert!(app.w_edit.is_none() && together::typed(together::REC) == "1234 5678" && together::typed(together::PASS) == "short");
                assert!(!together::said().1.is_empty() && !together::said().0);
                press(&mut app, Hit::LoveAside(together::FRONT));
                assert!(together::side() == together::FRONT && together::typed(together::REC).is_empty() && together::to_copy().is_none());
                // signed in, an invitation on its way: called off only once the server knows
                for (k, v) in [("LoveUser", "minh".into()), ("LoveRec", "12345".repeat(4)), ("LoveAuth", "ab".repeat(32)), ("LoveBox", "cd".repeat(32)), ("LoveCode", "12".repeat(16)), ("LoveInv", "34".repeat(16))] { reg::set_string(k, &v); }
                assert!(together::status() == Status::Waiting && together::link().is_some_and(|l| l.starts_with("http://127.0.0.1:9/#mig-34343434-")));
                press(&mut app, Hit::LoveAside(together::ACCOUNT));
                assert!(together::to_copy().is_some_and(|t| t.contains("minh") && t.contains("1234 5123 4512 3451 2345")));
                // the other one's code: only while the two are joined
                for (k, v) in [("LoveMate", "ef".repeat(8)), ("LoveHelp", format!("lan2 {}", "67890".repeat(4)))] { reg::set_string(k, &v); }
                press(&mut app, Hit::LoveAside(together::HELP));
                assert!(together::to_copy().is_some_and(|t| t.contains("lan2") && t.contains("6789 0678 9067 8906 7890")));
                // how one feels: chosen, and off again with a second click; the song is looked at first
                assert_eq!(together::mood(false), None);
                for now in [Some(2), None] {
                    press(&mut app, Hit::LoveMoods(true));
                    press(&mut app, Hit::LoveMood(2));
                    assert_eq!(together::mood(false), now);
                }
                panel::love_song("🎵 mig https://youtu.be/dQw4w9WgXcQ".into());
                assert!(panel::love_line(false).is_some_and(|l| l.0 == love::SONG && l.2));
                // words of one's own: half written they wait; sent once with Enter, as words
                let sent = || reg::get_string("LoveOut").unwrap_or_default();
                press(&mut app, Hit::LoveTouch(love::OWN));
                app.on_char(0x0D);
                assert!(sent().is_empty() && app.w_edit.is_none());
                press(&mut app, Hit::LoveTouch(love::OWN));
                "mig  own".chars().for_each(|c| app.on_char(c as u32));
                press(&mut app, Hit::LoveTouch(love::EAT));
                assert_eq!(love::text(love::MESSAGE), "mig  own");
                press(&mut app, Hit::LoveTouch(love::OWN));
                assert_eq!(app.w_text, "mig  own");
                // (words from over there do not take its place)
                panel::love_got(love::WORDS, "https://youtu.be/dQw4w9WgXcQ", "mig");
                assert!(love::UNREAD.swap(false, std::sync::atomic::Ordering::Relaxed));
                app.on_char(0x0D);
                press(&mut app, Hit::LoveLine(true));
                assert_eq!((sent().matches("mig  own").count(), sent().matches("\"w\":4").count(), love::text(love::MESSAGE).as_str()), (1, 1, ""));
                // something to eat goes over as an idea, with what the two call each other
                press(&mut app, Hit::LoveTouch(love::ASK));
                let was = love::call();
                for _ in 0..love::CALLS.len() { press(&mut app, Hit::LoveCall); }
                assert_eq!(love::call(), was);
                press(&mut app, Hit::LoveTouch(love::EAT));
                press(&mut app, Hit::LoveLine(true));
                assert_eq!(sent().matches("\"w\":5").count(), 1);
                // what came over is there to be read again
                for (me, text) in [(false, "mig hello"), (true, "mig bye")] { love::log(love::Said { me, what: love::WORDS, n: 1, at: 0, text: text.into() }); }
                press(&mut app, Hit::LoveLog(true));
                press(&mut app, Hit::LoveSaid(1));
                assert!(panel::love_line(false).is_some_and(|l| l.1 == "mig hello" && !l.2));
                // a picture, and a drawing; with no line neither is sent, and says so
                let file = std::env::temp_dir().join(format!("mig-check-{}.png", std::process::id()));
                let mut pm = tiny_skia::Pixmap::new(320, 200).unwrap();
                pm.fill(tiny_skia::Color::from_rgba8(240, 120, 150, 255));
                pm.save_png(&file).unwrap();
                love_pic::choose(file.to_string_lossy().into_owned());
                panel::love_shot(true);
                let made = || {
                    let from = Instant::now();
                    while love_pic::view().is_some_and(|v| v.pic.is_none() && v.why.is_empty()) { assert!(from.elapsed().as_secs() < 40, "the picture"); std::thread::sleep(Duration::from_millis(20)); }
                };
                made();
                assert!(love_pic::view().is_some_and(|v| v.pic.is_some_and(|p| p.art.is_none())));
                press(&mut app, Hit::LoveShot(love_pic::SEND));
                assert!(love_pic::view().is_some_and(|v| !v.done && !v.why.is_empty()) && !sent().contains("\"pic\""));
                // (one from over there waits in the list meanwhile)
                panel::love_got(love::PIC, "7", "mig");
                assert!(love::UNREAD.swap(false, std::sync::atomic::Ordering::Relaxed) && love_pic::view().is_some_and(|v| v.n.is_none()));
                press(&mut app, Hit::LoveShot(love_pic::AWAY));
                assert!(love_pic::view().is_none());
                let _ = std::fs::remove_file(&file);
                press(&mut app, Hit::LoveShot(love_pic::PICK));
                assert!(love_pic::view().is_some_and(|v| v.pick));
                for i in 0..pyart::DRAWINGS.len() as u8 {
                    press(&mut app, Hit::LoveShot(love_pic::PICK));
                    press(&mut app, Hit::LoveShot(love_pic::DRAWN + i));
                    made();
                    assert!(love_pic::view().is_some_and(|v| !v.pick && v.pic.is_some_and(|p| p.art.as_ref().is_some_and(|a| a.moves()))));
                }
                press(&mut app, Hit::LoveShot(love_pic::SEND));
                assert!(love_pic::view().is_some_and(|v| !v.done && !v.why.is_empty()) && !sent().contains("\"pic\""));
                press(&mut app, Hit::LoveShot(love_pic::AWAY));
                love::log(love::Said { me: true, what: love::PIC, n: 1, at: 0, text: "7".into() });
                press(&mut app, Hit::LoveLog(true));
                press(&mut app, Hit::LoveSaid(0));
                assert!(love_pic::view().is_some_and(|v| v.n == Some(7) && v.pic.is_none() && !v.why.is_empty()));
                press(&mut app, Hit::LoveShot(love_pic::AWAY));
                for k in ["LoveOut", "LoveLog"] { reg::set_string(k, ""); }
                reg::set_string("LoveMate", "");
                assert!(together::to_copy().is_none());
                press(&mut app, Hit::LoveAside(together::FRONT));
                // (what was sent has the server looked for)
                settle();
                // (the two clicks of a double click are one)
                for hit in [Hit::LoveLeave, Hit::LoveErase] {
                    press(&mut app, hit);
                    press(&mut app, hit);
                    assert!(!together::said().0, "one click does nothing");
                    std::thread::sleep(Duration::from_millis(550));
                    press(&mut app, hit);
                    settle();
                    assert!(together::status() == Status::Waiting && !together::said().1.is_empty());
                }
                press(&mut app, Hit::LoveOut);
                std::thread::sleep(Duration::from_millis(550));
                press(&mut app, Hit::LoveOut);
                assert_eq!(together::status(), Status::Out);
                together::type_in(together::PASS, "");
                reg::set_string("LoveUrl", "");
                press(&mut app, Hit::LoveLink(false));
                // three kisses from over there: one card, once nothing else is on show
                app.love_in.clear();
                for _ in 0..3 { app.on_event(Event::Love(together::News::Got { what: love::KISS, text: String::new() })); }
                app.on_event(Event::Love(together::News::Got { what: love::WORDS, text: "mig".into() }));
                assert!(app.love_in.len() == 2 && app.love_in[0].2 == 3);
                (app.open, app.act) = (true, None);
                app.tab = panel::T_HOME;
                app.step_love();
                assert_eq!(app.love_in.len(), 2);
                app.tab = panel::T_LOVE;
                app.step_love();
                app.act = None;
                app.step_love();
                if sys::idle_secs() < 50 {
                    assert!(app.love_in.is_empty() && panel::love_line(false).is_some_and(|l| l.1 == "mig" && !l.2));
                }
                app.love_in.clear();
                app.act = None;
                press(&mut app, Hit::LoveMode(0));
                press(&mut app, Hit::WEdit(love::SINCE_LOVE));
                app.w_text = "tomorrow".into();
                app.widget_save();
                assert!(love::Kind::Love.since() == Some((2024, 1, 1)) && matches!(app.act, Some((Act::Info { on: false, .. }, _))));
                for field in [love::SINCE_LOVE, love::SINCE_SINGLE, love::NAME_A] {
                    app.widget_edit(field);
                    app.w_text.clear();
                    app.widget_save();
                }
                assert!(love::pin((2025, 2, 1)).is_none());
                reg::set_string("LoveTouch", "");
                press(&mut app, Hit::LoveMode(0));
                // arranging: a button dragged onto another changes places, a click hides it
                app.tab = panel::T_CONTROLS;
                press(&mut app, Hit::ArrangeReset);
                press(&mut app, Hit::Arrange(1));
                let was = app.ctrl_order;
                app.hits = Hits(Vec::new());
                let (x, y, _, _) = app.shape();
                app.hits.add(x + 20., y + 60., 100., 40., Hit::CtrlChip(was[2]));
                app.hits.add(x + 20., y + 106., 100., 40., Hit::CtrlChip(was[5]));
                app.mouse = Some((x + 60., y + 80.));
                app.on_down();
                app.on_move((x + 60., y + 100.));
                app.on_move((x + 60., y + 126.));
                app.on_up();
                assert!(app.ctrl_order[2] == was[5] && app.ctrl_order[5] == was[2] && app.ctrl_hidden == 0);
                press(&mut app, Hit::CtrlChip(was[2]));
                assert_eq!(app.ctrl_hidden, 1 << was[2]);
                press(&mut app, Hit::ArrangeReset);
                assert!(app.ctrl_order == std::array::from_fn(|i| i as u8) && app.ctrl_hidden == 0);
                // the page they are arranged on, hidden: it goes once that is done
                press(&mut app, Hit::Arrange(panel::PAGES_SET));
                press(&mut app, Hit::TabChip(panel::T_CONTROLS));
                assert!(app.tab == panel::T_CONTROLS && app.tab_hidden == 1 << panel::T_CONTROLS);
                press(&mut app, Hit::Arrange(0));
                assert!(app.tab != panel::T_CONTROLS && panel::arranging() == 0);
                panel::arrange(panel::PAGES_SET);
                press(&mut app, Hit::ArrangeReset);
                press(&mut app, Hit::Arrange(0));
                assert_eq!(app.tab_hidden, 0);
                // a screen reader's press: the island opens and folds
                app.open = false;
                app.reader_press(reader::OPEN, false);
                assert!(app.open);
                app.reader_press(reader::OPEN, false);
                assert!(!app.open);
                // no window to pin
                app.front = 0;
                app.act = None;
                app.toggle_on_top();
                assert!(matches!(app.act, Some((Act::Info { on: false, .. }, _))));
                events::log("self-check passed");
                return Ok(());
            }
            // =year | lunar: a day that comes back; =conv: the converter over a video instead
            if let Ok(mode) = std::env::var("ISLAND_CALENDAR_PREVIEW") {
                calendar::rename((2026,3,8), "");
                if mode=="year" || mode=="lunar" {
                    calendar::rename((2026,3,8), if mode=="year" {"Sinh nhật mẹ"} else {"Giỗ ông"});
                    for _ in 0..if mode=="year" {1} else {2} { calendar::cycle((2026,3,8)); }
                }
                if mode=="conv-img" { app.conv=Some((ConvSrc::Files(vec!["C:\\Pictures\\Ảnh thẻ 3x4.png".into()]), convert::Opts { format:1, quality:1, img_fit:2, ..convert::Opts::load() })); }
                if mode=="conv" { app.conv=Some((ConvSrc::Files(vec!["C:\\Video\\Chuyến đi Đà Lạt.mp4".into()]), convert::Opts { media:0, quality:1, fit:1, ..convert::Opts::load() })); }
                let page=panel::T_WEATHER;
                app.open=true;
                app.tab=page;
                let (w,h)=SQUARE;
                let mut canvas=Canvas::new(w,h,1.5);
                canvas.rrect(0.,0.,w,h,22.,[22,22,26],1.);
                let mut hits=Hits(Vec::new());
                let mut info=SysInfo::default();
                info.ymd=(2026,3,7,6);
                app.calendar_date=Some((2026,3,8));
                let mut ctx=panel_ctx!(app,&info,&[],None,None,GREEN,&[],page);
                ctx.tab_anim=(page,1.);
                ctx.pop_t=1.;
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                let days=(1..=31).map(|d|Hit::Calendar(Some((2026,3,d)))).chain([Hit::CalendarPin((2026,3,8)),Hit::WEdit(calendar::EDIT)]);
                for hit in match mode.as_str() {
                    "conv"=>[0,2,3].into_iter().map(|i|Hit::Set(panel::Setting::ConvFit(i))).chain([Hit::ConvGo]).collect::<Vec<_>>(),
                    "conv-img"=>vec![Hit::Set(panel::Setting::ConvImgFit(1)),Hit::Set(panel::Setting::ConvQuality(1)),Hit::ConvGo],
                    "year"|"lunar"=>days.chain([Hit::CalendarRepeat((2026,3,8))]).collect(),
                    _=>days.collect(),
                } {
                    let r=hits.0.iter().find(|r| r.hit==hit).expect("calendar button");
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                }
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                return Ok(());
            }
            // ISLAND_MIXER_PREVIEW=compact|wide: the apps' volumes, with made-up apps
            if let Ok(mode) = std::env::var("ISLAND_MIXER_PREVIEW") {
                let (w,h) = if mode.contains("wide") { HOME_WIDE } else { SQUARE };
                app.open = true;
                app.tab = panel::T_CONTROLS;
                // (off | off-set | off-music: the timed shutdown instead, nothing is really scheduled)
                let off = mode.contains("off");
                panel::OFF_MUSIC.store(mode.contains("music"), Ordering::Relaxed);
                if mode.contains("music") { app.music_off = Some(Instant::now() + Duration::from_secs(29 * 60)); }
                panel::OFF_OPEN.store(off, Ordering::Relaxed);
                // (arrange | arrange-pages: the buttons, the pages, being arranged)
                if mode.contains("arrange") {
                    panel::arrange(if mode.contains("pages") { panel::PAGES_SET } else { 1 });
                    (app.ctrl_hidden, app.tab_hidden) = (1 << 9 | 1 << 15, 1 << panel::T_MIRROR);
                }
                if mode.contains("set") { app.shutdown_at = Some(Instant::now() + Duration::from_secs(65 * 60)); }
                if !off && !mode.contains("buttons") && !mode.contains("arrange") { mixer::demo(); }
                mixer::pick(mode.contains("devices"));
                let mut canvas = Canvas::new(w,h,1.6);
                canvas.rrect(0.,0.,w,h,22.,[23,23,27],1.);
                let info = SysInfo::default();
                let mut hits = Hits(Vec::new());
                let mut ctx = panel_ctx!(app,&info,&[],None,None,[159,219,240],&[],panel::T_CONTROLS);
                ctx.tab_anim = (panel::T_CONTROLS,1.);
                ctx.pop_t = 1.;
                ctx.front = Some(("Báo cáo quý 4 - Word".into(), true));
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                // every control answers where it is drawn
                for r in hits.0.iter().filter(|r| matches!(r.hit, Hit::Arrange(_) | Hit::ArrangeReset | Hit::CtrlChip(_) | Hit::TabChip(_) | Hit::OnTop | Hit::OffKind(_) | Hit::OffTile | Hit::OffIn(_) | Hit::OffClock(_) | Hit::OffSet | Hit::Mixer | Hit::AppVol(_) | Hit::AppMute(_) | Hit::Outputs | Hit::Output(_))) {
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit, r.hit);
                }
                let must = match mode.as_str() {
                    m if m.contains("pages") => Hit::TabChip(panel::T_LOVE),
                    m if m.contains("arrange") => Hit::CtrlChip(16),
                    _ if off => Hit::OffSet,
                    _ => Hit::Mixer,
                };
                assert!(hits.0.iter().any(|r| r.hit == must) && hits.0.iter().any(|r| matches!(r.hit, Hit::Arrange(_))));
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                return Ok(());
            }
            if let Ok(mode) = std::env::var("ISLAND_LAYOUT_PREVIEW") {
                let mirror = mode.starts_with("mirror");
                let page = if mirror { panel::T_MIRROR } else { panel::T_HOME };
                let (w,h) = if mirror { SQUARE } else { HOME_WIDE };
                app.open = true;
                app.tab = page;
                app.music.home_wide = true;
                if !mirror && mode!="home" { app.home_layout.edit = Some(2); }
                let mut canvas = Canvas::new(w,h,1.5);
                canvas.rrect(0.,0.,w,h,22.,[22,22,26],1.);
                let mut hits = Hits(Vec::new());
                let info = SysInfo::default();
                let mut ctx = panel_ctx!(app,&info,&[],None,None,[192,175,255],&[],page);
                // (a made-up picture: the camera stays off)
                if mode == "mirror-live" { ctx.mirror = Some(camera::View::Live(std::sync::Arc::new((320, 240, [90, 120, 150, 255].repeat(320 * 240))))); }
                ctx.tab_anim=(page,1.);
                ctx.pop_t = 1.;
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                assert!(matches!(camera::view(), camera::View::Off));
                let required = if mode == "mirror-live" { vec![Hit::Set(panel::Setting::MirrorPick), Hit::Set(panel::Setting::MirrorForget), Hit::Set(panel::Setting::VCam)] } else if mirror { vec![Hit::CamStart] } else if mode=="home" { vec![Hit::GreetingReplay,Hit::HomeEdit,Hit::HomeLeft(2)] } else {
                    vec![Hit::HomeEdit, Hit::GreetingReplay, Hit::HomePick(12), Hit::HomeSlot(7), Hit::WEdit(panel::home::GREETING)]
                };
                for hit in required {
                    let r=hits.0.iter().find(|r| r.hit==hit).expect("missing button");
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                }
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                return Ok(());
            }
            #[cfg(debug_assertions)]
            if let Ok(mode) = std::env::var("ISLAND_CLIP_PREVIEW") {
                assert_eq!(app.capture, reg::get_bool("ShowInCapture", true));
                assert_eq!(app.music.only, reg::get_bool("MusicOnly", false));
                let (w, h) = if mode == "home" { HOME_WIDE } else { SQUARE };
                let page = if mode == "home" { panel::T_HOME } else { panel::T_CLIP };
                app.open = true;
                app.tab = page;
                app.music.home_left = 1;
                app.clips = ["Ghi chú đã ghim", "Nội dung cần xoá", "Mục giữ lại"].map(|s| clip::Item::text(s.into())).to_vec();
                app.clips[0].pinned = true;
                let mut canvas = Canvas::new(w, h, 1.6);
                canvas.rrect(0., 0., w, h, 22., [23, 23, 27], 1.);
                let info = SysInfo::default();
                let mut hits = Hits(Vec::new());
                let mut ctx = panel_ctx!(app,&info,&[],Some(Hit::ClipDelete(1)),None,[159,219,240],&[],page);
                ctx.tab_anim = (page, 1.);
                panel::draw(&mut canvas, &ctx, (0.,0.,w,h), 1., &mut hits);
                let center = |hit| {
                    let r = hits.0.iter().find(|r| r.hit == hit).expect("button");
                    let p = (r.x + r.w/2., r.y + r.h/2.);
                    assert_eq!(hits.at(p).unwrap().hit, hit);
                    p
                };
                let trash = center(Hit::ClipDelete(1));
                let start = center(Hit::Tab(panel::T_HOME));
                let end = center(Hit::Tab(panel::T_PHONE));
                app.hits = hits;
                app.mouse = Some(trash);
                app.press = Some((Hit::ClipDelete(1), trash));
                app.on_up();
                assert_eq!(app.clips.len(), 2);
                assert!(app.clips[0].pinned);
                assert_eq!(app.clips[1].text, "Mục giữ lại");
                let destination = app.page_order.iter().position(|&p| p == panel::T_PHONE).unwrap();
                app.chip_drag = Some((Hit::Tab(panel::T_HOME), start.0, false));
                app.on_move(end);
                app.on_up();
                assert_eq!(page, app.tab);
                assert_eq!(app.page_order[destination], panel::T_HOME);
                assert_eq!(app.page_order, panel::page_order(&tab_order, &reg::get_string("PageOrder").unwrap()));
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                return Ok(());
            }
            if let Ok(mode)=std::env::var("ISLAND_PLAYER_PREVIEW"){
                let compact=mode.contains("compact");
                let mini=mode.contains("mini");
                let (w,h)=if compact{SQUARE}else{HOME_WIDE};
                app.tab=panel::T_HOME;
                app.tab_from=panel::T_HOME;
                app.music.big=!mini;
                app.music.home_wide=!compact;
                let mut canvas=Canvas::new(w,h,1.5);
                canvas.rrect(0.,0.,w,h,22.,[22,22,34],1.);
                let mut info=SysInfo::default();
                info.clock="13:08".into();info.ymd=(2026,12,16,3);
                info.media=Some(sys::Media{title:"Evening over the hills".into(),artist:"The Paper Lanterns".into(),source:"YouTube Music".into(),playing:true,position:84.,duration:212.,sampled:Instant::now(),cover:None,video_url:None,avatar:None,players:1,shuffle:if mode.contains("unknown"){None}else{Some(true)},repeat:Some(0)});
                let mut hits=Hits(Vec::new());
                let lyric=(!app.lyrics_hidden).then(||panel::LyricView{cur:"Dòng lời thứ hai của bài hát đang phát".into(),next:"Dòng lời thứ ba của bài hát đang phát".into(),old:String::new(),p:1.,k:0.5,shift:0.,jump:true});
                let fx:Vec<_>=mode.contains("sync").then_some((Hit::LyricNow,1.)).into_iter().collect();
                let mut ctx=panel_ctx!(app,&info,&[],None,lyric,[188,144,255],&[],panel::T_HOME);
                ctx.tab_anim=(panel::T_HOME,1.);ctx.fx=&fx;
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                for hit in [Hit::Skip(false),Hit::Skip(true),Hit::Media(MediaCmd::Shuffle),Hit::Media(MediaCmd::Toggle),Hit::LyricsHide(!app.lyrics_hidden)]{
                    let r=hits.0.iter().find(|r|r.hit==hit).unwrap_or_else(||panic!("missing {hit:?}"));
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                }
                if app.lyrics_hidden {assert!(!hits.0.iter().any(|r|matches!(r.hit,Hit::LyricJump(_)|Hit::LyricShift(_)|Hit::LyricNow)));}
                else if !compact {assert!(hits.0.iter().any(|r|r.hit==Hit::LyricNow&&hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit==r.hit));}
                return Ok(());
            }
            if let Ok(mode) = std::env::var("ISLAND_SHELF_PREVIEW") {
                let (w,h) = if mode.contains("compact") { SQUARE } else { HOME_WIDE };
                app.tab = panel::T_SHELF;
                app.tab_from = panel::T_SHELF;
                app.shelf_filter = shelf::KIND_VIDEO + 1;
                if mode.contains("select") || mode.contains("confirm") {
                    app.shelf_selection = Some(shelf::Selection {
                        ids: [9000,9002].into_iter().collect(), confirm: mode.contains("confirm"), recycle_count: 2,
                    });
                }
                let mut canvas = Canvas::new(w,h,1.6);
                canvas.rrect(0.,0.,w,h,22.,[23,23,27],1.);
                let info = SysInfo::default();
                let mut hits = Hits(Vec::new());
                let mut ctx = panel_ctx!(app,&info,&[],None,None,[159,219,240],&[],panel::T_SHELF);
                ctx.tab_anim = (panel::T_SHELF,1.);
                ctx.shelf = shelf::demo_items().into_iter().take(4).enumerate().map(|(i,mut it)| {
                    it.name = format!("mig 2026-12-15 19-0{i}-42.mp4");
                    it.kind = shelf::KIND_VIDEO;
                    it.size = [43,107,31,37][i]*1_000_000;
                    if i > 0 { it.used = 0; }
                    it
                }).collect();
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                let check = |hit: Hit| {
                    let r = hits.0.iter().find(|r|r.hit==hit).expect("missing shelf button");
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                };
                check(Hit::ShelfSelect);
                if let Some(sel) = &app.shelf_selection {
                    check(Hit::ShelfToggle(9000));
                    check(if sel.confirm { Hit::ShelfConfirm } else { Hit::ShelfDelete });
                    if !sel.confirm { check(Hit::ShelfAll); }
                    assert!(!hits.0.iter().any(|r|matches!(r.hit,Hit::Shelf(_) | Hit::ShelfOpen(_) | Hit::ShelfDel(_))));
                } else {
                    check(Hit::ShelfOpen(9000));
                    check(Hit::ShelfFolder(9000));
                    check(Hit::ShelfDel(9000));
                }
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).expect("save shelf preview");
                return Ok(());
            }
            app.settings_page=std::env::var("ISLAND_OPEN").ok().and_then(|s|s.split(',').nth(1)?.parse().ok()).unwrap_or(0);
            if app.settings_page == panel::SP_SHORTCUTS && std::env::var_os("ISLAND_SHORTCUT_PICKER").is_some() {
                app.menu = Some(210);
            }
            let scroll=std::env::var("ISLAND_SW_SCROLL").ok().and_then(|s|s.parse().ok()).unwrap_or(0.);
            let id=std::env::var("ISLAND_SW_HOVER").unwrap_or_default();
            let mut canvas=Canvas::new(panel::SW_W,panel::SW_H,1.4);
            let mut info=SysInfo::default();
            info.ymd=(2026,12,17,4);
            info.clock="06:15".into();
            let mut hover=None;
            for _ in 0..2 {
                let fx:Vec<_>=hover.into_iter().map(|h|(h,1.)).collect();
                let mut hits=Hits(Vec::new());
                let ctx=panel_ctx!(app,&info,&[],hover,None,GREEN,&fx,panel::T_SETTINGS);
                panel::settings_window(&mut canvas,&ctx,None,scroll,(panel::SW_W,panel::SW_H),&mut hits);
                #[cfg(debug_assertions)]
                if std::env::var_os("ISLAND_CHECK_TABS").is_some() {
                    for p in &app.page_order {
                        let r = hits.0.iter().find(|r| r.hit == Hit::TabChip(*p)).expect("missing page toggle");
                        assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit, r.hit);
                    }
                }
                for r in &hits.0 {
                    if !matches!(r.hit,Hit::Set(panel::Setting::MenuClose)) && panel::hover_help::describe(r.hit).is_empty(){
                        eprintln!("Missing help: {:?}",r.hit);
                    }
                }
                hover=hits.0.iter().find(|r|format!("{:?}",r.hit)==id).map(|r|r.hit);
            }
            if !id.is_empty() {assert!(hover.is_some(),"missing preview control");}
            canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).expect("save settings preview");
            return Ok(());
        }
        APP.with(|c| *c.borrow_mut() = Some(Box::new(app)));
        with_app(|a| {
            a.canvas.scale = 0.0; // force place() to size everything for the real DPI
            a.place();
            // started over by a switch in Settings: they open again where they were
            if let Some(p) = guard::settings_page() {
                a.open_settings(Some(p));
            }
            // Debug: env ISLAND_WHATS_NEW=<version> opens what is new since that version
            if let Ok(v) = std::env::var("ISLAND_WHATS_NEW") {
                a.show_whats_new(&v);
            }
            // Debug: env ISLAND_OPEN=<tab>[,<settings page>][,<drop-down row id + 1>] opens the panel there (for screenshots)
            if let Ok(v) = std::env::var("ISLAND_OPEN") {
                let mut it = v.split(',').map(|n| n.trim().parse::<u8>().unwrap_or(0));
                // read the taskbar first: while open (and shown in captures) it is not read
                if a.taskbar {
                    a.sample_taskbar_color();
                }
                a.open = true;
                a.tab = it.next().unwrap_or(0).min(panel::TABS - 1);
                a.settings_page = it.next().unwrap_or(0);
                // settings: their window (the island stays closed)
                if a.tab == panel::T_SETTINGS {
                    // as if the gear were clicked on Home
                    a.tab = panel::T_HOME;
                    let p = a.settings_page;
                    a.open_settings(Some(p));
                }
                if a.tab == panel::T_WIDGET {
                    a.w_page = a.settings_page.min(widgets::LOVE_PAGE) as _;
                }
                a.menu = it.next().and_then(|m| m.checked_sub(1));
            }
            // Debug: env ISLAND_DEMO_CLIPS=1 fills the clipboard history with samples
            if std::env::var("ISLAND_DEMO_CLIPS").is_ok() {
                let samples = [
                    "Tiếng Việt có dấu đầy đủ",
                    "https://github.com/nameisminh/mig",
                    "#FF5733",
                    "Hello World from mig",
                    "ai@example.com",
                    "0912 345 678",
                    "fn main() {\n    println!(\"hi\");\n}",
                    "Dòng một bị ngắt\ngiữa câu khi copy từ PDF\nnày",
                    "Cuộc họp lúc 3 giờ chiều",
                    "rgb(40, 200, 120)",
                    "Mật khẩu wifi nhà",
                    "Một ghi chú nữa",
                ];
                for s in samples.iter().rev() {
                    a.clips.insert(0, clip::Item::text(s.to_string()));
                }
            }
            // Debug: env ISLAND_PEEK=<clip index | file path>[|<scroll px>] opens the preview sheet
            if let Ok(v) = std::env::var("ISLAND_PEEK") {
                let (what, scroll) = v.split_once('|').unwrap_or((&v, "0"));
                // "shelf:a;b": only put these files on the shelf
                if let Some(fs) = what.strip_prefix("shelf:") {
                    fs.split(';').for_each(|f| shelf::keep(f.to_string()));
                } else {
                match what.strip_prefix("clip:") {
                    // a clip with the text of this file
                    Some(f) => {
                        // "clip:files:a;b" copies those files
                        let it = match f.strip_prefix("files:") {
                            Some(fs) => clip::Item::files(&fs.split(';').map(str::to_string).collect::<Vec<_>>()),
                            None => clip::Item::text(std::fs::read_to_string(f).unwrap_or_default()),
                        };
                        a.sheet = Some(peek::clip(&it));
                        a.clips.insert(0, it.clone());
                        a.peek_src = Some(PeekSrc::Clip(it));
                    }
                    None => {
                        let name = what.rsplit(['/', '\\']).next().unwrap_or(what).to_string();
                        a.peek_rx = Some(peek::file(what.to_string(), name));
                        a.peek_src = Some(PeekSrc::File(what.to_string()));
                    }
                }
                }
                a.peek_scroll = scroll.parse().unwrap_or(0.0);
            }
            // Debug: env ISLAND_REC=<seconds>[,x,y,w,h] records that long right away (for testing)
            // Debug: env ISLAND_STAGE=1 opens the full-screen lyrics
            if std::env::var_os("ISLAND_STAGE").is_some() {
                a.toggle_stage();
            }
            // Debug: env ISLAND_ASK=<question> asks it in the Ask box (for screenshots)
            if let Ok(q) = std::env::var("ISLAND_ASK") {
                // ("~text": only typed, to see what is found)
                let typed = q.strip_prefix('~').map(String::from);
                a.ask_text = typed.clone().unwrap_or(q);
                if typed.is_none() { a.ask_submit(); } else { actions::index(); }
            }
            // Debug: env ISLAND_HOME=qr opens the QR tile's choice, =edit the tile editor
            match std::env::var("ISLAND_HOME").as_deref() {
                Ok("qr") => (a.home_layout.qr, a.music.big) = (true, false),
                Ok("qrlog") => (a.music.home_left, a.music.big) = (3, false),
                Ok("qrmake") => {
                    a.music.big = false;
                    a.home_tool(3);
                    a.w_text = "https://ming-dev.id.vn".into();
                }
                Ok("edit") => (a.home_layout.edit, a.music.big) = (Some(0), false),
                _ => {}
            }
            // Debug: env ISLAND_TODAY=1 fills the Today page with samples; =soon shows the event card
            if let Ok(v) = std::env::var("ISLAND_TODAY") {
                let now = ai::unix_now();
                if v == "soon" {
                    events::emit(Event::CalendarSoon { title: "Họp nhóm thiết kế tuần này".into(), start: now + 290, link: Some("https://meet.google.com/abc-defg-hij".into()) });
                }
                for (app, title, body) in [("Outlook", "Phòng nhân sự", "Lịch nghỉ Tết đã có, mời xem"), ("Telegram", "Nhóm du lịch", "Ai mang máy ảnh?"), ("Discord", "minh", "ê tối nay leo rank không? 5 người rồi đó"), ("Zalo", "Mẹ", "Cuối tuần con có về không?"), ("Slack", "#design", "Bản mới xong rồi, xem giúp mình nhé")] {
                    studio::remember(app, title, body, None, "");
                }
                a.todos = [("Gửi báo giá cho khách", false), ("Mua vé tàu về quê", false), ("Đọc 20 trang sách", false), ("Tưới cây", true)].map(|(t, done)| remind::Todo { text: t.into(), done, pin: false, at: 0, every: Default::default() }).to_vec();
                if v == "remind" {
                    a.todos[1].at = remind::unix_now() + 5 * 86400;
                    (a.todos[2].at, a.todos[2].every) = (remind::unix_now() + 3600, say_when::Every::Day);
                    a.show(Act::Remind { text: "Đọc 20 trang sách".into(), when: format!("{} · 21:00 · {}", tr("Reminder", "Nhắc việc"), say_when::Every::Day.name()) });
                }
                // (=otp | rain | limit: those cards)
                let card = match v.as_str() {
                    "otp" => Some(Act::Notif { app: "Tin nhắn".into(), title: "Ngân hàng ABC".into(), body: "Mã OTP của bạn là 482913, có hiệu lực trong 3 phút.".into(), icon: None, aumid: String::new(), count: 1 }),
                    "rain" => Some(Act::Info { icon: IC_RAIN, label: tr("Rain soon", "Sắp mưa").into(), state: "khoảng 15:00 · 80%".into(), on: false }),
                    "limit" => Some(Act::Info { icon: '\u{E916}', label: "Google Chrome".into(), state: format!("{} · {}", usage::hm(7200), tr("time's up for today", "hết giờ hôm nay")), on: false }),
                    _ => None,
                };
                if let Some(card) = card {
                    a.show(card);
                    if let Some((_, until)) = a.act.as_mut() { *until = Instant::now() + Duration::from_secs(30); }
                }
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(1));
                    let ev = |t: i64, name: &str| {
                        let (y, m, d) = lunar::civil_from_days(t.div_euclid(86400));
                        let s = t.rem_euclid(86400);
                        format!("BEGIN:VEVENT\r\nDTSTART:{y:04}{m:02}{d:02}T{:02}{:02}00Z\r\nSUMMARY:{name}\r\nEND:VEVENT\r\n", s / 3600, s / 60 % 60)
                    };
                    let list = [ev(now + 1500, "Họp nhóm thiết kế\r\nLOCATION:https://meet.google.com/abc-defg-hij"), ev(now + 86400, "Khám răng"), ev(now + 3 * 86400, "Sinh nhật mẹ")].concat();
                    ical::demo(&format!("BEGIN:VCALENDAR\r\n{list}END:VCALENDAR\r\n"));
                    events::emit(Event::Redraw);
                });
            }
            // Debug: env ISLAND_LOVE=<n> clicks that button of the love page (love::KISS…) after two seconds; =days, =link open
            // its sheets; =aside, =help the other sides of that one (forgotten password, account; the other one's code), =erase and
            // =out the first click on Delete and on Sign out there;
            // =got, =said: kisses or words come from the other one; =send: they go there, every 8 seconds
            // =bond: choosing what the two are
            if let Ok(v) = std::env::var("ISLAND_LOVE") {
                if v == "bond" { a.widget_edit(love::BOND); }
                else { std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(2));
                    match v.parse() {
                        Ok(what) => panel::love_touch(what),
                        _ if ["link", "aside", "help", "erase", "out", "wipe"].contains(&v.as_str()) => {
                            panel::love_link(true);
                            together::turn(match v.as_str() { "wipe" => together::WIPE, "aside" | "erase" | "out" => together::ACCOUNT, "help" => together::HELP, _ => together::FRONT });
                            if v == "erase" { panel::love_sure(Hit::LoveErase); }
                            if v == "out" { panel::love_sure(Hit::LoveOut); }
                        }
                        _ if v == "got" => for _ in 0..3 { events::emit(Event::Love(together::News::Got { what: love::KISS, text: String::new() })); },
                        _ if v == "moods" => panel::love_moods(true),
                        _ if v == "log" => panel::love_log(true),

                        // =photo: the picture of the count, to the file ISLAND_PHOTO (not saved, not copied)
                        _ if v == "photo" => {
                            std::thread::sleep(Duration::from_secs(1));
                            let t = windows::Win32::System::SystemInformation::GetLocalTime();
                            if let (Some((w, h, mut px)), Ok(to)) = (panel::love_photo((t.wYear, t.wMonth, t.wDay)), std::env::var("ISLAND_PHOTO")) {
                                px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                                let size = tiny_skia::IntSize::from_wh(w, h).unwrap();
                                tiny_skia::Pixmap::from_vec(px, size).unwrap().save_png(to).unwrap();
                            }
                        }
                        // =pick: what to send; =shot: the picture ISLAND_PHOTO (or the drawing of that number) about to be sent; =post: sent; =see: the first that came
                        _ if v == "see" => panel::love_words(love::PIC, "1"),
                        _ if ["pick", "shot", "post"].contains(&v.as_str()) => {
                            let what = std::env::var("ISLAND_PHOTO").unwrap_or_default();
                            match what.parse() {
                                _ if v == "pick" => love_pic::pick(),
                                Ok(i) => love_pic::drawing(i),
                                _ => love_pic::choose(what),
                            }
                            panel::love_shot(true);
                            while v == "post" && love_pic::view().is_some_and(|v| v.pic.is_none() && v.why.is_empty()) { std::thread::sleep(Duration::from_millis(100)); }
                            if v == "post" { std::thread::sleep(Duration::from_secs(1)); love_pic::send(); }
                        }
                        // (with "sing": the song was sent from over there, and its card)
                        _ if v == "song" => panel::love_song("🎵 Nơi này có anh · Sơn Tùng M-TP".into()),
                        _ if v == "sing" => events::emit(Event::Love(together::News::Got { what: love::WORDS, text: "🎵 Nơi này có anh · Sơn Tùng M-TP https://youtu.be/dQw4w9WgXcQ".into() })),
                        _ if v == "send" => for n in 0.. {
                            let (what, text) = [(love::KISS, String::new()), (love::WORDS, love::line(love::WORDS, None).1), (love::HUG, String::new())][n % 3].clone();
                            together::send(what, &text);
                            std::thread::sleep(Duration::from_secs(8));
                        },
                        _ if v == "said" => events::emit(Event::Love(together::News::Got { what: love::WORDS, text: love::line(love::WORDS, None).1 })),
                        _ => panel::love_days(true),
                    }
                    events::emit(Event::Redraw);
                }); }
            }
            // Debug: env ISLAND_CITY=<text> opens the city list on the Weather page (ISLAND_OPEN=1) with it typed
            if let Ok(v) = std::env::var("ISLAND_CITY") {
                a.widget_edit(weather::EDIT);
                a.w_text = v;
            }
            // Debug: env ISLAND_QR=<text> shows the card of a scanned QR code
            if let Ok(t) = std::env::var("ISLAND_QR") {
                if let Some((w, h, px)) = saved::picture(&t) {
                    events::emit(Event::QrFound(Some((t, w, h, px))));
                }
            }
            // Debug: env ISLAND_IMGTEXT=<file.png> reads it like a copied picture and shows its card
            if let Ok(p) = std::env::var("ISLAND_IMGTEXT") {
                std::thread::spawn(move || {
                    let Ok(pm) = tiny_skia::Pixmap::load_png(&p) else { return };
                    let (w, h) = (pm.width(), pm.height());
                    let bgra: Vec<u8> = pm.data().chunks(4).flat_map(|c| [c[2], c[1], c[0], c[3]]).collect();
                    let (tw, th, pic) = thumb(w, h, &bgra, 96);
                    let r = ocr::picture_text(w, h, pm.data().to_vec());
                    if let Some(t) = r {
                        events::emit(Event::ImageText(t.trim().to_string(), (tw, th, Arc::new(pic))));
                    }
                });
            }
            // Debug: env ISLAND_TR=<text>|<translation> fills the translator (no network)
            if let Ok(v) = std::env::var("ISLAND_TR") {
                let (s, o) = v.split_once('|').unwrap_or((&v, ""));
                a.tr_box.set(s.replace("\\n", "\n"));
                (a.tr_out, a.tr_from) = (o.replace("\\n", "\n"), "en".into());
                // ISLAND_TR_PICK=1 / 2: the source / target language list open; =3: a selection
                match std::env::var("ISLAND_TR_PICK").as_deref() {
                    Ok("1") => a.tr_pick = Some(true),
                    Ok("2") => a.tr_pick = Some(false),
                    Ok("3") => a.tr_box.go(9, true),
                    _ => {}
                }
            }
            // Debug: env ISLAND_OCR=x,y,w,h copies the text in that screen area right away
            if let Ok(v) = std::env::var("ISLAND_OCR") {
                let n: Vec<i32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if let [x, y, w, h] = n[..] {
                    ocr::start(RECT { left: x, top: y, right: x + w, bottom: y + h }, std::env::var_os("ISLAND_OCR_TR").is_some());
                }
            }
            // Debug: env ISLAND_REC_LONG=<minutes> acts as if a recording had run that long
            if let Some(m) = std::env::var("ISLAND_REC_LONG").ok().and_then(|v| v.parse().ok()) {
                record::pretend(Some(m));
            }
            if std::env::var("ISLAND_REC").is_ok_and(|v| v == "pick") {
                a.rec_prefs.region = true;
                let mut r = RECT::default();
                let _ = GetWindowRect(GetDesktopWindow(), &mut r);
                select::open(r, select::Purpose::Record);
            } else if let Ok(v) = std::env::var("ISLAND_REC") {
                let n: Vec<i32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                let secs = n.first().copied().unwrap_or(5).max(1) as u64;
                let area = (n.len() >= 5).then(|| (n[1], n[2], n[3], n[4]));
                a.rec_at = Some((Instant::now() + Duration::from_secs(1), area));
                // ISLAND_REC_PAUSE=<seconds>: paused for that long halfway
                let pause = std::env::var("ISLAND_REC_PAUSE").ok().and_then(|v| v.parse().ok());
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(1) + Duration::from_secs(secs) / 2);
                    if let Some(p) = pause {
                        record::toggle_pause();
                        std::thread::sleep(Duration::from_secs(p));
                        record::toggle_pause();
                    }
                    std::thread::sleep(Duration::from_secs(secs) / 2);
                    record::stop();
                });
            }
        });
        tray::add(hwnd);
        // Explorer's right-click "Convert with mig" on images (kept in the current language)
        reg::register_convert_menu(tr("Convert with mig", "Đổi định dạng với mig"));
        // Preserve explicit bindings, including a disabled palette shortcut.
        for slot in 0..keys::HOTKEYS {
            let hk = keys::hotkey(slot);
            if !keys::register(hwnd, slot, hk) {
                events::log(&format!("hotkey: {} is taken by another app", keys::name(hk)));
            }
        }
        shelf::register(hwnd);
        // the phone remote comes back on if it was on (the mig phone app stays paired)
        remote::resume();
        together::resume();
        let _ = AddClipboardFormatListener(hwnd);

        // The silent installer waits for this version's island, not just its watcher.
        // Windows releases the process-owned handle when the island exits.
        if std::env::var_os("ISLAND_SNAP").is_none() {
            let ready = windows::core::HSTRING::from(format!("Local\\mig.ready.{}", env!("CARGO_PKG_VERSION")));
            let _ = CreateMutexW(None, false, &ready);
        }

        // Frame loop: while moving, render once per display refresh (DwmFlush waits for vsync);
        // when still, sleep until input arrives or 60 ms pass (for clock / outside-click polling).
        let mut msg = MSG::default();
        let mut last_frame = Instant::now();
        // Only on a normal launch. Settings restarts and offscreen captures keep their own view.
        let preview = std::env::var_os("ISLAND_SNAP").is_some() || std::env::var_os("ISLAND_OPEN").is_some();
        if greeting::enabled(sys::reduce_motion(), &args, preview) {
            with_app(|a| a.greeting = Some(greeting::Greeting::startup(last_frame)));
        }
        let mut shell_glass=setwin::ShellGlass::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            shell_glass.sync();
            let mut motion = Motion::Still;
            let mut hidden=false;
            let mut charts=false;
            with_app(|a| {motion = a.tick();hidden=!a.shown && a.sw.is_none();charts=a.charts});
            // the settings window's highlights fade and its page glides at the full frame rate
            with_app(|a| {
                if a.sw_tick() && matches!(motion, Motion::Still | Motion::Bars) {
                    motion = Motion::Soft;
                }
            });
            frame_log(matches!(motion, Motion::Shape | Motion::Soft));
            motion_log(motion);
            events::thread_cpu("main");
            // on battery / Battery saver: ~60 fps animations, slower bars and idle polling
            let saving = sys::power_saving();
            // wait for the display's next refresh(es), at least `gap` after the last frame
            let vsync = |gap: u64| {
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(8));
                    return vsync::Wait::Timer;
                }
                // skip refreshes on a fast screen so frames land evenly `gap` apart, still on vsync
                while last_frame.elapsed() < Duration::from_micros(gap) {
                    if DwmFlush().is_err() {
                        break;
                    }
                }
                vsync::Wait::Vsync
            };
            let waited = match motion {
                // anything sliding, growing or fading: one frame per display refresh
                Motion::Shape | Motion::Soft => vsync(if saving { SAVER_FRAME_US } else { 0 }),
                // the bars, the rippling edge, the eyes: at a rate that suits this screen
                Motion::Bars if !saving => vsync(vsync::calm_gap(vsync::period())),
                Motion::Bars => {
                    MsgWaitForMultipleObjects(None, false, 50, QS_ALLINPUT);
                    vsync::Wait::Timer
                }
                Motion::Still if charts && !hidden => {
                    MsgWaitForMultipleObjects(None, false, 25, QS_ALLINPUT);
                    vsync(0)
                }
                Motion::Still => {
                    MsgWaitForMultipleObjects(None, false, if hidden || extras::eco() { 180 } else if saving { IDLE_MS * 2 } else { IDLE_MS }, QS_ALLINPUT);
                    vsync::Wait::Idle
                }
            };
            with_app(|a| a.waited = waited);
            last_frame = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn individual_tab_order_preserves_hidden_pages_and_legacy_settings() {
        use panel::*;
        let groups = [2, 0, 1, 3, 4, 5];
        let mut order = page_order(&groups, "");
        assert_eq!(&order[..5], &[T_CLIP, T_SHELF, T_HOME, T_TODAY, T_WEATHER]);
        move_page(&mut order, T_WEATHER, T_CLIP);
        assert_eq!(&order[..5], &[T_WEATHER, T_CLIP, T_SHELF, T_HOME, T_TODAY]);
        let hidden = expanded_hidden(1 << group_of(T_CLIP));
        assert!(page_list(&order, 1 << T_CLIP).contains(&T_SHELF));
        assert!(!page_list(&order, 1 << T_CLIP).contains(&T_CLIP));
        assert_eq!(&page_list(&order, hidden)[..2], &[T_WEATHER, T_HOME]);
        move_page(&mut order, T_WEATHER, T_TODAY);
        assert_eq!(order, page_order(&groups, "3,3,4,8,255,bad"));
        assert_eq!(page_list(&order, 0), order);
        assert!(!order.contains(&T_SETTINGS));
        // a new page (saved before it existed) comes in beside its neighbour, not at the end
        assert_eq!(&page_order(&groups, "6,3")[..2], &[T_ASK, T_TRANSLATE]);
    }

    fn test_wave() -> wave::Liquid {
        let mut liquid = wave::Liquid::default();
        let pull = wave::Pull { cursor: Some((0.5, 1.0)), level: 0.5, width: wave::perimeter(120.0, 12.0), amount: 2, bands: None };
        for _ in 0..120 {
            liquid.step(1.0 / 60.0, &pull);
        }
        liquid
    }

    #[test]
    fn wave_fade_only_scales_the_outward_displacement() {
        let water = test_wave();
        for dir in [-1.0, 1.0] {
            let frame = |amount| water.around(20.0, 80.0, 120.0, 12.0, dir, true, amount);
            let (flat, base) = frame(0.0);
            let (half, middle) = frame(0.5);
            let (full, end) = frame(1.0);
            assert_eq!(base, middle);
            assert_eq!(base, end);
            for ((a, b), c) in flat.iter().zip(half).zip(full) {
                assert!(((a.0 + c.0) * 0.5 - b.0).abs() < 0.001);
                assert!(((a.1 + c.1) * 0.5 - b.1).abs() < 0.001);
                assert!((c.1 - a.1) * dir >= 0.0);
            }
        }
    }

    #[test]
    fn taskbar_wave_preview() {
        let Some(path) = std::env::var_os("ISLAND_WAVE_PREVIEW") else { return };
        let mut water = wave::Liquid::default();
        for _ in 0..120 {
            water.step(1./60.,&wave::Pull{cursor:None,level:0.65,width:wave::perimeter(230.,18.),amount:2,bands:None});
        }
        let mut c=Canvas::new(254.,76.,2.);
        let (outer,base)=water.around(12.,28.,230.,18.,-1.,true,1.);
        let body=draw::standing_path(12.,28.,230.,76.,76.,18.,8.,true);
        c.fill(draw::join_wave(body,&outer,&base),[13,15,29],1.);
        let accent=[147,113,255];
        c.wave_rim(&outer,accent,1.);
        let mut info=SysInfo::default();
        let title="Dạo Này — Obito";
        info.media=Some(sys::Media{title:title.into(),artist:"Obito".into(),source:"YouTube Music".into(),
            position:0.,duration:0.,sampled:Instant::now(),playing:true,cover:None,video_url:None,avatar:None,players:1,shuffle:None,repeat:None});
        let opts=PillOpts{eyes:None,ctrl:false,hover:None,line:Some(title),roll:None,kara:1.,side:None,accent:Some(accent),
            timer:None,shutdown:None,pins:&[],pins_left:0,minimal:false};
        draw_pill(&mut c,&info,(12.,28.,230.,48.),1.,0.3,&opts,&mut Hits(Vec::new()));
        c.pm.save_png(path).unwrap();
    }

    #[test]
    fn wave_rim_keeps_its_color_at_fractional_scales() {
        let liquid=test_wave();
        for scale in [1.,1.15,1.25,1.5,1.75,2.] {
            for dir in [-1.,1.] {
                let (outer,_)=liquid.around(12.,30.25,230.,18.,dir,true,1.);
                let mut c=Canvas::new(254.,60.,scale);
                c.wave_rim(&outer,[140,104,252],1.);
                for (x,y) in &outer {
                    let x=(x*scale) as u32;
                    let y=(y*scale) as u32;
                    let peak=(x-1..=x+1).flat_map(|i|(y-1..=y+1).map(move |j|(i,j)))
                        .map(|(i,j)|c.pm.pixel(i,j).unwrap().blue()).max().unwrap();
                    assert!(peak>=205,"scale {scale} dir {dir} at {x},{y}: {peak}");
                }
            }
        }
    }

    #[test]
    fn wave_overlap_is_opaque_on_each_outline() {
        let liquid = test_wave();
        for (path, edge, dir, clockwise) in [
            (draw::standing_path(20.0, 40.0, 120.0, 120.0, 120.0, 12.0, 8.0, true), 40.0, -1.0, true),
            (draw::rrect_path(20.0, 40.0, 120.0, 80.0, 12.0), 40.0, -1.0, true),
            (draw::rrect_path(20.0, 40.0, 120.0, 80.0, 12.0), 120.0, 1.0, true),
            (draw::hanging_path(20.0, 40.0, 120.0, 120.0, 12.0, 8.0), 120.0, 1.0, false),
        ] {
            let (outer, base) = liquid.around(20.0, edge, 120.0, 12.0, dir, clockwise, 1.0);
            let shape = draw::join_wave(path, &outer, &base);
            for scale in [1.0, 1.15, 1.5, 2.0] {
                let mut c = Canvas::new(160.0, 160.0, scale);
                c.fill(shape.clone(), [32, 27, 48], 1.0);
                let y = (edge * scale).round() as u32;
                for row in y - 4..=y + 4 {
                    assert_eq!(c.pm.pixel((80.0 * scale) as u32, row).unwrap().alpha(), 255, "{dir} {clockwise} {scale} {row}");
                }
            }
        }
    }

    #[test]
    fn standing_wave_leaves_no_holes_in_the_panel() {
        let (x, y, w, jy, r) = (20.0, 40.0, 300.0, 300.0, CARD_RADIUS);
        let mut liquid = wave::Liquid::default();
        let mut bands = [0.0; crate::spectrum::BANDS];
        for i in 0..240 {
            for (j, b) in bands.iter_mut().enumerate() { *b = ((i * 7 + j * 13) % 10) as f32 / 10.0; }
            let pull = wave::Pull { cursor: Some(((i % 50) as f32 / 50.0, 1.0)), level: 1.0, width: wave::perimeter(w, r), amount: wave::LEVELS - 1, bands: Some(bands) };
            liquid.step(1.0 / 60.0, &pull);
            if i % 20 != 19 { continue; }
            for scale in [1.0, 1.25, 1.5] {
                let panel = draw::standing_path(x, y, w, jy, jy, r, 14.0, true);
                let mut solo = Canvas::new(340.0, 320.0, scale);
                paint_classic_panel(&mut solo, panel.clone(), [24, 24, 28], y, jy);
                let (outer, base) = liquid.around(x, y, w, r, -1.0, true, 1.0);
                // the rows cleared and sent each frame start 40 px above the panel (taskbar mode)
                assert!(outer.iter().all(|p| p.1 > y - 40.0), "the wave rises past the rows drawn");
                let mut c = Canvas::new(340.0, 320.0, scale);
                paint_classic_panel(&mut c, draw::join_wave(panel, &outer, &base), [24, 24, 28], y, jy);
                for (a, b) in solo.pm.pixels().iter().zip(c.pm.pixels()) {
                    assert!(a.alpha() < 255 || b.alpha() == 255, "hole at frame {i}, scale {scale}");
                }
            }
        }
    }

    #[test]
    fn standing_wave_continues_the_panel_highlight() {
        let (outer, base) = test_wave().around(20.0, 40.0, 120.0, 12.0, -1.0, true, 1.0);
        let panel = draw::standing_path(20.0, 40.0, 120.0, 140.0, 140.0, 12.0, 8.0, true);
        let shape = draw::join_wave(panel, &outer, &base);
        let mut c = Canvas::new(160.0, 160.0, 1.0);
        paint_classic_panel(&mut c, shape.clone(), [24, 24, 28], 40.0, 140.0);
        let peak = c.pm.pixel(80, 32).unwrap();
        assert_eq!(peak.alpha(), 255);
        assert_eq!(peak, c.pm.pixel(80, 39).unwrap());
        assert!(peak.red().abs_diff(c.pm.pixel(80, 40).unwrap().red()) <= 1);
        assert!(peak.red() > c.pm.pixel(80, 135).unwrap().red());

        // A uniform blurred screen isolates the highlight from the wallpaper.
        let mut glass = tiny_skia::Pixmap::new(16, 16).unwrap();
        glass.fill(tiny_skia::Color::from_rgba8(120, 90, 80, 255));
        paint_glass(&mut c, shape.as_ref(), &glass, (160.0, 160.0), 1.0, 40.0);
        assert_eq!(c.pm.pixel(80, 32), c.pm.pixel(80, 39));
        assert!(c.pm.pixel(80, 32).unwrap().red() > peak.red());
    }

    #[test]
    fn full_screen_apps_menu() {
        assert_eq!(exe_label(r"c:\games\valorant\valorant.exe"), "valorant");
        assert_eq!(exe_label("vlc"), "vlc");
        let show = vec![r"c:\b.exe".to_string()];
        let seen = vec![r"c:\a.exe".to_string(), r"c:\b.exe".to_string(), r"c:\c.exe".to_string()];
        // the chosen first, each app once
        assert_eq!(fs_menu_apps(&show, &seen), vec![r"c:\b.exe", r"c:\a.exe", r"c:\c.exe"]);
    }

    /// The drop helper's news reaches the island: what the drag carries, where, and the drop.
    #[test]
    fn drop_helper_news() {
        let me = std::env::current_exe().unwrap().display().to_string();
        let msg = |s: String| s.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(shelf::from_helper(&msg(format!("{}\t10\t20\n{me}\nC:\\nope\\gone.txt", shelf::DRAG_IN))), Some(shelf::DRAG_IN));
        assert_eq!(shelf::dragging(), Some((vec![me.clone()], (10, 20))));
        assert_eq!(shelf::from_helper(&msg(format!("{}\t30\t40\n", shelf::DRAG_MOVE))), Some(shelf::DRAG_MOVE));
        assert_eq!(shelf::dragging().map(|d| d.1), Some((30, 40)));
        assert_eq!(shelf::from_helper(&msg(format!("{}\t50\t60\n{me}", shelf::DRAG_DROP))), Some(shelf::DRAG_DROP));
        assert_eq!(shelf::dragging(), None);
        assert_eq!(shelf::take_drop(), (vec![me], (50, 60)));
        assert_eq!(shelf::from_helper(&msg("junk".into())), None);
    }

    /// The drop helper starts as a child of Explorer, shows its catch zone where the island puts
    /// it (the pointer finds it there), and leaves when its island is gone.
    #[test]
    #[ignore = "starts target\\debug\\mig.exe and opens windows"]
    fn drop_helper_runs() {
        unsafe {
            let exe = std::env::current_dir().unwrap().join(r"target\debug\mig.exe");
            assert!(exe.is_file(), "build mig first");
            // a stand-in island
            let island = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("island"), WS_POPUP, 0, 0, 1, 1, None, None, None, None).unwrap();
            shelf::start_helper(&exe, island);
            let name = HSTRING::from((island.0 as isize).to_string());
            let mut helper = None;
            for _ in 0..50 {
                if let Ok(h) = FindWindowW(w!("mig.dropzone"), &name) {
                    helper = Some(h);
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let helper = helper.expect("the helper's window");
            let mut pid = 0u32;
            GetWindowThreadProcessId(helper, Some(&mut pid));
            assert_ne!(pid, std::process::id());
            // as the island does: put it somewhere, the pointer meets it there
            let _ = SetWindowPos(helper, Some(HWND_TOPMOST), 300, 300, 200, 100, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            assert_eq!(WindowFromPoint(POINT { x: 400, y: 350 }), helper);
            let _ = DestroyWindow(island);
            for _ in 0..40 {
                if !IsWindow(Some(helper)).as_bool() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            panic!("the helper stayed after its island went");
        }
    }

    /// The drop targets: a tile each, side by side under the title, inside the island.
    #[test]
    fn drop_targets() {
        let r = (0.0, 0.0, DROP_SIZE.0, DROP_SIZE.1);
        let tiles = drop_tiles(r, 3);
        assert_eq!(tiles.len(), 3);
        assert!(tiles.iter().all(|t| t.0 >= 0.0 && t.0 + t.2 <= DROP_SIZE.0 && t.1 + t.3 <= DROP_SIZE.1));
        assert!(tiles[0].0 + tiles[0].2 < tiles[1].0);
        assert_eq!(drop_zones(&["a.png".into(), "b.jpg".into()]), vec![DROP_SHELF, DROP_PHONE, DROP_CONVERT]);
        assert_eq!(drop_zones(&["a.png".into(), "b.pdf".into()]), vec![DROP_SHELF, DROP_PHONE]);
    }

    /// Debug picture of the drop targets (ISLAND_DROP_PNG=<folder>): frames of the pop-in, and
    /// each tile lit.
    #[test]
    #[ignore = "writes pictures"]
    fn drop_targets_picture() {
        let dir = std::env::var("ISLAND_DROP_PNG").unwrap_or_else(|_| ".".into());
        let shots: [(&str, f32, [f32; 3]); 5] = [
            ("pop-1", 0.12, [0.0; 3]),
            ("pop-2", 0.24, [0.0; 3]),
            ("idle", 1.0, [0.35, 0.0, 0.0]),
            ("phone", 1.3, [0.0, 1.0, 0.0]),
            ("convert", 1.6, [0.0, 0.0, 1.0]),
        ];
        for (name, t, g) in shots {
            let mut c = Canvas::new(DROP_SIZE.0 + 40.0, DROP_SIZE.1 + 40.0, 2.0);
            let r = (20.0, 20.0, DROP_SIZE.0, DROP_SIZE.1);
            c.rrect(r.0, r.1, r.2, r.3, 28.0, [0, 0, 0], 1.0);
            let zones = vec![(DROP_SHELF, g[0]), (DROP_PHONE, g[1]), (DROP_CONVERT, g[2])];
            draw_drop(&mut c, 3, "holiday.png", &zones, t, r, 1.0);
            c.pm.save_png(format!("{dir}/drop-{name}.png")).unwrap();
        }
    }

    /// The drop catch zone: the island's outline grown on every side, never off its monitor.
    #[test]
    fn drop_catch_zone() {
        let mon = (0, 0, 1920, 1080);
        assert_eq!(shelf::catch_rect((860, 0, 1060, 40), 90, mon), (770, 0, 1150, 130));
        assert_eq!(shelf::catch_rect((10, 1040, 200, 1080), 90, mon), (0, 950, 290, 1080));
    }

    /// The catch zone is all but invisible (alpha 1), yet the pointer still finds it there: what
    /// a drag-and-drop asks (WindowFromPoint) to pick the window a file is over.
    #[test]
    #[ignore = "opens a window on the screen"]
    fn drop_catch_zone_is_hit() {
        unsafe {
            let _ = OleInitialize(None);
            let island = HWND(std::ptr::null_mut());
            shelf::register(island);
            shelf::catch_zone(Some((300, 300, 500, 400)));
            let found = || {
                let mut class = [0u16; 64];
                let n = GetClassNameW(WindowFromPoint(POINT { x: 400, y: 350 }), &mut class) as usize;
                String::from_utf16_lossy(&class[..n])
            };
            let first = found();
            // the island raised over the taskbar in the middle of the drag: the zone stays above it
            let isl = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("BUTTON"), w!(""), WS_POPUP | WS_VISIBLE, 350, 320, 100, 60, None, None, None, None).unwrap();
            let raise = |to| SetWindowPos(isl, Some(to), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE).unwrap();
            raise(HWND_TOPMOST);
            let covered = found(); // what used to happen
            raise(shelf::island_top());
            let kept = found();
            shelf::catch_zone(None);
            let alone = shelf::island_top();
            let _ = DestroyWindow(isl);
            assert_eq!((first.as_str(), covered.as_str(), kept.as_str()), ("mig.dropzone", "Button", "mig.dropzone"));
            assert_eq!(alone, HWND_TOPMOST);
        }
    }

    /// "Dynamic over full screen": short news brings the island up, a recording or a download
    /// still running doesn't (it would stay over the game for minutes).
    #[test]
    fn what_pops_over_full_screen() {
        assert!(pops_over_fullscreen(&Act::Volume { level: 0.5, muted: false }));
        assert!(pops_over_fullscreen(&Act::Alarm { label: "x".into(), time: "7:00".into() }));
        assert!(!pops_over_fullscreen(&Act::Rec { secs: 3 }));
        assert!(pops_over_fullscreen(&Act::RecLong { mins: 10 }));
        assert!(!pops_over_fullscreen(&Act::Voice { secs: 3 }));
        let dl = |done| Act::Progress { kind: 0, name: "a.zip".into(), pct: Some(0.5), detail: String::new(), done, path: None };
        assert!(!pops_over_fullscreen(&dl(false)));
        assert!(pops_over_fullscreen(&dl(true)));
    }

    /// The shape follows a notch's cubic-bezier(0.3, 1.25, 0.4, 1) over 0.5 s.
    #[test]
    fn shape_moves_like_a_notch() {
        let mut sp = Spring::new(0.0);
        let at = |ms: u32| {
            let mut sp2 = Spring::new(0.0);
            sp2.aim(100.0);
            for _ in 0..ms * 480 / 1000 {
                sp2.step_shape(100.0, 1.0 / 480.0);
            }
            sp2.pos
        };
        // off at once, most of the way by 120 ms, a soft overshoot, settled by 0.5 s
        assert!((at(40) - 31.5).abs() < 3.0, "{}", at(40));
        assert!((at(120) - 77.8).abs() < 3.0, "{}", at(120));
        assert!(at(280) > 100.5 && at(280) < 103.5, "{}", at(280));
        assert!((at(500) - 100.0).abs() < 1.2, "{}", at(500));
        // a drift of a few px does not set it off again
        sp.aim(100.0);
        sp.step_shape(100.0, 0.01);
        let v = sp.vel;
        sp.aim(103.0);
        assert_eq!(sp.vel, v);
    }

    #[test]
    fn quick_text_fixes() {
        assert_eq!(no_accents("Tiếng Việt đẹp ĐÂU"), "Tieng Viet dep DAU");
        assert_eq!(join_lines("dòng một\nnối tiếp\n\nđoạn hai"), "dòng một nối tiếp\n\nđoạn hai");
    }

    #[test]
    fn see_through_taskbar() {
        let solid = vec![[32u8, 32, 36]; 400];
        let desk: Vec<Rgb> = (0..400).map(|i| [(i / 4) as u8, 20, 90]).collect();
        // Windows' own taskbar: one color, unlike the desktop above it
        assert!(!see_through(&solid, &desk));
        // clear taskbar: the wallpaper runs on from the desktop
        assert!(see_through(&desk, &desk));
        // blurred wallpaper behind it: not one color, even if it differs from the row above
        let blur: Vec<Rgb> = desk.iter().map(|p| [p[0] / 2 + 60, 10, 40]).collect();
        assert!(see_through(&blur, &solid));
        // a plain wallpaper the same color as nothing above (a window there): still solid
        assert!(!see_through(&solid, &[]));
    }
}

/// The bottom corner radius of the island at height `h` (same as the notch's): the liquid edge
/// starts and ends where the corners end.
fn liquid_corner(h: f32) -> f32 {
    let base=(14.0 + (h - 40.0).max(0.0) * 0.06).min(30.0);
    (h/2.).min(base+(extras::radius(base)-base)*smoothstep(50.,160.,h))
}

/// Debug: with env ISLAND_PROF set, log every 10 s how many frames each kind of motion asked
/// for (what keeps the loop awake).
fn motion_log(m: Motion) {
    thread_local! {
        static M: RefCell<(bool, [u32; 4], Instant)> = RefCell::new((std::env::var_os("ISLAND_PROF").is_some(), [0; 4], Instant::now()));
    }
    M.with(|s| {
        let s = &mut *s.borrow_mut();
        if !s.0 {
            return;
        }
        s.1[m as usize] += 1;
        if s.2.elapsed() >= Duration::from_secs(10) {
            let [still, bars, soft, shape] = s.1;
            events::log(&format!("frames / 10 s: still {still}, bars {bars}, soft {soft}, shape {shape}"));
            *s = (true, [0; 4], Instant::now());
        }
    });
}

/// Debug: with env ISLAND_PROF set, log the average (and worst) time of render and present every
/// 120 frames, or when the tab shown changes (`tab`: -1 closed).
fn prof(render: Duration, present: Duration, tab: i32) {
    thread_local! {
        static P: RefCell<(bool, u32, f32, f32, f32, i32)> = RefCell::new((std::env::var_os("ISLAND_PROF").is_some(), 0, 0.0, 0.0, 0.0, -2));
    }
    P.with(|p| {
        let p = &mut *p.borrow_mut();
        if !p.0 {
            return;
        }
        if p.5 == -2 {
            // the first picture: how long after the program was started
            use windows::Win32::Foundation::FILETIME;
            let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let now = unsafe {
                let _ = windows::Win32::System::Threading::GetProcessTimes(windows::Win32::System::Threading::GetCurrentProcess(), &mut c, &mut x, &mut k, &mut u);
                windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime()
            };
            let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
            events::log(&format!("start: first picture after {} ms, CPU {} ms", (n(now) - n(c)) / 10_000, (n(k) + n(u)) / 10_000));
        }
        if (p.1 == 120 || tab != p.5) && p.1 > 0 {
            let n = p.1 as f32;
            events::log(&format!("prof: tab {} render {:.2} ms (worst {:.2}), present {:.2} ms, {} frames", p.5, p.2 / n, p.4, p.3 / n, p.1));
            *p = (true, 0, 0.0, 0.0, 0.0, tab);
        }
        p.5 = tab;
        let r = render.as_secs_f32() * 1000.0;
        p.1 += 1;
        p.2 += r;
        p.3 += present.as_secs_f32() * 1000.0;
        p.4 = p.4.max(r);
    });
}

impl App {
    /// The screen behind the island's window, blurred (taken again twice a second, so a video or
    /// a window moved behind shows through as it changes).
    fn frost(&mut self) -> Option<std::rc::Rc<tiny_skia::Pixmap>> {
        // a new picture is taken on a thread of its own (it takes ~15 ms: a frame's worth, which
        // made the island stutter twice a second); until it comes the last one shows
        static FRESH: std::sync::Mutex<Option<tiny_skia::Pixmap>> = std::sync::Mutex::new(None);
        static BUSY: AtomicBool = AtomicBool::new(false);
        if let Some(pm) = FRESH.lock().unwrap().take() {
            self.glass = Some((Instant::now(), std::rc::Rc::new(pm)));
        }
        let (pw, ph) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
        let (x, y) = (self.home.0 + self.nudge_px, self.home.1);
        let r = RECT { left: x, top: y, right: x + pw, bottom: y + ph };
        let shrink = (6.0 * self.canvas.scale).round().max(4.0) as i32;
        match &self.glass {
            Some((at, pm)) => {
                if at.elapsed() >= Duration::from_millis(if self.open && !sys::power_saving() { 500 } else { 1500 }) && !BUSY.swap(true, Ordering::AcqRel) {
                    std::thread::spawn(move || {
                        let pm = frosted(r, shrink);
                        *FRESH.lock().unwrap() = pm;
                        BUSY.store(false, Ordering::Release);
                        events::emit(Event::Redraw);
                    });
                }
                Some(pm.clone())
            }
            // the first picture: now, so the panel opens frosted
            None => {
                let pm = std::rc::Rc::new(frosted(r, shrink)?);
                self.glass = Some((Instant::now(), pm.clone()));
                Some(pm)
            }
        }
    }
}

/// Vietnamese (and other Latin) accents taken off, case kept: "Tiếng Việt" → "Tieng Viet".
fn no_accents(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii() {
                return c;
            }
            let low: String = c.to_lowercase().collect();
            let base = panel::fold(&low).chars().next().unwrap_or(c);
            if base.is_ascii() && c.is_uppercase() { base.to_ascii_uppercase() } else if base.is_ascii() { base } else { c }
        })
        .collect()
}

/// Lines broken in the middle of sentences (text copied from a PDF) joined back: each paragraph
/// (lines between blank ones) becomes one line, "-" at a line's end joins the word.
fn join_lines(s: &str) -> String {
    let mut out = String::new();
    let mut para = String::new();
    let flush = |para: &mut String, out: &mut String| {
        if !para.is_empty() {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(para.trim());
            para.clear();
        }
    };
    for l in s.lines() {
        let l = l.trim();
        if l.is_empty() {
            flush(&mut para, &mut out);
            continue;
        }
        if para.ends_with('-') && !para.ends_with(" -") {
            para.pop();
        } else if !para.is_empty() {
            para.push(' ');
        }
        para.push_str(l);
    }
    flush(&mut para, &mut out);
    out
}

/// What the preview sheet is showing: a clip (Copy puts it back) or a shelf file (Open).
#[derive(Clone)]
enum PeekSrc {
    Clip(clip::Item),
    File(String),
    /// what is new in this mig (nothing to do with it but read)
    Notes,
}

/// Ask for a picture (Settings → Music → background). The dialog runs on its own thread so
/// the island keeps drawing; the path comes back on the channel (nothing if cancelled).
fn pick_picture(owner: isize, title: &'static str) -> Receiver<String> {
    pick_file(owner, title, tr("Pictures", "Ảnh"), "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp;*.heic;*.tif;*.tiff")
}

/// Ask for any files, several at once (the dialog on its own thread, like pick_picture).
fn pick_files(owner: isize, title: &'static str) -> Receiver<Vec<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
        use windows::Win32::UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<Vec<String>> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST)?;
            d.SetTitle(&HSTRING::from(title))?;
            d.Show(Some(HWND(owner as _)))?;
            let items = d.GetResults()?;
            let mut out = Vec::new();
            for i in 0..items.GetCount()? {
                let p = items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?;
                out.push(p.to_string().unwrap_or_default());
                CoTaskMemFree(Some(p.0 as _));
            }
            Ok(out)
        })();
        if let Ok(v) = r {
            let v: Vec<String> = v.into_iter().filter(|s| !s.is_empty()).collect();
            if !v.is_empty() {
                let _ = tx.send(v);
            }
        }
        CoUninitialize();
    });
    rx
}

/// Ask for a file of the kinds in `spec` ("*.exe;*.lnk"); same as pick_picture otherwise.
fn pick_file(owner: isize, title: &'static str, kind: &'static str, spec: &'static str) -> Receiver<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<String> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            let (kind, spec) = (HSTRING::from(kind), HSTRING::from(spec));
            let spec = [COMDLG_FILTERSPEC { pszName: windows::core::PCWSTR(kind.as_ptr()), pszSpec: windows::core::PCWSTR(spec.as_ptr()) }];
            d.SetFileTypes(&spec)?;
            d.SetTitle(&HSTRING::from(title))?;
            d.Show(Some(HWND(owner as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        })();
        if let Ok(s) = r {
            if !s.is_empty() {
                let _ = tx.send(s);
            }
        }
        CoUninitialize();
    });
    rx
}

/// Karaoke: how much of a lyric line is sung at `pos`. Lines only have start times, so the line
/// is spread over the time to the next one (less a breath), but no slower than a word every ~0.45 s.
fn sung(text: &str, start: f64, next: Option<f64>, pos: f64) -> f32 {
    let words = text.split_whitespace().count().max(1) as f64;
    let most = 0.45 * words + 1.0;
    let dur = next.map_or(most, |n| ((n - start) * 0.9).min(most)).max(0.3);
    ((pos - start) / dur).clamp(0.0, 1.0) as f32
}

/// Per-song lyric shifts, saved as "title\u{1}artist<TAB>seconds" lines.
fn load_shifts() -> std::collections::HashMap<String, f64> {
    reg::get_string("LyricShift")
        .map(|s| {
            s.lines()
                .filter_map(|l| {
                    let (k, v) = l.rsplit_once('\t')?;
                    Some((k.to_string(), v.parse().ok()?))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Settings → General → Export / Import: a save or open dialog, then the file is written or read
/// on that thread; the result comes back as Event::SettingsFile.
fn settings_file(owner: isize, save: bool, look: bool) {
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
        use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
        use windows::Win32::UI::Shell::{FileOpenDialog, FileSaveDialog, IFileDialog, IFileOpenDialog, IFileSaveDialog, SIGDN_FILESYSPATH};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let picked = (|| -> windows::core::Result<String> {
            let d: IFileDialog = if save {
                let s: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)?;
                s.SetFileName(if look {w!("mig-look.ini")} else {w!("mig-settings.ini")})?;
                s.SetDefaultExtension(w!("ini"))?;
                s.into()
            } else {
                let o: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                o.into()
            };
            let spec = [COMDLG_FILTERSPEC { pszName: w!("mig settings"), pszSpec: w!("*.ini") }];
            d.SetFileTypes(&spec)?;
            d.SetTitle(&HSTRING::from(if save { tr("Export settings", "Xuất cài đặt") } else { tr("Import settings", "Nhập cài đặt") }))?;
            d.Show(Some(HWND(owner as _)))?;
            let p = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            Ok(s)
        })();
        CoUninitialize();
        let Ok(path) = picked.map(std::path::PathBuf::from) else { return };
        let r = if look {studio::file(&path,save)} else if save { reg::export_to(&path).map(|_| 0) } else { reg::import_from(&path) };
        events::emit(Event::SettingsFile(save, r.map_err(|e| e.to_string())));
    });
}

/// The timer's saved lengths in minutes (25 and 5 at first); any number typed is kept.
fn timer_lengths() -> (usize, usize) {
    let pick = |key: &str, first: usize| reg::get_string(key).and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(first).min(panel::TIMER_MAX);
    (pick("TimerFocus", 25).max(1), pick("TimerBreak", 5))
}

#[cfg(test)]
mod glass_tests {
    /// The frosted glass picture: the screen there, smaller and soft (ISLAND_GLASS_PNG=<file>).
    #[test]
    #[ignore = "reads the screen"]
    fn glass_picture() {
        let r = windows::Win32::Foundation::RECT { left: 400, top: 0, right: 1400, bottom: 540 };
        let t = std::time::Instant::now();
        let pm = super::frosted(r, 6).expect("a picture");
        println!("frosted in {:?}", t.elapsed());
        assert_eq!((pm.width(), pm.height()), (166, 90));
        if let Ok(p) = std::env::var("ISLAND_GLASS_PNG") {
            pm.save_png(p).unwrap();
        }
    }
}
