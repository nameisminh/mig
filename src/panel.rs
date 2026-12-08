//! The open island: a tab bar with seven small pages and a settings page, plus the call pill.
//! Every clickable thing is recorded as a hit rect while drawing, so layout lives in one place.

use std::sync::Arc;

use crate::draw::{self, BLACK, Canvas, Rgb, WHITE};
use crate::i18n::{self, tr};
use crate::sys::{MediaCmd, SysInfo};
use crate::{CAM_GREEN, GREEN, MIC_ORANGE, RED, audio, remote, shelf, weather};

pub const TABS: u8 = 10;
pub const T_HOME: u8 = 0;
pub const T_WEATHER: u8 = 1;
pub const T_CONTROLS: u8 = 2;
pub const T_CLIP: u8 = 3;
pub const T_SHELF: u8 = 4;
pub const T_PHONE: u8 = 5;
pub const T_ASK: u8 = 6;
/// alarm, break reminder and to-do list
pub const T_TODO: u8 = 7;
/// the gear at the end of the tab bar
pub const T_SETTINGS: u8 = 8;
/// the computer's load, a countdown, the world clock, a note
pub const T_WIDGET: u8 = 9;
/// size setting choices, percent
/// The island's size range and step (Settings → Look), percent.
pub const SIZE_MIN: u32 = 80;
pub const SIZE_MAX: u32 = 150;
pub const SIZE_STEP: u32 = 5;

/// Tab-bar buttons. A group holds one page or two (switched at the top of the page); the gear
/// (settings) always comes last and is not one of these. Users can hide and reorder groups.
pub const GROUPS: usize = 6;
pub const G_PAGES: [&[u8]; GROUPS] = [&[T_HOME, T_WEATHER], &[T_CONTROLS], &[T_CLIP, T_SHELF], &[T_PHONE], &[T_ASK, T_TODO], &[T_WIDGET]];
const G_ICONS: [(char, &str); GROUPS] = [(IC_HOME, "H"), (IC_EQ, "C"), (IC_PASTE, "P"), (IC_PHONE, "M"), (IC_SEARCH, "?"), (IC_WIDGETS, "W")];
const IC_WIDGETS: char = '\u{ECA5}';
/// the gear, as a group number
pub const G_SETTINGS: u8 = GROUPS as u8;
/// height of the page switch above a two-page group
const SUB_H: f32 = 30.0;

/// The tab-bar group a page belongs to.
pub fn group_of(page: u8) -> u8 {
    G_PAGES.iter().position(|p| p.contains(&page)).map_or(G_SETTINGS, |g| g as u8)
}

fn page_name(page: u8) -> &'static str {
    match page {
        T_HOME => tr("Home", "Chính"),
        T_WEATHER => tr("Weather", "Thời tiết"),
        T_CLIP => tr("Clipboard", "Clipboard"),
        T_SHELF => tr("Files", "Kệ file"),
        T_ASK => tr("Ask", "Hỏi nhanh"),
        T_TODO => tr("Reminders", "Nhắc việc"),
        _ => "",
    }
}

fn group_name(g: u8) -> &'static str {
    match g {
        0 => tr("Home & weather", "Chính & thời tiết"),
        1 => tr("Controls", "Điều khiển"),
        2 => tr("Clipboard & files", "Clipboard & kệ file"),
        3 => tr("Phone", "Điện thoại"),
        4 => tr("Ask & reminders", "Hỏi & nhắc việc"),
        _ => tr("Widgets", "Widget"),
    }
}

const PAD: f32 = 22.0;
const TOP_BAR: f32 = 60.0;

const IC_HOME: char = '\u{E80F}';
const IC_IMAGE: char = '\u{E91B}';
const IC_SEARCH: char = '\u{E721}';
const IC_SUN: char = '\u{E706}';
const IC_MOON: char = '\u{E708}';
const IC_CLOUD: char = '\u{E753}';
const IC_EQ: char = '\u{E9E9}';
const IC_PASTE: char = '\u{E77F}';
const IC_FOLDER: char = '\u{E8B7}';
const IC_PHONE: char = '\u{E8EA}';
const IC_MIC: char = '\u{E720}';
const IC_MIC_OFF: char = '\u{EC54}';
const IC_CAMERA: char = '\u{E722}';
const IC_RECORD: char = '\u{E7C8}';
const IC_OCR: char = '\u{E8C8}'; // copy
const IC_VOL: char = '\u{E767}';
const IC_MUTE: char = '\u{E74F}';
const IC_HIDE: char = '\u{ED1A}';
const IC_X: char = '\u{E711}';
const IC_TRASH: char = '\u{E74D}';
const IC_HEADSET: char = '\u{E7F6}';
const IC_TASKBAR: char = '\u{E7C4}'; // Task View
const IC_TIMER: char = '\u{E916}'; // Stopwatch
const IC_GEAR: char = '\u{E713}';
const IC_PIN: char = '\u{E718}';
const IC_VIEW: char = '\u{E890}';
const IC_BACK: char = '\u{E72B}';
const IC_FILE: char = '\u{E8A5}';
const IC_PINNED: char = '\u{E840}';
/// clipboard kinds: text (blue), pinned (pink); images use GREEN
/// The QR code stays black on white whatever the theme (one step off the base colors, so the
/// theme leaves them alone): scanners read inverted codes badly.
const QR_LIGHT: Rgb = [255, 255, 254];
const QR_DARK: Rgb = [0, 0, 1];
const CLIP_TEXT: Rgb = [77, 148, 255];
const CLIP_PIN: Rgb = [255, 110, 170];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hit {
    /// a page (the switch at the top of a two-page group)
    Tab(u8),
    /// a tab-bar button (G_SETTINGS = the gear)
    Group(u8),
    /// settings: a tab-bar button in the customize row (tap: hide / show, drag: reorder)
    TabChip(u8),
    /// settings: a Controls-tab button in the customize row (by keys::CONTROLS id; tap: hide /
    /// show, drag: reorder)
    CtrlChip(u8),
    /// jump back (false) / ahead (true) in the track
    Skip(bool),
    Media(MediaCmd),
    Volume,
    /// the progress bar on the home tab: drag or click to jump
    Seek,
    VolumeMute,
    VolumeBtn,
    Bright,
    BrightBtn,
    MicMute,
    Dark,
    Shot,
    Record,
    /// copy the text inside a region of the screen (OCR)
    Ocr,
    /// hide the playing song from the island (true) or show it again (false)
    MusicHide(bool),
    /// the lyrics: jump to the line just sung (-1), the start of this one (0), the next one (1)
    LyricJump(i8),
    /// recording settings: the computer-sound (false) or mic (true) volume slider
    RecVol(bool),
    /// recording settings: open the folder videos are saved in
    RecFolder,
    Clip(usize),
    /// pin / unpin a clip
    ClipPin(usize),
    /// the clipboard search box
    ClipSearch,
    /// look at a clip / a shelf file in full (the eye button)
    ClipView(usize),
    ShelfView(u32),
    /// the preview sheet: close it (also a click beside it), its action (Copy / Open)
    PeekClose,
    PeekAct,
    /// the sheet's close button, back (to the archive it was opened from), the image (drag
    /// to move it when zoomed), one file in the list, the link / mail / call button
    PeekX,
    PeekBack,
    PeekImage,
    PeekEntry(usize),
    PeekLink,
    /// a quick change of a clip (TOOL_*)
    PeekTool(u8),
    ClipClear,
    Shelf(u32),
    ShelfDel(u32),
    /// send this shelf file to the phone that has mig open
    ShelfPhone(u32),
    /// the phone question on the island: Accept (true) or Decline
    Offer(bool),
    /// the ringing alarm: snooze (true) or stop (false)
    AlarmBtn(bool),
    /// a notification: stop showing this app's notifications
    NotifMute,
    /// the tray card of a finished recording: the card (open it, or drag the video out) and its folder button
    ClipCard,
    /// Widget tab: cycle how an item shows on the closed island (widgets::OFF / ICON / NUMBER)
    WPin(usize),
    /// Widget tab: start typing the note (0), the countdown's name (1) or its date (2)
    WEdit(u8),
    /// Widget tab: the previous (false) or next (true) page
    WPage(bool),
    /// Widget tab: the stopwatch's start / pause (false) or reset (true)
    WWatch(bool),
    /// Widget tab: one glass of water more (true) or less
    WWater(bool),
    /// Widget tab: copy the local address
    WCopyIp,
    /// a pinned widget on the closed island (resting on it tells what it is)
    Pin(usize),
    ClipFolder,
    /// the lyrics come sooner (true) or later by half a second, for this song
    LyricShift(bool),
    /// open the image converter for this shelf file / clipboard image
    ShelfConvert(u32),
    ClipConvert(usize),
    /// the converter sheet: convert, cancel, and the dimmed rest of the panel (does nothing)
    ConvGo,
    ConvCancel,
    ConvBlock,
    /// empty the shelf
    ShelfClear,
    Phone,
    /// phone remote: replace the key (unpairs every phone)
    PhoneKey,
    PhoneRelay,
    CallMute,
    /// the Ask box: click to type
    AskField,
    /// the Ask tab: try one of the examples (index into ask_examples)
    AskTry(usize),
    /// Ask: a setting found by the search (index into SETTINGS_INDEX): open its page
    SetJump(usize),
    /// the timer: start / stop a focus round
    Timer,
    /// switch between the top edge and the taskbar
    Dock,
    /// a control on the settings page
    Set(Setting),
    /// reminders tab: the alarm switch, its time - / +, a break interval, the to-do box,
    /// ticking / deleting a to-do
    AlarmToggle,
    AlarmStep(bool),
    /// the alarm's name: click to rename it
    AlarmLabel,
    Break(u32),
    TodoField,
    TodoToggle(usize),
    TodoDel(usize),
    /// settings: download the newer release
    Update,
}

/// What a control on the settings page changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Setting {
    /// true = Vietnamese
    Lang(bool),
    /// true = in the taskbar
    Dock(bool),
    Notif,
    Autostart,
    Capture,
    EyeStyle(usize),
    EyeColor(usize),
    /// the size, percent (SIZE_MIN..=SIZE_MAX)
    Size(usize),
    Minimal,
    /// how much the edge waves while music plays: 0 off .. 3 a lot (wave::LEVELS)
    Liquid(usize),
    /// music: only players that are music apps (not a browser tab)
    MusicOnly,
    /// music: the effect drawn while a song plays (index into fx::names)
    MusicFx(usize),
    /// music: the wave's and effect's color, 0 = the album art's, 1 = the theme's
    FxColor(usize),
    /// the island's background (index into backdrop::names)
    Backdrop(usize),
    /// pick a picture of your own for the background
    BackdropPick,
    /// the island can't be dragged sideways
    DragLock,
    /// 0 = left, 1 = center, 2 = right
    Align(usize),
    /// index into theme::THEMES
    Theme(usize),
    /// the accent color: 0 = the theme's own, else theme::ACCENTS[i]
    Accent(usize),
    /// the background tone of a dark theme: 0 = the theme's own, else theme::TONES[i]
    Tone(usize),
    /// one of the theme::SKIN_* shapes
    Skin(usize),
    /// settings sub-page: 0 = general, 1 = look
    Page(u8),
    /// true = open the island and switch tabs by hovering, false = by clicking
    HoverMode(bool),
    /// recording: pick a region first (false: whole screen)
    RecRegion(bool),
    /// the timer: minutes of a focus round (index into FOCUS_MIN), of the break after it (BREAK_MIN)
    TimerFocus(usize),
    /// Widget tab: the world clock's row `0` shows city `1` (index into widgets::CITIES)
    WCity(usize, usize),
    TimerBreak(usize),
    /// recording: index into record::FPS
    RecFps(usize),
    /// recording: the computer's sound on / off
    RecSys,
    /// recording: the microphone on / off
    RecMic,
    /// buttons: wait for a key press to become this hotkey slot (keys::HK_*)
    Hotkey(usize),
    /// buttons: every Controls button back, in the first order
    ControlsReset,
    /// general: a watcher process restarts the island after a crash (mig starts over to apply it)
    AutoRestart,
    /// general: notifications 0 shown, 1 without their text, 2 off
    NotifMode(usize),
    /// general: show the notifications of every app turned off again
    NotifUnmute,
    /// general: save the settings to a file / take them from one
    SettingsExport,
    SettingsImport,
    /// music: show this beside the lyric in the pill (bit: 1 time, 2 weather, 4 eyes), on / off
    LyricExtra(u8),
    /// phone: ask before taking files from it
    PhoneAsk,
    /// image converter: format (convert::FORMATS), size (0..convert::SIZES), quality (0..3)
    ConvFormat(usize),
    ConvSize(usize),
    ConvQuality(usize),
    /// settings: open (or close) the drop-down list of a choice row, by row id
    Menu(u8),
    /// settings: close the open drop-down list (a click beside it)
    MenuClose,
    /// settings: all three eye speeds at once (0 calm, 1 normal, 2 lively)
    EyeMood(usize),
    /// buttons: what a click on the island does (gesture, index into keys::ACTIONS)
    GestureSet(usize, usize),
}

impl Hit {
    pub fn is_slider(self) -> bool {
        matches!(self, Hit::Volume | Hit::Bright | Hit::Seek | Hit::RecVol(_))
    }
}

#[derive(Clone, Copy)]
pub struct HitRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub hit: Hit,
}

impl HitRect {
    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 <= self.x + self.w && p.1 >= self.y && p.1 <= self.y + self.h
    }
}

pub struct Hits(pub Vec<HitRect>);

impl Hits {
    pub fn add(&mut self, x: f32, y: f32, w: f32, h: f32, hit: Hit) {
        self.0.push(HitRect { x, y, w, h, hit });
    }
    /// Topmost hit under the point (later rects win).
    pub fn at(&self, p: (f32, f32)) -> Option<HitRect> {
        self.0.iter().rev().find(|r| r.contains(p)).copied()
    }
}

pub struct Ctx<'a> {
    pub info: &'a SysInfo,
    pub tab: u8,
    pub hover: Option<Hit>,
    pub lyric: Option<LyricView>,
    pub weather: Option<weather::Weather>,
    pub audio: audio::State,
    pub volume: f32,
    pub bright: Option<f32>,
    /// Which slider (Hit::Volume / Hit::Bright) is shown on the controls tab.
    pub slider: Option<Hit>,
    /// dragging the progress bar: where it will jump to (0..1)
    pub seek: Option<f32>,
    /// island lives in the taskbar (opens upward) instead of the top edge
    /// the timer: seconds left, focus round
    pub timer: Option<(u64, bool)>,
    /// Ask box: typed text, answer, focused (typing)
    pub ask: (&'a str, &'a str, bool),
    pub taskbar: bool,
    /// settings page: notifications on, start with Windows, shown in captures
    pub settings: (bool, bool, bool),
    /// notifications: 0 shown, 1 without what they say, 2 off; and how many apps are turned off
    pub notif: (usize, usize),
    /// the timer's lengths: indexes into FOCUS_MIN, BREAK_MIN
    pub timer_len: (usize, usize),
    /// the Widget tab's data (only while it shows)
    pub widgets: Option<WidgetView>,
    /// settings page: size in percent, minimal notch
    pub ui: (u32, bool),
    /// settings page: a newer release of mig, if any
    pub update: Option<String>,
    /// reminders: the alarm (on, minutes), break interval, to-dos, the to-do being typed + focus
    pub alarm: (bool, u32),
    pub break_every: u32,
    pub todos: &'a [crate::remind::Todo],
    pub todo: (&'a str, bool),
    /// the alarm's name, and whether it is being typed (renamed)
    pub alarm_name: (String, bool),
    /// hover highlights fading in / out: (hit, 0..1)
    pub fx: &'a [(Hit, f32)],
    /// Bluetooth devices with a battery level: (name, percent), weakest first.
    pub bt: Vec<(String, u8)>,
    pub dark: bool,
    pub clips: &'a [crate::clip::Item],
    /// the clipboard search: what is typed, typing in it, the first entry shown
    pub clip_find: (&'a str, bool, usize),
    /// the panel tells how far the clipboard list can scroll
    pub clip_max: &'a std::cell::Cell<usize>,
    /// the image converter sheet, when open
    pub conv: Option<ConvView>,
    /// a clip being held down to paste it: (index, 0..1)
    pub hold: Option<(usize, f32)>,
    /// the last tab change: (tab it came from, 0..1 through it)
    pub tab_anim: (u8, f32),
    /// the preset position the island sits at (left, center, right), and the drag lock
    pub place: (Option<usize>, bool),
    /// settings: 0 = general, 1 = look (theme, skin, eyes)
    pub settings_page: u8,
    /// settings: open / switch tabs by hovering instead of clicking
    pub hover_mode: bool,
    /// screen recording: seconds so far if one runs, and its settings
    pub rec: (Option<u64>, crate::record::Prefs),
    /// copy text: whether Windows reads Vietnamese (it has no such OCR pack today)
    pub ocr_vi: bool,
    /// tab bar: group order, hidden groups (bit per group), the chip being dragged in settings
    pub tabs: ([u8; GROUPS], u8, Option<u8>),
    /// Controls tab: button order, hidden buttons (bit per button), the chip being dragged
    pub ctrls: ([u8; crate::keys::CONTROLS], u16, Option<u8>),
    /// the hotkeys, the slot waiting for a key press, a slot whose new keys another app holds
    pub hotkeys: [crate::keys::Hotkey; crate::keys::HOTKEYS],
    pub hk_edit: Option<usize>,
    pub hk_fail: Option<usize>,
    /// music plays, but the user hid it from the island
    pub music_hidden: bool,
    /// how much the edge waves while music plays (0 off)
    pub liquid: usize,
    /// the playing track's album art color (the wide music panel's bars and glow)
    pub accent: Rgb,
    /// settings → music
    pub music: MusicPrefs,
    /// the preview sheet over the panel (clipboard item / shelf file)
    pub peek: Option<PeekView<'a>>,
    /// settings: the choice row whose drop-down list is open
    pub menu: Option<u8>,
    pub shelf: Vec<shelf::Item>,
    pub phone: Option<Arc<remote::Info>>,
    pub clients: usize,
    pub scale: f32,
}

impl Ctx<'_> {
    /// How lit the hover highlight of `h` is, 0..1 (it fades in and out).
    pub fn hv(&self, h: Hit) -> f32 {
        self.fx.iter().find(|f| f.0 == h).map_or(0.0, |f| f.1)
    }
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Icon from the Segoe icon font, or a fallback letter if the font is missing.
fn ic(c: &mut Canvas, code: char, fallback: &str, x: f32, y: f32, px: f32, col: Rgb, a: f32) {
    if !c.icon(code, x, y, px, col, a) {
        c.text(fallback, x, y, px * 0.8, 0.5, 0.5, col, a);
    }
}

pub fn draw(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    // tab bar: the shown groups in the user's order, then the gear
    let (order, hidden, _) = cx.tabs;
    let mut bar: Vec<u8> = order.iter().copied().filter(|g| hidden & (1 << g) == 0).collect();
    bar.push(G_SETTINGS);
    let n = bar.len() as f32;
    let tw = ((w - 2.0 * PAD) / n).min(60.0);
    let bx = x + w / 2.0 - tw * n / 2.0;
    let ty = y + 16.0;
    let slot = |page: u8| bar.iter().position(|g| *g == group_of(page)).map(|i| i as f32);
    // a tab change: the highlight slides from the old tab, the page eases in from that side
    let (from, k) = cx.tab_anim;
    let e = ease_out(k);
    let (s_from, s_to) = (slot(from), slot(cx.tab));
    if let Some(to) = s_to {
        let fr = s_from.unwrap_or(to);
        let at = fr + (to - fr) * e;
        // the pill stretches a little toward where it is going, like it is being pulled
        let stretch = if fr != to { (1.0 - (2.0 * k - 1.0).powi(2)).max(0.0) * tw * 0.35 } else { 0.0 };
        let hx = bx + tw * at + 4.0 - if to < fr { stretch } else { 0.0 };
        c.rrect(hx, ty, tw - 8.0 + stretch, 30.0, 15.0, WHITE, a * 0.16);
    }
    let at = s_from.zip(s_to).map_or(s_to.unwrap_or(-9.0), |(f, t)| f + (t - f) * e);
    for (i, g) in bar.iter().enumerate() {
        let tx = bx + tw * i as f32;
        let sel = group_of(cx.tab) == *g;
        let hov = cx.hv(Hit::Group(*g));
        if hov > 0.0 && !sel {
            c.rrect(tx + 4.0, ty, tw - 8.0, 30.0, 15.0, WHITE, a * 0.08 * hov);
        }
        let (code, fb) = if *g == G_SETTINGS { (IC_GEAR, "*") } else { G_ICONS[*g as usize] };
        // icons brighten as the highlight reaches them
        let near = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
        ic(c, code, fb, tx + tw / 2.0, ty + 15.0, 15.0, WHITE, a * (0.55 + 0.45 * near));
        hits.add(tx, ty - 4.0, tw, 38.0, Hit::Group(*g));
    }
    let dir = (cx.tab as f32 - from as f32).signum();
    let shift = dir * (1.0 - e) * 22.0;
    let a_page = a * (0.15 + 0.85 * e);
    let mut area = (x + PAD, y + TOP_BAR, w - 2.0 * PAD, h - TOP_BAR - PAD + 4.0);
    // a two-page group: a switch between its pages on top
    let g = group_of(cx.tab);
    let wide_music = w > 420.0 && cx.tab == T_HOME && cx.info.media.is_some();
    if let Some(pages) = G_PAGES.get(g as usize).filter(|p| p.len() > 1 && !wide_music) {
        let items: Vec<(&str, Hit)> = pages.iter().map(|p| (page_name(*p), Hit::Tab(*p))).collect();
        let chosen = pages.iter().position(|p| *p == cx.tab).unwrap_or(0);
        text_tabs(c, cx, x + w / 2.0, area.1 + 7.0, &items, chosen, a, hits);
        area.1 += SUB_H;
        area.3 -= SUB_H;
    }
    area.0 += shift;
    let a = a_page;
    match cx.tab {
        T_WEATHER => weather_tab(c, cx, area, a),
        T_CONTROLS => controls_tab(c, cx, area, a, hits),
        T_CLIP => clip_tab(c, cx, area, a, hits),
        T_SHELF => shelf_tab(c, cx, area, a, hits),
        T_PHONE => phone_tab(c, cx, area, a, hits),
        T_ASK => ask_tab(c, cx, area, a, hits),
        T_SETTINGS => settings_tab(c, cx, area, a, hits),
        T_TODO => todo_tab(c, cx, area, a, hits),
        T_WIDGET => widget_tab(c, cx, area, a, hits),
        _ => home_tab(c, cx, area, a, hits),
    }
    if let Some(cv) = &cx.conv {
        conv_sheet(c, cx, cv, (x, y, w, h), a, hits);
    }
    if let Some(pv) = &cx.peek {
        peek_sheet(c, cx, pv, (x, y, w, h), a, hits);
    }
}

// ---------------------------------------------------------------- home

pub fn weather_icon(wt: &weather::Weather) -> char {
    match wt.code {
        0 | 1 if !wt.day => IC_MOON,
        0 | 1 => IC_SUN,
        _ => IC_CLOUD,
    }
}

fn home_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let info = cx.info;
    // music on: the island opened wide, a player on the left and the lyrics on the right
    if w > 420.0 {
        if let Some(m) = &info.media {
            return music_wide(c, cx, m, (x, y, w, h), a, hits);
        }
    }
    // one header: the clock on the left; weather, battery and the mic / camera dots on the right
    c.text(&info.clock, x, y - 3.0, 30.0, 0.0, 0.0, WHITE, a);
    let head = y + 15.0;
    let mut right = x + w;
    if let Some(b) = info.battery {
        let col = if b.charging { GREEN } else { WHITE };
        let txt = format!("{}%", b.percent);
        c.text(&txt, right, head, 13.0, 1.0, 0.5, col, a * 0.8);
        right -= c.text_width(&txt, 13.0) + 14.0;
    }
    if let Some(wt) = &cx.weather {
        let t = format!("{:.0}°", wt.temp);
        c.text(&t, right, head, 13.0, 1.0, 0.5, WHITE, a * 0.8);
        right -= c.text_width(&t, 13.0) + 12.0;
        ic(c, weather_icon(wt), "", right, head, 14.0, WHITE, a * 0.8);
        right -= 22.0;
    }
    crate::draw_dots(c, info, right, head, a);
    let (yy, mm, dd, dow) = info.ymd;
    let date = i18n::date_line(yy, mm, dd, dow);
    let line = y + 43.0;
    c.text(&date, x, line, 12.5, 0.0, 0.5, WHITE, a * 0.55);

    // Bluetooth battery: the weakest device on the date line, "+N" for the others
    if let Some((name, pct)) = cx.bt.first() {
        let col = if *pct < crate::bt::LOW { RED } else { WHITE };
        let more = if cx.bt.len() > 1 { format!("  +{}", cx.bt.len() - 1) } else { String::new() };
        let tail = format!("{pct}%{more}");
        let room = w - c.text_width(&date, 12.5) - c.text_width(&tail, 12.0) - 40.0;
        let name = c.fit(name, 12.0, room.max(30.0));
        let tw = c.text_width(&tail, 12.0);
        c.text(&tail, x + w, line, 12.0, 1.0, 0.5, col, a * 0.8);
        let nx = x + w - tw - 6.0;
        c.text(&name, nx, line, 12.0, 1.0, 0.5, WHITE, a * 0.55);
        ic(c, IC_HEADSET, "", nx - c.text_width(&name, 12.0) - 10.0, line, 12.0, WHITE, a * 0.55);
    }

    // the music, in a card
    let top = y + 58.0;
    let bottom = (y + h).max(top + 170.0);
    c.rrect(x - 4.0, top, w + 8.0, bottom - top, 16.0, WHITE, a * 0.06);
    let Some(m) = &info.media else {
        let mid = (top + bottom) / 2.0;
        if cx.music_hidden {
            // the song is hidden: say so, with a button to bring it back
            ic(c, IC_HIDE, "-", x + w / 2.0, mid - 26.0, 18.0, WHITE, a * 0.45);
            c.text(tr("The song is hidden", "Đang ẩn bài hát"), x + w / 2.0, mid, 13.0, 0.5, 0.5, WHITE, a * 0.5);
            let t = tr("Show it", "Hiện bài hát");
            let bw = c.text_width(t, 11.0) + 26.0;
            button_small(c, cx, t, x + w / 2.0 - bw / 2.0, mid + 16.0, bw, Hit::MusicHide(false), a, hits);
        } else {
            c.text(tr("Nothing playing", "Không có nhạc đang phát"), x + w / 2.0, mid, 13.0, 0.5, 0.5, WHITE, a * 0.4);
        }
        return;
    };
    let (x, w) = (x + 8.0, w - 16.0);
    // album art beside the title, when the player provides it
    let tx = if let Some(px) = &m.cover {
        c.image(px, crate::sys::COVER_PX, x, top + 12.0, 44.0, 44.0, 10.0, a);
        x + 56.0
    } else {
        x
    };
    let title = c.fit(&m.title, 15.0, x + w - tx);
    // the player (Spotify, YouTube Music…) on the right of the artist line
    let pw = player_row(c, cx, m, x + w, top + 45.0, a, hits);
    let artist = c.fit(&m.artist, 12.5, x + w - tx - pw - 8.0);
    c.text(&title, tx, top + 26.0, 15.0, 0.0, 0.5, WHITE, a);
    c.text(&artist, tx, top + 45.0, 12.5, 0.0, 0.5, WHITE, a * 0.55);
    let cy = bottom - 26.0;
    let by = cy - 50.0;
    if let Some(l) = &cx.lyric {
        // lines roll up like a music app's lyrics: the sung line leaves upward, the next one
        // rises into its place (growing, turning green), and a new next line comes up from below.
        // A lone "♪" (a break in the song) is left out.
        let clean = |s: &str| if s.trim() == "♪" { String::new() } else { s.to_string() };
        let (old, cur, next) = (clean(&l.old), clean(&l.cur), clean(&l.next));
        let p = l.p;
        let (ltop, low) = (top + 72.0, top + 92.0);
        if p < 1.0 && !old.is_empty() {
            let old = c.fit(&old, 14.0, w);
            c.text(&old, x, ltop - 12.0 * p, 14.0, 0.0, 0.0, GREEN, a * 0.95 * (1.0 - p) * (1.0 - p));
        }
        let size = 12.0 + 2.0 * p;
        let cur = c.fit(&cur, 14.0, w); // cut at its final size, so the "…" stays put while it grows
        // karaoke: the sung part green, the rest still white
        let al = a * mix(0.4, 0.95, p);
        c.text_sweep(&cur, x, low + (ltop - low) * p, size, 0.0, 0.0, (WHITE, al * 0.6), (mix_rgb(WHITE, GREEN, p), al), l.k);
        if low + 14.0 + 14.0 < by {
            let next = c.fit(&next, 12.0, w);
            c.text(&next, x, low + 14.0 * (1.0 - p), 12.0, 0.0, 0.0, WHITE, a * 0.4 * p);
        }
    }
    if m.duration > 0.0 {
        // while dragging, show where it will jump to
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 7.0 } else { 4.0 };
        let ty = by + 2.5 - th / 2.0;
        c.rrect(x, ty, w, th, th / 2.0, WHITE, a * 0.18);
        c.rrect(x, ty, (w * frac).max(th), th, th / 2.0, WHITE, a * 0.9);
        if active {
            c.circle(x + w * frac, by + 2.5, 6.5, WHITE, a);
        }
        hits.add(x - 6.0, by - 10.0, w + 12.0, 25.0, Hit::Seek);
        c.text(&crate::mmss(pos), x, by + 10.0, 11.0, 0.0, 0.0, WHITE, a * 0.45);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x + w, by + 10.0, 11.0, 1.0, 0.0, WHITE, a * 0.45);
    }
    // volume right in the music card: speaker to mute, slider to set
    let muted = cx.audio.muted;
    let (vx, vw) = (x + w - 80.0, 52.0);
    slider(c, cx, vx, cy, vw, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    let sx = x + w - 10.0;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 15.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 14.0, if muted { RED } else { WHITE }, a * 0.8);
    hits.add(sx - 16.0, cy - 16.0, 32.0, 32.0, Hit::VolumeMute);
    // ⏪ 10 s · ⏮ · ⏯ · ⏭ · 10 s ⏩
    let mid = x + (w - 88.0) / 2.0;
    let gap = 40.0;
    for (ahead, bx) in [(false, mid - 2.0 * gap), (true, mid + 2.0 * gap)] {
        let hit = Hit::Skip(ahead);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 17.0, WHITE, a * 0.15 * cx.hv(hit));
        }
        skip_icon(c, bx, cy - 3.0, ahead, a * 0.7);
        c.text("10", bx, cy + 10.0, 9.0, 0.5, 0.5, WHITE, a * 0.5);
        hits.add(bx - 19.0, cy - 21.0, 38.0, 42.0, hit);
    }
    for (cmd, bx) in [(MediaCmd::Prev, mid - gap), (MediaCmd::Toggle, mid), (MediaCmd::Next, mid + gap)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 19.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.9);
        hits.add(bx - 20.0, cy - 21.0, 40.0, 42.0, Hit::Media(cmd));
    }
}

/// The player on the music card, right-aligned to `right` on the line `cy`: shuffle and repeat
/// (when the player lets them change), then a chip with the player's name and color — Spotify,
/// YouTube Music, on the web or the app — which switches to the next player when several are
/// open. Returns how wide it is.
fn player_row(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, right: f32, cy: f32, a: f32, hits: &mut Hits) -> f32 {
    if m.source.is_empty() {
        return 0.0;
    }
    let low = m.source.to_ascii_lowercase();
    let brand: Rgb = if low.starts_with("spotify") {
        [30, 215, 96]
    } else if low.starts_with("youtube") {
        [255, 68, 68]
    } else {
        [160, 160, 170]
    };
    let many = m.players > 1;
    let name = c.fit(&m.source, 10.5, 130.0);
    let cw = c.text_width(&name, 10.5) + if many { 34.0 } else { 20.0 };
    let x0 = right - cw;
    let hit = Hit::Media(MediaCmd::Switch);
    let hv = if many { cx.hv(hit) } else { 0.0 };
    c.rrect(x0, cy - 9.0, cw, 18.0, 9.0, WHITE, a * mix(0.08, 0.16, hv));
    c.circle(x0 + 9.0, cy, 3.0, brand, a);
    c.text(&name, x0 + 16.0, cy, 10.5, 0.0, 0.5, WHITE, a * 0.75);
    if many {
        ic(c, '\u{E8AB}', "\u{21C4}", right - 10.0, cy, 9.5, WHITE, a * 0.6);
        hits.add(x0 - 2.0, cy - 12.0, cw + 4.0, 24.0, hit);
    }
    let mut bx = x0 - 14.0;
    for (cmd, on) in [(MediaCmd::Repeat, m.repeat.map(|r| r > 0)), (MediaCmd::Shuffle, m.shuffle)] {
        let Some(on) = on else { continue };
        let hit = Hit::Media(cmd);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 11.0, WHITE, a * 0.14 * cx.hv(hit));
        }
        let code = match cmd {
            MediaCmd::Repeat if m.repeat == Some(1) => '\u{E8ED}', // this song
            MediaCmd::Repeat => '\u{E8EE}',
            _ => '\u{E8B1}',
        };
        ic(c, code, if cmd == MediaCmd::Repeat { "R" } else { "S" }, bx, cy, 12.0, if on { brand } else { WHITE }, a * if on { 1.0 } else { 0.45 });
        hits.add(bx - 12.0, cy - 12.0, 24.0, 24.0, hit);
        bx -= 26.0;
    }
    right - (bx + 12.0)
}

/// The wide music panel, like a desktop music app's mini player. Left: the cover with the title
/// and artist, a line with the playing bars, the time and the weather, the progress bar, and the
/// buttons around a big white play button. Right: the lyrics, the line just sung dim on top, the
/// sung line big and bright, the next one dim below; a new line rolls up into place.
fn music_wide(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let lw = 206.0; // the left column
    let cs = 54.0;
    let y = y - 6.0;
    if let Some(px) = &m.cover {
        c.image(px, crate::sys::COVER_PX, x, y, cs, cs, 9.0, a);
    } else {
        c.rrect(x, y, cs, cs, 9.0, acc, a * 0.25);
        ic(c, '\u{EC4F}', "", x + cs / 2.0, y + cs / 2.0, 20.0, acc, a);
    }
    // on the right of the left column: the playing bars, the time, the weather (stacked)
    let rx = x + lw;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 1000.0);
    let level = if m.playing { 0.35 + 0.65 * audio::peak().min(1.0) } else { 0.0 };
    for k in 0..4 {
        let amp = ((t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5) * level;
        let bh = 3.0 + 8.0 * amp;
        c.rrect(rx - 20.0 + k as f32 * 5.0, y + 6.0 - bh / 2.0, 3.0, bh, 1.5, acc, a);
    }
    bold(c, &cx.info.clock, rx, y + 26.0, 13.5, 1.0, 0.5, WHITE, a);
    let mut side_w = c.text_width(&cx.info.clock, 13.5);
    if let Some(wt) = &cx.weather {
        // a click on the weather opens the Weather page
        let tt = format!("{:.0}°", wt.temp);
        let tw = c.text_width(&tt, 12.5);
        let hit = Hit::Tab(T_WEATHER);
        if cx.hv(hit) > 0.0 {
            c.rrect(rx - tw - 22.0, y + 37.0, tw + 26.0, 18.0, 9.0, WHITE, a * 0.1 * cx.hv(hit));
        }
        bold(c, &tt, rx, y + 46.0, 12.5, 1.0, 0.5, WHITE, a);
        ic(c, weather_icon(wt), "", rx - tw - 10.0, y + 46.0, 12.5, [255, 205, 110], a);
        hits.add(rx - tw - 24.0, y + 35.0, tw + 30.0, 22.0, hit);
        side_w = side_w.max(tw + 20.0);
    }
    // the title, the artist
    let tx = x + cs + 12.0;
    let room = rx - side_w - 10.0 - tx;
    let title = c.fit(&m.title, 14.0, room);
    let artist = c.fit(&m.artist, 12.0, room);
    bold(c, &title, tx, y + 15.0, 14.0, 0.0, 0.5, WHITE, a);
    c.text(&artist, tx, y + 33.0, 12.0, 0.0, 0.5, WHITE, a * 0.55);
    crate::draw_dots(c, cx.info, tx + c.text_width(&artist, 12.0) + 14.0, y + 33.0, a);

    // the progress bar between the time played and the time left
    let by = y + 72.0;
    if m.duration > 0.0 {
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let (l0, l1) = (x + 32.0, rx - 38.0);
        let bw = l1 - l0;
        let th = if active { 6.0 } else { 4.0 };
        c.rrect(l0, by - th / 2.0, bw, th, th / 2.0, WHITE, a * 0.16);
        c.rrect(l0, by - th / 2.0, (bw * frac).max(th), th, th / 2.0, acc, a);
        c.circle(l0 + bw * frac, by, if active { 6.5 } else { 4.5 }, WHITE, a);
        hits.add(l0 - 6.0, by - 12.0, bw + 12.0, 24.0, Hit::Seek);
        c.text(&crate::mmss(pos), x, by, 11.0, 0.0, 0.5, WHITE, a * 0.5);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), rx, by, 11.0, 1.0, 0.5, WHITE, a * 0.5);
    }

    // ⏪ 10 s · ⏮ · (⏯) · ⏭ · 10 s ⏩
    let cy = by + 36.0;
    let mid = x + lw / 2.0;
    for (ahead, bx) in [(false, x + 10.0), (true, rx - 10.0)] {
        let hit = Hit::Skip(ahead);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 16.0, WHITE, a * 0.15 * cx.hv(hit));
        }
        skip_icon(c, bx, cy - 3.0, ahead, a * 0.55);
        c.text("10", bx, cy + 10.0, 9.0, 0.5, 0.5, WHITE, a * 0.4);
        hits.add(bx - 18.0, cy - 20.0, 36.0, 40.0, hit);
    }
    for (cmd, bx) in [(MediaCmd::Prev, mid - 44.0), (MediaCmd::Next, mid + 44.0)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 19.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.9);
        hits.add(bx - 20.0, cy - 21.0, 40.0, 42.0, Hit::Media(cmd));
    }
    // the big white play / pause button, swelling a little under the cursor
    let r = 18.0 + 1.5 * cx.hv(Hit::Media(MediaCmd::Toggle));
    c.circle(mid, cy, r, WHITE, a);
    if m.playing {
        c.rrect(mid - 6.0, cy - 7.0, 4.0, 14.0, 1.5, BLACK, a);
        c.rrect(mid + 2.0, cy - 7.0, 4.0, 14.0, 1.5, BLACK, a);
    } else {
        c.poly(&[(mid - 4.5, cy - 8.0), (mid - 4.5, cy + 8.0), (mid + 8.0, cy)], BLACK, a);
    }
    hits.add(mid - 22.0, cy - 22.0, 44.0, 44.0, Hit::Media(MediaCmd::Toggle));

    // the lyrics on the right
    let lx = rx + 22.0;
    let lwid = x + w - lx;
    let bottom = y + h - 20.0;
    // the player (Spotify, YouTube Music…) in the top corner, the lyrics a little lower for it
    let y = if player_row(c, cx, m, x + w - 8.0, y + 2.0, a, hits) > 0.0 { y + 14.0 } else { y };
    match &cx.lyric {
        Some(l) => lyric_column(c, cx, l, (lx, y, lwid, bottom - y), a, hits),
        None => {
            c.text(tr("No lyrics for this song", "Bài này chưa có lời"), lx + lwid / 2.0, (y + bottom) / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.35);
        }
    }
    // the volume, and the lyrics' source in the corner
    let vy = cy;
    let muted = cx.audio.muted;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(lx + 7.0, vy, 13.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", lx + 7.0, vy, 12.0, if muted { RED } else { WHITE }, a * 0.6);
    hits.add(lx - 7.0, vy - 14.0, 28.0, 28.0, Hit::VolumeMute);
    slider(c, cx, lx + 26.0, vy, 64.0, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    // hide the song from the island (the corner button), the lyrics' source beside it
    let hx = x + w - 8.0;
    let hit = Hit::MusicHide(true);
    if cx.hv(hit) > 0.0 {
        c.circle(hx, vy, 13.0, WHITE, a * 0.12 * cx.hv(hit));
        c.text(tr("Hide the song", "Ẩn bài hát"), hx - 18.0, vy, 10.5, 1.0, 0.5, WHITE, a * 0.7 * cx.hv(hit));
    } else if let Some(l) = cx.lyric.as_ref().filter(|l| l.jump) {
        // the lyrics too early or late for this recording: − 0.5 s + (sooner)
        let (px_, mx_) = (hx - 28.0, hx - 86.0);
        for (bx, sooner) in [(mx_, false), (px_, true)] {
            let hit = Hit::LyricShift(sooner);
            c.circle(bx, vy, 9.0, WHITE, a * mix(0.06, 0.18, cx.hv(hit)));
            c.text(if sooner { "+" } else { "\u{2212}" }, bx, vy - 0.5, 12.0, 0.5, 0.5, WHITE, a * 0.7);
            hits.add(bx - 11.0, vy - 12.0, 22.0, 24.0, hit);
        }
        let t = if l.shift.abs() < 0.01 { tr("Sync", "Khớp lời").to_string() } else { format!("{:+.1}s", l.shift) };
        c.text(&t, (px_ + mx_) / 2.0, vy, 10.0, 0.5, 0.5, WHITE, a * if l.shift.abs() < 0.01 { 0.35 } else { 0.75 });
    } else {
        c.text("LRCLIB", hx - 18.0, vy, 9.5, 1.0, 0.5, WHITE, a * 0.3);
    }
    ic(c, IC_HIDE, "-", hx, vy, 12.5, WHITE, a * 0.6);
    hits.add(hx - 14.0, vy - 14.0, 28.0, 28.0, hit);
}

/// Text a little heavier: drawn twice, a hair apart.
fn bold(c: &mut Canvas, s: &str, x: f32, y: f32, px: f32, ha: f32, va: f32, col: Rgb, a: f32) {
    c.text(s, x, y, px, ha, va, col, a);
    c.text(s, x + 0.45, y, px, ha, va, col, a * 0.8);
}

/// The lyrics in the wide panel: the line just sung (dim, small) on top, the sung line (big,
/// bright, up to two lines), the next one (dim) below. While a new line comes in (`l.p` 0..1) the
/// old one shrinks up into the top slot and the new one grows up out of the next slot.
fn lyric_column(c: &mut Canvas, cx: &Ctx, l: &LyricView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    const BIG: f32 = 15.0;
    const SMALL: f32 = 12.0;
    let clean = |s: &str| if s.trim() == "\u{266a}" { String::new() } else { s.to_string() };
    let (old, cur, next) = (clean(&l.old), clean(&l.cur), clean(&l.next));
    let p = l.p.clamp(0.0, 1.0);
    let lh = |s: f32| s * 1.32;
    let top = y + 2.0;
    let cur_top = top + lh(SMALL) + 6.0;
    let old_lines = wrap(c, &old, BIG, w, 2);
    let cur_lines = wrap(c, &cur, BIG, w, 2);
    // where the sung line starts: below the old line while it was still the sung one
    let from = cur_top + old_lines.len().max(1) as f32 * lh(BIG) + 10.0;
    let next_top = cur_top + cur_lines.len().max(1) as f32 * lh(BIG) + 10.0;
    // a click on a line jumps there (once the roll has settled, so the lines sit still)
    if p >= 1.0 && l.jump {
        for (jump, top_, bot_, has) in [
            (-1i8, top - 3.0, top + lh(SMALL) + 3.0, !old.is_empty()),
            (0, cur_top - 3.0, next_top - 6.0, !cur.is_empty()),
            (1, next_top + 2.0, (next_top + lh(SMALL) + 6.0).min(y + h), !next.is_empty()),
        ] {
            if !has {
                continue;
            }
            let hit = Hit::LyricJump(jump);
            if cx.hv(hit) > 0.0 {
                c.rrect(x - 8.0, top_, w + 10.0, bot_ - top_, 8.0, WHITE, a * 0.07 * cx.hv(hit));
            }
            hits.add(x - 8.0, top_, w + 10.0, bot_ - top_, hit);
        }
    }
    // the old line: from the big slot up into the small one
    if !old.is_empty() {
        let s = BIG + (SMALL - BIG) * p;
        let oy = cur_top + (top - cur_top) * p;
        let shown = if p >= 1.0 { vec![c.fit(&old, SMALL, w)] } else { old_lines.clone() };
        for (i, ln) in shown.iter().enumerate() {
            c.text(ln, x, oy + i as f32 * lh(s), s, 0.0, 0.0, WHITE, a * (1.0 - 0.65 * p) * if i > 0 { 1.0 - p } else { 1.0 });
        }
    }
    // the sung line: from the next slot up, growing and brightening
    let s = SMALL + (BIG - SMALL) * p;
    let cy = from + (cur_top - from) * p;
    // karaoke: the sung part bright, swept across the wrapped lines by their widths
    let widths: Vec<f32> = cur_lines.iter().map(|ln| c.text_width(ln, s).max(1.0)).collect();
    let mut left = l.k * widths.iter().sum::<f32>();
    for (i, ln) in cur_lines.iter().enumerate() {
        let ly = cy + i as f32 * lh(s);
        let k = (left / widths[i]).clamp(0.0, 1.0);
        left -= widths[i];
        if ly + lh(s) <= y + h + 4.0 {
            let al = a * (0.35 + 0.65 * p);
            let (lo, hi) = ((WHITE, al * 0.4), (WHITE, al));
            c.text_sweep(ln, x, ly, s, 0.0, 0.0, lo, hi, k);
            c.text_sweep(ln, x + 0.45, ly, s, 0.0, 0.0, (lo.0, lo.1 * 0.8), (hi.0, hi.1 * 0.8), k);
        }
    }
    // the next line fades in under it, if there is room
    if !next.is_empty() && p > 0.0 {
        for (i, ln) in wrap(c, &next, SMALL, w, 2).iter().enumerate() {
            let ly = next_top + i as f32 * lh(SMALL) + 8.0 * (1.0 - p);
            if ly + lh(SMALL) <= y + h {
                c.text(ln, x, ly, SMALL, 0.0, 0.0, WHITE, a * 0.35 * p);
            }
        }
    }
}

/// Two small triangles pointing back (rewind) or ahead (fast forward).
fn skip_icon(c: &mut Canvas, x: f32, y: f32, ahead: bool, a: f32) {
    let d = if ahead { 1.0 } else { -1.0 };
    for off in [-4.5, 4.5] {
        let bx = x + off;
        c.poly(&[(bx - 4.5 * d, y - 5.0), (bx - 4.5 * d, y + 5.0), (bx + 4.5 * d, y)], WHITE, a);
    }
}

// ---------------------------------------------------------------- weather + calendar

fn weather_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32) {
    // the weather on a card
    let (ch, mid) = (58.0, y + 29.0);
    c.rrect(x, y, w, ch, 16.0, WHITE, a * 0.06);
    match &cx.weather {
        Some(wt) => {
            ic(c, weather_icon(wt), "*", x + 30.0, mid, 26.0, WHITE, a);
            c.text(&format!("{:.0}°", wt.temp), x + 54.0, mid, 28.0, 0.0, 0.5, WHITE, a);
            let right = x + w - 16.0;
            let desc = c.fit(i18n::weather_text(wt.code), 13.5, w - 150.0);
            c.text(&desc, right, mid - 9.0, 13.5, 1.0, 0.5, WHITE, a * 0.95);
            let sub = format!("{} · {:.0}° / {:.0}°", wt.city, wt.hi, wt.lo);
            let sub = c.fit(&sub, 12.0, w - 150.0);
            c.text(&sub, right, mid + 10.0, 12.0, 1.0, 0.5, WHITE, a * 0.55);
        }
        None => {
            // placeholder bars while it loads
            ic(c, IC_CLOUD, "*", x + 30.0, mid, 24.0, WHITE, a * 0.35);
            c.rrect(x + 56.0, mid - 11.0, 54.0, 10.0, 5.0, WHITE, a * 0.10);
            c.rrect(x + 56.0, mid + 4.0, 90.0, 7.0, 3.5, WHITE, a * 0.07);
            c.text(tr("Loading weather…", "Đang tải thời tiết…"), x + w - 16.0, mid, 12.0, 1.0, 0.5, WHITE, a * 0.45);
        }
    }

    // month grid, Monday first
    let (yy, mm, dd, dow) = cx.info.ymd;
    if yy == 0 {
        return;
    }
    c.text(&i18n::month_title(mm, yy), x + 4.0, y + 84.0, 14.0, 0.0, 0.5, WHITE, a);
    let col = w / 7.0;
    for (i, hd) in i18n::weekday_heads().iter().enumerate() {
        let weekend = i >= 5;
        c.text(hd, x + col * (i as f32 + 0.5), y + 110.0, 11.5, 0.5, 0.5, if weekend { RED } else { WHITE }, a * 0.5);
    }
    let first_dow = (dow as i32 - (dd as i32 - 1)).rem_euclid(7); // 0 = Sunday
    let offset = (first_dow + 6) % 7; // column of day 1 when Monday is first
    let days = days_in_month(yy, mm);
    for d in 1..=days {
        let i = offset + d as i32 - 1;
        let (r, k) = (i / 7, i % 7);
        let px = x + col * (k as f32 + 0.5);
        let py = y + 134.0 + r as f32 * 25.0;
        let today = d == dd;
        if today {
            c.circle(px, py, 12.0, GREEN, a);
        }
        let past = d < dd;
        let colr = if today { BLACK } else { WHITE };
        c.text(&d.to_string(), px, py, 12.5, 0.5, 0.5, colr, a * if today { 1.0 } else if past { 0.45 } else { 0.88 });
    }
}

fn days_in_month(y: u16, m: u16) -> u16 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        _ => 28,
    }
}

// ---------------------------------------------------------------- quick controls

fn slider(c: &mut Canvas, cx: &Ctx, x: f32, y: f32, w: f32, v: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let th = mix(6.0, 8.0, hov);
    c.rrect(x, y - th / 2.0, w, th, th / 2.0, WHITE, a * 0.2);
    if v > 0.0 {
        c.rrect(x, y - th / 2.0, (w * v).max(th), th, th / 2.0, WHITE, a);
    }
    hits.add(x - 6.0, y - 14.0, w + 12.0, 28.0, hit);
}

fn pct(v: f32) -> String {
    format!("{}%", (v * 100.0).round() as u32)
}

fn controls_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let muted = cx.audio.muted;
    let mic_muted = cx.audio.mic_muted;
    let vol_label = if muted { tr("Muted", "Tắt tiếng").to_string() } else { pct(cx.volume) };
    let bright_label = cx.bright.map(pct).unwrap_or_else(|| tr("Brightness", "Độ sáng").into());

    // a grid of round buttons, 4 per row, in the user's order (Settings → Buttons); by keys::CONTROLS id
    let btns: [(Hit, char, &str, String, bool, Rgb); crate::keys::CONTROLS] = [
        (Hit::VolumeBtn, if muted { IC_MUTE } else { IC_VOL }, "V", vol_label.clone(), cx.slider == Some(Hit::Volume), WHITE),
        (Hit::BrightBtn, IC_SUN, "B", bright_label, cx.slider == Some(Hit::Bright), WHITE),
        (
            Hit::MicMute,
            if mic_muted == Some(true) { IC_MIC_OFF } else { IC_MIC },
            "M",
            if mic_muted.is_none() { tr("No mic", "Không có mic") } else { tr("Mic", "Mic") }.into(),
            mic_muted == Some(true),
            RED,
        ),
        (Hit::Dark, IC_MOON, "D", tr("Dark", "Tối").into(), cx.dark, WHITE),
        (Hit::Shot, IC_CAMERA, "S", tr("Screenshot", "Chụp").into(), false, WHITE),
        (
            Hit::Record,
            IC_RECORD,
            "R",
            cx.rec.0.map_or_else(|| tr("Record", "Quay").to_string(), |s| format!("{}:{:02}", s / 60, s % 60)),
            cx.rec.0.is_some(),
            RED,
        ),
        // names the mode it switches to
        (Hit::Dock, IC_TASKBAR, "T", if cx.taskbar { tr("Top edge", "Mép trên") } else { "Taskbar" }.into(), false, WHITE),
        (
            Hit::Timer,
            IC_TIMER,
            "P",
            cx.timer.map_or_else(|| tr("Timer", "Hẹn giờ").to_string(), |(s, _)| crate::mmss(s as f64)),
            cx.timer.is_some(),
            if cx.timer.is_some_and(|t| !t.1) { GREEN } else { [255, 159, 10] },
        ),
        (Hit::Ocr, IC_OCR, "A", tr("Copy text", "Copy chữ").into(), false, WHITE),
    ];
    let (order, hidden, _) = cx.ctrls;
    let visible: Vec<_> = order.iter().filter(|id| hidden & (1 << **id) == 0).map(|id| &btns[*id as usize]).collect();
    if visible.is_empty() {
        let t = tr("Every button is hidden: Settings → Buttons", "Mọi nút đang ẩn: bật lại ở Cài đặt → Nút");
        c.text(t, x + w / 2.0, y + 60.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
        return;
    }
    let has = |h: Hit| visible.iter().any(|b| b.0 == h);
    // like a phone's control center: volume and brightness as two big sliders on top, the mic
    // and dark mode as square buttons at their ends, the rest as one even row of tiles
    let (sh, gap) = (46.0, 10.0);
    let mut sy = y + 2.0;
    let mut used: Vec<Hit> = Vec::new();
    for (slider_hit, side) in [(Hit::VolumeBtn, Hit::MicMute), (Hit::BrightBtn, Hit::Dark)] {
        if !has(slider_hit) {
            continue;
        }
        used.push(slider_hit);
        let side_btn = has(side).then(|| visible.iter().find(|b| b.0 == side)).flatten();
        let bw = if side_btn.is_some() { w - sh - gap } else { w };
        if slider_hit == Hit::VolumeBtn {
            let v = if muted { 0.0 } else { cx.volume };
            big_slider(c, cx, (x, sy, bw, sh), Some(v), if muted { IC_MUTE } else { IC_VOL }, "V", &vol_label, Hit::Volume, a, hits);
            // the speaker icon mutes
            hits.add(x, sy, 40.0, sh, Hit::VolumeMute);
        } else {
            let none = tr("Monitor has no DDC/CI brightness", "Màn hình không hỗ trợ chỉnh sáng");
            big_slider(c, cx, (x, sy, bw, sh), cx.bright, IC_SUN, "B", &cx.bright.map(pct).unwrap_or_else(|| none.into()), Hit::Bright, a, hits);
        }
        if let Some((hit, code, fb, _, on, col)) = side_btn {
            used.push(*hit);
            let bx = x + w - sh;
            let hov = cx.hv(*hit);
            let bg = if *on { *col } else { WHITE };
            c.rrect(bx, sy, sh, sh, 14.0, bg, a * if *on { 0.95 } else { mix(0.10, 0.17, hov) });
            let fg = if *on && *col == WHITE { BLACK } else { WHITE };
            let dim = if *hit == Hit::MicMute && mic_muted.is_none() { 0.4 } else { 1.0 };
            ic(c, *code, fb, bx + sh / 2.0, sy + sh / 2.0, 19.0, fg, a * dim);
            hits.add(bx, sy, sh, sh, *hit);
        }
        sy += sh + gap;
    }
    // the rest: tiles with the icon over the name, up to 5 a row, the rows centred
    let rest: Vec<_> = visible.iter().filter(|b| !used.contains(&b.0)).collect();
    let per = rest.len().clamp(1, 5);
    let (tg, th) = (8.0, 74.0);
    let tw = (w - tg * (per as f32 - 1.0)) / per as f32;
    let ty0 = sy + if used.is_empty() { 0.0 } else { 6.0 };
    for (i, (hit, code, fb, label, on, col)) in rest.iter().map(|b| **b).enumerate() {
        let (r, k) = (i / per, i % per);
        let in_row = (rest.len() - r * per).min(per);
        let lead = (tw + tg) * (per - in_row) as f32 / 2.0;
        let bx = x + lead + (tw + tg) * k as f32;
        let by = ty0 + r as f32 * (th + tg);
        let hov = cx.hv(*hit);
        let bg = if *on { *col } else { WHITE };
        c.rrect(bx, by, tw, th, 16.0, bg, a * if *on { 0.95 } else { mix(0.08, 0.15, hov) });
        let fg = if *on && *col == WHITE { BLACK } else { WHITE };
        let fg = match hit {
            Hit::Record if cx.rec.0.is_none() => RED,
            Hit::VolumeBtn if muted => RED,
            _ => fg,
        };
        let (icx, icy) = (bx + tw / 2.0, by + 28.0);
        let dim = if *hit == Hit::MicMute && mic_muted.is_none() { 0.4 } else { 1.0 };
        if *hit == Hit::Dock {
            dock_icon(c, icx, icy, !cx.taskbar, a);
        } else {
            ic(c, *code, fb, icx, icy, 20.0, fg, a * dim);
        }
        let label = c.fit(label, 11.5, tw - 8.0);
        let lc = if *on && *col == WHITE { BLACK } else { WHITE };
        c.text(&label, icx, by + 55.0, 11.5, 0.5, 0.5, lc, a * if *on { 0.95 } else { 0.75 });
        hits.add(bx, by, tw, th, *hit);
    }
}

/// A big slider like a phone's control center: a rounded bar that fills from the left, the
/// icon inside it on the left, the value on the right. `v` None: not available (`label` says why).
#[allow(clippy::too_many_arguments)]
fn big_slider(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), v: Option<f32>, icon: char, fb: &str, label: &str, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    c.rrect(x, y, w, h, 14.0, WHITE, a * mix(0.10, 0.14, hov));
    let Some(v) = v else {
        ic(c, icon, fb, x + 22.0, y + h / 2.0, 18.0, WHITE, a * 0.4);
        let t = c.fit(label, 12.0, w - 56.0);
        c.text(&t, x + 44.0, y + h / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
        return;
    };
    let fw = (w * v.clamp(0.0, 1.0)).max(if v > 0.0 { 28.0 } else { 0.0 });
    if fw > 0.0 {
        // the fill: a rounded bar clipped to the track's left end
        c.rrect(x, y, fw, h, 14.0f32.min(fw / 2.0), WHITE, a * 0.92);
    }
    let icol = if fw > 36.0 { BLACK } else { WHITE };
    ic(c, icon, fb, x + 22.0, y + h / 2.0, 18.0, icol, a);
    let tcol = if fw > w - 18.0 { BLACK } else { WHITE };
    c.text(label, x + w - 16.0, y + h / 2.0, 12.5, 1.0, 0.5, tcol, a * 0.85);
    // the drag maps across the whole bar (main.rs reads the rect less 6 px each side)
    hits.add(x - 6.0, y, w + 12.0, h, hit);
}

// ---------------------------------------------------------------- clipboard history

fn clip_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.clips.is_empty() {
        let hint = tr(
            "Text, pictures and files you copy show up here. Click one to copy it again.",
            "Chữ, ảnh và file bạn copy sẽ hiện ở đây. Bấm vào để copy lại.",
        );
        empty_state(c, IC_PASTE, tr("Nothing copied yet", "Chưa copy gì"), hint, (x + w / 2.0, y + h / 2.0 - 10.0, w), a);
        return;
    }
    let clear = tr("Clear", "Xoá hết");
    let cw = c.text_width(clear, 12.0) + 26.0;
    let hov = cx.hv(Hit::ClipClear);
    c.rrect(x + w - cw, y - 3.0, cw, 22.0, 11.0, WHITE, a * mix(0.1, 0.2, hov));
    ic(c, IC_TRASH, "", x + w - cw + 11.0, y + 8.0, 10.0, WHITE, a * 0.8);
    c.text(clear, x + w - 8.0, y + 8.0, 12.0, 1.0, 0.5, WHITE, a * 0.8);
    hits.add(x + w - cw, y - 3.0, cw, 22.0, Hit::ClipClear);

    // the search box: typing keeps the entries that have it (accents and case don't matter)
    let (query, focus, scroll) = cx.clip_find;
    let (sx, sw) = (x, w - cw - 8.0);
    c.rrect(sx, y - 3.0, sw, 22.0, 11.0, WHITE, a * if focus { 0.16 } else { mix(0.07, 0.12, cx.hv(Hit::ClipSearch)) });
    ic(c, IC_SEARCH, "", sx + 13.0, y + 8.0, 10.0, WHITE, a * 0.6);
    if query.is_empty() && !focus {
        let t = format!("{} {} {}", tr("Search", "Tìm trong"), cx.clips.len(), tr("items", "mục"));
        c.text(&t, sx + 26.0, y + 8.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        let mut shown: &str = query;
        while c.text_width(shown, 12.0) > sw - 40.0 {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, sx + 26.0, y + 8.0, 12.0, 0.0, 0.5, WHITE, a);
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            c.rrect(sx + 27.0 + c.text_width(shown, 12.0), y + 2.0, 1.4, 12.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(sx, y - 3.0, sw, 22.0, Hit::ClipSearch);

    let row = 29.0;
    let q = fold(query.trim());
    let found: Vec<usize> = (0..cx.clips.len()).filter(|&i| q.is_empty() || fold(&cx.clips[i].text).contains(&q)).collect();
    if found.is_empty() {
        c.text(tr("Nothing has that", "Không có mục nào khớp"), x + w / 2.0, y + 60.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
    }
    // as many rows as fit above the hint; the wheel moves through the rest
    let fit = (((h - 26.0 - 18.0) / (row + 2.0)).floor() as usize).max(1);
    cx.clip_max.set(found.len().saturating_sub(fit));
    let first = scroll.min(found.len().saturating_sub(fit));
    if found.len() > fit {
        let total = found.len();
        let th = (h - 44.0) * fit as f32 / total as f32;
        let ty = y + 26.0 + (h - 44.0 - th) * first as f32 / (total - fit) as f32;
        c.rrect(x + w + 5.0, ty, 3.0, th, 1.5, WHITE, a * 0.3);
    }
    for (k, &i) in found.iter().skip(first).take(fit).enumerate() {
        let it = &cx.clips[i];
        let ry = y + 26.0 + k as f32 * (row + 2.0);
        let hov = matches!(cx.hover, Some(Hit::Clip(j)) | Some(Hit::ClipPin(j)) | Some(Hit::ClipConvert(j)) | Some(Hit::ClipView(j)) if j == i);
        c.rrect(x, ry, w, row, 9.0, WHITE, a * mix(0.07, 0.16, cx.hv(Hit::Clip(i)).max(cx.hv(Hit::ClipPin(i)))));
        // held down: the row fills up until it pastes
        if let Some((j, k)) = cx.hold {
            if j == i && k > 0.0 {
                c.rrect(x, ry, (w * ease_out(k)).max(18.0), row, 9.0, WHITE, a * 0.14);
            }
        }
        // a bar in the color of the kind: text, image, pinned
        let bar = if it.pinned { CLIP_PIN } else if it.image.is_some() { GREEN } else if it.files { [255, 196, 70] } else { CLIP_TEXT };
        c.rrect(x + 8.0, ry + 7.0, 3.0, row - 14.0, 1.5, bar, a);
        let mut tx = x + 18.0;
        let label = match &it.image {
            Some(img) => {
                c.image(&img.thumb, crate::clip::THUMB, tx, ry + 4.0, row - 8.0, row - 8.0, 4.0, a);
                tx += row - 2.0;
                format!("{} · {}×{}", tr("Image", "Ảnh"), img.w, img.h)
            }
            None if it.files => {
                // copied files: a folder / file mark, then the names
                let paths = it.paths();
                let leaf = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
                let dir = paths.len() == 1 && std::path::Path::new(paths[0]).is_dir();
                ic(c, if dir { IC_FOLDER } else { IC_FILE }, "", tx + 7.0, ry + row / 2.0, 13.0, [255, 196, 70], a);
                tx += 20.0;
                match paths.len() {
                    1 => leaf(paths[0]),
                    n => format!("{n} file · {}", paths.iter().map(|p| leaf(p)).collect::<Vec<_>>().join(", ")),
                }
            }
            None => match color_of(&it.text) {
                // a color code: a dot of that color in front
                Some(col) => {
                    c.circle(tx + 7.0, ry + row / 2.0, 8.0, WHITE, a * 0.3);
                    c.circle(tx + 7.0, ry + row / 2.0, 7.0, col, a);
                    tx += 20.0;
                    it.text.trim().to_string()
                }
                None => it.text.split_whitespace().collect::<Vec<_>>().join(" "),
            },
        };
        let pin_w = 26.0;
        let tag = if it.pinned { tr(" · Pinned", " · Đã ghim") } else { "" };
        let tag_w = if tag.is_empty() { 0.0 } else { c.text_width(tag, 12.0) };
        // the eye (left of Save on an image, left of the pin otherwise); on hover the text makes room
        let ex = if it.image.is_some() { x + w - pin_w * 1.5 - 6.0 - 22.0 - 17.0 } else { x + w - pin_w - 18.0 };
        let room = if hov { ex - 15.0 } else { x + w - pin_w - 6.0 };
        let one = c.fit(&label, 13.0, room - tx - tag_w);
        c.text(&one, tx, ry + row / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.9);
        if !tag.is_empty() {
            let after = tx + c.text_width(&one, 13.0);
            c.text(tag, after, ry + row / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
        }
        hits.add(x, ry, w, row, Hit::Clip(i));
        // pin button: always on a pinned row, on hover otherwise
        if it.pinned || hov {
            let px = x + w - pin_w / 2.0 - 4.0;
            let on = cx.hover == Some(Hit::ClipPin(i));
            if on {
                c.circle(px, ry + row / 2.0, 11.0, WHITE, a * 0.14);
            }
            let (code, col) = if it.pinned { (IC_PINNED, CLIP_PIN) } else { (IC_PIN, WHITE) };
            ic(c, code, "^", px, ry + row / 2.0, 12.0, col, a * if it.pinned || on { 1.0 } else { 0.6 });
            hits.add(px - pin_w / 2.0, ry, pin_w, row, Hit::ClipPin(i));
        }
        // look at it in full
        if hov {
            let on = cx.hover == Some(Hit::ClipView(i));
            c.circle(ex, ry + row / 2.0, 11.0, [44, 44, 50], a);
            if on {
                c.circle(ex, ry + row / 2.0, 11.0, WHITE, a * 0.14);
            }
            ic(c, IC_VIEW, "o", ex, ry + row / 2.0, 12.0, WHITE, a * if on { 1.0 } else { 0.75 });
            hits.add(ex - 13.0, ry, 26.0, row, Hit::ClipView(i));
        }
        // an image: save it as PNG / JPG / WEBP
        if it.image.is_some() && hov {
            let px = x + w - pin_w * 1.5 - 6.0;
            let on = cx.hover == Some(Hit::ClipConvert(i));
            c.rrect(px - 21.0, ry + 5.0, 42.0, row - 10.0, (row - 10.0) / 2.0, WHITE, a * if on { 0.3 } else { 0.16 });
            c.text(tr("Save", "Lưu"), px, ry + row / 2.0, 11.0, 0.5, 0.5, WHITE, a);
            hits.add(px - 22.0, ry, 44.0, row, Hit::ClipConvert(i));
        }
    }
    if cx.clips.len() > 1 && cx.hold.is_none() {
        let hint = tr("Hold to paste right away, or drag it out", "Nhấn giữ để dán ngay, hoặc kéo ra ngoài");
        c.text(hint, x + w / 2.0, y + h - 6.0, 11.0, 0.5, 0.5, WHITE, a * 0.35);
    }
}

/// Lowercase, Vietnamese accents taken off (đ → d): "Tiếng Việt" and "tieng viet" match.
pub fn fold(s: &str) -> String {
    const GROUPS: [(&str, char); 7] = [
        ("àáạảãâầấậẩẫăằắặẳẵ", 'a'),
        ("èéẹẻẽêềếệểễ", 'e'),
        ("ìíịỉĩ", 'i'),
        ("òóọỏõôồốộổỗơờớợởỡ", 'o'),
        ("ùúụủũưừứựửữ", 'u'),
        ("ỳýỵỷỹ", 'y'),
        ("đ", 'd'),
    ];
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_ascii() { c } else { GROUPS.iter().find(|g| g.0.contains(c)).map_or(c, |g| g.1) })
        .collect()
}

/// A copied color code: #RGB, #RRGGBB, #RRGGBBAA, rgb(r, g, b) / rgba(...).
pub fn color_of(text: &str) -> Option<Rgb> {
    let t = text.trim();
    if t.len() > 40 {
        return None;
    }
    if let Some(h) = t.strip_prefix('#') {
        let v: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
        return match v.len() {
            3 | 4 => Some([v[0] * 17, v[1] * 17, v[2] * 17]),
            6 | 8 => Some([v[0] * 16 + v[1], v[2] * 16 + v[3], v[4] * 16 + v[5]]),
            _ => None,
        };
    }
    let low = t.to_ascii_lowercase();
    let inner = low.strip_prefix("rgba(").or_else(|| low.strip_prefix("rgb("))?.strip_suffix(')')?;
    let n: Vec<u8> = inner.split([',', ' ', '/']).filter(|s| !s.is_empty()).take(3).map(|s| s.parse::<f32>().ok().map(|v| v.clamp(0.0, 255.0) as u8)).collect::<Option<_>>()?;
    (n.len() == 3).then(|| [n[0], n[1], n[2]])
}

/// The preview sheet: what it shows (None while the file is read), how far it is scrolled,
/// and where it tells how far it can scroll.
pub struct PeekView<'a> {
    pub peek: Option<&'a crate::peek::Peek>,
    pub scroll: f32,
    pub max: &'a std::cell::Cell<f32>,
    /// the button: "Copy" for a clip, "Open" for a file
    pub action: &'a str,
    /// opened from a list (an archive, copied files): a back button
    pub back: bool,
    /// an image: how far zoomed (1 = fitted), and the image point (0..1) at the middle
    pub zoom: f32,
    pub pan: (f32, f32),
    /// the panel tells where the image body is: x, y, w, h, fitted width, fitted height
    pub geom: &'a std::cell::Cell<[f32; 6]>,
    /// quick changes offered for a clip (TOOL_* ids), and a QR code shown instead of the body
    pub tools: &'a [u8],
    pub qr: Option<&'a (Vec<bool>, usize)>,
}

/// Settings → Music.
#[derive(Clone, Default)]
pub struct MusicPrefs {
    /// only music apps show on the island (no browser tabs)
    pub only: bool,
    /// the effect (fx::names), its color (0 album, 1 theme)
    pub fx: usize,
    pub color: usize,
    /// the background (backdrop::names) and the user's own picture
    pub backdrop: usize,
    pub file: String,
    /// beside the lyric in the pill: 1 the time, 2 the weather, 4 the eyes (Settings → Music)
    pub extras: u8,
}

/// The lyrics as drawn: the line just sung, the current one, the next one, and how far the
/// roll from the old line to the current one has gone (0..1, 1 = settled).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricView {
    /// lyrics shown this many seconds sooner (this song), set with the − / + by the lyrics
    pub shift: f32,
    /// karaoke: how much of the current line is sung (0..1)
    pub k: f32,
    pub old: String,
    pub cur: String,
    pub next: String,
    pub p: f32,
    /// the lines have times (real lyrics), so a click on one can jump there
    pub jump: bool,
}

/// Blend two colors, t = 0 gives `a`, t = 1 gives `b`.
pub fn mix_rgb(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t).round() as u8)
}

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

// ---------------------------------------------------------------- file shelf

fn shelf_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.shelf.is_empty() {
        // a drop zone with a fine outline
        let (zx, zy, zw, zh) = (x, y + 2.0, w, h - 8.0);
        c.rrect(zx, zy, zw, zh, 18.0, WHITE, a * 0.035);
        if let Some(p) = crate::draw::rrect_path(zx + 0.5, zy + 0.5, zw - 1.0, zh - 1.0, 17.5) {
            c.stroke(&p, 1.0, WHITE, a * 0.12);
        }
        let hint = tr(
            "Keep files here for later: drag them out, preview them, or get them on your phone.",
            "Để tạm file ở đây: kéo ra khi cần, xem trước, hoặc tải về điện thoại.",
        );
        empty_state(c, IC_FOLDER, tr("Drop files here", "Thả file vào đây"), hint, (x + w / 2.0, zy + zh / 2.0 - 6.0, w), a);
        return;
    }
    let col = w / 4.0;
    for (i, it) in cx.shelf.iter().enumerate().take(shelf::MAX) {
        let (r, k) = (i / 4, i % 4);
        let tx = x + col * k as f32;
        let ty = y + 4.0 + r as f32 * 104.0;
        let hov = matches!(cx.hover, Some(Hit::Shelf(id)) | Some(Hit::ShelfDel(id)) | Some(Hit::ShelfPhone(id)) | Some(Hit::ShelfConvert(id)) | Some(Hit::ShelfView(id)) if id == it.id);
        if hov || cx.hv(Hit::Shelf(it.id)) > 0.0 {
            c.rrect(tx + 2.0, ty - 2.0, col - 4.0, 98.0, 14.0, WHITE, a * 0.08 * cx.hv(Hit::Shelf(it.id)).max(cx.hv(Hit::ShelfDel(it.id))));
        }
        // document shape with the extension on it
        let (dx, dw, dh) = (tx + col / 2.0 - 22.0, 44.0, 54.0);
        c.rrect(dx, ty + 6.0, dw, dh, 8.0, ext_color(&it.name), a * 0.9);
        let ext = std::path::Path::new(&it.name)
            .extension()
            .map(|e| e.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        let ext = c.fit(&ext, 11.0, dw - 4.0);
        c.text(&ext, dx + dw / 2.0, ty + 6.0 + dh / 2.0, 11.0, 0.5, 0.5, WHITE, a);
        let name = c.fit(&it.name, 11.0, col - 8.0);
        c.text(&name, tx + col / 2.0, ty + 72.0, 11.0, 0.5, 0.5, WHITE, a * 0.85);
        c.text(&size_text(it.size), tx + col / 2.0, ty + 87.0, 10.0, 0.5, 0.5, WHITE, a * 0.4);
        hits.add(tx, ty - 2.0, col, 98.0, Hit::Shelf(it.id));
        if hov {
            let (qx, qy) = (dx + dw, ty + 6.0);
            c.circle(qx, qy, 9.0, [60, 60, 64], a);
            ic(c, IC_X, "x", qx, qy, 8.0, WHITE, a);
            hits.add(qx - 11.0, qy - 11.0, 22.0, 22.0, Hit::ShelfDel(it.id));
            // look inside (bottom-right corner of the document)
            let (vx, vy) = (dx + dw, ty + 6.0 + dh);
            let lit = cx.hover == Some(Hit::ShelfView(it.id));
            c.circle(vx, vy, 11.0, [60, 60, 64], a);
            if lit {
                c.circle(vx, vy, 11.0, WHITE, a * 0.18);
            }
            ic(c, IC_VIEW, "o", vx, vy, 11.0, WHITE, a);
            hits.add(vx - 12.0, vy - 12.0, 24.0, 24.0, Hit::ShelfView(it.id));
            // an image: convert it (the button sits over the extension label)
            if crate::convert::is_image(&it.path) {
                let (bx, by) = (dx + dw / 2.0, ty + 6.0 + dh / 2.0);
                let lit = cx.hover == Some(Hit::ShelfConvert(it.id));
                c.rrect(bx - 20.0, by - 10.0, 40.0, 20.0, 10.0, [28, 28, 32], a * if lit { 1.0 } else { 0.88 });
                c.text(tr("Convert", "Đổi"), bx, by, 11.0, 0.5, 0.5, WHITE, a);
                hits.add(bx - 22.0, by - 12.0, 44.0, 24.0, Hit::ShelfConvert(it.id));
            }
            // a phone with mig open: send it there
            if cx.clients > 0 {
                let (px, py) = (dx, ty + 6.0);
                let lit = cx.hover == Some(Hit::ShelfPhone(it.id));
                c.circle(px, py, 11.0, [10, 132, 255], a * if lit { 1.0 } else { 0.85 });
                ic(c, IC_PHONE, "P", px, py, 10.0, WHITE, a);
                hits.add(px - 12.0, py - 12.0, 24.0, 24.0, Hit::ShelfPhone(it.id));
            }
        }
    }
    let s = if cx.clients > 0 {
        tr("Drag a file out · the blue button sends it to the phone", "Kéo file ra để dùng · nút xanh gửi sang điện thoại")
    } else {
        tr("Drag a file out to use it · phone can download", "Kéo file ra để dùng · điện thoại tải được")
    };
    let s = c.fit(s, 11.0, w - 84.0);
    c.text(&s, x, y + h - 10.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    // clear the whole shelf in one tap
    let label = tr("Clear all", "Xoá hết");
    let bw = c.text_width(label, 11.0) + 20.0;
    let (bx, by) = (x + w - bw, y + h - 21.0);
    let hov = cx.hv(Hit::ShelfClear);
    c.rrect(bx, by, bw, 22.0, 11.0, RED, a * mix(0.22, 0.36, hov));
    c.text(label, bx + bw / 2.0, by + 11.0, 11.0, 0.5, 0.5, [255, 140, 130], a);
    hits.add(bx, by, bw, 22.0, Hit::ShelfClear);
}

fn ext_color(name: &str) -> Rgb {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" => [255, 149, 0],
        "mp4" | "mkv" | "mov" | "avi" | "webm" => [175, 82, 222],
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => [255, 55, 95],
        "pdf" => [255, 69, 58],
        "doc" | "docx" | "txt" | "md" => [0, 122, 255],
        "xls" | "xlsx" | "csv" => [52, 199, 89],
        "zip" | "rar" | "7z" => [142, 142, 147],
        _ => [72, 72, 78],
    }
}

pub fn size_text(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else {
        format!("{} KB", (b / 1e3).round().max(1.0))
    }
}

// ---------------------------------------------------------------- phone remote

fn button(c: &mut Canvas, cx: &Ctx, label: &str, x: f32, y: f32, w: f32, h: f32, hit: Hit, primary: bool, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let (bg, al, fg) = if primary { (WHITE, mix(1.0, 0.85, hov), BLACK) } else { (WHITE, mix(0.13, 0.22, hov), WHITE) };
    c.rrect(x, y, w, h, h / 2.0, bg, a * al);
    c.text(label, x + w / 2.0, y + h / 2.0, 13.0, 0.5, 0.5, fg, a);
    hits.add(x, y, w, h, hit);
}

fn phone_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let Some(info) = &cx.phone else {
        let hint = tr(
            "Touchpad, keyboard, media keys, files both ways and the computer's clipboard. Same Wi-Fi, or anywhere over the internet.",
            "Bàn di chuột, gõ phím, nút nhạc, gửi file hai chiều và clipboard máy tính. Chung Wi-Fi, hoặc mọi nơi qua internet.",
        );
        empty_state(c, IC_PHONE, tr("Your phone as a remote", "Điện thoại làm remote"), hint, (x + w / 2.0, y + h / 2.0 - 36.0, w), a);
        button(c, cx, tr("Turn on", "Bật"), x + w / 2.0 - 70.0, y + h - 50.0, 140.0, 38.0, Hit::Phone, true, a, hits);
        return;
    };
    phone_on(c, cx, info, (x, y, w, h), a, hits);
}

fn phone_on(c: &mut Canvas, cx: &Ctx, info: &remote::Info, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    // QR on a white card; snap module size to whole device pixels so it stays crisp
    let card = 150.0;
    c.rrect(x, y + 2.0, card, card, 14.0, QR_LIGHT, a);
    if info.qr_size > 0 {
        let n = info.qr_size as f32;
        let m = ((card - 20.0) * cx.scale / n).floor().max(1.0) / cx.scale;
        let off = (card - m * n) / 2.0;
        for (i, dark) in info.qr.iter().enumerate() {
            if *dark {
                let (qx, qy) = ((i % info.qr_size) as f32, (i / info.qr_size) as f32);
                c.rect(x + off + qx * m, y + 2.0 + off + qy * m, m, m, QR_DARK, a);
            }
        }
    }
    // beside the code: what to do, and whether a phone is there
    let tx = x + card + 16.0;
    let tw = w - card - 16.0;
    let title = c.fit(tr("Scan to connect", "Quét để kết nối"), 15.0, tw);
    c.text(&title, tx, y + 14.0, 15.0, 0.0, 0.5, WHITE, a);
    let how = c.fit(tr("with the phone camera", "bằng camera điện thoại"), 12.0, tw);
    c.text(&how, tx, y + 33.0, 12.0, 0.0, 0.5, WHITE, a * 0.55);
    let (dot, txt) = if cx.clients > 0 { (GREEN, tr("Phone connected", "Đã kết nối")) } else { (MIC_ORANGE, tr("Waiting for a phone", "Chờ điện thoại")) };
    let (sy, sh) = (y + 52.0, 26.0);
    let txt = c.fit(txt, 12.0, tw - 30.0);
    let sw = c.text_width(&txt, 12.0) + 32.0;
    c.rrect(tx, sy, sw.min(tw), sh, sh / 2.0, WHITE, a * 0.07);
    c.circle(tx + 13.0, sy + sh / 2.0, 4.0, dot, a);
    c.text(&txt, tx + 23.0, sy + sh / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.9);
    let host = c.fit(&info.lan, 11.0, tw);
    c.text(&host, tx, y + 92.0, 11.0, 0.0, 0.5, WHITE, a * 0.42);
    let _ = CAM_GREEN;
    let bw = (tw - 8.0) / 2.0;
    button(c, cx, tr("New code", "Mã mới"), tx, y + card - 34.0, bw, 34.0, Hit::PhoneKey, false, a, hits);
    button(c, cx, tr("Turn off", "Tắt"), tx + bw + 8.0, y + card - 34.0, bw, 34.0, Hit::Phone, false, a, hits);

    // two settings on one card
    let rh = 44.0;
    let top = (y + card + 12.0).min(y + h - 2.0 * rh);
    card_rows(c, x, top, w, &[rh, rh], a);
    // over the internet (the user's relay): the first switch-on takes its address from the clipboard
    let (url, on, online) = (crate::relay::url().is_some(), crate::relay::enabled(), crate::relay::online());
    let (state, scol) = match (url, on, online) {
        (false, ..) => (tr("copy the relay address, then switch on", "copy địa chỉ relay rồi bật"), None),
        (true, false, _) => (tr("off · same Wi-Fi only", "tắt · chỉ chung Wi-Fi"), None),
        (true, true, true) => (tr("on · any network", "đang bật · mọi mạng"), Some(GREEN)),
        (true, true, false) => (tr("connecting…", "đang nối…"), Some(MIC_ORANGE)),
    };
    let mid = top + rh / 2.0;
    row_hover(c, x, top, w, rh, cx.hv(Hit::PhoneRelay), a);
    c.text(tr("Over the internet", "Qua internet"), x + 14.0, mid - 8.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let mut sx = x + 14.0;
    if let Some(col) = scol {
        c.circle(sx + 3.0, mid + 9.0, 3.0, col, a);
        sx += 11.0;
    }
    let state = c.fit(state, 11.5, w - 90.0);
    c.text(&state, sx, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    toggle(c, cx, x + w - 12.0, mid, on, Hit::PhoneRelay, a, hits);
    hits.add(x, top, w - 60.0, rh, Hit::PhoneRelay);
    // files from the phone: ask first (like LocalSend), saved in Downloads\mig
    let mid = top + rh * 1.5;
    c.text(tr("Ask before receiving files", "Hỏi trước khi nhận file"), x + 14.0, mid - 8.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let note = c.fit(tr("saved in Downloads\\mig", "lưu vào Downloads\\mig"), 11.5, w - 90.0);
    c.text(&note, x + 14.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    switch(c, cx, x + w - 12.0, mid, crate::remote::ask_first(), Setting::PhoneAsk, a, hits);
}

/// A plain card split into rows by hairlines (like `card`, with the panel's own inset).
fn card_rows(c: &mut Canvas, x: f32, y: f32, w: f32, heights: &[f32], a: f32) {
    let h: f32 = heights.iter().sum();
    c.rrect(x, y, w, h, 14.0, WHITE, a * 0.06);
    let mut ry = y;
    for rh in &heights[..heights.len().saturating_sub(1)] {
        ry += rh;
        c.rect(x + 14.0, ry - 0.5, w - 28.0, 1.0, WHITE, a * 0.07);
    }
}

// ---------------------------------------------------------------- call pill

/// Collapsed island while the microphone is in use: mic button (mute) + call timer.
pub fn draw_call(c: &mut Canvas, cx: &Ctx, secs: u64, eyes: Option<crate::eyes::Eyes>, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let cy = y + h / 2.0;
    let muted = cx.audio.mic_muted == Some(true);
    let (mx, col) = (x + 22.0, if muted { RED } else { MIC_ORANGE });
    if cx.hv(Hit::CallMute) > 0.0 {
        c.circle(mx, cy, 13.0, WHITE, a * 0.15 * cx.hv(Hit::CallMute));
    }
    ic(c, if muted { IC_MIC_OFF } else { IC_MIC }, "M", mx, cy, 13.0, col, a);
    hits.add(x, y, 44.0, h, Hit::CallMute);
    let label = if muted { tr("Muted", "Đã tắt mic") } else { tr("Mic on", "Mic đang bật") };
    c.text(label, x + 42.0, cy, 12.0, 0.0, 0.5, WHITE, a * 0.6);
    if let Some(e) = eyes {
        crate::eyes::draw(c, e, x + w - 72.0, cy, a);
    }
    let t = format!("{}:{:02}", secs / 60, secs % 60);
    c.text(&t, x + w - 18.0, cy, 13.0, 1.0, 0.5, col, a);
}

/// A small screen showing the mode the Dock button switches to: a bar along the bottom
/// (taskbar) or a pill at the top edge.
fn dock_icon(c: &mut Canvas, cx: f32, cy: f32, to_taskbar: bool, a: f32) {
    let (w, h) = (26.0, 18.0);
    let (x, y) = (cx - w / 2.0, cy - h / 2.0 - 2.0);
    c.rrect(x, y, w, h, 3.5, WHITE, a * 0.3);
    c.rrect(cx - 4.0, y + h + 1.5, 8.0, 2.0, 1.0, WHITE, a * 0.6);
    if to_taskbar {
        c.rrect(x, y + h - 4.5, w, 4.5, 2.0, WHITE, a);
        c.rrect(cx - 4.0, y + h - 3.5, 8.0, 2.5, 1.25, BLACK, a);
    } else {
        c.rrect(cx - 6.0, y + 2.0, 12.0, 4.0, 2.0, WHITE, a);
    }
}

// ---------------------------------------------------------------- ask

fn ask_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let (text, answer, focus) = cx.ask;
    // the input box
    let (fh, fy) = (40.0, y + 2.0);
    let hov = cx.hv(Hit::AskField);
    c.rrect(x, fy, w, fh, fh / 2.0, WHITE, a * if focus { 0.16 } else { mix(0.08, 0.12, hov) });
    ic(c, IC_SEARCH, "?", x + 22.0, fy + fh / 2.0, 14.0, WHITE, a * 0.6);
    let tx = x + 42.0;
    if text.is_empty() && !focus {
        c.text(tr("Ask: time, 12*7, 100 usd…", "Hỏi: mấy giờ, 12*7, 100 usd…"), tx, fy + fh / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        // keep the end of a long line in view
        let room = w - 42.0 - 18.0;
        let mut shown: &str = text;
        while c.text_width(shown, 14.0) > room {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, tx, fy + fh / 2.0, 14.0, 0.0, 0.5, WHITE, a);
        // caret, blinking
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            let cxp = tx + c.text_width(shown, 14.0) + 2.0;
            c.rrect(cxp, fy + 11.0, 1.6, fh - 22.0, 0.8, WHITE, a * 0.9);
        }
    }
    hits.add(x, fy, w, fh, Hit::AskField);

    // settings whose name matches what is typed: a tap opens their page
    let found = find_settings(text, 4);
    if answer.is_empty() && !found.is_empty() {
        let mut ry = fy + fh + 22.0;
        caption(c, tr("Settings", "Cài đặt"), x, ry, a);
        ry += 14.0;
        let vi = crate::i18n::is_vi();
        for i in found {
            let (en, vn, page, _) = SETTINGS_INDEX[i];
            let hit = Hit::SetJump(i);
            let rh = 36.0;
            c.rrect(x, ry, w, rh - 4.0, 10.0, WHITE, a * mix(0.06, 0.13, cx.hv(hit)));
            ic(c, '\u{E713}', "*", x + 18.0, ry + (rh - 4.0) / 2.0, 13.0, WHITE, a * 0.6);
            let name = c.fit(if vi { vn } else { en }, 13.0, w - 130.0);
            c.text(&name, x + 36.0, ry + (rh - 4.0) / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.9);
            c.text(settings_page_name(page), x + w - 14.0, ry + (rh - 4.0) / 2.0, 11.5, 1.0, 0.5, WHITE, a * 0.45);
            hits.add(x, ry, w, rh - 4.0, hit);
            ry += rh;
        }
        return;
    }
    // the answer: one big line, or a long one (a translation) wrapped smaller, in place of the tips
    let long = !answer.is_empty() && c.text_width(answer, 20.0) > w - 8.0;
    if long {
        for (i, line) in wrap(c, answer, 14.0, w - 8.0, 7).iter().enumerate() {
            c.text(line, x + 4.0, fy + fh + 24.0 + i as f32 * 21.0, 14.0, 0.0, 0.5, WHITE, a);
        }
        return;
    }
    if !answer.is_empty() {
        c.text(answer, x + 4.0, fy + fh + 30.0, 20.0, 0.0, 0.5, WHITE, a);
    }
    // what it can do: examples to tap, which ask them right away
    let cy = fy + fh + if answer.is_empty() { 22.0 } else { 62.0 };
    caption(c, tr("Try", "Thử hỏi"), x, cy, a);
    let (ch, gap) = (26.0, 6.0);
    let (mut tx, mut ty) = (x, cy + 20.0);
    for (i, q) in ask_examples().iter().enumerate() {
        let tw = c.text_width(q, 12.0) + 24.0;
        if tx + tw > x + w && tx > x {
            tx = x;
            ty += ch + gap;
        }
        let hit = Hit::AskTry(i);
        c.rrect(tx, ty, tw, ch, ch / 2.0, WHITE, a * mix(0.08, 0.16, cx.hv(hit)));
        c.text(q, tx + tw / 2.0, ty + ch / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(tx, ty, tw, ch, hit);
        tx += tw + gap;
    }
    let mut ny = ty + ch + 14.0;
    caption(c, tr("Anything else: Enter searches the web", "Câu khác: Enter để tìm trên web"), x, ny, a);
    let hk = cx.hotkeys[crate::keys::HK_ASK];
    if hk.vk != 0 {
        ny += 18.0;
        caption(c, &format!("{} {}", tr("From anywhere:", "Mở từ bất cứ đâu:"), crate::keys::name(hk)), x, ny, a);
    }
}

/// Questions the Ask tab offers to try (main asks the one tapped).
pub fn ask_examples() -> [&'static str; 6] {
    [
        tr("what time", "mấy giờ"),
        tr("today", "hôm nay"),
        "12*7",
        tr("15% of 200", "15% của 200"),
        tr("100 usd to vnd", "100 usd sang vnd"),
        tr("translate hello", "dịch hello"),
    ]
}

/// Break `s` into at most `max` lines of width `w` at spaces (a last line that does not fit
/// ends with "…").
fn wrap(c: &Canvas, s: &str, px: f32, w: f32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if c.text_width(&next, px) <= w || cur.is_empty() {
            cur = next;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max {
        let rest = lines[max - 1..].join(" ");
        lines.truncate(max - 1);
        lines.push(c.fit(&format!("{rest} …"), px, w));
    }
    lines.into_iter().map(|l| c.fit(&l, px, w)).collect()
}

// ---------------------------------------------------------------- settings

/// Settings rows sit in rounded cards: one height, the label on the left, its control on the right.
const ROW_H: f32 = 24.0;
/// how far labels and controls sit in from a card's sides
const IN: f32 = 12.0;
/// space between two cards
const GAP: f32 = 8.0;
const IC_CHECK: char = '\u{E73E}';
const IC_DOWN: char = '\u{E70D}';
const IC_UP: char = '\u{E70E}';

/// A card of rows `heights` tall, with hairlines between the rows.
fn card(c: &mut Canvas, x: f32, y: f32, w: f32, heights: &[f32], a: f32) {
    let h: f32 = heights.iter().sum();
    c.rrect(x, y, w, h, 12.0, WHITE, a * 0.06);
    let mut ry = y;
    for rh in &heights[..heights.len().saturating_sub(1)] {
        ry += rh;
        c.rect(x + IN, ry - 0.5, w - 2.0 * IN, 1.0, WHITE, a * 0.07);
    }
}

fn row_label(c: &mut Canvas, text: &str, x: f32, ry: f32, a: f32) {
    c.text(text, x + IN, ry + ROW_H / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.85);
}

/// A small title above a card.
fn caption(c: &mut Canvas, text: &str, x: f32, y: f32, a: f32) {
    c.text(text, x + 4.0, y + 6.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
}

/// The soft highlight of a row under the cursor.
fn row_hover(c: &mut Canvas, x: f32, ry: f32, w: f32, h: f32, k: f32, a: f32) {
    if k > 0.0 {
        c.rrect(x + 3.0, ry + 2.0, w - 6.0, h - 4.0, 9.0, WHITE, a * 0.05 * k);
    }
}

/// An open drop-down list. It is drawn after the page, so it lies over the rows below it.
struct Menu {
    right: f32,
    top: f32,
    row_top: f32,
    /// (name, what it sets, can be chosen)
    items: Vec<(String, Setting, bool)>,
    chosen: Setting,
}

/// A row with one of several choices: shows the chosen one, a click opens the list (row `id`).
/// `other` names a value that is none of the items.
#[allow(clippy::too_many_arguments)]
fn pick_row(
    c: &mut Canvas,
    cx: &Ctx,
    id: u8,
    label: &str,
    (x, ry, w): (f32, f32, f32),
    items: &[(&str, Setting)],
    chosen: Setting,
    other: &str,
    a: f32,
    hits: &mut Hits,
) -> Option<Menu> {
    let open = cx.menu == Some(id);
    let hit = Hit::Set(Setting::Menu(id));
    row_hover(c, x, ry, w, ROW_H, if open { 1.0 } else { cx.hv(hit) }, a);
    row_label(c, label, x, ry, a);
    let value = items.iter().find(|i| i.1 == chosen).map_or(other, |i| i.0);
    let (right, mid) = (x + w - IN + 6.0, ry + ROW_H / 2.0);
    // the chosen value on a button, a chevron pointing where the list goes
    let room = w - 2.0 * IN - c.text_width(label, 12.5) - 44.0;
    let v = c.fit(value, 12.0, room.max(40.0));
    let bw = (c.text_width(&v, 12.0) + 40.0).max(76.0);
    let (bx, bh) = (right - bw, 22.0);
    let lit = if open { 1.0 } else { cx.hv(hit) };
    c.rrect(bx, mid - bh / 2.0, bw, bh, 7.0, WHITE, a * mix(0.08, 0.14, lit));
    c.text(&v, bx + 11.0, mid, 12.0, 0.0, 0.5, WHITE, a * 0.9);
    ic(c, if open { IC_UP } else { IC_DOWN }, "v", right - 13.0, mid + 0.5, 8.5, WHITE, a * 0.7);
    hits.add(x, ry, w, ROW_H, hit);
    open.then(|| Menu {
        right,
        top: mid + bh / 2.0 + 4.0,
        row_top: mid - bh / 2.0 - 4.0,
        items: items.iter().map(|(t, s)| (t.to_string(), *s, true)).collect(),
        chosen,
    })
}

fn draw_menu(c: &mut Canvas, cx: &Ctx, m: &Menu, (ceil, bottom): (f32, f32), a: f32, hits: &mut Hits) {
    // a click anywhere beside the list closes it
    hits.add(-4000.0, -4000.0, 9000.0, 9000.0, Hit::Set(Setting::MenuClose));
    let ih = 26.0;
    let widest = m.items.iter().map(|i| c.text_width(&i.0, 12.5)).fold(0.0, f32::max);
    let mw = (widest + 50.0).max(130.0);
    let mh = ih * m.items.len() as f32 + 8.0;
    let x0 = m.right - mw;
    // below the row, or above it when there is no room, or as low as fits when neither has room
    let y0 = if m.top + mh <= bottom {
        m.top
    } else if m.row_top - mh >= ceil {
        m.row_top - mh
    } else {
        (bottom - mh).max(ceil)
    };
    // a soft shadow under it, a thin light edge, then the items
    for (grow, al) in [(10.0, 0.05), (6.0, 0.08), (3.0, 0.12)] {
        c.rrect(x0 - grow, y0 - grow + 4.0, mw + 2.0 * grow, mh + 2.0 * grow, 12.0 + grow, BLACK, a * al);
    }
    c.rrect(x0 - 1.0, y0 - 1.0, mw + 2.0, mh + 2.0, 13.0, WHITE, a * 0.14);
    c.rrect(x0, y0, mw, mh, 12.0, crate::theme::BASE_BG, a);
    c.rrect(x0, y0, mw, mh, 12.0, WHITE, a * 0.07);
    for (i, (t, set, can)) in m.items.iter().enumerate() {
        let iy = y0 + 4.0 + ih * i as f32;
        let hit = Hit::Set(*set);
        let on = *set == m.chosen;
        // the chosen item sits on a lighter plate; the one under the cursor lights up
        let hov = if *can { cx.hv(hit) } else { 0.0 };
        if on || hov > 0.0 {
            c.rrect(x0 + 4.0, iy + 1.0, mw - 8.0, ih - 2.0, 7.0, WHITE, a * (if on { 0.10 } else { 0.0 } + 0.07 * hov));
        }
        let al = if !*can { 0.28 } else if on { 1.0 } else { 0.85 };
        c.text(t, x0 + 14.0, iy + ih / 2.0, 12.5, 0.0, 0.5, WHITE, a * al);
        if on {
            ic(c, IC_CHECK, "*", x0 + mw - 18.0, iy + ih / 2.0, 11.0, WHITE, a * 0.9);
        }
        if *can {
            hits.add(x0 + 4.0, iy, mw - 8.0, ih, hit);
        }
    }
}

/// Page names in a segmented control: a soft track, the chosen page on a lighter pill.
fn text_tabs(c: &mut Canvas, cx: &Ctx, center: f32, mid: f32, items: &[(&str, Hit)], chosen: usize, a: f32, hits: &mut Hits) {
    let px = 12.5;
    let pad = if items.len() > 4 { 9.0 } else { 16.0 };
    let (th, inset) = (26.0, 3.0);
    let widths: Vec<f32> = items.iter().map(|i| c.text_width(i.0, px) + 2.0 * pad).collect();
    let total: f32 = widths.iter().sum::<f32>() + 2.0 * inset;
    let x0 = center - total / 2.0;
    c.rrect(x0, mid - th / 2.0, total, th, th / 2.0, WHITE, a * 0.07);
    let mut tx = x0 + inset;
    for (i, (t, hit)) in items.iter().enumerate() {
        let on = i == chosen;
        let sw = widths[i];
        if on {
            c.rrect(tx, mid - th / 2.0 + inset, sw, th - 2.0 * inset, (th - 2.0 * inset) / 2.0, WHITE, a * 0.17);
        } else {
            let hov = cx.hv(*hit);
            if hov > 0.0 {
                c.rrect(tx, mid - th / 2.0 + inset, sw, th - 2.0 * inset, (th - 2.0 * inset) / 2.0, WHITE, a * 0.06 * hov);
            }
            hits.add(tx, mid - th / 2.0, sw, th, *hit);
        }
        let al = if on { 1.0 } else { mix(0.55, 0.8, cx.hv(*hit)) };
        c.text(t, tx + sw / 2.0, mid, px, 0.5, 0.5, WHITE, a * al);
        tx += sw;
    }
}

/// What a page shows while it has nothing: an icon in a soft circle, a line, a hint.
fn empty_state(c: &mut Canvas, icon: char, title: &str, hint: &str, (cx, cy, w): (f32, f32, f32), a: f32) {
    c.circle(cx, cy - 34.0, 26.0, WHITE, a * 0.07);
    ic(c, icon, "", cx, cy - 34.0, 22.0, WHITE, a * 0.75);
    let t = c.fit(title, 14.5, w - 20.0);
    c.text(&t, cx, cy + 8.0, 14.5, 0.5, 0.5, WHITE, a * 0.92);
    for (i, line) in wrap(c, hint, 12.0, (w - 40.0).min(280.0), 2).iter().enumerate() {
        c.text(line, cx, cy + 30.0 + i as f32 * 17.0, 12.0, 0.5, 0.5, WHITE, a * 0.55);
    }
}

fn settings_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let pages = [
        (tr("General", "Chung"), Hit::Set(Setting::Page(0))),
        (tr("Look", "Giao diện"), Hit::Set(Setting::Page(1))),
        (tr("Eyes", "Mắt"), Hit::Set(Setting::Page(2))),
        (tr("Music", "Nhạc"), Hit::Set(Setting::Page(3))),
        (tr("Buttons", "Nút"), Hit::Set(Setting::Page(4))),
        (tr("Record", "Quay"), Hit::Set(Setting::Page(5))),
    ];
    text_tabs(c, cx, x + w / 2.0, y + 7.0, &pages, cx.settings_page as usize, a, hits);
    let top = (x, y + 28.0, w);
    let menu = match cx.settings_page {
        1 => look_page(c, cx, top, a, hits),
        2 => eyes_page(c, cx, top, a, hits),
        3 => music_page(c, cx, top, a, hits),
        4 => buttons_page(c, cx, top, a, hits),
        5 => rec_page(c, cx, top, a, hits),
        _ => general_page(c, cx, top, a, hits),
    };
    if let Some(m) = menu {
        draw_menu(c, cx, &m, (y - 40.0, y + h), a, hits);
    }
    preview_card(c, cx, (x, y, w, h), a, hits);
}

// ---------------------------------------------------------------- settings preview

/// The setting a hovered control stands for: a choice in a list or a switch is itself, a row
/// with a list shows what it is set to now.
fn preview_of(cx: &Ctx, hit: Hit) -> Option<Setting> {
    let Hit::Set(s) = hit else { return None };
    Some(match s {
        Setting::Menu(id) => match id {
            0 => Setting::Lang(i18n::is_vi()),
            1 => Setting::HoverMode(cx.hover_mode),
            2 => Setting::Dock(cx.taskbar),
            3 => Setting::Align(cx.place.0.unwrap_or(1)),
            4 => Setting::NotifMode(cx.notif.0),
            10 => Setting::Skin(crate::theme::skin()),
            11 => Setting::Size(cx.ui.0 as usize),
            12 => Setting::EyeStyle(crate::eyes::style()),
            13 => Setting::EyeMood(crate::eyes::speed(0)),
            14 => Setting::Liquid(cx.liquid),
            15 => Setting::MusicFx(cx.music.fx),
            16 => Setting::FxColor(cx.music.color),
            17 => Setting::Backdrop(cx.music.backdrop),
            20 => Setting::RecRegion(cx.rec.1.region),
            21 => Setting::RecFps(cx.rec.1.fps),
            22 => Setting::TimerFocus(cx.timer_len.0),
            23 => Setting::TimerBreak(cx.timer_len.1),
            g @ 30..=39 => {
                let g = (g - 30) as usize;
                let now = crate::keys::ACTIONS.iter().position(|act| *act == crate::keys::action(g)).unwrap_or(0);
                Setting::GestureSet(g, now)
            }
            _ => return None,
        },
        Setting::Page(_) | Setting::MenuClose | Setting::ControlsReset | Setting::PhoneAsk | Setting::BackdropPick => return None,
        Setting::SettingsExport | Setting::SettingsImport => return None,
        Setting::Accent(_) | Setting::Tone(_) => return None,
        Setting::ConvFormat(_) | Setting::ConvSize(_) | Setting::ConvQuality(_) => return None,
        s => s,
    })
}

/// One line or two on what a setting does.
fn preview_text(s: Setting) -> String {
    use crate::keys;
    let t = |en: &'static str, vi: &'static str| tr(en, vi).to_string();
    match s {
        Setting::Lang(true) => t("Vietnamese everywhere in mig", "Chữ trong mig bằng tiếng Việt"),
        Setting::Lang(false) => t("English everywhere in mig", "Chữ trong mig bằng tiếng Anh"),
        Setting::HoverMode(false) => t("Click the island to open it and to switch tabs", "Bấm vào island để mở bảng và đổi tab"),
        Setting::HoverMode(true) => t("Rest the cursor on the island: it opens by itself", "Đưa chuột lên island là bảng tự mở, không cần bấm"),
        Setting::Dock(false) => t("A notch hanging from the top of the screen", "Notch treo ở mép trên màn hình"),
        Setting::Dock(true) => t("A pill inside the taskbar, opening upward", "Viên thuốc nằm trong taskbar, mở lên trên"),
        Setting::Align(0) => t("On the left of the screen", "Ở bên trái màn hình"),
        Setting::Align(2) => t("On the right of the screen", "Ở bên phải màn hình"),
        Setting::Align(_) => t("In the middle of the screen", "Ở giữa màn hình"),
        Setting::Notif => t("App notifications drop down from the island", "Thông báo của các app hiện trên island"),
        Setting::Autostart => t("mig opens by itself when Windows starts", "mig tự mở khi bật máy"),
        Setting::Capture => t("Off: screenshots and recordings leave the island out", "Tắt thì ảnh chụp và video quay màn hình không có island"),
        Setting::DragLock => t("The island stays put: it can't be dragged sideways", "Island đứng yên, không kéo sang ngang được"),
        Setting::AutoRestart => t("A small helper opens mig again if it ever crashes", "Một tiến trình nhỏ mở lại mig nếu nó tắt đột ngột"),
        Setting::NotifMode(0) => t("App notifications drop down from the island; click one to open its app", "Thông báo hiện trên island, bấm để mở app"),
        Setting::NotifMode(1) => t("Only the app and how many: what they say stays hidden", "Chỉ hiện tên app và số tin, không hiện nội dung"),
        Setting::NotifMode(_) => t("No notifications on the island", "Không hiện thông báo trên island"),
        Setting::SettingsExport => t("Save every setting to a file, to bring to another PC", "Lưu mọi cài đặt ra file để mang sang máy khác"),
        Setting::SettingsImport => t("Take the settings from a saved file (mig starts over)", "Lấy cài đặt từ file đã lưu (mig sẽ mở lại)"),
        Setting::NotifUnmute => t("Apps turned off with the bell button show again", "Các app đã tắt bằng nút chuông sẽ hiện lại"),
        Setting::Theme(i) => format!("{} · {}", tr("Colors", "Màu"), crate::theme::theme_names()[i.min(crate::theme::THEMES.len() - 1)]),
        Setting::Accent(0) => t("The theme's own accent", "Màu nhấn của chủ đề"),
        Setting::Accent(_) => t("Buttons, sliders and the wave in this color", "Nút, thanh trượt và sóng theo màu này"),
        Setting::Tone(0) => t("The theme's own background", "Nền của chủ đề"),
        Setting::Tone(_) => t("The island and cards in this tone", "Island và thẻ theo tông này"),
        Setting::Skin(i) => match i {
            crate::theme::SKIN_FLOAT => t("A pill floating a little below the edge", "Viên thuốc lơ lửng cách mép một chút"),
            crate::theme::SKIN_TAB => t("A flat tab with small corners", "Thẻ phẳng, góc bo nhỏ"),
            crate::theme::SKIN_GLOW => t("The notch with a thin glowing rim", "Notch có viền sáng mảnh"),
            _ => t("Hangs from the edge, its sides curving into it", "Treo từ mép, hai bên cong liền vào mép"),
        },
        Setting::Size(i) => format!("{} {}%", tr("Everything at", "Island và chữ cỡ"), i),
        Setting::Minimal => t("When idle only the eyes show, in a small notch", "Lúc nghỉ chỉ còn đôi mắt trong notch nhỏ"),
        Setting::MusicOnly => t("Only music shows here: music apps, and Spotify or YouTube Music on the web; a video in a browser tab doesn't", "Chỉ hiện nhạc: app nghe nhạc, Spotify hay YouTube Music trên web; video trong trình duyệt thì không"),
        Setting::LyricExtra(_) => t("Off: the island shows only the lyric, roomier and calmer", "Tắt thì island chỉ hiện lời bài hát, gọn và dễ đọc hơn"),
        Setting::MusicFx(0) => t("No effect, just the song", "Không có hiệu ứng, chỉ có bài hát"),
        Setting::MusicFx(i) => format!("{} · {}", tr("While music plays", "Khi phát nhạc"), crate::fx::names()[i.min(crate::fx::COUNT - 1)]),
        Setting::FxColor(0) => t("The wave and effect take the album art's color", "Sóng và hiệu ứng lấy màu theo ảnh bìa"),
        Setting::FxColor(_) => t("The wave and effect take the theme's color", "Sóng và hiệu ứng lấy màu theo chủ đề"),
        Setting::Backdrop(0) => t("The island's own color", "Island giữ màu của chủ đề"),
        Setting::Backdrop(i) if i == crate::backdrop::OWN => t("A picture of yours behind the island", "Ảnh của bạn làm nền island"),
        Setting::Backdrop(i) => format!("{} · {}", tr("Background", "Nền"), crate::backdrop::names()[i.min(crate::backdrop::COUNT - 1)]),
        Setting::Liquid(0) => t("No wave: the edge stays straight", "Không có sóng, mép island thẳng"),
        Setting::Liquid(1) => t("A few soft waves, barely moving", "Ít sóng, gợn nhẹ"),
        Setting::Liquid(3) => t("Lots of small waves and drips, deep when it's loud", "Nhiều sóng nhỏ và giọt, nhạc to thì gợn sâu"),
        Setting::Liquid(_) => t("While music plays the edge ripples, a drop follows the cursor", "Khi nghe nhạc mép island gợn sóng, giọt chạy theo chuột"),
        Setting::EyeStyle(i) if i + 1 >= crate::eyes::STYLES => t("No eyes: the clock shows instead", "Không có mắt, hiện đồng hồ"),
        Setting::EyeStyle(i) => format!("{} · {}", tr("Eyes", "Mắt"), crate::eyes::style_names()[i]),
        Setting::EyeColor(i) => format!("{} · {}", tr("Eye color", "Màu mắt"), crate::eyes::color_names()[i.min(4)]),
        Setting::EyeMood(0) => t("Calm: slow blinks, the eyes follow lazily", "Điềm tĩnh: chớp chậm, liếc theo thong thả"),
        Setting::EyeMood(2) => t("Lively: quick blinks, the eyes dart after the cursor", "Lanh lợi: chớp nhanh, liếc theo chuột ngay"),
        Setting::EyeMood(_) => t("Blinks and follows the cursor at a normal pace", "Chớp và liếc theo chuột vừa phải"),
        Setting::RecRegion(false) => t("Records the whole screen the island is on", "Quay cả màn hình đang có island"),
        Setting::RecRegion(true) => t("Drag a box first: only that part is recorded", "Kéo một khung trước, chỉ quay phần đó"),
        Setting::RecFps(i) => format!("{} fps · {}", crate::record::FPS[i.min(crate::record::FPS.len() - 1)], tr("smoother video, bigger file", "càng cao video càng mượt, file càng nặng")),
        Setting::TimerFocus(i) => format!("{} {} {}", tr("Counts down", "Đếm ngược"), FOCUS_MIN[i.min(FOCUS_MIN.len() - 1)], tr("min, then tells you", "phút rồi báo")),
        Setting::TimerBreak(0) => t("No break: the timer stops when the time is up", "Không nghỉ: hết giờ là dừng"),
        Setting::TimerBreak(i) => format!("{} {} {}", tr("Then a", "Sau đó nghỉ"), BREAK_MIN[i.min(BREAK_MIN.len() - 1)], tr("min break", "phút")),
        Setting::RecSys => t("Records what the computer plays", "Thu tiếng máy đang phát"),
        Setting::RecMic => t("Records your microphone too", "Thu cả tiếng mic"),
        Setting::Hotkey(keys::HK_TEXT) => t("Drag around text on screen to copy it", "Kéo quanh chữ trên màn hình để copy"),
        Setting::Hotkey(_) => t("Opens Quick ask from anywhere", "Mở Hỏi nhanh từ bất cứ đâu"),
        Setting::GestureSet(g, i) => format!("{} → {}", keys::gesture_name(g), keys::ACTIONS[i.min(keys::ACTIONS.len() - 1)].name()),
        _ => String::new(),
    }
}

/// While a setting is under the cursor, a card beside the panel shows what it does: a small
/// picture of the island (or the screen) with that setting, and a line about it.
fn preview_card(c: &mut Canvas, cx: &Ctx, (x, y, _w, h): (f32, f32, f32, f32), a: f32, hits: &Hits) {
    let Some(hit) = cx.hover else { return };
    let Some(set) = preview_of(cx, hit) else { return };
    let k = cx.hv(hit);
    if k <= 0.0 {
        return;
    }
    let a = a * k;
    let text = preview_text(set);
    let lines = wrap(c, &text, 10.5, 104.0, 3);
    const CW: f32 = 120.0;
    let sh = 60.0;
    let ch = 8.0 + sh + 8.0 + 13.0 * lines.len() as f32 + 6.0;
    // beside the panel, level with the control (on the right when the island sits on the left)
    let at = hits.0.iter().rev().find(|r| r.hit == hit).map_or(y + h / 2.0, |r| r.y + r.h / 2.0);
    let py = (at - ch / 2.0).clamp(y - 40.0, y + h - ch);
    let px = if cx.place.0 == Some(0) { x + _w + PAD + 8.0 } else { x - PAD - 8.0 - CW };
    c.rrect(px - 1.0, py - 1.0, CW + 2.0, ch + 2.0, 15.0, WHITE, a * 0.16);
    c.rrect(px, py, CW, ch, 14.0, crate::theme::BASE_BG, a);
    let (sx, sy, sw) = (px + 8.0, py + 8.0, CW - 16.0);
    // the "screen": a soft desktop gradient
    c.fill_vgrad(draw::rrect_path(sx, sy, sw, sh, 9.0), sy, [88, 104, 150], a, sy + sh, [44, 50, 78], a);
    preview_scene(c, cx, set, (sx, sy, sw, sh), a);
    for (i, l) in lines.iter().enumerate() {
        c.text(l, sx, sy + sh + 14.0 + 13.0 * i as f32, 10.5, 0.0, 0.5, WHITE, a * 0.75);
    }
}

/// A tiny notch hanging from `top`, centered on `mx`.
fn mini_notch(c: &mut Canvas, mx: f32, top: f32, w: f32, h: f32, col: Rgb, a: f32) {
    c.fill(draw::hanging_path(mx - w / 2.0, top, w, top + h, (h / 2.0).min(7.0), 3.0), col, a);
}

/// Two small eyes.
fn mini_eyes(c: &mut Canvas, mx: f32, my: f32, col: Rgb, a: f32) {
    for s in [-1.0, 1.0] {
        c.rrect(mx + s * 4.0 - 1.4, my - 2.6, 2.8, 5.2, 1.4, col, a);
    }
}

/// A cursor arrow with its tip at (x, y).
fn mini_cursor(c: &mut Canvas, x: f32, y: f32, a: f32) {
    let pts = [(x, y), (x, y + 13.0), (x + 3.4, y + 9.8), (x + 6.0, y + 15.0), (x + 8.0, y + 14.0), (x + 5.6, y + 9.0), (x + 9.6, y + 9.0)];
    c.poly(&pts, BLACK, a * 0.6);
    let inner = [(x + 1.0, y + 2.4), (x + 1.0, y + 11.0), (x + 3.6, y + 8.4), (x + 6.4, y + 13.4), (x + 7.0, y + 13.1), (x + 4.6, y + 8.1), (x + 7.6, y + 8.1)];
    c.poly(&inner, WHITE, a);
}

fn preview_scene(c: &mut Canvas, cx: &Ctx, s: Setting, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    use crate::theme;
    let mx = x + w / 2.0;
    let eye = crate::theme::eye_color(crate::eyes::COLORS[crate::eyes::color()]);
    match s {
        Setting::Lang(vi) => {
            mini_notch(c, mx, y, 74.0, 18.0, BLACK, a);
            c.text(if vi { "Xin chào" } else { "Hello" }, mx, y + 9.0, 10.0, 0.5, 0.5, WHITE, a);
        }
        Setting::HoverMode(hover) => {
            if hover {
                // resting on it: it has opened
                c.fill(draw::hanging_path(mx - 38.0, y, 76.0, y + 40.0, 10.0, 3.0), BLACK, a);
                for i in 0..3 {
                    c.rrect(mx - 28.0, y + 10.0 + i as f32 * 8.0, 40.0 - i as f32 * 8.0, 3.0, 1.5, WHITE, a * 0.35);
                }
                mini_cursor(c, mx + 14.0, y + 22.0, a);
            } else {
                mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
                mini_eyes(c, mx, y + 7.0, eye, a);
                c.circle(mx + 4.0, y + 18.0, 7.0, WHITE, a * 0.25);
                c.circle(mx + 4.0, y + 18.0, 4.0, WHITE, a * 0.35);
                mini_cursor(c, mx + 4.0, y + 18.0, a);
            }
        }
        Setting::Dock(false) => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
        }
        Setting::Dock(true) => {
            c.rrect(x, y + h - 11.0, w, 11.0, 0.0, [24, 26, 34], a);
            c.rrect(x + 8.0, y + h - 11.0, w - 16.0, 0.5, 0.0, WHITE, a * 0.1);
            for i in 0..4 {
                c.rrect(mx + 6.0 + i as f32 * 8.0, y + h - 8.0, 5.0, 5.0, 1.0, WHITE, a * 0.4);
            }
            c.rrect(mx - 40.0, y + h - 9.0, 36.0, 7.0, 3.5, BLACK, a);
            mini_eyes(c, mx - 22.0, y + h - 5.5, eye, a * 0.9);
        }
        Setting::Align(i) => {
            let at = match i {
                0 => x + 26.0,
                2 => x + w - 26.0,
                _ => mx,
            };
            mini_notch(c, at, y, 40.0, 13.0, BLACK, a);
            mini_eyes(c, at, y + 6.5, eye, a);
        }
        Setting::Notif | Setting::NotifMode(_) | Setting::NotifUnmute => {
            c.fill(draw::hanging_path(mx - 40.0, y, 80.0, y + 26.0, 10.0, 3.0), BLACK, a);
            c.circle(mx - 26.0, y + 13.0, 6.0, [90, 170, 255], a);
            c.rrect(mx - 16.0, y + 8.0, 44.0, 3.5, 1.7, WHITE, a * 0.8);
            c.rrect(mx - 16.0, y + 15.0, 30.0, 3.0, 1.5, WHITE, a * 0.4);
        }
        Setting::Autostart => {
            mini_notch(c, mx, y, 40.0, 12.0, BLACK, a);
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                c.rrect(mx + dx * 6.0 - 5.0, y + 36.0 + dy * 6.0 - 5.0, 10.0, 10.0, 1.5, [120, 190, 255], a);
            }
        }
        Setting::Capture => {
            mini_notch(c, mx, y + 0.0, 40.0, 12.0, BLACK, a * if cx.settings.2 { 1.0 } else { 0.5 });
            // a viewfinder around the screen
            for (cx_, cy_, dx, dy) in [(x + 6.0, y + 6.0, 1.0, 1.0), (x + w - 6.0, y + 6.0, -1.0, 1.0), (x + 6.0, y + h - 6.0, 1.0, -1.0), (x + w - 6.0, y + h - 6.0, -1.0, -1.0)] {
                c.polyline(&[(cx_, cy_ + 9.0 * dy), (cx_, cy_), (cx_ + 9.0 * dx, cy_)], 1.6, WHITE, a * 0.85);
            }
            c.circle(mx, y + 38.0, 5.0, RED, a);
        }
        Setting::DragLock => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
            ic(c, '\u{E72E}', "L", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::AutoRestart => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E72C}', "R", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Theme(i) => {
            let p = &theme::THEMES[i.min(theme::THEMES.len() - 1)];
            // dodge the base colors the canvas remaps, like the swatches do
            let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) { [col[0], col[1], col[2] ^ 1] } else { col };
            c.fill(draw::hanging_path(mx - 40.0, y, 80.0, y + 46.0, 12.0, 3.0), raw(p.bg), a);
            c.rrect(mx - 30.0, y + 8.0, 60.0, 16.0, 6.0, raw(p.card), a);
            c.rrect(mx - 24.0, y + 14.5, 26.0, 3.0, 1.5, raw(p.fg), a * 0.9);
            c.circle(mx + 20.0, y + 16.0, 4.0, raw(p.accent), a);
            c.rrect(mx - 30.0, y + 30.0, 60.0, 8.0, 4.0, raw(p.card), a);
            c.rrect(mx - 30.0, y + 30.0, 34.0, 8.0, 4.0, raw(p.accent), a);
        }
        Setting::Skin(i) => {
            let (w0, h0) = (64.0, 18.0);
            match i {
                theme::SKIN_FLOAT => c.rrect(mx - w0 / 2.0, y + 5.0, w0, h0, h0 / 2.0, BLACK, a),
                theme::SKIN_TAB => c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 3.0, 0.0), BLACK, a),
                _ => {
                    c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 8.0, 4.0), BLACK, a);
                    if i == theme::SKIN_GLOW {
                        let rim = draw::hanging_path(mx - w0 / 2.0 + 0.5, y, w0 - 1.0, y + h0 - 0.5, 8.0, 4.0);
                        c.stroke_vgrad(rim, 1.3, y + 1.0, GREEN, 0.0, y + h0, GREEN, 0.95);
                    }
                }
            }
            let ey = if i == theme::SKIN_FLOAT { y + 5.0 + h0 / 2.0 } else { y + h0 / 2.0 };
            mini_eyes(c, mx, ey, eye, a);
        }
        Setting::Size(i) => {
            let k = i as f32 / 115.0;
            let (w0, h0) = (48.0 * k, 15.0 * k);
            mini_notch(c, mx, y, w0, h0, BLACK, a);
            mini_eyes(c, mx - w0 * 0.22, y + h0 / 2.0, eye, a);
            c.text("9:41", mx + w0 * 0.2, y + h0 / 2.0, 7.0 * k, 0.5, 0.5, WHITE, a);
        }
        Setting::MusicOnly => {
            // two players: the music app shows, the browser tab is crossed out
            mini_notch(c, mx, y, 84.0, 20.0, BLACK, a);
            c.rrect(mx - 34.0, y + 5.0, 10.0, 10.0, 2.5, cx.accent, a);
            c.text(tr("Music app", "App nhạc"), mx - 20.0, y + 10.0, 8.5, 0.0, 0.5, WHITE, a);
            c.rrect(mx - 40.0, y + 30.0, 80.0, 18.0, 6.0, WHITE, a * 0.2);
            c.text(tr("Browser video", "Video trình duyệt"), mx, y + 39.0, 8.5, 0.5, 0.5, WHITE, a * 0.6);
            c.polyline(&[(mx - 36.0, y + 46.0), (mx + 36.0, y + 32.0)], 1.4, [255, 90, 90], a);
        }
        Setting::MusicFx(i) | Setting::FxColor(i) => {
            let (fxi, col) = match s {
                Setting::MusicFx(_) => (i, if cx.music.color == 1 { crate::theme::map(crate::theme::BASE_ACCENT) } else { cx.accent }),
                _ => (if cx.music.fx == 0 { 1 } else { cx.music.fx }, if i == 1 { crate::theme::map(crate::theme::BASE_ACCENT) } else { cx.accent }),
            };
            let (w0, h0) = (96.0, 34.0);
            let body = draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 12.0, 3.0);
            c.fill(body.clone(), BLACK, a);
            c.rrect(mx - w0 / 2.0 + 12.0, y + 9.0, 14.0, 14.0, 3.0, cx.accent, a * 0.9);
            c.rrect(mx - 12.0, y + 11.0, 36.0, 3.0, 1.5, WHITE, a * 0.7);
            c.rrect(mx - 12.0, y + 18.0, 24.0, 2.5, 1.2, WHITE, a * 0.4);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 1000.0);
            let f = crate::fx::Frame { body: body.as_ref(), rect: (mx - w0 / 2.0, y, w0, h0), r: 12.0, edge: y + h0, dir: 1.0, color: col, t, level: 0.6, beat: 0.8, a };
            crate::fx::draw(c, fxi, &f);
        }
        Setting::Backdrop(i) => {
            let (w0, h0) = (100.0, 44.0);
            let body = draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 14.0, 3.0);
            c.fill(body.clone(), BLACK, a);
            let m = cx.info.media.as_ref();
            let key = m.map(|m| format!("{}|{}", m.title, m.artist)).unwrap_or_default();
            if let Some(pm) = crate::backdrop::get(i, m.and_then(|m| m.cover.as_deref().map(|v| v.as_slice())), &key, cx.accent, &cx.music.file) {
                c.fill_pixmap(body, &pm, (mx - w0 / 2.0, y, w0, h0), a);
            } else if i == crate::backdrop::OWN {
                // no picture yet: just say so
                c.text(tr("Pick a picture", "Chọn ảnh…"), mx, y + h0 / 2.0, 9.5, 0.5, 0.5, WHITE, a * 0.7);
                return;
            }
            c.rrect(mx - w0 / 2.0 + 14.0, y + 13.0, 16.0, 16.0, 3.0, cx.accent, a);
            c.rrect(mx - 10.0, y + 16.0, 40.0, 3.0, 1.5, WHITE, a * 0.85);
            c.rrect(mx - 10.0, y + 23.0, 26.0, 2.5, 1.2, WHITE, a * 0.55);
        }
        Setting::Minimal => {
            mini_notch(c, mx, y, 28.0, 13.0, BLACK, a);
            mini_eyes(c, mx, y + 6.5, eye, a);
        }
        Setting::Liquid(lv) => {
            let (w0, h0) = (84.0, 16.0);
            let acc = cx.accent;
            let deep = mix_rgb(BLACK, acc, 0.3);
            c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 8.0, 3.0), BLACK, a);
            let mut pts = vec![(mx - w0 / 2.0 + 8.0, y + h0 - 2.0)];
            for j in 0..=40 {
                let u = j as f32 / 40.0;
                let px = mx - w0 / 2.0 + 8.0 + u * (w0 - 16.0);
                let ends = (u.min(1.0 - u) * 8.0).min(1.0);
                // more waves at higher levels, none when off
                let (k, d) = match lv {
                    0 => (0.0, 0.0),
                    1 => (14.0, 1.2),
                    3 => (52.0, 2.6),
                    _ => (31.0, 1.8),
                };
                let bump = if lv == 0 { 0.0 } else { (d + d * 0.9 * (u * k).sin() + 7.0 * (-((u - 0.6) / 0.07).powi(2)).exp()) * ends };
                pts.push((px, y + h0 + bump.max(0.0)));
            }
            pts.push((mx + w0 / 2.0 - 8.0, y + h0 - 2.0));
            c.poly(&pts, deep, a);
            c.polyline(&pts[1..pts.len() - 1], 1.1, acc, a * 0.9);
            c.rrect(mx - w0 / 2.0 + 8.0, y + 5.0, 10.0, 7.0, 2.0, acc, a * 0.8);
            c.rrect(mx - 14.0, y + 7.5, 30.0, 2.5, 1.2, WHITE, a * 0.7);
        }
        Setting::EyeStyle(i) | Setting::EyeColor(i) => {
            let (style, color) = match s {
                Setting::EyeStyle(_) => (i, crate::eyes::color()),
                _ => (crate::eyes::style(), i),
            };
            c.fill(draw::hanging_path(mx - 34.0, y, 68.0, y + 30.0, 12.0, 3.0), BLACK, a);
            if style + 1 >= crate::eyes::STYLES {
                c.text("9:41", mx, y + 15.0, 11.0, 0.5, 0.5, WHITE, a);
            } else {
                let e = crate::eyes::Eyes { look: (0.0, 0.0), blink: 0.0, mood: crate::eyes::Mood::Normal, charging: false, t: 0.0 };
                crate::eyes::draw_as(c, e, mx, y + 15.0, a, style, color);
            }
        }
        Setting::EyeMood(i) => {
            c.fill(draw::hanging_path(mx - 34.0, y, 68.0, y + 30.0, 12.0, 3.0), BLACK, a);
            // the eyes glance toward a cursor, further the livelier they are
            let look = [0.35, 0.7, 1.0][i.min(2)];
            let e = crate::eyes::Eyes { look: (look, 0.4), blink: 0.0, mood: crate::eyes::Mood::Normal, charging: false, t: 0.0 };
            crate::eyes::draw(c, e, mx, y + 15.0, a);
            mini_cursor(c, mx + 30.0, y + 36.0, a);
        }
        Setting::RecRegion(region) => {
            if region {
                c.rrect(mx - 26.0, y + 14.0, 52.0, 32.0, 2.0, WHITE, a * 0.12);
                let (l, t, r, b) = (mx - 26.0, y + 14.0, mx + 26.0, y + 46.0);
                c.polyline(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.4, RED, a);
            } else {
                let (l, t, r, b) = (x + 3.0, y + 3.0, x + w - 3.0, y + h - 3.0);
                c.polyline(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.6, RED, a);
            }
            c.circle(x + 10.0, y + 10.0, 3.0, RED, a);
        }
        Setting::RecFps(i) => {
            let f = crate::record::FPS[i.min(crate::record::FPS.len() - 1)];
            c.text(&format!("{f}"), mx, y + h / 2.0 - 4.0, 22.0, 0.5, 0.5, WHITE, a);
            c.text("fps", mx, y + h / 2.0 + 16.0, 10.0, 0.5, 0.5, WHITE, a * 0.6);
        }
        Setting::RecSys => ic(c, IC_VOL, "V", mx, y + h / 2.0, 22.0, WHITE, a),
        Setting::RecMic => ic(c, '\u{E720}', "M", mx, y + h / 2.0, 22.0, WHITE, a),
        Setting::Hotkey(slot) => {
            let keys = crate::keys::name(cx.hotkeys[slot.min(cx.hotkeys.len() - 1)]);
            let kw = c.text_width(&keys, 11.0) + 16.0;
            c.rrect(mx - kw / 2.0, y + h / 2.0 - 11.0, kw, 22.0, 6.0, WHITE, a * 0.9);
            c.text(&keys, mx, y + h / 2.0, 11.0, 0.5, 0.5, BLACK, a);
        }
        Setting::GestureSet(g, _) => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
            // which button: the mouse, with that button lit
            let (bx, by) = (mx, y + 36.0);
            c.rrect(bx - 8.0, by - 11.0, 16.0, 22.0, 8.0, WHITE, a * 0.85);
            let lit = match g {
                0 => (bx - 7.0, 6.0),
                1 => (bx - 1.5, 3.0),
                _ => (bx + 1.0, 6.0),
            };
            c.rrect(lit.0, by - 10.0, lit.1, 8.0, 2.0, crate::theme::BASE_ACCENT, a);
            c.rrect(bx - 0.4, by - 11.0, 0.8, 9.0, 0.4, BLACK, a * 0.4);
        }
        _ => {}
    }
}

/// Settings, "General" page: language, how the island opens, where it sits; then the switches.
fn general_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let vi = i18n::is_vi();
    let (_, autostart, capture) = cx.settings;
    let right = x + w - IN;
    let mut menu = None;

    card(c, x, ry, w, &[ROW_H; 5], a);
    let langs = [("English", Setting::Lang(false)), ("Tiếng Việt", Setting::Lang(true))];
    menu = pick_row(c, cx, 0, tr("Language", "Ngôn ngữ"), (x, ry, w), &langs, Setting::Lang(vi), "", a, hits).or(menu);
    ry += ROW_H;
    // how the island opens and tabs switch: a click, or resting the cursor on it
    let modes = [(tr("Click", "Bấm"), Setting::HoverMode(false)), (tr("Hover", "Rê chuột"), Setting::HoverMode(true))];
    menu = pick_row(c, cx, 1, tr("Open by", "Mở bằng"), (x, ry, w), &modes, Setting::HoverMode(cx.hover_mode), "", a, hits).or(menu);
    ry += ROW_H;
    let dock = [(tr("Top edge", "Mép trên"), Setting::Dock(false)), ("Taskbar", Setting::Dock(true))];
    menu = pick_row(c, cx, 2, tr("Position", "Vị trí"), (x, ry, w), &dock, Setting::Dock(cx.taskbar), "", a, hits).or(menu);
    ry += ROW_H;
    let sides = [(tr("Left", "Trái"), Setting::Align(0)), (tr("Middle", "Giữa"), Setting::Align(1)), (tr("Right", "Phải"), Setting::Align(2))];
    let side = cx.place.0.map_or(Setting::Align(9), Setting::Align);
    menu = pick_row(c, cx, 3, tr("Placed at", "Đặt ở"), (x, ry, w), &sides, side, tr("Where you dragged it", "Chỗ đã kéo tới"), a, hits).or(menu);
    ry += ROW_H;
    // notifications: shown, only the app (privacy), or off; plus a way back for apps turned off
    let unmute = format!("{} ({})", tr("Turn muted apps back on", "Bật lại app đã tắt"), cx.notif.1);
    let mut modes = vec![
        (tr("Shown", "Hiện"), Setting::NotifMode(0)),
        (tr("Hide text", "Ẩn nội dung"), Setting::NotifMode(1)),
        (tr("Off", "Tắt"), Setting::NotifMode(2)),
    ];
    if cx.notif.1 > 0 {
        modes.push((unmute.as_str(), Setting::NotifUnmute));
    }
    menu = pick_row(c, cx, 4, tr("Notifications", "Thông báo"), (x, ry, w), &modes, Setting::NotifMode(cx.notif.0), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H; 5], a);
    for (text, on, set) in [
        (tr("Start with Windows", "Mở cùng Windows"), autostart, Setting::Autostart),
        (tr("Visible in captures", "Hiện trong ảnh chụp"), capture, Setting::Capture),
        (tr("Lock position", "Khoá vị trí"), cx.place.1, Setting::DragLock),
        (tr("Reopen after a crash", "Tự mở lại khi lỗi"), crate::guard::enabled(), Setting::AutoRestart),
    ] {
        // the whole row flips the switch
        row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(set)), a);
        hits.add(x, ry, w, ROW_H, Hit::Set(set));
        row_label(c, text, x, ry, a);
        switch(c, cx, right, ry + ROW_H / 2.0, on, set, a, hits);
        ry += ROW_H;
    }

    // the version (or the update), and the settings to / from a file on the right
    let mid_v = ry + ROW_H / 2.0;
    let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    c.text(&ver, x + IN, mid_v, 12.0, 0.0, 0.5, WHITE, a * 0.5);
    if let Some(v) = &cx.update {
        let t = format!("{} v{v}", tr("Update to", "Cập nhật lên"));
        let bx = x + IN + c.text_width(&ver, 12.0) + 8.0;
        let bw = c.text_width(&t, 11.0) + 20.0;
        let hov = cx.hv(Hit::Update);
        c.rrect(bx, mid_v - 10.0, bw, 20.0, 10.0, GREEN, a * mix(0.85, 1.0, hov));
        c.text(&t, bx + bw / 2.0, mid_v, 11.0, 0.5, 0.5, BLACK, a);
        hits.add(bx, mid_v - 12.0, bw, 24.0, Hit::Update);
    }
    let mut bx = right;
    for (label, set) in [(tr("Import", "Nhập"), Setting::SettingsImport), (tr("Export", "Xuất"), Setting::SettingsExport)] {
        let bw = c.text_width(label, 11.0) + 20.0;
        bx -= bw;
        let hit = Hit::Set(set);
        c.rrect(bx, mid_v - 10.0, bw, 20.0, 10.0, WHITE, a * mix(0.10, 0.20, cx.hv(hit)));
        c.text(label, bx + bw / 2.0, mid_v, 11.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(bx, mid_v - 12.0, bw, 24.0, hit);
        bx -= 6.0;
    }
    menu
}

/// Settings, "Screen" page: recording (area, frame rate, the two sound sources with their
/// volumes), then where videos go and copying text off the screen.
fn rec_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let p = cx.rec.1;
    let right = x + w - IN;
    let mut menu = None;

    card(c, x, ry, w, &[ROW_H; 2], a);
    let areas = [(tr("Whole screen", "Cả màn hình"), Setting::RecRegion(false)), (tr("Pick a region", "Chọn vùng"), Setting::RecRegion(true))];
    menu = pick_row(c, cx, 20, tr("Area", "Vùng quay"), (x, ry, w), &areas, Setting::RecRegion(p.region), "", a, hits).or(menu);
    ry += ROW_H;
    let names: Vec<String> = crate::record::FPS.iter().map(|f| format!("{f} fps")).collect();
    let rates: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (n.as_str(), Setting::RecFps(i))).collect();
    menu = pick_row(c, cx, 21, tr("Frame rate", "Khung hình"), (x, ry, w), &rates, Setting::RecFps(p.fps), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    // each sound source on one row: its name, its volume, its switch
    card(c, x, ry, w, &[ROW_H; 2], a);
    for (name, on, set, vol, mic) in [
        (tr("Computer sound", "Tiếng máy"), p.sys, Setting::RecSys, p.sys_vol, false),
        (tr("Microphone", "Mic"), p.mic, Setting::RecMic, p.mic_vol, true),
    ] {
        row_label(c, name, x, ry, a);
        let al = if on { 1.0 } else { 0.4 };
        let mid = ry + ROW_H / 2.0;
        let (sx, sw) = (x + 104.0, w - 104.0 - IN - 36.0 - 52.0);
        slider(c, cx, sx, mid, sw, vol, Hit::RecVol(mic), a * al, hits);
        c.text(&pct(vol), right - 36.0 - 10.0, mid, 11.5, 1.0, 0.5, WHITE, a * 0.6 * al);
        switch(c, cx, right, mid, on, set, a, hits);
        ry += ROW_H;
    }
    ry += GAP;

    // the timer on the Controls tab: how long a round is, and the break after it
    card(c, x, ry, w, &[ROW_H; 2], a);
    let focus: Vec<String> = FOCUS_MIN.iter().map(|m| format!("{m} {}", tr("min", "phút"))).collect();
    let items: Vec<(&str, Setting)> = focus.iter().enumerate().map(|(i, n)| (n.as_str(), Setting::TimerFocus(i))).collect();
    menu = pick_row(c, cx, 22, tr("Timer", "Hẹn giờ"), (x, ry, w), &items, Setting::TimerFocus(cx.timer_len.0), "", a, hits).or(menu);
    ry += ROW_H;
    let rest: Vec<String> = BREAK_MIN.iter().map(|&m| if m == 0 { tr("No break", "Không nghỉ").to_string() } else { format!("{m} {}", tr("min", "phút")) }).collect();
    let items: Vec<(&str, Setting)> = rest.iter().enumerate().map(|(i, n)| (n.as_str(), Setting::TimerBreak(i))).collect();
    menu = pick_row(c, cx, 23, tr("Break after", "Nghỉ sau đó"), (x, ry, w), &items, Setting::TimerBreak(cx.timer_len.1), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Saved to Videos\\mig", "Lưu vào Videos\\mig"), x, ry, a);
    let t = tr("Open folder", "Mở thư mục");
    let bw = c.text_width(t, 11.0) + 22.0;
    button_small(c, cx, t, right - bw, ry + ROW_H / 2.0 - 10.0, bw, Hit::RecFolder, a, hits);
    ry += ROW_H;
    // copy text (OCR), on this PC: the bundled Tesseract keeps Vietnamese accents, Windows' own OCR does not
    row_label(c, tr("Copy text", "Copy chữ"), x, ry, a);
    let keys = crate::keys::name(cx.hotkeys[crate::keys::HK_TEXT]);
    c.text(&keys, right, ry + ROW_H / 2.0, 12.0, 1.0, 0.5, WHITE, a * 0.6);
    ry += ROW_H;
    let note = if cx.ocr_vi {
        tr("Reads the text on screen, on this PC", "Đọc chữ trên màn hình, ngay trên máy")
    } else {
        tr("Windows' OCR has no Vietnamese: accents are dropped", "OCR của Windows chưa có tiếng Việt: chữ sẽ mất dấu")
    };
    caption(c, note, x, ry + 4.0, a);
    menu
}

/// Controls-tab buttons by keys::CONTROLS id: icon (fallback letter) for the customize row.
const CTRL_ICONS: [(char, &str); crate::keys::CONTROLS] = [
    (IC_VOL, "V"),
    (IC_SUN, "B"),
    (IC_MIC, "M"),
    (IC_MOON, "D"),
    (IC_CAMERA, "S"),
    (IC_RECORD, "R"),
    (IC_TASKBAR, "T"),
    (IC_TIMER, "P"),
    (IC_OCR, "A"),
];

fn ctrl_name(id: u8) -> &'static str {
    match id {
        0 => tr("Volume", "Âm lượng"),
        1 => tr("Brightness", "Độ sáng"),
        2 => tr("Mute mic", "Tắt mic"),
        3 => tr("Dark mode", "Chế độ tối"),
        4 => tr("Screenshot", "Chụp màn hình"),
        5 => tr("Record screen", "Quay màn hình"),
        6 => tr("Top edge / taskbar", "Mép trên / taskbar"),
        7 => tr("Timer", "Hẹn giờ"),
        _ => tr("Copy text", "Copy chữ"),
    }
}

/// A row of icon chips in a card: tap one to hide / show it, drag it to move it.
fn chip_row(c: &mut Canvas, cx: &Ctx, (x, ry, w): (f32, f32, f32), icons: &[(char, &str, u16, Hit)], held: Option<Hit>, a: f32, hits: &mut Hits) {
    let n = icons.len() as f32;
    let step = ((w - 2.0 * IN + 4.0) / n).min(42.0);
    let cw = step - 4.0;
    let mid = ry + 20.0;
    let x0 = x + w - IN - step * n + 2.0;
    for (i, (code, fb, off, hit)) in icons.iter().enumerate() {
        let dx = x0 + step * i as f32 + cw / 2.0;
        let off = *off != 0;
        let bg = if held == Some(*hit) { 0.3 } else if cx.hover == Some(*hit) { 0.18 } else if off { 0.03 } else { 0.1 };
        c.rrect(dx - cw / 2.0, mid - 14.0, cw, 28.0, 9.0, WHITE, a * bg);
        ic(c, *code, fb, dx, mid, 14.0, WHITE, a * if off { 0.3 } else { 0.9 });
        if off {
            // struck through: hidden
            c.poly(&[(dx - 10.0, mid + 8.5), (dx + 8.5, mid - 10.0), (dx + 10.0, mid - 8.5), (dx - 8.5, mid + 10.0)], WHITE, a * 0.5);
        }
        hits.add(dx - cw / 2.0 - 2.0, mid - 16.0, cw + 4.0, 32.0, *hit);
    }
}

/// Settings, "Buttons" page: the two hotkeys, what clicks on the closed island do, and which
/// buttons the Controls tab shows.
fn buttons_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::keys;
    let right = x + w - IN;
    let mut menu = None;

    // ---- hotkeys: click a row, then press the keys
    let head = if cx.hk_edit.is_some() {
        tr("Ctrl / Alt / Win + a key, or an F-key · Esc: cancel · Delete: off", "Ctrl / Alt / Win + một phím, hoặc phím F · Esc: huỷ · Delete: tắt")
    } else {
        tr("Hotkeys, from anywhere · click to change", "Phím tắt, dùng ở bất cứ đâu · bấm để đổi")
    };
    caption(c, head, x, ry, a);
    ry += 18.0;
    card(c, x, ry, w, &[ROW_H; 2], a);
    for (slot, name) in [(keys::HK_ASK, tr("Quick ask", "Hỏi nhanh")), (keys::HK_TEXT, tr("Copy text", "Copy chữ"))] {
        let set = Setting::Hotkey(slot);
        let editing = cx.hk_edit == Some(slot);
        row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(set)), a);
        row_label(c, name, x, ry, a);
        let mid = ry + ROW_H / 2.0;
        if editing {
            let t = tr("Press the keys…", "Nhấn tổ hợp phím…");
            let bw = c.text_width(t, 11.5) + 22.0;
            c.rrect(right - bw + 6.0, mid - 10.0, bw, 20.0, 10.0, crate::theme::BASE_ACCENT, a * 0.9);
            c.text(t, right + 6.0 - bw / 2.0, mid, 11.5, 0.5, 0.5, BLACK, a);
        } else if cx.hk_fail == Some(slot) {
            c.text(tr("Taken by another app", "App khác đang dùng"), right, mid, 12.0, 1.0, 0.5, RED, a * 0.9);
        } else {
            c.text(&keys::name(cx.hotkeys[slot]), right, mid, 12.0, 1.0, 0.5, WHITE, a * 0.6);
        }
        hits.add(x, ry, w, ROW_H, Hit::Set(set));
        ry += ROW_H;
    }
    ry += GAP;

    // ---- clicks on the closed island; one click always opens the panel (keys::ACTIONS)
    caption(c, tr("Clicks on the island (closed)", "Bấm vào island (khi thu gọn)"), x, ry, a);
    ry += 18.0;
    card(c, x, ry, w, &[ROW_H; keys::GESTURES], a);
    let names: Vec<&str> = keys::ACTIONS.iter().map(|act| act.name()).collect();
    for g in 0..keys::GESTURES {
        let items: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::GestureSet(g, i))).collect();
        let now = keys::ACTIONS.iter().position(|act| *act == keys::action(g)).unwrap_or(0);
        if let Some(mut m) = pick_row(c, cx, 30 + g as u8, keys::gesture_name(g), (x, ry, w), &items, Setting::GestureSet(g, now), "", a, hits) {
            // the only click that opens the panel keeps doing so
            let others_open = (0..keys::GESTURES).any(|o| o != g && keys::action(o) == keys::Action::Open);
            for (i, it) in m.items.iter_mut().enumerate() {
                it.2 = others_open || keys::ACTIONS[i] == keys::Action::Open;
            }
            menu = Some(m);
        }
        ry += ROW_H;
    }
    ry += GAP;

    // ---- Controls tab buttons
    let (order, hidden, dragging) = cx.ctrls;
    let head = match cx.hover {
        Some(Hit::CtrlChip(id)) => ctrl_name(id),
        _ => tr("Controls tab · tap to hide, drag to move", "Tab Điều khiển · bấm để ẩn, kéo để đổi chỗ"),
    };
    caption(c, head, x, ry, a);
    let t = tr("Reset", "Mặc định");
    let tw = c.text_width(t, 11.0);
    let hov = cx.hv(Hit::Set(Setting::ControlsReset));
    c.text(t, right, ry + 6.0, 11.0, 1.0, 0.5, crate::theme::BASE_ACCENT, a * mix(0.75, 1.0, hov));
    hits.add(right - tw - 6.0, ry - 4.0, tw + 12.0, 20.0, Hit::Set(Setting::ControlsReset));
    ry += 18.0;
    card(c, x, ry, w, &[40.0], a);
    let chips: Vec<(char, &str, u16, Hit)> = order
        .iter()
        .map(|id| {
            let (code, fb) = CTRL_ICONS[*id as usize];
            (code, fb, hidden & (1 << id), Hit::CtrlChip(*id))
        })
        .collect();
    chip_row(c, cx, (x, ry, w), &chips, dragging.map(Hit::CtrlChip), a, hits);
    menu
}

/// A small rounded text button.
fn button_small(c: &mut Canvas, cx: &Ctx, label: &str, x: f32, y: f32, w: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    c.rrect(x, y, w, 20.0, 10.0, WHITE, a * mix(0.1, 0.2, hov));
    c.text(label, x + w / 2.0, y + 10.0, 11.0, 0.5, 0.5, WHITE, a * 0.85);
    hits.add(x, y - 4.0, w, 28.0, hit);
}

/// Settings, "Look" page: theme, shape, size; the eyes; the tab bar.
fn look_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::theme;
    let right = x + w - IN;
    let mut menu = None;
    // swatches show the real colors, so dodge the base colors the canvas would remap
    let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) {
        [col[0], col[1], col[2] ^ 1]
    } else {
        col
    };
    // a ring around the chosen swatch, a faint one under the cursor
    let ring = |c: &mut Canvas, dx: f32, mid: f32, r: f32, on: bool, hov: f32| {
        if on {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.9);
            c.circle(dx, mid, r + 1.5, BLACK, a);
        } else if hov > 0.0 {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.25 * hov);
        }
    };

    // ---- colors: the theme, then the accent and the background tone on top of it
    let th = 34.0;
    let sw = ROW_H + 6.0;
    card(c, x, ry, w, &[th, sw, sw], a);
    c.text(tr("Theme", "Chủ đề"), x + IN, ry + th / 2.0 - 6.0, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    c.text(theme::theme_names()[theme::theme()], x + IN, ry + th / 2.0 + 8.0, 10.5, 0.0, 0.5, WHITE, a * 0.45);
    let mid = ry + th / 2.0;
    let n = theme::THEMES.len();
    for (i, p) in theme::THEMES.iter().enumerate() {
        let dx = right - 10.0 - (n - 1 - i) as f32 * 28.0;
        let set = Setting::Theme(i);
        ring(c, dx, mid, 9.0, theme::theme() == i, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 9.0, raw(p.bg), a);
        c.circle(dx, mid, 8.0, raw(p.card), a * 0.6);
        c.circle(dx, mid, 3.5, raw(p.accent), a);
        hits.add(dx - 14.0, mid - 14.0, 28.0, 28.0, Hit::Set(set));
    }
    ry += th;
    // the accent: the theme's own first (a ring with its color inside), then fixed colors
    row_label(c, tr("Accent", "Màu nhấn"), x, ry + 3.0, a);
    let mid = ry + sw / 2.0;
    let n = theme::ACCENTS.len();
    let own = theme::THEMES[theme::theme()].accent;
    for i in 0..n {
        let dx = right - 8.0 - (n - 1 - i) as f32 * 23.0;
        let set = Setting::Accent(i);
        ring(c, dx, mid, 7.0, theme::accent() == i, cx.hv(Hit::Set(set)));
        if i == 0 {
            c.circle(dx, mid, 7.0, WHITE, a * 0.25);
            c.circle(dx, mid, 5.5, BLACK, a);
            c.circle(dx, mid, 3.0, raw(own), a);
        } else {
            c.circle(dx, mid, 7.0, raw(theme::ACCENTS[i]), a);
        }
        hits.add(dx - 11.5, mid - 12.0, 23.0, 24.0, Hit::Set(set));
    }
    ry += sw;
    // the background tone (dark themes): the theme's own first, then fixed tones
    let light = theme::THEMES[theme::theme()].light;
    row_label(c, tr("Background", "Tông nền"), x, ry + 3.0, a * if light { 0.5 } else { 1.0 });
    let mid = ry + sw / 2.0;
    let n = theme::TONES.len();
    let own = theme::THEMES[theme::theme()];
    for i in 0..n {
        let dx = right - 8.0 - (n - 1 - i) as f32 * 23.0;
        let set = Setting::Tone(i);
        let (bg, cardc) = if i == 0 { (own.bg, own.card) } else { theme::TONES[i] };
        ring(c, dx, mid, 7.0, theme::tone() == i && !light, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 7.0, WHITE, a * 0.22);
        c.circle(dx, mid, 6.0, raw(bg), a * if light && i > 0 { 0.4 } else { 1.0 });
        c.circle(dx, mid, 3.0, raw(cardc), a * if light && i > 0 { 0.4 } else { 1.0 });
        if !light {
            hits.add(dx - 11.5, mid - 12.0, 23.0, 24.0, Hit::Set(set));
        }
    }
    ry += sw + GAP;

    // ---- shape and size
    card(c, x, ry, w, &[ROW_H, ROW_H], a);
    let names = theme::skin_names();
    let skins: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::Skin(i))).collect();
    menu = pick_row(c, cx, 10, tr("Shape", "Kiểu dáng"), (x, ry, w), &skins, Setting::Skin(theme::skin()), "", a, hits).or(menu);
    ry += ROW_H;
    // the size: − 115% +, in steps of SIZE_STEP
    row_label(c, tr("Size", "Kích thước"), x, ry, a);
    let pct = cx.ui.0;
    let mid = ry + ROW_H / 2.0;
    let (plus_x, minus_x) = (right - 11.0, right - 11.0 - 70.0);
    for (bx, up) in [(minus_x, false), (plus_x, true)] {
        let next = if up { (pct + SIZE_STEP).min(SIZE_MAX) } else { pct.saturating_sub(SIZE_STEP).max(SIZE_MIN) };
        let set = Setting::Size(next as usize);
        let can = next != pct;
        c.circle(bx, mid, 11.0, WHITE, a * if can { mix(0.10, 0.20, cx.hv(Hit::Set(set))) } else { 0.04 });
        c.text(if up { "+" } else { "\u{2212}" }, bx, mid - 0.5, 14.0, 0.5, 0.5, WHITE, a * if can { 0.9 } else { 0.3 });
        if can {
            hits.add(bx - 14.0, ry, 28.0, ROW_H, Hit::Set(set));
        }
    }
    c.text(&format!("{pct}%"), (minus_x + plus_x) / 2.0, mid, 12.5, 0.5, 0.5, WHITE, a * 0.9);
    ry += ROW_H + GAP;

    // ---- the tab bar: tap a button to hide / show it, drag it to move it
    let (order, hidden, dragging) = cx.tabs;
    card(c, x, ry, w, &[40.0], a);
    let label = match cx.hover {
        Some(Hit::TabChip(g)) => group_name(g),
        _ => tr("Tab bar", "Thanh tab"),
    };
    c.text(label, x + IN, ry + 20.0, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    let chips: Vec<(char, &str, u16, Hit)> = order
        .iter()
        .map(|g| {
            let (code, fb) = G_ICONS[*g as usize];
            (code, fb, (hidden & (1 << g)) as u16, Hit::TabChip(*g))
        })
        .collect();
    let cw = 40.0 * chips.len() as f32 + 2.0 * IN;
    chip_row(c, cx, (x + w - cw, ry, cw), &chips, dragging.map(Hit::TabChip), a, hits);
    // (no room left for a "tap to hide, drag to move" line: the label names the hovered tab)
    menu
}


/// Settings → Eyes: compact when idle, the style, color and personality of the eyes.
fn eyes_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::{eyes, theme};
    let right = x + w - IN;
    let mut menu = None;
    let ring = |c: &mut Canvas, dx: f32, mid: f32, r: f32, on: bool, hov: f32| {
        if on {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.9);
            c.circle(dx, mid, r + 1.5, BLACK, a);
        } else if hov > 0.0 {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.25 * hov);
        }
    };
    let eh = ROW_H + 6.0;
    card(c, x, ry, w, &[ROW_H, eh, ROW_H], a);
    let names = eyes::style_names();
    let styles: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::EyeStyle(i))).collect();
    menu = pick_row(c, cx, 12, tr("Style", "Kiểu mắt"), (x, ry, w), &styles, Setting::EyeStyle(eyes::style()), "", a, hits).or(menu);
    ry += ROW_H;
    c.text(tr("Color", "Màu mắt"), x + IN, ry + eh / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    let mid = ry + eh / 2.0;
    let n = eyes::COLORS.len();
    for (i, col) in eyes::COLORS.iter().enumerate() {
        let dx = right - 9.0 - (n - 1 - i) as f32 * 26.0;
        let set = Setting::EyeColor(i);
        ring(c, dx, mid, 7.5, eyes::color() == i, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 7.5, theme::eye_color(*col), a);
        hits.add(dx - 13.0, mid - 13.0, 26.0, 26.0, Hit::Set(set));
    }
    ry += eh;
    let moods = [
        (tr("Calm", "Điềm tĩnh"), Setting::EyeMood(0)),
        (tr("Normal", "Bình thường"), Setting::EyeMood(1)),
        (tr("Lively", "Lanh lợi"), Setting::EyeMood(2)),
    ];
    let s = eyes::speed(0);
    let now = if (1..3).all(|k| eyes::speed(k) == s) { Setting::EyeMood(s) } else { Setting::EyeMood(9) };
    menu = pick_row(c, cx, 13, tr("Personality", "Tính cách"), (x, ry, w), &moods, now, tr("Custom", "Tuỳ chỉnh"), a, hits).or(menu);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::Minimal)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::Minimal));
    row_label(c, tr("Only the eyes when idle", "Chỉ hiện mắt khi nghỉ"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, cx.ui.1, Setting::Minimal, a, hits);
    menu
}
/// Settings → Music: the wave, an effect and their color, which players count, the background.
fn music_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let mut menu = None;
    let m = &cx.music;

    // while a song plays: what rides beside the lyric, and which players count
    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Beside the lyric", "Hiện cạnh lời hát"), x, ry, a);
    let chips = [(tr("Time", "Giờ"), 1u8), (tr("Weather", "Thời tiết"), 2), (tr("Eyes", "Mắt"), 4)];
    let mut cx_r = right;
    for (name, bit) in chips.iter().rev() {
        let on = m.extras & bit != 0;
        let set = Setting::LyricExtra(*bit);
        let cw = c.text_width(name, 11.5) + 22.0;
        let (bx, by, bh) = (cx_r - cw, ry + ROW_H / 2.0 - 11.0, 22.0);
        let hov = cx.hv(Hit::Set(set));
        c.rrect(bx, by, cw, bh, bh / 2.0, WHITE, a * if on { 0.92 } else { mix(0.08, 0.16, hov) });
        c.text(name, bx + cw / 2.0, by + bh / 2.0, 11.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.7 });
        hits.add(bx, by - 4.0, cw, bh + 8.0, Hit::Set(set));
        cx_r = bx - 6.0;
    }
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::MusicOnly)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::MusicOnly));
    row_label(c, tr("Music apps only", "Chỉ app nghe nhạc"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, m.only, Setting::MusicOnly, a, hits);
    ry += ROW_H + GAP;

    // how the island moves with the song
    card(c, x, ry, w, &[ROW_H; 3], a);
    let waves = [
        (tr("Off", "Tắt"), Setting::Liquid(0)),
        (tr("A little", "Ít"), Setting::Liquid(1)),
        (tr("Normal", "Vừa"), Setting::Liquid(2)),
        (tr("A lot", "Nhiều"), Setting::Liquid(3)),
    ];
    menu = pick_row(c, cx, 14, tr("Music wave", "Sóng nhạc"), (x, ry, w), &waves, Setting::Liquid(cx.liquid), "", a, hits).or(menu);
    ry += ROW_H;
    let names = crate::fx::names();
    let effects: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::MusicFx(i))).collect();
    menu = pick_row(c, cx, 15, tr("Effect", "Hiệu ứng"), (x, ry, w), &effects, Setting::MusicFx(m.fx), "", a, hits).or(menu);
    ry += ROW_H;
    let colors = [(tr("Album art", "Ảnh bìa"), Setting::FxColor(0)), (tr("Theme", "Chủ đề"), Setting::FxColor(1))];
    menu = pick_row(c, cx, 16, tr("Color", "Màu"), (x, ry, w), &colors, Setting::FxColor(m.color), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    // the background, and the user's own picture
    card(c, x, ry, w, &[ROW_H; 2], a);
    let names = crate::backdrop::names();
    let bgs: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::Backdrop(i))).collect();
    menu = pick_row(c, cx, 17, tr("Background", "Nền"), (x, ry, w), &bgs, Setting::Backdrop(m.backdrop), "", a, hits).or(menu);
    ry += ROW_H;
    let file = std::path::Path::new(&m.file).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    let label = if file.is_empty() { tr("No picture yet", "Chưa chọn ảnh").to_string() } else { file };
    let t = tr("Choose…", "Chọn ảnh…");
    let bw = c.text_width(t, 11.0) + 26.0;
    let room = w - 2.0 * IN - bw - 10.0;
    let shown = c.fit(&label, 12.0, room);
    c.text(&shown, x + IN, ry + ROW_H / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
    button_small(c, cx, t, right - bw, ry + ROW_H / 2.0 - 10.0, bw, Hit::Set(Setting::BackdropPick), a, hits);
    menu
}

/// A row of choices ending at `right`, each `seg_w` wide; `chosen` is filled.
fn segments(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, seg_w: f32, items: &[(&str, Setting)], chosen: Setting, a: f32, hits: &mut Hits) {
    let h = 22.0;
    let total = seg_w * items.len() as f32;
    let x0 = right - total;
    c.rrect(x0, mid - h / 2.0, total, h, h / 2.0, WHITE, a * 0.08);
    for (i, (text, set)) in items.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let on = *set == chosen;
        if on {
            c.rrect(sx + 2.0, mid - h / 2.0 + 2.0, seg_w - 4.0, h - 4.0, (h - 4.0) / 2.0, WHITE, a * 0.92);
        } else if cx.hv(Hit::Set(*set)) > 0.0 {
            c.rrect(sx + 2.0, mid - h / 2.0 + 2.0, seg_w - 4.0, h - 4.0, (h - 4.0) / 2.0, WHITE, a * 0.14 * cx.hv(Hit::Set(*set)));
        }
        let t = c.fit(text, 11.0, seg_w - 8.0);
        c.text(&t, sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.75 });
        if !on {
            hits.add(sx, mid - h / 2.0 - 4.0, seg_w, h + 8.0, Hit::Set(*set));
        }
    }
}

/// An on / off switch ending at `right`.
fn switch(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, set: Setting, a: f32, hits: &mut Hits) {
    let (w, h) = (36.0, 21.0);
    let x0 = right - w;
    let hov = cx.hv(Hit::Set(set));
    if on {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, GREEN, a);
    } else {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, WHITE, a * mix(0.18, 0.28, hov));
    }
    let kx = if on { x0 + w - h / 2.0 } else { x0 + h / 2.0 };
    c.circle(kx, mid, h / 2.0 - 2.5, WHITE, a);
    hits.add(x0 - 6.0, mid - 13.0, w + 12.0, 26.0, Hit::Set(set));
}

// ---------------------------------------------------------------- reminders

fn todo_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let right = x + w;
    // the alarm and the break reminder share a card, like the settings rows
    c.rrect(x - 6.0, y - 4.0, w + 12.0, 70.0, 12.0, WHITE, a * 0.06);
    c.rect(x + 6.0, y + 31.0, w - 12.0, 1.0, WHITE, a * 0.07);
    // the alarm: icon, label, time with - / +, switch
    let mid = y + 14.0;
    let (on, at) = cx.alarm;
    let col = if on { crate::TIMER_FOCUS } else { WHITE };
    ic(c, crate::remind::IC_ALARM, "A", x + 9.0, mid, 15.0, col, a * if on { 1.0 } else { 0.5 });
    c.text(tr("Alarm", "Báo thức"), x + 26.0, mid - 7.0, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    // the alarm's name: click to rename it, Enter to keep
    let (name, typing) = &cx.alarm_name;
    let nx = x + 26.0;
    let room = right - 38.0 - 14.0 - 22.0 - 52.0 - 22.0 - nx - 8.0;
    let shown = if *typing { name.clone() } else { c.fit(name, 11.0, room) };
    let nw = c.text_width(&shown, 11.0);
    let hov = cx.hv(Hit::AlarmLabel);
    if *typing || hov > 0.0 {
        c.rrect(nx - 4.0, mid + 1.0, (nw + 8.0).max(40.0).min(room + 8.0), 15.0, 5.0, WHITE, a * if *typing { 0.14 } else { 0.08 * hov });
    }
    c.text(&shown, nx, mid + 8.0, 11.0, 0.0, 0.5, WHITE, a * if *typing { 0.95 } else { 0.5 });
    if *typing {
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if blink {
            c.rrect(nx + nw + 1.5, mid + 2.5, 1.4, 11.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(nx - 4.0, mid - 14.0, room + 8.0, 30.0, Hit::AlarmLabel);
    toggle(c, cx, right, mid, on, Hit::AlarmToggle, a, hits);
    let tx = right - 38.0 - 14.0 - 22.0 - 52.0 - 22.0;
    for (up, bx) in [(false, tx + 11.0), (true, tx + 22.0 + 52.0 + 11.0)] {
        let hov = cx.hv(Hit::AlarmStep(up));
        c.circle(bx, mid, 11.0, WHITE, a * mix(0.12, 0.24, hov));
        // minus / plus drawn as bars
        c.rrect(bx - 5.0, mid - 1.0, 10.0, 2.0, 1.0, WHITE, a);
        if up {
            c.rrect(bx - 1.0, mid - 5.0, 2.0, 10.0, 1.0, WHITE, a);
        }
        hits.add(bx - 13.0, mid - 13.0, 26.0, 26.0, Hit::AlarmStep(up));
    }
    c.text(&crate::remind::hhmm(at), tx + 22.0 + 26.0, mid, 17.0, 0.5, 0.5, if on { WHITE } else { [150, 150, 150] }, a);

    // the break reminder
    let mid = y + 48.0;
    ic(c, crate::remind::IC_EYE, "E", x + 9.0, mid, 15.0, WHITE, a * 0.8);
    c.text(tr("Break reminder", "Nhắc nghỉ mắt"), x + 26.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    let seg_w = 38.0;
    let n = crate::remind::BREAKS.len() as f32;
    let x0 = right - seg_w * n;
    c.rrect(x0, mid - 11.0, seg_w * n, 22.0, 11.0, WHITE, a * 0.08);
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let chosen = cx.break_every == *m;
        let t = if *m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m}'") };
        if chosen {
            c.rrect(sx + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.92);
        } else if cx.hv(Hit::Break(*m)) > 0.0 {
            c.rrect(sx + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.14 * cx.hv(Hit::Break(*m)));
        }
        c.text(&t, sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, if chosen { BLACK } else { WHITE }, a * if chosen { 1.0 } else { 0.75 });
        hits.add(sx, mid - 13.0, seg_w, 26.0, Hit::Break(*m));
    }

    // the to-do box
    let (text, focus) = cx.todo;
    let (fh, fy) = (32.0, y + 76.0);
    let hov = cx.hv(Hit::TodoField);
    c.rrect(x, fy, w, fh, fh / 2.0, WHITE, a * if focus { 0.16 } else { mix(0.08, 0.12, hov) });
    let tx = x + 16.0;
    if text.is_empty() && !focus {
        c.text(tr("Add a to-do, then Enter", "Thêm việc cần làm rồi Enter"), tx, fy + fh / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        let room = w - 32.0;
        let mut shown: &str = text;
        while c.text_width(shown, 13.0) > room {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, tx, fy + fh / 2.0, 13.0, 0.0, 0.5, WHITE, a);
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            let cxp = tx + c.text_width(shown, 13.0) + 2.0;
            c.rrect(cxp, fy + 9.0, 1.6, fh - 18.0, 0.8, WHITE, a * 0.9);
        }
    }
    hits.add(x, fy, w, fh, Hit::TodoField);

    // the list: undone first, as many as fit
    let row = 25.0;
    let top = fy + fh + 6.0;
    let fit_n = ((y + h - top) / row).floor().max(0.0) as usize;
    let mut order: Vec<usize> = (0..cx.todos.len()).collect();
    order.sort_by_key(|&i| cx.todos[i].done);
    let more = order.len().saturating_sub(fit_n);
    let shown_n = if more > 0 { fit_n.saturating_sub(1) } else { order.len() };
    for (k, &i) in order.iter().take(shown_n).enumerate() {
        let t = &cx.todos[i];
        let ry = top + k as f32 * row;
        let mid = ry + row / 2.0;
        let hov = matches!(cx.hover, Some(Hit::TodoToggle(j)) | Some(Hit::TodoDel(j)) if j == i);
        if hov || cx.hv(Hit::TodoToggle(i)) > 0.0 {
            c.rrect(x - 4.0, ry + 1.0, w + 8.0, row - 2.0, 8.0, WHITE, a * 0.06 * cx.hv(Hit::TodoToggle(i)).max(cx.hv(Hit::TodoDel(i))));
        }
        // the tick circle
        if t.done {
            c.circle(x + 9.0, mid, 7.5, GREEN, a);
            c.rrect(x + 5.0, mid - 1.0, 8.0, 2.0, 1.0, BLACK, a);
        } else {
            c.circle(x + 9.0, mid, 7.5, WHITE, a * 0.55);
            c.circle(x + 9.0, mid, 6.0, BLACK, a);
        }
        let label = c.fit(&t.text, 12.5, w - 52.0);
        let alpha = if t.done { 0.4 } else { 0.9 };
        c.text(&label, x + 24.0, mid, 12.5, 0.0, 0.5, WHITE, a * alpha);
        if t.done {
            let lw = c.text_width(&label, 12.5);
            c.rrect(x + 24.0, mid - 0.5, lw, 1.2, 0.6, WHITE, a * 0.45);
        }
        hits.add(x - 4.0, ry, w - 24.0, row, Hit::TodoToggle(i));
        if hov {
            c.circle(right - 10.0, mid, 9.0, [60, 60, 64], a);
            ic(c, IC_X, "x", right - 10.0, mid, 8.0, WHITE, a);
        }
        hits.add(right - 22.0, ry, 26.0, row, Hit::TodoDel(i));
    }
    if more > 0 {
        let ry = top + shown_n as f32 * row + row / 2.0;
        let t = format!("+{} {}", order.len() - shown_n, tr("more", "việc nữa"));
        c.text(&t, x + 24.0, ry, 11.5, 0.0, 0.5, WHITE, a * 0.45);
    } else if cx.todos.is_empty() {
        c.text(tr("Nothing to do. Nice!", "Chưa có việc gì. Tuyệt!"), x + w / 2.0, top + 30.0, 12.0, 0.5, 0.5, WHITE, a * 0.35);
    }
}

/// An on / off switch ending at `right` for any hit.
fn toggle(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, hit: Hit, a: f32, hits: &mut Hits) {
    let (w, h) = (36.0, 21.0);
    let x0 = right - w;
    let hov = cx.hv(hit);
    if on {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, GREEN, a);
    } else {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, WHITE, a * mix(0.18, 0.28, hov));
    }
    let kx = if on { x0 + w - h / 2.0 } else { x0 + h / 2.0 };
    c.circle(kx, mid, h / 2.0 - 2.5, WHITE, a);
    hits.add(x0 - 6.0, mid - 15.0, w + 12.0, 30.0, hit);
}

// ---------------------------------------------------------------- preview sheet

/// A clip or a shelf file in full, over the panel: the whole text (scrolls), the image (zooms),
/// the files inside an archive (each one opens), a color. A click beside the card closes it.
fn peek_sheet(c: &mut Canvas, cx: &Ctx, pv: &PeekView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::peek::Body;
    c.rrect(x, y, w, h, 48.0, BLACK, a * 0.72);
    hits.add(x, y, w, h, Hit::PeekClose);
    let (sx, sy, sw, sh) = (x + 12.0, y + 12.0, w - 24.0, h - 24.0);
    c.rrect(sx, sy, sw, sh, 22.0, [28, 28, 32], a);
    hits.add(sx, sy, sw, sh, Hit::ConvBlock); // the card itself: no-op
    let (mut lx, right) = (sx + 18.0, sx + sw - 18.0);
    // back to the archive / the copied files this was opened from
    if pv.back {
        let (bx, by) = (lx + 9.0, sy + 32.0);
        c.circle(bx, by, 13.0, WHITE, a * mix(0.08, 0.18, cx.hv(Hit::PeekBack)));
        ic(c, IC_BACK, "<", bx, by, 11.0, WHITE, a * 0.85);
        hits.add(bx - 15.0, by - 15.0, 30.0, 30.0, Hit::PeekBack);
        lx += 32.0;
    }
    // header: name, what it is, close
    let (title, sub) = match pv.peek {
        Some(p) => (p.title.as_str(), p.sub.as_str()),
        None => (tr("Opening…", "Đang mở…"), ""),
    };
    let t = c.fit(title, 14.0, right - 40.0 - lx);
    bold(c, &t, lx, sy + 24.0, 14.0, 0.0, 0.5, WHITE, a);
    let s = c.fit(sub, 11.0, right - 30.0 - lx);
    c.text(&s, lx, sy + 42.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    let (qx, qy) = (right - 4.0, sy + 26.0);
    c.circle(qx, qy, 13.0, WHITE, a * mix(0.08, 0.18, cx.hv(Hit::PeekX)));
    ic(c, IC_X, "x", qx, qy, 10.0, WHITE, a * 0.85);
    hits.add(qx - 15.0, qy - 15.0, 30.0, 30.0, Hit::PeekX);
    // the body, between the header and the button row
    let lx = sx + 18.0;
    let tools_h = if pv.tools.is_empty() || pv.peek.is_none() { 0.0 } else { 34.0 };
    let (bx, by, bw, bh) = (lx, sy + 58.0, sw - 36.0, sh - 58.0 - 46.0 - tools_h);
    c.rect(bx, by - 6.0, bw, 1.0, WHITE, a * 0.08);
    let mut max = 0.0;
    let mut hint = "";
    // the quick changes: chips under the body (the QR one stays lit while its code shows)
    if tools_h > 0.0 {
        let mut tx = bx;
        let ty = by + bh + 8.0;
        for &t in pv.tools {
            let name = tool_name(t);
            let tw = c.text_width(name, 11.5) + 22.0;
            let on = t == TOOL_QR && pv.qr.is_some();
            c.rrect(tx, ty, tw, 24.0, 12.0, WHITE, a * if on { 0.9 } else { mix(0.09, 0.2, cx.hv(Hit::PeekTool(t))) });
            c.text(name, tx + tw / 2.0, ty + 12.0, 11.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * 0.9);
            hits.add(tx, ty, tw, 24.0, Hit::PeekTool(t));
            tx += tw + 6.0;
        }
    }
    let body = if pv.qr.is_some() { None } else { pv.peek.map(|p| &p.body) };
    if let Some((mods, n)) = pv.qr {
        // black on white with a quiet border, as big as fits
        let n = *n as f32;
        let side = bh.min(bw) - 4.0;
        let m = ((side / (n + 4.0)).floor()).max(1.0);
        let full = m * (n + 4.0);
        let (qx, qy) = (bx + (bw - full) / 2.0, by + (bh - full) / 2.0);
        c.rrect(qx, qy, full, full, 10.0, WHITE, a);
        let nn = n as usize;
        for row in 0..nn {
            // a run of dark modules is one rectangle
            let mut col = 0;
            while col < nn {
                if mods[row * nn + col] {
                    let start = col;
                    while col < nn && mods[row * nn + col] {
                        col += 1;
                    }
                    c.rect(qx + (2.0 + start as f32) * m, qy + (2.0 + row as f32) * m, (col - start) as f32 * m, m, BLACK, a);
                } else {
                    col += 1;
                }
            }
        }
        hint = tr("Scan with the phone's camera", "Quét bằng camera điện thoại");
    }
    match body {
        None if pv.qr.is_some() => {}
        None => {
            c.text(tr("Opening…", "Đang mở…"), bx + bw / 2.0, by + bh / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.5);
        }
        Some(Body::Note(line)) => {
            ic(c, IC_FILE, "", bx + bw / 2.0, by + bh / 2.0 - 24.0, 28.0, WHITE, a * 0.45);
            for (i, l) in wrap(c, line, 12.5, bw - 20.0, 3).iter().enumerate() {
                c.text(l, bx + bw / 2.0, by + bh / 2.0 + 16.0 + i as f32 * 17.0, 12.5, 0.5, 0.5, WHITE, a * 0.7);
            }
        }
        Some(Body::Image(pm)) => {
            // fitted (at most 2x), then zoomed around `pan` (the image point at the middle)
            let (iw, ih) = (pm.width() as f32, pm.height() as f32);
            let k0 = (bw / iw).min(bh / ih).min(2.0);
            let (dw0, dh0) = (iw * k0, ih * k0);
            pv.geom.set([bx, by, bw, bh, dw0, dh0]);
            let (dw, dh) = (dw0 * pv.zoom, dh0 * pv.zoom);
            let (dx, dy) = (bx + bw / 2.0 - pv.pan.0 * dw, by + bh / 2.0 - pv.pan.1 * dh);
            // only what falls inside the body shows
            let (vx0, vy0) = (dx.max(bx), dy.max(by));
            let (vx1, vy1) = ((dx + dw).min(bx + bw), (dy + dh).min(by + bh));
            if vx1 > vx0 && vy1 > vy0 {
                let r = if pv.zoom > 1.01 { 0.0 } else { 8.0 };
                c.rrect(vx0, vy0, vx1 - vx0, vy1 - vy0, r, [60, 60, 66], a);
                c.fill_pixmap(draw::rrect_path(vx0, vy0, vx1 - vx0, vy1 - vy0, r), pm, (dx, dy, dw, dh), a);
            }
            hits.add(bx, by, bw, bh, Hit::PeekImage);
            hint = if pv.zoom > 1.01 { "zoom" } else { tr("Scroll to zoom in", "Cuộn chuột để phóng to") };
        }
        Some(Body::Color(col, names)) => {
            let side = (bh - 20.0).min(110.0);
            c.rrect(bx + 2.0, by + 6.0, side, side, 18.0, WHITE, a * 0.12);
            c.rrect(bx + 3.0, by + 7.0, side - 2.0, side - 2.0, 17.0, *col, a);
            for (i, n) in names.iter().enumerate() {
                let ty = by + 22.0 + i as f32 * 30.0;
                let (k, v) = n.split_once("   ").unwrap_or(("", n));
                c.text(k, bx + side + 26.0, ty, 11.0, 0.0, 0.5, WHITE, a * 0.45);
                c.text(v, bx + side + 66.0, ty, 13.5, 0.0, 0.5, WHITE, a * 0.92);
            }
        }
        Some(Body::Text { text, more, code, wrapped }) => {
            const PX: f32 = 12.5;
            const LH: f32 = 17.0;
            {
                let mut wr = wrapped.borrow_mut();
                if wr.0 != bw {
                    let mut lines = wrap_all(c, text, PX, bw - 8.0, *code);
                    if *more {
                        lines.push(String::new());
                        lines.push(tr("… there's more: open the file to read it all", "… còn nữa, mở file để đọc hết").to_string());
                    }
                    *wr = (bw, lines);
                }
            }
            let wr = wrapped.borrow();
            let lines = &wr.1;
            let rows = (bh / LH).floor().max(1.0) as usize;
            max = ((lines.len() as f32 - rows as f32) * LH).max(0.0);
            let first = (pv.scroll.min(max) / LH).round() as usize;
            for (i, l) in lines.iter().skip(first).take(rows).enumerate() {
                let ly = by + LH / 2.0 + i as f32 * LH;
                if *code {
                    // color the whole source line, draw this piece of it (a wrapped comment stays gray)
                    let idx = first + i;
                    let mut head = idx;
                    while head > 0 && lines[head].starts_with('\u{1}') {
                        head -= 1;
                    }
                    let mut joined = String::new();
                    let mut start = 0;
                    for (k, piece) in lines[head..=idx].iter().enumerate() {
                        if k > 0 {
                            joined.push(' ');
                        }
                        if head + k == idx {
                            start = joined.len();
                        }
                        joined.push_str(piece.trim_start_matches('\u{1}'));
                    }
                    let mut tx = bx;
                    let mut off = 0;
                    for (seg, col, al) in code_tokens(&joined) {
                        let (s0, s1) = (off, off + seg.len());
                        off = s1;
                        if s1 <= start {
                            continue;
                        }
                        let piece = &joined[s0.max(start)..s1];
                        c.text(piece, tx, ly, PX, 0.0, 0.5, col, a * al);
                        tx += c.text_width(piece, PX);
                    }
                } else {
                    c.text(l, bx, ly, PX, 0.0, 0.5, WHITE, a * 0.9);
                }
            }
            scrollbar(c, (bx + bw + 6.0, by, bh), first, rows, lines.len(), a);
        }
        Some(Body::Files { list, more, archive }) => {
            const LH: f32 = 22.0;
            let total = list.len() + (*more > 0) as usize;
            let rows = (bh / LH).floor().max(1.0) as usize;
            max = ((total as f32 - rows as f32) * LH).max(0.0);
            let first = (pv.scroll.min(max) / LH).round() as usize;
            for i in 0..rows.min(total.saturating_sub(first)) {
                let k = first + i;
                let top = by + i as f32 * LH;
                let mid = top + LH / 2.0;
                let Some(e) = list.get(k) else {
                    let t = format!("… {} {}", more, tr("more", "mục nữa"));
                    c.text(&t, bx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.45);
                    continue;
                };
                // a file (inside the archive, or on disk) opens in the sheet
                let opens = !e.dir || e.path.is_some();
                if opens {
                    if cx.hover == Some(Hit::PeekEntry(k)) {
                        c.rrect(bx - 6.0, top + 1.0, bw + 12.0, LH - 2.0, 7.0, WHITE, a * 0.08);
                    }
                    hits.add(bx - 6.0, top, bw + 12.0, LH, Hit::PeekEntry(k));
                }
                // nested entries step in, like a tree (copied files: just their names)
                let (depth, leaf) = match archive {
                    Some(_) => (e.name.matches(['/', '\\']).count().min(5) as f32, e.name.rsplit(['/', '\\']).next().unwrap_or(&e.name)),
                    None => (0.0, e.name.rsplit(['/', '\\']).next().unwrap_or(&e.name)),
                };
                let ix = bx + 8.0 + depth * 12.0;
                let (code, col) = if e.dir { (IC_FOLDER, [255, 196, 70]) } else { (IC_FILE, ext_color(leaf)) };
                ic(c, code, "", ix, mid, 12.0, col, a * 0.9);
                let size = if e.dir { String::new() } else { size_text(e.size) };
                let sw_ = c.text_width(&size, 11.0);
                let name = c.fit(leaf, 12.0, bx + bw - sw_ - 12.0 - (ix + 12.0));
                c.text(&name, ix + 12.0, mid, 12.0, 0.0, 0.5, WHITE, a * if e.dir { 0.95 } else { 0.85 });
                c.text(&size, bx + bw, mid, 11.0, 1.0, 0.5, WHITE, a * 0.45);
            }
            scrollbar(c, (bx + bw + 6.0, by, bh), first, rows, total, a);
            if max <= 0.0 && list.iter().any(|e| !e.dir) {
                hint = tr("Click a file to look at it", "Bấm vào một file để xem");
            }
        }
    }
    pv.max.set(max);
    // the button row: a hint, and Copy / Open (and Open link / Mail / Call)
    let fy = sy + sh - 34.0;
    if max > 0.0 {
        hint = tr("Scroll for more · click a file to look at it", "Cuộn chuột để xem tiếp");
        if !matches!(pv.peek.map(|p| &p.body), Some(Body::Files { .. })) {
            hint = tr("Scroll for more", "Cuộn chuột để xem tiếp");
        }
    }
    if hint == "zoom" {
        let z = format!("{:.0}%", pv.zoom * 100.0);
        c.text(&format!("{z} · {}", tr("drag to move", "kéo để di chuyển")), lx, fy + 12.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    } else if !hint.is_empty() {
        c.text(hint, lx, fy + 12.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    }
    let mut bxr = right;
    if !pv.action.is_empty() && pv.peek.is_some() {
        let bw2 = c.text_width(pv.action, 12.0) + 34.0;
        bxr -= bw2;
        button(c, cx, pv.action, bxr, fy, bw2, 26.0, Hit::PeekAct, true, a, hits);
    }
    if let Some((label, _)) = pv.peek.and_then(|p| p.link.as_ref()) {
        let bw2 = c.text_width(label, 12.0) + 34.0;
        bxr -= bw2 + 8.0;
        button(c, cx, label, bxr, fy, bw2, 26.0, Hit::PeekLink, false, a, hits);
    }
}

/// One line of code in colored pieces: comments, strings, numbers, keywords, the rest.
fn code_tokens(l: &str) -> Vec<(&str, Rgb, f32)> {
    let l: &str = l;
    const KW: &[&str] = &[
        "fn", "let", "mut", "pub", "use", "mod", "impl", "struct", "enum", "match", "if", "else", "for", "while", "loop", "return", "in",
        "const", "static", "def", "class", "import", "from", "as", "function", "var", "export", "async", "await", "try", "catch", "new",
        "public", "private", "void", "int", "true", "false", "null", "None", "True", "False", "self", "this", "and", "or", "not", "elif",
        "with", "yield", "break", "continue", "type", "interface", "package", "func", "val", "fun", "override", "where", "trait",
    ];
    const KEY: Rgb = [198, 140, 255];
    const STR: Rgb = [152, 215, 121];
    const NUM: Rgb = [240, 170, 100];
    const DIM: Rgb = [150, 155, 165];
    let mut out = Vec::new();
    let b = l.as_bytes();
    let mut i = 0;
    let mut plain = 0;
    fn flush<'a>(out: &mut Vec<(&'a str, Rgb, f32)>, l: &'a str, from: usize, to: usize) {
        if to > from {
            out.push((&l[from..to], WHITE, 0.9));
        }
    }
    while i < b.len() {
        let ch = b[i];
        let rest = &l[i..];
        // a comment runs to the end of the line
        if rest.starts_with("//") || rest.starts_with('#') && (i == 0 || b[i - 1] == b' ') && !rest.starts_with("#[") || rest.starts_with("--") && i == l.len() - l.trim_start().len() {
            flush(&mut out, l, plain, i);
            out.push((rest, DIM, 0.8));
            return out;
        }
        if ch == b'"' || ch == b'\'' || ch == b'`' {
            // a quoted string (a lone ' in Rust lifetimes ends at the line end; fine)
            let mut j = i + 1;
            while j < b.len() && b[j] != ch {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let j = (j + 1).min(b.len());
            if ch == b'\'' && j - i > 4 && !l[i..j].ends_with('\'') {
                i += 1;
                continue;
            }
            flush(&mut out, l, plain, i);
            out.push((&l[i..j], STR, 0.95));
            i = j;
            plain = i;
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == b'_' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'.' && ch.is_ascii_digit()) {
                j += 1;
            }
            let word = &l[i..j];
            let col = if ch.is_ascii_digit() { Some(NUM) } else if KW.contains(&word) { Some(KEY) } else { None };
            if let Some(col) = col {
                flush(&mut out, l, plain, i);
                out.push((word, col, 1.0));
                plain = j;
            }
            i = j;
            continue;
        }
        // other characters: step over a whole UTF-8 character
        i += l[i..].chars().next().map_or(1, char::len_utf8);
    }
    flush(&mut out, l, plain, b.len());
    out
}

/// Quick changes of a clip in the preview sheet.
pub const TOOL_PLAIN: u8 = 0;
pub const TOOL_UPPER: u8 = 1;
pub const TOOL_LOWER: u8 = 2;
pub const TOOL_NO_ACCENTS: u8 = 3;
pub const TOOL_JOIN: u8 = 4;
pub const TOOL_QR: u8 = 5;
pub const TOOL_OCR: u8 = 6;

fn tool_name(t: u8) -> &'static str {
    match t {
        TOOL_PLAIN => tr("Plain text", "Chữ trơn"),
        TOOL_UPPER => tr("UPPER", "VIẾT HOA"),
        TOOL_LOWER => tr("lower", "viết thường"),
        TOOL_NO_ACCENTS => tr("No accents", "Bỏ dấu"),
        TOOL_JOIN => tr("Join lines", "Gộp dòng"),
        TOOL_QR => "QR",
        _ => tr("Copy its text", "Lấy chữ"),
    }
}

/// A thin bar on the right when there is more than fits.
fn scrollbar(c: &mut Canvas, (x, y, h): (f32, f32, f32), first: usize, rows: usize, total: usize, a: f32) {
    if total <= rows {
        return;
    }
    let k = rows as f32 / total as f32;
    let th = (h * k).max(18.0);
    let ty = y + (h - th) * (first as f32 / (total - rows) as f32).min(1.0);
    c.rrect(x - 1.5, y, 3.0, h, 1.5, WHITE, a * 0.06);
    c.rrect(x - 1.5, ty, 3.0, th, 1.5, WHITE, a * 0.35);
}

/// All of `text` in lines at most `w` wide: paragraphs kept, broken at spaces, words longer
/// than a line broken anywhere. Measured a character at a time (cached), so a long text is cheap.
/// `mark`: lines that go on from the one before start with U+0001 (code colors them as one).
fn wrap_all(c: &Canvas, text: &str, px: f32, w: f32, mark: bool) -> Vec<String> {
    let mut widths: std::collections::HashMap<char, f32> = std::collections::HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let p0 = out.len();
        let para = para.trim_end_matches('\r').replace('\t', "    ");
        let mut line = String::new();
        let mut lw = 0.0;
        let mut space: Option<(usize, f32)> = None;
        for ch in para.chars() {
            let cw = *widths.entry(ch).or_insert_with(|| {
                let mut b = [0u8; 4];
                c.text_width(ch.encode_utf8(&mut b), px)
            });
            if lw + cw > w && !line.is_empty() {
                match space.take() {
                    Some((i, wi)) if i < line.len() => {
                        let rest = line.split_off(i);
                        out.push(line.trim_end().to_string());
                        line = rest;
                        lw -= wi;
                    }
                    _ => {
                        out.push(std::mem::take(&mut line));
                        lw = 0.0;
                    }
                }
            }
            line.push(ch);
            lw += cw;
            if ch == ' ' {
                space = Some((line.len(), lw));
            }
        }
        out.push(line);
        if mark {
            for l in &mut out[p0 + 1..] {
                l.insert(0, '\u{1}');
            }
        }
    }
    out
}

// ---------------------------------------------------------------- image converter

/// What the converter sheet shows.
#[derive(Clone, Debug)]
pub struct ConvView {
    /// the file's name, or "3 images", or "Clipboard image"
    pub label: String,
    pub opts: crate::convert::Opts,
    /// a clipboard image has no folder: it is saved in Downloads\mig
    pub to_downloads: bool,
}

/// The converter over the whole panel: format, size, quality, then Convert / Cancel.
fn conv_sheet(c: &mut Canvas, cx: &Ctx, cv: &ConvView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::convert::{FORMATS, quality_names, size_names};
    // everything under it is dimmed and does not react
    c.rrect(x, y, w, h, 48.0, BLACK, a * 0.72); // the open island's corner radius
    hits.add(x, y, w, h, Hit::ConvBlock);
    let (cw, ch) = (w - 28.0, 262.0);
    let (cx0, cy0) = (x + 14.0, y + (h - ch) / 2.0);
    c.rrect(cx0, cy0, cw, ch, 22.0, [28, 28, 32], a);
    let (lx, right) = (cx0 + 18.0, cx0 + cw - 18.0);
    ic(c, IC_IMAGE, "", lx + 9.0, cy0 + 28.0, 16.0, WHITE, a);
    c.text(tr("Convert image", "Đổi định dạng ảnh"), lx + 26.0, cy0 + 22.0, 15.0, 0.0, 0.5, WHITE, a);
    let label = c.fit(&cv.label, 11.0, cw - 62.0);
    c.text(&label, lx + 26.0, cy0 + 40.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    let o = cv.opts;
    let row = |c: &mut Canvas, mid: f32, name: &str, dim: f32| c.text(name, lx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.8 * dim);
    // format
    let mid = cy0 + 76.0;
    row(c, mid, tr("Format", "Định dạng"), 1.0);
    let f: Vec<(&str, Setting)> = FORMATS.iter().enumerate().map(|(i, n)| (*n, Setting::ConvFormat(i))).collect();
    segments(c, cx, right, mid, 56.0, &f, Setting::ConvFormat(o.format), a, hits);
    // size
    let mid = cy0 + 112.0;
    row(c, mid, tr("Size", "Kích thước"), 1.0);
    let names = size_names();
    let s: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvSize(i))).collect();
    segments(c, cx, right, mid, 52.0, &s, Setting::ConvSize(o.size), a, hits);
    // quality: PNG has none (it keeps every pixel)
    let mid = cy0 + 148.0;
    let png = o.format == 0;
    row(c, mid, tr("Quality", "Chất lượng"), if png { 0.45 } else { 1.0 });
    if png {
        c.text(tr("PNG keeps every pixel", "PNG giữ nguyên từng điểm ảnh"), right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
    } else {
        let names = quality_names();
        let q: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvQuality(i))).collect();
        segments(c, cx, right, mid, 52.0, &q, Setting::ConvQuality(o.quality), a, hits);
    }
    let note = if cv.to_downloads {
        tr("Saved in Downloads\\mig, and put on the shelf", "Lưu vào Downloads\\mig và lên kệ")
    } else {
        tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên")
    };
    let note = c.fit(note, 11.0, cw - 36.0);
    c.text(&note, lx, cy0 + 180.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    let bw = (cw - 36.0 - 10.0) / 2.0;
    let by = cy0 + ch - 54.0;
    button(c, cx, tr("Cancel", "Huỷ"), lx, by, bw, 36.0, Hit::ConvCancel, false, a, hits);
    let go = format!("{} {}", tr("Convert to", "Đổi sang"), FORMATS[o.format.min(FORMATS.len() - 1)]);
    button(c, cx, &go, lx + bw + 10.0, by, bw, 36.0, Hit::ConvGo, true, a, hits);
}

/// Every setting, for the search in Ask: (English, Vietnamese, settings page, more words to match).
pub const SETTINGS_INDEX: &[(&str, &str, u8, &str)] = &[
    ("Language", "Ngôn ngữ", 0, "english tieng viet language"),
    ("Open by click or hover", "Mở bằng bấm hay rê chuột", 0, "hover click re chuot"),
    ("Position: top edge or taskbar", "Vị trí: mép trên hay thanh tác vụ", 0, "taskbar dock thanh tac vu"),
    ("Placed left / middle / right", "Đặt ở trái / giữa / phải", 0, "align canh"),
    ("Notifications", "Thông báo", 0, "notification an noi dung tat app"),
    ("Start with Windows", "Mở cùng Windows", 0, "autostart khoi dong"),
    ("Visible in captures", "Hiện trong ảnh chụp", 0, "screenshot chup man hinh capture"),
    ("Lock position", "Khoá vị trí", 0, "lock keo drag"),
    ("Reopen after a crash", "Tự mở lại khi lỗi", 0, "crash restart loi"),
    ("Update", "Cập nhật", 0, "version phien ban update"),
    ("Theme colors", "Chủ đề màu", 1, "theme mau sac color"),
    ("Accent color", "Màu nhấn", 1, "accent mau"),
    ("Background tone", "Tông nền", 1, "tone nen toi dark"),
    ("Shape", "Kiểu dáng", 1, "skin notch pill dao noi"),
    ("Size", "Kích thước", 1, "size scale to nho zoom phong"),
    ("Tab bar", "Thanh tab", 1, "tabs an hien"),
    ("Eye style", "Kiểu mắt", 2, "eyes mat"),
    ("Eye color", "Màu mắt", 2, "eyes mat mau"),
    ("Personality", "Tính cách", 2, "mood toc do speed"),
    ("Only the eyes when idle", "Chỉ hiện mắt khi nghỉ", 2, "compact minimal gon nghi"),
    ("Beside the lyric", "Hiện cạnh lời hát", 3, "lyrics loi bai hat gio thoi tiet"),
    ("Music apps only", "Chỉ app nghe nhạc", 3, "music browser video nhac"),
    ("Music wave", "Sóng nhạc", 3, "wave song"),
    ("Music effect", "Hiệu ứng nhạc", 3, "effect hieu ung aurora eq"),
    ("Island background", "Nền island", 3, "backdrop nen anh hinh"),
    ("Hotkeys", "Phím tắt", 4, "hotkey phim tat keyboard"),
    ("Click actions", "Bấm vào island làm gì", 4, "click chuot giua phai gesture"),
    ("Controls buttons", "Nút ở tab Điều khiển", 4, "controls nut"),
    ("Recording area", "Vùng quay", 5, "record quay video man hinh"),
    ("Frame rate", "Khung hình", 5, "fps record"),
    ("Recording sound", "Tiếng khi quay", 5, "mic microphone am thanh"),
    ("Copy text from screen", "Copy chữ trên màn hình", 5, "ocr doc chu"),
    ("Timer", "Hẹn giờ", 5, "pomodoro bam gio dem nguoc tap trung nghi timer"),
];

/// Settings whose name (or words about them) hold every word of `q`, accents ignored: indexes
/// into SETTINGS_INDEX, at most `n`.
pub fn find_settings(q: &str, n: usize) -> Vec<usize> {
    let words: Vec<String> = fold(q).split_whitespace().map(String::from).collect();
    if words.is_empty() || q.trim().chars().count() < 2 {
        return Vec::new();
    }
    SETTINGS_INDEX
        .iter()
        .enumerate()
        .filter(|(_, (en, vi, _, more))| {
            let hay = fold(&format!("{en} {vi} {more}"));
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .map(|(i, _)| i)
        .take(n)
        .collect()
}

/// The settings pages' names, as on the bar at the top of Settings.
pub fn settings_page_name(p: u8) -> &'static str {
    match p {
        1 => tr("Look", "Giao diện"),
        2 => tr("Eyes", "Mắt"),
        3 => tr("Music", "Nhạc"),
        4 => tr("Buttons", "Nút"),
        5 => tr("Record", "Quay"),
        _ => tr("General", "Chung"),
    }
}

#[cfg(test)]
mod settings_search_tests {
    #[test]
    fn finds_without_accents() {
        let hit = |q: &str| super::find_settings(q, 4).iter().map(|i| super::SETTINGS_INDEX[*i].1).collect::<Vec<_>>();
        assert!(hit("kich thuoc").contains(&"Kích thước"));
        assert!(hit("Thông báo").contains(&"Thông báo"));
        assert!(hit("x").is_empty());
    }
}

/// The timer's choices: minutes of a focus round, and of the break after it (0: no break).
pub const FOCUS_MIN: [u32; 10] = [1, 5, 10, 15, 20, 25, 30, 45, 60, 90];
pub const BREAK_MIN: [u32; 5] = [0, 5, 10, 15, 20];

/// What the Widget tab shows.
pub struct WidgetView {
    pub stats: Option<crate::widgets::Stats>,
    /// the countdown: name, date, days left
    pub count: (String, String, i64),
    /// the world clock: city, and its time (hour, minute, days ahead)
    pub cities: [(usize, Option<(u16, u16, i32)>); crate::widgets::CLOCKS],
    pub note: String,
    /// connected Bluetooth devices with a battery: (name, percent)
    pub devices: Vec<(String, u8)>,
    pub pins: [u8; crate::widgets::ITEMS],
    /// being typed: the note (0), the countdown's name (1) or date (2), and the text so far
    pub edit: Option<(u8, String)>,
    /// which page: 0 the computer and time, 1 the small tools
    pub page: u8,
    /// page 2: glasses of water today, the stopwatch (time, running), the fixed drives (letter,
    /// free, total), Windows' uptime, the day's and the year's progress, the local address
    pub water: u8,
    pub watch: (std::time::Duration, bool),
    pub drives: Vec<(char, u64, u64)>,
    pub uptime: std::time::Duration,
    pub progress: (f32, f32),
    pub ip: Option<String>,
}

// ---------------------------------------------------------------- widgets

/// The small chip in a widget's corner: how it shows on the closed island. A click moves it on
/// (off → icon → number).
fn pin_chip(c: &mut Canvas, cx: &Ctx, item: usize, mode: u8, right: f32, mid: f32, a: f32, hits: &mut Hits) {
    use crate::widgets::{COLORS, ICON, NUMBER};
    let hit = Hit::WPin(item);
    let hov = cx.hv(hit);
    let col = COLORS[item];
    let (w, h) = (if mode == NUMBER { 30.0 } else { 20.0 }, 18.0);
    let x0 = right - w;
    let on = mode != crate::widgets::OFF;
    c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, if on { col } else { WHITE }, a * if on { 0.22 + 0.1 * hov } else { 0.06 + 0.1 * hov });
    match mode {
        ICON => {
            c.circle(x0 + w / 2.0, mid, 3.5, col, a);
        }
        NUMBER => c.text("123", x0 + w / 2.0, mid, 9.5, 0.5, 0.5, col, a),
        _ => {
            if !c.icon('\u{E718}', x0 + w / 2.0, mid, 10.0, WHITE, a * (0.4 + 0.4 * hov)) {
                c.circle(x0 + w / 2.0, mid, 2.5, WHITE, a * 0.4);
            }
        }
    }
    hits.add(x0 - 4.0, mid - h / 2.0 - 4.0, w + 8.0, h + 8.0, hit);
}

/// A field that can be typed into: the text (with a caret while typing), lit under the cursor.
fn edit_text(c: &mut Canvas, cx: &Ctx, which: u8, text: &str, placeholder: &str, (x, mid, w): (f32, f32, f32), px: f32, a_text: f32, a: f32, hits: &mut Hits) {
    let typing = cx.widgets.as_ref().and_then(|v| v.edit.as_ref()).filter(|e| e.0 == which).map(|e| e.1.as_str());
    let hit = Hit::WEdit(which);
    let hov = cx.hv(hit);
    let shown = typing.unwrap_or(text);
    let empty = shown.is_empty();
    let s = if empty && typing.is_none() { c.fit(placeholder, px, w) } else { c.fit(shown, px, w - 4.0) };
    if typing.is_some() || hov > 0.0 {
        c.rrect(x - 5.0, mid - px * 0.8, w + 8.0, px * 1.6, 6.0, WHITE, a * if typing.is_some() { 0.12 } else { 0.06 * hov });
    }
    c.text(&s, x, mid, px, 0.0, 0.5, WHITE, a * if empty && typing.is_none() { 0.4 } else { a_text });
    if typing.is_some() {
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if blink {
            let tw = if empty { 0.0 } else { c.text_width(&s, px) };
            c.rrect(x + tw + 1.5, mid - px * 0.55, 1.4, px * 1.1, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(x - 5.0, mid - px, w + 8.0, px * 2.0, hit);
}

fn widget_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let Some(v) = cx.widgets.as_ref() else { return };
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32| c.rrect(px, py, pw, ph, 14.0, WHITE, a * 0.06);

    // ---- the header: the page's name (or what a pin chip does), < 1/2 > to turn pages
    let mid = y + 9.0;
    let title = if matches!(cx.hover, Some(Hit::WPin(_))) {
        tr("Pin: off → icon → number on the closed island", "Ghim: tắt → biểu tượng → số trên island thu gọn")
    } else if v.page == 0 {
        tr("Computer & time", "Máy tính & thời gian")
    } else {
        tr("Handy tools", "Tiện ích")
    };
    c.text(title, x + 2.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.55);
    let pages = WIDGET_PAGES as f32;
    let right = x + w;
    for (next, bx) in [(false, right - 66.0), (true, right - 11.0)] {
        let hit = Hit::WPage(next);
        let can = if next { (v.page as usize) + 1 < WIDGET_PAGES } else { v.page > 0 };
        c.circle(bx, mid, 11.0, WHITE, a * if can { 0.08 + 0.12 * cx.hv(hit) } else { 0.03 });
        ic(c, if next { '\u{E76C}' } else { '\u{E76B}' }, if next { ">" } else { "<" }, bx, mid, 9.5, WHITE, a * if can { 0.9 } else { 0.25 });
        if can {
            hits.add(bx - 14.0, mid - 14.0, 28.0, 28.0, hit);
        }
    }
    // a dot per page between the arrows
    let dots_x = right - 38.5 - (pages - 1.0) * 4.5;
    for i in 0..WIDGET_PAGES {
        let on = i == v.page as usize;
        c.circle(dots_x + i as f32 * 9.0, mid, if on { 3.0 } else { 2.3 }, WHITE, a * if on { 0.9 } else { 0.3 });
    }
    let y = y + 26.0;
    if v.page == 1 {
        widget_tools(c, cx, v, (x, y, w), a, hits);
        return;
    }

    // ---- the computer: four tiles
    let th = 84.0;
    let tw = (w - 3.0 * gap) / 4.0;
    let s = v.stats.clone().unwrap_or_default();
    let tiles: [(usize, &str, String, String, Option<f32>); 4] = [
        (wd::CPU, "CPU", format!("{:.0}%", s.cpu * 100.0), String::new(), None),
        (wd::RAM, "RAM", format!("{:.0}%", s.ram * 100.0), format!("{:.1}/{:.0} GB", s.ram_used as f64 / 1e9, s.ram_total as f64 / 1e9), Some(s.ram)),
        (wd::GPU, "GPU", s.gpu.map_or("–".into(), |g| format!("{:.0}%", g * 100.0)), String::new(), s.gpu.or(Some(0.0))),
        (wd::NET, tr("Network", "Mạng"), format!("↓{}", wd::speed(s.down)), format!("↑{}", wd::speed(s.up)), None),
    ];
    for (k, (item, label, big, small, bar)) in tiles.iter().enumerate() {
        let tx = x + k as f32 * (tw + gap);
        let col = COLORS[*item];
        plate(c, tx, y, tw, th);
        c.text(label, tx + 10.0, y + 15.0, 11.0, 0.0, 0.5, col, a);
        pin_chip(c, cx, *item, v.pins[*item], tx + tw - 7.0, y + 15.0, a, hits);
        let big_px = if c.text_width(big, 19.0) > tw - 16.0 { 15.0 } else { 19.0 };
        c.text(big, tx + 10.0, y + 42.0, big_px, 0.0, 0.5, WHITE, a);
        let by = y + th - 18.0;
        if *item == wd::CPU {
            // the last readings as little columns, the newest on the right and brightest
            let n = 12usize;
            let hist = &s.cpu_hist;
            let cw = (tw - 20.0) / n as f32;
            for i in 0..n {
                let v = hist.len().checked_sub(n - i).and_then(|j| hist.get(j)).copied();
                let bx = tx + 10.0 + i as f32 * cw;
                let bh = v.map_or(2.5, |v| (2.5 + 18.0 * v).min(20.5));
                let k = 0.35 + 0.65 * i as f32 / (n - 1) as f32;
                c.rrect(bx + 0.8, by + 9.0 - bh, cw - 1.6, bh, (cw - 1.6) / 2.0, if v.is_some() { col } else { WHITE }, a * if v.is_some() { k } else { 0.1 });
            }
        } else if let Some(k) = bar {
            if !small.is_empty() {
                c.text(small, tx + 10.0, by - 6.0, 9.5, 0.0, 0.5, WHITE, a * 0.5);
            }
            // a segmented meter: the lit part brightens toward its end
            let n = 8usize;
            let sw = (tw - 20.0) / n as f32;
            let lit = (k.clamp(0.0, 1.0) * n as f32).round() as usize;
            for i in 0..n {
                let on = i < lit;
                let al = if on { 0.45 + 0.55 * (i + 1) as f32 / lit.max(1) as f32 } else { 0.12 };
                c.rrect(tx + 10.0 + i as f32 * sw + 0.8, by + 3.0, sw - 1.6, 6.0, 3.0, if on { col } else { WHITE }, a * al);
            }
        } else {
            c.text(small, tx + 10.0, by + 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
        }
    }

    // ---- the countdown and the world clock, side by side
    let ry = y + th + gap;
    let rh = 100.0;
    let hw = (w - gap) / 2.0;
    plate(c, x, ry, hw, rh);
    let col = COLORS[wd::COUNT];
    ic(c, wd::IC_CAL, "#", x + 17.0, ry + 15.0, 12.0, col, a);
    c.text(tr("Countdown", "Đếm ngược"), x + 30.0, ry + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::COUNT, v.pins[wd::COUNT], x + hw - 7.0, ry + 15.0, a, hits);
    let (name, date, left) = &v.count;
    edit_text(c, cx, 1, name, tr("Name it", "Đặt tên"), (x + 12.0, ry + 40.0, hw - 24.0), 13.0, 0.95, a, hits);
    let big = wd::days_text(*left, false);
    let big_px = if c.text_width(&big, 22.0) > hw - 24.0 { 16.0 } else { 22.0 };
    c.text(&big, x + 12.0, ry + 62.0, big_px, 0.0, 0.5, if *left >= 0 { WHITE } else { [170, 170, 170] }, a);
    edit_text(c, cx, 2, date, "dd/mm/yyyy", (x + 12.0, ry + 85.0, hw - 24.0), 11.0, 0.55, a, hits);

    let cx0 = x + hw + gap;
    plate(c, cx0, ry, hw, rh);
    let col = COLORS[wd::CLOCK];
    ic(c, wd::IC_GLOBE, "@", cx0 + 17.0, ry + 15.0, 12.0, col, a);
    c.text(tr("World clock", "Giờ thế giới"), cx0 + 30.0, ry + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::CLOCK, v.pins[wd::CLOCK], cx0 + hw - 7.0, ry + 15.0, a, hits);
    let mut menu = None;
    let names: Vec<&str> = (0..wd::CITIES.len()).map(wd::city_name).collect();
    for (i, (city, t)) in v.cities.iter().enumerate() {
        let my = ry + 38.0 + i as f32 * 22.0;
        let id = 40 + i as u8;
        let hit = Hit::Set(Setting::Menu(id));
        let open = cx.menu == Some(id);
        let hov = if open { 1.0 } else { cx.hv(hit) };
        if hov > 0.0 {
            c.rrect(cx0 + 6.0, my - 11.0, hw - 12.0, 22.0, 7.0, WHITE, a * 0.07 * hov);
        }
        let label = c.fit(wd::city_name(*city), 11.5, hw - 80.0);
        c.text(&label, cx0 + 12.0, my, 11.5, 0.0, 0.5, WHITE, a * 0.75);
        if let Some((h, m, d)) = t {
            c.text(&format!("{h:02}:{m:02}"), cx0 + hw - 12.0, my, 13.5, 1.0, 0.5, WHITE, a);
            if *d != 0 {
                let tag = if *d > 0 { "+1" } else { "-1" };
                let tw = c.text_width(&format!("{h:02}:{m:02}"), 13.5);
                c.text(tag, cx0 + hw - 14.0 - tw - 3.0, my - 4.0, 8.5, 1.0, 0.5, col, a * 0.9);
            }
        }
        hits.add(cx0 + 6.0, my - 11.0, hw - 12.0, 22.0, hit);
        if open {
            let items: Vec<(String, Setting, bool)> = names.iter().enumerate().map(|(k, n)| (n.to_string(), Setting::WCity(i, k), true)).collect();
            menu = Some(Menu { right: cx0 + hw - 6.0, top: my + 13.0, row_top: my - 13.0, items, chosen: Setting::WCity(i, *city) });
        }
    }

    // ---- the note, and the Bluetooth devices' batteries beside it
    let ny = ry + rh + gap;
    let nh = 58.0;
    let nw = ((w - gap) * 0.56).round();
    plate(c, x, ny, nw, nh);
    let col = COLORS[wd::NOTE];
    ic(c, wd::IC_NOTE, "N", x + 17.0, ny + 15.0, 12.0, col, a);
    c.text(tr("Note", "Ghi chú"), x + 30.0, ny + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::NOTE, v.pins[wd::NOTE], x + nw - 7.0, ny + 15.0, a, hits);
    edit_text(c, cx, 0, &v.note, tr("Click to write a note", "Bấm để ghi điều cần nhớ"), (x + 12.0, ny + 39.0, nw - 24.0), 13.0, 0.9, a, hits);

    let (dx, dw) = (x + nw + gap, w - nw - gap);
    plate(c, dx, ny, dw, nh);
    let col = COLORS[wd::BT];
    ic(c, wd::IC_BT, "B", dx + 17.0, ny + 15.0, 12.0, col, a);
    c.text(tr("Devices", "Thiết bị"), dx + 30.0, ny + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::BT, v.pins[wd::BT], dx + dw - 7.0, ny + 15.0, a, hits);
    if v.devices.is_empty() {
        let t = c.fit(tr("No Bluetooth battery", "Chưa có pin Bluetooth"), 11.0, dw - 24.0);
        c.text(&t, dx + 12.0, ny + 39.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    }
    for (i, (name, level)) in v.devices.iter().take(2).enumerate() {
        let my = ny + 33.0 + i as f32 * 17.0;
        ic(c, wd::device_icon(name), "B", dx + 19.0, my, 12.0, WHITE, a * 0.9);
        let pct = format!("{level}%");
        let pw = c.text_width(&pct, 12.0);
        let n = c.fit(name, 11.0, dw - 44.0 - pw - 8.0);
        c.text(&n, dx + 32.0, my, 11.0, 0.0, 0.5, WHITE, a * 0.7);
        c.text(&pct, dx + dw - 12.0, my, 12.0, 1.0, 0.5, if *level <= 20 { RED } else { WHITE }, a);
    }

    if let Some(m) = menu {
        draw_menu(c, cx, &m, (y - 40.0, y + 340.0), a, hits);
    }
}

/// How many pages the Widget tab has.
pub const WIDGET_PAGES: usize = 2;

/// A widget card's head: icon and name in its color (pin chip drawn by the caller).
fn widget_head(c: &mut Canvas, icon: char, name: &str, col: Rgb, (x, y): (f32, f32), a: f32) {
    ic(c, icon, "*", x + 17.0, y + 15.0, 12.0, col, a);
    c.text(name, x + 30.0, y + 15.0, 11.0, 0.0, 0.5, col, a);
}

/// A thin bar of `n` segments, lit up to `k` (0..1).
fn seg_bar(c: &mut Canvas, (x, y, w): (f32, f32, f32), k: f32, n: usize, col: Rgb, a: f32) {
    let sw = w / n as f32;
    let lit = (k.clamp(0.0, 1.0) * n as f32).round() as usize;
    for i in 0..n {
        let on = i < lit;
        let al = if on { 0.45 + 0.55 * (i + 1) as f32 / lit.max(1) as f32 } else { 0.12 };
        c.rrect(x + i as f32 * sw + 0.8, y, sw - 1.6, 5.0, 2.5, if on { col } else { WHITE }, a * al);
    }
}

/// A round button with an icon.
fn round_btn(c: &mut Canvas, cx: &Ctx, (bx, by, r): (f32, f32, f32), icon: char, fb: &str, fill: Rgb, fill_a: f32, hit: Hit, a: f32, hits: &mut Hits) {
    c.circle(bx, by, r, fill, a * (fill_a + 0.1 * cx.hv(hit)));
    ic(c, icon, fb, bx, by, r * 0.85, WHITE, a);
    hits.add(bx - r - 3.0, by - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0, hit);
}

/// Page 2: stopwatch, water, drives, battery and uptime, day / year progress, local address.
fn widget_tools(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let (cw, ch) = ((w - gap) / 2.0, 86.0);
    let cell = |col: usize, row: usize| (x + col as f32 * (cw + gap), y + row as f32 * (ch + gap));
    let plate = |c: &mut Canvas, (px, py): (f32, f32)| c.rrect(px, py, cw, ch, 14.0, WHITE, a * 0.06);

    // the stopwatch: the time, start / pause and reset
    let p = cell(0, 0);
    plate(c, p);
    let col = COLORS[wd::WATCH];
    widget_head(c, wd::IC_WATCH, tr("Stopwatch", "Bấm giờ"), col, p, a);
    pin_chip(c, cx, wd::WATCH, v.pins[wd::WATCH], p.0 + cw - 7.0, p.1 + 15.0, a, hits);
    let (d, running) = v.watch;
    c.text(&wd::watch_text(d), p.0 + 12.0, p.1 + 52.0, 22.0, 0.0, 0.5, if running || d.is_zero() { WHITE } else { [190, 190, 190] }, a);
    let by = p.1 + ch - 20.0;
    round_btn(c, cx, (p.0 + cw - 22.0, by, 12.0), if running { '\u{E769}' } else { '\u{E768}' }, if running { "||" } else { ">" }, col, 0.35, Hit::WWatch(false), a, hits);
    if !d.is_zero() {
        round_btn(c, cx, (p.0 + cw - 52.0, by, 12.0), '\u{E72C}', "0", WHITE, 0.10, Hit::WWatch(true), a, hits);
    }

    // water: glasses today, a drop per glass, - and +
    let p = cell(1, 0);
    plate(c, p);
    let col = COLORS[wd::WATER];
    widget_head(c, wd::IC_WATER, tr("Water", "Uống nước"), col, p, a);
    pin_chip(c, cx, wd::WATER, v.pins[wd::WATER], p.0 + cw - 7.0, p.1 + 15.0, a, hits);
    let goal = wd::WATER_GOAL;
    c.text(&format!("{}/{goal}", v.water), p.0 + 12.0, p.1 + 44.0, 20.0, 0.0, 0.5, if v.water >= goal { GREEN } else { WHITE }, a);
    c.text(tr("glasses", "cốc"), p.0 + 14.0 + c.text_width(&format!("{}/{goal}", v.water), 20.0), p.1 + 47.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    for i in 0..goal {
        let on = i < v.water;
        c.circle(p.0 + 16.0 + i as f32 * 10.0, p.1 + ch - 16.0, 3.4, if on { col } else { WHITE }, a * if on { 1.0 } else { 0.14 });
    }
    round_btn(c, cx, (p.0 + cw - 20.0, p.1 + 46.0, 11.0), '\u{E710}', "+", col, 0.35, Hit::WWater(true), a, hits);
    if v.water > 0 {
        round_btn(c, cx, (p.0 + cw - 48.0, p.1 + 46.0, 11.0), '\u{E738}', "-", WHITE, 0.10, Hit::WWater(false), a, hits);
    }

    // the drives: free space on each fixed disk
    let p = cell(0, 1);
    plate(c, p);
    let col = [150, 160, 255];
    widget_head(c, wd::IC_DISK, tr("Drives", "Ổ đĩa"), col, p, a);
    for (i, (letter, free, total)) in v.drives.iter().take(2).enumerate() {
        let ry = p.1 + 38.0 + i as f32 * 25.0;
        c.text(&format!("{letter}:"), p.0 + 12.0, ry, 11.5, 0.0, 0.5, WHITE, a * 0.85);
        let t = format!("{} {}", size_text(*free), tr("free", "trống"));
        c.text(&t, p.0 + cw - 12.0, ry, 10.5, 1.0, 0.5, WHITE, a * 0.55);
        let used = 1.0 - *free as f32 / *total as f32;
        seg_bar(c, (p.0 + 12.0, ry + 8.0, cw - 24.0), used, 10, if used > 0.9 { RED } else { col }, a);
    }

    // the battery (laptops) and how long Windows has been on
    let p = cell(1, 1);
    plate(c, p);
    let col = GREEN;
    widget_head(c, wd::IC_POWER, tr("Power", "Nguồn"), col, p, a);
    let bat = match &cx.info.battery {
        Some(b) => format!("{}% · {}", b.percent, if b.charging { tr("charging", "đang sạc") } else { tr("on battery", "dùng pin") }),
        None => tr("Plugged in", "Cắm điện").to_string(),
    };
    c.text(&c.fit(&bat, 14.0, cw - 24.0), p.0 + 12.0, p.1 + 42.0, 14.0, 0.0, 0.5, WHITE, a);
    c.text(tr("On for", "Đã bật"), p.0 + 12.0, p.1 + 62.0, 10.5, 0.0, 0.5, WHITE, a * 0.5);
    c.text(&wd::span_text(v.uptime), p.0 + 12.0, p.1 + 75.0, 11.5, 0.0, 0.5, WHITE, a * 0.85);

    // how far through the day and the year
    let p = cell(0, 2);
    plate(c, p);
    let col = [255, 150, 90];
    widget_head(c, wd::IC_PROGRESS, tr("Progress", "Tiến độ"), col, p, a);
    let year = cx.info.ymd.0;
    for (i, (name, k)) in [(tr("Today", "Hôm nay").to_string(), v.progress.0), (format!("{} {year}", tr("Year", "Năm")), v.progress.1)].iter().enumerate() {
        let ry = p.1 + 38.0 + i as f32 * 25.0;
        c.text(name, p.0 + 12.0, ry, 11.0, 0.0, 0.5, WHITE, a * 0.75);
        c.text(&format!("{:.0}%", k * 100.0), p.0 + cw - 12.0, ry, 11.0, 1.0, 0.5, WHITE, a * 0.9);
        seg_bar(c, (p.0 + 12.0, ry + 8.0, cw - 24.0), *k, 12, col, a);
    }

    // this computer's address on the local network: a click copies it
    let p = cell(1, 2);
    plate(c, p);
    let col = [120, 200, 255];
    widget_head(c, wd::IC_IP, tr("Local address", "Địa chỉ IP"), col, p, a);
    let hov = cx.hv(Hit::WCopyIp);
    if hov > 0.0 {
        c.rrect(p.0, p.1, cw, ch, 14.0, WHITE, a * 0.05 * hov);
    }
    let ip = v.ip.clone().unwrap_or_else(|| tr("Offline", "Không có mạng").to_string());
    let px = if c.text_width(&ip, 17.0) > cw - 24.0 { 13.0 } else { 17.0 };
    c.text(&ip, p.0 + 12.0, p.1 + 47.0, px, 0.0, 0.5, WHITE, a);
    if v.ip.is_some() {
        c.text(tr("Click to copy", "Bấm để copy"), p.0 + 12.0, p.1 + 70.0, 10.5, 0.0, 0.5, WHITE, a * 0.45);
        hits.add(p.0, p.1, cw, ch, Hit::WCopyIp);
    }
}
