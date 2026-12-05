#![windows_subsystem = "windows"]

//! mig: a Dynamic Island for Windows. Raw Win32 layered window + CPU rendering (tiny-skia),
//! so it needs no GPU driver and stays very light on RAM.

mod ask;
mod audio;
mod bt;
mod clip;
mod controls;
mod draw;
mod eyes;
mod events;
mod i18n;
mod input;
mod lyrics;
mod monitors;
mod net;
mod notify;
mod panel;
mod reg;
mod remind;
mod remote;
mod shelf;
mod sys;
mod taskbar;
mod tray;
mod update;
mod weather;

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use draw::{BLACK, Canvas, Rgb, WHITE};
use eyes::{Eyes, Mood, BLINK};
use events::Event;
use i18n::tr;
use panel::{Hit, Hits};
use sys::{MediaCmd, SysInfo};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    BitBlt, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, SRCCOPY,
    MONITORINFO, MonitorFromWindow, MONITOR_DEFAULTTONULL, ReleaseDC, SelectObject,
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
const WIN_W: f32 = 390.0;
const WIN_H: f32 = 400.0; // room for the open square floating above the taskbar
const FLOAT_GAP: f32 = 10.0; // taskbar mode: space between a floating card and the taskbar
const CARD_RADIUS: f32 = 22.0; // taskbar mode: corners of floating cards
const TOP: f32 = 0.0; // top edge mode: the island hangs from the screen edge as a notch

const PILL_H: f32 = 34.0;
const PILL_IDLE_W: f32 = 120.0;
const PILL_MUSIC_W: f32 = 190.0;
const PILL_CALL_W: f32 = 210.0;
const PILL_CTRL_W: f32 = 170.0; // hover: media buttons
/// hold a clip this long (s) before the fill shows, and until it pastes
const HOLD_DELAY: f32 = 0.18;
const HOLD_PASTE: f32 = 0.65;
/// taskbar mode: how far the open panel reaches over the taskbar's top edge, covering its
/// light hairline so the two read as one piece
const TB_SEAM: f32 = 2.0;
/// seconds a tab change takes (highlight slide + page ease-in)
const TAB_ANIM: f32 = 0.26;
const PILL_MIN_W: f32 = 72.0; // minimal notch: just the eyes while idle
// a lyric line in the pill: as wide as the line, within these
const PILL_LINE_MIN: f32 = 200.0;
const PILL_LINE_MAX: f32 = 360.0;
const FOCUS: Duration = Duration::from_secs(25 * 60);
const BREAK: Duration = Duration::from_secs(5 * 60);
const DOT_W: f32 = 14.0; // extra pill width per mic/camera dot
const SQUARE: (f32, f32) = (340.0, 330.0);
const SQUARE_RADIUS: f32 = 48.0;
const IDLE_MS: u32 = 60;


const GREEN: Rgb = [120, 220, 140];
const CARD_BG: Rgb = [22, 22, 26]; // taskbar mode: floating cards, a touch lighter than the black pill
const MIC_ORANGE: Rgb = [255, 159, 10];
const CAM_GREEN: Rgb = [48, 209, 88];
const RED: Rgb = [255, 69, 58];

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
    Shape,
}

/// A short-lived "activity" the island expands to show.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Volume { level: f32, muted: bool },
    Device { usb: bool, name: String, state: String, on: bool },
    Power { charging: bool, percent: u8 },
    Key { badge: String, label: String, state: String, on: bool },
    Notif { app: String, title: String, body: String },
    Info { icon: char, label: String, state: String, on: bool },
    /// the daily alarm, ringing until clicked
    Alarm { label: String, time: String },
}

impl Act {
    fn size(&self) -> (f32, f32) {
        match self {
            Act::Volume { .. } => (300.0, 40.0),
            Act::Device { .. } => (330.0, 40.0),
            Act::Power { .. } => (260.0, 40.0),
            Act::Key { .. } => (250.0, 40.0),
            Act::Notif { .. } => (370.0, 76.0),
            Act::Info { .. } => (290.0, 40.0),
            Act::Alarm { .. } => (330.0, 44.0),
        }
    }
    fn duration(&self) -> Duration {
        Duration::from_millis(match self {
            Act::Volume { .. } => 1600,
            Act::Notif { .. } => 4500,
            Act::Alarm { .. } => remind::RING_SECS * 1000,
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
}

impl Spring {
    fn new(v: f32) -> Self {
        Self { pos: v, vel: 0.0 }
    }
    fn step(&mut self, target: f32, dt: f32) {
        // stiffness 380, damping ratio ~0.78: quick with a small, soft overshoot
        let force = 380.0 * (target - self.pos) - 30.0 * self.vel;
        self.vel += force * dt;
        self.pos += self.vel * dt;
    }
    fn settled(&self, target: f32) -> bool {
        (self.pos - target).abs() < 0.2 && self.vel.abs() < 0.2
    }
    fn snap(&mut self, target: f32) {
        self.pos = target;
        self.vel = 0.0;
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
    last: Instant,
    start: Instant,
    open: bool,
    tab: u8,
    was_down: bool,
    mouse: Option<(f32, f32)>, // logical, inside our window
    hits: Hits,
    press: Option<(Hit, (f32, f32))>, // what the left button went down on
    dragging: Option<Hit>,            // slider being dragged
    vol_drag: Option<f32>,
    seek_drag: Option<f32>, // dragging the progress bar: where it will jump to (0..1)
    slider: Option<Hit>, // slider shown on the controls tab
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
    games: Vec<String>, // exe paths Windows lists as games, refreshed every minute
    games_at: Instant,
    click_through: bool,
    peek: bool, // Ctrl on the island: faded and click-through until the cursor leaves
    offset_x: f32, // island position: logical px right of the monitor's center (dragged sideways)
    moving: Option<(i32, i32, f32, bool)>, // dragging the island: start cursor x, y (screen), start offset, moved yet
    taskbar: bool, // taskbar mode: the island lives in the taskbar and opens upward
    lift: Spring,  // taskbar mode: how far the island has risen off the taskbar
    drop: Spring,  // mode switch: how far the island has slid out through its screen edge
    switch: Option<bool>, // mode switch in progress: Some(taskbar?) until it has slid out
    nudge: Spring, // taskbar mode: sideways shift (logical px) that keeps a wide activity off the taskbar buttons
    nudge_px: i32, // the shift applied to the window, physical px
    home: (i32, i32), // window position place() picked, before the shift
    mon_rect: RECT,
    tb_color: Option<Rgb>, // taskbar mode: the taskbar color the island blends into
    tb_light: bool,        // ... and it is a light one: dark content, floating panel card
    tb_sampled: Instant,
    ui_scale: f32, // size setting: 1.0 .. 1.5 on top of the display scale
    minimal: bool, // minimal notch: only the eyes while idle
    drag_lock: bool, // the island can't be dragged sideways (pull-down to open still works)
    line_w: Option<f32>, // pill width that fits the current lyric line
    tab_hover: Option<(u8, Instant)>, // cursor resting on a tab icon since: switches to it
    alarm: (bool, u32), // daily alarm: on, minutes after midnight
    alarm_fired: (u16, u16, u16), // the day it last rang
    ringing: bool, // the alarm sound is playing
    break_every: u32, // break reminder: minutes of use between them (0 = off)
    break_since: Instant, // last break (or reminder)
    todos: Vec<remind::Todo>,
    todo_text: String, // the to-do being typed
    capture: bool, // shown in screenshots, recordings and screen sharing (off: excluded)
    tb_row: Vec<Rgb>, // taskbar pixels below its top edge, across the monitor (physical)
    tb_row_x0: i32,
    eye_look: (f32, f32), // idle eyes: where they look, eased toward the cursor
    blink_at: Instant,    // next blink
    happy_until: Instant, // smiling eyes after an activity
    eye_mood: Mood,
    eye_charging: bool,
    hover_since: Option<Instant>, // cursor resting on the closed island since
    ctrl_on: bool,                // showing media buttons on the closed island
    tb_line: Option<String>,      // taskbar mode while playing: lyric line or title
    timer: Option<(Instant, Duration, bool)>, // Pomodoro: ends at, length, focus round
    ask_text: String,   // Ask box: what is typed
    ask_answer: String, // ... and the answer to it
    ask_focus: bool,    // ... and whether it takes the keyboard
    pulled: bool,                      // the island was just pulled open: ignore that release
    wheel_acc: i32,                    // Shift+wheel: delta collected toward one track skip
    wheel_vol: Option<(f32, Instant)>, // volume set by the wheel, and when
    pill_hover: bool, // taskbar mode: cursor on the closed island (taskbar-button highlight)
    tb_h: f32,     // taskbar height (logical px) on the island's monitor
    shown: bool,
    fs_checked: Instant,
    notif_on: Arc<AtomicBool>,
    msg_mingkey: u32,
    msg_taskbar: u32,
    // features
    lyrics: lyrics::Shared,
    lyrics_tx: Sender<lyrics::Request>,
    lyrics_key: String,
    weather: weather::Shared,
    clips: Vec<clip::Item>,
    press_at: Instant, // when the left button went down (hold a clip to paste it)
    // tab change animation: the tab shown last frame, the one it came from, when it changed
    tab_shown: u8,
    tab_from: u8,
    tab_at: Instant,
    mic_since: Option<Instant>,
    shot_at: Option<Instant>,
    dark: bool,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

impl App {
    /// Current island rect (logical): x, y, w, h.
    fn shape(&self) -> (f32, f32, f32, f32) {
        let (w, h) = (self.w.pos.max(20.0), self.h.pos.max(20.0));
        if self.taskbar {
            // the pill sits centered in the taskbar; activities and the panel lift off it
            // and float above the taskbar
            ((WIN_W - w) / 2.0, self.pill_bottom() - self.lift.pos - h + self.drop.pos, w, h)
        } else {
            ((WIN_W - w) / 2.0, TOP - self.drop.pos, w, h)
        }
    }

    /// Mode switch: how far the island must slide to leave the screen through its edge.
    fn hide_dist(&self) -> f32 {
        if self.taskbar { WIN_H - self.pill_bottom() + PILL_H + 2.0 } else { TOP + PILL_H + 2.0 }
    }

    fn contains(&self, p: (f32, f32), pad: f32) -> bool {
        let (x, y, w, h) = self.shape();
        p.0 >= x - pad && p.0 <= x + w + pad && p.1 >= y - pad && p.1 <= y + h + pad
    }

    fn hovered(&self) -> Option<Hit> {
        self.hits.at(self.mouse?).map(|r| r.hit)
    }

    fn on_down(&mut self) {
        // a press can arrive without a move first (touch, pen, a jump of the pointer): take the
        // position from the cursor itself so it hits what is under it
        if let Some(p) = self.local_cursor() {
            self.mouse = Some(p);
        }
        let Some(m) = self.mouse else { return };
        let Some(r) = self.hits.at(m) else {
            self.press = None;
            // pressing on the closed island may start dragging it sideways
            if !self.open {
                if let Some((cx, cy)) = sys::cursor_pos() {
                    self.moving = Some((cx, cy, self.offset_x, false));
                    unsafe { SetCapture(self.hwnd) };
                }
            }
            return;
        };
        self.press = Some((r.hit, m));
        self.press_at = Instant::now();
        if r.hit.is_slider() {
            self.dragging = Some(r.hit);
            unsafe {
                SetCapture(self.hwnd);
            }
            self.slide(m);
        }
        self.dirty = true;
    }

    /// Slider value from the pointer position.
    fn slide(&mut self, m: (f32, f32)) {
        let Some(hit) = self.dragging else { return };
        let Some(r) = self.hits.0.iter().find(|r| r.hit == hit).copied() else { return };
        let v = ((m.0 - (r.x + 6.0)) / (r.w - 12.0)).clamp(0.0, 1.0);
        match hit {
            Hit::Volume => {
                self.vol_drag = Some(v);
                audio::send(audio::Cmd::SetVolume(v));
            }
            Hit::Bright => controls::set_brightness(v),
            Hit::Seek => self.seek_drag = Some(v),
            _ => {}
        }
        self.dirty = true;
    }

    fn toggle_slider(&mut self, s: Hit) {
        self.slider = if self.slider == Some(s) { None } else { Some(s) };
    }

    /// Ask box: start typing (the island takes keyboard focus for as long as it is open).
    fn ask_focus_on(&mut self) {
        self.ask_focus = true;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex & !(WS_EX_NOACTIVATE.0 as isize));
            let _ = SetForegroundWindow(self.hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
        }
    }

    /// Stop typing and give the island back its never-takes-focus style.
    fn ask_blur(&mut self) {
        if !self.ask_focus {
            return;
        }
        self.ask_focus = false;
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE.0 as isize);
        }
        self.dirty = true;
    }

    /// A typed character for the Ask box.
    fn on_char(&mut self, ch: u32) {
        if !self.ask_focus {
            return;
        }
        match ch {
            0x08 => {
                self.field().pop();
            }
            0x0D => {
                if self.tab == panel::T_TODO { self.todo_submit() } else { self.ask_submit() }
            }
            0x1B => {
                self.field().clear();
                self.ask_answer.clear();
                self.ask_blur();
            }
            0x16 => {
                // Ctrl+V
                if let Some(s) = clip::read_text(self.hwnd) {
                    let line = s.lines().next().unwrap_or_default().to_string();
                    self.field().push_str(&line);
                }
            }
            c if c >= 0x20 => {
                if let Some(c) = char::from_u32(c) {
                    let f = self.field();
                    if f.chars().count() < 200 {
                        f.push(c);
                    }
                }
            }
            _ => {}
        }
        self.dirty = true;
    }

    fn ask_submit(&mut self) {
        let info = self.info.lock().unwrap().clone();
        match ask::reply(&self.ask_text, &info.clock, info.ymd) {
            ask::Reply::Text(t) => self.ask_answer = t,
            ask::Reply::Pending => self.ask_answer = tr("Looking up rates…", "Đang lấy tỷ giá…").into(),
            ask::Reply::Web => {
                ask::search_web(&self.ask_text);
                self.ask_answer = tr("Opened a web search", "Đã mở tìm kiếm trên trình duyệt").into();
            }
        }
    }

    /// Wheel over the closed island: volume; with Shift: previous / next track.
    fn on_wheel(&mut self, delta: i16) {
        if self.open || !self.cursor_over(2.0) {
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
        self.mouse = Some(m);
        self.dirty = true;
        if let Some((cx0, cy0, off0, moved)) = self.moving {
            let Some((cx, cy)) = sys::cursor_pos() else { return };
            let dx = (cx - cx0) as f32 / self.canvas.scale;
            // pulling the island away from its edge (down from the top, up from the taskbar) opens it
            let pull = (cy - cy0) as f32 / self.canvas.scale * if self.taskbar { -1.0 } else { 1.0 };
            if !moved && pull > 16.0 && pull > dx.abs() {
                self.moving = None;
                unsafe {
                    let _ = ReleaseCapture();
                }
                self.open = true;
                self.act = None;
                self.pulled = true;
                return;
            }
            if !self.drag_lock && (moved || dx.abs() > 6.0) {
                // snap back to the middle when close to it
                let off = off0 + dx;
                self.offset_x = if off.abs() < 16.0 { 0.0 } else { off };
                self.moving = Some((cx0, cy0, off0, true));
                self.place();
            }
            return;
        }
        if self.dragging.is_some() {
            self.slide(m);
            return;
        }
        // pressing on a shelf file and moving starts dragging it out of the island
        if let Some((Hit::Shelf(id), p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if let Some(item) = shelf::get(id) {
                    shelf::drag_out(&item.path);
                }
            }
        }
    }

    fn on_up(&mut self) {
        if std::mem::take(&mut self.pulled) {
            return; // the release ending a pull-to-open: keep it open
        }
        if let Some((_, _, _, moved)) = self.moving.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            if moved {
                self.save_offset();
                return; // a drag, not a click: don't open
            }
        }
        if let Some(d) = self.dragging.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            // the progress bar jumps when let go
            if let (Hit::Seek, Some(v)) = (d, self.seek_drag.take()) {
                let dur = self.info.lock().unwrap().media.as_ref().map_or(0.0, |m| m.duration);
                if dur > 0.0 {
                    let _ = self.cmd.send(MediaCmd::Seek(v as f64 * dur));
                }
            }
            self.vol_drag = None;
            self.press = None;
            return;
        }
        let pressed = self.press.take().map(|p| p.0);
        let Some(m) = self.mouse else { return };
        self.dirty = true;
        if !self.open {
            if !self.contains(m, 0.0) {
                return;
            }
            // a click on the ringing alarm stops it
            if matches!(self.act, Some((Act::Alarm { .. }, _))) {
                self.stop_alarm();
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
            self.open = true;
            self.act = None;
            return;
        }
        let hit = self.hovered();
        if hit.is_none() || hit != pressed {
            if hit.is_none() && pressed.is_none() {
                // click on empty space of the open island folds it back into the pill
                self.open = false;
            }
            return;
        }
        match hit.unwrap() {
            Hit::Tab(t) => {
                self.tab = t;
                self.slider = None;
            }
            Hit::Dock => self.set_taskbar(!self.taskbar),
            Hit::Set(s) => self.apply_setting(s),
            Hit::ShelfClear => {
                for it in shelf::items() {
                    shelf::remove(it.id);
                }
            }
            Hit::Timer => self.toggle_timer(),
            Hit::AskField => self.ask_focus_on(),
            Hit::TodoField => self.ask_focus_on(),
            Hit::TodoToggle(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.done = !t.done;
                    if t.done {
                        self.happy_until = Instant::now() + Duration::from_millis(2500);
                    }
                    remind::save_todos(&self.todos);
                }
            }
            Hit::TodoDel(i) => {
                if i < self.todos.len() {
                    self.todos.remove(i);
                    remind::save_todos(&self.todos);
                }
            }
            Hit::AlarmToggle => {
                self.alarm.0 = !self.alarm.0;
                remind::save_alarm(self.alarm.0, self.alarm.1);
            }
            Hit::AlarmStep(up) => {
                let s = remind::ALARM_STEP;
                self.alarm.1 = if up { (self.alarm.1 + s) % 1440 } else { (self.alarm.1 + 1440 - s) % 1440 };
                self.alarm_fired = (0, 0, 0);
                remind::save_alarm(self.alarm.0, self.alarm.1);
            }
            Hit::Break(m) => {
                self.break_every = m;
                self.break_since = Instant::now();
                remind::save_break_every(m);
            }
            Hit::Update => {
                if let Some((_, url)) = update::available() {
                    controls::open_url(&url);
                }
            }
            Hit::VolumeBtn => self.toggle_slider(Hit::Volume),
            Hit::BrightBtn => self.toggle_slider(Hit::Bright),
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
            Hit::Shot => {
                self.open = false;
                self.shot_at = Some(Instant::now() + Duration::from_millis(350));
            }
            Hit::Record => {
                self.open = false;
                controls::start_recording();
            }
            Hit::ClipPin(i) => self.toggle_pin(i),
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
            Hit::ClipClear => self.clips.retain(|c| c.pinned),
            Hit::Shelf(_) => {}
            Hit::ShelfDel(id) => shelf::remove(id),
            Hit::Phone => {
                if remote::info().is_some() {
                    remote::stop();
                } else if !remote::start() {
                    self.show(Act::Info {
                        icon: '\u{E8EA}',
                        label: tr("Phone remote", "Remote điện thoại").into(),
                        state: tr("No network", "Không có mạng").into(),
                        on: false,
                    });
                    self.open = false;
                }
            }
            Hit::Volume | Hit::Bright | Hit::Seek => {}
        }
    }

    /// Something new on the clipboard: text, or else an image, goes to the top of the history.
    fn on_clipboard(&mut self) {
        let item = match clip::read_text(self.hwnd) {
            Some(text) => {
                if text.trim().is_empty() || text.len() > 200_000 {
                    return;
                }
                clip::Item::text(text)
            }
            None => match clip::read_image(self.hwnd) {
                Some(img) => clip::Item { text: String::new(), image: Some(std::sync::Arc::new(img)), pinned: false },
                None => return,
            },
        };
        // a pinned copy stays where it is
        if self.clips.iter().any(|c| c.pinned && c.same(&item)) {
            return;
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

    /// Put history item `i` back on the clipboard.
    fn copy_clip(&mut self, i: usize) -> bool {
        let Some(item) = self.clips.get(i) else { return false };
        match &item.image {
            Some(img) => clip::write_dib(self.hwnd, &img.dib),
            None => clip::write_text(self.hwnd, &item.text),
        }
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
        (self.tab_at.elapsed().as_secs_f32() / TAB_ANIM).min(1.0)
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
    fn on_shelf(&mut self, dropped: bool) {
        self.open = true;
        self.tab = panel::T_SHELF;
        self.act = None;
        self.dirty = true;
        let _ = dropped;
    }

    /// The daily alarm, the break reminder and the update notice.
    fn step_reminders(&mut self, info: &SysInfo) {
        let (y, m, d, _) = info.ymd;
        let hm = |r: std::ops::Range<usize>| info.clock.get(r).and_then(|s| s.parse::<u32>().ok());
        let now_min = hm(0..2).zip(hm(3..5)).map(|(h, m)| h * 60 + m);
        if self.alarm.0 && y > 0 && now_min == Some(self.alarm.1) && self.alarm_fired != (y, m, d) {
            self.alarm_fired = (y, m, d);
            self.open = false;
            self.show(Act::Alarm { label: remind::alarm_label().into(), time: remind::hhmm(self.alarm.1) });
            remind::ring(true);
            self.ringing = true;
        }
        if self.ringing && !matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.stop_alarm();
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
        if let Some(v) = update::take_announcement() {
            self.show(Act::Info { icon: remind::IC_UPDATE, label: remind::update_label().into(), state: format!("v{v}"), on: true });
        }
    }

    fn stop_alarm(&mut self) {
        remind::ring(false);
        self.ringing = false;
        if matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.act = None;
        }
        self.dirty = true;
    }

    fn field(&mut self) -> &mut String {
        if self.tab == panel::T_TODO { &mut self.todo_text } else { &mut self.ask_text }
    }

    fn todo_submit(&mut self) {
        let t = self.todo_text.trim().to_string();
        if !t.is_empty() && self.todos.len() < remind::MAX_TODOS {
            self.todos.push(remind::Todo { text: t, done: false });
            remind::save_todos(&self.todos);
        }
        self.todo_text.clear();
    }

    fn show(&mut self, act: Act) {
        // a ringing alarm stays until it is dismissed
        if matches!(self.act, Some((Act::Alarm { .. }, _))) && !matches!(act, Act::Alarm { .. }) {
            return;
        }
        let until = Instant::now() + act.duration();
        self.act = Some((act, until));
        // the idle eyes smile for a moment once the activity is done
        self.happy_until = until + Duration::from_millis(1500);
        if self.taskbar {
            taskbar::refresh(self.mon_rect); // pinned apps come and go
        }
    }

    fn on_event(&mut self, e: Event) {
        self.dirty = true;
        match e {
            // the open panel has its own volume slider
            Event::Volume { .. } if self.open => {}
            Event::Volume { level, muted } => self.show(Act::Volume { level, muted }),
            Event::AudioDevice(name) => self.show(Act::Device {
                usb: false,
                name,
                state: tr("Audio output", "Đầu ra âm thanh").into(),
                on: true,
            }),
            Event::Power { charging, percent } => self.show(Act::Power { charging, percent }),
            Event::Notification { app, title, body } => self.show(Act::Notif { app, title, body }),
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
            Event::Redraw => {}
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
        let gap = if self.tb_color.is_some() && !self.tb_light { 0.0 } else { FLOAT_GAP };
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
        reg::set_dword(reg::SETTINGS, self.offset_key(), self.offset_x.round() as i32 as u32);
    }

    /// Saved sideways position for the current mode; NaN = not set yet (place() picks a default).
    fn load_offset(&self) -> f32 {
        reg::get_dword(reg::SETTINGS, self.offset_key()).map(|v| v as i32 as f32).unwrap_or(f32::NAN)
    }

    /// Switch between the island at the top edge and the island inside the taskbar.
    /// Starts the switch animation: the island shrinks to a dot and slides out through its
    /// edge; `finish_switch` then moves it to the other edge, where it slides back in.
    fn set_taskbar(&mut self, on: bool) {
        if on == self.taskbar || self.switch.is_some() {
            return;
        }
        self.switch = Some(on);
        self.open = false;
        self.act = None;
        self.slider = None;
    }

    fn finish_switch(&mut self, on: bool) {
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
    }

    /// Taskbars win the z-order when clicked; put the island back on top of it.
    fn raise_over_taskbar(&self) {
        if self.taskbar && self.shown {
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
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
                self.canvas.resize(WIN_W, WIN_H, scale);
                if let Some((bmp, bits)) = make_dib(self.dib_dc, &self.canvas) {
                    let old = self.dib_bmp;
                    SelectObject(self.dib_dc, bmp.into());
                    let _ = DeleteObject(old.into());
                    self.dib_bmp = bmp;
                    self.dib_bits = bits;
                }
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
            let max_off = ((mon_w - SQUARE.0) / 2.0 - 8.0).max(0.0);
            self.offset_x = self.offset_x.clamp(-max_off, max_off);
            let x = r.left + (r.right - r.left - pw) / 2 + (self.offset_x * scale).round() as i32;
            let y = if self.taskbar { r.bottom - ph } else { r.top };
            self.home = (x, y);
            self.mon_rect = r;
            if self.taskbar {
                taskbar::refresh(r);
            }
            let _ = SetWindowPos(self.hwnd, Some(HWND_TOPMOST), x + self.nudge_px, y, pw, ph, SWP_NOACTIVATE);
            self.last_key.clear(); // force a redraw
        }
    }

    /// Hide while a full-screen app (game, video) is in front on the primary monitor.
    fn check_fullscreen(&mut self) {
        if self.fs_checked.elapsed() < Duration::from_millis(400) {
            return;
        }
        self.fs_checked = Instant::now();
        self.raise_over_taskbar();
        if self.games_at.elapsed() > Duration::from_secs(60) {
            self.games = reg::game_exes();
            self.games_at = Instant::now();
        }
        self.fs_hidden = unsafe { foreground_is_fullscreen(self.hwnd) };
        let exe = foreground_exe().unwrap_or_default();
        // full screen and not a browser / video player, or a known game even in a window
        self.fs_game = (self.fs_hidden && !is_video_app(&exe)) || (!exe.is_empty() && is_known_game(&exe, &self.games));
        self.fs_hidden |= self.fs_game;
        // while the island shows in captures the open panel would read itself: wait until it closes
        if self.taskbar && self.tb_sampled.elapsed() > Duration::from_secs(2) && !(self.capture && self.open) {
            self.tb_sampled = Instant::now();
            self.sample_taskbar_color();
        }
    }

    /// Pomodoro: seconds left and whether this is a focus round.
    fn timer_left(&self) -> Option<(u64, bool)> {
        self.timer.map(|(end, _, focus)| (end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64, focus))
    }

    /// Pomodoro button: start a 25 minute focus round, or stop the one running.
    fn toggle_timer(&mut self) {
        self.timer = match self.timer {
            Some(_) => None,
            None => Some((Instant::now() + FOCUS, FOCUS, true)),
        };
    }

    /// A focus round ends in a 5 minute break; the break ends the timer.
    fn step_timer(&mut self) {
        let Some((end, _, focus)) = self.timer else { return };
        if Instant::now() < end {
            return;
        }
        if focus {
            self.timer = Some((Instant::now() + BREAK, BREAK, false));
            self.show(Act::Info {
                icon: '\u{E916}',
                label: tr("Focus done", "Xong phiên tập trung").into(),
                state: tr("5 min break", "Nghỉ 5 phút").into(),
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
        let blink = if now >= self.blink_at && matches!(self.eye_mood, Mood::Normal | Mood::Tired) {
            eyes::blink_curve(now.saturating_duration_since(self.blink_at).as_secs_f32() / BLINK.as_secs_f32())
        } else {
            0.0
        };
        let mood = if now < self.happy_until { Mood::Happy } else { self.eye_mood };
        Eyes { look: self.eye_look, blink, mood, charging: self.eye_charging }
    }

    /// Eyes: pick a mood, ease toward the cursor, blink now and then. True while they move
    /// (or a blink is about to start), so the frame loop runs at the display rate.
    fn step_eyes(&mut self, dt: f32, info: &SysInfo) -> bool {
        let now = Instant::now();
        let idle = sys::idle_secs();
        let night = (0..5).contains(&sys::local_hour());
        self.eye_charging = info.battery.is_some_and(|b| b.charging);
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
        let (x, y, _, h) = self.shape();
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r).ok() };
        let s = self.canvas.scale;
        let target = sys::cursor_pos().map_or((0.0, 0.0), |(cx, cy)| {
            let dx = (cx - r.left) as f32 / s - (x + 30.0);
            let dy = (cy - r.top) as f32 / s - (y + h / 2.0);
            ((dx / 250.0).clamp(-1.0, 1.0), (dy / 150.0).clamp(-1.0, 1.0))
        });
        let k = (dt * 12.0).min(1.0);
        let old = self.eye_look;
        self.eye_look.0 += (target.0 - old.0) * k;
        self.eye_look.1 += (target.1 - old.1) * k;
        let moving = (self.eye_look.0 - target.0).abs() > 0.01 || (self.eye_look.1 - target.1).abs() > 0.01;
        if now >= self.blink_at + BLINK {
            // next blink in 2.5..6.5 s; now and then a quick double blink
            let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
            let gap = if n % 5 == 0 { 320 } else { 2500 + n % 4000 };
            self.blink_at = now + Duration::from_millis(gap as u64);
        }
        // wake a little early so the blink starts on its first frame
        moving || (now + Duration::from_millis(80) >= self.blink_at && now < self.blink_at + BLINK)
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
        if col != self.tb_color || light != self.tb_light || row != self.tb_row {
            self.dirty = true;
        }
        self.tb_color = col;
        self.tb_light = light;
        self.tb_row = row;
        self.tb_row_x0 = r.left;
    }

    /// The taskbar color under logical x of the window, from the last sampled row.
    fn tb_at(&self, xl: f32) -> Option<Rgb> {
        let abs = self.home.0 + self.nudge_px + (xl * self.canvas.scale) as i32;
        self.tb_row.get(usize::try_from(abs - self.tb_row_x0).ok()?).copied()
    }

    fn set_shown(&mut self, show: bool) {
        if show != self.shown {
            self.shown = show;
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

    /// The global cursor in this window's logical coordinates.
    fn local_cursor(&self) -> Option<(f32, f32)> {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r).ok()? };
        let s = self.canvas.scale;
        sys::cursor_pos().map(|(x, y)| ((x - r.left) as f32 / s, (y - r.top) as f32 / s))
    }

    /// Is the global cursor over the island (with `pad` logical px around it)?
    fn cursor_over(&self, pad: f32) -> bool {
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.hwnd, &mut r).ok() };
        let s = self.canvas.scale;
        sys::cursor_pos()
            .map(|(x, y)| ((x - r.left) as f32 / s, (y - r.top) as f32 / s))
            .is_some_and(|p| self.contains(p, pad))
    }

    /// Hold Ctrl with the cursor on the closed island: it fades and lets clicks through to
    /// what is behind it (browser tabs, close buttons) until the cursor moves away.
    fn update_peek(&mut self) {
        let peek = self.shown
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
        let Some((w, h, px)) = controls::capture_screen() else {
            events::emit(Event::Screenshot(false));
            return;
        };
        let copied = clip::write_image(self.hwnd, w, h, &px);
        std::thread::spawn(move || {
            let saved = controls::save_png(w, h, &px).is_some();
            events::emit(Event::Screenshot(saved || copied));
        });
    }

    /// Ask for lyrics when the track changes; returns (current line, next line).
    fn lyric_lines(&mut self, info: &SysInfo) -> Option<(String, String)> {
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
        let l = guard.as_ref().filter(|l| l.key == key)?;
        let pos = m.position_now();
        match lyrics::line_at(&l.lines, pos) {
            Some(i) => {
                let cur = l.lines[i].1.clone();
                let next = l.lines.get(i + 1).map(|x| x.1.clone()).unwrap_or_default();
                Some((if cur.is_empty() { "♪".into() } else { cur }, next))
            }
            None => Some(("♪".into(), l.lines.first().map(|x| x.1.clone()).unwrap_or_default())),
        }
        .filter(|_| !l.lines.is_empty())
    }

    /// Advance + redraw. Tells the frame loop how fast it needs to run.
    fn tick(&mut self) -> Motion {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();

        while let Ok(e) = self.events.try_recv() {
            self.on_event(e);
        }
        self.poll_keys();
        self.check_fullscreen();
        if self.shot_at.is_some_and(|t| Instant::now() >= t) {
            self.shot_at = None;
            self.take_shot();
        }
        self.set_shown(!self.user_hidden && !self.fs_hidden && self.shot_at.is_none());
        self.update_peek();
        self.step_hold();
        self.pill_hover = !self.open && self.cursor_over(0.0);
        self.set_click_through(self.peek);
        if !self.shown {
            self.open = false;
            self.act = None;
            return Motion::Still;
        }
        if self.act.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.act = None;
        }
        // Ask box: typing ends when the panel closes or leaves the tab; collect a late answer
        if self.ask_focus && (!self.open || (self.tab != panel::T_ASK && self.tab != panel::T_TODO)) {
            self.ask_blur();
        }
        if let Some(r) = ask::take_result() {
            self.ask_answer = r;
            self.dirty = true;
        }

        // Click outside the open square closes it (polled globally: those clicks never reach us).
        let down = sys::left_down();
        if down && !self.was_down && self.open && self.dragging.is_none() && !self.cursor_over(2.0) {
            self.open = false;
        }
        self.was_down = down;

        let info = self.info.lock().unwrap().clone();
        match (info.mic, self.mic_since) {
            (true, None) => self.mic_since = Some(Instant::now()),
            (false, Some(_)) => self.mic_since = None,
            _ => {}
        }
        // resting the cursor on the island with media around brings up its buttons
        let calm = !self.open && self.act.is_none() && self.switch.is_none() && self.mic_since.is_none() && self.moving.is_none();
        // once up, the buttons stay until the cursor is clearly off the island (no flicker at its edge)
        let over = if self.hover_since.is_some() { !self.open && self.cursor_over(8.0) } else { self.pill_hover };
        if over && calm && info.media.is_some() {
            self.hover_since.get_or_insert_with(Instant::now);
        } else {
            self.hover_since = None;
        }
        self.ctrl_on = self.hover_since.is_some_and(|t| t.elapsed() > Duration::from_millis(350));
        let playing_now = info.media.as_ref().is_some_and(|m| m.playing);
        // the current lyric line rides in the pill (taskbar: the title when there is none)
        self.tb_line = if playing_now && !self.ctrl_on {
            let lyric = self.lyric_lines(&info).map(|l| l.0).filter(|l| l != "\u{266a}");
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
        if let Some(l) = &self.tb_line {
            self.line_w = Some((42.0 + self.canvas.text_width(l, 13.0) + 50.0).clamp(PILL_LINE_MIN, PILL_LINE_MAX));
        } else if !self.ctrl_on || !playing_now {
            self.line_w = None;
        }
        // resting on a tab icon switches to that page
        if self.open {
            match self.hovered() {
                Some(Hit::Tab(t)) if t != self.tab => match self.tab_hover {
                    Some((h, since)) if h == t => {
                        if since.elapsed() > Duration::from_millis(260) {
                            self.tab = t;
                            self.slider = None;
                            self.tab_hover = None;
                            self.dirty = true;
                        }
                    }
                    _ => self.tab_hover = Some((t, Instant::now())),
                },
                _ => self.tab_hover = None,
            }
        }
        self.step_timer();
        self.step_reminders(&info);
        let dots = info.mic as u8 + info.cam as u8;
        let (target_view, target) = if self.switch.is_some() {
            // switching edges: shrink to a dot on the way out
            (View::Pill, (PILL_H, PILL_H))
        } else if self.open {
            (View::Square, SQUARE)
        } else if let Some((a, _)) = &self.act {
            self.act_draw = Some(a.clone());
            // taskbar mode: activities stretch sideways inside the taskbar, pill-high
            let (w, h) = a.size();
            (View::Act(a.kind()), if self.taskbar { (w, PILL_H) } else { (w, h) })
        } else if self.mic_since.is_some() {
            (View::Call, (PILL_CALL_W + DOT_W * info.cam as u8 as f32, PILL_H))
        } else {
            // paused music counts as idle: the eyes come back, the bars only show while playing
            let playing = info.media.as_ref().is_some_and(|m| m.playing);
            // the wide taskbar music pill keeps its width when the buttons come up, so it never
            // shrinks out from under the cursor (which would drop the hover and grow it back, in a loop)
            let base = if playing {
                self.line_w.unwrap_or(PILL_MUSIC_W)
            } else if self.minimal && self.timer.is_none() && !eyes::off() {
                PILL_MIN_W
            } else {
                PILL_IDLE_W
            };
            let base = if self.ctrl_on { base.max(PILL_CTRL_W) } else { base };
            (View::Pill, (base + DOT_W * dots as f32, PILL_H))
        };

        // taskbar mode: the open panel floats above the taskbar
        let lift_to = if self.taskbar && target_view == View::Square { self.float_lift() } else { 0.0 };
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
        let mut left = dt;
        while left > 0.0 {
            let s = left.min(SUB);
            self.w.step(target.0, s);
            self.h.step(target.1, s);
            self.lift.step(lift_to, s);
            self.nudge.step(nudge_to, s);
            // wait for the dot to shrink a little before it starts sliding out
            if self.switch.is_none() || self.w.pos < target.0 + 40.0 {
                self.drop.step(drop_to, s);
            }
            left -= s;
        }
        if let Some(on) = self.switch {
            if self.drop.pos >= drop_to - 1.0 {
                self.finish_switch(on);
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
            self.nudge_px = px;
            unsafe {
                let _ = SetWindowPos(self.hwnd, None, self.home.0 + px, self.home.1, 0, 0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }

        // Content: old content fades out fast, the new one fades in once the shape is close.
        if self.view != target_view {
            self.content_a = (self.content_a - dt * 12.0).max(0.0);
            if self.content_a == 0.0 {
                self.view = target_view;
            }
        } else if (self.w.pos - target.0).abs() < 28.0 && (self.h.pos - target.1).abs() < 28.0 {
            self.content_a = (self.content_a + dt * 7.0).min(1.0);
        }
        let fading = self.view != target_view || self.content_a < 1.0;
        // a tab change: the highlight slides over and the new page eases in
        if self.tab != self.tab_shown {
            self.tab_from = if self.open && self.view == View::Square { self.tab_shown } else { self.tab };
            self.tab_shown = self.tab;
            self.tab_at = Instant::now();
        }
        let tab_moving = self.tab_progress() < 1.0;
        if tab_moving {
            self.dirty = true;
        }
        let animating = !settled || fading || tab_moving;

        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // idle eyes: follow the cursor and blink (30 fps while they move)
        let eyes_on = self.view == View::Pill && !playing && !eyes::off();
        let eyes_moving = eyes_on && self.step_eyes(dt, &info);
        let eyes_key = if eyes_on {
            let e = self.eyes();
            format!("{:.2},{:.2},{:.3},{:?},{}", e.look.0, e.look.1, e.blink, e.mood, e.charging)
        } else {
            String::new()
        };
        // taskbar mode: activity cards show a running countdown bar
        let bars_moving = (playing && self.view == View::Pill)
            || (self.taskbar && matches!(self.view, View::Act(_)) && self.act.is_some());

        // Only redraw when something visible changed. The open panel and the small live views
        // (call timer) also refresh a few times a second for clocks / lyrics / levels.
        let live = matches!(self.view, View::Square | View::Call);
        let periodic = live && self.last_render.elapsed() >= Duration::from_millis(250);
        let key = format!(
            "{}|{}|{:.2}|{:.2}|{:.2}|{:.2}|{:?}|{:.3}|{}|{:?}|{:?}|{:?}|{:?}|{}{}|{}",
            format!("{eyes_key}|{}|{:?}|{:?}|{}", self.ctrl_on, self.tb_line, self.timer_left(), info.media.as_ref().is_some_and(|m| m.cover.is_some())),
            self.pill_hover,
            self.w.pos,
            self.h.pos,
            self.lift.pos,
            self.drop.pos,
            self.view,
            self.content_a,
            info.clock,
            info.media.as_ref().map(|m| (&m.title, &m.artist, m.playing)),
            info.battery.map(|b| (b.percent, b.charging)),
            self.hovered(),
            self.act_draw,
            info.mic,
            info.cam,
            i18n::is_vi(),
        );
        if key != self.last_key || bars_moving || self.dirty || periodic {
            self.render(&info);
            self.present();
            snap(&self.canvas);
            self.last_key = key;
            self.dirty = false;
            self.last_render = Instant::now();
        }

        if animating || eyes_moving {
            Motion::Shape
        } else if bars_moving {
            Motion::Bars
        } else {
            Motion::Still
        }
    }

    fn render(&mut self, info: &SysInfo) {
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
        // taskbar mode: colors of the taskbar under the panel's bottom edge, 2 px columns,
        // each band as tall as the panel's outline allows there (shorter under the curved feet)
        let mut band: Vec<(f32, f32, Rgb)> = Vec::new();
        if self.taskbar && k > 0.0 && self.tb_color.is_some() && !self.tb_light {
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
        }
        let solid = if self.taskbar { (self.drop.pos / self.hide_dist()).clamp(0.0, 1.0) } else { 0.0 };
        {
            let c = &mut self.canvas;
            c.clear();
            let pill_r = (h / 2.0).min(SQUARE_RADIUS);
            // a light taskbar blends only the closed island; its panel stays a dark floating card
            let blend = if self.taskbar && !(self.tb_light && k > 0.0) { self.tb_color } else { None };
            if let Some(col) = blend {
                // taskbar mode on a dark taskbar: the closed island is see-through (alpha just
                // above 0 so it still takes clicks), so the live taskbar shows behind its content;
                // the panel grows out of the taskbar and meets it in the taskbar's own colors
                let jy = WIN_H - self.tb_h; // the taskbar's top edge
                let r = pill_r + (CARD_RADIUS.min(h / 2.0) - pill_r) * k;
                const CLEAR: f32 = 1.5 / 255.0;
                if k > 0.0 && y < jy - r {
                    let f = 14.0 * k;
                    let lit = |v: u8, t: f32| (v as f32 + (255.0 - v as f32) * t) as u8;
                    let top = [lit(col[0], 0.07), lit(col[1], 0.07), lit(col[2], 0.07)];
                    // solid fills only: a gradient shader over the whole panel costs ~1 ms each
                    for i in 1..=3 {
                        let g = i as f32 * 2.5;
                        let p = draw::standing_path(x - g, y - g + 2.0, w + 2.0 * g, jy - 18.0, jy - 18.0, r + g, 0.0, true);
                        c.fill(p, BLACK, 0.06 * k);
                    }
                    let body = draw::standing_path(x, y, w, jy, jy + TB_SEAM, r, f, true);
                    c.fill(body, col, 1.0);
                    // a slightly lighter top, fading out over its first 90 px
                    let lit_h = (jy - y).min(90.0);
                    c.fill_vgrad(draw::rrect_path(x, y, w, lit_h, r), y, top, 1.0, y + lit_h, col, 1.0);
                    // the last few px take the color of the taskbar right below, column by column
                    c.taskbar_band(&band, 2.0, jy, TB_SEAM);
                    let rim = draw::standing_path(x + 0.5, y + 0.5, w - 1.0, jy, jy, r, f, false);
                    c.stroke_vgrad(rim, 1.0, y, WHITE, 0.16 * k, jy - f, WHITE, 0.0);
                    c.rect(x - f, jy + TB_SEAM, w + 2.0 * f, WIN_H - jy - TB_SEAM, BLACK, CLEAR);
                } else if k > 0.0 {
                    c.rrect(x, y, w, h, r, col, 1.0);
                    let mid = y + h / 2.0;
                    c.rect(x, mid, w, (jy - mid).max(0.0), col, 1.0);
                    c.rect(x, jy.max(mid), w, WIN_H - jy.max(mid), BLACK, CLEAR);
                } else {
                    // switching edges: the dot turns solid so the slide stays visible
                    c.rrect(x, y, w, h, pill_r, BLACK, solid.max(CLEAR));
                    if view == View::Pill && self.pill_hover {
                        // like a taskbar button under the cursor
                        c.rrect(x, y + 3.0, w, h - 6.0, (h - 6.0) / 2.0, WHITE, 0.07);
                    }
                }
            } else if k > 0.0 {
                // taskbar mode: a card lifted off the taskbar, with a soft shadow and a hairline rim
                let r = pill_r + (CARD_RADIUS.min(h / 2.0) - pill_r) * k;
                for i in 1..=5 {
                    let g = i as f32 * 2.0;
                    c.rrect(x - g, y - g + 3.0, w + 2.0 * g, h + 2.0 * g, r + g, BLACK, 0.06 * k);
                }
                c.rrect(x, y, w, h, r, WHITE, 0.14 * k);
                c.rrect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, r - 1.0, CARD_BG, 1.0);
            } else if !self.taskbar {
                // top edge: a notch hanging from the screen edge, its sides curving into it;
                // the bottom corners grow rounder as it opens
                let r = (h / 2.0).min((14.0 + (h - 40.0).max(0.0) * 0.06).min(30.0));
                c.fill(draw::hanging_path(x, y, w, y + h, r, 10.0), BLACK, 1.0);
            } else {
                c.rrect(x, y, w, h, pill_r, BLACK, 1.0);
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
        if a > 0.01 {
            match view {
                View::Pill => {
                    let playing = info.media.as_ref().is_some_and(|m| m.playing);
                    let eyes = (!playing && !eyes::off()).then(|| self.eyes());
                    let timer = self.timer_left();
                    let opts = PillOpts { eyes, ctrl: self.ctrl_on, hover, line: self.tb_line.as_deref(), timer, minimal: self.minimal };
                    draw_pill(&mut self.canvas, info, (x, y, w, h), a, t, &opts, &mut hits)
                }
                View::Call | View::Square => {
                    let audio = audio::state();
                    let ctx = panel::Ctx {
                        info,
                        tab: self.tab,
                        hover,
                        lyric,
                        weather: if self.tab == panel::T_WEATHER { self.weather.lock().unwrap().clone() } else { None },
                        audio,
                        volume: self.vol_drag.unwrap_or(audio.level),
                        bright: controls::brightness(),
                        slider: self.slider,
                        seek: self.seek_drag,
                        taskbar: self.taskbar,
                        settings: if self.tab == panel::T_SETTINGS {
                            (self.notif_on.load(Ordering::Relaxed), reg::autostart(), self.capture)
                        } else {
                            (false, false, false)
                        },
                        ui: ((self.ui_scale * 100.0).round() as u32, self.minimal),
                        timer: self.timer_left(),
                        ask: (&self.ask_text, &self.ask_answer, self.ask_focus),
                        alarm: self.alarm,
                        break_every: self.break_every,
                        todos: &self.todos,
                        todo: (&self.todo_text, self.ask_focus),
                        update: if self.tab == panel::T_SETTINGS { update::available().map(|u| u.0) } else { None },
                        bt: if self.tab == panel::T_HOME { bt::devices() } else { Vec::new() },
                        dark: self.dark,
                        clips: &self.clips,
                        hold: self.clip_hold(),
                        tab_anim: (self.tab_from, self.tab_progress()),
                        place: (self.align_index(), self.drag_lock),
                        shelf: if self.tab == panel::T_SHELF { shelf::items() } else { Vec::new() },
                        phone: remote::info(),
                        clients: remote::clients(),
                        scale: self.canvas.scale,
                    };
                    if view == View::Call {
                        let secs = self.mic_since.map(|s| s.elapsed().as_secs()).unwrap_or(0);
                        let w2 = w - DOT_W * info.cam as u8 as f32;
                        panel::draw_call(&mut self.canvas, &ctx, secs, (x, y, w2, h), a, &mut hits);
                        draw_dots(&mut self.canvas, &SysInfo { mic: false, ..info.clone() }, x + w - 16.0, y + h / 2.0, a);
                    } else {
                        panel::draw(&mut self.canvas, &ctx, (x, y + slide, w, h), a, &mut hits);
                    }
                }
                View::Act(_) => {
                    if let Some(act) = &act {
                        draw_act(&mut self.canvas, act, (x, y + slide * 0.5, w, h), a);
                    }
                }
            }
        }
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
        let dst = unsafe { std::slice::from_raw_parts_mut(self.dib_bits, src.len()) };
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = s[3];
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: if self.peek { 40 } else { 255 },
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let screen = GetDC(None);
            let _ = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                None,
                Some(&SIZE { cx: w, cy: h }),
                Some(self.dib_dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
        }
    }

    /// One setting changed, from the settings page or the tray menu.
    fn apply_setting(&mut self, s: panel::Setting) {
        use panel::Setting;
        match s {
            Setting::Lang(vi) => {
                i18n::set_vi(vi);
                reg::set_dword(reg::SETTINGS, "Language", vi as u32);
                self.last_key.clear();
            }
            Setting::Dock(on) => self.set_taskbar(on),
            Setting::Notif => {
                let on = !self.notif_on.load(Ordering::Relaxed);
                self.notif_on.store(on, Ordering::Relaxed);
                reg::set_bool("ShowNotifications", on);
            }
            Setting::Autostart => reg::set_autostart(!reg::autostart()),
            Setting::Capture => {
                self.capture = !self.capture;
                reg::set_bool("ShowInCapture", self.capture);
                set_capture(self.hwnd, self.capture);
            }
            Setting::EyeStyle(i) => {
                eyes::set_style(i);
                self.last_key.clear();
            }
            Setting::EyeColor(i) => {
                eyes::set_color(i);
                self.last_key.clear();
            }
            Setting::Size(i) => {
                let pct = panel::SIZES[i];
                self.ui_scale = pct as f32 / 100.0;
                reg::set_dword(reg::SETTINGS, "UiScale", pct);
                self.place();
            }
            Setting::Minimal => {
                self.minimal = !self.minimal;
                reg::set_bool("Minimal", self.minimal);
            }
            Setting::DragLock => {
                self.drag_lock = !self.drag_lock;
                reg::set_bool("DragLock", self.drag_lock);
            }
            Setting::Align(i) => self.align_to(i),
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
        };
        match tray::menu(self.hwnd, &st) {
            tray::CMD_TOGGLE => self.user_hidden = !self.user_hidden,
            tray::CMD_NOTIF => self.apply_setting(Setting::Notif),
            tray::CMD_LANG_EN => self.apply_setting(Setting::Lang(false)),
            tray::CMD_LANG_VI => self.apply_setting(Setting::Lang(true)),
            tray::CMD_AUTOSTART => self.apply_setting(Setting::Autostart),
            tray::CMD_TASKBAR => self.apply_setting(Setting::Dock(!self.taskbar)),
            tray::CMD_CAPTURE => self.apply_setting(Setting::Capture),
            cmd if (tray::CMD_EYE_STYLE..tray::CMD_EYE_STYLE + eyes::STYLES).contains(&cmd) => {
                self.apply_setting(Setting::EyeStyle(cmd - tray::CMD_EYE_STYLE))
            }
            cmd if (tray::CMD_EYE_COLOR..tray::CMD_EYE_COLOR + eyes::COLORS.len()).contains(&cmd) => {
                self.apply_setting(Setting::EyeColor(cmd - tray::CMD_EYE_COLOR))
            }
            tray::CMD_QUIT => unsafe {
                let _ = DestroyWindow(self.hwnd);
            },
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
    /// Pomodoro: seconds left and whether it is a focus (not a break) round
    timer: Option<(u64, bool)>,
    /// minimal notch: the idle eyes alone, no clock
    minimal: bool,
}

pub const TIMER_FOCUS: Rgb = [255, 159, 10];

fn draw_pill(c: &mut Canvas, info: &SysInfo, (x, y, w, h): (f32, f32, f32, f32), a: f32, t: f32, o: &PillOpts, hits: &mut Hits) {
    let cy = y + h / 2.0;
    let dots = (info.mic as u8 + info.cam as u8) as f32;
    draw_dots(c, info, x + w - 16.0, cy, a);
    let right = x + w - dots * DOT_W; // content area ends here
    // the clock, or the Pomodoro countdown while one runs
    let (clock, clock_col) = match o.timer {
        Some((left, focus)) => (mmss(left as f64), if focus { TIMER_FOCUS } else { GREEN }),
        None => (info.clock.clone(), WHITE),
    };
    let bars = |c: &mut Canvas, bx0: f32| {
        for k in 0..4 {
            let amp = (t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5;
            let bh = 4.0 + 10.0 * amp;
            c.rrect(bx0 + k as f32 * 5.5, cy - bh / 2.0, 3.0, bh, 1.5, GREEN, a);
        }
    };
    if o.ctrl {
        // hover: media buttons right on the island
        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // the wide taskbar pill keeps its cover on the left, so nothing jumps under the cursor
        if right - x > 250.0 {
            if let Some(px) = info.media.as_ref().and_then(|m| m.cover.as_ref()) {
                c.image(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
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
                c.image(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
                x + 42.0
            } else {
                c.rrect(x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, GREEN, a * 0.18);
                if !c.icon('\u{EC4F}', x + 21.0, cy, 12.0, GREEN, a) {
                    c.circle(x + 21.0, cy, 3.0, GREEN, a);
                }
                x + 42.0
            };
            let line = c.fit(o.line.unwrap_or_default(), 13.0, right - 44.0 - tx);
            c.text(&line, tx, cy, 13.0, 0.0, 0.5, WHITE, a);
            bars(c, right - 36.0);
        }
        Some(_) => {
            c.text(&clock, x + 20.0, cy, 14.0, 0.0, 0.5, clock_col, a);
            bars(c, right - 38.0);
        }
        None => match o.eyes {
            // idle: the eyes on the left, the clock beside them
            Some(e) if o.minimal && o.timer.is_none() => eyes::draw(c, e, (x + right) / 2.0, cy, a),
            Some(e) => {
                eyes::draw(c, e, x + 30.0, cy, a);
                c.text(&clock, (x + 48.0 + right - 8.0) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a);
            }
            None => c.text(&clock, (x + right) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a),
        },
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
            c.circle(x + 28.0, cy, 15.0, TIMER_FOCUS, a * 0.25);
            if !c.icon(remind::IC_ALARM, x + 28.0, cy, 16.0, TIMER_FOCUS, a) {
                c.circle(x + 28.0, cy, 5.0, TIMER_FOCUS, a);
            }
            let hint = remind::stop_hint();
            let hw = c.text_width(hint, 12.0);
            let head = c.fit(&format!("{time}   {label}"), 14.0, w - 56.0 - hw - 30.0);
            c.text(&head, x + 54.0, cy, 14.0, 0.0, 0.5, WHITE, a);
            c.text(hint, right, cy, 12.0, 1.0, 0.5, WHITE, a * 0.6);
        }
        Act::Info { icon, label, state, on } => {
            if !c.icon(*icon, x + 28.0, cy, 17.0, WHITE, a) {
                c.circle(x + 28.0, cy, 5.0, WHITE, a);
            }
            let sw = c.text_width(state, 12.0);
            let label = c.fit(label, 13.0, w - 54.0 - sw - 30.0);
            c.text(&label, x + 54.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Notif { app, title, body } if h < 50.0 => {
            // one line (taskbar mode): app badge, title, then as much of the body as fits
            let ax = x + 22.0;
            c.circle(ax, cy, 11.0, app_color(app), a);
            let initial: String = app.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
            c.text(&initial, ax, cy, 12.0, 0.5, 0.5, WHITE, a);
            let tx = x + 42.0;
            let room = x + w - 18.0 - tx;
            let title = c.fit(if title.is_empty() { app } else { title }, 13.0, room * 0.55);
            c.text(&title, tx, cy, 13.0, 0.0, 0.5, WHITE, a);
            let bx = tx + c.text_width(&title, 13.0) + 8.0;
            let body = c.fit(body, 12.0, x + w - 18.0 - bx);
            c.text(&body, bx, cy, 12.0, 0.0, 0.5, WHITE, a * 0.6);
        }
        Act::Notif { app, title, body } => {
            let (ax, acy) = (x + 34.0, cy);
            c.circle(ax, acy, 18.0, app_color(app), a);
            let initial: String = app.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
            c.text(&initial, ax, acy, 17.0, 0.5, 0.5, WHITE, a);
            let tx = x + 62.0;
            let tw = x + w - 22.0 - tx;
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
        MediaCmd::Seek(_) => {}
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

fn is_video_app(path: &str) -> bool {
    let exe = path.rsplit(['\\', '/']).next().unwrap_or("");
    matches!(
        exe,
        "msedge.exe" | "chrome.exe" | "firefox.exe" | "brave.exe" | "opera.exe" | "vivaldi.exe" | "arc.exe"
            | "vlc.exe" | "mpc-hc64.exe" | "mpc-be64.exe" | "potplayermini64.exe" | "mpv.exe" | "wmplayer.exe"
            | "microsoft.media.player.exe" | "video.ui.exe" | "applicationframehost.exe" | "netflix.exe"
    )
}

/// A game even when it runs in a window: Windows lists it as a game, or it lives in a Steam library.
fn is_known_game(path: &str, games: &[String]) -> bool {
    games.iter().any(|g| g == path) || path.contains(r"\steamapps\common\")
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

/// Debug: with env ISLAND_SNAP=<file.png>, save what the island shows after every redraw
/// (so the file always holds the last frame, also the one an animation settles on).
fn snap(c: &Canvas) {
    thread_local! {
        static PATH: Option<String> = std::env::var("ISLAND_SNAP").ok();
    }
    PATH.with(|p| {
        if let Some(path) = p {
            let _ = c.pm.save_png(path);
        }
    });
}

/// Debug: with env ISLAND_DEMO=1, cycle through every activity (for testing / screenshots).
fn spawn_demo() {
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
            });
            wait(5200);
        }
    });
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut b) = cell.try_borrow_mut() {
            if let Some(app) = b.as_mut() {
                f(app);
            }
        }
    });
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => with_app(|a| {
            let x = (lp.0 & 0xffff) as i16 as f32 / a.canvas.scale;
            let y = ((lp.0 >> 16) & 0xffff) as i16 as f32 / a.canvas.scale;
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
        WM_KILLFOCUS => with_app(|a| a.ask_blur()),
        WM_MOUSEWHEEL => with_app(|a| a.on_wheel((wp.0 >> 16) as u16 as i16)),
        WM_LBUTTONDOWN => with_app(|a| a.on_down()),
        WM_LBUTTONUP => with_app(|a| a.on_up()),
        WM_CAPTURECHANGED => with_app(|a| {
            // our own ReleaseCapture in on_up comes here too, after `moving` was taken
            if a.moving.take().is_some_and(|m| m.3) {
                a.save_offset();
            }
            a.dragging = None;
            a.vol_drag = None;
        }),
        WM_CLIPBOARDUPDATE => with_app(|a| a.on_clipboard()),
        shelf::WM_SHELF => with_app(|a| a.on_shelf(wp.0 == 2)),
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
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => with_app(|a| a.place()),
        WM_DESTROY => {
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

fn main() -> windows::core::Result<()> {
    // `mig.exe --write-icon assets\mig.ico`: export the app icon (used to build the exe's icon)
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--write-icon") {
        if let Some(path) = args.get(i + 1) {
            let _ = std::fs::write(path, draw::app_icon_ico());
        }
        return Ok(());
    }
    unsafe {
        // one island at a time
        let _mutex = CreateMutexW(None, true, w!("Local\\RustDynamicIsland.SingleInstance"))?;
        if windows::Win32::Foundation::GetLastError() == windows::Win32::Foundation::ERROR_ALREADY_EXISTS {
            return Ok(());
        }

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
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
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
        // keep the island out of screenshots, recordings and screen sharing (Windows 10 2004+)
        set_capture(hwnd, reg::get_bool("ShowInCapture", false));
        let dib_dc = CreateCompatibleDC(None);
        let (dib_bmp, dib_bits) = make_dib(dib_dc, &canvas).ok_or_else(windows::core::Error::from_thread)?;
        SelectObject(dib_dc, dib_bmp.into());

        let events_rx = events::init();
        events::set_wake_window(hwnd);
        let (info, cmd) = sys::spawn();
        audio::spawn();
        bt::spawn();
        eyes::load();
        reg::migrate_autostart();
        taskbar::spawn();
        update::spawn();
        let notif_on = Arc::new(AtomicBool::new(reg::get_bool("ShowNotifications", true)));
        notify::spawn(notif_on.clone());
        spawn_demo();
        let (lyrics, lyrics_tx) = lyrics::spawn();
        let weather = weather::spawn();
        controls::spawn_brightness();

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
            last: Instant::now(),
            start: Instant::now(),
            open: false,
            tab: panel::T_HOME,
            was_down: false,
            mouse: None,
            hits: Hits(Vec::new()),
            press: None,
            dragging: None,
            vol_drag: None,
            seek_drag: None,
            slider: None,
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
            games: Vec::new(),
            games_at: Instant::now() - Duration::from_secs(3600),
            click_through: false,
            peek: false,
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
            home: (0, 0),
            mon_rect: RECT::default(),
            tb_color: None,
            tb_light: false,
            tb_sampled: Instant::now() - Duration::from_secs(10),
            capture: reg::get_bool("ShowInCapture", false),
            ui_scale: reg::get_dword(reg::SETTINGS, "UiScale").unwrap_or(115).clamp(100, 150) as f32 / 100.0,
            minimal: reg::get_bool("Minimal", false),
            drag_lock: reg::get_bool("DragLock", false),
            line_w: None,
            tab_hover: None,
            alarm: remind::alarm(),
            alarm_fired: (0, 0, 0),
            ringing: false,
            break_every: remind::break_every(),
            break_since: Instant::now(),
            todos: remind::todos(),
            todo_text: String::new(),
            pill_hover: false,
            tb_row: Vec::new(),
            tb_row_x0: 0,
            eye_look: (0.0, 0.0),
            blink_at: Instant::now() + Duration::from_secs(3),
            happy_until: Instant::now(),
            eye_mood: Mood::Normal,
            eye_charging: false,
            hover_since: None,
            ctrl_on: false,
            tb_line: None,
            timer: None,
            wheel_acc: 0,
            pulled: false,
            ask_text: String::new(),
            ask_answer: String::new(),
            ask_focus: false,
            wheel_vol: None,
            tb_h: 48.0,
            moving: None,
            shown: false,
            fs_checked: Instant::now() - Duration::from_secs(1),
            notif_on,
            msg_mingkey: RegisterWindowMessageW(w!("MingKey.Mode")),
            msg_taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            lyrics,
            lyrics_tx,
            lyrics_key: String::new(),
            weather,
            clips: clip::load_pins(),
            press_at: Instant::now(),
            tab_shown: 0,
            tab_from: 0,
            tab_at: Instant::now(),
            mic_since: None,
            shot_at: None,
            dark: controls::dark_mode(),
        };
        APP.with(|c| *c.borrow_mut() = Some(app));
        with_app(|a| {
            a.canvas.scale = 0.0; // force place() to size everything for the real DPI
            a.place();
        });
        tray::add(hwnd);
        shelf::register(hwnd);
        let _ = AddClipboardFormatListener(hwnd);

        // Frame loop: while moving, render once per display refresh (DwmFlush waits for vsync);
        // when still, sleep until input arrives or 60 ms pass (for clock / outside-click polling).
        let mut msg = MSG::default();
        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let mut motion = Motion::Still;
            with_app(|a| motion = a.tick());
            frame_log(motion == Motion::Shape);
            match motion {
                // island resizing: one frame per display refresh
                Motion::Shape => {
                    if DwmFlush().is_err() {
                        std::thread::sleep(Duration::from_millis(8));
                    }
                }
                // only the music bars move: 30 fps is plenty, wake early on input
                Motion::Bars => {
                    MsgWaitForMultipleObjects(None, false, 33, QS_ALLINPUT);
                }
                Motion::Still => {
                    MsgWaitForMultipleObjects(None, false, IDLE_MS, QS_ALLINPUT);
                }
            }
        }
    }
}
