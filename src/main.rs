#![windows_subsystem = "windows"]

//! mig: a Dynamic Island for Windows. Raw Win32 layered window + CPU rendering (tiny-skia),
//! so it needs no GPU driver and stays very light on RAM.

mod ask;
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
mod keys;
mod lyrics;
mod monitors;
mod net;
mod notify;
mod ocr;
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

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use draw::{BLACK, Canvas, Rgb, WHITE};
use eyes::{Eyes, Mood};
use events::Event;
use i18n::tr;
use panel::{Hit, Hits};
use sys::{MediaCmd, SysInfo};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    BitBlt, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, SRCCOPY,
    MONITORINFO, MonitorFromRect, MonitorFromWindow, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, ReleaseDC, SelectObject,
};
use windows::Win32::Storage::FileSystem::GetVolumeInformationW;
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
const TAB_ANIM: f32 = 0.26;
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

/// A short-lived "activity" the island expands to show.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Volume { level: f32, muted: bool },
    Device { usb: bool, name: String, state: String, on: bool },
    Power { charging: bool, percent: u8 },
    Key { badge: String, label: String, state: String, on: bool },
    /// a Windows notification: `aumid` opens its app, `count` > 1 when several came from the same sender
    Notif { app: String, title: String, body: String, icon: Option<Arc<Vec<u8>>>, aumid: String, count: u32 },
    Info { icon: char, label: String, state: String, on: bool },
    /// the daily alarm, ringing until clicked
    Alarm { label: String, time: String },
    /// a screen recording is running: seconds so far (click to stop)
    Rec { secs: u64 },
    /// a voice note is being recorded: seconds so far (click to stop)
    Voice { secs: u64 },
    /// the phone wants to send files: Accept / Decline (remote::answer)
    Offer { id: u32, name: String, count: usize, size: u64 },
    /// a download or a file copy (progress::DOWNLOAD / COPY): pct None = size unknown; done: finished, `path` the file
    Progress { kind: u8, name: String, pct: Option<f32>, detail: String, done: bool, path: Option<String> },
    /// a screen recording just saved: its tray card (a frame of it, open, show in folder, drag it out)
    Clip { path: String, name: String, info: String, thumb: Option<Arc<Vec<u8>>> },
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
const CLIP_PX: (u32, u32) = (214, 120);

impl Act {
    fn size(&self) -> (f32, f32) {
        match self {
            Act::Volume { .. } => (300.0, 40.0),
            Act::Device { .. } => (330.0, 40.0),
            Act::Power { .. } => (260.0, 40.0),
            Act::Key { .. } => (250.0, 40.0),
            Act::Notif { .. } => (370.0, 76.0),
            Act::Info { .. } => (290.0, 40.0),
            Act::Alarm { .. } => (390.0, 76.0),
            Act::Rec { .. } => (250.0, 40.0),
            Act::Voice { .. } => (260.0, 40.0),
            Act::Offer { .. } => (370.0, 44.0), // fits inside WIN_W
            Act::Qr { .. } => (440.0, 64.0),
            Act::Progress { .. } => (360.0, 46.0),
            Act::Clip { .. } => (390.0, 84.0),
            Act::Drop { .. } => DROP_SIZE,
        }
    }
    fn duration(&self) -> Duration {
        Duration::from_millis(match self {
            Act::Volume { .. } => 1600,
            Act::Notif { .. } => 4500,
            Act::Alarm { .. } => remind::RING_SECS * 1000,
            Act::Rec { .. } => 24 * 3600 * 1000,
            Act::Voice { .. } => 24 * 3600 * 1000,
            Act::Offer { .. } => remote::OFFER_SECS * 1000,
            Act::Qr { ocr: true, .. } => 10_000,
            Act::Qr { .. } => 30_000,
            Act::Progress { done: true, .. } => 4000,
            Act::Progress { .. } => 2500,
            Act::Clip { .. } => 9000,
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
        }
    }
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
    tab_hidden: u16, // one bit per page
    chip_drag: Option<(Hit, f32, bool)>, // page icon or settings chip (hit, start x, moved)
    ctrl_order: [u8; keys::CONTROLS],   // Controls tab buttons in the user's order
    ctrl_hidden: u16,                   // hidden Controls buttons, a bit each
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
    clip_query: String,                   // the clipboard search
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
                weather: if matches!(tab, panel::T_WEATHER | panel::T_HOME | panel::T_SUN | panel::T_WIDGET) { $s.weather.lock().unwrap().clone() } else { None },
                audio,
                volume: $s.vol_drag.unwrap_or(audio.level),
                bright: controls::brightness(),
                seek: $s.seek_drag,
                taskbar: $s.taskbar,
                timer_len: $s.timer_len,
                calendar_date: $s.calendar_date,
                pomodoro: $s.pomodoro,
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
                    media: matches!(src, ConvSrc::Files(f) if !f.is_empty() && f.iter().all(|p| convert::is_media(p))),
                    pdf: matches!(src, ConvSrc::Files(f) if !f.is_empty() && f.iter().all(|p| convert::is_pdf(p))),
                }),
                hold: $s.clip_hold(),
                tab_anim: ($s.tab_from, $s.tab_progress()),
                pop_t: if sys::reduce_motion() { 99.0 } else { $s.clock.at.saturating_duration_since($s.pop_at.max($s.tab_at)).as_secs_f32()*extras::speed() },
                place: ($s.align_index(), $s.drag_lock),
                settings_page: $s.settings_page,
                hover_mode: $s.hover_mode,
                rec: (record::since().map(|t| t.elapsed().as_secs()), $s.rec_prefs),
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

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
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

    fn on_down(&mut self) {
        // Moving back to the taskbar can put the release outside our window.
        self.nap_swallow = false;
        if greeting::skip(&mut self.greeting, self.in_sw) {
            self.nap_swallow = true;
            self.was_down = true;
            self.dirty = true;
            self.appear = 0.;
            return;
        }
        // the settings are open over the island: a press on the island folds them back into it
        // (onto the tab they came from), and does nothing else
        if !self.in_sw && self.sw.as_ref().is_some_and(|sw| !sw.closing) {
            self.close_settings();
            return;
        }
        // a game has the mouse (the cursor hidden or held): a press on the thin line or the
        // little eyes is the game's, never an opening of the island
        if (self.line_thin || self.nap) && !cursor_free() {
            self.nap_swallow = true;
            return;
        }
        // a press can arrive without a move first (touch, pen, a jump of the pointer): take the
        // position from the cursor itself so it hits what is under it
        if !self.in_sw {
            if let Some(p) = self.local_cursor() {
                self.mouse = Some(p);
            }
        }
        let Some(m) = self.mouse else { return };
        if !self.in_sw && !self.open && self.act.is_none() && !self.nap && !eyes::off()
            && studio::POINT.get().is_some_and(|(x,y)| (m.0-x).abs()<13.0 && (m.1-y).abs()<9.0) {
            self.profiles.touch = Some(m.0);
            self.emote(Mood::Sleep, 360);
            self.nap_swallow = true;
            self.dirty=true;
            return;
        }
        // the little eyes ("Shrink when not in use"): a press brings the island back, and opens
        // nothing yet (a second click does)
        // (still small: it is only growing back for the cursor just now)
        let small = self.nap || self.nap_woke.is_some_and(|t| t.elapsed() < Duration::from_millis(600));
        if small && !self.in_sw && !self.open && self.act.is_none() {
            self.nap_seen = Some(Instant::now());
            self.nap_used = Instant::now();
            self.nap = false;
            self.nap_swallow = true;
            self.nap_woke = None;
            self.dirty = true;
            return;
        }
        // a pinned widget is only there to be pointed at: pressing it acts on the island itself
        let Some(r) = self.hits.at(m).filter(|r| !matches!(r.hit, Hit::Pin(_))) else {
            self.press = None;
            // pressing on the closed island may start dragging it sideways
            if !self.open && !self.in_sw {
                if let Some((cx, cy)) = sys::cursor_pos() {
                    self.moving = Some((cx, cy, self.offset_x, false));
                    unsafe { SetCapture(self.cap_hwnd()) };
                }
            }
            return;
        };
        self.press = Some((r.hit, m));
        if let Some(k) = self.w_edit.filter(|&k| matches!(k, panel::home::GREETING | panel::home::QR_EDIT) && r.hit != Hit::WEdit(k)) {
            let _ = k;
            self.ask_blur();
        }
        if let Hit::HomeSlot(i) = r.hit {
            self.home_layout.drag = Some((i as usize, m, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        self.press_at = Instant::now();
        // a click inside an island opened by hovering keeps it open after the cursor leaves
        if self.open {
            self.hover_opened = false;
        }
        if r.hit == Hit::PeekImage {
            // grabbed mid-glide: it stays where it shows
            if self.peek_anchor.take().is_some() {
                self.peek_zoom = self.peek_zoom_shown;
                self.peek_pan = self.peek_pan_shown;
            }
            self.peek_drag = Some((m, self.peek_pan, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        if matches!(r.hit, Hit::Tab(_) | Hit::TabChip(_) | Hit::WidgetChip(_) | Hit::CtrlChip(_)) {
            self.chip_drag = Some((r.hit, m.0, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        if r.hit.is_slider() {
            self.dragging = Some(r.hit);
            unsafe {
                SetCapture(self.cap_hwnd());
            }
            self.slide(m);
        }
        self.dirty = true;
    }

    /// Slider value from the pointer position.
    fn slide(&mut self, m: (f32, f32)) {
        let Some(hit) = self.dragging else { return };
        let Some(r) = self.hits.0.iter().find(|r| r.hit == hit).copied() else { return };
        // tall sliders (Controls tab) run from the bottom up
        let v = if r.h > r.w { 1.0 - (m.1 - (r.y + 6.0)) / (r.h - 12.0) } else { (m.0 - (r.x + 6.0)) / (r.w - 12.0) }.clamp(0.0, 1.0);
        match hit {
            Hit::Volume => {
                self.vol_drag = Some(v);
                audio::send(audio::Cmd::SetVolume(v));
            }
            Hit::Bright => controls::set_brightness(v),
            Hit::Seek => self.seek_drag = Some(v),
            Hit::MirrorFrost => camera_bg::set_frost(v, false),
            Hit::EyeTune(channel) => {
                eyes::tune(channel as usize, v);
                self.last_key.clear();
            }
            Hit::EyeShape(i) => {
                eyes::tune_shape(i as usize, v);
                self.last_key.clear();
            }
            Hit::ThemeTune(i) => {
                theme::save_custom_tune(i as usize, v);
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
            }
            Hit::RecVol(mic) => {
                if mic {
                    self.rec_prefs.mic_vol = v;
                } else {
                    self.rec_prefs.sys_vol = v;
                }
                record::set_volumes(&self.rec_prefs);
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Ask box: start typing (the island takes keyboard focus for as long as it is open).
    fn ask_focus_on(&mut self) {
        if self.tab==panel::T_ASK && !self.in_sw && self.desk.page==0{actions::index();}
        self.ask_focus = true;
        // the settings window is a normal window: it takes the keys itself
        if self.in_sw {
            self.sw_typing = true;
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.cap_hwnd()));
            }
            return;
        }
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
        }
    }

    /// The settings window's search box: start typing in it (a click, Ctrl + F).
    fn set_search_on(&mut self) {
        self.menu = None;
        self.set_find = true;
        self.ask_focus_on();
    }

    /// Go to a setting the search found: its page, scrolled to it, glowing a moment.
    fn set_go(&mut self, page: u8, y: f32) {
        self.apply_setting(panel::Setting::Page(page));
        self.ask_blur();
        self.set_jump = Some(y);
        self.set_flash = Some((page, y, Instant::now()));
    }

    /// Stop typing and give the island back its never-takes-focus style.
    fn ask_blur(&mut self) {
        if !self.ask_focus {
            return;
        }
        self.ask_focus = false;
        self.sw_typing = false;
        self.set_find = false;
        // a reply left unsent (Esc, a click elsewhere): its card goes
        if let Some((id, _)) = self.reply.take() {
            // the phone stops waiting for it
            remote::reply(id, String::new());
            if let Some((Act::Notif { .. }, u)) = self.act.as_mut() {
                *u = Instant::now();
            }
        }
        // waiting for a new hotkey ends with the focus: the hotkeys work again
        if self.hk_edit.take().is_some() {
            for s in 0..keys::HOTKEYS {
                let hk = keys::hotkey(s);
                if !keys::register(self.hwnd, s, hk) {
                    events::log(&format!("hotkey: {} is taken by another app", keys::name(hk)));
                }
            }
        }
        // typing in a widget ends with the focus too: keep what was typed
        self.widget_save();
        // renaming the alarm ends with the focus: keep what was typed (empty keeps the old name)
        if std::mem::take(&mut self.label_edit) && !self.alarm_text.trim().is_empty() {
            remind::save_alarm_label(self.alarm_slot, &self.alarm_text);
        }
        self.dirty = true;
    }

    /// A typed character for the Ask box.
    fn on_char(&mut self, ch: u32) {
        if !self.ask_focus || self.hk_edit.is_some() {
            return;
        }
        // the translator's field: a real one (Enter starts a new line, a paste keeps its lines,
        // Ctrl+A / C / X / V / Z / Y)
        if self.tr_typing() {
            let local=self.tab==panel::T_ASK;
            let max = if local {workbench::LIMIT}else{ask::TRANSLATE_CHARS};
            let b = if self.tab==panel::T_ASK { &mut self.desk.edit }else{ &mut self.tr_box };
            let before = b.text.clone();
            match ch {
                0x01 => b.select_all(),
                0x03 => {
                    if let Some(s) = b.selected().map(str::to_string) {
                        clip::write_text(self.hwnd, &s);
                    }
                }
                0x18 => {
                    if let Some(s) = b.cut() {
                        clip::write_text(self.hwnd, &s);
                    }
                }
                0x16 => {
                    if let Some(s) = clip::read_text(self.hwnd) {
                        b.insert(&s.replace("\r\n", "\n").replace('\r', "\n"), max);
                    }
                }
                0x1A => b.undo(true),
                0x19 => b.undo(false),
                0x0D => b.insert("\n", max),
                0x08 => b.erase(false),
                0x1B => {
                    self.tr_pick = None;
                    self.ask_blur();
                }
                c if c >= 0x20 && c != 0x7F => {
                    if let Some(c) = char::from_u32(c) {
                        b.insert(c.encode_utf8(&mut [0; 4]), max);
                    }
                }
                _ => {}
            }
            if local {self.desk.reset();} else if self.tr_box.text != before {
                self.tr_changed(ch == 0x16);
            }
            self.dirty = true;
            return;
        }
        if self.tab==panel::T_ASK && self.desk.page==0 && !self.sw_typing && self.reply.is_none() && ch!=0x0D {self.ask_answer.clear();}
        match ch {
            0x08 => {
                self.field().pop();
            }
            0x0D if self.reply.is_some() => {
                let (id, text) = self.reply.take().unwrap_or_default();
                // an empty one still lets the phone stop waiting (it sends nothing)
                let sent = remote::reply(id, text.trim().to_string()) && !text.trim().is_empty();
                self.ask_blur();
                let state = if sent { tr("Reply sent", "Đã gửi trả lời") } else { tr("Not sent", "Chưa gửi được") };
                self.show(Act::Info { icon: '\u{E8BD}', label: tr("Phone", "Điện thoại").into(), state: state.into(), on: sent });
            }
            0x0D => {
                if self.set_find {
                    // Enter: the first result
                    match self.set_first.get().filter(|_| !self.set_query.trim().is_empty()) {
                        Some((p, y)) => self.set_go(p, y),
                        None => self.ask_blur(),
                    }
                } else if self.w_edit == Some(panel::home::QR_EDIT) {
                    // only Enter makes the code (leaving the field drops it)
                    let t = std::mem::take(&mut self.w_text);
                    self.ask_blur();
                    if !t.trim().is_empty() {
                        self.qr_sheet(t.trim());
                    }
                } else if self.label_edit || self.tab == panel::T_CLIP || (self.tab==panel::T_ASK && self.desk.page==2) || self.w_edit.is_some() {
                    self.ask_blur(); // saves the alarm's new name
                } else if self.tab == panel::T_TODO {
                    self.todo_submit()
                } else {
                    self.ask_submit()
                }
            }
            0x1B => {
                // Esc while renaming the alarm or typing in a widget: keep the old text
                self.w_edit = None;
                self.label_edit = false;
                self.field().clear();
                self.ask_answer.clear();
                self.ask_blur();
            }
            0x16 => {
                // Ctrl+V
                if let Some(s) = clip::read_text(self.hwnd) {
                    let line = s.lines().next().unwrap_or_default().to_string();
                    if self.tab==panel::T_ASK && !self.sw_typing && self.reply.is_none(){
                        let f=self.field();let command=f.starts_with("/download ") || line.starts_with("/download ");
                        let left=(if command{2060usize}else{512}).saturating_sub(f.chars().count());
                        if command && line.chars().count()>left{self.ask_answer=tr("Link too long","Liên kết quá dài").into();}
                        else{f.extend(line.chars().take(left));}
                    }else{self.field().push_str(&line);}
                }
            }
            c if c >= 0x20 => {
                if let Some(c) = char::from_u32(c) {
                    // a number field takes digits (and . , : for decimals and m:ss), a few at most
                    let number = self.w_edit.is_some_and(|k| k >= panel::N_VOL);
                    if number && !(c.is_ascii_digit() || matches!(c, '.' | ',' | ':')) {
                        return;
                    }
                    let most = if number { 8 } else { 200 };
                    let f = self.field();
                    if f.chars().count() < most {
                        f.push(c);
                    }
                }
            }
            _ => {}
        }
        self.sync_reply();
        self.dirty = true;
    }

    /// Replying to a phone notification: the card shows what is typed, and stays while typing.
    fn sync_reply(&mut self) {
        if let (Some((id, text)), Some((Act::Notif { body, aumid, .. }, until))) = (&self.reply, &mut self.act) {
            if *aumid == format!("phone:{id}") {
                *body = format!("› {text}|");
                *until = Instant::now() + Duration::from_secs(60);
                self.dirty = true;
            }
        }
    }

    fn ask_submit(&mut self) {
        if let Some(name)=self.ask_text.trim().strip_prefix('>'){
            if let Some((id,_))=actions::find(name).first(){
                self.ask_text.clear();self.ask_blur();self.open=false;actions::launch(*id);
            }else{self.ask_answer=tr("No matching app","Chưa tìm thấy ứng dụng").into();}
            return
        }
        if let Some(url)=self.ask_text.trim().strip_prefix("/download "){
            match transfer::start(url.trim()){
                Ok(())=>{self.ask_answer.clear();self.ask_text.clear();}
                Err(msg)=>self.ask_answer=msg.into()
            }
            return
        }
        let q=self.ask_text.trim().to_lowercase();
        let tool=match q.as_str(){
            "/text"|"/chữ"=>Some((panel::T_ASK,1)),
            "/history"|"/lịch sử"=>Some((panel::T_ASK,2)),
            "/shelf"|"/kệ"=>Some((panel::T_SHELF,0)),
            "/translate"|"/dịch"=>Some((panel::T_TRANSLATE,0)),
            "/clip"=>Some((panel::T_CLIP,0)),
            _=>None
        };
        if let Some((tab,page))=tool{
            self.ask_blur();self.ask_text.clear();self.ask_answer.clear();self.tab=tab;self.desk.switch(page);
            if tab==panel::T_ASK || tab==panel::T_TRANSLATE{self.ask_focus_on();}
            return
        }
        if q.starts_with('/'){
            self.ask_answer="/text · /history · /shelf · /translate · /clip · /download https://…".into();return
        }
        recent::log(0,&self.ask_text);
        let info = self.info.lock().unwrap().clone();
        match ask::reply(&self.ask_text, &info.clock, info.ymd) {
            ask::Reply::Text(t) => self.ask_answer = t,
            ask::Reply::Pending(wait) => self.ask_answer = wait.into(),
            ask::Reply::Web => {
                ask::search_web(&self.ask_text);
                self.ask_answer = tr("Opened a web search", "Đã mở tìm kiếm trên trình duyệt").into();
            }
        }
    }

    /// The preview sheet goes away.
    fn close_peek(&mut self) {
        self.sheet = None;
        self.peek_rx = None;
        self.peek_src = None;
        self.peek_scroll = 0.0;
        self.peek_stack.clear();
        self.peek_qr = None;
        self.peek_zoom = 1.0;
        self.peek_anchor = None;
        self.peek_drag = None;
        self.dirty = true;
    }

    /// The quick changes offered for the clip in the sheet (none once a file from it is open).
    fn peek_tools(&self) -> Vec<u8> {
        use panel::*;
        let Some(PeekSrc::Clip(it)) = &self.peek_src else { return Vec::new() };
        if !self.peek_stack.is_empty() || it.files {
            return Vec::new();
        }
        if it.image.is_some() {
            return vec![TOOL_OCR, TOOL_SHARPEN];
        }
        let t = &it.text;
        let mut v = Vec::new();
        if !it.rich.is_empty() {
            v.push(TOOL_PLAIN);
        }
        if t.chars().any(char::is_lowercase) {
            v.push(TOOL_UPPER);
        }
        if t.chars().any(char::is_uppercase) {
            v.push(TOOL_LOWER);
        }
        if t.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
            v.push(TOOL_NO_ACCENTS);
        }
        if t.trim().lines().count() > 1 {
            v.push(TOOL_JOIN);
        }
        if t.len() <= 1500 {
            v.push(TOOL_QR);
        }
        v
    }

    /// Do a quick change: the new text goes on the clipboard as plain text, or the QR shows,
    /// or the picture's text is read.
    fn peek_tool(&mut self, t: u8) {
        use panel::*;
        let Some(PeekSrc::Clip(it)) = self.peek_src.clone() else { return };
        if t == TOOL_QR {
            self.peek_qr = if self.peek_qr.is_some() { None } else { Some(remote::qr(it.text.trim())) };
            return;
        }
        if t == TOOL_SHARPEN {
            if let Some(img) = it.image.clone() {
                // a big screenshot takes a moment: off the UI thread, the clipboard written back here
                std::thread::spawn(move || {
                    let done = clip::dib_rgba(&img.dib).map(|(w, h, rgba)| (w, h, clip::sharpen(w, h, &rgba)));
                    events::emit(Event::Sharpened(done));
                });
                self.show(Act::Info { icon: '\u{E91B}', label: tr("Sharpen", "Làm nét").into(), state: tr("Working…", "Đang làm…").into(), on: true });
            }
            self.close_peek();
            self.open = false;
            return;
        }
        if t == TOOL_OCR {
            if let Some((w, h, px)) = it.image.as_ref().and_then(|img| clip::dib_rgba(&img.dib)) {
                ocr::start_image(w, h, px);
                self.show(Act::Info { icon: '\u{E8C8}', label: tr("Copy text", "Copy chữ").into(), state: tr("Reading…", "Đang đọc chữ…").into(), on: true });
            }
            self.close_peek();
            self.open = false;
            return;
        }
        let text = match t {
            TOOL_UPPER => it.text.to_uppercase(),
            TOOL_LOWER => it.text.to_lowercase(),
            TOOL_NO_ACCENTS => no_accents(&it.text),
            TOOL_JOIN => join_lines(&it.text),
            _ => it.text.clone(),
        };
        if clip::write_text(self.hwnd, &text) {
            let first: String = text.lines().next().unwrap_or_default().chars().take(40).collect();
            self.show(Act::Info { icon: '\u{E8C8}', label: tr("Copied", "Đã copy").into(), state: first, on: true });
        }
        self.close_peek();
        self.open = false;
    }

    /// Open a sheet on top of the one shown (Back returns to it).
    fn peek_push(&mut self, rx: Receiver<peek::Peek>) {
        if let Some(cur) = self.sheet.take() {
            self.peek_stack.push((cur, self.peek_scroll));
        }
        self.peek_rx = Some(rx);
        self.peek_scroll = 0.0;
        self.peek_zoom = 1.0;
        self.peek_anchor = None;
        self.peek_pan = (0.5, 0.5);
    }

    /// Zoom the image in the sheet by `k` keeping the point under `m` where it is.
    fn peek_zoom_at(&mut self, k: f32, m: (f32, f32)) {
        let [bx, by, bw, bh, dw0, dh0] = self.peek_geom.get();
        if dw0 <= 0.0 {
            return;
        }
        let z0 = self.peek_zoom_shown;
        let z1 = (self.peek_zoom * k).clamp(1.0, 8.0);
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        // the image point under the pointer (as it shows now, mid-glide too) stays under it
        let u = self.peek_pan_shown.0 + (m.0 - cx) / (dw0 * z0);
        let v = self.peek_pan_shown.1 + (m.1 - cy) / (dh0 * z0);
        self.peek_zoom = z1;
        self.peek_pan = (u - (m.0 - cx) / (dw0 * z1), v - (m.1 - cy) / (dh0 * z1));
        self.peek_clamp_pan();
        self.peek_anchor = Some((m, (u, v)));
        self.dirty = true;
    }

    /// Moves the shown zoom toward `peek_zoom` (evenly in scale, so each notch feels the same),
    /// the pan following from the anchor; true while it moves. Without a glide (a drag, a new
    /// sheet) the shown values are the targets.
    fn step_peek_zoom(&mut self, dt: f32) -> bool {
        let Some((m, (u, v))) = self.peek_anchor else {
            if (self.peek_zoom_shown, self.peek_pan_shown) != (self.peek_zoom, self.peek_pan) {
                self.peek_zoom_shown = self.peek_zoom;
                self.peek_pan_shown = self.peek_pan;
                self.dirty = true;
            }
            return false;
        };
        let [bx, by, bw, bh, dw0, dh0] = self.peek_geom.get();
        let (lz, lt) = (self.peek_zoom_shown.ln(), self.peek_zoom.ln());
        let done = (lt - lz).abs() < 0.002 || dw0 <= 0.0;
        let z = if done { self.peek_zoom } else { (lz + (lt - lz) * (1.0 - (-dt / 0.06).exp())).exp() };
        self.peek_zoom_shown = z;
        self.peek_pan_shown = if done {
            self.peek_pan
        } else {
            let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
            let (dw, dh) = (dw0 * z, dh0 * z);
            let fit = |p: f32, d: f32, b: f32| if d <= b { 0.5 } else { p.clamp(b / 2.0 / d, 1.0 - b / 2.0 / d) };
            (fit(u - (m.0 - cx) / dw, dw, bw), fit(v - (m.1 - cy) / dh, dh, bh))
        };
        if done {
            self.peek_anchor = None;
        }
        self.dirty = true;
        !done
    }

    /// Keep the zoomed image covering the body (centered on a side that fits).
    fn peek_clamp_pan(&mut self) {
        let [_, _, bw, bh, dw0, dh0] = self.peek_geom.get();
        let (dw, dh) = (dw0 * self.peek_zoom, dh0 * self.peek_zoom);
        let fit = |p: f32, d: f32, b: f32| if d <= b { 0.5 } else { p.clamp(b / 2.0 / d, 1.0 - b / 2.0 / d) };
        self.peek_pan = (fit(self.peek_pan.0, dw, bw), fit(self.peek_pan.1, dh, bh));
    }

    /// Wheel over the closed island: volume; with Shift: previous / next track.
    /// Over the preview sheet: scroll it (three lines a notch).
    fn on_wheel(&mut self, delta: i16) {
        if self.open && !self.in_sw && self.peek_src.is_none() && self.menu.is_none() && self.conv.is_none()
            && self.dragging.is_none() && matches!(self.hovered(), Some(Hit::Tab(_))) {
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() >= 120 {
                self.step_page(-self.wheel_acc.signum());
                self.wheel_acc = 0;
            }
            return;
        }
        if self.open && !self.in_sw && self.peek_src.is_none() && self.tab==panel::T_ASK && self.desk.page==2 {
            self.wheel_acc+=delta as i32;
            if self.wheel_acc.abs()>=120{
                let (_,total,first)=recent::page(&self.desk.filter,self.desk.offset,self.desk.day,self.desk.kind);
                self.desk.offset=if self.wheel_acc>0{first.saturating_sub(4)}else if first+4<total{first+4}else{first};
                self.wheel_acc=0;
                self.dirty=true;
            }
            return;
        }
        if self.open && self.peek_src.is_none() && self.tab == panel::T_CLIP {
            let up = delta > 0;
            let at_end = if up { self.clip_scroll == 0 } else { self.clip_scroll >= self.clip_max.get() };
            if !at_end {
                self.clip_scroll = if up { self.clip_scroll - 1 } else { self.clip_scroll + 1 };
                self.clip_glide = true;
                self.clip_wheel_at = Some(Instant::now());
                self.wheel_acc = 0;
                self.dirty = true;
                return;
            }
            // at the list's end: the wheel turns the page like on other pages, but not in the same
            // flick that scrolled to the end (that would jump past the list's last rows)
            if self.clip_wheel_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
                self.clip_wheel_at = Some(Instant::now());
                return;
            }
        }
        // the shelf's files glide half a row a notch
        if self.open && self.peek_src.is_none() && self.tab == panel::T_SHELF {
            let to = (self.shelf_scroll - delta as f32 / 120.0 * 52.0).clamp(0.0, self.shelf_max.get());
            if to != self.shelf_scroll {
                self.shelf_scroll = to;
                self.shelf_glide = true;
                self.clip_wheel_at = Some(Instant::now());
                self.wheel_acc = 0;
                self.dirty = true;
                return;
            }
            if self.clip_wheel_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
                self.clip_wheel_at = Some(Instant::now());
                return;
            }
        }
        if self.open && self.peek_src.is_some() {
            if matches!(self.sheet.as_ref().map(|p| &p.body), Some(peek::Body::Image(_))) {
                let [bx, by, bw, bh, _, _] = self.peek_geom.get();
                if let Some(m) = self.mouse.filter(|m| m.0 >= bx && m.0 < bx + bw && m.1 >= by && m.1 < by + bh) {
                    self.peek_zoom_at(1.25f32.powf(delta as f32 / 120.0), m);
                    return;
                }
            }
            self.peek_scroll = (self.peek_scroll - delta as f32 / 120.0 * 51.0).clamp(0.0, self.peek_max.get());
            self.peek_glide = true;
            self.dirty = true;
            return;
        }
        if self.open {
            // wheel over a number: step it
            if let Some(Hit::WEdit(id)) = self.hovered() {
                if self.wheel_number(id, delta) {
                    return;
                }
            }
            // wheel over the open island: next / previous page, through every visible tab
            if self.in_sw || self.conv.is_some() || self.menu.is_some() || self.dragging.is_some() {
                return;
            }
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() < 120 {
                return;
            }
            let step = if self.wheel_acc > 0 { -1 } else { 1 };
            self.wheel_acc = 0;
            self.step_page(step);
            return;
        }
        if !self.cursor_over(2.0) {
            return;
        }
        if sys::shift_down() {
            // touchpads send small steps: one track per full notch
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() >= 120 {
                let _ = self.cmd.send(if self.wheel_acc > 0 { MediaCmd::Prev } else { MediaCmd::Next });
                self.wheel_acc = 0;
            }
            return;
        }
        // 2 % per notch; keep our own value while scrolling fast (the audio thread lags)
        let base = match self.wheel_vol {
            Some((v, t)) if t.elapsed() < Duration::from_millis(600) => v,
            _ => audio::state().level,
        };
        let v = (base + delta as f32 / 120.0 * 0.02).clamp(0.0, 1.0);
        self.wheel_vol = Some((v, Instant::now()));
        audio::send(audio::Cmd::SetVolume(v));
    }

    fn on_move(&mut self, m: (f32, f32)) {
        if self.profiles.touch.is_some_and(|x| (m.0-x).abs()>6.) {
            self.profiles.touch=None;
            self.emote(Mood::Happy, 850);
            self.dirty=true;
        }
        self.mouse = Some(m);
        self.dirty = true;
        if let Some((cx0, cy0, off0, moved)) = self.moving {
            let Some((cx, cy)) = sys::cursor_pos() else { return };
            let dx = (cx - cx0) as f32 / self.canvas.scale;
            // pulling the island away from its edge (down from the top, up from the taskbar) opens it
            let pull = (cy - cy0) as f32 / self.canvas.scale * if self.taskbar { -1.0 } else { 1.0 };
            // pulling away from the edge: decided on release (a short pull opens the island, a
            // long one carries it to the other edge); meanwhile the pill says which it will be
            if !moved && (self.pull > 0.0 || (pull > 8.0 && pull > dx.abs())) {
                self.pull = pull.max(1.0);
                return;
            }
            if !self.drag_lock && (moved || dx.abs() > 6.0) {
                // snap back to the middle when close to it
                let off = off0 + dx;
                self.offset_x = if off.abs() < 16.0 { 0.0 } else { off };
                self.moving = Some((cx0, cy0, off0, true));
                self.slide_to_offset();
            }
            return;
        }
        if self.dragging.is_some() {
            self.slide(m);
            return;
        }
        if let Some((m0, p0, moved)) = self.peek_drag {
            let [_, _, _, _, dw0, dh0] = self.peek_geom.get();
            if !moved && (m.0 - m0.0).abs() + (m.1 - m0.1).abs() < 4.0 || dw0 <= 0.0 {
                return;
            }
            self.peek_drag = Some((m0, p0, true));
            self.peek_pan = (p0.0 - (m.0 - m0.0) / (dw0 * self.peek_zoom), p0.1 - (m.1 - m0.1) / (dh0 * self.peek_zoom));
            self.peek_clamp_pan();
            return;
        }
        if let Some((slot, start, moved)) = self.home_layout.drag {
            if moved || (m.0-start.0).hypot(m.1-start.1) > 5. {
                if let Some(Hit::HomeSlot(to)) = self.hovered() {
                    let to = to as usize;
                    self.home_layout.slots.swap(slot, to);
                    self.home_layout.edit = Some(to);
                    self.home_layout.drag = Some((to, start, true));
                }
            }
            return;
        }
        // Insert a page at the hovered slot. Settings chips swap whole groups or controls.
        if let Some((chip, x0, moved)) = self.chip_drag {
            if !moved && (m.0 - x0).abs() < 6.0 {
                return;
            }
            self.chip_drag = Some((chip, x0, true));
            let over = self.hits.0.iter().find_map(|r| {
                let same_row = std::mem::discriminant(&r.hit) == std::mem::discriminant(&chip);
                (same_row && r.hit != chip && m.0 >= r.x && m.0 < r.x + r.w && (m.1 - (r.y + r.h / 2.0)).abs() < 40.0).then_some(r.hit)
            });
            let swap = |order: &mut [u8], a: u8, b: u8| {
                if let (Some(i), Some(j)) = (order.iter().position(|x| *x == a), order.iter().position(|x| *x == b)) {
                    order.swap(i, j);
                }
            };
            match (chip, over) {
                (Hit::Tab(p), Some(Hit::Tab(o))) => panel::move_page(&mut self.page_order, p, o),
                (Hit::WidgetChip(p), Some(Hit::WidgetChip(o))) => widgets::move_widget(p,o),
                (Hit::TabChip(p), Some(Hit::TabChip(o))) => panel::move_page(&mut self.page_order, p, o),
                (Hit::CtrlChip(g), Some(Hit::CtrlChip(o))) => swap(&mut self.ctrl_order, g, o),
                _ => {}
            }
            return;
        }
        // pressing on a shelf file and moving starts dragging it out of the island
        if let Some((Hit::Shelf(id), p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if let Some(item) = shelf::get(id) {
                    shelf::mark_used(id);
                    shelf::drag_out(&item.path);
                }
            }
        }
        // ... and on a recording's tray card: the video itself
        if let Some((Hit::ClipCard, p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if let Some((Act::Clip { path, .. }, _)) = &self.act {
                    let path = path.clone();
                    shelf::drag_out(&path);
                    self.act = None;
                    self.dirty = true;
                }
            }
        }
        // ... and on a clipboard row: it goes on the clipboard and is dragged out from there
        if let Some((Hit::Clip(i), p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if self.copy_clip(i) {
                    shelf::drag_clipboard();
                }
            }
        }
    }

    fn on_up(&mut self) {
        self.profiles.touch=None;
        if std::mem::take(&mut self.nap_swallow) {
            return; // the release of the press that woke the little eyes
        }
        if std::mem::take(&mut self.pulled) {
            return; // the release ending a pull-to-open: keep it open
        }
        if let Some((_, _, _, moved)) = self.moving.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            let pull = std::mem::take(&mut self.pull);
            if pull > 0.0 {
                self.dirty = true;
                if pull >= DOCK_PULL {
                    self.switch_dock(if self.taskbar { DockSwitch::PullUp } else { DockSwitch::Set(true) });
                } else if pull > 16.0 {
                    self.open = true;
                    self.act = None;
                }
                return; // a pull, not a click
            }
            if moved {
                self.save_offset();
                return; // a drag, not a click: don't open
            }
        }
        if let Some((_, _, moved)) = self.home_layout.drag.take() {
            unsafe { let _ = ReleaseCapture(); }
            if moved {
                self.home_layout.save();
                self.press = None;
                self.dirty = true;
                return;
            }
        }
        if let Some((chip, _, moved)) = self.chip_drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            match chip {
                Hit::Tab(_) if moved => save_page_order(&self.page_order),
                Hit::TabChip(_) if moved => save_page_order(&self.page_order),
                Hit::TabChip(p) => self.toggle_page(p),
                Hit::CtrlChip(_) if moved => keys::save_control_order(&self.ctrl_order),
                Hit::CtrlChip(g) => {
                    self.ctrl_hidden ^= 1 << g;
                    keys::save_control_hidden(self.ctrl_hidden);
                }
                _ => {}
            }
            if moved || !matches!(chip, Hit::Tab(_)) {
                self.press = None;
                self.dirty = true;
                return;
            }
        }
        if let Some((m0, _, moved)) = self.peek_drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            // a click on the image: zoom in there, or back to fitted
            if !moved {
                if self.peek_zoom > 1.01 {
                    self.peek_zoom = 1.0;
                    self.peek_anchor = None;
                    self.peek_pan = (0.5, 0.5);
                } else {
                    self.peek_zoom_at(2.5, m0);
                }
            }
            self.press = None;
            self.dirty = true;
            return;
        }
        if let Some(d) = self.dragging.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            if d == Hit::MirrorFrost {
                camera_bg::set_frost(camera_bg::frost(), true);
            }
            if matches!(d, Hit::EyeTune(_)) {
                eyes::save_custom();
            }
            if matches!(d, Hit::EyeShape(_)) {
                eyes::save_shape();
            }
            // the progress bar jumps when let go
            if let (Hit::Seek, Some(v)) = (d, self.seek_drag.take()) {
                let dur = self.info.lock().unwrap().media.as_ref().map_or(0.0, |m| m.duration);
                if dur > 0.0 {
                    let _ = self.cmd.send(MediaCmd::Seek(v as f64 * dur));
                }
            }
            if let Hit::RecVol(_) = d {
                record::save(&self.rec_prefs);
            }
            self.vol_drag = None;
            self.press = None;
            return;
        }
        let pressed = self.press.take().map(|p| p.0);
        let Some(m) = self.mouse else { return };
        self.dirty = true;
        // a real click (let go where it was pressed): it answers with a bump / flash
        if let Some(h) = self.hovered().filter(|h| pressed == Some(*h)) {
            self.pressed = Some((h, Instant::now()));
        }
        if !self.open && !self.in_sw {
            if !self.contains(m, 0.0) {
                return;
            }
            // a scanned QR code: only its buttons do anything (a link opens only when asked)
            if let Some((Act::Qr { text, ocr, .. }, _)) = &self.act {
                let (text, ocr) = (text.clone(), *ocr);
                if let Some(Hit::QrBtn(b)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    match b {
                        0 => controls::open_url(text.trim()),
                        1 => {
                            let ok = clip::write_text(self.hwnd, &text);
                            self.act = None;
                            self.show(Act::Info { icon: if ocr { IC_OCR } else { '\u{ED14}' }, label: if ocr { tr("Text from the picture", "Chữ trong ảnh") } else { tr("QR code", "Mã QR") }.into(), state: if ok { tr("Copied", "Đã copy") } else { tr("Not copied", "Chưa copy được") }.into(), on: ok });
                            return;
                        }
                        _ => {}
                    }
                    self.act = None;
                }
                return;
            }
            // the phone's question: only its two buttons do anything
            if let Some((Act::Offer { id, .. }, _)) = &self.act {
                let id = *id;
                if let Some(Hit::Offer(yes)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    remote::answer(id, yes);
                    self.act = None;
                }
                return;
            }
            // a click on the island while recording stops the recording (not in its first
            // moment: that is the record button's click coming twice; record::GRACE)
            if self.rec_at.is_some() {
                return;
            }
            if matches!(self.act, Some((Act::Rec { .. }, _))) {
                record::stop();
                return;
            }
            if matches!(self.act, Some((Act::Voice { .. }, _))) {
                voice::stop();
                return;
            }
            // the ringing alarm: Snooze rings again in a few minutes; anywhere else stops it
            if matches!(self.act, Some((Act::Alarm { .. }, _))) {
                if self.hovered().filter(|h| pressed == Some(*h)) == Some(Hit::AlarmBtn(true)) {
                    self.alarms[self.ringing_slot].snooze = Some(Instant::now() + Duration::from_secs(self.alarms[self.ringing_slot].delay as u64 * 60));
                    self.stop_alarm();
                    let at = format!("{} {}'", tr("Rings again in", "Báo lại sau"), self.alarms[self.ringing_slot].delay);
                    self.show(Act::Info { icon: remind::IC_ALARM, label: remind::alarm_label(self.ringing_slot).into(), state: at, on: true });
                    return;
                }
                self.stop_alarm();
                return;
            }
            // a recording's tray card: the button shows it in its folder, the rest plays it
            if let Some((Act::Clip { path, .. }, _)) = &self.act {
                let path = path.clone();
                match self.hovered().filter(|h| pressed == Some(*h)) {
                    Some(Hit::ClipFolder) => {
                        controls::show_in_folder(&path);
                    }
                    Some(Hit::ClipCard) => controls::open_url(&path),
                    _ => return,
                }
                self.act = None;
                return;
            }
            // a finished download: show the file in its folder (copied or moved files: open the
            // folder they went to)
            if let Some((Act::Progress {name,done:false,kind:progress::DOWNLOAD,..},_))=&self.act{
                if transfer::status().is_some_and(|j|j.name==*name){
                    self.ask_text.clear();self.ask_answer.clear();self.on_hotkey();return
                }
            }
            if let Some((Act::Progress { path, .. }, _)) = &self.act {
                if let Some(p) = path.clone() {
                    if std::path::Path::new(&p).is_dir() {
                        controls::open_url(&p);
                    } else {
                        controls::show_in_folder(&p);
                    }
                }
                self.act = None;
                return;
            }
            // the shutdown is a minute away: a click calls it off
            if self.shutdown_ask && matches!(self.act, Some((Act::Info { .. }, _))) {
                self.act = None;
                self.shutdown_in(0);
                return;
            }
            // just updated: a click shows what is new, in the island
            if let (Some(from), Some((Act::Info { .. }, _))) = (self.updated_nudge.clone(), &self.act) {
                self.act = None;
                self.updated_nudge = None;
                self.show_whats_new(&from);
                return;
            }
            // a newer mig is out: a click installs it
            if self.update_nudge && matches!(self.act, Some((Act::Info { .. }, _))) {
                self.act = None;
                self.update_nudge = false;
                update::install(false);
                return;
            }
            // a shelf reminder: open the shelf on those files
            if let (Some(f), Some((Act::Info { .. }, _))) = (self.shelf_nudge, &self.act) {
                self.act = None;
                self.shelf_nudge = None;
                self.open = true;
                self.tab = panel::T_SHELF;
                self.shelf_filter = f;
                self.shelf_scroll = 0.0;
                self.shelf_shown = 0.0;
                self.dirty = true;
                return;
            }
            // a tip: open the settings page where it is turned on
            if let (Some(page), Some((Act::Info { .. }, _))) = (self.tip_page, &self.act) {
                self.act = None;
                self.tip_page = None;
                if page & tips::TAB != 0 {
                    // an island tab: open the island there
                    self.open = true;
                    self.tab = page & !tips::TAB;
                    self.dirty = true;
                } else {
                    self.open_settings(Some(page));
                }
                return;
            }
            // a notification: the bell button turns its app off, anywhere else opens the app
            if let Some((Act::Notif { app, aumid, .. }, _)) = &self.act {
                let (app, aumid) = (app.clone(), aumid.clone());
                if self.hovered().filter(|h| pressed == Some(*h)) == Some(Hit::NotifMute) {
                    if !self.notif_muted.contains(&app) {
                        studio::HISTORY.with_borrow_mut(|q| q.clear());
                self.notif_muted.push(app.clone());
                        reg::set_string("NotifMuted", &self.notif_muted.join("\n"));
                    }
                    self.act = None;
                    // muting the app a reply is being typed to drops the reply
                    if self.ask_focus { self.ask_blur(); }
                    let state = tr("Notifications off", "Đã tắt thông báo").to_string();
                    self.show(Act::Info { icon: '\u{E7ED}', label: app, state, on: false });
                    return;
                }
                // from the phone: answer it here (Enter sends it back to the phone)
                if let Some(id) = aumid.strip_prefix("phone:").and_then(|i| i.parse().ok()) {
                    // a second click on the card keeps what is typed
                    if self.reply.is_none() {
                        self.reply = Some((id, String::new()));
                        self.ask_focus_on();
                        self.sync_reply();
                    }
                    return;
                }
                if !aumid.is_empty() && !aumid.starts_with("phone") {
                    controls::open_url(&format!("shell:AppsFolder\\{aumid}"));
                }
                self.act = None;
                return;
            }
            // the media buttons that come up when the cursor rests on the island
            if let Some(Hit::Media(c)) = self.hovered() {
                if pressed == Some(Hit::Media(c)) {
                    let _ = self.cmd.send(c);
                }
                return;
            }
            if self.view == View::Call && self.hovered() == Some(Hit::CallMute) {
                audio::send(audio::Cmd::ToggleMicMute);
                return;
            }
            // the settings are open (where the island's panel would be): a click on the island
            // brings them forward rather than opening the panel over them
            if !self.in_sw && self.sw.as_ref().is_some_and(|sw| !sw.closing) {
                self.open_settings(None);
                return;
            }
            self.island_action(keys::action(keys::CLICK));
            return;
        }
        let hit = self.hovered();
        // typing a number: a click anywhere else keeps what was typed
        if let Some(k) = self.w_edit.filter(|k| *k >= panel::N_VOL) {
            if hit != Some(Hit::WEdit(k)) {
                self.ask_blur();
            }
        }
        if hit.is_none() || hit != pressed {
            if self.in_sw {
                if self.hk_edit.is_some() { self.ask_blur(); }
                // a click beside an open drop-down list closes it
                self.menu = None;
            } else if hit.is_none() && pressed.is_none() {
                // click on empty space of the open island folds it back into the pill
                self.open = false;
            }
            return;
        }
        match hit.unwrap() {
            Hit::Tab(t) => {
                self.tab = t;
            }
            Hit::Group(g) => self.go_group(g),
            Hit::TabChip(_) | Hit::WidgetChip(_) | Hit::CtrlChip(_) => {}
            Hit::LyricShift(sooner) => {
                let key = self.lyrics_key.clone();
                let v = self.lyr_shifts.get(&key).copied().unwrap_or(0.0) + if sooner { 0.5 } else { -0.5 };
                if v.abs() < 0.01 {
                    self.lyr_shifts.remove(&key);
                } else {
                    self.lyr_shifts.insert(key, v.clamp(-10.0, 10.0));
                }
                // keep the newest hundred songs
                let all: Vec<String> = self.lyr_shifts.iter().take(100).map(|(k, v)| format!("{k}\t{v}")).collect();
                reg::set_string("LyricShift", &all.join("\n"));
            }
            Hit::LyricJump(j) => {
                let (old, cur, next) = self.lyr_times;
                if let Some(t) = match j {
                    -1 => old,
                    0 => cur,
                    _ => next,
                } {
                    let shift = self.lyr_shifts.get(&self.lyrics_key).copied().unwrap_or(0.0);
                    let _ = self.cmd.send(MediaCmd::Seek((t - shift).max(0.0)));
                }
            }
            Hit::Skip(ahead) => self.skip_five(ahead),
            Hit::Dock => self.switch_dock(DockSwitch::Set(!self.taskbar)),
            Hit::Hint(_) => {},
            Hit::Set(s) => self.apply_setting(s),
            Hit::ShelfSelect => {
                self.refresh_shelf_selection();
                self.shelf_selection = if self.shelf_selection.is_some() { None } else { Some(shelf::Selection::default()) };
            }
            Hit::ShelfToggle(id) => {
                if let Some(sel) = &mut self.shelf_selection {
                    if shelf::get(id).is_some_and(|it| !it.copying) { sel.toggle(id); }
                }
            }
            Hit::ShelfAll => {
                if let Some(sel) = &mut self.shelf_selection {
                    sel.toggle_all(&shelf::items(), self.shelf_filter, shelf::now());
                }
            }
            Hit::ShelfClear | Hit::ShelfDelete => {
                let list = shelf::items();
                let now = shelf::now();
                if hit == Some(Hit::ShelfClear) {
                    let mut sel = shelf::Selection::default();
                    sel.toggle_all(&list, shelf::FILTER_OLD, now);
                    self.shelf_selection = Some(sel);
                }
                if let Some(sel) = &mut self.shelf_selection {
                    sel.prepare(&list, self.shelf_filter, now);
                }
            }
            Hit::Undo => self.undo.restore(&mut self.clips),
            Hit::ShelfConfirm => {
                if let Some(sel) = self.shelf_selection.take().filter(|s| s.confirm) {
                    for id in &sel.ids {
                        if let Some(it)=shelf::get(*id){recent::file(&it.path,5)}
                    }
                    self.undo.shelf(sel.ids);
                    self.shelf_scroll = 0.0;
                    self.shelf_shown = 0.0;
                }
            }
            Hit::ShelfFolder(id) => {
                if let Some(it) = shelf::get(id).filter(|i| !i.copying) {
                    controls::show_in_folder(&it.path);
                    self.open = false;
                }
            }
            Hit::ShelfFilter(f) => {
                self.shelf_selection = None;
                self.shelf_filter = f;
                self.shelf_scroll = 0.0;
                self.shelf_shown = 0.0;
            }
            Hit::Timer => self.toggle_timer(),
            Hit::Transfer(cancel)=>transfer::control(cancel),
            Hit::StartApp(i)=>{self.ask_blur();self.open=false;actions::launch(i);}
            Hit::Desk(page) => {
                self.ask_blur();
                self.desk.switch(page);
                if page==1{self.ask_focus_on()}
            }
            Hit::TextTool(25)=>{
                let text=self.desk.edit.selected().unwrap_or(&self.desk.edit.text);
                if !text.trim().is_empty() && !extras::private(){
                    actions::speak(text,workbench::LANGS[self.desk.pair.1].0);
                    self.desk.message=tr("Reading aloud…","Đang đọc…");
                }else{self.desk.message=tr("Empty or private","Văn bản trống hoặc riêng tư");}
            }
            Hit::TextTool(26)=>{
                if let Some(t)=clip::read_text(self.hwnd).filter(|t| !extras::private() && !t.contains('@') && t.len()<=ask::TRANSLATE_MAX && !t.trim().is_empty()){
                    self.desk.reset();self.desk.edit.set(t);self.desk.translate_auto();self.ask_focus_on();
                }else{self.desk.message=tr("Clipboard unavailable or too long","Không thể dịch nội dung đã chép");}
            }
            Hit::TextTool(0) => {self.desk.translate();self.ask_focus_on();}
            Hit::TextTool(op @ (21..=23|30..=39))=>{self.desk.languages(op);self.ask_focus_on();}
            Hit::TextTool(op) => {
                self.desk.reset();
                match op {
                    40=>{self.desk.day=(self.desk.day+1)%4;self.desk.offset=0;}
                    41=>{self.desk.kind=(self.desk.kind+1)%6;self.desk.offset=0;}
                    20=>{},
                    13=>self.desk.edit.undo(true),
                    14=>{self.desk.message=if clip::write_text(self.hwnd,&self.desk.edit.text){tr("Copied","Đã chép")}else{tr("Copy failed","Không chép được")};}
                    15=>self.desk.edit.set(String::new()),
                    16=>if let Some(t)=clip::read_text(self.hwnd){self.desk.edit.insert(&t.replace("\r\n","\n"),workbench::LIMIT)},
                    17=>self.desk.offset=recent::page(&self.desk.filter,self.desk.offset,self.desk.day,self.desk.kind).2.saturating_sub(4),
                    18=>self.desk.offset+=4,
                    19=>reg::set_bool("Recent48",!reg::get_bool("Recent48",true)),
                    _=>{
                        self.desk.tool(op);
                        if self.desk.message.is_empty(){recent::log(3,panel::text_tool_name(op));}
                    }
                }
                if op<=16 || op==24 || op==20 {self.ask_focus_on()}
            }
            Hit::PinRecent(id)=>{recent::toggle_pin(id);self.desk.offset=0;}
            Hit::Recent(id)=>if let Some(r)=recent::get(id){
                if r.kind==0 {
                    self.ask_text=r.name;self.ask_answer.clear();self.desk.switch(0);self.ask_focus_on();
                }else if r.copy{
                    self.desk.message=if recent::restore(id){tr("Restoring…","Đang khôi phục…")}else{tr("Try again","Thử lại sau")};
                }
            },
            Hit::AskField => self.ask_focus_on(),
            Hit::TrLang(src) => {
                self.tr_pick = if self.tr_pick == Some(src) { None } else { Some(src) };
            }
            Hit::TrPick(i) => {
                if self.tr_pick == Some(true) {
                    self.tr_sl = i;
                } else {
                    self.tr_tl = i.max(1);
                }
                self.tr_pick = None;
                self.tr_changed(true);
            }
            Hit::TrPickClose => self.tr_pick = None,
            Hit::TrPickNone => {}
            Hit::TrAt(i) => {
                let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
                if self.tab==panel::T_ASK{self.desk.reset();self.desk.edit.go(i,shift)}else{self.tr_box.go(i, shift);}
                self.ask_focus_on();
            }
            Hit::TrSwap => {
                // the source becomes the target; a detected source (or, not yet known, the other
                // of Vietnamese and English) the new target... and the translation the new text
                let found = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == self.tr_from).map(|i| i + 1);
                let src = if self.tr_sl == 0 { found.unwrap_or(if self.tr_tl == 1 { 2 } else { 1 }) } else { self.tr_sl };
                (self.tr_sl, self.tr_tl) = (self.tr_tl, src);
                if !self.tr_out.is_empty() && self.tr_rx.is_none() {
                    let out = std::mem::take(&mut self.tr_out);
                    self.tr_box.set(out);
                }
                self.tr_changed(true);
            }
            Hit::TrCopy => {
                let ok = clip::write_text(self.hwnd, &self.tr_out);
                self.show(Act::Info { icon: IC_TRANSLATE, label: tr("Translate", "Dịch").into(), state: if ok { tr("Translation copied", "Đã chép bản dịch") } else { tr("Not copied", "Chưa chép được") }.into(), on: ok });
            }
            Hit::TrClear => {
                self.tr_box.set(String::new());
                self.tr_changed(true);
                self.ask_focus_on();
            }
            Hit::SetJump(i) => {
                if let Some(&(en, vi, page, _)) = panel::SETTINGS_INDEX.get(i) {
                    recent::log(4,tr(en,vi));
                    self.ask_blur();
                    self.open_settings(Some(page));
                }
            }
            Hit::AskTry(i) => {
                if let Some(q) = panel::ask_examples().get(i) {
                    self.ask_text = q.to_string();
                    if *q=="/download"{self.ask_text.push(' ');self.ask_answer.clear();}else{self.ask_submit();}
                    self.ask_focus_on();
                }
            }
            Hit::WPin(i) => {
                self.w_pins[i] = (self.w_pins[i] + 1) % 3;
                widgets::save_pins(&self.w_pins);
            }
            Hit::WEdit(k) => self.widget_edit(k),
            Hit::WAppSort(by_mem) => widgets::set_apps_by_memory(by_mem),
            Hit::WUsageDays(d) => usage::set_range(d),
            Hit::WUsageReport => {
                std::thread::spawn(usage::report);
            }
            Hit::WEndApp(key) => {
                // the app whose × it was (found by its name: the rows move as the use changes)
                if let Some(s) = widgets::stats() {
                    if let Some(app) = s.apps.iter().find(|a| widgets::app_key(&a.exe) == key) {
                        widgets::end_app(&app.exe);
                        let name = app.exe.trim_end_matches(".exe").to_string();
                        self.show(Act::Info { icon: '\u{E711}', label: name, state: tr("Closing…", "Đang tắt…").into(), on: false });
                    }
                }
            }
            Hit::StatsDays(d) => panel::set_stats_days(d as u32),
            Hit::StatsClear => panel::stats_clear_click(),
            Hit::Ai(i) => {
                if let Some(site) = panel::site(i as usize) {
                    controls::open_url(site.1);
                    // the page opens in the browser: the panel folds out of its way
                    self.open = false;
                }
            }
            Hit::WPage(next) => {
                self.ask_blur();
                self.menu = None;
                self.w_page = widgets::next_page(widgets::shown_page(self.w_page), next);
            }
            Hit::WSettings => {
                self.ask_blur();
                self.menu = None;
                self.open = false;
                self.open_settings(Some(panel::SP_WIDGETS));
            }
            Hit::WWatch(reset) => {
                if reset { widgets::watch_reset() } else { widgets::watch_toggle() }
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Hit::WWater(more) => {
                let ymd = self.info.lock().unwrap().ymd;
                widgets::water_add((ymd.0, ymd.1, ymd.2), more);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Hit::WCopyIp => {
                if let Some(ip) = widgets::local_ip() {
                    if clip::write_text(self.hwnd, &ip) {
                        self.show(Act::Info { icon: widgets::IC_IP, label: tr("Copied", "Đã copy").into(), state: ip, on: true });
                    }
                }
            }
            Hit::TodoField => {
                self.label_edit = false;
                self.ask_focus_on();
            }
            Hit::AlarmLabel => {
                self.alarm_text = remind::alarm_label(self.alarm_slot);
                self.label_edit = true;
                self.ask_focus_on();
            }
            Hit::TodoToggle(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.done = !t.done;
                    if t.done {
                        self.emote(Mood::Love, 2500);
                    }
                    remind::save_todos(&self.todos);
                }
            }
            Hit::TodoPin(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.pin = !t.pin;
                    // the note's place on the closed island shows it
                    if t.pin && self.w_pins[widgets::NOTE] == widgets::OFF {
                        self.w_pins[widgets::NOTE] = widgets::NUMBER;
                        widgets::save_pins(&self.w_pins);
                    }
                    remind::save_todos(&self.todos);
                    self.w_pinned_at = Instant::now() - Duration::from_secs(1);
                }
            }
            Hit::TodoRemind(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.at = remind::next_remind(t.at, remind::unix_now());
                    remind::save_todos(&self.todos);
                }
            }
            Hit::TodoDel(i) => {
                if i < self.todos.len() {
                    self.todos.remove(i);
                    remind::save_todos(&self.todos);
                }
            }
            Hit::Calendar(date) => {
                if self.w_edit==Some(calendar::EDIT) { self.ask_blur(); }
                self.calendar_date=date;
                self.dirty=true;
            }
            Hit::CalendarPin(date) => {
                if self.w_edit==Some(calendar::EDIT) { self.ask_blur(); }
                calendar::pin(date);
                self.dirty=true;
            }
            Hit::AlarmDay(day) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.repeat=match day { 7=>0, 8=>127, _=>alarm.repeat^(1<<day) };
                alarm.save_options(self.alarm_slot);
            }
            Hit::AlarmDelay(delay) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.delay=delay;
                alarm.save_options(self.alarm_slot);
            }
            Hit::AlarmTone(tone) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.tone=tone;
                alarm.save_options(self.alarm_slot);
            }
            Hit::Pomodoro => {
                if self.pomodoro>0 {
                    self.pomodoro=0;
                    self.timer=None;
                } else if self.timer.is_none() {
                    self.pomodoro=1;
                    let len=Duration::from_secs(25*60);
                    self.timer=Some((Instant::now()+len,len,true));
                }
                self.dirty=true;
            }
            Hit::AlarmAdd => {
                if self.ask_focus { self.ask_blur(); }
                if let Some(slot)=remind::add_slot(&mut self.alarm_count) {
                    self.alarm_slot=slot;
                    reg::set_dword(reg::SETTINGS,"AlarmCount",self.alarm_count as u32);
                    self.dirty=true;
                }
            }
            Hit::AlarmDel => {
                // keep a name being typed with its own alarm before the others move up
                if self.ask_focus { self.ask_blur(); }
                let (slot, count) = (self.alarm_slot, self.alarm_count);
                if self.ringing && self.ringing_slot == slot { self.stop_alarm(); }
                // a snooze or a queued ring stays with its alarm
                self.alarms[slot..count].rotate_left(1);
                self.alarm_count = remind::remove_slot(slot, count);
                self.alarms[count - 1] = remind::Alarm::load(count - 1);
                if self.ringing_slot > slot { self.ringing_slot -= 1; }
                self.alarm_slot = slot.min(self.alarm_count - 1);
                self.dirty = true;
            }
            Hit::AlarmSlot(slot) => {
                if self.ask_focus { self.ask_blur(); }
                self.alarm_slot = slot;
                self.dirty = true;
            }
            Hit::AlarmToggle => {
                let alarm = &mut self.alarms[self.alarm_slot];
                alarm.set(self.alarm_slot, !alarm.on, alarm.at);
            }
            Hit::AlarmStep(up) => {
                let s = remind::ALARM_STEP;
                let alarm = &mut self.alarms[self.alarm_slot];
                let at = (alarm.at + if up { s } else { 1440 - s }) % 1440;
                alarm.set(self.alarm_slot, alarm.on, at);
            }
            Hit::Break(m) => {
                self.break_every = m;
                self.break_since = Instant::now();
                remind::save_break_every(m);
            }
            Hit::Nudge(k, m) => {
                let k = k as usize;
                self.nudges[k] = (m, Instant::now());
                remind::save_nudge_every(k, m);
            }
            Hit::UpdateCheck => update::retry(),
            Hit::Report => {
                use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
                let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
                clip::write_text(self.hwnd, &guard::report(screen, self.canvas.scale, self.taskbar));
                controls::open_url("https://github.com/nameisminh/mig/issues/new");
                self.show(Act::Info { icon: '\u{EBE8}', label: tr("Report copied", "Đã chép báo lỗi").into(),
                    state: tr("Paste it on GitHub", "Dán vào trang GitHub").into(), on: true });
            }
            Hit::Disconnect(id) => remote::disconnect(id),
            Hit::Extra(id) => self.extra(id),
            Hit::UpdateManual => controls::open_url(update::RELEASES),
            Hit::Update => {
                self.open = false; // the island shows how the download goes
                update::install(false);
            }
            Hit::Media(c) => {
                let _ = self.cmd.send(c);
            }
            Hit::VolumeMute => audio::send(audio::Cmd::ToggleMute),
            Hit::MicMute | Hit::CallMute => audio::send(audio::Cmd::ToggleMicMute),
            Hit::Dark => {
                self.dark = !self.dark;
                let dark = self.dark;
                std::thread::spawn(move || controls::set_dark_mode(dark));
            }
            Hit::Radio(wifi) => quick::toggle(wifi),
            Hit::PowerMode(m) => quick::set_power_mode(m),
            Hit::Snip => {
                self.open = false;
                controls::open_url("ms-screenclip:");
            }
            Hit::Launch(i) => {
                let Some(&(en, vi, _, _, url)) = panel::LAUNCH.get(i as usize) else { return };
                recent::log(6,tr(en,vi));
                if !url.is_empty() {
                    self.open = false;
                    controls::open_url(url);
                } else if let Some(img) = self.clips.iter().take(1).find_map(|c| c.image.clone()) {
                    // the converter: the newest copied picture, else pick a file
                    self.conv = Some((ConvSrc::Clip(img), convert::Opts::load()));
                } else {
                    self.conv_rx = Some(pick_file(self.cap_hwnd().0 as isize,
                        tr("File to convert", "Chọn tệp để chuyển đổi"),
                        tr("Images, video, music", "Ảnh, video, nhạc"),
                        "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp;*.heic;*.tif;*.tiff;*.mp4;*.m4v;*.mov;*.mkv;*.avi;*.wmv;*.3gp;*.webm;*.mp3;*.m4a;*.wav;*.wma;*.aac;*.flac",
                    ));
                }
            }
            Hit::Shot => {
                self.open = false;
                self.shot_at = Some(Instant::now() + Duration::from_millis(350));
            }
            Hit::Record => self.toggle_recording(false),
            Hit::Voice => self.toggle_voice(),
            Hit::RecFolder => record::open_folder(),
            Hit::Ocr => self.pick_region(select::Purpose::Text),
            Hit::Tool(3) => self.home_layout.qr = !self.home_layout.qr,
            Hit::Tool(t) => {
                self.home_layout.qr = false;
                self.home_tool(t);
            }
            Hit::QrTool(scan) => {
                self.home_layout.qr = false;
                if scan { self.pick_region(select::Purpose::Qr) } else { self.home_tool(3) }
            }
            Hit::GreetingReplay => {
                if self.ask_focus { self.ask_blur(); }
                if !self.ringing && !matches!(self.act,Some((Act::Offer {..},_))) {
                    self.open=false;
                    self.hover_opened=false;
                    self.hover_since=None;
                    self.greeting=Some(greeting::Greeting::preview(sys::reduce_motion()));
                    self.dirty=true;
                }
            }
            Hit::HomeEdit => self.home_layout.edit = if self.home_layout.edit.is_some() { None } else { Some(0) },
            Hit::HomeSlot(i) => self.home_layout.edit = Some(i as usize),
            Hit::HomePick(i) => self.home_layout.pick(i),
            Hit::CamStart => {
                if self.open && self.tab == panel::T_MIRROR && !self.in_sw {
                    set_capture(self.hwnd, false);
                    self.mirror_private = true;
                    camera::start();
                }
            }
            Hit::CamStop => camera::stop(),
            Hit::CamShare => camera::toggle_share(),
            Hit::CamPrivacy => {
                self.open = false;
                controls::open_url("ms-settings:privacy-webcam");
            }
            Hit::MusicBig(big) => self.music.big = big,
            Hit::QrLog(i) => {
                // show a saved code again on its card (the panel makes way for it)
                if let Some(text) = saved::list().get(i).cloned() {
                    let link = text.trim().starts_with("https://") || text.trim().starts_with("http://");
                    let pic = saved::picture(&text).map(|(w, h, px)| (w, h, Arc::new(px)));
                    self.open = false;
                    self.show(Act::Qr { text, link, pic, ocr: false });
                }
            }
            Hit::QrLogDel(i) => saved::remove(i),
            Hit::ColorSwatch(i) => {
                if let Some(&rgb) = saved::colors().get(i) {
                    let hex = saved::hex(rgb);
                    let ok = clip::write_text(self.hwnd, &hex);
                    self.show(Act::Info { icon: '\u{E790}', label: hex, state: if ok { tr("copied", "đã copy") } else { tr("not copied", "chưa copy được") }.into(), on: ok });
                }
            }
            Hit::ColorDel(i) => saved::remove_color(i),
            Hit::HomeLeft(n) => {
                self.music.home_left = n.min(3);
                reg::set_dword(reg::SETTINGS, "HomeLeft", self.music.home_left as u32);
            }
            Hit::AppPin(i) => {
                if let Some(p) = pins::list().get(i) {
                    // it hops while it starts, like on a dock; the panel folds after (see tick)
                    controls::open_url(&p.path);
                    if sys::reduce_motion() {
                        self.open = false;
                    } else {
                        self.hop = Some((i, Instant::now()));
                    }
                    self.dirty = true;
                }
            }
            Hit::AppPinDel(i) => pins::remove(i),
            Hit::AppPinAdd => self.pin_rx = Some(pick_file(self.cap_hwnd().0 as isize, tr("App to pin", "Chọn app để ghim"), tr("Apps", "Ứng dụng"), "*.exe;*.lnk;*.url;*.bat;*.cmd")),
            Hit::LyricsHide(hide) => self.hide_lyrics(hide),
            Hit::RecVol(_) | Hit::ThemeTune(_) | Hit::EyeTune(_) | Hit::EyeShape(_) => {}
            Hit::ClipPin(i) => self.toggle_pin(i),
            Hit::ClipDelete(i) => {
                if i < self.clips.len() {
                    let item = self.clips.remove(i);
                    if item.pinned { clip::save_pins(&self.clips); }
                    self.undo.copies(vec![(i, item)]);
                    self.clip_scroll = self.clip_scroll.min(self.clips.len().saturating_sub(1));
                }
            }
            Hit::Clip(i) => {
                if self.copy_clip(i) {
                    self.show(Act::Info {
                        icon: '\u{E8C8}',
                        label: tr("Copied", "Đã copy").into(),
                        state: tr("Ready to paste", "Sẵn sàng dán").into(),
                        on: true,
                    });
                    self.open = false;
                }
            }
            Hit::ClipClear => {
                let items = self.clips.iter().enumerate().filter(|(_,c)| !c.pinned)
                    .map(|(i,c)| (i,c.clone())).collect();
                self.undo.copies(items);
                self.clips.retain(|c| c.pinned);
            }
            Hit::ClipSearch => self.ask_focus_on(),
            Hit::SetSearch => self.set_search_on(),
            Hit::SetSearchClear => {
                self.set_query.clear();
                self.set_search_on();
            }
            Hit::SetResult(p, y) => self.set_go(p, y as f32),
            Hit::PeekTool(t) => self.peek_tool(t),
            Hit::ClipView(i) => {
                if let Some(it) = self.clips.get(i).cloned() {
                    self.sheet = Some(peek::clip(&it));
                    self.peek_rx = None;
                    self.peek_src = Some(PeekSrc::Clip(it));
                    self.peek_scroll = 0.0;
                }
            }
            Hit::ShelfView(id) => {
                shelf::mark_used(id);
                if let Some(it) = shelf::get(id) {
                    self.sheet = None;
                    self.peek_rx = Some(peek::file(it.path.clone(), it.name));
                    self.peek_src = Some(PeekSrc::File(it.path));
                    self.peek_scroll = 0.0;
                }
            }
            Hit::PeekClose | Hit::PeekX => self.close_peek(),
            Hit::PeekBack => {
                if let Some((p, scroll)) = self.peek_stack.pop() {
                    self.sheet = Some(p);
                    self.peek_rx = None;
                    self.peek_scroll = scroll;
                    self.peek_zoom = 1.0;
                    self.peek_anchor = None;
                }
            }
            Hit::PeekImage => {}
            Hit::PeekEntry(k) => {
                let next = match self.sheet.as_ref().map(|p| &p.body) {
                    Some(peek::Body::Files { list, archive, .. }) => list.get(k).map(|e| (e.name.clone(), e.dir, e.path.clone(), archive.clone())),
                    _ => None,
                };
                match next {
                    // a folder on disk opens in Explorer
                    Some((_, true, Some(path), _)) => {
                        controls::open_url(&path);
                        self.close_peek();
                        self.open = false;
                    }
                    Some((name, false, Some(path), _)) => {
                        let leaf = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
                        self.peek_push(peek::file(path, leaf));
                    }
                    Some((name, false, None, Some(archive))) => self.peek_push(peek::entry(archive, name)),
                    _ => {}
                }
            }
            Hit::PeekLink => {
                if let Some((_, url)) = self.sheet.as_ref().and_then(|p| p.link.clone()) {
                    controls::open_url(&url);
                    self.close_peek();
                    self.open = false;
                }
            }
            // a file opened from a list (or a shelf file): open what the sheet shows
            Hit::PeekAct if !self.peek_stack.is_empty() || matches!(self.peek_src, Some(PeekSrc::File(_))) => {
                if let Some(path) = self.sheet.as_ref().and_then(|p| p.path.clone()) {
                    self.close_peek();
                    controls::open_url(&path);
                    self.open = false;
                }
            }
            Hit::PeekAct => match self.peek_src.take() {
                Some(PeekSrc::Clip(it)) => {
                    self.close_peek();
                    // the list may have moved since: find the same item again
                    if let Some(i) = self.clips.iter().position(|c| c.same(&it)) {
                        if self.copy_clip(i) {
                            self.show(Act::Info {
                                icon: '\u{E8C8}',
                                label: tr("Copied", "Đã copy").into(),
                                state: tr("Ready to paste", "Sẵn sàng dán").into(),
                                on: true,
                            });
                            self.open = false;
                        }
                    }
                }
                Some(PeekSrc::File(path)) => {
                    self.close_peek();
                    controls::open_url(&path);
                    self.open = false;
                }
                Some(PeekSrc::Notes) => self.peek_src = Some(PeekSrc::Notes),
                None => {}
            },
            Hit::Shelf(id) | Hit::ShelfOpen(id) => {
                // a click opens it in its app
                if let Some(it) = shelf::get(id).filter(|i| !i.copying) {
                    shelf::mark_used(id);
                    recent::log(7,&it.name);
                    controls::open_url(&it.path);
                    self.open = false;
                }
            }
            Hit::ShelfDel(id) => {
                let mut sel = shelf::Selection::default();
                sel.toggle(id);
                sel.prepare(&shelf::items(), self.shelf_filter, shelf::now());
                self.shelf_selection = sel.confirm.then_some(sel);
            }
            Hit::ShelfPhone(id) => {
                shelf::mark_used(id);
                // no phone yet: the same as sending from the tray (how to connect one, it waits)
                if !remote::push(id) {
                    if let Some(it) = shelf::get(id) {
                        self.send_to_phone(vec![it.path]);
                    }
                }
            }
            Hit::ShelfPick => self.shelf_pick_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to keep on the shelf", "Chọn file đưa vào Kệ file"))),
            Hit::ShelfToPhone => self.send_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to send to the phone", "Chọn file gửi sang điện thoại"))),
            Hit::ShelfConvert(id) => {
                shelf::mark_used(id);
                if let Some(it) = shelf::get(id) {
                    self.conv = Some((ConvSrc::Files(vec![it.path]), convert::Opts::load()));
                }
            }
            Hit::ClipConvert(i) => {
                if let Some(img) = self.clips.get(i).and_then(|c| c.image.clone()) {
                    self.conv = Some((ConvSrc::Clip(img), convert::Opts::load()));
                }
            }
            Hit::ConvGo => {
                if let Some((src, opts)) = self.conv.take() {
                    opts.save();
                    match src {
                        ConvSrc::Files(paths) if paths.iter().all(|p| convert::is_media(p)) => {
                            // video takes a while: say it started
                            self.show(Act::Info {
                                icon: '\u{E8B2}', // movie
                                label: format!("{} {}", tr("Converting to", "Đang đổi sang"), convert::MEDIA[opts.media.min(convert::MEDIA.len() - 1)]),
                                state: format!("{} {} · {}", paths.len(), tr("files", "tệp"), tr("it tells you when done", "xong sẽ báo")),
                                on: true,
                            });
                            convert::spawn_media(paths, opts);
                        }
                        ConvSrc::Files(paths) if paths.iter().all(|p| convert::is_pdf(p)) => {
                            // a long PDF read page by page takes a while too
                            self.show(Act::Info {
                                icon: '\u{E8A5}', // a PDF
                                label: format!("{} {}", tr("Converting to", "Đang đổi sang"), convert::PDF_TO[opts.pdf.min(convert::PDF_TO.len() - 1)]),
                                state: format!("{} {} · {}", paths.len(), tr("files", "tệp"), tr("it tells you when done", "xong sẽ báo")),
                                on: true,
                            });
                            convert::spawn_pdf(paths, opts);
                        }
                        ConvSrc::Files(paths) => convert::spawn(paths, opts),
                        ConvSrc::Clip(img) => match clip::dib_rgba(&img.dib) {
                            Some((w, h, px)) => convert::spawn_pixels(w, h, px, opts),
                            None => events::log("convert: clipboard image in an unknown layout"),
                        },
                    }
                    // the new files land on the shelf
                    self.tab = panel::T_SHELF;
                }
            }
            Hit::ConvCancel => self.conv = None,
            Hit::ConvBlock => {}
            Hit::Offer(_) | Hit::QrBtn(_) | Hit::AlarmBtn(_) | Hit::NotifMute | Hit::ClipCard | Hit::ClipFolder | Hit::Pin(_) => {}
            Hit::Phone => {
                if remote::info().is_some() {
                    remote::stop();
                } else if !remote::start() {
                    self.show(Act::Info {
                        icon: '\u{E8EA}',
                        label: tr("Phone remote", "Remote điện thoại").into(),
                        state: tr("Couldn't open a port", "Không mở được cổng").into(),
                        on: false,
                    });
                    self.open = false;
                }
            }
            Hit::PhoneZoom => {
                self.phone_zoom = !self.phone_zoom;
                self.last_key.clear();
                self.dirty = true;
            }
            Hit::PhoneKey => remote::new_key(),
            Hit::PhoneRelay => self.toggle_relay(),
            Hit::Volume | Hit::Bright | Hit::Seek | Hit::MirrorFrost => {}
        }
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
            && !transfer::active() && !actions::archiving()
            && self.sw.is_none()
            && (self.act.is_none() || (update::busy() && matches!(self.act, Some((Act::Info { icon: remind::IC_UPDATE, .. }, _)))))
            && !self.fs_hidden
            && !self.fs_line
            && !self.ringing
            && self.mic_since.is_none()
            && self.timer.is_none()
            && self.shutdown_at.is_none()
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
        match record::since() {
            Some(t) => {
                let secs = t.elapsed().as_secs();
                let shown = matches!(self.act, Some((Act::Rec { secs: s }, _)) if s == secs);
                if !shown && !matches!(self.act, Some((Act::Alarm { .. }, _))) {
                    self.act = Some((Act::Rec { secs }, Instant::now() + Duration::from_secs(24 * 3600)));
                    self.dirty = true;
                }
            }
            None => {
                if matches!(self.act, Some((Act::Rec { .. }, _))) {
                    self.act = None;
                }
            }
        }
        // a voice note: its pill with the time and the mic's level, redrawn while it runs
        match voice::since() {
            Some(t) => {
                let secs = t.elapsed().as_secs();
                if !matches!(self.act, Some((Act::Alarm { .. } | Act::Rec { .. }, _))) {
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

    /// A tab-bar button: its group opens on the page last shown there.
    fn go_group(&mut self, g: u8) {
        self.tab = match panel::G_PAGES.get(g as usize) {
            Some(pages) => {
                let p = self.last_page[g as usize];
                if pages.contains(&p) { p } else { pages[0] }
            }
            None => {
                // the gear: settings grow out of the island (and fold back into this tab)
                self.open_settings(None);
                return;
            }
        };
        self.menu = None;
    }

    fn on_hotkey(&mut self) {
        if self.fs_hidden {
            return;
        }
        self.dirty = true;
        if self.open && self.tab == panel::T_ASK && self.ask_focus {
            self.ask_blur();
            self.open = false;
            return;
        }
        self.user_hidden = false;
        self.open = true;
        self.tab = panel::T_ASK;
        self.desk.switch(0);
        self.act = None;
        self.ask_focus_on();
    }

    /// The assigned hotkey or the Copy text button: drag around some text on screen to copy it.
    fn pick_text(&mut self) {
        self.pick_region(select::Purpose::Text);
    }

    /// The next (1) or previous (-1) page through every visible tab, round and round.
    fn step_page(&mut self, step: i32) {
        let pages = panel::page_list(&self.page_order, self.tab_hidden);
        if pages.is_empty() {
            return;
        }
        let i = pages.iter().position(|&p| p == self.tab).unwrap_or(0) as i32;
        let p = pages[(i + step).rem_euclid(pages.len() as i32) as usize];
        let g = panel::group_of(p);
        self.tab = p;
        self.last_page[g as usize] = p;
        self.dirty = true;
    }

    fn toggle_page(&mut self, page: u8) {
        self.tab_hidden ^= 1 << page;
        reg::set_dword(reg::SETTINGS, "PageHidden", self.tab_hidden as u32);
        if self.tab == page && self.tab_hidden & (1 << page) != 0 {
            self.tab = panel::page_list(&self.page_order, self.tab_hidden).first().copied().unwrap_or(panel::T_HOME);
        }
        self.dirty = true;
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

    /// A QR code of `text`, on the preview sheet (as a copied text shows).
    fn qr_sheet(&mut self, text: &str) {
        if text.len() > 1500 {
            self.show(Act::Info { icon: '\u{ED14}', label: tr("QR code", "Mã QR").into(), state: tr("The text is too long", "Chữ dài quá").into(), on: false });
            return;
        }
        let it = clip::Item { text: text.to_string(), image: None, pinned: false, rich: Vec::new(), files: false };
        self.peek_qr = Some(remote::qr(text));
        self.sheet = Some(peek::clip(&it));
        self.peek_rx = None;
        self.peek_src = Some(PeekSrc::Clip(it));
        self.peek_scroll = 0.0;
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

    fn island_action(&mut self, act: keys::Action) {
        use keys::Action;
        self.greeting = None;
        self.dirty = true;
        match act {
            Action::Open => {
                self.open = true;
                self.act = None;
            }
            Action::PlayPause => {
                let _ = self.cmd.send(MediaCmd::Toggle);
            }
            Action::NextTrack => {
                let _ = self.cmd.send(MediaCmd::Next);
            }
            Action::Ask => self.on_hotkey(),
            Action::CopyText => self.pick_text(),
            Action::Translate => self.pick_region(select::Purpose::Translate),
            Action::ScanQr => self.pick_region(select::Purpose::Qr),
            Action::Screenshot => self.shot_at = Some(Instant::now() + Duration::from_millis(120)),
            Action::MicMute => audio::send(audio::Cmd::ToggleMicMute),
            Action::Nothing => {}
        }
    }

    /// A middle or right click (`keys::MIDDLE` / `keys::RIGHT`) let go on the closed island.
    fn on_other_click(&mut self, gesture: usize) {
        if let Some(p) = self.local_cursor() {
            self.mouse = Some(p);
        }
        let Some(m) = self.mouse else { return };
        if self.open || !self.contains(m, 0.0) {
            return;
        }
        self.island_action(keys::action(gesture));
    }

    /// Settings: wait for the next key press to become hotkey `slot` (a second tap cancels).
    fn edit_hotkey(&mut self, slot: usize) {
        if let Some(was) = self.hk_edit {
            self.ask_blur(); // ends the wait, the old keys stay
            if was == slot {
                return;
            }
        }
        // let the current keys through to us while waiting
        for s in 0..keys::HOTKEYS {
            keys::unregister(self.hwnd, s);
        }
        self.hk_edit = Some(slot);
        self.hk_fail = None;
        self.ask_focus_on();
    }

    /// A key pressed while the island has the keyboard. True if it was taken (a new hotkey).
    fn on_key(&mut self, vk: u32) -> bool {
        // the translator's field: arrows (shift selects), Home / End (Ctrl: the whole text), Delete
        if self.hk_edit.is_none() && self.ask_focus && self.tr_typing() {
            use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
            let (shift, ctrl) = unsafe { (GetKeyState(0x10) < 0, GetKeyState(0x11) < 0) };
            if self.tab==panel::T_ASK && matches!(vk,0x23..=0x28|0x2E){self.desk.reset();}
            let b = if self.tab==panel::T_ASK { &mut self.desk.edit }else{ &mut self.tr_box };
            match vk {
                0x25 | 0x27 => b.step(vk == 0x27, shift),
                0x26 | 0x28 => b.line_step(vk == 0x28, shift),
                0x24 | 0x23 if ctrl => b.go(if vk == 0x23 { usize::MAX } else { 0 }, shift),
                0x24 | 0x23 => b.line_edge(vk == 0x23, shift),
                0x2E => {
                    let before = b.text.len();
                    b.erase(true);
                    if self.tab==panel::T_ASK {self.desk.reset()} else if self.tr_box.text.len() != before {
                        self.tr_changed(false);
                    }
                }
                _ => return false,
            }
            self.dirty = true;
            return true;
        }
        let Some(slot) = self.hk_edit else { return false };
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE, VK_ESCAPE};
        self.dirty = true;
        if vk == VK_ESCAPE.0 as u32 {
            self.ask_blur();
        } else if vk == VK_BACK.0 as u32 || vk == VK_DELETE.0 as u32 {
            keys::save_hotkey(slot, keys::Hotkey::OFF);
            self.ask_blur();
        } else if let Some(hk) = keys::from_press(vk) {
            let other = (0..keys::HOTKEYS).any(|s| s != slot && keys::hotkey(s) == hk);
            // try it now: another app may already hold it
            if !other && keys::register(self.hwnd, slot, hk) {
                keys::save_hotkey(slot, hk);
            } else {
                self.hk_fail = Some((slot, Instant::now()));
            }
            self.ask_blur();
        }
        true
    }

    /// Files dragged over the island (shelf::DRAG_*). Closed, it opens into drop targets (keep on
    /// the shelf, send to the phone, convert) and the one under the pointer lights up; dropped
    /// there, that is done and the island folds back, without the panel opening. Open, the shelf
    /// tab takes them as before.
    fn on_drag(&mut self, what: usize) {
        self.dirty = true;
        match what {
            shelf::DRAG_IN if self.open => {
                self.tab = panel::T_SHELF;
            }
            shelf::DRAG_IN => {
                // (only folders: nothing to take)
                let Some((files, _)) = shelf::dragging().filter(|(f, _)| !f.is_empty()) else { return };
                if let Some(d) = &mut self.drag {
                    // back in after passing between mig's windows: the same drag
                    d.left_at = None;
                } else {
                    let zones = drop_zones(&files);
                    self.drag = Some(DragUi { glow: vec![0.0; zones.len()], zones, files, hot: None, since: Instant::now(), left_at: None });
                }
                self.user_hidden = false;
                self.drag_hot();
            }
            shelf::DRAG_MOVE => self.drag_hot(),
            shelf::DRAG_OUT => {
                if let Some(d) = &mut self.drag {
                    d.left_at = Some(Instant::now());
                }
            }
            _ => {
                let (files, at) = shelf::take_drop();
                let drag = self.drag.take();
                if files.is_empty() {
                    return;
                }
                if drag.is_none() || self.open {
                    let (ox,oy) = self.origin();
                    let pos = ((at.0-ox) as f32 / self.canvas.scale, (at.1-oy) as f32 / self.canvas.scale);
                    if self.open && matches!(self.hits.at(pos).map(|r| r.hit),
                        Some(Hit::Tab(panel::T_PHONE) | Hit::ShelfToPhone | Hit::Tool(11))) {
                        self.send_to_phone(files);
                        return;
                    }
                    // the open panel: on the shelf, and pictures / media go to the converter
                    for f in files.iter().rev() {
                        shelf::add(f.clone());
                    }
                    self.open = true;
                    self.tab = panel::T_SHELF;
                    self.act = None;
                    if drop_zones(&files).contains(&DROP_CONVERT) {
                        self.open_converter(files);
                    }
                    return;
                }
                let zones = drag.map(|d| d.zones).unwrap_or_default();
                let zone = self.drop_zone_at(at, &zones).unwrap_or(DROP_SHELF);
                self.act = None;
                let n = files.len();
                match zone {
                    DROP_ZIP => actions::zip(files),
                    DROP_PHONE => self.send_to_phone(files),
                    DROP_CONVERT => {
                        for f in files.iter().rev() {
                            shelf::add(f.clone());
                        }
                        self.open_converter(files);
                    }
                    _ => {
                        for f in files.iter().rev() {
                            shelf::add(f.clone());
                        }
                        self.show(Act::Info {
                            icon: '\u{E8B7}',
                            label: tr("On the shelf", "Đã cất vào Kệ file").into(),
                            state: format!("{n} {}", tr(if n == 1 { "file" } else { "files" }, "tệp")),
                            on: true,
                        });
                    }
                }
            }
        }
    }

    /// The island's drop target under a screen point, if any.
    fn drop_zone_at(&self, (px, py): (i32, i32), zones: &[u8]) -> Option<u8> {
        let (ox, oy) = self.origin();
        let s = self.canvas.scale;
        let (lx, ly) = ((px - ox) as f32 / s, (py - oy) as f32 / s);
        let rect = if self.lay_to.2 > 0.0 { self.lay_to } else { self.shape() };
        drop_tiles(rect, zones.len())
            .iter()
            .position(|&(x, y, w, h)| lx >= x - 4.0 && lx <= x + w + 4.0 && ly >= y - 4.0 && ly <= y + h + 4.0)
            .map(|i| zones[i])
    }

    /// Which target the pointer is over now.
    fn drag_hot(&mut self) {
        let Some(at) = shelf::dragging().map(|d| d.1) else { return };
        let zones = self.drag.as_ref().map(|d| d.zones.clone()).unwrap_or_default();
        let hot = self.drop_zone_at(at, &zones).and_then(|z| zones.iter().position(|&q| q == z));
        if let Some(d) = &mut self.drag {
            d.hot = hot;
        }
    }

    /// Each frame of a drag: the lit target eases in, the others out, and the card follows; a
    /// drag gone for good folds the island back.
    fn step_drag(&mut self, dt: f32) {
        let Some(d) = &mut self.drag else { return };
        if self.open || d.left_at.is_some_and(|t| t.elapsed() > Duration::from_millis(250)) {
            self.drag = None;
            if matches!(self.act, Some((Act::Drop { .. }, _))) {
                self.act = None;
            }
            self.dirty = true;
            return;
        }
        // nothing under the pointer: the shelf, where a drop goes then, glows a little
        let k = 1.0 - (-dt * 14.0).exp();
        for (i, g) in d.glow.iter_mut().enumerate() {
            let to = match d.hot {
                Some(h) if h == i => 1.0,
                None if i == 0 => 0.35,
                _ => 0.0,
            };
            *g += (to - *g) * k;
        }
        let first = d.files.first().and_then(|f| std::path::Path::new(f).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let act = Act::Drop {
            n: d.files.len(),
            first,
            zones: d.zones.iter().copied().zip(d.glow.iter().copied()).collect(),
            t: d.since.elapsed().as_secs_f32(),
        };
        self.act = Some((act, Instant::now() + Duration::from_secs(120)));
        self.dirty = true;
    }

    /// Open the converter sheet on these files, on the shelf tab; files already waiting join them
    /// (Explorer sends each of several chosen files on its own).
    fn open_converter(&mut self, files: Vec<String>) {
        // one kind at a time: the images if there are any, else the video / music
        let files: Vec<String> = if files.iter().any(|f| convert::is_image(f)) {
            files.into_iter().filter(|f| convert::is_image(f)).collect()
        } else if files.iter().any(|f| convert::is_media(f)) {
            files.into_iter().filter(|f| convert::is_media(f)).collect()
        } else {
            files.into_iter().filter(|f| convert::is_pdf(f)).collect()
        };
        if files.is_empty() {
            return;
        }
        self.user_hidden = false;
        self.open = true;
        self.act = None;
        self.tab = panel::T_SHELF;
        self.dirty = true;
        match &mut self.conv {
            Some((ConvSrc::Files(have), _)) => {
                for f in files {
                    if !have.contains(&f) {
                        have.push(f);
                    }
                }
            }
            _ => self.conv = Some((ConvSrc::Files(files), convert::Opts::load())),
        }
    }

    /// The daily alarm, the break reminder and the update notice.
    fn step_reminders(&mut self, info: &SysInfo) {
        // a to-do's own reminder: a short message, once (not the alarm)
        let now = remind::unix_now();
        if let Some(t) = self.todos.iter_mut().find(|t| t.at != 0 && t.at <= now) {
            t.at = 0;
            let text = t.text.clone();
            remind::save_todos(&self.todos);
            if !self.todos.iter().any(|t| t.text == text && t.done) {
                self.show(Act::Info { icon: '\u{EA8F}', label: text, state: tr("Reminder", "Nhắc việc").into(), on: true });
            }
        }
        let (y, m, d, _) = info.ymd;
        let hm = |r: std::ops::Range<usize>| info.clock.get(r).and_then(|s| s.parse::<u32>().ok());
        let now_min = hm(0..2).zip(hm(3..5)).map(|(h, m)| h * 60 + m);
        if let Some(slot) = remind::next_alarm(&mut self.alarms[..self.alarm_count], (y, m, d), now_min, Instant::now(), self.ringing) {
            self.ringing_slot = slot;
            self.open = false;
            self.show(Act::Alarm { label: remind::alarm_label(slot).into(), time: remind::hhmm(self.alarms[slot].at) });
            if !self.alarms[slot].on { reg::set_bool(&remind::key("AlarmOn",slot),false); }
            remind::ring(true, self.alarms[slot].tone);
            self.ringing = true;
        }
        if self.ringing && !matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.stop_alarm();
        } else if self.ringing {
            remind::ring_tick(self.alarms[self.ringing_slot].tone);
        }
        let today=(y,m,d);
        if y>0 && self.calendar_checked!=Some(today) && self.act.is_none() && !self.ringing
            && self.greeting.is_none() && !self.open && self.shown && !self.fs_line && self.start.elapsed()>Duration::from_secs(6) {
            let mut done=true;
            for (date,key,when) in [(today,"CalendarShown",tr("Today","Hôm nay")),
                (calendar::tomorrow(today),"CalendarAhead",tr("Tomorrow","Ngày mai"))] {
                let title=calendar::title(date);
                let stamp=format!("{}:{title}",calendar::key(date));
                if !title.is_empty() && reg::get_string(key).as_deref()!=Some(stamp.as_str()) {
                    self.show(Act::Info { icon:widgets::IC_CAL, label:title, state:when.into(), on:true });
                    reg::set_string(key,&stamp);
                    done=false;
                    break;
                }
            }
            if done { self.calendar_checked=Some(today); }
        }
        if self.break_every > 0 {
            if sys::idle_secs() > 300 {
                // away from the computer counts as a break
                self.break_since = Instant::now();
            } else if self.break_since.elapsed() >= Duration::from_secs(self.break_every as u64 * 60) {
                self.break_since = Instant::now();
                if self.act.is_none() && !self.open {
                    self.show(Act::Info { icon: remind::IC_EYE, label: remind::break_label().into(), state: remind::break_state().into(), on: true });
                }
            }
        }
        // water and standing up: like the break reminder (time away from the computer counts),
        // shown only when nothing else is (a later tick shows a missed one)
        for k in [remind::WATER, remind::STAND] {
            let (every, since) = self.nudges[k];
            if every == 0 {
                continue;
            }
            if sys::idle_secs() > 300 {
                self.nudges[k].1 = Instant::now();
            } else if since.elapsed() >= Duration::from_secs(every as u64 * 60) && self.act.is_none() && !self.open {
                self.nudges[k].1 = Instant::now();
                let (label, state) = remind::nudge_text(k);
                self.show(Act::Info { icon: if k == remind::WATER { remind::IC_WATER } else { remind::IC_STAND }, label: label.into(), state: state.into(), on: true });
            }
        }
        if let Some(v) = update::take_announcement() {
            let state = format!("v{v} · {}", tr("click to update", "bấm để cập nhật"));
            self.show(Act::Info { icon: remind::IC_UPDATE, label: remind::update_label().into(), state, on: true });
            self.update_nudge = true;
            // long enough to read it and reach for it
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(9);
            }
        }
        // first run: the tour, a card at a time while the island is quiet (opening it pauses the tour)
        if let Some(i) = self.tour.filter(|_| self.greeting.is_none() && self.start.elapsed() > Duration::from_secs(4) && self.act.is_none() && !self.open) {
            let (icon, (en, vi), (en2, vi2)) = tips::TOUR[i];
            self.show(Act::Info { icon, label: tr(en, vi).into(), state: tr(en2, vi2).into(), on: true });
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(6);
            }
            self.tour = (i + 1 < tips::TOUR.len()).then_some(i + 1);
        }
        // just updated: say so once the island has settled
        if self.updated_from.is_some() && self.greeting.is_none() && self.start.elapsed() > Duration::from_secs(3) && self.act.is_none() && !self.open {
            let from = self.updated_from.take().unwrap_or_default();
            let state = format!("v{} · {}", env!("CARGO_PKG_VERSION"), tr("see what's new", "xem có gì mới"));
            self.show(Act::Info { icon: remind::IC_UPDATE, label: tr("mig updated", "Đã cập nhật mig").into(), state, on: true });
            self.updated_nudge = Some(from);
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(9);
            }
        }
        self.step_auto_update();
        // files on the shelf not opened yet, or kept long unused: at most once a day each
        if Instant::now() >= self.shelf_after && self.act.is_none() && !self.open && sys::idle_secs() < 60 {
            self.shelf_after = Instant::now() + Duration::from_secs(if std::env::var_os("ISLAND_SHELF_NUDGE").is_some() { 3600 } else { 600 });
            if let Some((label, state, filter)) = shelf::nudge() {
                self.show(Act::Info { icon: '\u{E8B7}', label, state: state.into(), on: true });
                self.shelf_nudge = Some(filter);
                // long enough to read it and reach for it
                let until = Instant::now() + Duration::from_secs(9);
                if let Some((_, u)) = self.act.as_mut() {
                    *u = until;
                }
                self.happy_from = until;
                self.happy_until = until + Duration::from_millis(1500);
            }
        }
        // now and then, a feature that is still off: only when the island is quiet and you're here
        if Instant::now() >= self.tip_after && self.act.is_none() && !self.open && sys::idle_secs() < 60 {
            self.tip_after = Instant::now() + Duration::from_secs(600);
            let on = [
                self.break_every > 0,
                self.w_pins.iter().any(|&p| p != widgets::OFF),
                self.alarms.iter().any(|a| a.on),
                reg::autostart(),
                guard::enabled(),
                camera_bg::mode() != 0,
                reg::get_bool("RemoteOn", false),
                reg::get_bool("ShutdownUsed", false),
            ];
            let now = ai::unix_now();
            if let Some(i) = tips::next(&on, now) {
                tips::shown(i, now);
                self.show(Act::Info { icon: tips::TIPS[i].0, label: tips::title(i).into(), state: tips::call(i).into(), on: true });
                self.tip_page = Some(tips::TIPS[i].3);
                // long enough to read it and reach for it
                let until = Instant::now() + Duration::from_secs(7);
                if let Some((_, u)) = self.act.as_mut() {
                    *u = until;
                }
                self.happy_from = until;
                self.happy_until = until + Duration::from_millis(1500);
            }
        }
    }

    fn stop_alarm(&mut self) {
        remind::ring(false, 0);
        self.ringing = false;
        if matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.act = None;
        }
        self.dirty = true;
    }

    fn field(&mut self) -> &mut String {
        if self.reply.is_some() {
            return &mut self.reply.as_mut().unwrap().1;
        }
        if self.set_find && self.sw_typing {
            &mut self.set_query
        } else if self.w_edit.is_some_and(|k| k >= panel::N_VOL || k == panel::home::GREETING || k == panel::home::QR_EDIT || k == calendar::EDIT) || (self.w_edit.is_some() && (self.tab == panel::T_WIDGET || self.sw_typing)) {
            &mut self.w_text
        } else if self.label_edit {
            &mut self.alarm_text
        } else if self.tab==panel::T_ASK && self.desk.page==2 {
            self.desk.offset=0;
            &mut self.desk.filter
        } else if self.tab == panel::T_CLIP {
            self.clip_scroll = 0;
            &mut self.clip_query
        } else if self.tab == panel::T_TODO {
            &mut self.todo_text
        } else {
            &mut self.ask_text
        }
    }

    /// Typing goes into the translator now.
    fn tr_typing(&self) -> bool {
        (self.tab == panel::T_TRANSLATE || (self.tab==panel::T_ASK && self.desk.page==1)) && self.reply.is_none() && !(self.set_find && self.sw_typing) && self.w_edit.is_none() && !self.label_edit
    }

    /// The translator's text changed: translate it once typing pauses (nothing left: nothing shown).
    fn tr_changed(&mut self, now: bool) {
        self.tr_rx = None;
        if self.tr_box.text.trim().is_empty() {
            self.tr_out.clear();
            self.tr_from.clear();
            self.tr_due = None;
        } else {
            let wait = if now { 0 } else { 300 };
            self.tr_due = Some(Instant::now() + Duration::from_millis(wait));
            // wake the frame loop when the pause is over (it may be resting)
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait + 20));
                events::emit(Event::Redraw);
            });
        }
        self.dirty = true;
    }

    /// Translate the translator's text now, on a thread of its own.
    fn tr_start(&mut self) {
        self.tr_due = None;
        let (text, sl, tl) = (self.tr_box.text.clone(), panel::TR_LANGS[self.tr_sl].0, panel::TR_LANGS[self.tr_tl].0);
        let (tx, rx) = std::sync::mpsc::channel();
        self.tr_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(ask::translate_between(&text, sl, tl));
            events::emit(Event::Redraw);
        });
    }

    fn todo_submit(&mut self) {
        let t = self.todo_text.trim().to_string();
        if !t.is_empty() && self.todos.len() < remind::MAX_TODOS {
            self.todos.push(remind::Todo { text: t, done: false, pin: false, at: 0 });
            remind::save_todos(&self.todos);
        }
        self.todo_text.clear();
    }

    fn show(&mut self, act: Act) {
        // a ringing alarm stays until it is dismissed
        if matches!(self.act, Some((Act::Alarm { .. }, _))) && !matches!(act, Act::Alarm { .. }) {
            return;
        }
        // ... and a question from the phone waits for its answer (a volume change can't hide it)
        if matches!(self.act, Some((Act::Offer { .. }, _))) && !matches!(act, Act::Alarm { .. } | Act::Offer { .. }) {
            return;
        }
        // ... and so does a reply being typed to a phone notification (only an alarm goes first)
        if self.reply.is_some() && !matches!(act, Act::Alarm { .. }) {
            return;
        }
        let until = Instant::now() + act.duration();
        self.progress_from = match (&self.act,&act){
            (Some((Act::Progress{name:old,pct:Some(p),..},_)),Act::Progress{name,pct:Some(q),..})
                if name==old && p<q && !sys::reduce_motion()=>Some((*p,Instant::now())),
            _=>None
        };
        self.act = Some((act, until));
        self.tip_page = None;
        self.shelf_nudge = None;
        self.update_nudge = false;
        self.updated_nudge = None;
        self.shutdown_ask = false;
        // the idle eyes smile for a moment once the activity is done (a wink when it went well)
        let kind = if matches!(self.act, Some((Act::Info { on: true, .. }, _))) { Mood::Wink } else { Mood::Happy };
        self.happy_kind = kind;
        self.happy_from = until;
        self.happy_until = until + Duration::from_millis(1500);
        if self.taskbar {
            taskbar::refresh(self.mon_rect); // pinned apps come and go
        }
    }

    fn refresh_shelf_selection(&mut self) {
        let list = shelf::items();
        let at = shelf::now();
        if !list.iter().any(|it| shelf::passes(it, self.shelf_filter, at)) {
            self.shelf_filter = shelf::FILTER_ALL;
            self.shelf_selection = None;
        }
        if let Some(sel) = &mut self.shelf_selection {
            let before = sel.ids.len();
            let available: std::collections::BTreeSet<_> = list.iter()
                .filter(|it| !it.copying && shelf::passes(it,self.shelf_filter,at)).map(|i| i.id).collect();
            sel.ids.retain(|id| available.contains(id));
            if before != sel.ids.len() { sel.confirm = false; }
        }
    }

    fn on_event(&mut self, e: Event) {
        self.dirty = true;
        match e {
            // the open panel has its own volume slider
            Event::Volume { .. } if self.open => {}
            Event::Volume { level, muted } => self.show(Act::Volume { level, muted }),
            Event::MicChanged(muted) => {
                let state = match muted {
                    Some(true) => tr("Muted", "Đã tắt"),
                    Some(false) => tr("On", "Đã bật"),
                    None => tr("Unavailable", "Không khả dụng"),
                };
                self.show(Act::Info {
                    icon: if muted == Some(false) { '\u{E720}' } else { '\u{EC54}' },
                    label: tr("Microphone", "Mic").into(),
                    state: state.into(),
                    on: muted == Some(false),
                });
            }
            Event::AudioDevice(name) => {
                // a Bluetooth headset: its battery, once Windows has read it
                let out = name.clone();
                std::thread::spawn(move || {
                    for wait in [3, 5] {
                        std::thread::sleep(Duration::from_secs(wait));
                        if let Some((name, percent)) = bt::level_for(&out) {
                            events::emit(Event::BtLevel { name, percent });
                            return;
                        }
                    }
                });
                self.show(Act::Device { usb: false, name, state: tr("Audio output", "Đầu ra âm thanh").into(), on: true })
            }
            Event::ResetConfirmed => {
                let msg = if reg::reset_defaults().is_err() {
                    tr("Could not save the backup or reset settings.", "Không thể sao lưu hoặc đặt lại cài đặt.")
                } else if guard::restart(Some(0)) {
                    self.quit();
                    return;
                } else {
                    reg::resume_writes();
                    tr("Settings reset. Please reopen mig.", "Đã đặt lại cài đặt. Hãy mở lại mig.")
                };
                std::thread::spawn(move || unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::*;
                    let _ = MessageBoxW(None, &windows::core::HSTRING::from(msg), windows::core::w!("mig"), MB_OK | MB_ICONWARNING);
                });
            }
            Event::SettingsFile(save, r) => {
                let ok = r.is_ok();
                let state = match (&r, save) {
                    (Ok(_), true) => tr("Saved to a file", "Đã lưu ra file").to_string(),
                    (Ok(n), false) => format!("{n} {}", tr("read, starting over", "mục, đang mở lại")),
                    (Err(_), _) => tr("Could not use the file", "Không dùng được file").to_string(),
                };
                self.open = false;
                self.show(Act::Info { icon: '\u{E713}', label: tr("Settings", "Cài đặt").into(), state, on: ok });
                // every part reads its settings at start: start over with the imported ones
                if ok && !save && guard::restart(self.sw_hwnd.is_some().then_some(self.settings_page)) {
                    self.quit();
                }
            }
            Event::AlarmStop => self.stop_alarm(),
            Event::BtLevel { name, percent } => {
                let state = format!("{} {percent}%", tr("Battery", "Pin"));
                self.show(Act::Device { usb: false, name, state, on: percent >= bt::LOW })
            }
            Event::Power { charging, percent } => self.show(Act::Power { charging, percent }),
            Event::LocalAction(label,ok)=>{
                let state=if ok{tr("Done","Hoàn tất")}else{tr("Failed","Thất bại")};
                if self.open && self.tab==panel::T_ASK && self.desk.page==1{self.desk.message=state;self.dirty=true;}
                else if self.open && self.tab==panel::T_ASK && self.desk.page==0{self.ask_answer=format!("{label} · {state}");self.dirty=true;}
                else{self.show(Act::Info{icon:if ok{'✓'}else{'!'},label:label.into(),state:state.into(),on:ok});}
            }
            Event::Sharing=>{
                if extras::hide_notifications(){self.hide_sensitive();}
            }
            Event::RecentResult(ok)=>{
                self.desk.message=if ok{tr("Restored to Shelf","Đã khôi phục vào Kệ")}else{tr("Restore failed","Khôi phục thất bại")};
                self.dirty=true;
            }
            Event::Progress { kind, name, pct, detail, done, path } => {
                self.dirty=true;
                if done && kind==progress::DOWNLOAD {
                    if let Some(p)=path.as_deref(){recent::file(p,2)}
                    if self.open && self.tab==panel::T_ASK && self.desk.page==0 && self.ask_text.is_empty(){
                        self.ask_answer=format!("{} · {name}",tr("Saved in Downloads","Đã lưu trong Downloads"));
                    }
                }
                // a running download doesn't push a notification (or anything else) off the island
                let busy = matches!(&self.act, Some((a, until)) if !matches!(a, Act::Progress { .. }) && *until > Instant::now());
                if self.open || (busy && !done) {
                    return;
                }
                self.show(Act::Progress { kind, name, pct, detail, done, path });
            }
            Event::Notification { app, title, body, icon, aumid } => {
                if extras::hide_notifications() { return; }
                if !self.notif_on.load(Ordering::Relaxed) || self.notif_muted.iter().any(|a| *a == app) {
                    return;
                }
                // more from the same sender while it still shows: one card that counts them
                let count = match &self.act {
                    Some((Act::Notif { app: a, title: t, count, .. }, until)) if *a == app && (*t == title || self.notif_private) && *until > Instant::now() => count + 1,
                    _ => 1,
                };
                let (title, body) = if self.notif_private {
                    (app.clone(), tr("New notification", "Thông báo mới").to_string())
                } else {
                    (title, body)
                };
                studio::HISTORY.with_borrow_mut(|q| {
                    q.push_front((format!("{app} · {title}"),body.chars().take(512).collect()));
                    q.truncate(30);
                });
                self.show(Act::Notif { app, title, body, icon, aumid, count });
            }
            Event::Phone(on) => {
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E8EA}',
                        label: tr("Phone remote", "Remote điện thoại").into(),
                        state: if on { tr("Connected", "Đã kết nối") } else { tr("Disconnected", "Đã ngắt") }.into(),
                        on,
                    });
                }
            }
            Event::ShelfChanged => {
                self.refresh_shelf_selection();
            }
            Event::Received(name) => {
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E896}', // download
                        label: tr("Received from phone", "Đã nhận từ điện thoại").into(),
                        state: name,
                        on: true,
                    });
                }
            }
            Event::Offer { id, name, count, size } => {
                // an older question still up can't be answered any more
                if let Some((Act::Offer { id: old, .. }, _)) = &self.act {
                    remote::answer(*old, false);
                    self.act = None;
                }
                self.open = false;
                self.show(Act::Offer { id, name, count, size });
            }
            Event::OfferClosed(id) => {
                if matches!(self.act, Some((Act::Offer { id: i, .. }, _)) if i == id) {
                    self.act = None;
                }
            }
            Event::Converted { done, failed, format } => {
                for p in &done {
                    shelf::keep(p.clone());
                }
                let state = match (done.len(), failed) {
                    (n, 0) if n == 1 => std::path::Path::new(&done[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    (n, 0) => format!("{n} {}", tr("files", "tệp")),
                    (0, _) => tr("Could not convert it", "Không chuyển được").into(),
                    (n, f) => format!("{n} ✓ · {f} {}", tr("failed", "lỗi")),
                };
                self.show(Act::Info {
                    icon: '\u{E91B}', // photo
                    label: format!("{} → {format}", tr("Converted", "Đã đổi")),
                    state,
                    on: !done.is_empty(),
                });
            }
            Event::PhoneNotif { id, app, title, body, reply } => {
                if extras::hide_notifications() { return; }
                if !self.notif_on.load(Ordering::Relaxed) || self.notif_muted.iter().any(|a| *a == app) || self.reply.is_some() {
                    // not shown: the phone need not wait for an answer
                    if reply { remote::reply(id, String::new()); }
                    return;
                }
                let (title, body) = if self.notif_private { (app.clone(), tr("New notification", "Thông báo mới").to_string()) } else { (title, body) };
                // "phone:<id>": a click answers it from here; "phone": nothing to open on the PC
                let aumid = if reply { format!("phone:{id}") } else { "phone".into() };
                self.show(Act::Notif { app, title, body, icon: None, aumid, count: 1 });
                if reply {
                    if let Some((_, u)) = self.act.as_mut() {
                        *u = Instant::now() + Duration::from_secs(10);
                    }
                }
            }
            Event::PhoneText(text) => {
                let ok = clip::write_text(self.hwnd, &text);
                let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E8C8}', // copy
                        label: tr("Copied from phone", "Đã chép từ điện thoại").into(),
                        state: if ok { first } else { tr("Failed", "Lỗi").into() },
                        on: ok,
                    });
                }
            }
            Event::Screenshot(ok) => self.show(Act::Info {
                icon: '\u{E722}',
                label: tr("Screenshot", "Ảnh chụp màn hình").into(),
                state: if ok { tr("Saved + copied", "Đã lưu + copy") } else { tr("Failed", "Lỗi") }.into(),
                on: ok,
            }),
            Event::BtLow { name, percent } => self.show(Act::Info {
                icon: '\u{E851}', // battery almost empty
                label: name,
                state: format!("{} · {percent}%", tr("Low battery", "Pin yếu")),
                on: false,
            }),
            Event::Redraw => {
                if self.open {self.dirty=true;}
                // (the settings window too: an update check, say, came back)
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
            }
            Event::ColorPicked(col) => {
                let (label, state, ok) = match col {
                    Some([r, g, b]) => {
                        let hex = format!("#{r:02X}{g:02X}{b:02X}");
                        saved::add_color([r, g, b]);
                        let ok = clip::write_text(self.hwnd, &hex);
                        (hex, format!("rgb({r}, {g}, {b}) · {} · {}", snap::tailwind([r, g, b]), if ok { tr("copied", "đã copy") } else { tr("not copied", "chưa copy được") }), ok)
                    }
                    None => (tr("Color picker", "Lấy màu").into(), tr("Could not read the color", "Không đọc được màu").into(), false),
                };
                self.show(Act::Info { icon: '', label, state, on: ok });
            }
            Event::RegionPicked(purpose, area) => match (purpose, area) {
                (select::Purpose::Record, Some(a)) => self.rec_at = Some((Instant::now() + Duration::from_millis(120), Some(a))),
                // the area is in the monitor's pixels; the screen grab wants the desktop's
                (select::Purpose::Text | select::Purpose::Translate, Some((x, y, w, h))) => {
                    let (l, t) = (self.pick_mon.left + x, self.pick_mon.top + y);
                    let tr_ = purpose == select::Purpose::Translate;
                    if tr_ {
                        self.show(Act::Info { icon: IC_TRANSLATE, label: tr("Translate", "Dịch").into(), state: tr("Reading and translating…", "Đang đọc và dịch…").into(), on: true });
                    }
                    ocr::start(RECT { left: l, top: t, right: l + w, bottom: t + h }, tr_);
                }
                (select::Purpose::Qr, Some((x, y, w, h))) => {
                    let (l, t) = (self.pick_mon.left + x, self.pick_mon.top + y);
                    std::thread::spawn(move || {
                        // let the picker's overlay leave the screen first
                        std::thread::sleep(Duration::from_millis(150));
                        let found = controls::capture_area(l, t, w, h).and_then(|(w, h, px)| ocr::scan_qr(w, h, &px).map(|t| { let (pw, ph, pic) = thumb(w, h, &px, 112); (t, pw, ph, pic) }));
                        events::emit(Event::QrFound(found));
                    });
                }
                _ => {}
            },
            // offered only while the island is free: a screenshot's own card, the panel open... win
            Event::ImageText(text, pic) => {
                // still the newest copy (a later one makes it stale)
                let newest = self.clips.iter().find(|c| !c.pinned).and_then(|c| c.image.as_ref()).is_some_and(|i| i.thumb == *pic.2) || std::env::var_os("ISLAND_IMGTEXT").is_some();
                if newest && self.act.is_none() && !self.open {
                    self.show(Act::Qr { text, link: false, pic: Some(pic), ocr: true });
                }
            }
            Event::Sharpened(done) => {
                let ok = done.is_some_and(|(w, h, px)| clip::write_image(self.hwnd, w, h, &px));
                let state = if ok { tr("Copied, ready to paste", "Đã copy, dán để dùng") } else { tr("Could not sharpen", "Không làm nét được") };
                self.show(Act::Info { icon: '\u{E91B}', label: tr("Sharpen", "Làm nét").into(), state: state.into(), on: ok });
            }
            Event::PhoneWatching => self.show(Act::Info { icon: '\u{E8EA}', label: tr("Phone", "Điện thoại").into(), state: tr("Watching your screen", "Đang xem màn hình").into(), on: true }),
            Event::QrFound(found) => match found {
                Some((text, pw, ph, pic)) => {
                    let t = text.trim();
                    let link = t.starts_with("https://") || t.starts_with("http://");
                    saved::add(&text);
                    self.show(Act::Qr { text: text.clone(), link, pic: Some((pw, ph, Arc::new(pic))), ocr: false });
                }
                None => self.show(Act::Info { icon: '\u{ED14}', label: tr("QR code", "Mã QR").into(), state: tr("No QR code found there", "Không thấy mã QR ở đó").into(), on: false }),
            },
            Event::TextFound(text) => {
                let state = match &text {
                    Some(t) if !t.is_empty() && clip::write_text(self.hwnd, t) => {
                        let first = t.lines().next().unwrap_or_default();
                        let more = t.lines().count() - 1;
                        if more > 0 { format!("{first} (+{more} {})", tr("lines", "dòng")) } else { first.to_string() }
                    }
                    Some(t) if t.is_empty() => tr("No text found", "Không thấy chữ nào").into(),
                    _ => tr("Could not read the text", "Không đọc được chữ").into(),
                };
                self.show(Act::Info {
                    icon: '\u{E8C8}',
                    label: tr("Copy text", "Copy chữ").into(),
                    on: text.as_ref().is_some_and(|t| !t.is_empty()),
                    state,
                });
            }
            Event::Translated(r) => {
                // the panel opens on the translator with the text read and its translation (which
                // also goes on the clipboard, ready to paste)
                let (label, state, on) = match r {
                    Ok((src, t, from, to)) => {
                        clip::write_text(self.hwnd, &t);
                        self.tr_box.set(src.chars().take(ask::TRANSLATE_CHARS).collect());
                        self.tr_out = t;
                        self.tr_from = from;
                        self.tr_sl = 0;
                        if let Some(i) = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == to) {
                            self.tr_tl = i + 1;
                        }
                        (self.tr_due, self.tr_rx) = (None, None);
                        self.user_hidden = false;
                        self.open = true;
                        self.tab = panel::T_TRANSLATE;
                        self.act = None;
                        self.dirty = true;
                        return;
                    }
                    Err(why) => (tr("Translate", "Dịch").into(), match why {
                        "empty" => tr("No text found", "Không thấy chữ nào"),
                        "net" => tr("Could not translate (offline?)", "Không dịch được (mất mạng?)"),
                        _ => tr("Could not read the text", "Không đọc được chữ"),
                    }.into(), false),
                };
                self.show(Act::Info { icon: IC_TRANSLATE, label, state, on });
            }
            Event::UpdateReady { path, locked, auto, version } => {
                let allowed = if auto { self.auto_update_window() } else {
                    record::since().is_none() && voice::since().is_none() && self.rec_at.is_none() && !select::active()
                };
                if update::finish(path, locked, auto, version, allowed) {
                    self.quit();
                } else if !allowed && !auto {
                    self.show(Act::Info { icon: remind::IC_UPDATE, label: remind::update_label().into(),
                        state: tr("Stop recording first", "Dừng ghi trước khi cập nhật").into(), on: false });
                }
            }
            Event::Updating(p) => {
                if let Some(sw) = self.sw.as_mut() { sw.dirty = true; }
                let label = tr("Updating mig", "Đang cập nhật mig");
                match p {
                    Some(p) => self.show(Act::Info { icon: remind::IC_UPDATE, label: label.into(), state: format!("{p}%"), on: true }),
                    None => self.show(Act::Info {
                        icon: remind::IC_UPDATE,
                        label: label.into(),
                        state: update::problem().unwrap_or(tr("Update failed", "Cập nhật thất bại")).into(),
                        on: false,
                    }),
                }
            }
            Event::VoiceSaved(saved) => {
                if matches!(self.act, Some((Act::Voice { .. }, _))) {
                    self.act = None;
                }
                let label = tr("Voice note", "Ghi âm").to_string();
                match saved {
                    // too short to be meant (a double click): nothing to keep
                    Some((path, secs)) if secs == 0 => {
                        let _ = std::fs::remove_file(&path);
                    }
                    Some((path, secs)) => {
                        // on the clipboard as a file: paste it into a chat to send it; and on the shelf
                        let copied = clip::write_item(self.hwnd, &clip::Item::files(std::slice::from_ref(&path)));
                        shelf::add(path);
                        let len = format!("{}:{:02}", secs / 60, secs % 60);
                        let state = if copied { format!("{len} · {}", tr("copied, paste to send", "đã copy, dán để gửi")) } else { len };
                        self.show(Act::Info { icon: '\u{E720}', label, state, on: true });
                    }
                    None => self.show(Act::Info { icon: '\u{E720}', label, state: tr("No microphone", "Không thấy mic").into(), on: false }),
                }
            }
            Event::Recorded(path) => {
                if self.act.as_ref().is_some_and(|a| matches!(a.0, Act::Rec { .. })) {
                    self.act = None;
                }
                let Some(path) = path else {
                    self.show(Act::Info { icon: IC_VIDEO, label: tr("Screen recording", "Quay màn hình").into(), state: tr("Failed", "Lỗi").into(), on: false });
                    return;
                };
                // the video waits in a tray card (and on the shelf, for later)
                shelf::add(path.clone());
                let p = std::path::Path::new(&path);
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let size = std::fs::metadata(p).map_or(0, |m| m.len());
                let info = format!("{} · {}", panel::size_text(size), tr("drag it out to send", "kéo ra để gửi"));
                self.open = false;
                self.show(Act::Clip { path: path.clone(), name, info, thumb: None });
                // a frame of it: Windows may need a moment to read the new file
                std::thread::spawn(move || {
                    for wait in [150u64, 600, 1500] {
                        std::thread::sleep(Duration::from_millis(wait));
                        if let Some(px) = peek::video_frame(&path, CLIP_PX.0, CLIP_PX.1) {
                            events::emit(Event::ClipThumb(path, px));
                            return;
                        }
                    }
                });
            }
            Event::PhoneMedia(k) => {
                // the media session the island shows, or the media key when there is none
                let has = self.info.lock().unwrap().media.is_some();
                let cmd = match k.as_str() {
                    "next" => MediaCmd::Next,
                    "prev" => MediaCmd::Prev,
                    "player" => MediaCmd::Switch,
                    _ => MediaCmd::Toggle,
                };
                if k == "player" {
                    let _ = self.cmd.send(cmd); // nothing to switch to without a player
                } else if !has || self.cmd.send(cmd).is_err() {
                    input::key(match k.as_str() {
                        "next" => 0xB0,
                        "prev" => 0xB1,
                        _ => 0xB3,
                    });
                }
            }
            Event::PingHigh(ms) => {
                let state = if ms == 0 { tr("No answer", "Không phản hồi").to_string() } else { format!("{ms} ms") };
                self.show(Act::Info { icon: widgets::IC_PING, label: tr("High ping", "Ping cao").into(), state, on: false });
            }
            Event::ClipThumb(path, px) => {
                if let Some((Act::Clip { path: p, thumb, .. }, _)) = &mut self.act {
                    if *p == path {
                        *thumb = Some(Arc::new(px));
                        self.dirty = true;
                    }
                }
            }
        }
    }

    /// Caps Lock and keyboard-language changes (cheap enough to poll every tick).
    fn poll_keys(&mut self) {
        let caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
        if self.caps.is_some_and(|c| c != caps) {
            self.show(Act::Key {
                badge: if caps { "A".into() } else { "a".into() },
                label: "Caps Lock".into(),
                state: if caps { tr("On", "Bật") } else { tr("Off", "Tắt") }.into(),
                on: caps,
            });
        }
        self.caps = Some(caps);

        let lang = unsafe {
            let fg = GetForegroundWindow();
            let tid = GetWindowThreadProcessId(fg, None);
            (GetKeyboardLayout(tid).0 as usize & 0xffff) as u16
        };
        if lang != 0 && self.lang != Some(lang) {
            if self.lang.is_some() {
                let (badge, label) = lang_name(lang);
                self.show(Act::Key { badge, label, state: tr("Keyboard", "Bàn phím").into(), on: true });
            }
            self.lang = Some(lang);
        }
    }

    fn on_mingkey(&mut self, vietnamese: bool) {
        self.show(Act::Key {
            badge: if vietnamese { "V".into() } else { "E".into() },
            label: "MingKey".into(),
            state: if vietnamese { "Tiếng Việt".into() } else { "English".into() },
            on: vietnamese,
        });
    }

    fn on_device_change(&mut self, wp: WPARAM, lp: LPARAM) {
        let arrived = wp.0 == DBT_DEVICEARRIVAL;
        if !(arrived || wp.0 == DBT_DEVICEREMOVECOMPLETE) || lp.0 == 0 {
            return;
        }
        let v = unsafe { &*(lp.0 as *const DevBroadcastVolume) };
        if v.devicetype != DBT_DEVTYP_VOLUME {
            return;
        }
        let Some(bit) = (0..26).find(|b| v.unitmask & (1 << b) != 0) else { return };
        let letter = (b'A' + bit as u8) as char;
        let mut name = format!("{} {letter}:", tr("Drive", "Ổ"));
        if arrived {
            let mut label = [0u16; 64];
            let root = HSTRING::from(format!("{letter}:\\"));
            if unsafe { GetVolumeInformationW(&root, Some(&mut label), None, None, None, None) }.is_ok() {
                let l = String::from_utf16_lossy(&label);
                let l = l.trim_end_matches('\0');
                if !l.is_empty() {
                    name = format!("{l} ({letter}:)");
                }
            }
        }
        self.show(Act::Device {
            usb: true,
            name,
            state: if arrived { tr("Plugged in", "Đã cắm") } else { tr("Removed", "Đã rút") }.into(),
            on: arrived,
        });
    }

    /// Taskbar mode: bottom edge of the collapsed pill (centered in the taskbar).
    fn pill_bottom(&self) -> f32 {
        (WIN_H - self.tb_h / 2.0 + PILL_H / 2.0).min(WIN_H - 2.0)
    }

    /// Taskbar mode: how far a floating card is raised above the pill's place.
    fn float_lift(&self) -> f32 {
        // blended into the taskbar the panel grows straight out of it; otherwise it floats
        let gap = if self.tb_color.is_some() && !self.tb_card() { 0.0 } else { FLOAT_GAP };
        self.pill_bottom() - (WIN_H - self.tb_h - gap)
    }

    /// 0 = collapsed pill in the taskbar, 1 = card floating above it.
    fn floating(&self) -> f32 {
        if self.taskbar { (self.lift.pos / self.float_lift()).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Registry value holding the sideways position of the current mode.
    /// The preset sideways positions (left, center, right of the monitor), logical px.
    fn align_offsets(&self) -> [f32; 3] {
        let q = (self.mon_rect.right - self.mon_rect.left) as f32 / self.canvas.scale / 4.0;
        [-q, 0.0, q]
    }

    /// Which preset the island sits at, if any (it may have been dragged elsewhere).
    fn align_index(&self) -> Option<usize> {
        self.align_offsets().iter().position(|o| (o - self.offset_x).abs() < 2.0)
    }

    /// Move to a preset position, gliding there on the nudge spring.
    fn align_to(&mut self, i: usize) {
        let Some(&to) = self.align_offsets().get(i) else { return };
        let from = self.offset_x;
        self.offset_x = to;
        self.save_offset();
        self.place();
        // place() may clamp: glide by the distance actually moved
        let moved = self.offset_x - from;
        self.nudge.snap(self.nudge.pos - moved);
        self.nudge_px = i32::MIN;
    }

    fn offset_key(&self) -> &'static str {
        if self.taskbar { "TaskbarX" } else { "IslandX" }
    }

    fn save_offset(&self) {
        if self.profiles.original.is_some(){return}
        reg::set_dword(reg::SETTINGS, self.offset_key(), self.offset_x.round() as i32 as u32);
    }

    /// Saved sideways position for the current mode; NaN = not set yet (place() picks a default).
    fn load_offset(&self) -> f32 {
        reg::get_dword(reg::SETTINGS, self.offset_key()).map(|v| v as i32 as f32).unwrap_or(f32::NAN)
    }

    /// Switch between the island at the top edge and the island inside the taskbar.
    /// Starts the switch animation: the island shrinks to a dot and slides out through its
    /// edge; `finish_switch` then moves it to the other edge, where it slides back in.
    fn switch_dock(&mut self, change: DockSwitch) {
        if change.taskbar() == self.taskbar || self.switch.is_some() {
            return;
        }
        self.switch = Some(change);
        self.open = false;
        self.act = None;
    }

    fn finish_switch(&mut self, change: DockSwitch) {
        let on = change.taskbar();
        self.save_offset();
        self.taskbar = on;
        reg::set_bool("Taskbar", on);
        self.offset_x = self.load_offset();
        self.lift.snap(0.0);
        self.place();
        self.switch = None;
        self.tb_sampled = Instant::now() - Duration::from_secs(10);
        // start just outside the new edge and spring back in
        self.drop.snap(self.hide_dist());
        if matches!(change, DockSwitch::PullUp) && !sys::reduce_motion() {
            self.greeting = Some(greeting::Greeting::pull_up());
        }
    }

    /// Taskbars win the z-order when clicked; put the island back on top of it.
    fn raise_over_taskbar(&self) {
        if self.taskbar && self.shown {
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                // the settings panel stays over the island
                if let Some(h) = self.sw_hwnd {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    /// Put the window on the chosen monitor (primary by default), at that monitor's DPI:
    /// along the top edge, or over the taskbar at the bottom in taskbar mode.
    fn place(&mut self) {
        unsafe {
            let mon = monitors::pick();
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let dpi = dx as f32 / 96.0;
            // the size setting scales everything; in the taskbar the pill must still fit inside it
            let tb_log = (mi.rcMonitor.bottom - mi.rcWork.bottom) as f32 / dpi;
            let tb_log = if tb_log >= 24.0 { tb_log } else { 48.0 };
            let ui = if self.taskbar { self.ui_scale.min(((tb_log - 6.0) / PILL_H).max(1.0)) } else { self.ui_scale };
            let scale = dpi * ui;
            if (scale - self.canvas.scale).abs() > 0.001 {
                let dc=self.dib_dc;
                let Some((bmp,bits))=self.canvas.resize_with(WIN_W,WIN_H,scale,|c|make_dib(dc,c)) else{return};
                self.rows = (0, usize::MAX);
                SelectObject(dc,bmp.into());
                let _=DeleteObject(self.dib_bmp.into());
                (self.dib_bmp,self.dib_bits)=(bmp,bits);
                self.fresh.set(true);
            }
            let (pw, ph) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
            let r = mi.rcMonitor;
            let mon_w = (r.right - r.left) as f32 / scale;
            // taskbar height = what the work area leaves at the bottom (48 when it auto-hides)
            let tb = (r.bottom - mi.rcWork.bottom) as f32 / scale;
            self.tb_h = if tb >= 24.0 { tb } else { 48.0 };
            if self.offset_x.is_nan() {
                // first time in taskbar mode: the empty stretch left of the centered icons
                self.offset_x = if self.taskbar { -mon_w / 4.0 } else { 0.0 };
            }
            // keep the open square on the monitor wherever the island was dragged
            let max_off = ((mon_w - MUSIC_WIDE.0) / 2.0 - 8.0).max(0.0);
            self.offset_x = self.offset_x.clamp(-max_off, max_off);
            let x = r.left + (r.right - r.left - pw) / 2 + (self.offset_x * scale).round() as i32;
            let y = if self.taskbar { r.bottom - ph } else { r.top };
            self.home = (x, y);
            self.mon_rect = r;
            if self.taskbar {
                taskbar::refresh(r);
            }
            // Only push() may move or size the HWND. Publishing the entire canvas
            // here could leave a stale 600x432 capture target on an identical redraw.
            self.pushed.set(None);
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            self.last_key.clear(); // force a redraw
        }
    }

    /// Files dragged near the island land on the shelf, not only right on its shape: while the
    /// mouse button is held and has moved from somewhere outside, an invisible zone around the
    /// island takes the drop (see shelf::catch_zone). A press that begins in the zone (a click on
    /// a tab of the window under it) never raises it, so that window gets its click as always.
    fn step_drop_catch(&mut self) {
        let held = sys::primary_down();
        let cur = sys::cursor_pos();
        if !held {
            self.press_from = None;
            shelf::catch_zone(None);
            return;
        }
        let (from, raised) = *self.press_from.get_or_insert((cur.unwrap_or_default(), false));
        let isl = self.island_screen();
        let m = self.mon_rect;
        let pad = (DROP_CATCH_PAD * self.canvas.scale).round() as i32;
        let zone = shelf::catch_rect((isl.left, isl.top, isl.right, isl.bottom), pad, (m.left, m.top, m.right, m.bottom));
        let inside = |p: (i32, i32)| p.0 >= zone.0 && p.0 < zone.2 && p.1 >= zone.1 && p.1 < zone.3;
        let moved = cur.is_some_and(|c| (c.0 - from.0).abs() + (c.1 - from.1).abs() > 8);
        // once up it stays for the rest of the drag, also when the island opens for the drop
        let up = self.shown && !self.click_through && (raised || (!inside(from) && moved));
        self.press_from = Some((from, up));
        shelf::catch_zone(up.then_some(zone));
    }

    /// "Dynamic over full screen": while a full-screen app hides the island, something happening
    /// (a notification, the volume, an alarm…) brings it up just for as long as that shows; then
    /// it hides again. Run every frame, so an activity that just came is never dropped unseen.
    fn settle_fullscreen(&mut self) {
        let pops = self.fs_cover && fs_dynamic() && (self.ringing || self.act.as_ref().is_some_and(|(a, _)| pops_over_fullscreen(a)));
        if pops != self.fs_popup {
            self.fs_popup = pops;
            self.dirty = true;
        }
        self.fs_hidden = self.fs_cover && !self.fs_popup;
        if self.fs_popup {
            // just a glance: no panel opens over the game
            self.open = false;
        }
    }

    /// Hide while a full-screen app (game, video) is in front on the primary monitor.
    fn check_fullscreen(&mut self) {
        if self.fs_checked.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.fs_checked = Instant::now();
        let exe = foreground_exe().unwrap_or_default();
        let fullscreen = unsafe { foreground_is_fullscreen(self.hwnd) };
        self.capture_overlay = fullscreen && is_region_picker(&exe);
        // A picker covers the monitor. Do not re-raise mig over its overlay,
        // shrink the island or record the picker in the list of games.
        if self.capture_overlay { return; }
        self.raise_over_taskbar();
        if self.games_at.elapsed() > Duration::from_secs(60) {
            self.games = reg::game_exes();
            self.games_at = Instant::now();
        }
        self.fs_hidden = fullscreen;
        // full screen and not a browser / video player, or a known game even in a window (unless
        // "Show over windowed games" is on); a game left with the Win key stays the foreground
        // window though minimised: the desktop shows then
        let game_up = !fs_windowed() && !exe.is_empty() && is_known_game(&exe, &self.games) && unsafe { foreground_on_screen() };
        self.fs_game = (self.fs_hidden && !is_video_app(&exe)) || game_up;
        self.fs_hidden |= self.fs_game;
        if self.fs_hidden && !exe.is_empty() {
            // remembered for the tray's "Show over full-screen apps"
            if self.fs_seen.first() != Some(&exe) {
                self.fs_seen.retain(|e| *e != exe);
                self.fs_seen.insert(0, exe.clone());
                self.fs_seen.truncate(FS_SEEN_MAX);
                reg::set_string("FsSeenApps", &self.fs_seen.join("\n"));
            }
            // an app the user chose to keep the island over
            if self.fs_show.contains(&exe) {
                (self.fs_hidden, self.fs_game) = (false, false);
            }
        }
        // "Thin line": a full-screen video (not a game) or a browser filling the screen (with the
        // island at the top, where it would sit over the tabs) shrinks it to a line instead
        let browsing = !self.taskbar && is_browser(&exe) && unsafe { foreground_maximized(self.hwnd) && foreground_on_screen() };
        let line = fs_line_on()
            && !exe.is_empty()
            && ((self.fs_hidden && (!self.fs_game || fs_line_game())) || browsing)
            && !fs_line_off().contains(&exe)
            && std::env::var_os("ISLAND_NO_FS").is_none();
        if line {
            self.fs_hidden = false;
            // a browser is listed in Settings to turn the line off for, like a full-screen app
            if self.fs_seen.first() != Some(&exe) {
                self.fs_seen.retain(|e| *e != exe);
                self.fs_seen.insert(0, exe.clone());
                self.fs_seen.truncate(FS_SEEN_MAX);
                reg::set_string("FsSeenApps", &self.fs_seen.join("\n"));
            }
        }
        if line != self.fs_line {
            self.fs_line = line;
            self.dirty = true;
        }
        // debug: ISLAND_NO_FS=1 stays up over full-screen apps (for screenshots)
        if std::env::var_os("ISLAND_NO_FS").is_some() {
            (self.fs_hidden, self.fs_game) = (false, false);
        }
        // debug: ISLAND_LINE=1 acts as if a browser filled the screen
        if std::env::var_os("ISLAND_LINE").is_some() {
            self.fs_line = true;
        }
        self.fs_cover = self.fs_hidden;
        // while the island shows in captures the open panel would read itself: wait until it closes
        if self.taskbar && self.tb_sampled.elapsed() > Duration::from_secs(2) && !(self.capture && self.open) {
            self.tb_sampled = Instant::now();
            self.sample_taskbar_color();
        }
    }

    /// The timer: seconds left and whether this is a focus round.
    fn timer_left(&self) -> Option<(u64, bool)> {
        self.timer.map(|(end, _, focus)| (end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64, focus))
    }

    /// Shut the computer down in `minutes` (Windows' own `shutdown`, which warns before and can
    /// be called off); 0 calls off the one mig set. Any shutdown already waiting is replaced.
    fn shutdown_in(&mut self, minutes: u32) {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let run = |args: &[&str]| std::process::Command::new("shutdown.exe").args(args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        // one waiting shutdown at a time: drop the old one (fails quietly if there is none)
        let _ = run(&["/a"]);
        let (state, on) = if minutes == 0 {
            self.shutdown_at = None;
            (tr("Called off", "Đã huỷ").to_string(), false)
        } else if run(&["/s", "/t", &(minutes * 60).to_string(), "/c", "mig"]) {
            self.shutdown_at = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
            reg::set_bool("ShutdownUsed", true);
            (format!("{} {minutes} {}", tr("In", "Sau"), tr("min", "phút")), true)
        } else {
            self.shutdown_at = None;
            (tr("Windows refused", "Windows không cho phép").to_string(), false)
        };
        self.show(Act::Info { icon: '\u{E7E8}', label: tr("Shut down", "Tắt máy").into(), state, on });
        self.dirty = true;
    }

    /// The timer button: start a focus round of the chosen length, or stop the one running.
    fn toggle_timer(&mut self) {
        self.pomodoro=0;
        let len = Duration::from_secs(self.timer_len.0.max(1) as u64 * 60);
        self.timer = match self.timer {
            Some(_) => None,
            None => Some((Instant::now() + len, len, true)),
        };
    }

    /// Seconds until the shutdown mig set, while one waits.
    fn shutdown_left(&self) -> Option<u64> {
        self.shutdown_at.map(|t| t.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64)
    }

    /// A minute before the shutdown, the island asks (a click calls it off) until it happens.
    fn step_shutdown(&mut self) {
        let Some(left) = self.shutdown_left() else { return };
        if left == 0 {
            self.shutdown_at = None;
            return;
        }
        if left <= 60 && !self.shutdown_ask {
            self.show(Act::Info {
                icon: '\u{E7E8}',
                label: format!("{} {left}s", tr("Shutting down in", "Tắt máy sau")),
                state: tr("Click to cancel", "Bấm để huỷ").into(),
                on: false,
            });
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(left + 5);
            }
            self.shutdown_ask = matches!(self.act, Some((Act::Info { .. }, _)));
        } else if self.shutdown_ask {
            // keep the seconds counting down
            if let Some((Act::Info { label, .. }, _)) = self.act.as_mut() {
                let l = format!("{} {left}s", tr("Shutting down in", "Tắt máy sau"));
                if *label != l {
                    *label = l;
                    self.dirty = true;
                }
            }
        }
    }

    /// A focus round ends in the chosen break (or the timer just stops); the break ends the timer.
    fn step_timer(&mut self) {
        let Some((end, _, focus)) = self.timer else { return };
        if Instant::now() < end {
            return;
        }
        if self.pomodoro>0 {
            let next=pomodoro_step(self.pomodoro,focus);
            self.timer=next.map(|(round,focus,seconds)| {
                self.pomodoro=round;
                let len=Duration::from_secs(seconds);
                (Instant::now()+len,len,focus)
            });
            if next.is_none() { self.pomodoro=0; }
            let state=match next {
                Some((round,true,_)) => format!("{} {round}/4",tr("Focus","Tập trung")),
                Some(_) => tr("5 min break","Nghỉ 5 phút").into(),
                None => tr("4 rounds complete","Xong 4 vòng").into(),
            };
            self.show(Act::Info { icon: remind::IC_ALARM, label:"Pomodoro".into(), state, on:true });
            return;
        }
        let rest = self.timer_len.1;
        if focus && rest == 0 {
            self.timer = None;
            self.show(Act::Info { icon: '\u{E916}', label: tr("Timer", "Hẹn giờ").into(), state: tr("Time's up", "Hết giờ").into(), on: true });
        } else if focus {
            let len = Duration::from_secs(rest as u64 * 60);
            self.timer = Some((Instant::now() + len, len, false));
            self.show(Act::Info {
                icon: '\u{E916}',
                label: tr("Time's up", "Hết giờ").into(),
                state: format!("{} {rest} {}", tr("Break", "Nghỉ"), tr("min", "phút")),
                on: true,
            });
        } else {
            self.timer = None;
            self.show(Act::Info {
                icon: '\u{E916}',
                label: tr("Break over", "Hết giờ nghỉ").into(),
                state: tr("Back to it", "Quay lại nào").into(),
                on: true,
            });
        }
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
        let demo = std::env::var_os("ISLAND_LYRICS_DEMO").is_some();
        let playing = demo || info.media.as_ref().is_some_and(|m| m.playing);
        // the open panel keeps it on the music page only: the other pages are for work, and a
        // colored, moving edge under a list or a form only gets in the way
        let calm = (self.view == View::Square && self.tab != panel::T_HOME) || self.line_thin || self.nap;
        let visible = matches!(self.view, View::Pill | View::Square) && self.shown && !calm;
        let showing = playing && visible;
        let enabled = visible && self.liquid_pref > 0;
        let reduced = sys::reduce_motion();
        let bounce = showing && eyes_on && eyes::bounce() && !reduced && self.eye_mood == Mood::Normal;
        let listen = (enabled && playing) || bounce;
        spectrum::want(listen);
        let bands = listen.then(spectrum::bands);
        let bass = bands.as_ref().filter(|_| bounce).map(|b| b[..4].iter().copied().fold(0.0f32, f32::max));
        self.music_motion.eyes(dt, bass);
        self.wave_amount = self.music_motion.wave(dt, enabled && playing, !enabled || reduced);
        let was_on = self.liquid_on;
        self.liquid_on = self.wave_amount > 0.0;
        self.dirty |= was_on && !self.liquid_on;
        self.fx_on = self.music.fx > 0 && showing;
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
        let cursor = if demo && std::env::var_os("ISLAND_DEMO_CURSOR").is_some() { Some((0.5 + 0.45 * (self.start.elapsed().as_secs_f32() * 0.7).sin(), 1.0)) } else { cursor };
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
        if std::env::var_os("ISLAND_LYRICS_DEMO").is_some() {
            let i = (self.start.elapsed().as_secs() / 2) as usize;
            let line = |i: usize| format!("Dòng lời thứ {} của bài hát đang phát", i + 1);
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

    /// Advance + redraw. Tells the frame loop how fast it needs to run.
    fn tick(&mut self) -> Motion {
        // the QR tile's Scan | Make closes with the panel
        if !self.open {
            self.home_layout.qr = false;
        }
        if let Some(failed) = self.undo.expire() {
            self.dirty = true;
            if failed > 0 {
                self.show(Act::Info { icon: '\u{E7BA}', label: tr("Could not delete", "Không xoá được").into(),
                    state: format!("{failed} file"), on: false });
            }
        }
        if !self.open || self.tab != panel::T_MIRROR || self.user_hidden || self.quitting
            || self.fs_hidden || self.sw.is_some() || self.sheet.is_some() {
            camera::stop();
        }
        self.check_profile();
        // dt: the eyes, the liquid edge (they kept moving on a timer); adt: springs and fades
        let (dt, adt) = self.clock.next(self.waited);
        let adt=adt*extras::speed();

        while let Ok(e) = self.events.try_recv() {
            self.on_event(e);
        }
        self.poll_keys();
        self.check_fullscreen();
        self.settle_fullscreen();
        self.step_drop_catch();
        // Debug: env ISLAND_CLOSE=<ms> (with ISLAND_SNAP) closes the panel once, that long after start
        if std::env::var_os("ISLAND_SNAP").is_some() {
            static DONE: AtomicBool = AtomicBool::new(false);
            thread_local!(static AT: Option<Instant> = std::env::var("ISLAND_CLOSE").ok().and_then(|v| v.parse().ok()).map(|ms| Instant::now() + Duration::from_millis(ms)));
            if AT.with(|t| t.is_some_and(|t| Instant::now() >= t)) && !DONE.swap(true, Ordering::Relaxed) {
                self.open = false;
            }
        }
        // Debug: env ISLAND_CLIP_SCROLL=<from>,<to> (rows) glides the Clipboard list 4 s in, to see it with ISLAND_SNAP
        if self.start.elapsed() > Duration::from_secs(4) {
            static GLIDED: AtomicBool = AtomicBool::new(false);
            if let Some((from, to)) = std::env::var("ISLAND_CLIP_SCROLL").ok().and_then(|v| v.split_once(',').and_then(|(f, t)| Some((f.parse::<f32>().ok()?, t.parse::<usize>().ok()?)))) {
                if !GLIDED.swap(true, Ordering::Relaxed) {
                    // an empty history (a test run): rows to scroll through
                    if self.clips.is_empty() {
                        self.clips = (1..=14).map(|i| clip::Item::text(format!("Clip row {i}"))).collect();
                    }
                    self.clip_shown = from;
                    self.clip_scroll = to;
                    self.clip_glide = true;
                }
            }
        }
        if let Some((_, mode)) = self.snap_at.filter(|(t, _)| Instant::now() >= *t) {
            self.snap_at = None;
            snap::open(monitor_under_cursor().unwrap_or(self.mon_rect), mode);
        }
        if self.shot_at.is_some_and(|t| Instant::now() >= t) {
            self.shot_at = None;
            self.take_shot();
        }
        self.step_drag(adt);
        let appearing = self.step_appear(adt);
        if self.quitting && self.appear <= 0.0 {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return Motion::Still;
        }
        self.update_peek();
        let peek_to = if self.peek { 1.0 } else { 0.0 };
        let peeking = self.peek_k != peek_to;
        if peeking {
            let step = adt / PEEK_FADE;
            self.peek_k = if peek_to > self.peek_k { (self.peek_k + step).min(1.0) } else { (self.peek_k - step).max(0.0) };
        }
        // debug: ISLAND_CRASH=1 panics 3 s in, to try the crash log and the restart
        if std::env::var_os("ISLAND_CRASH").is_some() && self.start.elapsed() > Duration::from_secs(3) {
            panic!("ISLAND_CRASH test");
        }
        // debug: ISLAND_FLIP=1 flips "Restart after a crash" 3 s in, as the settings switch does
        // (the new mig starts without the variable, so it happens once)
        if std::env::var_os("ISLAND_FLIP").is_some() && self.start.elapsed() > Duration::from_secs(3) {
            unsafe { std::env::remove_var("ISLAND_FLIP") };
            self.apply_setting(panel::Setting::AutoRestart);
        }
        self.step_hold();
        // popped up over a full-screen game: clicks go on to the game, except on what waits for one
        let answer = matches!(self.act, Some((Act::Alarm { .. } | Act::Offer { .. } | Act::Qr { .. }, _)));
        self.set_click_through(self.peek || (self.fs_popup && !answer));
        self.step_extras();
        if !self.shown {
            self.greeting = None;
            self.open = false;
            self.act = None;
            return Motion::Still;
        }
        // a recording's tray card waits while the cursor is on it
        let over = self.mouse.is_some_and(|m| self.contains(m, 0.0));
        if let Some((Act::Clip { .. }, until)) = &mut self.act {
            if over {
                *until = (*until).max(Instant::now() + Duration::from_secs(2));
            }
        }
        if self.act.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.act = None;
        }
        // Ask box: typing ends when the panel closes or leaves the tab; collect a late answer
        // (waiting for a new hotkey on the settings page holds the keyboard too)
        if !self.open || self.tab != panel::T_HOME {
            self.home_layout.edit = None;
            if matches!(self.w_edit, Some(panel::home::GREETING | panel::home::QR_EDIT)) { self.ask_blur(); }
        }
        if self.w_edit==Some(calendar::EDIT) && self.tab!=panel::T_WEATHER { self.ask_blur(); }
        let typing_tab = matches!(self.tab, panel::T_ASK | panel::T_TRANSLATE | panel::T_TODO | panel::T_CLIP | panel::T_WIDGET)
            || matches!(self.w_edit, Some(panel::home::GREETING | panel::home::QR_EDIT))
            || (self.tab == panel::T_WEATHER && self.w_edit == Some(calendar::EDIT))
            || (self.tab == panel::T_SETTINGS && self.hk_edit.is_some())
            // a number field (volume, size, the timer...) can be on any page
            || self.w_edit.is_some_and(|k| k >= panel::N_VOL);
        if self.ask_focus && !self.sw_typing && (!self.open || !typing_tab) {
            self.ask_blur();
        }
        if self.desk.poll(){self.dirty=true;}
        // the translator: typing paused, or its translation came
        if self.tr_due.is_some_and(|t| Instant::now() >= t) {
            self.tr_start();
        }
        if let Some(r) = self.tr_rx.as_ref().map(|rx| rx.try_recv()) {
            match r {
                Ok(Some((out, from, to))) => {
                    self.tr_out = out;
                    self.tr_from = from;
                    if let Some(i) = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == to) {
                        self.tr_tl = i + 1;
                    }
                    self.tr_rx = None;
                }
                Ok(None) => {
                    self.tr_out = tr("Could not translate: check the connection", "Không dịch được: kiểm tra kết nối mạng").into();
                    self.tr_from.clear();
                    self.tr_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.tr_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            self.dirty = true;
        }
        if let Some((r, copy)) = ask::take_result() {
            // a translation also goes on the clipboard, ready to paste
            if copy {
                clip::write_text(self.hwnd, &r);
            }
            self.ask_answer = r;
            self.dirty = true;
        }

        // Click outside the open square closes it (polled globally: those clicks never reach us).
        let down = sys::left_down();
        if down && !self.was_down && self.open && self.dragging.is_none() && !self.cursor_over(2.0) {
            self.open = false;
        }
        self.was_down = down;

        // a shelf file read for the preview sheet
        if let Some(p) = self.peek_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.peek_rx = None;
            self.sheet = Some(p);
            self.peek_zoom = 1.0;
            self.peek_anchor = None;
            self.peek_pan = (0.5, 0.5);
            self.dirty = true;
        }
        if let Some(files) = self.send_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.send_rx = None;
            self.send_to_phone(files);
        }
        // files picked with the shelf's "Add files": on the shelf, as if dropped there
        if let Some(files) = self.shelf_pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.shelf_pick_rx = None;
            for f in files.into_iter().rev() {
                shelf::add(f);
            }
            self.user_hidden = false;
            self.open = true;
            self.tab = panel::T_SHELF;
            self.shelf_filter = shelf::FILTER_ALL;
            self.shelf_scroll = 0.0;
            self.dirty = true;
        }
        if let Some(path) = self.pin_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pin_rx = None;
            pins::add(path);
            self.open = true;
            self.dirty = true;
        }
        if let Some(path) = self.conv_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.conv_rx = None;
            self.open_converter(vec![path]);
            self.open = true;
            self.dirty = true;
        }
        if let Some(path) = self.mirror_pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.mirror_pick_rx = None;
            camera_bg::set_file(&path);
            camera_bg::set_mode(camera_bg::PICTURE);
            self.dirty = true;
        }
        // the background picture picked in the file dialog: kept among the user's pictures
        if let Some(path) = self.pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pick_rx = None;
            self.music.file = backdrop::keep_own(&path);
            self.music.files = backdrop::own_files();
            self.music.backdrop = backdrop::OWN;
            reg::set_string("BackdropFile", &self.music.file);
            reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::OWN as u32);
            self.dirty = true;
        }
        let mut info = self.info.lock().unwrap().clone();
        // Debug: the lyrics demo plays a make-believe song (purple cover) when nothing plays (paused counts as nothing)
        if std::env::var_os("ISLAND_LYRICS_DEMO").is_some() && !info.media.as_ref().is_some_and(|m| m.playing) {
            let cover: Vec<u8> = (0..sys::COVER_PX * sys::COVER_PX)
                .flat_map(|i| {
                    let t = (i % sys::COVER_PX) as f32 / sys::COVER_PX as f32;
                    [(120.0 + 90.0 * t) as u8, 60, (230.0 - 60.0 * t) as u8, 255]
                })
                .collect();
            info.media = Some(sys::Media {
                video_url: None,
                avatar: None,
                title: "Demo".into(),
                artist: "mig".into(),
                playing: true,
                position: 0.0,
                duration: 0.0,
                sampled: Instant::now(),
                cover: Some(std::sync::Arc::new(cover)),
                source: "Spotify".into(),
                players: 2,
                shuffle: Some(true),
                repeat: Some(2),
            });
        }
        match (info.mic, self.mic_since) {
            (true, None) => self.mic_since = Some(Instant::now()),
            (false, Some(_)) => self.mic_since = None,
            _ => {}
        }
        let playing_now = info.media.as_ref().is_some_and(|m| m.playing);
        // the current lyric line rides in the pill (taskbar: the title when there is none)
        self.tb_line = if playing_now && !self.ctrl_on {
            let lyric = self.lyric_lines(&info).map(|l| l.cur).filter(|l| l != "\u{266a}");
            let m = info.media.as_ref().unwrap();
            if self.taskbar {
                Some(lyric.unwrap_or_else(|| if m.artist.is_empty() { m.title.clone() } else { format!("{} \u{2014} {}", m.title, m.artist) }))
            } else {
                lyric
            }
        } else {
            None
        };
        // the pill fits each line; with the buttons up it keeps the width it had
        // like a music app's mini player: the time and the temperature ride beside the lyric
        // only what Settings → Music asks for (by default the lyric alone)
        let ex = self.music.extras;
        self.pill_side = self.tb_line.as_ref().and_then(|_| {
            let wt = if ex & 2 != 0 { self.weather.lock().unwrap().clone() } else { None };
            let time = if ex & 1 != 0 { info.clock.clone() } else { String::new() };
            match wt {
                Some(w) => Some((format!("{}  {}°", time, w.temp.round() as i32), Some(panel::weather_icon(&w)))),
                None => (!time.is_empty()).then_some((time, None)),
            }
        });
        if let Some(l) = &self.tb_line {
            let eyes_w = if eyes::off() || ex & 4 == 0 { 0.0 } else { 30.0 };
            let side_w = self.pill_side.as_ref().map_or(0.0, |(s, ic)| self.canvas.text_width(s, 12.5) + if ic.is_some() { 17.0 } else { 0.0 } + 18.0);
            self.line_w = Some((42.0 + self.canvas.text_width(l, 13.0) + 50.0 + eyes_w + side_w).clamp(PILL_LINE_MIN, PILL_LINE_MAX + eyes_w + side_w));
        } else if !self.ctrl_on || !playing_now {
            self.line_w = None;
        }
        if self.hover_mode {
            self.step_hover_open(down);
        } else {
            self.hover_since = None;
            self.hover_opened = false;
            self.tab_hover = None;
        }
        self.step_recording();
        self.step_timer();
        self.step_shutdown();
        self.step_reminders(&info);
        self.step_widgets(&info);
        // screen time: what plays behind counts as that app's time in the background
        usage::set_playing(info.media.as_ref().filter(|m| m.playing).map(|m| m.source.as_str()));
        // Discord: the song playing (not paused, not hidden by the user) on your profile
        discord::show(info.media.as_ref().filter(|m| m.playing && !m.title.is_empty()).map(|m| discord::Song {
            video_url: m.video_url.clone(),
            avatar: m.avatar.clone(),
            title: m.title.clone(),
            artist: m.artist.clone(),
            source: m.source.clone(),
            position: m.position_now(),
            duration: m.duration,
        }));
        // the ringing alarm also runs across the screen, over full-screen games and videos too
        let ring = match &self.act {
            Some((Act::Alarm { label, time }, _)) if self.ringing => Some((time.clone(), label.clone())),
            _ => None,
        };
        banner::sync(ring.as_ref().map(|(t, l)| (t.as_str(), l.as_str())));
        let dots = info.mic as u8 + info.cam as u8;
        // the thin line: up while the cursor is on it (and a moment after), an activity shows or
        // the panel is open; else a line at the edge
        if self.fs_line {
            if self.mouse.is_some_and(|m| self.contains(m, 6.0)) && cursor_free() {
                self.line_seen = Some(Instant::now());
            }
            let awake = self.line_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(LINE_STAY_MS));
            if awake {
                // keep the frames coming, to fold back once it is left
                self.dirty = true;
            }
            self.line_thin = !awake && !self.open && self.act.is_none() && self.switch.is_none() && self.sw.is_none();
        } else {
            self.line_thin = false;
        }
        // "Shrink when not in use": at the top edge, left alone a while, a little pair of eyes;
        // the cursor on it (or a click) brings the island back, for a while after it leaves
        let over = self.mouse.is_some_and(|m| self.contains(m, 6.0)) && cursor_free();
        if over {
            self.nap_seen = Some(Instant::now());
        }
        let in_use = over
            || self.open
            // music playing: the island shows it, it does not shrink away
            || (info.media.as_ref().is_some_and(|m| m.playing) && std::env::var_os("ISLAND_NAP_SNAP").is_none())
            || self.act.is_some()
            || self.switch.is_some()
            || self.sw.is_some()
            || self.moving.is_some()
            || self.dragging.is_some()
            || self.pull > 0.0
            || self.mic_since.is_some()
            || self.timer_left().is_some()
            || self.nap_seen.is_some_and(|t| t.elapsed() < NAP_STAY);
        if in_use || !nap_on() || self.taskbar || self.line_thin {
            self.nap_used = Instant::now();
        }
        let nap = self.nap_used.elapsed() >= NAP_IDLE;
        if self.nap && !nap {
            self.nap_woke = Some(Instant::now());
        }
        if nap != self.nap {
            self.nap = nap;
            self.dirty = true;
        }
        let (target_view, target) = if self.line_thin {
            (View::Pill, (LINE_W, LINE_H))
        } else if self.nap {
            (View::Pill, eyes::nap_size())
        } else if self.switch.is_some() {
            // switching edges: shrink to a dot on the way out
            (View::Pill, (PILL_H, PILL_H))
        } else if self.open {
            let home = self.tab == panel::T_HOME;
            let big = self.music.big || !self.music.home_wide;
            // every tab the same size: wide like Home, or compact like Controls (Home's compact
            // card with music playing keeps its own wide, short shape)
            // (the same height on every tab: switching tabs never resizes the panel up and down)
            (View::Square, if self.music.home_wide || (self.tab==panel::T_ASK && self.desk.page!=0) { HOME_WIDE } else if home && info.media.is_some() && big { (MUSIC_WIDE.0, SQUARE.1) } else { SQUARE })
        } else if let Some((a, _)) = &self.act {
            self.act_draw = Some(a.clone());
            if let (Some((start,at)),Some(Act::Progress{pct:Some(p),..}))=(self.progress_from,&mut self.act_draw){
                let k=(at.elapsed().as_secs_f32()/0.32).min(1.);
                *p=start+(*p-start)*(1.-(1.-k).powi(3));
            }
            // taskbar mode: activities stretch sideways inside the taskbar, pill-high
            let (w, h) = a.size();
            // (but the drop targets lift off the taskbar like the panel: they need the room)
            let tall = matches!(a, Act::Drop { .. } | Act::Qr { .. });
            (View::Act(a.kind()), if self.taskbar && !tall { (w, PILL_H) } else { (w, h) })
        } else if self.mic_since.is_some() {
            (View::Call, (PILL_CALL_W + DOT_W * info.cam as u8 as f32, PILL_H))
        } else {
            // paused music counts as idle: the eyes come back, the bars only show while playing
            let playing = info.media.as_ref().is_some_and(|m| m.playing);
            // the wide taskbar music pill keeps its width when the buttons come up, so it never
            // shrinks out from under the cursor (which would drop the hover and grow it back, in a loop)
            let base = if playing {
                self.line_w.unwrap_or(PILL_MUSIC_W)
            } else if self.minimal && self.timer.is_none() && self.shutdown_at.is_none() && !eyes::off() {
                PILL_MIN_W
            } else {
                PILL_IDLE_W
            };
            let base = if self.ctrl_on { base.max(PILL_CTRL_W) } else { base };
            let pins_w = widgets::pins_width(&self.canvas, &self.w_pinned);
            (View::Pill, (base + DOT_W * dots as f32 + pins_w, PILL_H))
        };

        // taskbar mode: the open panel floats above the taskbar
        let lift_to = if self.taskbar && matches!(target_view, View::Square | View::Act(12) | View::Act(13)) { self.float_lift() } else { 0.0 };
        let drop_to = if self.switch.is_some() { self.hide_dist() } else { 0.0 };
        // taskbar mode: a wide activity or the panel slides along the taskbar into free space
        let nudge_to = match target_view {
            View::Act(_) | View::Square | View::Pill if self.taskbar && self.moving.is_none() => {
                let s = self.canvas.scale;
                let c = self.home.0 + self.canvas.pm.width() as i32 / 2;
                let half = ((target.0 / 2.0 + 6.0) * s) as i32;
                taskbar::clear_center(c, half, self.mon_rect).map_or(0.0, |nc| (nc - c) as f32 / s)
            }
            _ => 0.0,
        };

        // Fixed small sub-steps: identical motion no matter how uneven the frame times are.
        const SUB: f32 = 1.0 / 480.0;
        // the shape changes like a notch's transition (switching edges keeps its own motion)
        let notch = self.switch.is_none();
        if notch {
            self.w.aim(target.0);
            self.h.aim(target.1);
            self.lift.aim(lift_to);
        }
        if sys::reduce_motion() && notch {
            self.w.snap(target.0);
            self.h.snap(target.1);
            self.lift.snap(lift_to);
        }
        let mut left = adt;
        while left > 0.0 {
            let s = left.min(SUB);
            if notch {
                self.w.step_shape(target.0, s);
                self.h.step_shape(target.1, s);
                self.lift.step_shape(lift_to, s);
            } else {
                self.w.step(target.0, s);
                self.h.step(target.1, s);
                self.lift.step(lift_to, s);
            }
            self.nudge.step(nudge_to, s);
            // wait for the dot to shrink a little before it starts sliding out
            if self.switch.is_none() || self.w.pos < target.0 + 40.0 {
                self.drop.step(drop_to, s);
            }
            left -= s;
        }
        if let Some(change) = self.switch {
            if self.drop.pos >= drop_to - 1.0 {
                self.finish_switch(change);
            }
        }
        let drop_to = if self.switch.is_some() { self.hide_dist() } else { 0.0 };
        let settled = self.w.settled(target.0)
            && self.h.settled(target.1)
            && self.lift.settled(lift_to)
            && self.drop.settled(drop_to)
            && self.nudge.settled(nudge_to)
            && self.switch.is_none();
        if settled {
            self.w.snap(target.0);
            self.h.snap(target.1);
            self.lift.snap(lift_to);
            self.drop.snap(drop_to);
            self.nudge.snap(nudge_to);
        }
        let px = (self.nudge.pos * self.canvas.scale).round() as i32;
        if px != self.nudge_px {
            // the window moves with the next present()
            self.nudge_px = px;
            self.dirty = true;
        }

        // Content: old content fades out fast, the new one fades in once the shape is close.
        if sys::reduce_motion() {
            // no fades either: the new content at once
            self.view = target_view;
            self.content_a = 1.0;
        }
        if self.view != target_view {
            self.content_a = (self.content_a - adt * 12.0).max(0.0);
            if self.content_a == 0.0 {
                self.view = target_view;
                if target_view == View::Square {
                    self.pop_at = self.clock.at;
                }
            }
        } else {
            // laid out where the shape is going, it can show while the shape still grows
            // (a notch fades its page in over ~0.3 s, starting early in the motion)
            self.content_a = (self.content_a + adt * 4.0).min(1.0);
        }
        self.lay_view = target_view;
        self.lay_to = if self.switch.is_some() { self.shape() } else { self.shape_for(target.0, target.1, lift_to) };
        let fading = self.view != target_view || self.content_a < 1.0;
        // a tab change: the highlight slides over and the new page eases in
        if self.tab != self.tab_shown {
            self.tab_from = if self.open && self.view == View::Square { self.tab_shown } else { self.tab };
            self.tab_shown = self.tab;
            self.tab_at = self.clock.at;
            if let Some(p) = self.last_page.get_mut(panel::group_of(self.tab) as usize) {
                *p = self.tab;
            }
        }
        // a pinned app hopped: the panel folds once it has landed
        if let Some((_, at)) = self.hop {
            if self.clock.at.saturating_duration_since(at).as_secs_f32() >= HOP_SECS || !self.open {
                self.hop = None;
                self.open = false;
            }
            self.dirty = true;
        }
        let since = self.clock.at.saturating_duration_since(self.pop_at.max(self.tab_at)).as_secs_f32();
        let pressing = self.pressed.is_some_and(|(_, at)| self.clock.at.saturating_duration_since(at).as_secs_f32() * extras::speed() < panel::PRESS_SECS);
        let tab_moving = (self.open && self.tab==panel::T_ASK && !sys::reduce_motion() && self.desk.changed.is_some_and(|t|t.elapsed().as_secs_f32()*extras::speed()<0.32)) || self.tab_progress() < 1.0 || (self.view == View::Square && since * extras::speed() < panel::POP_SECS) || pressing || panel::motion_busy(panel::NS_ISLAND);
        if tab_moving {
            self.dirty = true;
        }
        // hover highlights fade in and out instead of switching at once
        let fx_moving = self.step_hover_fx(adt);
        // the preview sheet glides to where the wheel sent it
        let peek_moving = if self.peek_glide {
            self.peek_glide = vsync::glide(&mut self.peek_shown, self.peek_scroll, adt, 0.06);
            self.dirty = true;
            self.peek_glide
        } else {
            if self.peek_shown != self.peek_scroll {
                self.peek_shown = self.peek_scroll;
                self.dirty = true;
            }
            false
        };
        if fx_moving {
            self.dirty = true;
        }
        let zoom_moving = self.step_peek_zoom(adt);
        // the Clipboard list glides a row per notch
        let to = self.clip_scroll.min(self.clip_max.get()) as f32;
        let clip_moving = if self.clip_glide {
            self.clip_glide = vsync::glide_to(&mut self.clip_shown, to, adt, 0.06, 0.01);
            self.dirty = true;
            self.clip_glide
        } else {
            if self.clip_shown != to {
                self.clip_shown = to;
                self.dirty = true;
            }
            false
        };
        if !self.open || self.tab != panel::T_PHONE {
            self.phone_zoom = false;
        }
        if !self.open || self.tab != panel::T_SHELF {
            self.shelf_selection = None;
        }
        let to = self.shelf_scroll.min(self.shelf_max.get());
        let shelf_moving = if self.shelf_glide {
            self.shelf_glide = vsync::glide_to(&mut self.shelf_shown, to, adt, 0.06, 0.3);
            self.dirty = true;
            self.shelf_glide
        } else {
            if self.shelf_shown != to {
                self.shelf_shown = to;
                self.dirty = true;
            }
            false
        };
        let animating = !settled || fading || tab_moving || fx_moving || peek_moving || zoom_moving || clip_moving || shelf_moving;

        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // idle eyes: follow the cursor and blink (30 fps while they move)
        // only while they show: beside a lyric (unless Settings → Music asks for them) or under the
        // media buttons they are not drawn, so they need no frames
        let lyric_calm = self.tb_line.is_some() && self.music.extras & 4 == 0;
        let hidden = self.view == View::Pill && (lyric_calm || self.ctrl_on || self.line_thin);
        let eyes_on = matches!(self.view, View::Pill | View::Call) && !eyes::off() && !hidden;
        let eyes_moving = eyes_on && self.step_eyes(dt, &info);
        let liquid = self.step_liquid(dt, &info, eyes_on);
        let cover = info.media.as_ref().and_then(|m| m.cover.clone());
        let art_moving = self.artwork.step(cover, dt, sys::reduce_motion() || !self.shown);
        if let Some(m) = &mut info.media {
            m.cover = self.artwork.shown.clone();
        }
        studio::ACC.set(self.artwork.accent);
        let animate = self.shown && !sys::reduce_motion();
        let spin = animate && playing_now && self.artwork.shown.is_some() && reg::get_bool("Vinyl",false);
        if spin {studio::ANGLE.set((studio::ANGLE.get()+dt*0.94)%std::f32::consts::TAU);}
        let rainbow = animate && eyes_on && studio::get("EyeMode")==2;
        if rainbow {studio::CLOCK.set((studio::CLOCK.get()+dt)%12.);}
        let liquid_moving = liquid > 0 || art_moving || spin || rainbow;
        let eyes_key = if eyes_on {
            let e = self.eyes();
            // a waving hand or beating hearts change every frame
            let t = if e.mood.moving() { e.t } else { 0.0 };
            // a look of 1 moves the pupils 2.5 px: redraw for steps of ~1/16 px, not finer
            format!("{},{},{:.3},{:?},{},{t:.3}", (e.look.0 * 40.0).round(), (e.look.1 * 40.0).round(), e.blink, e.mood, e.charging)
        } else {
            String::new()
        };
        // taskbar mode: activity cards show a running countdown bar
        let bars_moving = (playing && self.view == View::Pill)
            || (self.taskbar && matches!(self.view, View::Act(_)) && self.act.is_some())
            // the ringing alarm shakes; a download of unknown size runs a light along its bar
            || matches!(self.act,Some((Act::Alarm{..},_)))
            || (!sys::reduce_motion() && (matches!(self.act,Some((Act::Progress{pct:None,..},_))) || self.progress_from.is_some_and(|(_,at)|at.elapsed().as_millis()<340)));
        // a lyric line rolling in: full frame rate, like the other animations
        let lyric_rolling = playing && self.lyr_at.0 != usize::MAX && self.clock.at.saturating_duration_since(self.lyr_at.2).as_secs_f32() < LYRIC_ROLL + 0.05;

        if let Some(motion) = self.draw_greeting() {
            return motion;
        }
        // Only redraw when something visible changed. The open panel and the small live views
        // (call timer) also refresh a few times a second for clocks / lyrics / levels.
        let live = matches!(self.view, View::Square | View::Call);
        let periodic = live && self.last_render.elapsed() >= Duration::from_millis(250);
        let key = format!(
            "{}|{:.2}|{:.2}|{:.2}|{:.2}|{:?}|{:.3}|{}|{:?}|{:?}|{:?}|{:?}|{}{}|{}",
            format!("{eyes_key}|{}|{:?}|{:?}|{}|{:?}", self.ctrl_on, self.tb_line, (self.timer_left(), self.shutdown_left()), info.media.as_ref().is_some_and(|m| m.cover.is_some()), (&self.w_pinned, self.w_left)),
            self.w.pos,
            self.h.pos,
            self.lift.pos,
            self.drop.pos,
            self.view,
            self.content_a,
            info.clock,
            info.media.as_ref().map(|m| (&m.title, &m.artist, m.playing, m.shuffle, m.repeat)),
            info.battery.map(|b| (b.percent, b.charging)),
            self.hovered(),
            self.act_draw,
            info.mic,
            info.cam,
            i18n::is_vi(),
        );
        // debug: ISLAND_TOUR=1 opens the panel on each tab in turn (2 s each), drawing every frame,
        // and (with ISLAND_PROF) logs what each tab costs
        if std::env::var_os("ISLAND_TOUR").is_some() {
            const TOUR: [u8; 10] = [panel::T_HOME, panel::T_WEATHER, panel::T_CONTROLS, panel::T_LAUNCH, panel::T_CLIP, panel::T_SHELF, panel::T_PHONE, panel::T_ASK, panel::T_TODO, panel::T_WIDGET];
            let step = (self.clock.at.duration_since(self.start).as_secs_f32() / 2.0) as usize;
            if step < TOUR.len() {
                self.open = true;
                self.tab = TOUR[step];
                self.dirty = true;
            }
        }
        if key != self.last_key || bars_moving || lyric_rolling || liquid_moving || self.dirty || periodic {
            remote::now_playing(info.media.as_ref().map(|m| (m.title.as_str(), m.artist.as_str(), m.playing, m.source.as_str(), m.players)));
            let t0 = Instant::now();
            self.render(&info);
            let t1 = Instant::now();
            self.present();
            // Only restore the capture preference once the last live image has been replaced.
            if self.mirror_private && matches!(camera::view(), camera::View::Off) {
                self.mirror_private = false;
                set_capture(self.hwnd, self.capture);
            }
            prof(t1 - t0, t1.elapsed(), if self.open { self.tab as i32 } else { -1 });
            snap(&self.canvas);
            self.last_key = key;
            self.dirty = false;
            self.last_render = Instant::now();
        } else if appearing || peeking {
            // only the fade or slide changed: the same picture, moved and faded
            self.push();
        }

        // the ringing alarm (its card and the banner across the screen) moves at the full frame rate too
        if animating || appearing || peeking || self.ringing || banner::busy() || self.drag.is_some() {
            Motion::Shape
        } else if lyric_rolling || liquid == 2 {
            Motion::Soft
        } else if bars_moving || liquid_moving || eyes_moving || voice::since().is_some() {
            // the eyes, the bars, the rippling edge and a voice note's level: every refresh of this screen
            Motion::Bars
        } else {
            Motion::Still
        }
    }

    fn render(&mut self, info: &SysInfo) {
        studio::POINT.set(None);
        // Debug: with ISLAND_LYRICS_DEMO a made-up song plays (to see the music card)
        let demo;
        let info = if std::env::var_os("ISLAND_LYRICS_DEMO").is_some() {
            let mut i = info.clone();
            i.media = Some(sys::Media {
                video_url: None,
                avatar: None,
                title: "Evening over the hills".into(),
                artist: "The Paper Lanterns".into(),
                playing: true,
                position: 82.0,
                duration: 213.0,
                sampled: self.start,
                cover: self.artwork.shown.clone(),
                source: String::new(),
                players: 1,
                shuffle: None,
                repeat: None,
            });
            demo = i;
            &demo
        } else {
            info
        };
        panel::motion_frame(panel::NS_ISLAND);
        // the converter lives in the open panel; folding the panel drops it
        if !self.open {
            self.conv = None;
            if self.peek_src.is_some() {
                self.sheet = None;
                self.peek_rx = None;
                self.peek_src = None;
            }
        }
        let (x, y, w, h) = self.shape();
        let a = smoothstep(0.0, 1.0, self.content_a);
        let slide = (1.0 - a) * 6.0;
        let t = self.start.elapsed().as_secs_f32();
        let view = self.view;
        let act = self.act_draw.clone();
        let hover = self.hovered();
        let lyric = if view == View::Square && self.tab == panel::T_HOME { self.lyric_lines(info) } else { None };
        if view == View::Pill {
            // keep the lyrics request flowing even while collapsed
            let _ = self.lyric_lines(info);
        }
        let mut hits = Hits(Vec::new());
        let k = self.floating();
        // Only the flared panel blends into the solid taskbar below it.
        let mut band: Vec<(f32, f32, Rgb)> = Vec::new();
        if !self.capture && k > 0.0 && self.tb_standing() && !self.tb_clear {
            let f = 14.0 * k;
            let mut bx = x - f;
            while bx < x + w + f {
                let u = if bx < x { bx - (x - f) } else if bx >= x + w { x + w + f - bx - 2.0 } else { f };
                let u = u.clamp(0.0, f);
                let hgt = if u >= f { 10.0 } else { (f - (f * f - (f - u) * (f - u)).max(0.0).sqrt()).min(10.0) };
                if let Some(cl) = self.tb_at(bx + 1.0) {
                    band.push((bx, hgt, cl));
                }
                bx += 2.0;
            }
            // smooth the colors along the edge (~18 px): what shows through a see-through
            // taskbar is busy, and column by column it would make fine stripes
            let raw: Vec<Rgb> = band.iter().map(|b| b.2).collect();
            for (i, b) in band.iter_mut().enumerate() {
                let (lo, hi) = (i.saturating_sub(4), (i + 5).min(raw.len()));
                let n = (hi - lo) as u32;
                b.2 = std::array::from_fn(|ch| (raw[lo..hi].iter().map(|c| c[ch] as u32).sum::<u32>() / n) as u8);
            }
        }
        let solid = if self.taskbar { (self.drop.pos / self.hide_dist()).clamp(0.0, 1.0) } else { 0.0 };
        let music_acc = if self.music.color == 1 { theme::map(theme::BASE_ACCENT) } else { self.artwork.accent };
        // the background picture (Settings → Music), and the effect drawn while a song plays
        let bd = (self.music.backdrop > 0).then(|| {
            let m = info.media.as_ref();
            // Keep the cached backdrop independent of intermediate crossfade frames.
            let key = m.map(|m| format!("{}|{}|{}", m.title, m.artist, self.artwork.revision)).unwrap_or_default();
            backdrop::get(self.music.backdrop, self.artwork.target.as_deref().map(Vec::as_slice), &key, self.artwork.target_color, &self.music.file)
        }).flatten();
        // frosted glass behind the open panel (not under a background picture, and not while mig
        // shows in captures: the picture would hold the island itself)
        let glass_k = if glass_on() && !self.capture && bd.is_none() && (self.open || !self.taskbar) { 1.0 } else { 0.0 };
        let glass = if glass_k > 0.0 {
            self.frost()
        } else {
            self.glass = None;
            None
        };
        let win_size = (self.canvas.pm.width() as f32 / self.canvas.scale, self.canvas.pm.height() as f32 / self.canvas.scale);
        let fx_frame = self.fx_on.then(|| {
            let (edge, dir) = self.liquid_edge((x, y, w, h));
            (edge, dir, self.liquid_rb(h), self.meter.level, self.meter.beat)
        });
        // Standing panels and rounded rectangles wind clockwise, hanging notches the other way.
        let wave = self.liquid_on.then(|| {
            let (edge, dir) = self.liquid_edge((x, y, w, h));
            let clockwise = self.taskbar || theme::skin() == theme::SKIN_FLOAT;
            self.liquid.around(x, edge, w, self.liquid_r(h), dir, clockwise, self.wave_amount)
        });
        let with_wave = |shape| match &wave {
            Some((outer, base)) => draw::join_wave(shape, outer, base),
            None => shape,
        };
        // only the rows the island can reach this frame (plus last frame's, to wipe them) are
        // cleared and copied out: the pill is ~50 px of a window ~430 px tall
        let ph = self.canvas.pm.height() as usize;
        let s = self.canvas.scale;
        let reach = if self.open || self.conv.is_some() { (0.0, WIN_H) } else if self.taskbar { (y - 40.0, WIN_H) } else { (0.0, y + h + 40.0) };
        let now = (((reach.0.max(0.0)) * s) as usize, ((reach.1 * s).ceil() as usize).min(ph));
        self.rows_now = (now.0.min(self.rows.0), now.1.max(self.rows.1).min(ph));
        self.rows = now;
        {
            let c = &mut self.canvas;
            c.clear_rows(self.rows_now.0, self.rows_now.1);
            let pill_r = (h / 2.0).min(SQUARE_RADIUS);
            // a light or see-through taskbar blends only the closed island; its panel stays a dark floating card
            let blend = if self.taskbar && !(self.tb_light && !self.tb_clear && k > 0.0) { self.tb_color } else { None };
            // a theme other than Classic colors the panel that grows out of the taskbar too
            // (the closed island still blends in)
            let themed = blend.is_some() && k > 0.0 && theme::theme() != 0;
            let blend = if themed { Some(theme::palette().bg) } else { blend };
            // blending into the taskbar: keep its colors, only the accent follows the theme
            // a background picture: white text on it whatever the theme
            theme::set_neutral((blend.is_some() && !themed) || bd.is_some());
            // the island's outline, for the background picture and the effects' rims
            let mut body: Option<tiny_skia::Path> = None;
            let mut bd_done = false;
            if let Some(col) = blend {
                // taskbar mode on a dark taskbar: the closed island is see-through (alpha just
                // above 0 so it still takes clicks), so the live taskbar shows behind its content;
                // the panel grows out of the taskbar and meets it in the taskbar's own colors
                let jy = WIN_H - self.tb_h; // the taskbar's top edge
                let r = pill_r + (extras::radius(CARD_RADIUS).min(h / 2.0) - pill_r) * k;
                const CLEAR: f32 = 1.5 / 255.0;
                // see-through taskbar: the wallpaper shows through it, so the panel is dark like the card
                let col = if self.tb_clear && k > 0.0 { CARD_BG } else { col };
                if k > 0.0 && y < jy - r {
                    let f = 14.0 * k;
                    // End at the taskbar edge. Even a nearly invisible hit strip below it
                    // becomes part of the HWND rectangle selected by region capture tools.
                    let shape = with_wave(if self.capture {
                        // Outward feet widen a rectangular selection on both sides.
                        draw::rrect_path(x, y, w, jy - y, r.min((jy - y) * 0.5))
                    } else {
                        draw::standing_path(x, y, w, jy, jy, r, f, true)
                    });
                    if bd.is_none() && glass.is_none() && !themed {
                        paint_classic_panel(c, shape.clone(), col, y, jy);
                    } else {
                        c.fill(shape.clone(), col, 1.0);
                    }
                    // a theme: its colors run in from both sides (under the seam into the taskbar)
                    if let (true, None, None, Some([l, r])) = (themed, &glass, &bd, theme::sides()) {
                        c.fill_hgrad(shape.clone(), x, l, x + w, r, k);
                    }
                    if let Some(g) = &glass {
                        paint_glass(c, shape.as_ref(), g, win_size, glass_k, y);
                    }
                    if let Some(pm) = &bd {
                        if let Some(sh) = &shape {
                            paint_backdrop(c, &mut self.bd_sprite, sh, pm, (x, y, w, jy - y), 1, wave.is_some());
                        }
                    }
                    body = shape;
                    bd_done = true;
                    // the last few px take the color of the taskbar right below, column by column
                    // (not over a see-through taskbar: what lies behind it, a light window, would show
                    // as a light band at the panel's feet)
                    if !band.is_empty() {
                        c.taskbar_band(&band, 2.0, jy);
                    }
                } else if k > 0.0 {
                    body = with_wave(draw::rrect_path(x, y, w, h, r));
                    c.fill(body.clone(), col, 1.0);
                    // the last frames of closing into the taskbar: no picture (it would flash over
                    // the taskbar for a moment, then the see-through island shows)
                    bd_done = true;
                    let mid = y + h / 2.0;
                    c.rect(x, mid, w, (jy - mid).max(0.0), col, 1.0);
                } else {
                    // The taskbar itself supplies the background. Only the wave has a rim.
                    c.rrect(x, y, w, h, pill_r, BLACK, solid.max(CLEAR));
                }
            } else if k > 0.0 {
                // taskbar mode: a card lifted off the taskbar (no shadow band or rim: they read as a border)
                let r = pill_r + (extras::radius(CARD_RADIUS).min(h / 2.0) - pill_r) * k;
                body = with_wave(draw::rrect_path(x, y, w, h, r));
                c.fill(body.clone(), CARD_BG, 1.0);
            } else if !self.taskbar {
                // top edge: a notch hanging from the screen edge, its sides curving into it;
                // the bottom corners grow rounder as it opens
                let r = liquid_corner(h);
                match theme::skin() {
                    theme::SKIN_FLOAT => {
                        body = with_wave(draw::rrect_path(x, y, w, h, (h / 2.0).min(extras::radius(30.0))));
                        c.fill(body.clone(), BLACK, 1.0);
                    }
                    theme::SKIN_TAB => {
                        body = with_wave(draw::hanging_path(x, y, w, y + h, r.min(8.0), 0.0));
                        c.fill(body.clone(), BLACK, 1.0);
                    }
                    skin => {
                        body = with_wave(draw::hanging_path(x, y, w, y + h, r, 10.0));
                        c.fill(body.clone(), BLACK, 1.0);
                        if skin == theme::SKIN_GLOW {
                            // a rim in the accent color, fading in from the screen edge, with a soft halo
                            for (width, alpha) in [(7.0, 0.07), (3.5, 0.16), (1.3, 0.85)] {
                                let rim = draw::hanging_path(x + 0.5, y, w - 1.0, y + h - 0.5, r, 10.0);
                                c.stroke_vgrad(rim, width, y + 2.0, GREEN, 0.0, y + h, GREEN, alpha);
                            }
                        }
                    }
                }
            } else {
                // Keep the same transparent hit area before the first taskbar sample.
                c.rrect(x, y, w, h, pill_r, BLACK, solid.max(1.5 / 255.0));
            }
            if let (Some(g), false) = (&glass, bd_done) {
                paint_glass(c, body.as_ref(), g, win_size, glass_k, y);
            }
            // the theme's colors running in from both sides over the open panel (not over the
            // glass or a background picture, which bring their own); the pill stays one color
            if let (None, None, Some(b), Some([l, r]), None) = (&glass, &bd, &body, theme::sides(), blend) {
                let kk = ((h - 60.0) / 120.0).clamp(0.0, 1.0);
                if kk > 0.0 {
                    c.fill_hgrad(Some(b.clone()), x, l, x + w, r, kk);
                }
            }
            // the background picture over the island's own color (the standing panel has it already)
            if let (Some(pm), false) = (&bd, bd_done) {
                if let Some(b) = &body {
                    paint_backdrop(c, &mut self.bd_sprite, b, pm, (x, y, w, h), theme::skin() + 2 * self.taskbar as usize + 10, wave.is_some());
                }
            }
            // the music effect (Settings → Music)
            if let Some((edge, dir, rb, level, beat)) = fx_frame {
                let outline = body.clone().or_else(|| draw::rrect_path(x, y, w, h, pill_r));
                let f = fx::Frame { body: outline.as_ref(), rect: (x, y, w, h), r: rb, edge, dir, color: music_acc, t, level, beat, a: 1.0 };
                fx::draw(c, self.music.fx, &f);
            }
            // Draw the rim last so translucent effects cannot wash out its color.
            if let Some((outer, _)) = &wave {
                c.wave_rim(outer, music_acc, self.wave_amount);
            }
            // taskbar mode: an activity counts down to when it goes away, like a toast
            if let (true, true, View::Act(_), Some((act, until))) = (self.taskbar, k == 0.0, view, &self.act) {
                let left = until.saturating_duration_since(Instant::now()).as_secs_f32();
                let frac = (left / act.duration().as_secs_f32()).clamp(0.0, 1.0);
                let (bx, bw, by) = (x + pill_r, w - 2.0 * pill_r, y + h - 3.5);
                c.rrect(bx, by, bw, 1.5, 0.75, WHITE, 0.10 * a);
                c.rrect(bx, by, bw * frac, 1.5, 0.75, WHITE, 0.40 * a);
            }
        }
        // the content sits where the shape is going and shows only inside the shape as it is now
        let shape_now = (x, y, w, h);
        if view == self.lay_view && self.lay_to.2 > 0.0 {
            self.lay_was = self.lay_to;
        }
        // going: it stays where it was and the shape folds over it as it fades
        let (x, y, w, h) = if view == self.lay_view && self.lay_to.2 > 0.0 {
            self.lay_to
        } else if self.lay_was.2 > 0.0 {
            self.lay_was
        } else {
            shape_now
        };
        let cut = ((x, y, w, h) != shape_now).then(|| {
            let outer = (x.min(shape_now.0), y.min(shape_now.1), (x + w).max(shape_now.0 + shape_now.2), (y + h).max(shape_now.1 + shape_now.3));
            self.canvas.save_outside((shape_now.0, shape_now.1, shape_now.0 + shape_now.2, shape_now.1 + shape_now.3), outer)
        });
        if a > 0.01 {
            match view {
                View::Pill => {
                    // beside a lyric the eyes show only if Settings → Music asks for them
                    let lyric_calm = self.tb_line.is_some() && self.music.extras & 4 == 0;
                    let eyes = (!eyes::off() && !lyric_calm).then(|| self.eyes());
                    let timer = self.timer_left();
                    // the old lyric line rolls away while the new one comes in (only when the pill shows a lyric)
                    let lp = self.lyric_p();
                    let roll = (self.tb_line.as_deref() == Some(self.lyr_at.1.as_str()) && !self.lyr_old.is_empty() && self.lyr_old != "\u{266a}")
                        .then(|| (self.lyr_old.as_str(), lp))
                        .filter(|r| r.1 < 1.0);
                    let side = self.pill_side.as_ref().map(|(s, ic)| (s.as_str(), *ic));
                    let kara = if self.tb_line.as_deref() == Some(self.lyr_at.1.as_str()) { self.lyr_k } else { 1.0 };
                    let opts = PillOpts { eyes, ctrl: self.ctrl_on, hover, line: self.tb_line.as_deref(), roll, kara, side, accent: self.liquid_on.then_some(music_acc), timer, shutdown: self.shutdown_left(), minimal: self.minimal, pins: &self.w_pinned, pins_left: self.w_left };
                    if self.nap && !self.line_thin && h < eyes::nap_size().1 + 8.0 {
                        // the little island: its eyes, and two paws holding on over its lower edge
                        let k = ((eyes::nap_size().1 + 8.0 - h) / 8.0).clamp(0.0, 1.0);
                        let e = self.eyes();
                        eyes::draw_nap(&mut self.canvas, e, (x, y, w, h), a * k);
                    } else if h < 16.0 {
                        // the thin line: a bright bar in it, so it shows over a dark page too
                        let k = ((16.0 - h) / 8.0).clamp(0.0, 1.0);
                        let bw = (w - 10.0).max(10.0);
                        let by = if self.taskbar { y + 1.5 } else { y + h - 4.0 };
                        self.canvas.rrect(x + (w - bw) / 2.0, by, bw, 2.5, 1.25, WHITE, a * 0.85 * k);
                    } else if self.pull > 16.0 {
                        draw_pull_hint(&mut self.canvas, (x, y, w, h), a, self.pull, self.taskbar);
                    } else {
                        draw_pill(&mut self.canvas, info, (x, y, w, h), a, t, &opts, &mut hits)
                    }
                }
                View::Call | View::Square => {
                    let accent = music_acc;
                    let tools = self.peek_tools();
                    let ctx = panel_ctx!(self, info, &tools, hover, lyric, accent, &self.hover_fx, self.tab);
                    if view == View::Call {
                        let secs = self.mic_since.map(|s| s.elapsed().as_secs()).unwrap_or(0);
                        let w2 = w - DOT_W * info.cam as u8 as f32;
                        let eyes = (!eyes::off()).then(|| self.eyes());
                        panel::draw_call(&mut self.canvas, &ctx, secs, eyes, (x, y, w2, h), a, &mut hits);
                        draw_dots(&mut self.canvas, &SysInfo { mic: false, ..info.clone() }, x + w - 16.0, y + h / 2.0, a);
                    } else {
                        panel::draw(&mut self.canvas, &ctx, (x, y + slide, w, h), a, &mut hits);
                        if self.undo.pending() && self.sheet.is_none() {
                            let (mx,my) = (x+w/2., y+slide+h-30.);
                            self.canvas.rrect(mx-88.,my-16.,176.,32.,16.,[42,43,51],a);
                            self.canvas.text(tr("Removed","Đã xoá"),mx-74.,my,11.,0.,0.5,WHITE,a);
                            self.canvas.rrect(mx-3.,my-12.,86.,24.,12.,[179,211,255],a);
                            self.canvas.text(tr("Undo","Hoàn tác"),mx+40.,my,12.,0.5,0.5,BLACK,a);
                            hits.add(mx-88.,my-16.,176.,32.,Hit::Undo);
                        }
                    }
                }
                View::Act(_) => {
                    if let Some(act) = &act {
                        let r = (x, y + slide * 0.5, w, h);
                        draw_act(&mut self.canvas, act, r, a);
                        if let Act::Alarm { .. } = act {
                            let hov = self.hovered();
                            for (snooze, (bx, by, bw, bh)) in alarm_buttons(r) {
                                let lit = hov == Some(Hit::AlarmBtn(snooze));
                                let (fill, al) = if snooze { (WHITE, if lit { 0.26 } else { 0.16 }) } else { (TIMER_FOCUS, if lit { 1.0 } else { 0.9 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = if snooze { format!("{} {}'", tr("Snooze", "Báo lại"), self.alarms[self.ringing_slot].delay) } else { tr("Stop", "Tắt").to_string() };
                                self.canvas.text(&label, bx + bw / 2.0, by + bh / 2.0, 13.0, 0.5, 0.5, if snooze { WHITE } else { BLACK }, a);
                                hits.add(bx, by, bw, bh, Hit::AlarmBtn(snooze));
                            }
                        }
                        if let Act::Clip { .. } = act {
                            // the whole card opens the video (or drags it out); the button shows it in its folder
                            hits.add(x, r.1, w, h, Hit::ClipCard);
                            let (bx, by, br) = clip_folder_btn(r);
                            let lit = self.hovered() == Some(Hit::ClipFolder);
                            self.canvas.circle(bx, by, br, WHITE, a * if lit { 0.24 } else { 0.12 });
                            if !self.canvas.icon('\u{E838}', bx, by, br * 0.9, WHITE, a * if lit { 1.0 } else { 0.8 }) {
                                self.canvas.circle(bx, by, 4.0, WHITE, a * 0.8);
                            }
                            hits.add(bx - br - 3.0, by - br - 3.0, 2.0 * br + 6.0, 2.0 * br + 6.0, Hit::ClipFolder);
                        }
                        if let Act::Notif { .. } = act {
                            // the bell with a slash: no more from this app (the rest of the card opens it)
                            let (bx, by, br) = notif_mute_btn(r);
                            let lit = self.hovered() == Some(Hit::NotifMute);
                            self.canvas.circle(bx, by, br, WHITE, a * if lit { 0.22 } else { 0.10 });
                            if !self.canvas.icon('\u{E7ED}', bx, by, br * 0.95, WHITE, a * if lit { 1.0 } else { 0.7 }) {
                                self.canvas.text("×", bx, by, br * 1.2, 0.5, 0.5, WHITE, a * 0.8);
                            }
                            hits.add(bx - br - 3.0, by - br - 3.0, 2.0 * br + 6.0, 2.0 * br + 6.0, Hit::NotifMute);
                        }
                        if let Act::Qr { link, ocr, .. } = act {
                            let hov = self.hovered();
                            for (b, (bx, by, bw, bh)) in qr_buttons(r, *link) {
                                let lit = hov == Some(Hit::QrBtn(b));
                                let (fill, al) = if b == 0 { (GREEN, if lit { 1.0 } else { 0.85 }) } else { (WHITE, if lit { 0.26 } else { 0.16 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = [tr("Open", "Mở"), if *ocr { tr("Get text", "Lấy chữ") } else { tr("Copy", "Copy") }, tr("Close", "Đóng")][b as usize];
                                self.canvas.text(label, bx + bw / 2.0, by + bh / 2.0, 12.5, 0.5, 0.5, if b == 0 { BLACK } else { WHITE }, a);
                                hits.add(bx, by, bw, bh, Hit::QrBtn(b));
                            }
                        }
                        if let Act::Offer { .. } = act {
                            let hov = self.hovered();
                            for (yes, (bx, by, bw, bh)) in offer_buttons(r) {
                                let lit = hov == Some(Hit::Offer(yes));
                                let (fill, al) = if yes { (GREEN, if lit { 1.0 } else { 0.85 }) } else { (WHITE, if lit { 0.26 } else { 0.16 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = if yes { tr("Accept", "Nhận") } else { tr("Decline", "Từ chối") };
                                self.canvas.text(label, bx + bw / 2.0, by + bh / 2.0, 12.5, 0.5, 0.5, if yes { BLACK } else { WHITE }, a);
                                hits.add(bx, by, bw, bh, Hit::Offer(yes));
                            }
                        }
                    }
                }
            }
        }
        if let Some(cut) = cut {
            self.canvas.restore_outside(cut);
        }
        let (x, y, w, h) = shape_now;
        if self.taskbar && self.tb_light && self.tb_color.is_some() && k == 0.0 {
            // light taskbar: the white text and icons turn dark
            self.canvas.invert_grays(x - 4.0, y - 4.0, w + 8.0, h + 8.0);
        }
        // hit rects only count once the content is (almost) in place
        self.hits = if a > 0.6 { hits } else { Hits(Vec::new()) };
    }

    /// Copy the RGBA (premultiplied) canvas into the DIB as BGRA and push it to the layered window.
    fn present(&self) {
        let pm = &self.canvas.pm;
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let src = pm.data();
        // the DIB section is page-aligned: whole pixels
        let dst = unsafe { std::slice::from_raw_parts_mut(self.dib_bits as *mut u32, src.len() / 4) };
        // convert to BGRA and find the box around everything drawn (alpha > 0)
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
        let (r0, r1) = self.rows_now;
        let (r0, r1) = (r0.min(h as usize), r1.min(h as usize));
        let row = w as usize;
        let mut diff = 0u32;
        for y in r0..r1 {
            // a branch-free swap the compiler turns into SIMD, then the drawn span of the row
            // found from both ends (most rows are mostly clear)
            let s = &src[y * row * 4..(y + 1) * row * 4];
            let d = &mut dst[y * row..(y + 1) * row];
            for (d, s) in d.iter_mut().zip(s.chunks_exact(4)) {
                let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                let new = (v & 0xFF00_FF00) | ((v >> 16) & 0xFF) | ((v & 0xFF) << 16);
                diff |= *d ^ new;
                *d = new;
            }
            let alpha = |p: &u32| p >> 24 != 0;
            let span = d.iter().position(alpha).map(|f| (f, d.iter().rposition(alpha).unwrap_or(f)));
            if let Some((first, last)) = span {
                x0 = x0.min(first as i32);
                x1 = x1.max(last as i32);
                y0 = y0.min(y as i32);
                y1 = y as i32;
            }
        }
        // nothing drawn (hidden): keep a 1 px clear window rather than none
        let (x0, y0, cw, ch) = if x1 < 0 { (0, 0, 1, 1) } else { (x0, y0, x1 - x0 + 1, y1 - y0 + 1) };
        self.crop.set((x0, y0));
        self.crop_size.set((cw, ch));
        // the same pixels as on screen (a redraw that changed nothing visible): push() skips
        // the copy to the screen unless the window moved or faded
        self.fresh.set(self.fresh.get() || diff != 0);
        self.push();
    }

    /// Put the last drawn picture on screen at the current fade and slide (no redraw: cheap
    /// enough for every frame of the appear / peek fades).
    fn push(&self) {
        let (x0, y0) = self.crop.get();
        let (cw, ch) = self.crop_size.get();
        let (ox, oy) = self.origin();
        // ease out when coming in, in when going: quick to notice, soft to land
        let a = self.appear.clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - a).powi(3);
        // slide toward the edge it lives on: down into the taskbar, up into the screen's top
        let slide = ((1.0 - e) * APPEAR_SLIDE * self.canvas.scale).round() as i32;
        let oy = if self.taskbar { oy + slide } else { oy - slide };
        let peek = 255.0 + (40.0 - 255.0) * self.peek_k;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (peek * e).round().clamp(0.0, 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let put = (ox + x0, oy + y0, x0, y0, cw, ch, blend.SourceConstantAlpha);
        if !self.fresh.get() && self.pushed.get() == Some(put) {
            return;
        }
        unsafe {
            let screen = GetDC(None);
            let updated = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&POINT { x: ox + x0, y: oy + y0 }),
                Some(&SIZE { cx: cw, cy: ch }),
                Some(self.dib_dc),
                Some(&POINT { x: x0, y: y0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
            self.fresh.set(updated.is_err());
            if updated.is_ok() { self.pushed.set(Some(put)); }
        }
    }

    /// One setting changed, from the settings page or the tray menu.
    fn apply_setting(&mut self, s: panel::Setting) {
        use panel::Setting;
        if self.hk_edit.is_some() && !matches!(s, Setting::Hotkey(_)) {
            self.ask_blur();
        }
        // a choice made, a page changed, a click beside the list: the drop-down list closes
        if !matches!(s, Setting::Menu(_)) {
            self.menu = None;
        }
        match s {
            Setting::Studio(action) => self.studio(action),
            Setting::Menu(id) => self.menu = if self.menu == Some(id) { None } else { Some(id) },
            Setting::MenuClose => {}
            Setting::EyeMood(v) => {
                for which in 0..3 {
                    if which == 1 && !eyes::blinking() {
                        continue;
                    }
                    eyes::set_speed(which, v);
                }
                self.blink_at = Instant::now() + eyes::blink_gap(7);
                self.last_key.clear();
            }
            Setting::DarkLight => {
                // remember the theme being left, then go to the last one of the other kind
                let light = theme::palette().light;
                let (keep, go, fallback) = if light { ("ThemeLight", "ThemeDark", 0) } else { ("ThemeDark", "ThemeLight", 5) };
                reg::set_dword(reg::SETTINGS, keep, theme::theme() as u32);
                let next = reg::get_dword(reg::SETTINGS, go).map_or(fallback, |v| v as usize);
                if self.in_sw {
                    let (x, y, w, h) = panel::sw_dark_switch();
                    self.sw_trans = Some(setwin::Trans::Circle { x: x + w / 2.0, y: y + h / 2.0 });
                }
                self.apply_setting(Setting::Theme(next));
            }
            Setting::Lang(vi) => {
                // the settings window plays the change: a line sweeping across, like the site's
                if self.in_sw && vi != i18n::is_vi() {
                    self.sw_trans = Some(setwin::Trans::Sweep { back: vi });
                }
                i18n::set_vi(vi);
                reg::set_dword(reg::SETTINGS, "Language", vi as u32);
                reg::register_convert_menu(tr("Convert with mig", "Đổi định dạng với mig"));
                self.last_key.clear();
            }
            Setting::Dock(on) => self.switch_dock(DockSwitch::Set(on)),
            Setting::Notif => {
                let on = !self.notif_on.load(Ordering::Relaxed);
                studio::HISTORY.with_borrow_mut(|q| q.clear());
                self.notif_on.store(on, Ordering::Relaxed);
                reg::set_bool("ShowNotifications", on);
            }
            Setting::NotifMode(i) => {
                studio::HISTORY.with_borrow_mut(|q| q.clear());
                self.notif_on.store(i != 2, Ordering::Relaxed);
                reg::set_bool("ShowNotifications", i != 2);
                self.notif_private = i == 1;
                reg::set_bool("NotifPrivate", i == 1);
            }
            Setting::SettingsFolder => controls::show_in_folder(&reg::settings_path().to_string_lossy()),
            Setting::SettingsReset => {
                let owner = self.cap_hwnd().0 as isize;
                std::thread::spawn(move || {
                    use windows::Win32::UI::WindowsAndMessaging::*;
                    let msg = tr(
                        "Restore mig defaults and remove your shortcuts?\n\nChanged preferences will be backed up next to settings.ini. Notes, tasks, alarms, phone pairing and Windows integration are kept. mig will restart.",
                        "Khôi phục cài đặt mặc định và xóa phím tắt đã gán?\n\nmig sẽ sao lưu các tùy chỉnh cạnh settings.ini rồi mở lại. Ghi chú, việc cần làm, báo thức, ghép nối điện thoại và tích hợp Windows được giữ lại."
                    );
                    let answer = unsafe { MessageBoxW(Some(HWND(owner as _)), &windows::core::HSTRING::from(msg),
                        windows::core::w!("mig"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) };
                    if answer == IDYES { events::emit(Event::ResetConfirmed); }
                });
            }
            Setting::SettingsExport => settings_file(self.cap_hwnd().0 as isize, true, false),
            Setting::SettingsBack => {
                if self.sw_back.is_none() {
                    self.sw_back = Some(if self.tab == panel::T_SETTINGS { panel::T_HOME } else { self.tab });
                }
                self.close_settings();
            }
            Setting::SettingsImport => settings_file(self.cap_hwnd().0 as isize, false, false),
            Setting::SettingsMin => {
                if let Some(h) = self.sw_hwnd {
                    // after this click is done with (the button is let go of first)
                    unsafe {
                        let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                    }
                }
            }
            Setting::NotifUnmute => {
                self.notif_muted.clear();
                reg::set_string("NotifMuted", "");
            }
            Setting::Autostart => reg::set_autostart(!reg::autostart()),
            Setting::Capture => {
                self.capture = !self.capture;
                reg::set_bool("ShowInCapture", self.capture);
                set_capture(self.hwnd, self.capture && !self.mirror_private);
            }
            Setting::EyeStyle(i) => {
                eyes::set_style(i);
                self.last_key.clear();
            }
            Setting::EyeBlink(which, speed) => {
                eyes::set_speed(which, speed);
                self.blink_at = Instant::now() + Duration::from_millis(300);
                self.last_key.clear();
            }
            Setting::EyeBounce => {
                eyes::set_bounce(!eyes::bounce());
                self.last_key.clear();
            }
            Setting::EyeColor(i) => {
                eyes::set_color(i);
                self.last_key.clear();
            }
            Setting::Size(i) => {
                let pct = (i as u32).clamp(panel::SIZE_MIN, panel::SIZE_MAX);
                self.ui_scale = pct as f32 / 100.0;
                reg::set_dword(reg::SETTINGS, "UiScale", pct);
                self.place();
            }
            Setting::Minimal => {
                self.minimal = !self.minimal;
                reg::set_bool("Minimal", self.minimal);
            }
            Setting::Liquid(i) => {
                self.liquid_pref = i.min(wave::LEVELS - 1);
                reg::set_dword(reg::SETTINGS, "LiquidLevel", self.liquid_pref as u32);
            }
            Setting::LyricExtra(bit) => {
                self.music.extras ^= bit & 7;
                reg::set_dword(reg::SETTINGS, "LyricExtras", self.music.extras as u32);
            }
            Setting::HomeWide => {
                self.music.home_wide = !self.music.home_wide;
                reg::set_bool("HomeWide", self.music.home_wide);
            }
            Setting::PanelWide(on) => {
                self.music.home_wide = on;
                reg::set_bool("HomeWide", on);
                self.menu = None;
            }
            Setting::Discord => discord::set_on(!discord::on()),
            Setting::DiscordSrc(i) => discord::toggle_source(i as usize),
            Setting::MusicOnly => {
                self.music.only = !self.music.only;
                sys::MUSIC_ONLY.store(self.music.only, Ordering::Relaxed);
                reg::set_bool("MusicOnly", self.music.only);
            }
            Setting::MusicFx(i) => {
                self.music.fx = i.min(fx::COUNT - 1);
                if self.profiles.original.is_none(){reg::set_dword(reg::SETTINGS, "MusicFx", self.music.fx as u32);}
            }
            Setting::FxColor(i) => {
                self.music.color = i.min(1);
                reg::set_dword(reg::SETTINGS, "FxColor", self.music.color as u32);
            }
            Setting::Backdrop(i) => {
                let i = i.min(backdrop::COUNT - 1);
                if i == backdrop::OWN && self.music.file.is_empty() {
                    // no picture yet: pick one first (it is chosen once a file comes back)
                    self.pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Background picture", "Ảnh nền cho island")));
                } else {
                    self.music.backdrop = i;
                    reg::set_dword(reg::SETTINGS, "Backdrop", i as u32);
                }
            }
            Setting::BackdropPick => self.pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Background picture", "Ảnh nền cho island"))),
            Setting::BackdropOwn(j) => {
                if let Some(file) = self.music.files.get(j).cloned() {
                    self.music.file = file;
                    self.music.backdrop = backdrop::OWN;
                    reg::set_string("BackdropFile", &self.music.file);
                    reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::OWN as u32);
                }
            }
            Setting::BackdropDel(j) => {
                let gone = self.music.files.get(j).cloned();
                self.music.files = backdrop::drop_own(j);
                // the one on the island now: the next kept picture, else the plain background
                if self.music.backdrop == backdrop::OWN && gone.as_deref() == Some(self.music.file.as_str()) {
                    match self.music.files.first().cloned() {
                        Some(f) => self.music.file = f,
                        None => {
                            self.music.file.clear();
                            self.music.backdrop = backdrop::NONE;
                            reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::NONE as u32);
                        }
                    }
                    reg::set_string("BackdropFile", &self.music.file);
                }
            }
            Setting::MirrorBg(i) => {
                if i == camera_bg::PICTURE && camera_bg::file().is_empty() {
                    // no picture yet: pick one first (the mode is set once a file comes back)
                    self.mirror_pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Mirror background", "Ảnh nền cho gương")));
                } else {
                    camera_bg::set_mode(i);
                }
            }
            Setting::MirrorPick => self.mirror_pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Mirror background", "Ảnh nền cho gương"))),
            Setting::DragLock => {
                self.drag_lock = !self.drag_lock;
                reg::set_bool("DragLock", self.drag_lock);
            }
            Setting::Align(i) => self.align_to(i),
            Setting::Theme(i) => {
                if self.profiles.original.is_none() && extras::on(1) {reg::set_bool("TimedTheme", false);}
                if self.profiles.original.is_some(){theme::set_theme(i)}else{theme::save_theme(i)}
                self.last_key.clear();
            }
            Setting::Accent(i) => {
                theme::save_accent(i);
                self.last_key.clear();
            }
            Setting::Tone(i) => {
                theme::save_tone(i);
                self.last_key.clear();
            }
            Setting::Skin(i) => {
                theme::save_skin(i);
                self.last_key.clear();
            }
            Setting::Page(p) => {
                self.settings_page = p;
                // a page picked in the sidebar ends a search
                self.set_query.clear();
            }
            Setting::RecRegion(on) => {
                self.rec_prefs.region = on;
                record::save(&self.rec_prefs);
            }
            Setting::WShow(i) => {
                widgets::toggle_shown(i);
                self.w_page = widgets::shown_page(self.w_page);
            }
            Setting::WGal(i) if !widgets::pinnable(i) => {
                widgets::toggle_shown(i);
                self.w_page = widgets::shown_page(self.w_page);
            }
            Setting::WGal(i) => {
                // pinned on the chosen side already: off; else pinned there (as a number at first)
                let left = !self.w_right;
                let here = self.w_pins[i] != widgets::OFF && (widgets::left() & (1 << i) != 0) == left;
                if here {
                    self.w_pins[i] = widgets::OFF;
                } else {
                    if self.w_pins[i] == widgets::OFF {
                        self.w_pins[i] = widgets::NUMBER;
                    }
                    widgets::set_left(i, left);
                }
                widgets::save_pins(&self.w_pins);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::WSide(right) => self.w_right = right,
            Setting::WPinMode(i) => {
                self.w_pins[i] = if self.w_pins[i] == widgets::NUMBER { widgets::ICON } else { widgets::NUMBER };
                widgets::save_pins(&self.w_pins);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::WTab => self.toggle_page(panel::T_WIDGET),
            Setting::WaterGoal(n) => {
                reg::set_string("WaterGoal", &n.clamp(1, widgets::WATER_MAX).to_string());
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::PingTarget(i) => reg::set_string("PingTarget", &i.to_string()),
            Setting::PingAlert(i) => reg::set_string("PingAlert", &ai::PING_ALERTS[i.min(ai::PING_ALERTS.len() - 1)].to_string()),
            Setting::WCity(slot, i) => {
                self.w_cities[slot.min(widgets::CLOCKS - 1)] = i.min(widgets::CITIES.len() - 1);
                widgets::save_cities(&self.w_cities);
            }
            Setting::TimerFocus(m) => {
                self.timer_len.0 = m.clamp(1, panel::TIMER_MAX);
                reg::set_string("TimerFocus", &self.timer_len.0.to_string());
            }
            Setting::TimerBreak(m) => {
                self.timer_len.1 = m.min(panel::TIMER_MAX);
                reg::set_string("TimerBreak", &self.timer_len.1.to_string());
            }
            Setting::ShutdownIn(m) => self.shutdown_in(m.min(24 * 60) as u32),
            Setting::RecFps(i) => {
                self.rec_prefs.fps = i;
                record::save(&self.rec_prefs);
            }
            Setting::RecSys => {
                self.rec_prefs.sys = !self.rec_prefs.sys;
                record::save(&self.rec_prefs);
            }
            Setting::RecMic => {
                self.rec_prefs.mic = !self.rec_prefs.mic;
                record::save(&self.rec_prefs);
            }
            Setting::HoverMode(on) => {
                self.hover_mode = on;
                reg::set_bool("HoverMode", on);
            }
            Setting::SetSize(s) => setwin::set_size(s),
            Setting::SetBg(b) => {
                reg::set_bool("ShellGlass",b==2);
                setwin::set_bg(b.min(setwin::BG_GLASS));
                set_glass(b!=0);
                self.glass=None;
                self.dirty=true;
            }
            Setting::SetGlass(g) => { setwin::set_glass(g); self.dirty = true; }
            Setting::ConvFormat(i) | Setting::ConvSize(i) | Setting::ConvQuality(i) | Setting::ConvMedia(i) | Setting::ConvPdf(i) => {
                if let Some((_, o)) = self.conv.as_mut() {
                    match s {
                        Setting::ConvFormat(_) => o.format = i,
                        Setting::ConvSize(_) => o.size = i,
                        Setting::ConvMedia(_) => o.media = i,
                        Setting::ConvPdf(_) => o.pdf = i,
                        _ => o.quality = i,
                    }
                }
            }
            Setting::Hotkey(slot) => self.edit_hotkey(slot),
            Setting::HotkeyRemove(slot) => {
                keys::unregister(self.hwnd, slot);
                keys::save_hotkey(slot, keys::Hotkey::OFF);
                self.hk_fail = None;
            }
            Setting::AutoRestart => {
                // the watcher exists from the start or not at all: start mig over the new way
                reg::set_bool("AutoRestart", !guard::enabled());
                if guard::restart(self.sw_hwnd.is_some().then_some(self.settings_page)) {
                    self.quit();
                }
            }
            Setting::Tips => tips::set(!tips::enabled()),
            Setting::AutoUpdate => update::set_auto(!update::auto_on()),
            Setting::ShelfRemind => shelf::set_remind(!shelf::remind_on()),
            Setting::FsWindowed | Setting::FsDynamic => {
                let windowed = matches!(s, Setting::FsWindowed);
                let on = if windowed { !fs_windowed() } else { !fs_dynamic() };
                if windowed { set_fs_windowed(on) } else { set_fs_dynamic(on) }
                // checked again at once: shown or hidden the new way
            }
            Setting::OcrGet => ocr::get_vietnamese(),
            Setting::Nap => reg::set_bool("Nap", !nap_on()),
            Setting::FsLineGame => {
                reg::set_bool("FsLineGame", !fs_line_game());
            }
            Setting::FsLine => {
                reg::set_bool("FsLine", !fs_line_on());
            }
            Setting::FsLineApp(i) => {
                if let Some((_, exe, _)) = fs_line_apps().get(i) {
                    fs_line_toggle(exe);
                }
            }
            Setting::VCam => {
                if camera::sharing() { camera::toggle_share(); }
                vcam::toggle();
            }
            Setting::RunAsAdmin => {
                // on: Windows asks (UAC), the elevated mig takes over; off: back to a normal app
                let restart = if admin::wanted() { admin::turn_off() } else { admin::turn_on() };
                if restart {
                    self.quit();
                } else if admin::wanted() != admin::elevated() {
                    self.show(Act::Info {
                        icon: '\u{E7EF}',
                        label: tr("Run as administrator", "Chạy bằng quyền admin").into(),
                        state: tr("Windows didn't allow it", "Windows không cho phép").into(),
                        on: false,
                    });
                }
            }
            Setting::GestureSet(g, i) => keys::set_action(g, i),
            Setting::PhoneAsk => remote::set_ask_first(!remote::ask_first()),
            Setting::ShowPowerMode => reg::set_bool("ShowPowerMode", !reg::get_bool("ShowPowerMode", true)),
            Setting::ControlsReset => {
                reg::set_bool("ShowPowerMode", true);
                self.ctrl_order = std::array::from_fn(|i| i as u8);
                self.ctrl_hidden = 0;
                keys::save_control_order(&self.ctrl_order);
                keys::save_control_hidden(0);
            }
        }
        self.dirty = true;
    }

    fn tray_menu(&mut self) {
        use panel::Setting;
        let notif = self.notif_on.load(Ordering::Relaxed);
        let mons = monitors::list();
        let st = tray::MenuState { hidden: self.user_hidden, notif, autostart: reg::autostart(),
            taskbar: self.taskbar,
            capture: self.capture,
            monitors: monitors::menu_items(&mons),
            eye_style: eyes::style(),
            eye_color: eyes::color(),
            fs_apps: fs_menu_apps(&self.fs_show, &self.fs_seen).iter().map(|e| (exe_label(e), self.fs_show.contains(e))).collect(),
            fs_windowed: fs_windowed(),
            fs_dynamic: fs_dynamic(),
            glass: glass_on(),
            discord: discord::on(),
        };
        let fs_apps = fs_menu_apps(&self.fs_show, &self.fs_seen);
        match tray::menu(self.hwnd, &st) {
            cmd if (tray::CMD_FS_APP..tray::CMD_FS_APP + fs_apps.len()).contains(&cmd) => {
                let exe = &fs_apps[cmd - tray::CMD_FS_APP];
                if self.fs_show.contains(exe) {
                    self.fs_show.retain(|e| e != exe);
                } else {
                    self.fs_show.push(exe.clone());
                }
                reg::set_string("FsShowApps", &self.fs_show.join("\n"));
                // seen again at the next check: hidden or shown at once
            }
            tray::CMD_TOGGLE => self.user_hidden = !self.user_hidden,
            // always a way in, even when no click on the island opens it any more
            tray::CMD_SETTINGS => {
                self.open_settings(None);
            }
            tray::CMD_SEND => self.send_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to send to the phone", "Chọn file gửi sang điện thoại"))),
            tray::CMD_NOTIF => self.apply_setting(Setting::Notif),
            tray::CMD_LANG_EN => self.apply_setting(Setting::Lang(false)),
            tray::CMD_LANG_VI => self.apply_setting(Setting::Lang(true)),
            tray::CMD_AUTOSTART => self.apply_setting(Setting::Autostart),
            tray::CMD_TASKBAR => self.apply_setting(Setting::Dock(!self.taskbar)),
            tray::CMD_CAPTURE => self.apply_setting(Setting::Capture),
            tray::CMD_FS_WINDOWED => self.apply_setting(Setting::FsWindowed),
            tray::CMD_FS_DYNAMIC => self.apply_setting(Setting::FsDynamic),
            tray::CMD_DISCORD => discord::set_on(!discord::on()),
            tray::CMD_GLASS => {
                set_glass(!glass_on());
                setwin::set_bg(if glass_on() { setwin::BG_GLASS } else { 0 });
                self.glass = None;
                self.dirty = true;
            }
            cmd if (tray::CMD_EYE_STYLE..tray::CMD_EYE_STYLE + eyes::STYLES).contains(&cmd) => {
                self.apply_setting(Setting::EyeStyle(cmd - tray::CMD_EYE_STYLE))
            }
            cmd if (tray::CMD_EYE_COLOR..=tray::CMD_EYE_COLOR + eyes::CUSTOM).contains(&cmd) => {
                self.apply_setting(Setting::EyeColor(cmd - tray::CMD_EYE_COLOR))
            }
            tray::CMD_QUIT => self.quit(),
            cmd if cmd >= tray::CMD_MON && cmd < tray::CMD_MON + mons.len() => {
                let m = &mons[cmd - tray::CMD_MON];
                // the primary is saved as 0 so the island follows it if the primary changes
                monitors::choose(if m.primary { 0 } else { m.num });
                self.open = false;
                self.place();
            }
            _ => {}
        }
        self.dirty = true;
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
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -1,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let out = match CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) => {
                let old = SelectObject(mem, bmp.into());
                let ok = BitBlt(mem, 0, 0, w, 1, Some(screen), x0, y, SRCCOPY).is_ok();
                let px = std::slice::from_raw_parts(bits as *const u8, w as usize * 4);
                let row = px.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect();
                SelectObject(mem, old);
                let _ = DeleteObject(bmp.into());
                ok.then_some(row)
            }
            Err(_) => None,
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
fn draw_dots(c: &mut Canvas, info: &SysInfo, right: f32, cy: f32, a: f32) {
    let mut x = right;
    for (on, col) in [(info.cam, CAM_GREEN), (info.mic, MIC_ORANGE)] {
        if on {
            c.circle(x, cy, 3.5, col, a);
            x -= 12.0;
        }
    }
}

/// What the collapsed island shows besides the clock and music bars.
struct PillOpts<'a> {
    /// idle eyes (None: turned off, or music playing)
    eyes: Option<Eyes>,
    /// cursor resting on it with media around: show ⏮ ⏯ ⏭
    ctrl: bool,
    hover: Option<Hit>,
    /// taskbar mode while playing: the lyric line (or title) to show with the cover
    line: Option<&'a str>,
    /// the lyric line before it, still rolling away, and how far the roll has gone (0..1)
    roll: Option<(&'a str, f32)>,
    /// karaoke: how much of the line is sung (1.0 when it is a title, not a lyric)
    kara: f32,
    /// beside the lyric: the time and temperature, and the weather icon
    side: Option<(&'a str, Option<char>)>,
    /// the album art's color, for the bars (while the liquid edge shows)
    accent: Option<Rgb>,
    /// Pomodoro: seconds left and whether it is a focus (not a break) round
    timer: Option<(u64, bool)>,
    /// seconds until the shutdown mig set (shown, in red, when no Pomodoro runs)
    shutdown: Option<u64>,
    /// the Widget tab's pinned items: the first `pins_left` at the left end, the rest at the right
    pins: &'a [widgets::Pinned],
    pins_left: usize,
    /// minimal notch: the idle eyes alone, no clock
    minimal: bool,
}

pub const TIMER_FOCUS: Rgb = [255, 159, 10];

fn draw_pill(c: &mut Canvas, info: &SysInfo, (x, y, w, h): (f32, f32, f32, f32), a: f32, t: f32, o: &PillOpts, hits: &mut Hits) {
    let cy = y + h / 2.0;
    let dots = (info.mic as u8 + info.cam as u8) as f32;
    draw_dots(c, info, x + w - 16.0, cy, a);
    // the pinned widgets: some at the left end, the rest at the right end before the mic /
    // camera dots; what the island shows goes between them
    let (lp, rp) = o.pins.split_at(o.pins_left.min(o.pins.len()));
    let right = x + w - dots * DOT_W - widgets::pins_width(c, rp); // content area ends here
    widgets::draw_pins(c, rp, lp.len(), right, (y, h), a, hits);
    let x = if lp.is_empty() {
        x
    } else {
        widgets::draw_pins(c, lp, 0, x + 14.0, (y, h), a, hits);
        x + widgets::pins_width(c, lp)
    };
    // the cursor on a pinned item: its name and value in full where the clock or lyric was
    if let Some(Hit::Pin(i)) = o.hover {
        if let Some((_, tip)) = o.pins.get(i) {
            let t = c.fit(tip, 12.5, right - x - 28.0);
            c.text(&t, (x + right) / 2.0, cy, 12.5, 0.5, 0.5, WHITE, a);
            return;
        }
    }
    // the clock, or the Pomodoro countdown while one runs, or the time left before the shutdown
    let (clock, clock_col) = match (o.timer, o.shutdown) {
        (Some((left, focus)), _) => (mmss(left as f64), if focus { TIMER_FOCUS } else { GREEN }),
        (None, Some(left)) => (mmss(left as f64), RED),
        (None, None) => (info.clock.clone(), WHITE),
    };
    let bars = |c: &mut Canvas, bx0: f32| {
        for k in 0..4 {
            let amp = (t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5;
            let bh = 4.0 + 10.0 * amp;
            c.rrect(bx0 + k as f32 * 5.5, cy - bh / 2.0, 3.0, bh, 1.5, o.accent.unwrap_or(GREEN), a);
        }
    };
    if o.ctrl {
        // hover: media buttons right on the island
        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // the wide taskbar pill keeps its cover on the left, so nothing jumps under the cursor
        if right - x > 250.0 {
            if let Some(px) = info.media.as_ref().and_then(|m| m.cover.as_ref()) {
                c.cover(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
            }
        }
        let mid = (x + right) / 2.0;
        for (cmd, bx) in [(MediaCmd::Prev, mid - 42.0), (MediaCmd::Toggle, mid), (MediaCmd::Next, mid + 42.0)] {
            if o.hover == Some(Hit::Media(cmd)) {
                c.circle(bx, cy, 14.0, WHITE, a * 0.16);
            }
            icon(c, cmd, playing, bx, cy, a, 0.72);
            hits.add(bx - 20.0, y, 40.0, h, Hit::Media(cmd));
        }
        return;
    }
    match info.media.as_ref().filter(|m| m.playing) {
        Some(m) if o.line.is_some() => {
            // taskbar: cover, the current lyric line, bars
            let tx = if let Some(px) = &m.cover {
                c.cover(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
                x + 42.0
            } else {
                c.rrect(x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, GREEN, a * 0.18);
                if !c.icon('\u{EC4F}', x + 21.0, cy, 12.0, GREEN, a) {
                    c.circle(x + 21.0, cy, 3.0, GREEN, a);
                }
                x + 42.0
            };
            // the eyes sit between the lyric and the bars, the time and temperature before them
            let eyes_w = if o.eyes.is_some() { 30.0 } else { 0.0 };
            let mut room = right - 44.0 - tx - eyes_w;
            if let Some(e) = o.eyes {
                {studio::POINT.set(Some((right - 58.0,cy))); eyes::draw(c, e, right - 58.0, cy, a)};
            }
            if let Some((s, ic)) = o.side {
                // "21:12  9°": the time, then the weather icon and the temperature
                let mut sx = right - 44.0 - eyes_w - 4.0;
                let (time, temp) = s.split_once("  ").unwrap_or((s, ""));
                if !temp.is_empty() {
                    c.text(temp, sx, cy, 12.5, 1.0, 0.5, WHITE, a * 0.9);
                    sx -= c.text_width(temp, 12.5) + 3.0;
                    if let Some(ic) = ic {
                        c.icon(ic, sx - 7.0, cy, 12.0, [255, 205, 110], a);
                        sx -= 14.0;
                    }
                    sx -= 8.0;
                }
                c.text(time, sx, cy, 12.5, 1.0, 0.5, WHITE, a * 0.9);
                let tw = c.text_width(time, 12.5);
                room -= (right - 44.0 - eyes_w - 4.0) - (sx - tw) + 10.0;
            }
            let line = c.fit(o.line.unwrap_or_default(), 13.0, room);
            match o.roll {
                // the old line drifts up and out, the new one rises from below
                Some((old, p)) => {
                    let old = c.fit(old, 13.0, room);
                    c.text(&old, tx, cy - 10.0 * p, 13.0, 0.0, 0.5, WHITE, a * (1.0 - p) * (1.0 - p));
                    c.text_sweep(&line, tx, cy + 10.0 * (1.0 - p), 13.0, 0.0, 0.5, (WHITE, a * p * 0.42), (WHITE, a * p), o.kara);
                }
                // karaoke: the sung part bright, the rest dim
                None => c.text_sweep(&line, tx, cy, 13.0, 0.0, 0.5, (WHITE, a * 0.42), (WHITE, a), o.kara),
            }
            bars(c, right - 36.0);
        }
        Some(_) => {
            // music: the eyes, the clock beside them, the bars on the right
            match o.eyes {
                Some(e) => {
                    {studio::POINT.set(Some((x + 30.0,cy))); eyes::draw(c, e, x + 30.0, cy, a)};
                    c.text(&clock, x + 52.0, cy, 14.0, 0.0, 0.5, clock_col, a);
                }
                None => c.text(&clock, x + 20.0, cy, 14.0, 0.0, 0.5, clock_col, a),
            }
            bars(c, right - 38.0);
        }
        None => match o.eyes {
            // idle: the eyes on the left, the clock beside them
            Some(e) if o.minimal && o.timer.is_none() && o.shutdown.is_none() => {studio::POINT.set(Some(((x + right) / 2.0,cy))); eyes::draw(c, e, (x + right) / 2.0, cy, a)},
            Some(e) => {
                {studio::POINT.set(Some((x + 30.0,cy))); eyes::draw(c, e, x + 30.0, cy, a)};
                c.text(&clock, (x + 48.0 + right - 8.0) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a);
            }
            None => c.text(&clock, (x + right) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a),
        },
    }
}

/// The phone question's Decline and Accept buttons, at the right end of the island.
/// While the closed island is pulled away from its edge: what letting go will do, and a bar
/// filling up toward moving it to the other edge.
fn draw_pull_hint(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), a: f32, pull: f32, taskbar: bool) {
    let cy = y + h / 2.0;
    let k = (pull / DOCK_PULL).min(1.0);
    let dock = k >= 1.0;
    let text = match (dock, taskbar) {
        (false, _) => tr("Let go to open", "Thả để mở"),
        (true, false) => tr("Let go: move to the taskbar", "Thả để xuống thanh tác vụ"),
        (true, true) => tr("Let go: move to the top", "Thả để lên mép trên"),
    };
    // an arrow pointing where it goes, the text beside it
    let col = if dock { GREEN } else { WHITE };
    let arrow = if taskbar { '\u{E74A}' } else { '\u{E74B}' }; // up / down
    let shown = c.fit(text, 12.5, w - 64.0);
    let tw = c.text_width(&shown, 12.5);
    let x0 = x + (w - tw - 22.0) / 2.0;
    if !c.icon(arrow, x0 + 7.0, cy - 2.0, 13.0, col, a) {
        c.circle(x0 + 7.0, cy - 2.0, 3.0, col, a);
    }
    c.text(&shown, x0 + 22.0, cy - 2.0, 12.5, 0.0, 0.5, col, a);
    // the bar along the bottom fills up to the point where it moves
    let (bx, bw, by) = (x + 24.0, w - 48.0, y + h - 6.0);
    c.rrect(bx, by, bw, 2.5, 1.25, WHITE, a * 0.15);
    c.rrect(bx, by, (bw * k).max(2.5), 2.5, 1.25, col, a * 0.9);
}

/// The ringing alarm's Snooze and Stop buttons, at the right end of the island.
fn alarm_buttons((x, y, w, h): (f32, f32, f32, f32)) -> [(bool, (f32, f32, f32, f32)); 2] {
    let bh = 34.0;
    let by = y + (h - bh) / 2.0;
    let (stop_w, snooze_w) = (64.0, 92.0);
    let stop_x = x + w - 16.0 - stop_w;
    [(true, (stop_x - 8.0 - snooze_w, by, snooze_w, bh)), (false, (stop_x, by, stop_w, bh))]
}

/// A small copy of a top-down BGRA screen grab, at most `max` px a side, as opaque RGBA (nearest).
fn thumb(w: u32, h: u32, bgra: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let k = (w.max(h) as f32 / max as f32).max(1.0);
    let (pw, ph) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        for x in 0..pw {
            let i = (((y as f32 * k) as u32).min(h - 1) * w + ((x as f32 * k) as u32).min(w - 1)) as usize * 4;
            out.extend_from_slice(&[bgra[i + 2], bgra[i + 1], bgra[i], 255]);
        }
    }
    (pw, ph, out)
}

/// A QR card's buttons, right to left: Close, Copy, then Open for a web link (0 Open, 1 Copy, 2 Close).
fn qr_buttons((x, y, w, h): (f32, f32, f32, f32), link: bool) -> Vec<(u8, (f32, f32, f32, f32))> {
    let (bh, bw) = (28.0, 54.0);
    let by = y + (h - bh) / 2.0;
    let ids: &[u8] = if link { &[0, 1, 2] } else { &[1, 2] };
    let n = ids.len() as f32;
    ids.iter().enumerate().map(|(i, &b)| (b, (x + w - 10.0 - (n - i as f32) * (bw + 6.0) + 6.0, by, bw, bh))).collect()
}

fn offer_buttons((x, y, w, h): (f32, f32, f32, f32)) -> [(bool, (f32, f32, f32, f32)); 2] {
    let bh = 28.0;
    let by = y + (h - bh) / 2.0;
    let yes_w = 58.0;
    let no_w = 68.0;
    let yes_x = x + w - 10.0 - yes_w;
    [(false, (yes_x - 6.0 - no_w, by, no_w, bh)), (true, (yes_x, by, yes_w, bh))]
}

/// The drop targets: a title line (an arrow bobbing toward the tiles, how many files), then a
/// tile per target. The tiles pop in one after another; the one under the pointer swells,
/// fills with its color and lifts its icon; the rest breathe softly at their edges.
fn draw_drop(c: &mut Canvas, n: usize, first: &str, zones: &[(u8, f32)], t: f32, rect: (f32, f32, f32, f32), a: f32) {
    let (x, y, w, _) = rect;
    // ease out with a little overshoot: things land with a bounce
    let back = |p: f32| {
        let p = p.clamp(0.0, 1.0) - 1.0;
        1.0 + p * p * (2.7 * p + 1.7)
    };
    // the title
    let bob = (t * 5.0).sin() * 2.0;
    c.icon('\u{E896}', x + 26.0, y + 19.0 + bob, 13.0, WHITE, a * 0.9);
    let what = if n == 1 { first.to_string() } else { format!("{n} {}", tr("files", "tệp")) };
    let title = tr("Drop to…", "Thả vào…");
    c.text(title, x + 40.0, y + 19.0, 13.0, 0.0, 0.5, WHITE, a);
    let tx = x + 40.0 + c.text_width(title, 13.0) + 8.0;
    let what = c.fit(&what, 12.0, x + w - 18.0 - tx);
    c.text(&what, x + w - 18.0, y + 19.0, 12.0, 1.0, 0.5, WHITE, a * 0.55);
    for (i, (&(zone, g), (bx, by, bw, bh))) in zones.iter().zip(drop_tiles(rect, zones.len())).enumerate() {
        // popping in, one after another
        let pop = back((t - 0.05 - i as f32 * 0.06) / 0.32);
        if pop <= 0.0 {
            continue;
        }
        let (icon, label, col): (char, &str, Rgb) = match zone {
            DROP_PHONE => ('\u{E8EA}', tr("Send to phone", "Gửi điện thoại"), [10, 132, 255]),
            DROP_ZIP => ('\u{E7B8}', tr("Make ZIP","Nén ZIP"), [70,204,148]),
            DROP_CONVERT => ('\u{E8AB}', tr("Convert", "Đổi định dạng"), [175, 82, 222]),
            _ => ('\u{E8B7}', tr("Keep on shelf", "Cất vào Kệ file"), [255, 159, 10]),
        };
        // the tile swells a little when lit, and grows from its middle as it pops in
        let grow = 3.0 * g;
        let sk = 0.6 + 0.4 * pop;
        let (cw, ch) = ((bw + 2.0 * grow) * sk, (bh + 2.0 * grow) * sk);
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        let (rx, ry) = (cx - cw / 2.0, cy - ch / 2.0);
        let ta = a * pop.min(1.0);
        c.rrect(rx, ry, cw, ch, 16.0, WHITE, ta * (0.06 * (1.0 - g)));
        c.rrect(rx, ry, cw, ch, 16.0, col, ta * (0.10 + 0.55 * g));
        // the edge: breathing while waiting, solid in the tile's color when lit
        let breathe = 0.16 + 0.10 * (t * 3.2 + i as f32 * 0.9).sin();
        if let Some(p) = draw::rrect_path(rx + 0.75, ry + 0.75, cw - 1.5, ch - 1.5, 15.5) {
            c.stroke(&p, 1.5, WHITE, ta * breathe * (1.0 - g));
            c.stroke(&p, 1.5, col, ta * g);
        }
        // the icon lifts and grows, then the label
        let iy = cy - 9.0 - 4.0 * g + (t * 4.0 + i as f32).sin() * 1.2 * g;
        if !c.icon(icon, cx, iy, 20.0 + 6.0 * g, WHITE, ta) {
            c.circle(cx, iy, 6.0, WHITE, ta);
        }
        let label = c.fit(label, 12.0, cw - 12.0);
        c.text(&label, cx, cy + 18.0, 12.0, 0.5, 0.5, WHITE, ta * (0.75 + 0.25 * g));
    }
}

fn draw_act(c: &mut Canvas, act: &Act, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let cy = y + h / 2.0;
    let right = x + w - 20.0;
    match act {
        Act::Volume { level, muted } => {
            speaker(c, x + 26.0, cy, *muted, a);
            let (bx, bw) = (x + 50.0, w - 50.0 - 62.0);
            c.rrect(bx, cy - 3.0, bw, 6.0, 3.0, WHITE, a * 0.2);
            let fill = if *muted { 0.0 } else { *level };
            if fill > 0.0 {
                c.rrect(bx, cy - 3.0, (bw * fill).max(6.0), 6.0, 3.0, WHITE, a);
            }
            let txt = if *muted { tr("Muted", "Tắt").to_string() } else { format!("{}", (level * 100.0).round() as u32) };
            c.text(&txt, right, cy, 13.0, 1.0, 0.5, WHITE, a * 0.8);
        }
        Act::Device { usb, name, state, on } => {
            if *usb {
                usb_icon(c, x + 26.0, cy, a);
            } else {
                headphones(c, x + 26.0, cy, a);
            }
            let sw = c.text_width(state, 12.0);
            let name = c.fit(name, 13.0, w - 48.0 - sw - 34.0);
            c.text(&name, x + 48.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Power { charging, percent } => {
            battery(c, x + 30.0, cy, *percent as f32 / 100.0, *charging, a);
            let label = if *charging { tr("Charging", "Đang sạc") } else { tr("Unplugged", "Đã rút sạc") };
            c.text(label, x + 54.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            let col = if *charging { GREEN } else { WHITE };
            c.text(&format!("{percent}%"), right, cy, 14.0, 1.0, 0.5, col, a);
        }
        Act::Key { badge, label, state, on } => {
            let bw = c.text_width(badge, 13.0).max(12.0) + 12.0;
            c.rrect(x + 16.0, cy - 11.0, bw, 22.0, 6.0, if *on { GREEN } else { WHITE }, a * if *on { 0.9 } else { 0.2 });
            c.text(badge, x + 16.0 + bw / 2.0, cy, 13.0, 0.5, 0.5, if *on { BLACK } else { WHITE }, a);
            c.text(label, x + 24.0 + bw, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Alarm { label, time } => {
            // hard to miss: a big pulsing clock, the time large, the name under it; Snooze and
            // Stop are drawn (and hit) by the caller on the right
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 3_600_000) as f32 / 1000.0);
            let p = 0.5 + 0.5 * (t * 5.0).sin();
            let wave = (t * 1.2).fract();
            let (ix, r) = (x + 40.0, 21.0);
            c.circle(ix, cy, r + 7.0 * wave, TIMER_FOCUS, a * 0.35 * (1.0 - wave));
            c.circle(ix, cy, r, TIMER_FOCUS, a * (0.22 + 0.18 * p));
            // the clock shakes a little, like a ringing bell
            let shake = (t * 38.0).sin() * 1.6;
            if !c.icon(remind::IC_ALARM, ix + shake, cy, 21.0, TIMER_FOCUS, a) {
                c.circle(ix, cy, 6.0, TIMER_FOCUS, a);
            }
            let room = alarm_buttons((x, y, w, h))[0].1.0 - 12.0 - (x + 74.0);
            c.text(time, x + 74.0, cy - 9.0, 24.0, 0.0, 0.5, WHITE, a);
            let name = c.fit(label, 12.5, room);
            c.text(&name, x + 74.0, cy + 16.0, 12.5, 0.0, 0.5, WHITE, a * 0.65);
        }
        Act::Clip { name, info, thumb, .. } => {
            // the video's frame on the left with a play mark, what it is, the folder button on the right
            let (tw, th) = CLIP_BOX;
            let (tx, ty) = (x + 12.0, cy - th / 2.0);
            match thumb {
                Some(px) => c.image_wh(px, CLIP_PX.0, CLIP_PX.1, tx, ty, tw, th, 10.0, a),
                None => {
                    c.rrect(tx, ty, tw, th, 10.0, WHITE, a * 0.10);
                    let _ = c.icon(IC_VIDEO, tx + tw / 2.0, cy, 20.0, WHITE, a * 0.45);
                }
            }
            if thumb.is_some() {
                c.circle(tx + tw / 2.0, cy, 14.0, BLACK, a * 0.45);
                if !c.icon('\u{E768}', tx + tw / 2.0 + 1.0, cy, 13.0, WHITE, a) {
                    c.circle(tx + tw / 2.0, cy, 4.0, WHITE, a);
                }
            }
            let (fx, _, fr) = clip_folder_btn((x, y, w, h));
            let lx = tx + tw + 14.0;
            let room = fx - fr - 12.0 - lx;
            c.circle(lx + 5.0, cy - 13.0, 4.0, GREEN, a);
            c.text(tr("Recording saved", "Đã quay xong"), lx + 15.0, cy - 13.0, 14.0, 0.0, 0.5, WHITE, a);
            let shown = c.fit(name, 12.0, room);
            c.text(&shown, lx, cy + 6.0, 12.0, 0.0, 0.5, WHITE, a * 0.75);
            let info = c.fit(info, 11.5, room);
            c.text(&info, lx, cy + 23.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
        }
        Act::Voice { secs } => {
            // a red mic, "Voice note", bars that follow the voice, the time; a click stops it
            c.circle(x + 26.0, cy, 13.0, RED, a * 0.25);
            if !c.icon('\u{E720}', x + 26.0, cy, 13.0, RED, a) {
                c.circle(x + 26.0, cy, 5.0, RED, a);
            }
            c.text(tr("Recording voice", "Đang ghi âm"), x + 48.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            let lv = voice::level();
            let bx = right - 52.0 - 5.0 * 5.0;
            for i in 0..5 {
                let wob = [0.55, 0.85, 1.0, 0.75, 0.5][i];
                let bh = 3.0 + 14.0 * (lv * wob).min(1.0);
                c.rrect(bx + i as f32 * 5.0, cy - bh / 2.0, 3.0, bh, 1.5, RED, a * 0.9);
            }
            c.text(&format!("{}:{:02}", secs / 60, secs % 60), right, cy, 13.0, 1.0, 0.5, RED, a);
        }
        Act::Rec { secs } => {
            // red dot, "Recording", the time; a click stops it
            c.circle(x + 26.0, cy, 9.0, RED, a * 0.3);
            c.circle(x + 26.0, cy, 5.5, RED, a);
            c.text(record::label(), x + 44.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(&format!("{}:{:02}", secs / 60, secs % 60), right, cy, 13.0, 1.0, 0.5, RED, a);
        }
        Act::Progress { kind, name, pct, detail, done, .. } => {
            // an arrow down (download) or two sheets (copy), green with a check when done
            let (ix, col) = (x + 26.0, if *done { GREEN } else { BLUE });
            c.circle(ix, cy, 14.0, col, a * 0.22);
            let glyph = if *done {
                '\u{E73E}'
            } else {
                match *kind {
                    progress::DOWNLOAD => '\u{E896}',
                    progress::MOVE => '\u{E8DE}',
                    progress::DELETE => '\u{E74D}',
                    progress::COPY => '\u{E8C8}',
                    _ => '\u{E8B7}',
                }
            };
            if !c.icon(glyph, ix, cy, 14.0, col, a) {
                c.circle(ix, cy, 4.0, col, a);
            }
            let compact=h<40.;
            let tx=x+47.;
            let name=c.fit(name,13.,(right-tx-49.).max(8.));
            let stats=c.fit(detail,if compact{10.}else{11.5},(right-tx-42.).max(8.));
            c.text(&name,tx,cy-if compact{7.}else{9.},13.,0.,0.5,WHITE,a);
            c.text(&stats,tx,cy+if compact{5.}else{7.},if compact{10.}else{11.5},0.,0.5,WHITE,a*0.70);
            let label=pct.map(|p|format!("{:.0}%",(100.*p).min(if *done{100.}else{99.}))).unwrap_or_else(||"…".into());
            c.text(&label,right,cy-1.,13.,1.,0.5,WHITE,a*0.88);
            let (bx,bw,by)=(x+18.,(w-36.).max(1.),y+h-4.);
            let col=if *done{GREEN}else{[65,217,198]};
            c.rrect(bx, by, bw, 3.0, 1.5, WHITE, a * 0.15);
            match pct {
                Some(p) => c.rrect(bx, by, (bw * p.clamp(0.0, 1.0)).max(3.0), 3.0, 1.5, col, a),
                None => {
                    static ORIGIN:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
                    let t=if sys::reduce_motion(){0.7}else{ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f32()};
                    let seg = bw * 0.28;
                    let s = (t * 0.7).fract() * (bw + seg) - seg;
                    let (l, r) = (s.max(0.0), (s + seg).min(bw));
                    if r > l {
                        c.rrect(bx + l, by, r - l, 3.0, 1.5, col, a);
                    }
                }
            }
        }
        Act::Offer { name, count, size, .. } => {
            // phone icon, what it wants to send; the buttons are drawn (and hit) by the caller
            c.circle(x + 26.0, cy, 15.0, BLUE, a * 0.25);
            if !c.icon('\u{E8EA}', x + 26.0, cy, 15.0, BLUE, a) {
                c.circle(x + 26.0, cy, 5.0, BLUE, a);
            }
            let room = offer_buttons((x, y, w, h))[0].1.0 - 10.0 - (x + 50.0);
            let more = if *count > 1 { format!(" +{}", count - 1) } else { String::new() };
            let mw = c.text_width(&more, 13.0);
            let shown = c.fit(name, 13.0, room - mw);
            c.text(&format!("{shown}{more}"), x + 50.0, cy - 8.0, 13.0, 0.0, 0.5, WHITE, a);
            let sub = format!("{} · {}", tr("From your phone", "Từ điện thoại"), panel::size_text(*size));
            let sub = c.fit(&sub, 11.0, room);
            c.text(&sub, x + 50.0, cy + 9.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        }
        Act::Qr { text, link, pic, ocr } => {
            // the area that was read (fit in a square), what it says; the buttons are drawn (and hit) by the caller
            let s = (h - 12.0).min(52.0);
            c.rrect(x + 10.0, cy - s / 2.0, s, s, 8.0, WHITE, a * 0.10);
            match pic {
                Some((pw, ph, px)) => {
                    let k = s / (*pw).max(*ph) as f32;
                    let (dw, dh) = (*pw as f32 * k, *ph as f32 * k);
                    c.image_wh(px, *pw, *ph, x + 10.0 + (s - dw) / 2.0, cy - dh / 2.0, dw, dh, 6.0, a);
                }
                None => { let _ = c.icon('\u{ED14}', x + 10.0 + s / 2.0, cy, s * 0.4, WHITE, a * 0.6); }
            }
            let tx = x + 20.0 + s;
            let room = qr_buttons((x, y, w, h), *link)[0].1.0 - 10.0 - tx;
            let head = if *ocr { tr("Text in the copied picture", "Chữ trong ảnh vừa copy") } else if *link { tr("Link in the QR code", "Link trong mã QR") } else { tr("QR code", "Mã QR") };
            c.text(&c.fit(head, 11.0, room), tx, cy - 8.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
            let first = text.trim().lines().next().unwrap_or_default();
            c.text(&c.fit(first, 13.0, room), tx, cy + 8.0, 13.0, 0.0, 0.5, WHITE, a);
        }
        Act::Drop { n, first, zones, t } => draw_drop(c, *n, first, zones, *t, (x, y, w, h), a),
        Act::Info { icon, label, state, on } => {
            if !c.icon(*icon, x + 28.0, cy, 17.0, WHITE, a) {
                c.circle(x + 28.0, cy, 5.0, WHITE, a);
            }
            let sw = c.text_width(state, 12.0);
            let label = c.fit(label, 13.0, w - 54.0 - sw - 30.0);
            c.text(&label, x + 54.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Notif { app, title, body, icon, count, .. } if h < 50.0 => {
            // one line (taskbar mode): app badge, title, then as much of the body as fits
            let ax = x + 22.0;
            app_badge(c, app, icon.as_deref(), ax, cy, 11.0, 12.0, a);
            count_dot(c, *count, ax + 9.0, cy - 8.0, a);
            let tx = x + 42.0;
            let end = x + w - 40.0; // the mute button sits at the end
            let title = c.fit(if title.is_empty() { app } else { title }, 13.0, (end - tx) * 0.55);
            c.text(&title, tx, cy, 13.0, 0.0, 0.5, WHITE, a);
            let bx = tx + c.text_width(&title, 13.0) + 8.0;
            let body = c.fit(body, 12.0, end - bx);
            c.text(&body, bx, cy, 12.0, 0.0, 0.5, WHITE, a * 0.6);
        }
        Act::Notif { app, title, body, icon, count, .. } => {
            let (ax, acy) = (x + 34.0, cy);
            app_badge(c, app, icon.as_deref(), ax, acy, 18.0, 17.0, a);
            count_dot(c, *count, ax + 15.0, acy - 14.0, a);
            let tx = x + 62.0;
            let tw = x + w - 48.0 - tx;
            let app_txt = c.fit(app, 11.0, tw);
            let title = c.fit(title, 14.0, tw);
            let body = c.fit(body, 12.0, tw);
            c.text(&app_txt, tx, y + 13.0, 11.0, 0.0, 0.0, WHITE, a * 0.5);
            c.text(&title, tx, y + 28.0, 14.0, 0.0, 0.0, WHITE, a);
            c.text(&body, tx, y + 48.0, 12.0, 0.0, 0.0, WHITE, a * 0.7);
        }
    }
}

fn app_color(app: &str) -> Rgb {
    const PALETTE: [Rgb; 6] = [[88, 101, 242], [0, 132, 255], [52, 199, 89], [255, 149, 0], [255, 55, 95], [175, 82, 222]];
    let h = app.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[h as usize % PALETTE.len()]
}

fn speaker(c: &mut Canvas, x: f32, y: f32, muted: bool, a: f32) {
    c.rrect(x - 9.0, y - 4.0, 5.0, 8.0, 1.0, WHITE, a);
    c.poly(&[(x - 5.0, y - 4.0), (x + 2.0, y - 9.0), (x + 2.0, y + 9.0), (x - 5.0, y + 4.0)], WHITE, a);
    if muted {
        c.poly(&[(x + 4.0, y - 9.0), (x + 6.5, y - 9.0), (x - 6.0, y + 9.5), (x - 8.5, y + 9.5)], RED, a);
    } else {
        c.rrect(x + 5.0, y - 3.0, 2.0, 6.0, 1.0, WHITE, a * 0.8);
        c.rrect(x + 9.0, y - 6.0, 2.0, 12.0, 1.0, WHITE, a * 0.6);
    }
}

fn headphones(c: &mut Canvas, x: f32, y: f32, a: f32) {
    let (cy, ro, ri) = (y + 1.0, 9.5, 7.5);
    let mut pts = Vec::new();
    for i in 0..=12 {
        let th = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        pts.push((x + ro * th.cos(), cy + ro * th.sin()));
    }
    for i in (0..=12).rev() {
        let th = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        pts.push((x + ri * th.cos(), cy + ri * th.sin()));
    }
    c.poly(&pts, WHITE, a);
    c.rrect(x - 10.0, cy - 1.0, 5.0, 9.0, 2.0, WHITE, a);
    c.rrect(x + 5.0, cy - 1.0, 5.0, 9.0, 2.0, WHITE, a);
}

fn usb_icon(c: &mut Canvas, x: f32, y: f32, a: f32) {
    c.rrect(x - 4.5, y - 10.0, 9.0, 7.0, 1.0, WHITE, a * 0.7);
    c.rrect(x - 7.0, y - 3.0, 14.0, 13.0, 3.0, WHITE, a);
}

fn battery(c: &mut Canvas, x: f32, y: f32, frac: f32, charging: bool, a: f32) {
    c.rrect(x - 14.0, y - 7.0, 26.0, 14.0, 4.0, WHITE, a * 0.35);
    c.rrect(x + 13.0, y - 2.5, 2.0, 5.0, 1.0, WHITE, a * 0.35);
    let col = if charging { GREEN } else { WHITE };
    c.rrect(x - 12.0, y - 5.0, (22.0 * frac.clamp(0.0, 1.0)).max(3.0), 10.0, 2.5, col, a);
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

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn icon(c: &mut Canvas, cmd: MediaCmd, playing: bool, x: f32, y: f32, a: f32, k: f32) {
    let p = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    match cmd {
        MediaCmd::Toggle if playing => {
            c.rrect(x - 7.0 * k, y - 9.0 * k, 5.0 * k, 18.0 * k, 1.5 * k, WHITE, a);
            c.rrect(x + 2.0 * k, y - 9.0 * k, 5.0 * k, 18.0 * k, 1.5 * k, WHITE, a);
        }
        MediaCmd::Toggle => c.poly(&[p(-6.0, -10.0), p(-6.0, 10.0), p(10.0, 0.0)], WHITE, a),
        MediaCmd::Next => {
            c.poly(&[p(-8.0, -8.0), p(-8.0, 8.0), p(4.0, 0.0)], WHITE, a);
            c.rrect(x + 4.0 * k, y - 8.0 * k, 3.0 * k, 16.0 * k, k, WHITE, a);
        }
        MediaCmd::Prev => {
            c.poly(&[p(8.0, -8.0), p(8.0, 8.0), p(-4.0, 0.0)], WHITE, a);
            c.rrect(x - 7.0 * k, y - 8.0 * k, 3.0 * k, 16.0 * k, k, WHITE, a);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- win32 plumbing

/// Browsers and video players go full screen for films: those are not games.
/// Lowercased exe path of the foreground window's process.
fn foreground_exe() -> Option<String> {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW};
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 520];
        let mut n = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&buf[..n as usize]).to_lowercase())
    }
}

fn is_region_picker(path: &str) -> bool {
    let name = std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
    ["ShareX.exe", "ScreenClippingHost.exe", "SnippingTool.exe", "ScreenSketch.exe", "Greenshot.exe"]
        .iter().any(|p| name.eq_ignore_ascii_case(p))
}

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

fn is_video_app(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    is_browser(path)
        || matches!(
            exe.as_str(),
            "vlc.exe" | "mpc-hc64.exe" | "mpc-be64.exe" | "potplayermini64.exe" | "potplayermini.exe" | "mpv.exe" | "wmplayer.exe"
                | "microsoft.media.player.exe" | "video.ui.exe" | "applicationframehost.exe" | "netflix.exe"
        )
}

/// "Show over windowed games" (on by default): a game in a window (not full screen) leaves the
/// island up; off, a known game hides it even in a window.
pub(crate) fn fs_windowed() -> bool {
    reg::get_bool("FsWindowed", true)
}
pub(crate) fn set_fs_windowed(on: bool) {
    reg::set_bool("FsWindowed", on);
}

/// "Dynamic over full screen" (off by default): a full-screen app still hides the island, but
/// it comes up for a moment when something happens, then hides again.
pub(crate) fn fs_dynamic() -> bool {
    reg::get_bool("FsDynamic", false)
}
pub(crate) fn set_fs_dynamic(on: bool) {
    reg::set_bool("FsDynamic", on);
}

/// Which activities bring the island up over a full-screen app ("Dynamic over full screen"):
/// the short ones, not a recording or a download still running (they would stay for minutes).
fn pops_over_fullscreen(a: &Act) -> bool {
    match a {
        Act::Rec { .. } | Act::Voice { .. } => false,
        Act::Progress { done, .. } => *done,
        _ => true,
    }
}

/// How many full-screen apps the tray's "Show over full-screen apps" offers.
const FS_SEEN_MAX: usize = 10;

/// A list saved in the registry as one string, a line each.
fn reg_lines(name: &str) -> Vec<String> {
    reg::get_string(name).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default()
}

/// The full-screen apps the tray lists: the chosen ones, then the others seen lately.
fn fs_menu_apps(show: &[String], seen: &[String]) -> Vec<String> {
    let mut all: Vec<String> = show.to_vec();
    all.extend(seen.iter().filter(|e| !show.contains(e)).cloned());
    all
}

/// "Thin line" (on by default): over a full-screen video or a browser filling the screen, the
/// island shrinks to a thin line at its edge, and comes back while the cursor is on it. Off, a
/// full-screen app hides it as before (a maximised browser leaves it as it is).
/// "Shrink when not in use" (on unless turned off).
pub(crate) fn nap_on() -> bool {
    reg::get_bool("Nap", true)
}

pub(crate) fn fs_line_on() -> bool {
    reg::get_bool("FsLine", true)
}

/// Apps the thin line is turned off for (the island acts as without it there).
fn fs_line_off() -> Vec<String> {
    reg_lines("FsLineOff")
}

/// The apps the thin line can be turned off for, as Settings lists them: (name, exe, line on),
/// the browsers and players seen lately.
pub(crate) fn fs_line_apps() -> Vec<(String, String, bool)> {
    let off = fs_line_off();
    let mut all: Vec<String> = reg_lines("FsSeenApps").into_iter().filter(|e| is_video_app(e) || fs_line_game()).collect();
    // ones turned off stay listed (to turn them on again) even once out of the recent list
    all.extend(off.iter().filter(|e| !all.contains(e)).cloned().collect::<Vec<_>>());
    all.truncate(8);
    all.into_iter().map(|e| (exe_label(&e), e.clone(), !off.contains(&e))).collect()
}

/// Turn the thin line off (or back on) for `exe`.
pub(crate) fn fs_line_toggle(exe: &str) {
    let mut off = fs_line_off();
    if off.iter().any(|e| e == exe) {
        off.retain(|e| e != exe);
    } else {
        off.push(exe.to_string());
    }
    reg::set_string("FsLineOff", &off.join("\n"));
}

/// A web browser (where "browsing" means the thin line over a maximised window).
fn is_browser(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("").to_ascii_lowercase();
    matches!(exe.as_str(), "msedge.exe" | "chrome.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe" | "zen.exe" | "coccoc.exe" | "browser.exe")
}

/// Is the foreground window maximised (or filling the work area) on the island's monitor?
unsafe fn foreground_maximized(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own || IsIconic(fg).as_bool() {
            return false;
        }
        let mon = monitors::current();
        if MonitorFromWindow(fg, MONITOR_DEFAULTTONULL) != mon {
            return false;
        }
        if IsZoomed(fg).as_bool() {
            return true;
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let wa = mi.rcWork;
        // (a snapped-to-top, edge-to-edge window counts too; its frame may reach a few px past)
        r.left <= wa.left + 8 && r.top <= wa.top + 8 && r.right >= wa.right - 8
    }
}

/// "C:\games\foo\Foo.exe" → "foo": how an app is named in the tray.
fn exe_label(path: &str) -> String {
    let file = path.rsplit(['\\', '/']).next().unwrap_or(path);
    file.strip_suffix(".exe").unwrap_or(file).to_string()
}

/// A game even when it runs in a window: Windows lists it as a game, or it lives in a Steam library.
fn is_known_game(path: &str, games: &[String]) -> bool {
    games.iter().any(|g| g == path) || path.contains(r"\steamapps\common\")
}

/// Can the foreground window be seen: shown, not minimised, not cloaked (a window on another
/// virtual desktop, or a suspended UWP app)?
unsafe fn foreground_on_screen() -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() || IsIconic(fg).as_bool() {
            return false;
        }
        let mut cloaked = 0u32;
        let ok = DwmGetWindowAttribute(fg, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, size_of::<u32>() as u32).is_ok();
        !(ok && cloaked != 0)
    }
}

/// The whole monitor the mouse is on (desktop pixels).
fn monitor_under_cursor() -> Option<RECT> {
    use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
    let (x, y) = sys::cursor_pos()?;
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(mon, &mut mi).as_bool().then_some(mi.rcMonitor)
    }
}

/// Is the foreground window a full-screen app on the primary monitor (not the desktop)?
unsafe fn foreground_is_fullscreen(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || fg == own || fg == GetShellWindow() || fg == GetDesktopWindow() {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(fg, &mut class) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        // only a full-screen app on the island's own monitor hides it
        let mon = monitors::current();
        if MonitorFromWindow(fg, MONITOR_DEFAULTTONULL) != mon {
            return false;
        }
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let mut r = RECT::default();
        if GetWindowRect(fg, &mut r).is_err() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

unsafe fn make_dib(dc: HDC, canvas: &Canvas) -> Option<(HBITMAP, *mut u8)> {
    let (pw, ph) = (canvas.pm.width() as i32, canvas.pm.height() as i32);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: pw,
            biHeight: -ph,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bmp = unsafe { CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    Some((bmp, bits as *mut u8))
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
        let (goal, speed) = if Some(f.0) == target { (1.0, 1.0 / 0.09) } else { (0.0, 1.0 / 0.16) };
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
        WM_CHAR => with_app(|a| a.on_char(wp.0 as u32)),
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
            let Some(shortcut) = keys::shortcut_for_message(wp.0, a.hk_edit.is_some(), keys::hotkey) else { return };
            use keys::Shortcut::*;
            match shortcut {
                ScreenRecording => a.toggle_recording(true),
                VoiceNote => a.toggle_voice(),
                Annotate => a.start_snap(snap::Mode::Shot),
                PickColor => a.start_snap(snap::Mode::Color),
                VolumeUp | VolumeDown => {
                    let delta = if shortcut == VolumeUp { 0.05 } else { -0.05 };
                    audio::send(audio::Cmd::SetVolume((audio::state().level + delta).clamp(0., 1.)));
                }
                Ahead5 | Back5 => a.skip_five(shortcut == Ahead5),
                Shuffle => { let _ = a.cmd.send(MediaCmd::Shuffle); }
                Repeat => { let _ = a.cmd.send(MediaCmd::Repeat); }
                SwitchPlayer => { let _ = a.cmd.send(MediaCmd::Switch); }
                Lyrics => a.hide_lyrics(!a.lyrics_hidden),
                Settings => a.open_settings(None),
                action @ (Music | Files | Clipboard | Controls) => {
                    a.tab = match action {
                        Files => panel::T_SHELF,
                        Clipboard => panel::T_CLIP,
                        Controls => panel::T_CONTROLS,
                        _ => panel::T_HOME,
                    };
                    a.island_action(keys::Action::Open);
                }
                keys::Shortcut::Island(action) => a.island_action(action),
                keys::Shortcut::Speaker => audio::send(audio::Cmd::ToggleMute),
                keys::Shortcut::Previous => { let _ = a.cmd.send(MediaCmd::Prev); }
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
            if let Some((Hit::Tab(_), _, moved)) = a.chip_drag {
                if moved { save_page_order(&a.page_order); }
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
            a.place()
        }),
        WM_DESTROY => {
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
        if !offscreen { usage::start(); }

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
            spectrum::spawn();
            bt::spawn();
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
        let tab_hidden = reg::get_dword(reg::SETTINGS, "PageHidden").map(|m| m as u16)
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
            clip_query: String::new(),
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
            shutdown_at: None,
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
            if std::env::var_os("ISLAND_CALENDAR_PREVIEW").is_some() {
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
                for hit in (1..=31).map(|d|Hit::Calendar(Some((2026,3,d))))
                    .chain([Hit::CalendarPin((2026,3,8)),Hit::WEdit(calendar::EDIT)]) {
                    let r=hits.0.iter().find(|r| r.hit==hit).expect("calendar button");
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                }
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                return Ok(());
            }
            if let Ok(mode) = std::env::var("ISLAND_LAYOUT_PREVIEW") {
                let mirror = mode == "mirror";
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
                ctx.tab_anim=(page,1.);
                ctx.pop_t = 1.;
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                assert!(matches!(camera::view(), camera::View::Off));
                let required = if mirror { vec![Hit::CamStart] } else if mode=="home" { vec![Hit::GreetingReplay,Hit::HomeEdit,Hit::HomeLeft(2)] } else {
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
                let mut ctx=panel_ctx!(app,&info,&[],None,lyric,[188,144,255],&[],panel::T_HOME);
                ctx.tab_anim=(panel::T_HOME,1.);
                panel::draw(&mut canvas,&ctx,(0.,0.,w,h),1.,&mut hits);
                canvas.pm.save_png(std::env::var_os("ISLAND_SW_SNAP").unwrap()).unwrap();
                for hit in [Hit::Skip(false),Hit::Skip(true),Hit::Media(MediaCmd::Shuffle),Hit::Media(MediaCmd::Toggle),Hit::LyricsHide(!app.lyrics_hidden)]{
                    let r=hits.0.iter().find(|r|r.hit==hit).unwrap_or_else(||panic!("missing {hit:?}"));
                    assert_eq!(hits.at((r.x+r.w/2.,r.y+r.h/2.)).unwrap().hit,hit);
                }
                if app.lyrics_hidden {assert!(!hits.0.iter().any(|r|matches!(r.hit,Hit::LyricJump(_)|Hit::LyricShift(_))));}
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
                panel::settings_window(&mut canvas,&ctx,scroll,(panel::SW_W,panel::SW_H),&mut hits);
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
        APP.with(|c| *c.borrow_mut() = Some(app));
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
                    a.w_page = a.settings_page.min(widgets::SUN_PAGE) as _;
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
            // Debug: env ISLAND_ASK=<question> asks it in the Ask box (for screenshots)
            if let Ok(q) = std::env::var("ISLAND_ASK") {
                a.ask_text = q;
                a.ask_submit();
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
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(1 + secs));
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
            with_app(|a| {motion = a.tick();hidden=!a.shown && a.sw.is_none()});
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
                // the bars, the rippling edge, the eyes: every refresh too, at whatever rate this
                // screen runs (DWM says), so they glide like the rest
                Motion::Bars if !saving => vsync(0),
                Motion::Bars => {
                    MsgWaitForMultipleObjects(None, false, 50, QS_ALLINPUT);
                    vsync::Wait::Timer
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
        assert_eq!(&order[..4], &[T_CLIP, T_SHELF, T_HOME, T_WEATHER]);
        move_page(&mut order, T_WEATHER, T_CLIP);
        assert_eq!(&order[..4], &[T_WEATHER, T_CLIP, T_SHELF, T_HOME]);
        let hidden = expanded_hidden(1 << group_of(T_CLIP));
        assert!(page_list(&order, 1 << T_CLIP).contains(&T_SHELF));
        assert!(!page_list(&order, 1 << T_CLIP).contains(&T_CLIP));
        assert_eq!(&page_list(&order, hidden)[..2], &[T_WEATHER, T_HOME]);
        move_page(&mut order, T_WEATHER, T_HOME);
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
            let under = WindowFromPoint(POINT { x: 400, y: 350 });
            let mut class = [0u16; 64];
            let n = GetClassNameW(under, &mut class) as usize;
            shelf::catch_zone(None);
            assert_eq!(String::from_utf16_lossy(&class[..n]), "mig.dropzone");
        }
    }

    /// "Dynamic over full screen": short news brings the island up, a recording or a download
    /// still running doesn't (it would stay over the game for minutes).
    #[test]
    fn what_pops_over_full_screen() {
        assert!(pops_over_fullscreen(&Act::Volume { level: 0.5, muted: false }));
        assert!(pops_over_fullscreen(&Act::Alarm { label: "x".into(), time: "7:00".into() }));
        assert!(!pops_over_fullscreen(&Act::Rec { secs: 3 }));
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

/// The background picture in the island's shape. Once the shape holds still for a frame
/// it is cut out once and stamped after that (~10x cheaper than filling with the picture).
/// The open panel's frosted glass (Settings → Look, on by default): what is on screen behind
/// the island's window, small and blurred, with a dark tint drawn over it. mig is left out of
/// screen captures, so the picture has the desktop and windows behind, not the island itself.
pub(crate) fn glass_on() -> bool {
    reg::get_bool("PanelGlass", true)
}
pub(crate) fn set_glass(on: bool) {
    reg::set_bool("PanelGlass", on);
}

/// The screen inside `r` (px), shrunk by `shrink` and blurred: a frosted-glass picture.
fn frosted(r: RECT, shrink: i32) -> Option<tiny_skia::Pixmap> {
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = ((r.right - r.left) / shrink, (r.bottom - r.top) / shrink);
    if w < 4 || h < 4 {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
        let ok = if let Some(bmp) = bmp {
            let old = SelectObject(dc, bmp.into());
            // halftone: each small pixel the average of the screen's under it (a first blur)
            SetStretchBltMode(dc, HALFTONE);
            let done = StretchBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, r.right - r.left, r.bottom - r.top, SRCCOPY).as_bool();
            if done {
                std::ptr::copy_nonoverlapping(bits as *const u8, px.as_mut_ptr(), px.len());
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            done
        } else {
            false
        };
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if !ok {
            return None;
        }
    }
    // three box blurs make a soft, even blur
    for _ in 0..3 {
        box_blur(&mut px, w as usize, h as usize, 3);
    }
    // BGRA → RGBA, all opaque
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    tiny_skia::Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(w as u32, h as u32)?)
}

/// A box blur of radius `r`, across then down (4 bytes a pixel).
fn box_blur(px: &mut [u8], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; px.len()];
    let pass = |src: &[u8], dst: &mut [u8], len: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        for l in 0..lines {
            for ch in 0..3 {
                let mut sum = 0u32;
                let get = |i: isize| src[at(l, i.clamp(0, len as isize - 1) as usize) + ch] as u32;
                for i in -(r as isize)..=(r as isize) {
                    sum += get(i);
                }
                for i in 0..len {
                    dst[at(l, i) + ch] = (sum / (2 * r as u32 + 1)) as u8;
                    sum += get(i as isize + r as isize + 1);
                    sum -= get(i as isize - r as isize);
                }
            }
        }
    };
    pass(px, &mut tmp, w, h, &|l, i| (l * w + i) * 4);
    pass(&tmp, px, h, w, &|l, i| (i * w + l) * 4);
}

/// The gradient stays at its first color above the panel, including the entire wave.
fn paint_classic_panel(c: &mut Canvas, shape: Option<tiny_skia::Path>, col: Rgb, y: f32, jy: f32) {
    let top = col.map(|v| (v as f32 + (255.0 - v as f32) * 0.07) as u8);
    c.fill_vgrad(shape, y, top, 1.0, (y + 90.0).min(jy), col, 1.0);
}

/// The frosted glass inside the island's outline: the blurred screen (stretched over the whole
/// window, where it was taken from), a dark tint over it so the words stay readable, and a
/// faint light at the top like the edge of a pane of glass.
fn paint_glass(c: &mut Canvas, body: Option<&tiny_skia::Path>, glass: &tiny_skia::Pixmap, (ww, wh): (f32, f32), k: f32, y: f32) {
    let Some(body) = body else { return };
    c.fill_pixmap(Some(body.clone()), glass, (0.0, 0.0, ww, wh), k);
    // a light theme writes in dark letters, so its glass is milky rather than smoky
    match theme::glass_tint() {
        Some(bg) => c.fill(Some(body.clone()), bg, 0.78 * k),
        None => c.fill(Some(body.clone()), [14, 12, 20], setwin::glass() as f32 / 100.0 * k),
    }
    // Keep the light anchored to the panel, even when the tallest peak moves.
    c.fill_vgrad(Some(body.clone()), y, WHITE, 0.15 * k, y + 64.0, WHITE, 0.0);
    // The wave has its own rim. Stroking the joined path draws a seam at its base.
    if body.bounds().top() >= y - 0.5 {
        c.stroke_vgrad(Some(body.clone()), 1.3, y, WHITE, 0.55 * k, body.bounds().bottom(), WHITE, 0.16 * k);
    }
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
                if at.elapsed() >= Duration::from_millis(if self.open { 500 } else { 1500 }) && !BUSY.swap(true, Ordering::AcqRel) {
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

fn paint_backdrop(c: &mut Canvas, cache: &mut (String, Option<(tiny_skia::Pixmap, i32, i32)>), shape: &tiny_skia::Path, pm: &std::rc::Rc<tiny_skia::Pixmap>, rect: (f32, f32, f32, f32), kind: usize, waving: bool) {
    // Two different waves can have identical bounds. Only cache the static outline.
    if waving {
        c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0);
        return;
    }
    let b = shape.bounds();
    let key = format!("{:p}|{kind}|{:.2}|{:.2}|{:.2}|{:.2}|{:?}|{}", std::rc::Rc::as_ptr(pm), b.left(), b.top(), b.width(), b.height(), rect, c.scale);
    match cache {
        (k, Some((sp, px, py))) if *k == key => c.stamp(sp, *px, *py),
        (k, _) if *k == key => {
            // the same shape twice in a row: cut it out for the frames to come
            cache.1 = c.pixmap_sprite(shape, pm, rect);
            match &cache.1 {
                Some((sp, px, py)) => c.stamp(sp, *px, *py),
                None => c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0),
            }
        }
        _ => {
            // still changing shape (opening, closing): fill straight from the picture
            *cache = (key, None);
            c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0);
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

/// A notification's app: its own logo when Windows has one, else its initial on a colored dot.
fn app_badge(c: &mut Canvas, app: &str, icon: Option<&Vec<u8>>, x: f32, y: f32, r: f32, px: f32, a: f32) {
    match icon {
        Some(img) => c.image(img, notify::ICON_PX, x - r, y - r, 2.0 * r, 2.0 * r, r * 0.3, a),
        None => {
            c.circle(x, y, r, app_color(app), a);
            let initial: String = app.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
            c.text(&initial, x, y, px, 0.5, 0.5, WHITE, a);
        }
    }
}

/// How many notifications a card stands for, on a small dot at the badge's corner (2 and up).
fn count_dot(c: &mut Canvas, count: u32, x: f32, y: f32, a: f32) {
    if count < 2 {
        return;
    }
    let t = if count > 99 { "99+".to_string() } else { count.to_string() };
    let w = (c.text_width(&t, 10.0) + 8.0).max(16.0);
    c.rrect(x - w / 2.0 - 1.5, y - 9.5, w + 3.0, 19.0, 9.5, BLACK, a);
    c.rrect(x - w / 2.0, y - 8.0, w, 16.0, 8.0, RED, a);
    c.text(&t, x, y, 10.0, 0.5, 0.5, WHITE, a);
}

/// The "show in folder" button on a recording's tray card: center and radius.
fn clip_folder_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    (x + w - 32.0, y + h / 2.0, 16.0)
}

/// The "mute this app" button on a notification card: center and radius.
fn notif_mute_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    if h < 50.0 { (x + w - 22.0, y + h / 2.0, 11.0) } else { (x + w - 28.0, y + h / 2.0, 13.0) }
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

/// "Thin line over games too" (on unless turned off): a full-screen game leaves the thin line
/// too instead of hiding the island.
pub(crate) fn fs_line_game() -> bool {
    reg::get_bool("FsLineGame", true)
}

/// The cursor is there for the user: shown, and not held inside a window (a game aiming with
/// the mouse hides it, or keeps it in its own window). Only then does pointing at the thin line
/// or the little eyes bring the island back.
fn cursor_free() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{CURSOR_SHOWING, CURSORINFO, GetClipCursor, GetCursorInfo, GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN};
    unsafe {
        let mut ci = CURSORINFO { cbSize: std::mem::size_of::<CURSORINFO>() as u32, ..Default::default() };
        if GetCursorInfo(&mut ci).is_ok() && ci.flags.0 & CURSOR_SHOWING.0 == 0 {
            return false;
        }
        let mut clip = windows::Win32::Foundation::RECT::default();
        if GetClipCursor(&mut clip).is_ok() {

            let (vw, vh) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            // held in a smaller box than the screens: a game has the mouse
            if clip.right - clip.left < vw - 2 || clip.bottom - clip.top < vh - 2 {
                return false;
            }
        }
        true
    }
}
