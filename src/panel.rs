//! The open island: a tab bar with seven small pages and a settings page, plus the call pill.
//! Every clickable thing is recorded as a hit rect while drawing, so layout lives in one place.

use std::sync::Arc;

use crate::draw::{self, BLACK, Canvas, Rgb, WHITE};
use crate::i18n::{self, tr};
use crate::sys::{MediaCmd, SysInfo};
use crate::{CAM_GREEN, GREEN, MIC_ORANGE, RED, audio, remote, shelf, weather};

pub(crate) mod home;
mod hub;
pub use hub::{set_stats_days, site, stats_clear_click};
mod sun;
mod setwin;
mod widget;
mod desk;
pub use desk::tool_name as text_tool_name;
pub use setwin::{TOP as SW_TOP, WIN_H as SW_H, WIN_W as SW_W, dark_switch as sw_dark_switch, drag_zone as sw_drag_zone, settings_window};
pub use home::weather_icon;
use home::{bold, home_tab};
pub use widget::WidgetView;
use widget::widget_tab;

pub const TABS: u8 = 16;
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
/// The settings window's pages after the island's old ones (0 general .. 5 recording).
pub const SP_WIDGETS: u8 = 6;
pub const SP_PHONE: u8 = 7;
pub const SP_ALARM: u8 = 8;
pub const SP_SHORTCUTS: u8 = 9;
pub const SP_DISCORD: u8 = 10;
pub const SETTINGS_PAGES: u8 = 11;
/// the computer's load, a countdown, the world clock, a note
pub const T_WIDGET: u8 = 9;
/// Controls' second page: capture buttons and app shortcuts
pub const T_LAUNCH: u8 = 10;
/// the sun's path today (beside Home and Weather)
pub const T_SUN: u8 = 11;
/// the camera as a mirror (beside Controls and Shortcuts)
pub const T_MIRROR: u8 = 12;
/// screen time: the apps used today or this week (beside the widgets)
pub const T_STATS: u8 = 13;
/// AI chat sites, a tile each (beside Ask)
pub const T_AI: u8 = 14;
/// a translator like Google Translate (beside Ask)
pub const T_TRANSLATE: u8 = 15;
/// size setting choices, percent
/// The island's size range and step (Settings → Look), percent.
pub const SIZE_MIN: u32 = 80;
pub const SIZE_MAX: u32 = 150;
pub const SIZE_STEP: u32 = 5;

/// Groups control visibility. Each page can move independently, except the fixed settings gear.
pub const GROUPS: usize = 6;
pub const G_PAGES: [&[u8]; GROUPS] = [&[T_HOME, T_WEATHER], &[T_CONTROLS, T_LAUNCH, T_MIRROR], &[T_CLIP, T_SHELF], &[T_PHONE], &[T_ASK, T_TRANSLATE, T_AI, T_TODO], &[T_WIDGET, T_STATS]];
const IC_WIDGETS: char = '\u{ECA5}';
/// The tab bar's order before the user changes it: Widgets third.
pub const DEFAULT_ORDER: [u8; GROUPS] = [0, 5, 1, 2, 3, 4];
/// the gear, as a group number
pub const G_SETTINGS: u8 = GROUPS as u8;

/// Keep hidden pages in the saved order. Older settings only specify group order.
pub fn page_order(groups: &[u8; GROUPS], saved: &str) -> Vec<u8> {
    let defaults: Vec<_> = groups.iter().flat_map(|&g| G_PAGES[g as usize].iter().copied()).collect();
    let mut order = Vec::with_capacity(defaults.len());
    for p in saved.split(',').filter_map(|s| s.trim().parse::<u8>().ok()) {
        if defaults.contains(&p) && !order.contains(&p) {
            order.push(p);
        }
    }
    // a page the saved order has not heard of (a new one) goes after the page before it
    for (i, &p) in defaults.iter().enumerate() {
        if !order.contains(&p) {
            let at = i.checked_sub(1).and_then(|j| order.iter().position(|&o| o == defaults[j])).map_or(order.len(), |k| k + 1);
            order.insert(at, p);
        }
    }
    order
}

pub fn page_list(order: &[u8], hidden: u16) -> Vec<u8> {
    order.iter().copied().filter(|&p| hidden & (1 << p) == 0).collect()
}

pub fn expanded_hidden(groups: u8) -> u16 {
    G_PAGES.iter().enumerate().filter(|(g, _)| groups & (1 << g) != 0)
        .flat_map(|(_, pages)| pages.iter()).fold(0, |mask, p| mask | (1 << p))
}

pub fn move_page(order: &mut [u8], from: u8, to: u8) {
    let index = |p| order.iter().position(|&v| v == p);
    if let (Some(i), Some(j)) = (index(from), index(to)) {
        if i < j { order[i..=j].rotate_left(1); }
        if i > j { order[j..=i].rotate_right(1); }
    }
}

pub fn group_of(page: u8) -> u8 {
    G_PAGES.iter().position(|p| p.contains(&page)).map_or(G_SETTINGS, |g| g as u8)
}

fn page_name(p: u8) -> &'static str {
    match p {
        T_HOME => tr("Home","Trang chính"),
        T_WEATHER => tr("Weather & calendar","Thời tiết và lịch"),
        T_CONTROLS => tr("Controls","Điều khiển"),
        T_LAUNCH => tr("Apps","Ứng dụng"),
        T_MIRROR => tr("Mirror","Gương"),
        T_CLIP => tr("Clipboard","Vừa copy"),
        T_SHELF => tr("Shelf","Kệ tệp"),
        T_PHONE => tr("Phone","Điện thoại"),
        T_ASK => tr("Search","Hỏi nhanh"),
        T_TODO => tr("Reminders","Nhắc việc"),
        T_WIDGET => tr("Widgets","Tiện ích"),
        T_STATS => tr("Stats","Thống kê"),
        T_TRANSLATE => tr("Translate","Dịch"),
        _ => "AI",
    }
}

const PAD: f32 = 22.0;
const TOP_BAR: f32 = 46.0;
/// The height the music card on Home was made for (the panel once opened 250 high for it);
/// in a taller panel it sits in the middle, so every tab opens the same height.
pub const MUSIC_PANEL_H: f32 = 250.0;

const IC_HOME: char = '\u{E80F}';
const IC_IMAGE: char = '\u{E91B}';
const IC_SEARCH: char = '\u{E721}';
const IC_SUN: char = '\u{E706}';
const IC_MOON: char = '\u{E708}';
const IC_CLOUD: char = '\u{E753}';
const IC_EQ: char = '\u{E9E9}';
const IC_PASTE: char = '\u{E77F}';
const IC_FOLDER: char = '\u{E8B7}';
const IC_WIFI: char = '\u{E701}';
const IC_BT: char = '\u{E702}';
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
    WidgetChip(u8),
    Extra(u8),
    Disconnect(usize),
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
    Bright,
    MicMute,
    Dark,
    Shot,
    Record,
    /// Controls: start / stop a voice note (voice.rs)
    Voice,
    /// copy the text inside a region of the screen (OCR)
    Ocr,
    /// Controls: the Wi-Fi (true) or Bluetooth (false) radio on / off
    Radio(bool),
    /// Controls: Windows' power mode (0 saver, 1 balanced, 2 performance)
    PowerMode(u8),
    /// Shortcuts: Windows' snipping (ms-screenclip)
    Snip,
    /// Shortcuts: an app (panel::LAUNCH)
    Launch(u8),
    /// wide Home: open the player big (true) or go back to the page (false)
    MusicBig(bool),
    /// Mirror page: open Windows' camera privacy settings
    CamPrivacy,
    CamStart,
    CamStop,
    CamShare,
    /// the mirror's frost slider
    MirrorFrost,
    /// wide Home: a tool tile (home::TOOLS)
    Tool(u8),
    /// the QR tile, opened: scan a code on screen (true) or make one (false)
    QrTool(bool),
    HomeEdit,
    GreetingReplay,
    HomeSlot(u8),
    HomePick(u8),
    /// wide Home: what shows on the left (0 music, 1 recent copies, 2 sound)
    HomeLeft(u8),
    /// wide Home: open a pinned app, take it off, pin a new one
    AppPin(usize),
    AppPinDel(usize),
    AppPinAdd,
    /// Toggle lyrics without interrupting the media session.
    LyricsHide(bool),
    /// the lyrics: jump to the line just sung (-1), the start of this one (0), the next one (1)
    LyricJump(i8),
    /// recording settings: the computer-sound (false) or mic (true) volume slider
    RecVol(bool),
    /// Settings → Look → Custom theme: the left hue (0), right hue (1), lightness (2) slider
    ThemeTune(u8),
    EyeTune(u8),
    EyeShape(u8),
    /// recording settings: open the folder videos are saved in
    RecFolder,
    Clip(usize),
    /// pin / unpin a clip
    ClipPin(usize),
    ClipDelete(usize),
    Undo,
    /// the clipboard search box
    ClipSearch,
    /// the settings window: its search box, its clear button, a result (page, y on the page)
    SetSearch,
    SetSearchClear,
    SetResult(u8, u16),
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
    ShelfOpen(u32),
    ShelfFolder(u32),
    ShelfSelect,
    ShelfToggle(u32),
    ShelfAll,
    ShelfDelete,
    ShelfConfirm,
    ShelfDel(u32),
    /// send this shelf file to the phone that has mig open
    ShelfPhone(u32),
    /// the phone question on the island: Accept (true) or Decline
    Offer(bool),
    /// a QR card's button: 0 Open, 1 Copy, 2 Close
    QrBtn(u8),
    /// a saved QR code on the wide Home page: show it again / delete it (saved)
    QrLog(usize),
    QrLogDel(usize),
    /// a picked color in the Saved list: copy it / delete it (saved::colors)
    ColorSwatch(usize),
    ColorDel(usize),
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
    /// Performance page: sort the apps by memory (true) or CPU; end the app (by its name's hash)
    WAppSort(bool),
    WEndApp(u32),
    /// Screen time page: add up 1, 7 or 30 days; write the summary file and open it
    WUsageDays(u32),
    WUsageReport,
    /// Screen time tab: today (1) or the week (7); the bin (twice: forget what is counted)
    StatsDays(u8),
    StatsClear,
    /// AI tab: open a site (hub::site: the AI ones, then the social ones)
    Ai(u8),
    /// Widget tab: the stopwatch's start / pause (false) or reset (true)
    WWatch(bool),
    /// Widget tab: one glass of water more (true) or less
    WWater(bool),
    /// Widget tab: copy the local address
    WCopyIp,
    /// a pinned widget on the closed island (resting on it tells what it is)
    Pin(usize),
    /// the Widget tab's gear: its settings, or back to the pages
    WSettings,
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
    /// the shelf: pick files to keep on it; pick files to send to the phone
    ShelfPick,
    ShelfToPhone,
    /// the shelf's filter chip (shelf::FILTER_*, or a kind + 1)
    ShelfFilter(u8),
    Phone,
    /// phone remote: replace the key (unpairs every phone)
    PhoneKey,
    PhoneZoom,
    PhoneRelay,
    CallMute,
    /// the Ask box: click to type
    Desk(u8),
    Recent(u64),
    PinRecent(u64),
    StartApp(usize),
    Transfer(bool),
    TextTool(u8),
    AskField,
    /// the translator: open the list of source (true) or target languages
    TrLang(bool),
    /// the translator: a language chosen in the list (index into TR_LANGS), the list closed by a
    /// click beside it, a click on the list between the languages (nothing)
    TrPick(usize),
    TrPickClose,
    TrPickNone,
    /// the translator's field: put the caret before this character
    TrAt(usize),
    /// the translator: swap the languages (and the texts)
    TrSwap,
    /// the translator: copy the translation / clear the typed text
    TrCopy,
    TrClear,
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
    // Descriptive area of a settings row. Never applies its value.
    Hint(Setting),
    /// reminders tab: the alarm switch, its time - / +, a break interval, the to-do box,
    /// ticking / deleting a to-do
    Calendar(Option<crate::calendar::Date>),
    CalendarPin(crate::calendar::Date),
    AlarmDay(u8),
    AlarmTone(usize),
    AlarmDelay(u32),
    Pomodoro,
    AlarmAdd,
    /// remove the selected alarm (the only one left is reset instead)
    AlarmDel,
    AlarmSlot(usize),
    AlarmToggle,
    AlarmStep(bool),
    /// the alarm's name: click to rename it
    AlarmLabel,
    Break(u32),
    /// the water (0) or stand-up (1) reminder: every so many minutes (0 = off)
    Nudge(u8, u32),
    TodoField,
    TodoToggle(usize),
    TodoDel(usize),
    /// a to-do: show it on the closed island or not; remind of it in 15', 1h, 3h, or not
    TodoPin(usize),
    TodoRemind(usize),
    /// settings: download the newer release
    Update,
    /// settings: ask GitHub for a newer release now
    UpdateCheck,
    UpdateManual,
    /// copy a bug report and open GitHub's new-issue page
    Report,
}

/// What a control on the settings page changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Setting {
    Studio(crate::studio::Action),
    /// true = Vietnamese
    Lang(bool),
    /// the header switch: a light theme for a dark one, or back (the last of each kind)
    DarkLight,
    /// true = in the taskbar
    Dock(bool),
    Notif,
    Autostart,
    Capture,
    EyeStyle(usize),
    EyeColor(usize),
    EyeBlink(usize, usize),
    EyeBounce,
    /// the size, percent (SIZE_MIN..=SIZE_MAX)
    Size(usize),
    Minimal,
    /// how much the edge waves while music plays: 0 off .. 3 a lot (wave::LEVELS)
    Liquid(usize),
    /// music: only players that are music apps (not a browser tab)
    MusicOnly,
    /// music: show the song on Discord (discord.rs)
    Discord,
    /// one player or site on Settings → Discord (discord::SOURCES)
    DiscordSrc(u8),
    /// music: the effect drawn while a song plays (index into fx::names)
    MusicFx(usize),
    /// music: the wave's and effect's color, 0 = the album art's, 1 = the theme's
    FxColor(usize),
    /// the island's background (index into backdrop::names)
    Backdrop(usize),
    /// pick a picture of your own for the background
    BackdropPick,
    /// the background: the user's kept picture i (backdrop::own_files)
    BackdropOwn(usize),
    /// ... take kept picture i off the list
    BackdropDel(usize),
    /// the camera mirror's background: camera_bg::NONE, BLUR or PICTURE
    MirrorBg(usize),
    /// ... pick its picture
    MirrorPick,
    /// the Mirror as a webcam, "mig Camera" (vcam.rs)
    VCam,
    /// the island can't be dragged sideways
    DragLock,
    /// the Home page opens wide
    HomeWide,
    /// look: the open panel compact (every tab like Controls) or wide (every tab like Home)
    PanelWide(bool),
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
    /// the settings panel's size, %
    SetSize(u8),
    /// the settings panel's background (setwin::BG_*)
    SetBg(u8),
    /// the frosted glass's strength, %
    SetGlass(u8),
    /// recording: pick a region first (false: whole screen)
    RecRegion(bool),
    /// the timer: minutes of a focus round, of the break after it (0: none)
    TimerFocus(usize),
    /// Widget tab: the world clock's row `0` shows city `1` (index into widgets::CITIES)
    WCity(usize, usize),
    /// settings → widgets: a card shows in the tab or not; a card clicked in the gallery (pins it
    /// on the chosen side, or takes it off); the side new pins go to (true = right); a pin's look
    /// (icon or number); the Widget tab on the tab bar
    WShow(usize),
    WGal(usize),
    WSide(bool),
    WPinMode(usize),
    WTab,
    /// the water goal (glasses), where the ping goes and when it warns (indexes into
    /// ai::PING_TARGETS, ai::PING_ALERTS)
    WaterGoal(u8),
    PingTarget(usize),
    PingAlert(usize),
    TimerBreak(usize),
    /// shut the computer down in this many minutes (0: cancel)
    ShutdownIn(usize),
    /// recording: index into record::FPS
    RecFps(usize),
    /// recording: the computer's sound on / off
    RecSys,
    /// recording: the microphone on / off
    RecMic,
    /// buttons: wait for a key press to become this hotkey slot (keys::HK_*)
    Hotkey(usize),
    HotkeyRemove(usize),
    /// buttons: every Controls button back, in the first order
    ControlsReset,
    ShowPowerMode,
    /// general: a watcher process restarts the island after a crash (mig starts over to apply it)
    AutoRestart,
    /// general: run elevated (asks Windows once; mig starts over to apply it)
    RunAsAdmin,
    /// general: now and then suggest a feature that is still off (tips)
    Tips,
    /// install a newer mig by itself
    AutoUpdate,
    /// general: remind about shelf files not opened yet, or kept long unused
    ShelfRemind,
    /// general: a game in a window (not full screen) leaves the island up
    FsWindowed,
    /// "Thin line" over full-screen videos and browsers, on or off
    FsLine,
    /// ... over full-screen games too (else a game hides the island)
    FsLineGame,
    /// the island shrinks to a small pair of eyes when not in use
    Nap,
    /// ... turned off (or on) for one app of the list
    FsLineApp(usize),
    /// fetch the Vietnamese pack for Copy text
    OcrGet,
    /// general: over a full-screen app the island comes up just while something happens
    FsDynamic,
    /// general: notifications 0 shown, 1 without their text, 2 off
    NotifMode(usize),
    /// general: show the notifications of every app turned off again
    NotifUnmute,
    /// general: save the settings to a file / take them from one
    SettingsExport,
    SettingsFolder,
    SettingsReset,
    /// the settings window's back button: close it, the island opens on its menu again
    SettingsBack,
    /// the settings window down to the taskbar
    SettingsMin,
    SettingsImport,
    /// music: show this beside the lyric in the pill (bit: 1 time, 2 weather, 4 eyes), on / off
    LyricExtra(u8),
    /// phone: ask before taking files from it
    PhoneAsk,
    /// image converter: format (convert::FORMATS), size (0..convert::SIZES), quality (0..3)
    ConvFormat(usize),
    ConvSize(usize),
    ConvQuality(usize),
    /// what video / music go to (convert::MEDIA)
    ConvMedia(usize),
    /// what a PDF goes to (convert::PDF_TO)
    ConvPdf(usize),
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
        matches!(self, Hit::Volume | Hit::Bright | Hit::Seek | Hit::RecVol(_) | Hit::MirrorFrost | Hit::ThemeTune(_) | Hit::EyeTune(_) | Hit::EyeShape(_))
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
    /// dragging the progress bar: where it will jump to (0..1)
    pub seek: Option<f32>,
    /// island lives in the taskbar (opens upward) instead of the top edge
    /// the timer: seconds left, focus round
    pub timer: Option<(u64, bool)>,
    /// Ask box: typed text, answer, focused (typing)
    pub desk: &'a crate::workbench::Desk,
    pub ask: (&'a str, &'a str, bool),
    /// the translator tab
    pub tr: TrView<'a>,
    pub taskbar: bool,
    /// settings page: notifications on, start with Windows, shown in captures
    pub settings: (bool, bool, bool),
    /// notifications: 0 shown, 1 without what they say, 2 off; and how many apps are turned off
    pub notif: (usize, usize),
    /// the timer's lengths, minutes: a round, the break (0 none)
    pub timer_len: (usize, usize),
    /// minutes until the computer shuts down (mig set it), None: not set
    pub shutdown_left: Option<u32>,
    /// the Widget tab's data (only while it shows)
    pub widgets: Option<WidgetView>,
    /// the field being typed into (Hit::WEdit id) and what is typed so far
    pub typing: Option<(u8, String)>,
    /// settings page: size in percent, minimal notch
    pub ui: (u32, bool),
    /// settings page: a newer release of mig, if any
    pub update: Option<String>,
    /// reminders: the alarm (on, minutes), break interval, to-dos, the to-do being typed + focus
    pub alarms: &'a [crate::remind::Alarm; crate::remind::ALARM_COUNT],
    pub alarm_slot: usize,
    pub alarm_count: usize,
    pub calendar_date: Option<crate::calendar::Date>,
    pub pomodoro: u8,
    pub break_every: u32,
    /// the water and stand-up reminders' minutes (remind::WATER, STAND; 0 = off)
    pub nudges: [u32; 2],
    pub todos: &'a [crate::remind::Todo],
    pub todo: (&'a str, bool),
    /// the alarm's name, and whether it is being typed (renamed)
    pub alarm_name: (String, bool),
    /// hover highlights fading in / out: (hit, 0..1)
    pub fx: &'a [(Hit, f32)],
    /// Bluetooth devices with a battery level: (name, percent), weakest first.
    pub bt: Vec<(String, u8)>,
    pub dark: bool,
    /// (Wi-Fi, Bluetooth) on; None: no such radio
    pub radios: (Option<bool>, Option<bool>),
    /// Windows' power mode, where it has one
    pub power: Option<u8>,
    pub clips: &'a [crate::clip::Item],
    /// the Mirror page's camera picture (only while it shows)
    pub mirror: Option<crate::camera::View>,
    /// wide Home: the pinned apps (only while it shows)
    pub pins: Vec<crate::pins::Pin>,
    /// the pointer (logical, the panel's own coordinates): the pinned apps grow toward it
    pub mouse: Option<(f32, f32)>,
    /// a pinned app just opened: (which, seconds since) — it hops while it starts
    pub hop: Option<(usize, f32)>,
    /// what was just clicked, and how long ago (s): it bumps, a tile flashes (`bump`, `flash`)
    pub pressed: Option<(Hit, f32)>,
    /// the clipboard search: what is typed, typing in it, the first entry shown
    pub clip_find: (&'a str, bool, f32),
    /// the panel tells how far the clipboard list can scroll
    pub clip_max: &'a std::cell::Cell<usize>,
    /// the shelf: its filter, and how far it is scrolled (px); how far it can go
    pub shelf_view: (u8, f32),
    pub shelf_selection: Option<&'a shelf::Selection>,
    pub shelf_max: &'a std::cell::Cell<f32>,
    /// the settings search: what is typed, typing in it; the first result (for Enter); a
    /// setting just jumped to, glowing for a moment (page, y on the page, 1..0)
    pub set_find: (&'a str, bool),
    pub set_first: &'a std::cell::Cell<Option<(u8, f32)>>,
    pub set_flash: Option<(u8, f32, f32)>,
    /// the image converter sheet, when open
    pub conv: Option<ConvView>,
    /// a clip being held down to paste it: (index, 0..1)
    pub hold: Option<(usize, f32)>,
    /// the last tab change: (tab it came from, 0..1 through it)
    pub tab_anim: (u8, f32),
    /// seconds since this page came into view (the panel opened or the tab changed): its tiles
    /// rise in one after another (`pop`)
    pub pop_t: f32,
    /// the preset position the island sits at (left, center, right), and the drag lock
    pub place: (Option<usize>, bool),
    /// settings: 0 = general, 1 = look (theme, skin, eyes)
    pub settings_page: u8,
    /// settings: open / switch tabs by hovering instead of clicking
    pub hover_mode: bool,
    /// screen recording: seconds so far if one runs, and its settings
    pub rec: (Option<u64>, crate::record::Prefs),
    /// a voice note running: seconds so far
    pub voice: Option<u64>,
    pub hidden_pages: u16,
    pub dragging_chip: Option<u8>,
    pub page_order: &'a [u8],
    pub home: &'a home::Layout,
    pub dragged_page: Option<u8>,
    /// Controls tab: button order, hidden buttons (bit per button), the chip being dragged
    pub ctrls: ([u8; crate::keys::CONTROLS], u16, Option<u8>),
    /// the hotkeys, the slot waiting for a key press, a slot whose new keys another app holds
    pub hotkeys: [crate::keys::Hotkey; crate::keys::HOTKEYS],
    pub hk_edit: Option<usize>,
    pub hk_fail: Option<usize>,
    pub lyrics_hidden: bool,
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
    pub phone_zoom: bool,
    pub clients: usize,
    /// settings → widgets: new pins go to the right of the island
    pub w_right: bool,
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

/// A page's own icon in the tab bar.
pub fn page_icon(page: u8) -> (char, &'static str) {
    match page {
        T_HOME => (IC_HOME, "H"),
        T_WEATHER => (IC_CLOUD, "W"),
        T_SUN => (IC_SUN, "S"),
        T_CONTROLS => (IC_EQ, "C"),
        T_LAUNCH => ('\u{E71D}', "L"),
        T_MIRROR => ('\u{E722}', "M"),
        T_CLIP => (IC_PASTE, "P"),
        T_SHELF => (IC_FOLDER, "F"),
        T_PHONE => (IC_PHONE, "M"),
        T_ASK => (IC_SEARCH, "?"),
        T_TODO => ('\u{E823}', "R"),
        T_WIDGET => (IC_WIDGETS, "W"),
        T_STATS => ('\u{E9D9}', "S"),
        T_AI => ('\u{E99A}', "A"),
        T_TRANSLATE => ('\u{F2B7}', "T"),
        _ => (IC_GEAR, "*"),
    }
}

/// Settings → Look, the tab bar's color dots: Hit::Extra(TAB_COLOR_HIT + page).
pub const TAB_COLOR_HIT: u8 = 20;

/// The colors a click on a page's dot goes through.
const TAB_PALETTE: [Rgb; 17] = [
    [255, 214, 10], [255, 159, 10], [255, 105, 97], [255, 69, 58], [255, 55, 95], [191, 90, 242], [218, 143, 255], [94, 92, 230],
    [10, 132, 255], [90, 200, 250], [138, 180, 248], [102, 212, 207], [52, 199, 89], [48, 176, 199], [172, 142, 104], [152, 152, 162], [255, 255, 255],
];

/// Whether the tab bar is in color, and the colors chosen per page (none: its own).
/// Kept as "TabColorsOn" and "TabColors" ("page:rrggbb,...").
pub fn tab_colors() -> (bool, [Option<Rgb>; 16]) {

    *TAB_COLORS.lock().unwrap().get_or_insert_with(|| {
        let mut own = [None; 16];
        for (p, hex) in crate::reg::get_string("TabColors").unwrap_or_default().split(',').filter_map(|e| e.split_once(':')) {
            if let (Ok(p), Ok(v)) = (p.trim().parse::<usize>(), u32::from_str_radix(hex.trim(), 16)) {
                if p < 16 && hex.trim().len() == 6 {
                    own[p] = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
                }
            }
        }
        (crate::reg::get_bool("TabColorsOn", true), own)
    })
}

/// Save the tab bar's colors (and use them from now on).
fn set_tab_colors(on: bool, own: [Option<Rgb>; 16]) {
    crate::reg::set_bool("TabColorsOn", on);
    let s: Vec<String> = own.iter().enumerate().filter_map(|(p, c)| c.map(|c| format!("{p}:{:02x}{:02x}{:02x}", c[0], c[1], c[2]))).collect();
    crate::reg::set_string("TabColors", &s.join(","));
    *TAB_COLORS.lock().unwrap() = Some((on, own));
}
static TAB_COLORS: std::sync::Mutex<Option<(bool, [Option<Rgb>; 16])>> = std::sync::Mutex::new(None);

/// Settings clicks on the tab bar's colors: 13 on / off, 14 all back to their own, and
/// TAB_COLOR_HIT + page the next color for that page. False: not one of these.
pub fn tab_color_click(id: u8) -> bool {
    let (on, mut own) = tab_colors();
    match id {
        13 => set_tab_colors(!on, own),
        14 => set_tab_colors(on, [None; 16]),
        _ if (TAB_COLOR_HIT..TAB_COLOR_HIT + 16).contains(&id) => {
            let p = id - TAB_COLOR_HIT;
            let now = page_color(p);
            let i = TAB_PALETTE.iter().position(|c| *c == now).map_or(0, |i| (i + 1) % TAB_PALETTE.len());
            // back round to its own color: kept as "its own"
            own[p as usize] = (TAB_PALETTE[i] != default_page_color(p)).then_some(TAB_PALETTE[i]);
            set_tab_colors(on, own);
        }
        _ => return false,
    }
    true
}

/// A page's color in the tab bar: the one chosen in Settings, else its own; white with the
/// colors off.
pub fn page_color(page: u8) -> Rgb {
    let (on, own) = tab_colors();
    if !on {
        return WHITE;
    }
    own.get(page as usize).copied().flatten().unwrap_or_else(|| default_page_color(page))
}

/// A page's own color (the palette of the Settings side bar).
fn default_page_color(page: u8) -> Rgb {
    match page {
        T_HOME => [255, 214, 10],
        T_WEATHER => [90, 200, 250],
        T_SUN => [255, 159, 10],
        T_CONTROLS => [255, 105, 97],
        T_LAUNCH => [191, 90, 242],
        T_MIRROR => [255, 69, 58],
        T_CLIP => [102, 212, 207],
        T_SHELF => [172, 142, 104],
        T_PHONE => [52, 199, 89],
        T_ASK => [94, 92, 230],
        T_TODO => [255, 55, 95],
        T_WIDGET => [10, 132, 255],
        T_STATS => [48, 176, 199],
        T_AI => [218, 143, 255],
        T_TRANSLATE => [138, 180, 248],
        _ => [152, 152, 162],
    }
}

/// The tab bar: one small icon per page of the shown groups (in the user's order), then the
/// gear, each in its own color; the page shown sits in a soft circle of its color, with a dot
/// under it that slides to the next one chosen.
fn tab_bar(c: &mut Canvas, cx: &Ctx, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let pages = page_list(cx.page_order, cx.hidden_pages);
    let n = pages.len() as f32 + 1.0;
    let tw = ((w - 2.0 * PAD) / n).min(34.0);
    let bx = x + w / 2.0 - tw * n / 2.0;
    let cy = y + 20.0;
    let slot = |page: u8| pages.iter().position(|p| *p == page).map(|i| i as f32);
    let (from, k) = cx.tab_anim;
    let e = ease_out(k);
    let (s_from, s_to) = (slot(from), slot(cx.tab));
    let at = s_from.zip(s_to).map_or(s_to.unwrap_or(-9.0), |(f, t)| f + (t - f) * e);
    // the dot under the page shown, stretching a little on its way to a new one
    if let Some(to) = s_to {
        let fr = s_from.unwrap_or(to);
        let stretch = if fr != to { (1.0 - (2.0 * k - 1.0).powi(2)).max(0.0) * tw * 0.5 } else { 0.0 };
        let dx = bx + tw * at + tw / 2.0;
        // in the color of the icon it is under now
        let under = pages.get(at.round().max(0.0) as usize).copied().unwrap_or(cx.tab);
        c.rrect(dx - 2.0 - stretch / 2.0, cy + 14.0, 4.0 + stretch, 4.0, 2.0, page_color(under), a * 0.95);
    }
    for (i, &p) in pages.iter().chain([T_SETTINGS].iter()).enumerate() {
        let tx = bx + tw * i as f32;
        let hit = if p == T_SETTINGS { Hit::Group(G_SETTINGS) } else { Hit::Tab(p) };
        if cx.dragged_page == Some(p) {
            c.rrect(tx + 1., cy - 13., tw - 2., 26., 8., cx.accent, a * 0.38);
        }
        let hov = cx.hv(hit);
        let (code, fb) = page_icon(p);
        let col = page_color(p);
        // bright in its circle on the page shown (as the dot reaches it), a little brighter and
        // higher hovered
        let near = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
        if near > 0.0 {
            c.circle(tx + tw / 2.0, cy, 12.0, col, a * 0.2 * near);
        }
        ic(c, code, fb, tx + tw / 2.0, cy - 1.5 * hov, 14.0 + hov, col, a * (0.72 + 0.15 * hov + 0.28 * near).min(1.0));
        hits.add(tx, cy - 16.0, tw, 34.0, hit);
    }
}

pub fn draw(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    tab_bar(c, cx, (x, y, w), a, hits);
    let (from, k) = cx.tab_anim;
    let e = ease_out(k);
    let slot = |p| cx.page_order.iter().position(|&page| page == p).unwrap_or(cx.page_order.len());
    let dir = (slot(cx.tab) as f32 - slot(from) as f32).signum();
    let shift = if crate::sys::reduce_motion() { 0. } else { dir * (1.0 - e) * (w * 0.16).min(68.) };
    let a_page = a * (0.15 + 0.85 * e);
    let mut area = (x + PAD, y + TOP_BAR, w - 2.0 * PAD, h - TOP_BAR - PAD + 4.0);
    area.0 += shift;
    if k<1.0 && !crate::sys::reduce_motion(){
        area.1+=8.0*(1.0-e)-2.0*(k*std::f32::consts::PI).sin();
    }
    let a = a_page;
    match cx.tab {
        T_WEATHER => weather_tab(c, cx, area, a, hits),
        T_CONTROLS => controls_tab(c, cx, area, a, hits),
        T_LAUNCH => launch_tab(c, cx, area, a, hits),
        T_SUN => sun::sun_tab(c, cx, area, a),
        T_MIRROR => sun::mirror_tab(c, cx, area, a, hits),
        T_CLIP => clip_tab(c, cx, area, a, hits),
        T_SHELF => shelf_tab(c, cx, area, a, hits),
        T_PHONE => phone_tab(c, cx, area, a, hits),
        T_ASK => ask_tab(c, cx, area, a, hits),
        T_TODO => todo_tab(c, cx, area, a, hits),
        T_WIDGET => widget_tab(c, cx, area, a, hits),
        T_STATS => hub::stats_tab(c, cx, area, a, hits),
        T_AI => hub::ai_tab(c, cx, area, a, hits),
        T_TRANSLATE => translator(c, cx, area, a, hits),
        _ => home_tab(c, cx, area, a, hits),
    }
    if let Some(cv) = &cx.conv {
        conv_sheet(c, cx, cv, (x, y, w, h), a, hits);
    }
    if let Some(pv) = &cx.peek {
        peek_sheet(c, cx, pv, (x, y, w, h), a, hits);
    }
}

// ---------------------------------------------------------------- weather + calendar

fn weather_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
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

    use crate::calendar as cal;
    let (year,month,day,_) = cx.info.ymd;
    if year==0 { return; }
    let today=(year,month,day);
    let selected=cx.calendar_date.unwrap_or(today);
    let (yy,mm,dd)=selected;
    let (sat,sun)=cal::weekends(yy,mm);
    let mid=y+76.;
    for (pos,label,date) in [(x+10.,"‹",Some(cal::month(selected,-1))),
        (x+w-10.,"›",Some(cal::month(selected,1))), (x+w*0.5,&*i18n::month_title(mm,yy),None)] {
        let hit=Hit::Calendar(date);
        let width=if date.is_none(){ w-60. }else{26.};
        c.text(label,pos,mid,if date.is_none(){14.}else{22.},0.5,0.5,WHITE,a*(0.85+0.15*cx.hv(hit)));
        hits.add(pos-width/2.,mid-12.,width,24.,hit);
    }
    let weekends=format!("{sat} {}   ·   {sun} {}",tr("Saturdays","thứ Bảy"),tr("Sundays","Chủ nhật"));
    c.text(&weekends,x+w/2.,y+95.,11.5,0.5,0.5,WHITE,a*0.65);
    let col=w/7.;
    for (i,hd) in i18n::weekday_heads().iter().enumerate() {
        c.text(hd,x+col*(i as f32+0.5),y+114.,11.,0.5,0.5,if i>=5 {RED}else{WHITE},a*0.65);
    }
    let offset=cal::weekday((yy,mm,1));
    let step=(h-170.)/6.;
    for d in 1..=cal::days(yy,mm) {
        let date=(yy,mm,d);
        let i=offset+d-1;
        let px=x+col*((i%7) as f32+0.5);
        let py=y+123.+step*((i/7) as f32+0.5);
        let hit=Hit::Calendar(Some(date));
        if date==selected || date==today || cx.hv(hit)>0. {
            c.circle(px,py,step*0.46,if date==today {GREEN}else{WHITE},
                a*if date==today {1.}else if date==selected {0.26}else{0.12});
        }
        let fg=if date==today {BLACK}else if i%7>=5 {RED}else{WHITE};
        c.text(&d.to_string(),px,py,12.,0.5,0.5,fg,a);
        if !cal::note(date).is_empty() || cal::holiday(date).is_some() {
            c.circle(px+12.,py-4.,2.,crate::TIMER_FOCUS,a);
        }
        hits.add(px-col/2.,py-step/2.,col,step,hit);
    }
    let title=cal::title(selected);
    let name=cal::note(selected);
    let label=cal::holiday(selected).unwrap_or(tr("Personal event","Sự kiện cá nhân"));
    let line=c.fit(&format!("{dd:02}/{mm:02} · {label}"),11.5,w-4.);
    c.text(&line,x+2.,y+h-34.,11.5,0.,0.5,WHITE,a*0.78);
    let mid=y+h-11.;
    let pin=!title.is_empty() || cx.typing.as_ref().is_some_and(|(id,t)| *id==cal::EDIT && !t.trim().is_empty());
    let field=if pin {w-92.}else{w};
    c.rrect(x,mid-11.,field,22.,7.,WHITE,a*0.08);
    widget::edit_text(c,cx,cal::EDIT,&name,tr("Name this day","Đặt tên cho ngày này"),(x+7.,mid,field-14.),11.5,1.,a,hits);
    if pin {
        c.rrect(x+w-86.,mid-11.,86.,22.,7.,GREEN,a*0.16);
        c.text(tr("Countdown","Đếm ngược"),x+w-43.,mid,11.5,0.5,0.5,GREEN,a);
        hits.add(x+w-86.,mid-11.,86.,22.,Hit::CalendarPin(selected));
    }
}

// ---------------------------------------------------------------- quick controls

fn slider(c: &mut Canvas, cx: &Ctx, x: f32, y: f32, w: f32, v: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    if BUTTONS.with(|b| b.get()) {
        // the settings window: a thin track, the part up to the knob in the accent, a round knob
        let accent = crate::theme::BASE_ACCENT;
        let v = v.clamp(0.0, 1.0);
        c.rrect(x, y - 2.0, w, 4.0, 2.0, WHITE, a * 0.22);
        c.rrect(x, y - 2.0, (w * v).max(4.0), 4.0, 2.0, accent, a);
        let kx = x + w * v;
        c.circle(kx, y, 10.0, [40, 40, 46], a);
        c.circle(kx, y, 10.0, WHITE, a * 0.10);
        c.circle(kx, y, mix(5.0, 6.5, hov), accent, a);
        hits.add(x - 6.0, y - 14.0, w + 12.0, 28.0, hit);
        return;
    }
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

/// Number fields: a click on the value starts typing a number (Hit::WEdit with this id), Enter
/// keeps it (main.rs widget_save). Below 100 are the Widget tab's text fields.
pub const N_VOL: u8 = 100;
pub const N_BRIGHT: u8 = 101;
/// recording: the mic's and the computer sound's volume
pub const N_MIC: u8 = 102;
pub const N_SYS: u8 = 103;
pub const N_FROST: u8 = 104;
pub const N_SIZE: u8 = 105;
/// the timer's minutes, of a round and of the break
pub const N_FOCUS: u8 = 106;
pub const N_BREAK: u8 = 107;
pub const N_WATER: u8 = 108;
/// where the song is (m:ss)
pub const N_SEEK: u8 = 109;
/// the alarm's time (hh:mm)
pub const N_ALARM: u8 = 110;
/// minutes until the computer shuts down
pub const N_SHUTDOWN: u8 = 111;
/// the settings panel's size, %
pub const N_SETSIZE: u8 = 112;
/// the frosted glass's strength, %
pub const N_GLASS: u8 = 113;
/// The − / + steps of the shutdown timer, minutes (0: off).
pub const SHUTDOWN_MIN: [u32; 8] = [0, 15, 30, 45, 60, 90, 120, 180];

thread_local! {
    /// What each number field showed when last drawn: the wheel steps from there.
    static SHOWN_NUMBERS: std::cell::RefCell<std::collections::HashMap<u8, String>> = Default::default();
    /// The − / + of each number row when last drawn: the wheel does the same.
    static ROW_STEPS: std::cell::RefCell<std::collections::HashMap<u8, (Option<Setting>, Option<Setting>)>> = Default::default();
    /// The − / + last clicked (row, which, the click): it bumps though it now sets the next step.
    static STEP_HIT: std::cell::Cell<Option<(u8, bool, Hit)>> = const { std::cell::Cell::new(None) };
}

/// The text number field `id` showed when last drawn.
pub fn shown_number(id: u8) -> Option<String> {
    SHOWN_NUMBERS.with(|m| m.borrow().get(&id).cloned())
}

/// What the − (`up` false) or + button beside number field `id` does, if it is a row with them.
pub fn row_step(id: u8, up: bool) -> Option<Option<Setting>> {
    ROW_STEPS.with(|m| m.borrow().get(&id).map(|s| if up { s.1 } else { s.0 }))
}

/// A value that can be clicked and typed over: `text` with its anchor at `ax` (0 left .. 1 right
/// edge of the text), vertically centered on `mid`. While typing, the typed digits and a caret.
pub(super) fn num_field(c: &mut Canvas, cx: &Ctx, id: u8, text: &str, (ax, mid): (f32, f32), align: f32, px: f32, a_text: f32, a: f32, hits: &mut Hits) {
    SHOWN_NUMBERS.with(|m| {
        m.borrow_mut().insert(id, text.to_string());
    });
    let typed = cx.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.as_str());
    // edit_text fits the text into w - 4: leave that room so the value is never cut to "23:…"
    let w = (c.text_width(text, px) + 6.0).max(typed.map_or(0.0, |t| (c.text_width(t, px) + 8.0).max(34.0)));
    widget::edit_text(c, cx, id, text, text, (ax - w * align, mid, w), px, a_text, a, hits);
}

/// A row with a number: its label, then − value +. The buttons step to `dec` / `inc` (None: at the
/// end, shown dim); the value can be clicked and typed (field `id`).
fn num_row(c: &mut Canvas, cx: &Ctx, label: &str, (x, ry, w): (f32, f32, f32), id: u8, text: &str, dec: Option<Setting>, inc: Option<Setting>, a: f32, hits: &mut Hits) {
    if let Some(set)=dec.or(inc) {
        hits.add(x,ry,w-132.,ROW_H,Hit::Hint(set));
    }
    let before = ROW_STEPS.with(|m| m.borrow_mut().insert(id, (dec, inc))).unwrap_or((None, None));
    row_label(c, label, x, ry, a);
    let right = x + w - IN + 6.0;
    let mid = ry + ROW_H / 2.0;
    let (plus_x, minus_x) = (right - 11.0, right - 11.0 - 76.0);
    for (bx, up, set) in [(minus_x, false, dec), (plus_x, true, inc)] {
        let lit = set.map_or(0.0, |s| cx.hv(Hit::Set(s)));
        // a click steps the value, so the button now sets the next step: the one clicked was
        // what it set before
        let was = if up { before.1 } else { before.0 };
        if let (Some(w), Some((ph, _))) = (was, cx.pressed) {
            if ph == Hit::Set(w) {
                STEP_HIT.with(|s| s.set(Some((id, up, ph))));
            }
        }
        let k = match (STEP_HIT.with(|s| s.get()), cx.pressed) {
            (Some((i, u, h)), Some((ph, _))) if i == id && u == up && h == ph => bump(cx, ph),
            _ => set.map_or(1.0, |s| bump(cx, Hit::Set(s))),
        };
        c.circle(bx, mid, 11.0 * k, WHITE, a * if set.is_some() { mix(0.10, 0.20, lit) } else { 0.04 });
        c.text(if up { "+" } else { "\u{2212}" }, bx, mid - 0.5, 14.0 * k, 0.5, 0.5, WHITE, a * if set.is_some() { 0.9 } else { 0.3 });
        if let Some(s) = set {
            hits.add(bx - 14.0, ry, 28.0, ROW_H, Hit::Set(s));
        }
    }
    num_field(c, cx, id, text, ((minus_x + plus_x) / 2.0, mid), 0.5, 12.5, 0.9, a, hits);
}

/// The steps of a − / + row: the nearest preset below and above `now`.
pub fn steps(now: u32, presets: &[u32]) -> (Option<u32>, Option<u32>) {
    (presets.iter().rev().find(|&&p| p < now).copied(), presets.iter().find(|&&p| p > now).copied())
}

/// One tile of the Controls tab: what it does, its icon, name, a state line, lit, its color.
struct Tile {
    hit: Hit,
    icon: char,
    fb: &'static str,
    name: String,
    sub: Option<String>,
    on: bool,
    col: Rgb,
    dim: bool,
}

fn on_off(on: bool) -> String {
    if on { tr("On", "Bật") } else { tr("Off", "Tắt") }.into()
}

fn controls_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let muted = cx.audio.muted;
    let mic_muted = cx.audio.mic_muted;
    let clock = |s: u64| format!("{}:{:02}", s / 60, s % 60);
    let (wifi, bt) = cx.radios;
    let radio = |v: Option<bool>| v.map_or_else(|| tr("None", "Không có").to_string(), on_off);
    // by keys::CONTROLS id; volume and brightness (0, 1) are the two sliders
    let tiles: [Option<Tile>; crate::keys::CONTROLS] = [
        None,
        None,
        Some(Tile {
            hit: Hit::MicMute,
            icon: if mic_muted == Some(true) { IC_MIC_OFF } else { IC_MIC },
            fb: "M",
            name: "Mic".into(),
            sub: Some(match mic_muted {
                None => tr("None", "Không có").into(),
                Some(true) => tr("Muted", "Đang tắt").into(),
                Some(false) => tr("On", "Đang bật").into(),
            }),
            on: mic_muted == Some(true),
            col: RED,
            dim: mic_muted.is_none(),
        }),
        Some(Tile { hit: Hit::Dark, icon: IC_MOON, fb: "D", name: tr("Dark mode", "Chế độ tối").into(), sub: Some(on_off(cx.dark)), on: cx.dark, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Shot, icon: IC_CAMERA, fb: "S", name: tr("Screenshot", "Chụp").into(), sub: None, on: false, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Record, icon: IC_RECORD, fb: "R", name: tr("Record", "Quay").into(), sub: cx.rec.0.map(clock), on: cx.rec.0.is_some(), col: RED, dim: false }),
        Some(Tile {
            hit: Hit::Dock,
            icon: IC_TASKBAR,
            fb: "T",
            name: if cx.taskbar { tr("Top edge", "Mép trên") } else { "Taskbar" }.into(),
            sub: None,
            on: false,
            col: GREEN,
            dim: false,
        }),
        Some(Tile {
            hit: Hit::Timer,
            icon: IC_TIMER,
            fb: "P",
            name: tr("Timer", "Hẹn giờ").into(),
            sub: cx.timer.map(|(s, _)| crate::mmss(s as f64)),
            on: cx.timer.is_some(),
            col: if cx.timer.is_some_and(|t| !t.1) { GREEN } else { [255, 159, 10] },
            dim: false,
        }),
        Some(Tile { hit: Hit::Ocr, icon: IC_OCR, fb: "A", name: tr("Copy text", "Copy chữ").into(), sub: None, on: false, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Voice, icon: IC_MIC, fb: "W", name: tr("Voice note", "Ghi âm").into(), sub: cx.voice.map(clock), on: cx.voice.is_some(), col: RED, dim: false }),
        Some(Tile { hit: Hit::Radio(true), icon: IC_WIFI, fb: "W", name: "Wi-Fi".into(), sub: Some(radio(wifi)), on: wifi == Some(true), col: [10, 132, 255], dim: wifi.is_none() }),
        Some(Tile { hit: Hit::Radio(false), icon: IC_BT, fb: "B", name: "Bluetooth".into(), sub: Some(radio(bt)), on: bt == Some(true), col: [10, 132, 255], dim: bt.is_none() }),
    ];
    let (order, hidden, _) = cx.ctrls;
    let shown: Vec<u8> = order.iter().copied().filter(|id| hidden & (1 << id) == 0).collect();
    if shown.is_empty() {
        let t = tr("Every button is hidden: Settings → Buttons", "Mọi nút đang ẩn: bật lại ở Cài đặt → Nút");
        c.text(t, x + w / 2.0, y + 60.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
        return;
    }
    // the power mode along the bottom, when Windows offers it
    let pm_h = 30.0;
    let body = if cx.power.is_some() { h - pm_h - 22.0 } else { h - 4.0 }.min(206.0);

    // like a phone's control center: tall sliders on the left, tiles on the right
    let sliders: Vec<u8> = shown.iter().copied().filter(|id| *id < 2).collect();
    let (sw, sg) = (54.0, 8.0);
    let mut lx = x;
    for id in &sliders {
        let (pa, dy) = pop(cx, sliders.iter().position(|s| s == id).unwrap_or(0));
        let (y, a) = (y + dy, a * pa);
        if *id == 0 {
            let v = if muted { 0.0 } else { cx.volume };
            let label = if muted { tr("Mute", "Tắt").to_string() } else { pct(cx.volume) };
            tall_slider(c, cx, (lx, y, sw, body), Some(v), if muted { IC_MUTE } else { IC_VOL }, "V", &label, Hit::Volume, N_VOL, a, hits);
            // the speaker at the bottom mutes
            hits.add(lx, y + body - 34.0, sw, 34.0, Hit::VolumeMute);
        } else {
            tall_slider(c, cx, (lx, y, sw, body), cx.bright, IC_SUN, "B", &cx.bright.map(pct).unwrap_or_else(|| "–".into()), Hit::Bright, N_BRIGHT, a, hits);
        }
        lx += sw + sg;
    }
    let tx0 = if sliders.is_empty() { x } else { lx + 2.0 };
    let tw_all = x + w - tx0;
    let rest: Vec<&Tile> = shown.iter().filter_map(|id| tiles[*id as usize].as_ref()).collect();
    let cols = if tw_all > 250.0 { 3 } else { 2 };
    let rows = rest.len().div_ceil(cols).max(1);
    let tg = 6.0;
    let th = ((body - tg * (rows as f32 - 1.0)) / rows as f32).min(54.0);
    let tw = (tw_all - tg * (cols as f32 - 1.0)) / cols as f32;
    for (i, t) in rest.iter().enumerate() {
        let (pa, dy) = pop(cx, sliders.len() + i);
        let a = a * pa;
        let (bx, by) = (tx0 + (i % cols) as f32 * (tw + tg), y + dy + (i / cols) as f32 * (th + tg));
        let hov = cx.hv(t.hit);
        let tint = t.col;
        // lit: tinted glass and a filled circle; off: plain glass
        if t.on {
            c.rrect(bx, by, tw, th, 13.0, tint, a * 0.30);
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * 0.05 * hov);
        } else {
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * mix(0.07, 0.13, hov));
        }
        // just clicked: a flash over it and a ring spreading off its edge, the icon bumps
        let (fl, ring, ra) = flash(cx, t.hit);
        if ra > 0.0 {
            if let Some(p) = draw::rrect_path(bx - ring / 2.0, by - ring / 2.0, tw + ring, th + ring, 13.0 + ring / 2.0) {
                c.stroke(&p, ring, WHITE, a * ra);
            }
        }
        if fl > 0.0 {
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * fl);
        }
        let r = (th * 0.30).clamp(9.0, 14.0);
        let (icx, icy) = (bx + 8.0 + r, by + th / 2.0);
        let r0 = r;
        let r = r * bump(cx, t.hit);
        c.circle(icx, icy, r, if t.on { tint } else { WHITE }, a * if t.on { 1.0 } else { 0.10 });
        let dim = if t.dim { 0.4 } else { 1.0 };
        if t.hit == Hit::Dock {
            dock_icon(c, icx, icy, !cx.taskbar, a);
        } else {
            let fg = if t.on { [255, 255, 254] } else if matches!(t.hit, Hit::Record | Hit::Voice) { RED } else { WHITE };
            ic(c, t.icon, t.fb, icx, icy, r * 1.05, fg, a * dim);
        }
        let r = r0;
        let (nx, room) = (icx + r + 7.0, bx + tw - (icx + r + 7.0) - 6.0);
        let name = c.fit(&t.name, 11.5, room);
        match t.sub.as_ref().filter(|_| th >= 36.0) {
            Some(sub) => {
                home::bold(c, &name, nx, icy - 7.0, 11.5, 0.0, 0.5, WHITE, a * dim);
                let sub = c.fit(sub, 10.0, room);
                c.text(&sub, nx, icy + 8.0, 10.0, 0.0, 0.5, WHITE, a * 0.6 * dim);
            }
            None => home::bold(c, &name, nx, icy, 11.5, 0.0, 0.5, WHITE, a * dim),
        }
        hits.add(bx, by, tw, th, t.hit);
    }

    // the power mode: three choices, the one in use on a light pill
    if let Some(mode) = cx.power {
        let py = y + body + 22.0;
        c.text(tr("Windows power mode", "Chế độ nguồn Windows"), x + w / 2., py - 11., 10.5, 0.5, 0.5, WHITE, a * 0.7);
        c.rrect(x, py, w, pm_h, pm_h / 2.0, WHITE, a * 0.06);
        let names = [tr("Battery saver", "Tiết kiệm"), tr("Balanced", "Cân bằng"), tr("Performance", "Hiệu năng")];
        let seg = w / 3.0;
        for (i, n) in names.iter().enumerate() {
            let sx = x + seg * i as f32;
            let hit = Hit::PowerMode(i as u8);
            let on = mode == i as u8;
            if on {
                c.rrect(sx + 3.0, py + 3.0, seg - 6.0, pm_h - 6.0, (pm_h - 6.0) / 2.0, WHITE, a * 0.92);
            } else {
                let hv = cx.hv(hit);
                if hv > 0.0 {
                    c.rrect(sx + 3.0, py + 3.0, seg - 6.0, pm_h - 6.0, (pm_h - 6.0) / 2.0, WHITE, a * 0.10 * hv);
                }
                hits.add(sx, py, seg, pm_h, hit);
            }
            c.text(n, sx + seg / 2.0, py + pm_h / 2.0, 11.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.75 });
        }
    }
}

/// A tall slider: fills from the bottom, the value at the top, the icon at the bottom.
/// `v` None: not available.
#[allow(clippy::too_many_arguments)]
fn tall_slider(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), v: Option<f32>, icon: char, fb: &str, label: &str, hit: Hit, num: u8, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let r = 16.0;
    c.rrect(x, y, w, h, r, WHITE, a * mix(0.09, 0.13, hov));
    let Some(v) = v else {
        ic(c, icon, fb, x + w / 2.0, y + h - 18.0, 17.0, WHITE, a * 0.35);
        c.text(label, x + w / 2.0, y + 16.0, 12.0, 0.5, 0.5, WHITE, a * 0.35);
        return;
    };
    let fh = (h * v.clamp(0.0, 1.0)).max(if v > 0.0 { 2.0 * r } else { 0.0 });
    if fh > 0.0 {
        let fy = y + h - fh;
        c.fill(draw::rrect_path(x, fy, w, fh, r.min(fh / 2.0)), WHITE, a * 0.92);
    }
    let top = y + h - fh;
    let lc = if top < y + 26.0 { BLACK } else { WHITE };
    let typing = cx.typing.as_ref().is_some_and(|t| t.0 == num);
    if !typing {
        home::bold(c, label, x + w / 2.0, y + 16.0, 12.0, 0.5, 0.5, lc, a);
    }
    let icol = if fh > 30.0 { BLACK } else { WHITE };
    ic(c, icon, fb, x + w / 2.0, y + h - 18.0, 17.0, icol, a);
    // the drag maps along the whole bar (main.rs reads the rect less 6 px each end)
    hits.add(x, y - 6.0, w, h + 12.0, hit);
    // the percent on top can be clicked and typed (on a dark chip while typing, readable on the fill)
    if typing {
        c.rrect(x + 4.0, y + 5.0, w - 8.0, 22.0, 11.0, BLACK, a * 0.75);
        num_field(c, cx, num, label, (x + w / 2.0, y + 16.0), 0.5, 12.0, 0.9, a, hits);
    } else {
        hits.add(x, y, w, 30.0, Hit::WEdit(num));
    }
}

// ---------------------------------------------------------------- shortcuts

/// The apps on the Shortcuts page: name, icon, color, what opens (empty: the image converter).
pub const LAUNCH: [(&str, &str, char, Rgb, &str); 8] = [
    ("Notes", "Ghi chú", '\u{E70B}', [255, 179, 64], "notepad.exe"),
    ("Photos", "Ảnh", IC_IMAGE, [64, 156, 255], "ms-photos:"),
    ("Calendar", "Lịch", '\u{E787}', [255, 69, 88], "outlookcal:"),
    ("Files", "Thư mục", IC_FOLDER, [48, 209, 140], "explorer.exe"),
    ("Paint", "Paint", '\u{E790}', [175, 82, 222], "mspaint"),
    ("Calculator", "Máy tính", '\u{E8EF}', [142, 142, 152], "calculator:"),
    ("Convert", "Chuyển đổi", '\u{E8AB}', [255, 112, 67], ""),
    ("Windows settings", "Cài đặt Win", '\u{E713}', [90, 110, 140], "ms-settings:"),
];

fn launch_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    // the screen: capture, snip, record
    let bh = 34.0;
    let rec = cx.rec.0.map(|s| format!("{}:{:02}", s / 60, s % 60));
    let btns = [
        (Hit::Shot, IC_CAMERA, tr("Screenshot", "Chụp").to_string(), WHITE),
        (Hit::Snip, '\u{E8C6}', tr("Snip", "Cắt vùng").to_string(), WHITE),
        (Hit::Record, IC_RECORD, rec.unwrap_or_else(|| tr("Record", "Quay").into()), RED),
    ];
    let bw = (w - 16.0) / 3.0;
    for (i, (hit, icon, name, col)) in btns.iter().enumerate() {
        let bx = x + i as f32 * (bw + 8.0);
        let hov = cx.hv(*hit);
        c.rrect(bx, y, bw, bh, bh / 2.0, WHITE, a * mix(0.08, 0.15, hov));
        let tw = c.text_width(name, 12.0);
        let ix = bx + (bw - tw - 22.0) / 2.0 + 7.0;
        if *col == RED {
            c.circle(ix, y + bh / 2.0, 5.5, RED, a);
        } else {
            ic(c, *icon, "*", ix, y + bh / 2.0, 14.0, WHITE, a);
        }
        home::bold(c, name, ix + 15.0, y + bh / 2.0, 12.0, 0.0, 0.5, WHITE, a);
        hits.add(bx, y, bw, bh, *hit);
    }
    // the apps: colored squares, 4 a row
    let (cols, ty) = (4usize, y + bh + 18.0);
    let cw = w / cols as f32;
    let (sq, rh) = (42.0, 74.0);
    for (i, (en, vi, icon, col, _)) in LAUNCH.iter().enumerate() {
        let (mx, top) = (x + cw * (i % cols) as f32 + cw / 2.0, ty + (i / cols) as f32 * rh);
        let hit = Hit::Launch(i as u8);
        let hov = cx.hv(hit);
        let lift = 2.0 * hov;
        // a soft glow of its color under it, stronger under the cursor
        for (g, al) in [(6.0, 0.08), (3.0, 0.12)] {
            c.rrect(mx - sq / 2.0 - g, top - lift - g + 3.0, sq + 2.0 * g, sq + 2.0 * g, 13.0 + g, *col, a * al * (0.6 + 0.6 * hov));
        }
        c.fill_vgrad(draw::rrect_path(mx - sq / 2.0, top - lift, sq, sq, 13.0), top - lift, *col, a, top - lift + sq, *col, a * 0.72);
        ic(c, *icon, "*", mx, top - lift + sq / 2.0, 19.0, [255, 255, 254], a);
        let name = c.fit(tr(en, vi), 11.0, cw - 4.0);
        c.text(&name, mx, top + sq + 13.0, 11.0, 0.5, 0.5, WHITE, a * mix(0.8, 1.0, hov));
        hits.add(mx - cw / 2.0, top - 4.0, cw, rh - 4.0, hit);
    }
}

// ---------------------------------------------------------------- clipboard history

fn delete_button(c: &mut Canvas, cx: &Ctx, (x, y): (f32, f32), hit: Hit, a: f32, hits: &mut Hits) {
    let hot = cx.hover == Some(hit);
    if hot {
        c.circle(x, y, 10., RED, a * 0.23);
    }
    ic(c, IC_TRASH, "×", x, y, 11., if hot { [255, 135, 125] } else { WHITE }, a * if hot { 1. } else { 0.6 });
    hits.add(x - 11., y - 11., 22., 22., hit);
}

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
    // the scroll glides between rows: rows partly past the list's edges are cut off there
    let first = scroll.clamp(0.0, found.len().saturating_sub(fit) as f32);
    let (base, frac) = (first.floor() as usize, first.fract());
    if found.len() > fit {
        let total = found.len();
        let th = (h - 44.0) * fit as f32 / total as f32;
        let ty = y + 26.0 + (h - 44.0 - th) * first / (total - fit) as f32;
        c.rrect(x + w + 5.0, ty, 3.0, th, 1.5, WHITE, a * 0.3);
    }
    let (top, bottom) = (y + 26.0, y + 26.0 + fit as f32 * (row + 2.0) - 2.0);
    let rows = fit + (frac > 0.0) as usize;
    c.clip_v(x - 1.0, x + w + 1.0, top, bottom, row + 2.0, |c| for (k, &i) in found.iter().skip(base).take(rows).enumerate() {
        let it = &cx.clips[i];
        let ry = top + (k as f32 - frac) * (row + 2.0);
        // a row cut off at an edge takes no clicks (the search box is right above)
        let mut cut = Hits(Vec::new());
        let hits: &mut Hits = if ry >= top - 0.5 && ry + row <= bottom + 0.5 { &mut *hits } else { &mut cut };
        let hov = matches!(cx.hover, Some(Hit::Clip(j)) | Some(Hit::ClipPin(j)) | Some(Hit::ClipDelete(j)) | Some(Hit::ClipConvert(j)) | Some(Hit::ClipView(j)) if j == i);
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
        let pin_x = x + w - 40.;
        let save_x = pin_x - 37.;
        let ex = if it.image.is_some() { save_x - 37. } else { pin_x - 28. };
        let room = if hov { ex - 15. } else if it.pinned { pin_x - 15. } else { x + w - 30. };
        let one = c.fit(&label, 13.0, room - tx - tag_w);
        c.text(&one, tx, ry + row / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.9);
        if !tag.is_empty() {
            let after = tx + c.text_width(&one, 13.0);
            c.text(tag, after, ry + row / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
        }
        hits.add(x, ry, w, row, Hit::Clip(i));
        delete_button(c, cx, (x + w - 14., ry + row / 2.), Hit::ClipDelete(i), a, hits);
        // pin button: always on a pinned row, on hover otherwise
        if it.pinned || hov {
            let px = pin_x;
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
            let px = save_x;
            let on = cx.hover == Some(Hit::ClipConvert(i));
            c.rrect(px - 21.0, ry + 5.0, 42.0, row - 10.0, (row - 10.0) / 2.0, WHITE, a * if on { 0.3 } else { 0.16 });
            c.text(tr("Save", "Lưu"), px, ry + row / 2.0, 11.0, 0.5, 0.5, WHITE, a);
            hits.add(px - 22.0, ry, 44.0, row, Hit::ClipConvert(i));
        }
    });
    if matches!(cx.hover, Some(Hit::ClipDelete(_))) {
        c.text(tr("Remove from history only", "Chỉ xoá khỏi lịch sử"), x + w / 2., y + h - 6., 11., 0.5, 0.5, WHITE, a * 0.75);
    } else if cx.clips.len() > 1 && cx.hold.is_none() {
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
    /// the user's kept pictures (backdrop::own_files), newest first
    pub files: Vec<String>,
    /// beside the lyric in the pill: 1 the time, 2 the weather, 4 the eyes (Settings → Music)
    pub extras: u8,
    /// the Home page opens wide (player or more on the left, tools, pinned apps)
    pub home_wide: bool,
    /// what the left of the wide Home page shows: 0 music, 1 recent copies, 2 sound
    pub home_left: u8,
    /// the wide Home page's player opened big (the music panel with the lyrics)
    pub big: bool,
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

/// The `i`th tile of a page coming into view: (alpha factor, how far below its place, px).
/// Each starts 30 ms after the one before, rises 8 px with a soft overshoot and fades in, like
/// a notch's control tiles (cubic-bezier(0.2, 1.2, 0.3, 1)).
pub fn pop(cx: &Ctx, i: usize) -> (f32, f32) {
    let p = ((cx.pop_t - 0.03 * i as f32) / 0.4).clamp(0.0, 1.0);
    if p >= 1.0 {
        return (1.0, 0.0);
    }
    // ease out with a little swing past (back-out, c = 1.2)
    let q = p - 1.0;
    let e = 1.0 + 2.2 * q * q * q + 1.2 * q * q;
    ((p / 0.5).min(1.0), (1.0 - e) * 8.0)
}

/// Just clicked: a button swells to ~1.25× and back over 0.3 s (a notch's "bump"), 1 otherwise.
pub fn bump(cx: &Ctx, hit: Hit) -> f32 {
    match cx.pressed {
        Some((h, t)) if h == hit && t < 0.3 => 1.0 + 0.25 * (std::f32::consts::PI * t / 0.3).sin(),
        _ => 1.0,
    }
}

/// Just clicked tile: a light flash that dies away and a ring spreading off its edge
/// (flash alpha, ring width px, ring alpha); all 0 otherwise.
pub fn flash(cx: &Ctx, hit: Hit) -> (f32, f32, f32) {
    match cx.pressed {
        Some((h, t)) if h == hit && t < PRESS_SECS => {
            let p = t / PRESS_SECS;
            let out = 1.0 - (1.0 - p) * (1.0 - p);
            (0.22 * (1.0 - (t / 0.3).min(1.0)), 10.0 * out, 0.18 * (1.0 - p))
        }
        _ => (0.0, 0.0, 0.0),
    }
}

/// How long a click's flash lasts (s).
pub const PRESS_SECS: f32 = 0.5;

// ---------------------------------------------------------------- control motion

/// The island's own window (0) and the settings window (1): each keeps its controls' motion.
pub const NS_ISLAND: usize = 0;
pub const NS_SETTINGS: usize = 1;

/// Where a control's moving part is (a switch's knob, a choice's pill): (place, speed, aimed
/// at, the frame it was last drawn in).
type Glide = (f32, f32, f32, u64);

struct Motion {
    ns: usize,
    frame: [u64; 2],
    dt: [f32; 2],
    last: [Option<std::time::Instant>; 2],
    busy: [bool; 2],
    vals: std::collections::HashMap<(usize, u64), Glide>,
}

thread_local! {
    static MOTION: std::cell::RefCell<Motion> = std::cell::RefCell::new(Motion {
        ns: 0,
        frame: [0; 2],
        dt: [0.0; 2],
        last: [None; 2],
        busy: [false; 2],
        vals: std::collections::HashMap::new(),
    });
}

/// A window starts drawing a frame: its controls move on by the time since its last one.
pub fn motion_frame(ns: usize) {
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        m.ns = ns;
        m.frame[ns] += 1;
        // the first frame after a rest moves one refresh, not the whole rest
        m.dt[ns] = m.last[ns].map_or(0.0, |t| t.elapsed().as_secs_f32().min(1.0 / 30.0));
        m.last[ns] = Some(std::time::Instant::now());
        m.busy[ns] = false;
    });
}

/// Something of that window's controls is still moving: keep drawing it.
pub fn motion_busy(ns: usize) -> bool {
    MOTION.with(|m| m.borrow().busy[ns])
}

/// Keep the window drawing this frame (an animation timed some other way).
fn motion_keep() {
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        let ns = m.ns;
        m.busy[ns] = true;
    });
}

/// A key for a control's motion: what it is and which one.
fn mkey(tag: &str, which: impl std::fmt::Debug) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tag.hash(&mut h);
    format!("{which:?}").hash(&mut h);
    h.finish()
}

/// Where a control's moving part is now, on its way to `to`: the island's own spring (a quick
/// start, a hint of swing past, settled in ~0.45 s). A control seen for the first time, or not
/// drawn in the last frame (another page), is simply there.
fn glide(key: u64, to: f32) -> f32 {
    if crate::sys::reduce_motion() {
        return to;
    }
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        let m: &mut Motion = &mut m;
        let ns = m.ns;
        let (frame, dt) = (m.frame[ns], m.dt[ns]);
        let e = m.vals.entry((ns, key)).or_insert((to, 0.0, to, 0));
        if e.3 + 1 < frame {
            *e = (to, 0.0, to, frame);
        }
        e.3 = frame;
        if e.2 != to {
            e.2 = to;
            e.1 = crate::SHAPE_KICK * (to - e.0);
        }
        if e.0 != to || e.1 != 0.0 {
            let mut left = dt;
            while left > 0.0 {
                let s = left.min(1.0 / 480.0);
                e.1 += (crate::SHAPE_K * (to - e.0) - crate::SHAPE_C * e.1) * s;
                e.0 += e.1 * s;
                left -= s;
            }
            if (to - e.0).abs() < 0.002 && e.1.abs() < 0.02 {
                (e.0, e.1) = (to, 0.0);
            } else {
                m.busy[ns] = true;
            }
        }
        e.0
    })
}

/// How chosen the `i`th of a row of choices looks while its pill slides at `pos` (1 under it).
fn chosen_k(pos: f32, i: usize, shown: f32) -> f32 {
    (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0) * shown
}

/// The pill of a row of choices: (where it is, in choices; how much it shows). It slides to the
/// chosen one, and fades when none is chosen.
fn pill(key: u64, chosen: Option<usize>) -> (f32, f32) {
    let shown = glide(key ^ 1, chosen.is_some() as u8 as f32).clamp(0.0, 1.0);
    let pos = match chosen {
        Some(i) => glide(key, i as f32),
        // none chosen: it stays where it was while it fades
        None => MOTION.with(|m| {
            let m = m.borrow();
            m.vals.get(&(m.ns, key)).map_or(0.0, |v| v.0)
        }),
    };
    (pos, shown)
}

/// A place along choices of different widths (starts and widths, in order): (x, width).
fn along(pos: f32, starts: &[f32], widths: &[f32]) -> (f32, f32) {
    let n = starts.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let p = pos.clamp(0.0, (n - 1) as f32);
    let (i, f) = (p.floor() as usize, p.fract());
    let j = (i + 1).min(n - 1);
    // a swing past either end carries on at the end's width
    let over = pos - p;
    let x = mix(starts[i], starts[j], f) + over * widths[if over < 0.0 { 0 } else { n - 1 }];
    (x, mix(widths[i], widths[j], f))
}

/// How long the last tile of a page takes to land (`pop` with up to 16 tiles).
pub const POP_SECS: f32 = 0.03 * 16.0 + 0.4;

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

// ---------------------------------------------------------------- file shelf

fn shelf_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let bar = y + h - 10.0;
    if cx.shelf.is_empty() {
        // a drop zone with a fine outline
        let (zx, zy, zw, zh) = (x, y + 2.0, w, h - 34.0);
        c.rrect(zx, zy, zw, zh, 18.0, WHITE, a * 0.035);
        if let Some(p) = crate::draw::rrect_path(zx + 0.5, zy + 0.5, zw - 1.0, zh - 1.0, 17.5) {
            c.stroke(&p, 1.0, WHITE, a * 0.12);
        }
        let hint = tr(
            "Kept here for good, copied into Documents\\mig. Screen recordings, voice notes and files from the phone come here too.",
            "Cất lâu dài ở đây, island chép vào Documents\\mig. Video quay màn hình, ghi âm và file từ điện thoại cũng tự vào đây.",
        );
        empty_state(c, IC_FOLDER, tr("Drop files here", "Thả file vào đây"), hint, (x + w / 2.0, zy + zh / 2.0 - 6.0, w), a);
        let vw = shelf_voice(c, cx, x, bar, a, hits);
        shelf_buttons(c, cx, x + vw + 6.0, bar, a, hits);
        return;
    }
    let now = shelf::now();
    let (filter, scroll) = cx.shelf_view;

    let selection = cx.shelf_selection;
    let select = if selection.is_some() { tr("Cancel", "Hủy") } else { tr("Select", "Chọn") };
    let select_w = c.text_width(select, 11.5) + 26.;
    let select_x = x + w - select_w;
    c.rrect(select_x, y-1., select_w, 22., 11., cx.accent, a*mix(0.15,0.27,cx.hv(Hit::ShelfSelect)));
    home::bold(c, select, select_x+select_w/2., y+10., 11.5, 0.5, 0.5, cx.accent, a);
    hits.add(select_x, y-1., select_w, 22., Hit::ShelfSelect);
    // ---- the filter chips: all, each kind there is, not opened yet, long unused
    let count = |f: u8| cx.shelf.iter().filter(|i| shelf::passes(i, f, now)).count();
    let mut chips = vec![(shelf::FILTER_ALL, tr("All", "Tất cả"), cx.shelf.len())];
    for k in 0..shelf::KINDS {
        let n = count(k + 1);
        if n > 0 {
            chips.push((k + 1, shelf::kind_name(k), n));
        }
    }
    for (f, name) in [(shelf::FILTER_UNSEEN, tr("New", "Chưa xem")), (shelf::FILTER_OLD, tr("Unused", "Để lâu"))] {
        let n = count(f);
        if n > 0 {
            chips.push((f, name, n));
        }
    }
    // the one picked has emptied: all of them
    let filter = if chips.iter().any(|ch| ch.0 == filter) { filter } else { shelf::FILTER_ALL };
    // too many for the row: the kinds with the fewest files go (All still has them); never the
    // one picked, New or Unused
    let chip_w = |c: &Canvas, name: &str, n: usize| c.text_width(name, 11.5) + c.text_width(&n.to_string(), 10.5) + 26.0;
    while chips.iter().map(|ch| chip_w(c, ch.1, ch.2) + 6.0).sum::<f32>() > w - select_w {
        let kinds = chips.iter().enumerate().filter(|(_, ch)| ch.0 >= 1 && ch.0 <= shelf::KINDS && ch.0 != filter);
        let Some(i) = kinds.min_by_key(|(_, ch)| ch.2).map(|(i, _)| i) else { break };
        chips.remove(i);
    }
    let mut px = x;
    for (f, name, n) in chips {
        let num = n.to_string();
        let cw = chip_w(c, name, n);
        if px + cw > select_x - 5. {
            break;
        }
        let on = f == filter;
        let hit = Hit::ShelfFilter(f);
        let hov = cx.hv(hit);
        c.rrect(px, y - 1.0, cw, 22.0, 11.0, WHITE, a * if on { 0.92 } else { mix(0.07, 0.14, hov) });
        let fg = if on { BLACK } else { WHITE };
        c.text(name, px + 10.0, y + 10.0, 11.5, 0.0, 0.5, fg, a * if on { 1.0 } else { 0.85 });
        let numc = if f == shelf::FILTER_OLD && !on { [255, 159, 10] } else if f == shelf::FILTER_UNSEEN && !on { cx.accent } else { fg };
        c.text(&num, px + cw - 10.0, y + 10.0, 10.5, 1.0, 0.5, numc, a * if on { 0.6 } else { 0.75 });
        hits.add(px, y - 1.0, cw, 22.0, hit);
        px += cw + 6.0;
    }

    // ---- the files, five a row; the wheel glides through them
    let list: Vec<&shelf::Item> = cx.shelf.iter().filter(|i| shelf::passes(i, filter, now)).collect();
    let (gy, gb) = (y + 30.0, y + h - 26.0);
    let cols = if w < 400.0 { 3 } else { SHELF_COLS };
    let (row, colw) = (SHELF_TILE, w / cols as f32);
    let content = list.len().div_ceil(cols) as f32 * row;
    let max = (content - (gb - gy)).max(0.0);
    cx.shelf_max.set(max);
    let scroll = scroll.clamp(0.0, max);
    if max > 0.0 {
        let vh = gb - gy;
        let th = (vh * vh / content).max(18.0);
        let ty = gy + (vh - th) * scroll / max;
        c.rrect(x + w + 5.0, ty, 3.0, th, 1.5, WHITE, a * 0.3);
    }
    // files cut by the list's edges can't be clicked
    let mut cut = Hits(Vec::new());
    c.clip_v(x - 16.0, x + w + 4.0, gy - 4.0, gb, row + 16.0, |c| {
        for (i, it) in list.iter().enumerate() {
            let ty = gy + (i / cols) as f32 * row - scroll;
            if ty + row < gy - 4.0 || ty > gb {
                continue;
            }
            let whole = ty >= gy - 5.0 && ty + row - 4.0 <= gb + 1.0;
            let tx = x + colw * (i % cols) as f32;
            shelf_item(c, cx, it, (tx, ty, colw), now, a, if whole { &mut *hits } else { &mut cut });
        }
    });

    if let Some(sel) = selection {
        let n = sel.ids.len();
        let total = list.iter().filter(|it| !it.copying).count();
        let delete = if sel.confirm { tr("Confirm", "Xác nhận") } else { tr("Delete", "Xóa") };
        let label = format!("{delete} ({n})");
        let bw = c.text_width(&label, 11.5) + 38.;
        let bx = if sel.confirm { x } else { x+w-bw };
        let hit = if sel.confirm { Hit::ShelfConfirm } else { Hit::ShelfDelete };
        let fg = [255, 150, 144];
        let alpha = if n == 0 { a*0.4 } else { a };
        c.rrect(bx, bar-11., bw, 22., 11., RED, alpha*mix(0.2,0.36,cx.hv(hit)));
        ic(c, IC_TRASH, "×", bx+14., bar, 11., fg, alpha);
        home::bold(c, &label, bx+26., bar, 11.5, 0., 0.5, fg, alpha);
        if n > 0 { hits.add(bx, bar-11., bw, 22., hit); }
        if sel.confirm {
            let recycled = sel.recycle_count;
            let unlinked = n.saturating_sub(recycled);
            let mut parts = Vec::new();
            if recycled > 0 { parts.push(format!("{recycled} {}",tr("to Recycle Bin","tệp vào Thùng rác"))); }
            if unlinked > 0 { parts.push(format!("{unlinked} {}",tr("removed from shelf only","mục chỉ gỡ khỏi Kệ"))); }
            let room = w-bw-10.;
            let message = parts.join(" · ");
            if parts.len() == 2 && c.text_width(&message,11.5) > room {
                for (j,part) in parts.iter().enumerate() {
                    c.text(part,x+bw+10.,bar-6.+j as f32*12.,10.,0.,0.5,WHITE,a*0.85);
                }
            } else {
                c.text(&message,x+bw+10.,bar,11.5,0.,0.5,WHITE,a*0.85);
            }
        } else {
            let all = if total > 0 && n == total { tr("Deselect all","Bỏ chọn tất cả") } else { tr("Select all","Chọn tất cả") };
            let aw = c.text_width(all,11.5)+24.;
            c.rrect(x,bar-11.,aw,22.,11.,WHITE,a*mix(0.1,0.18,cx.hv(Hit::ShelfAll)));
            c.text(all,x+aw/2.,bar,11.5,0.5,0.5,WHITE,a);
            hits.add(x,bar-11.,aw,22.,Hit::ShelfAll);
            let summary = format!("{} {n}/{total}",tr("Selected","Đã chọn"));
            if c.text_width(&summary,11.) + 20. < bx-x-aw {
                c.text(&summary,x+aw+12.,bar,11.,0.,0.5,WHITE,a*0.65);
            }
        }
        return;
    }

    // ---- the bar: a voice note, what a click does, and on "unused": clear them out
    let vw = shelf_voice(c, cx, x, bar, a, hits);
    let vw = vw + 6.0 + shelf_buttons(c, cx, x + vw + 6.0, bar, a, hits);
    let mut end = x + w;
    if filter == shelf::FILTER_OLD {
        let label = tr("Delete all", "Xoá hết");
        let bw = c.text_width(label, 11.0) + 20.0;
        let bx = x + w - bw;
        let hov = cx.hv(Hit::ShelfClear);
        c.rrect(bx, bar - 11.0, bw, 22.0, 11.0, RED, a * mix(0.22, 0.36, hov));
        c.text(label, bx + bw / 2.0, bar, 11.0, 0.5, 0.5, [255, 140, 130], a);
        hits.add(bx, bar - 11.0, bw, 22.0, Hit::ShelfClear);
        end = bx - 8.0;
    }
    let s = if matches!(cx.hover, Some(Hit::ShelfDel(_))) {
        tr("Review before deleting", "Xác nhận trước khi xoá")
    } else if matches!(cx.hover, Some(Hit::ShelfFolder(_))) {
        tr("Show in File Explorer", "Mở thư mục chứa tệp")
    } else if matches!(cx.hover, Some(Hit::ShelfOpen(_))) {
        tr("Open in the default app", "Mở bằng ứng dụng mặc định")
    } else if filter == shelf::FILTER_OLD {
        tr("Deleted files go to the Recycle Bin", "File xoá sẽ vào Thùng rác")
    } else if cx.clients > 0 {
        tr("Click to open · drag out · blue sends to the phone", "Bấm để mở · kéo ra · nút xanh gửi điện thoại")
    } else {
        tr("Click to open · drag out to use it", "Bấm để mở · kéo ra để dùng")
    };
    let s = c.fit(s, 11.0, end - (x + vw + 10.0));
    c.text(&s, x + vw + 10.0, bar, 11.0, 0.0, 0.5, WHITE, a * 0.4);
}

/// The shelf's "Add files" and "To phone" buttons, from `x` on the bar: their width together.
fn shelf_buttons(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, a: f32, hits: &mut Hits) -> f32 {
    let mut bx = x;
    for (hit, icon, label, fill, fg) in [
        (Hit::ShelfPick, IC_FOLDER, tr("Add files", "Thêm file"), WHITE, WHITE),
        (Hit::ShelfToPhone, IC_PHONE, tr("To phone", "Gửi điện thoại"), [10, 132, 255], [120, 185, 255]),
    ] {
        let bw = c.text_width(label, 11.0) + 36.0;
        let hov = cx.hv(hit);
        c.rrect(bx, mid - 11.0, bw, 22.0, 11.0, fill, a * if fill == WHITE { mix(0.10, 0.20, hov) } else { mix(0.22, 0.36, hov) });
        ic(c, icon, "", bx + 14.0, mid, 11.0, fg, a);
        c.text(label, bx + 26.0, mid, 11.0, 0.0, 0.5, fg, a);
        hits.add(bx, mid - 11.0, bw, 22.0, hit);
        bx += bw + 6.0;
    }
    bx - 6.0 - x
}

/// The shelf's voice note button (stop, with the time, while one records): its width.
fn shelf_voice(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, a: f32, hits: &mut Hits) -> f32 {
    let label = match cx.voice {
        Some(s) => format!("{} {}:{:02}", tr("Stop", "Dừng"), s / 60, s % 60),
        None => tr("Voice note", "Ghi âm").to_string(),
    };
    let bw = c.text_width(&label, 11.0) + 36.0;
    let hov = cx.hv(Hit::Voice);
    c.rrect(x, mid - 11.0, bw, 22.0, 11.0, RED, a * if cx.voice.is_some() { 0.9 } else { mix(0.22, 0.36, hov) });
    let fg = if cx.voice.is_some() { WHITE } else { [255, 140, 130] };
    ic(c, IC_MIC, "", x + 14.0, mid, 11.0, fg, a);
    c.text(&label, x + 26.0, mid, 11.0, 0.0, 0.5, fg, a);
    hits.add(x, mid - 11.0, bw, 22.0, Hit::Voice);
    bw
}

/// One file on the shelf: its type on a little document, the name (a dot: not opened yet), and
/// the size (or how long it has sat unused); hovered, its buttons.
fn shelf_item(c: &mut Canvas, cx: &Ctx, it: &shelf::Item, (tx, ty, col): (f32, f32, f32), now: u64, a: f32, hits: &mut Hits) {
    let id = it.id;
    let hov = matches!(cx.hover, Some(Hit::Shelf(i)) | Some(Hit::ShelfOpen(i)) | Some(Hit::ShelfFolder(i)) | Some(Hit::ShelfToggle(i)) | Some(Hit::ShelfDel(i)) | Some(Hit::ShelfPhone(i)) | Some(Hit::ShelfConvert(i)) | Some(Hit::ShelfView(i)) if i == id);
    let lit = cx.hv(Hit::Shelf(id)).max(cx.hv(Hit::ShelfDel(id))).max(if hov { 1.0 } else { 0.0 });
    // the tile: a soft card, a little lighter (and lifted) under the cursor
    let (cx0, cw, ch) = (tx + 4.0, col - 8.0, SHELF_TILE - 8.0);
    let cy0 = ty - 1.5 * lit;
    let selected = cx.shelf_selection.is_some_and(|sel| sel.ids.contains(&id));
    c.rrect(cx0, cy0, cw, ch, 14.0, if selected { cx.accent } else { WHITE }, a * if selected { 0.18 } else { mix(0.07, 0.13, lit) });
    if selected {
        if let Some(p) = crate::draw::rrect_path(cx0+0.7, cy0+0.7, cw-1.4, ch-1.4, 13.5) {
            c.stroke(&p, 1.4, cx.accent, a*0.88);
        }
    }
    // the file's kind: a rounded square in its color with its glyph
    let s = 40.0;
    let (dx, dy) = (cx0 + cw / 2.0 - s / 2.0, cy0 + 8.0);
    // (a name without an extension: a folder, in folder yellow)
    let col_ = if it.name.contains('.') { ext_color(&it.name) } else { [240, 175, 50] };
    c.rrect(dx, dy, s, s, 11.0, col_, a * if it.copying { 0.45 } else { 1.0 });
    c.rrect(dx, dy, s, s / 2.0, 11.0, WHITE, a * 0.10);
    ic(c, kind_glyph(&it.name), "", dx + s / 2.0, dy + s / 2.0, 18.0, WHITE, a);
    // the name (a dot before it: not opened yet), then its size or how long it has sat unused
    let recording = it.recording_label();
    let size = if recording.is_some() { 9.5 } else { 11.0 };
    let name = c.fit(recording.as_deref().unwrap_or(&it.name), size, cw - if it.unseen() { 17. } else { 10. });
    let nw = c.text_width(&name, size);
    let ny = dy + s + 11.0;
    if it.unseen() {
        c.circle(cx0 + cw / 2.0 - nw / 2.0 - 7.0, ny, 3.0, cx.accent, a);
    }
    c.text(&name, cx0 + cw / 2.0, ny, size, 0.5, 0.5, WHITE, a * 0.9);
    let (sub, sc, sa) = if it.copying {
        (tr("Copying…", "Đang chép…").to_string(), WHITE, 0.4)
    } else if it.old(now) {
        (format!("{} {}", it.idle_days(now), tr("days unused", "ngày chưa dùng")), [255, 159, 10], 0.8)
    } else {
        (size_text(it.size), WHITE, 0.4)
    };
    let sub = c.fit(&sub, 9.5, cw - 8.0);
    c.text(&sub, cx0 + cw / 2.0, ny + 14.0, 9.5, 0.5, 0.5, sc, a * sa);
    if it.copying { return; }
    let mid = cy0 + ch - 16.;
    if cx.shelf_selection.is_some() {
        hits.add(cx0, cy0, cw, ch, Hit::ShelfToggle(id));
        let mx = cx0 + cw/2.;
        c.circle(mx, mid, 9., if selected { cx.accent } else { WHITE }, a*if selected { 1. } else { 0.25 });
        if selected {
            ic(c, IC_CHECK, "✓", mx, mid, 10., BLACK, a);
        } else {
            c.circle(mx, mid, 7.5, [43,44,50], a);
        }
        return;
    }
    hits.add(cx0, cy0, cw, ch, Hit::Shelf(id));
    let open = Hit::ShelfOpen(id);
    let folder = Hit::ShelfFolder(id);
    let left = cx0+6.;
    let bw = cw-38.;
    c.rrect(left, mid-10., bw, 20., 7., cx.accent, a*mix(0.13,0.28,cx.hv(open)));
    let label = tr("Open","Mở");
    if c.text_width(label,11.)+3. <= bw {
        home::bold(c, label, left+bw/2., mid, 11., 0.5, 0.5, cx.accent, a);
    } else {
        ic(c, '\u{E8A7}', "↗", left+bw/2., mid, 10., cx.accent, a);
    }
    hits.add(left,mid-11.,bw,22.,open);
    let fx = cx0+cw-17.;
    c.rrect(fx-11.,mid-10.,22.,20.,7.,WHITE,a*mix(0.09,0.21,cx.hv(folder)));
    ic(c, IC_FOLDER, "F", fx, mid, 11., WHITE, a*0.9);
    hits.add(fx-11.,mid-11.,22.,22.,folder);
    delete_button(c, cx, (cx0 + cw - 12., cy0 + 12.), Hit::ShelfDel(id), a, hits);
    if !hov {
        return;
    }
    // send it to the phone, top-left (none connected yet: the Phone tab shows how)
    let (px, py) = (cx0 + 11.0, cy0 + 11.0);
    let ph = cx.hover == Some(Hit::ShelfPhone(id));
    c.circle(px, py, 8.5, [10, 132, 255], a * if ph { 1.0 } else { 0.85 });
    ic(c, IC_PHONE, "P", px, py, 8.0, WHITE, a);
    hits.add(px - 10.0, py - 10.0, 20.0, 20.0, Hit::ShelfPhone(id));
    // look inside: bottom-right of the glyph square
    let (vx, vy) = (dx + s + 2.0, dy + s - 2.0);
    let vh = cx.hover == Some(Hit::ShelfView(id));
    c.circle(vx, vy, 9.5, [70, 70, 76], a);
    if vh {
        c.circle(vx, vy, 9.5, WHITE, a * 0.18);
    }
    ic(c, IC_VIEW, "o", vx, vy, 9.5, WHITE, a);
    hits.add(vx - 11.0, vy - 11.0, 22.0, 22.0, Hit::ShelfView(id));
    // an image, a video, music or a PDF: convert it (over the glyph)
    if crate::convert::is_image(&it.path) || crate::convert::is_media(&it.path) || crate::convert::is_pdf(&it.path) {
        let (bx, by) = (dx + s / 2.0, dy + s / 2.0);
        let lit = cx.hover == Some(Hit::ShelfConvert(id));
        c.rrect(bx - 20.0, by - 10.0, 40.0, 20.0, 10.0, [28, 28, 32], a * if lit { 1.0 } else { 0.88 });
        c.text(tr("Convert", "Đổi"), bx, by, 11.0, 0.5, 0.5, WHITE, a);
        hits.add(bx - 22.0, by - 12.0, 44.0, 24.0, Hit::ShelfConvert(id));
    }
}

/// A shelf tile's height (with the gap under it).
const SHELF_TILE: f32 = 120.0;
/// Files a shelf row holds.
const SHELF_COLS: usize = 5;

/// The glyph for a file's kind on its tile.
fn kind_glyph(name: &str) -> char {
    if !name.contains('.') {
        return IC_FOLDER;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => IC_IMAGE,
        "mp4" | "mkv" | "mov" | "avi" | "webm" => '\u{E8B2}',
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" => '\u{EC4F}',
        "xls" | "xlsx" | "csv" => '\u{E80A}',
        "zip" | "rar" | "7z" => '\u{E7B8}',
        "exe" | "msi" => '\u{E756}',
        _ => '\u{E8A5}',
    }
}

fn ext_color(name: &str) -> Rgb {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => [255, 149, 0],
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
    // a click: a soft press-and-spring, smaller than an icon bump
    let k = 1.0 + (bump(cx, hit) - 1.0) * 0.3;
    let (bw, bh) = (w * k, h * k);
    c.rrect(x + (w - bw) / 2.0, y + (h - bh) / 2.0, bw, bh, bh / 2.0, bg, a * al);
    c.text(label, x + w / 2.0, y + h / 2.0, 13.0 * k, 0.5, 0.5, fg, a);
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

// Snap the origin as well as each module to device pixels, with four clear modules on each edge.
fn pairing_code(c: &mut Canvas, bits: &[bool], n: usize, x: f32, y: f32, side: f32, a: f32) {
    if n == 0 || side <= 0. { return; }
    let scale = c.scale;
    let cell = (side * scale / (n + 8) as f32).floor().max(1.);
    let offset = (side * scale - n as f32 * cell) / 2.;
    let left = (x * scale + offset).round();
    let top = (y * scale + offset).round();
    c.rrect(x, y, side, side, 8., QR_LIGHT, a);
    for (i, &dark) in bits.iter().enumerate() {
        if dark {
            let px = left + (i % n) as f32 * cell;
            let py = top + (i / n) as f32 * cell;
            c.rect(px / scale, py / scale, cell / scale, cell / scale, QR_DARK, a);
        }
    }
}

#[cfg(test)]
#[test]
fn pairing_code_preview() {
    let Some(dir) = std::env::var_os("MIG_QR_TEST_DIR") else { return };
    let url = format!("{}/r/{}/?k={}&l=192.168.100.100:8765", crate::relay::SHARED, "a".repeat(24), "b".repeat(24));
    let (bits, n) = remote::qr(&url);
    assert!(n > 0);
    for scale in [1., 1.15, 1.25, 1.5, 1.75, 2.] {
        for side in [150., 268.] {
            let mut c = Canvas::new(side + 24., side + 24., scale);
            c.rect(0., 0., side + 24., side + 24., BLACK, 1.);
            pairing_code(&mut c, &bits, n, 11.37, 12.65, side, 1.);
            c.pm.save_png(std::path::Path::new(&dir).join(format!("qr-{side}-{scale}.png"))).unwrap();
        }
    }
}

fn phone_on(c: &mut Canvas, cx: &Ctx, info: &remote::Info, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.phone_zoom {
        let side = (h - 26.).min(w).max(1.);
        let left = x + (w - side) / 2.;
        pairing_code(c, &info.qr, info.qr_size, left, y, side, a);
        let hint = if crate::relay::enabled() {
            tr("Scan with mig on 4G · Click to shrink", "Dùng mig quét qua 4G · Bấm để thu nhỏ")
        } else {
            tr("LAN only · Click to shrink", "Chỉ cùng mạng nội bộ · Bấm để thu nhỏ")
        };
        c.text(hint, x + w / 2., y + side + 13., 11.5, 0.5, 0.5, WHITE, a * 0.84);
        hits.add(x, y, w, h, Hit::PhoneZoom);
        return;
    }
    let card = 150.0;
    pairing_code(c, &info.qr, info.qr_size, x, y + 2., card, a);
    hits.add(x, y, card, card + 2., Hit::PhoneZoom);
    // beside the code: what to do, and whether a phone is there
    let tx = x + card + 16.0;
    let tw = w - card - 16.0;
    let title = c.fit(tr("Scan to connect", "Quét để kết nối"), 15.0, tw);
    c.text(&title, tx, y + 14.0, 15.0, 0.0, 0.5, WHITE, a);
    let how = c.fit(tr("Click QR to enlarge", "Bấm QR để phóng to"), 12.0, tw);
    hits.add(tx, y + 20., tw, 26., Hit::PhoneZoom);
    c.text(&how, tx, y + 33.0, 12.0, 0.0, 0.5, WHITE, a * 0.55);
    let (dot, txt) = if cx.clients > 0 {
        (GREEN, tr("Remote connected", "Đã kết nối điều khiển"))
    } else if crate::relay::online() {
        (GREEN, tr("Ready for files", "Sẵn sàng gửi nhận tệp"))
    } else if !info.lan.starts_with("127.") {
        (GREEN, tr("LAN ready", "Sẵn sàng trong mạng nội bộ"))
    } else {
        (MIC_ORANGE, tr("Waiting for network", "Đang chờ mạng"))
    };
    let (sy, sh) = (y + 52.0, 26.0);
    let status = if let Some(level) = remote::battery().filter(|_| cx.clients > 0) {
        format!("{} · {level}%", tr("Connected","Đã nối"))
    } else { txt.to_owned() };
    let txt = c.fit(&status, 12.0, tw - 30.0);
    let sw = c.text_width(&txt, 12.0) + 32.0;
    c.rrect(tx, sy, sw.min(tw), sh, sh / 2.0, WHITE, a * 0.07);
    c.circle(tx + 13.0, sy + sh / 2.0, 4.0, dot, a);
    c.text(&txt, tx + 23.0, sy + sh / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.9);
    // no Wi-Fi address found: only "Over the internet" can reach this computer
    let lan = if info.lan.starts_with("127.") { tr("No local address", "Chưa có địa chỉ mạng nội bộ") } else { info.lan.as_str() };
    let host = c.fit(lan, 11.0, tw);
    c.text(&host, tx, y + 92.0, 11.0, 0.0, 0.5, WHITE, a * 0.42);
    let _ = CAM_GREEN;
    let bw = (tw - 8.0) / 2.0;
    button(c, cx, tr("New code", "Mã mới"), tx, y + card - 34.0, bw, 34.0, Hit::PhoneKey, false, a, hits);
    button(c, cx, tr("Turn off", "Tắt"), tx + bw + 8.0, y + card - 34.0, bw, 34.0, Hit::Phone, false, a, hits);

    // two settings on one card
    let top = (y + card + 12.0).min(y + h - 2.0 * 44.0);
    phone_prefs(c, cx, (x, top, w), a, hits);
}

/// The phone's two settings on one card: over the internet, and asking before taking files.
fn phone_prefs(c: &mut Canvas, cx: &Ctx, (x, top, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let rh = 44.0;
    card_rows(c, x, top, w, &[rh, rh], a);
    // over the internet, through the shared relay (or your own)
    let (on, online) = (crate::relay::enabled(), crate::relay::online());
    let (state, scol) = match (on, online) {
        (false, _) => (tr("off · local network only", "tắt · chỉ dùng mạng nội bộ"), None),
        (true, _) if cx.phone.is_none() => (tr("Enable Phone remote first", "Bật điều khiển điện thoại trước"), Some(MIC_ORANGE)),
        (true, true) => (tr("Connected · 4G ready", "Đã kết nối · sẵn sàng cho 4G"), Some(GREEN)),
        (true, false) => (tr("Connecting to relay…", "Đang kết nối máy chủ…"), Some(MIC_ORANGE)),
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
    hits.add(x,top+rh,w,rh,Hit::Set(Setting::PhoneAsk));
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

/// The translator's languages: Google's code, English and Vietnamese names. The first,
/// detecting, is only a source.
pub const TR_LANGS: [(&str, &str, &str); 9] = [
    ("auto", "Detect language", "Tự nhận ngôn ngữ"),
    ("vi", "Vietnamese", "Tiếng Việt"),
    ("en", "English", "Tiếng Anh"),
    ("zh-CN", "Chinese", "Tiếng Trung"),
    ("ja", "Japanese", "Tiếng Nhật"),
    ("ko", "Korean", "Tiếng Hàn"),
    ("fr", "French", "Tiếng Pháp"),
    ("th", "Thai", "Tiếng Thái"),
    ("de", "German", "Tiếng Đức"),
];

/// A language's name from its code ("en" -> English), or the code itself.
fn lang_name(code: &str) -> String {
    TR_LANGS.iter().find(|l| l.0 == code).map_or_else(|| code.to_uppercase(), |l| tr(l.1, l.2).to_string())
}

/// `s` wrapped to `w`, its own line breaks kept (blank lines too), at most `max` lines.
fn wrap_lines(c: &Canvas, s: &str, px: f32, w: f32, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        if para.trim().is_empty() {
            out.push(String::new());
        } else {
            out.extend(wrap(c, para, px, w, max));
        }
    }
    if out.len() > max {
        out.truncate(max);
        if let Some(last) = out.last_mut() {
            *last = c.fit(&format!("{last} …"), px, w);
        }
    }
    out
}


/// What the translator shows (main's state).
pub struct TrView<'a> {
    pub edit: &'a crate::textbox::TextBox,
    pub out: &'a str,
    /// the language detected
    pub from: &'a str,
    /// source and target, indices into TR_LANGS
    pub sl: usize,
    pub tl: usize,
    /// translating now
    pub busy: bool,
    /// a language list open: the source's (true) or the target's
    pub pick: Option<bool>,
}

/// The typed text in lines of width `w`, every character kept where it is: (first character's
/// index, the line, where each of its carets sits from the line's left: n + 1 of them). A line
/// break ends a line; a word that does not fit moves down. Each letter is measured once.
fn editor(c:&mut Canvas,cx:&Ctx,edit:&crate::textbox::TextBox,(x,by,bw):(f32,f32,f32),max:usize,focus:bool,a:f32,hits:&mut Hits){
    let (px,lead,pad)=(13.5,19.0,12.0);
    let text=&edit.text;
    if text.is_empty() {
        c.text(tr("Type or paste text", "Nhập hoặc dán chữ"), x + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.4);
    }
    // Reuse line breaks and caret positions while a tab animates or the cursor blinks.
    type Layout=std::rc::Rc<Vec<(usize,String,Vec<f32>)>>;
    thread_local!{static LAST:std::cell::RefCell<Option<(String,f32,f32,Layout)>>=const{std::cell::RefCell::new(None)};}
    let lines=LAST.with(|cell|{
        let mut cached=cell.borrow_mut();
        if let Some((value,width,scale,rows))=&*cached {
            if value==text && *width==bw && *scale==c.scale{return rows.clone()}
        }
        let rows=std::rc::Rc::new(edit_lines(c,text,px,bw-2.0*pad-18.0));
        *cached=Some((text.clone(),bw,c.scale,rows.clone()));
        rows
    });
    // keep the caret's line in view
    let caret = edit.caret;
    let cl = lines.iter().rposition(|(s, _, _)| *s <= caret).unwrap_or(0);
    let first = cl.saturating_sub(max - 1);
    let sel = edit.sel();
    for (row, (start, line, xs)) in lines.iter().enumerate().skip(first).take(max) {
        let ly = by + pad + 9.0 + (row - first) as f32 * lead;
        let n = xs.len() - 1;
        let x_at = |_: &Canvas, k: usize| x + pad + xs[k.min(n)];
        if let Some((s0, s1)) = sel {
            let (a0, a1) = (s0.max(*start), s1.min(start + n));
            if a0 < a1 || (s0 <= *start && s1 > start + n) {
                let (l, r) = (x_at(c, a0.saturating_sub(*start)), x_at(c, a1.max(*start) - start));
                c.rrect(l, ly - 9.0, (r - l).max(4.0), 18.0, 3.0, cx.accent, a * 0.4);
            }
        }
        c.text(line, x + pad, ly, px, 0.0, 0.5, WHITE, a);
        // a click between two letters puts the caret there
        let mut prev = x;
        for k in 0..=n {
            let here = x_at(c, k);
            let next = if k < n { (here + x_at(c, k + 1)) / 2.0 } else { x + bw };
            hits.add(prev, ly - lead / 2.0, next - prev, lead, Hit::TrAt(start + k));
            prev = next;
        }
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink && row == cl && sel.is_none() {
            c.rrect(x_at(c, caret - start) + 0.5, ly - 9.0, 1.6, 18.0, 0.8, WHITE, a * 0.9);
        }
    }
}

fn edit_lines(c: &Canvas, s: &str, px: f32, w: f32) -> Vec<(usize, String, Vec<f32>)> {
    let mut out = Vec::new();
    let mut at = 0;
    for para in s.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        let widths: Vec<f32> = chars.iter().map(|ch| c.text_width(ch.encode_utf8(&mut [0; 4]), px)).collect();
        let mut i = 0;
        loop {
            // as many characters as fit, then back to the last space
            let (mut j, mut run) = (i, 0.0);
            while j < chars.len() && run + widths[j] <= w {
                run += widths[j];
                j += 1;
            }
            if j < chars.len() {
                if let Some(sp) = (i + 1..j).rev().find(|&k| chars[k] == ' ') {
                    j = sp + 1;
                }
                j = j.max(i + 1);
            }
            let mut xs = vec![0.0];
            for k in i..j {
                xs.push(xs[xs.len() - 1] + widths[k]);
            }
            out.push((at + i, chars[i..j].iter().collect(), xs));
            i = j;
            if i >= chars.len() {
                break;
            }
        }
        at += chars.len() + 1;
    }
    out
}

/// Like Google Translate: the languages (each opens a list to choose from, swapped between),
/// the typed text on the left (a real field: caret, selection, Ctrl+A/C/X/V/Z; it translates
/// once typing pauses), the translation on the right.
fn translator(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let t = &cx.tr;
    let (text, out, from) = (t.edit.text.as_str(), t.out, t.from);
    let focus = cx.ask.2;
    let y = y + 2.0;
    // languages: source ⇄ target
    let (lh, gap, sw) = (34.0, 8.0, 34.0);
    let lw = (w - sw - 2.0 * gap) / 2.0;
    let chip_x = |src: bool| if src { x } else { x + lw + sw + 2.0 * gap };
    for src in [true, false] {
        let lx = chip_x(src);
        let hit = Hit::TrLang(src);
        let open = t.pick == Some(src);
        c.rrect(lx, y, lw, lh, lh / 2.0, WHITE, a * if open { 0.18 } else { mix(0.08, 0.15, cx.hv(hit)) });
        let idx = (if src { t.sl } else { t.tl }).min(TR_LANGS.len() - 1);
        let mut name = tr(TR_LANGS[idx].1, TR_LANGS[idx].2).to_string();
        // detecting: what was found
        if src && idx == 0 && !from.is_empty() && !out.is_empty() {
            name = format!("{} · {}", lang_name(from), tr("detected", "tự nhận"));
        }
        let name = c.fit(&name, 12.5, lw - 34.0);
        c.text(&name, lx + lw / 2.0 - 6.0, y + lh / 2.0, 12.5, 0.5, 0.5, WHITE, a * 0.92);
        ic(c, if open { '\u{E70E}' } else { '\u{E70D}' }, "v", lx + lw - 16.0, y + lh / 2.0, 9.0, WHITE, a * 0.6);
        hits.add(lx, y, lw, lh, hit);
    }
    let sx = x + lw + gap;
    c.circle(sx + sw / 2.0, y + lh / 2.0, sw / 2.0, cx.accent, a * mix(0.2, 0.36, cx.hv(Hit::TrSwap)));
    ic(c, '\u{E8AB}', "<>", sx + sw / 2.0, y + lh / 2.0, 13.0, cx.accent, a);
    hits.add(sx, y, sw, lh, Hit::TrSwap);

    // the two boxes
    let by = y + lh + 10.0;
    let bh = (h - (by - y) - 6.0).clamp(90.0, 260.0);
    let bw = (w - gap) / 2.0;
    let (px, lead, pad) = (13.5, 19.0, 12.0);
    let max = ((bh - 2.0 * pad - 22.0) / lead).floor().max(1.0) as usize;
    // left: the field
    c.rrect(x, by, bw, bh, 14.0, WHITE, a * if focus { 0.13 } else { mix(0.07, 0.1, cx.hv(Hit::AskField)) });
    hits.add(x, by, bw, bh, Hit::AskField);
    editor(c,cx,t.edit,(x,by,bw),max,focus,a,hits);
    if !text.is_empty() {
        let (cxp, cyp) = (x + bw - 16.0, by + 16.0);
        c.circle(cxp, cyp, 10.0, WHITE, a * mix(0.0, 0.14, cx.hv(Hit::TrClear)));
        c.text("×", cxp, cyp - 0.5, 15.0, 0.5, 0.5, WHITE, a * 0.7);
        hits.add(cxp - 12.0, cyp - 12.0, 24.0, 24.0, Hit::TrClear);
    }
    let count = format!("{} / {}", text.chars().count(), crate::ask::TRANSLATE_CHARS);
    c.text(&count, x + pad, by + bh - 14.0, 10.5, 0.0, 0.5, WHITE, a * 0.38);
    // right: the translation
    let rx = x + bw + gap;
    c.rrect(rx, by, bw, bh, 14.0, cx.accent, a * 0.1);
    if t.busy && out.is_empty() {
        c.text(tr("Translating…", "Đang dịch…"), rx + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.5);
    } else if out.is_empty() {
        c.text(tr("Translation", "Bản dịch"), rx + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.3);
    }
    for (i, l) in wrap_lines(c, out, px, bw - 2.0 * pad, max).iter().enumerate() {
        c.text(l, rx + pad, by + pad + 9.0 + i as f32 * lead, px, 0.0, 0.5, WHITE, a * if t.busy { 0.55 } else { 1.0 });
    }
    if !out.is_empty() {
        let hit = Hit::TrCopy;
        let name = tr("Copy", "Chép");
        let cw = c.text_width(name, 11.5) + 34.0;
        let (cxp, cyp) = (rx + bw - cw - 8.0, by + bh - 32.0);
        c.rrect(cxp, cyp, cw, 24.0, 12.0, cx.accent, a * mix(0.22, 0.4, cx.hv(hit)));
        ic(c, '\u{E8C8}', "C", cxp + 14.0, cyp + 12.0, 11.0, WHITE, a * 0.9);
        c.text(name, cxp + 24.0, cyp + 12.0, 11.5, 0.0, 0.5, WHITE, a * 0.95);
        hits.add(cxp, cyp, cw, 24.0, hit);
    }
    c.text("Google", rx + pad, by + bh - 14.0, 10.5, 0.0, 0.5, WHITE, a * 0.32);

    // an open language list, over the boxes: every language in a grid, the chosen one lit
    if let Some(src) = t.pick {
        hits.add(-4000.0, -4000.0, 9000.0, 9000.0, Hit::TrPickClose);
        let langs: Vec<usize> = (if src { 0 } else { 1 }..TR_LANGS.len()).collect();
        let chosen = if src { t.sl } else { t.tl };
        let (cols, ih) = (3usize, 32.0);
        let rows = langs.len().div_ceil(cols);
        let (mx, my, mw) = (x, by - 4.0, w);
        let mh = rows as f32 * ih + 12.0;
        for (grow, al) in [(10.0, 0.05), (6.0, 0.08), (3.0, 0.12)] {
            c.rrect(mx - grow, my - grow + 4.0, mw + 2.0 * grow, mh + 2.0 * grow, 14.0 + grow, BLACK, a * al);
        }
        c.rrect(mx - 1.0, my - 1.0, mw + 2.0, mh + 2.0, 15.0, WHITE, a * 0.14);
        c.rrect(mx, my, mw, mh, 14.0, crate::theme::BASE_BG, a);
        c.rrect(mx, my, mw, mh, 14.0, WHITE, a * 0.07);
        hits.add(mx, my, mw, mh, Hit::TrPickNone);
        let iw = (mw - 12.0) / cols as f32;
        for (k, &i) in langs.iter().enumerate() {
            let (ix, iy) = (mx + 6.0 + (k % cols) as f32 * iw, my + 6.0 + (k / cols) as f32 * ih);
            let hit = Hit::TrPick(i);
            let on = i == chosen;
            let hv = cx.hv(hit);
            if on || hv > 0.0 {
                c.rrect(ix + 2.0, iy + 2.0, iw - 4.0, ih - 4.0, 9.0, if on { cx.accent } else { WHITE }, a * if on { 0.3 } else { 0.08 * hv });
            }
            c.text(tr(TR_LANGS[i].1, TR_LANGS[i].2), ix + 14.0, iy + ih / 2.0, 12.5, 0.0, 0.5, WHITE, a * if on { 1.0 } else { 0.85 });
            if on {
                ic(c, IC_CHECK, "*", ix + iw - 16.0, iy + ih / 2.0, 11.0, WHITE, a * 0.9);
            }
            hits.add(ix, iy, iw, ih, hit);
        }
    }
}
fn ask_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if desk::draw(c,cx,(x,y,w,_h),a,hits){return}
    let y=y+34.0;
    let (text, answer, focus) = cx.ask;
    // the input box
    let (fh, fy) = (40.0, y + 2.0);
    let hov = cx.hv(Hit::AskField);
    c.rrect(x, fy, w, fh, fh / 2.0, WHITE, a * if focus { 0.16 } else { mix(0.08, 0.12, hov) });
    ic(c, IC_SEARCH, "?", x + 22.0, fy + fh / 2.0, 14.0, WHITE, a * 0.6);
    let tx = x + 42.0;
    if text.is_empty() && !focus {
        c.text(tr("Apps, 12*7, / for tools…", "Tìm app, 12*7, gõ / để xem lệnh…"), tx, fy + fh / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.45);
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

    if text.is_empty(){
        if let Some(job)=crate::transfer::status(){
            let top=fy+fh+14.;
            c.rrect(x,top,w,136.,14.,WHITE,a*0.07);
            let label=c.fit(&job.name,14.,w-94.);
            c.text(&label,x+14.,top+20.,14.,0.,0.5,WHITE,a);
            let pct=job.pct.map_or_else(||"…".into(),|v|format!("{:.0}%",v*100.));
            c.text(&pct,x+w-14.,top+20.,14.,1.,0.5,cx.accent,a);
            let detail=if job.cancel{tr("Cancelling…","Đang huỷ…")}else if job.confirm{tr("Cancel this download?","Huỷ tải tệp này?")}else if job.paused{tr("Paused","Đã tạm dừng")}else{&job.detail};
            let detail=c.fit(detail,12.,w-28.);
            c.text(&detail,x+14.,top+46.,12.,0.,0.5,WHITE,a*0.78);
            c.rrect(x+14.,top+67.,w-28.,4.,2.,WHITE,0.14*a);
            if let Some(f)=job.pct{c.rrect(x+14.,top+67.,(w-28.)*f.clamp(0.,1.),4.,2.,cx.accent,a);}
            let pause=if job.confirm{tr("Back","Quay lại")}else if job.paused{tr("Resume","Tiếp tục")}else{tr("Pause","Tạm dừng")};
            let stop=if job.confirm{tr("Confirm cancel","Xác nhận huỷ")}else{tr("Cancel","Huỷ tải")};
            button(c,cx,pause,x+14.,top+87.,w/2.-18.,33.,Hit::Transfer(false),true,a,hits);
            button(c,cx,stop,x+w/2.+4.,top+87.,w/2.-18.,33.,Hit::Transfer(true),false,a,hits);
            return
        }
    }
    if answer.is_empty() && !text.starts_with('/') {
        let apps=crate::actions::find(text.strip_prefix('>').unwrap_or(text));
        if !apps.is_empty(){
            let mut top=fy+fh+12.;
            caption(c,tr("Click to launch · >name + Enter","Bấm để mở · >tên app + Enter"),x,top,a);
            top+=18.;
            for (id,name) in apps{
                let label=c.fit(name,13.,w-24.);
                button(c,cx,&label,x,top,w,32.,Hit::StartApp(id),false,a,hits);
                top+=37.;
            }
            return
        }
    }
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
    if ny+12.0>y+_h-34.0{return}
    caption(c, tr("Anything else: Enter searches the web", "Câu khác: Enter để tìm trên web"), x, ny, a);
    let hk = cx.hotkeys[crate::keys::HK_ASK];
    if hk.vk != 0 && ny+31.0 < y+_h-34.0 {
        ny += 18.0;
        caption(c, &format!("{} {}", tr("From anywhere:", "Mở từ bất cứ đâu:"), crate::keys::name(hk)), x, ny, a);
    }
}

/// Questions the Ask tab offers to try (main asks the one tapped).
pub fn ask_examples() -> [&'static str; 8] {
    [
        tr("what time", "mấy giờ"),
        "/download",
        "12*7",
        tr("15% of 200", "15% của 200"),
        tr("100 usd to vnd", "100 usd sang vnd"),
        tr("5 km to miles", "5 km sang dặm"),
        tr("translate hello", "dịch hello"),
        tr("speed test", "đo mạng"),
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
const ROW_H: f32 = 46.0;
/// how far labels and controls sit in from a card's sides
const IN: f32 = 12.0;
/// space between two cards
const GAP: f32 = 8.0;
const IC_CHECK: char = '\u{E73E}';
const IC_DOWN: char = '\u{E70D}';
const IC_UP: char = '\u{E70E}';

/// Rows `heights` tall from `y`: each its own rounded tile, a few px apart.
fn card(c: &mut Canvas, x: f32, y: f32, w: f32, heights: &[f32], a: f32) {
    let mut ry = y;
    for rh in heights {
        c.rrect(x, ry + 2.0, w, rh - 4.0, 7.0, WHITE, a * 0.055);
        ry += rh;
    }
}

/// The line of help under a row's name, if it has one.
fn row_hint(label: &str) -> Option<&'static str> {
    const HINTS: &[(&str, &str, &str, &str)] = &[
        ("Language", "Ngôn ngữ", "The words in mig's menus", "Chữ trong các bảng của mig"),
        ("Open by", "Mở bằng", "How the island opens and tabs switch", "Cách mở island và đổi tab"),
        ("Position", "Vị trí", "At the top of the screen or on the taskbar", "Ở mép trên màn hình hay trên taskbar"),
        ("Placed at", "Đặt ở", "Where along that edge", "Chỗ nằm dọc theo cạnh đó"),
        ("Notifications", "Thông báo", "What the island shows when an app notifies", "Island hiện gì khi app gửi thông báo"),
        ("Island & settings", "Island và Cài đặt", "Taskbar glass depends on Windows support", "Kính mờ trên taskbar tùy phiên bản Windows"),
        ("Glass strength", "Độ đậm kính mờ", "Low: the desktop glows through. High: the panel's color covers it", "Thấp: màn hình sau lộ ra rực rỡ. Cao: màu bảng phủ kín hơn"),
        ("Settings size", "Cỡ bảng Cài đặt", "How big this window is", "Cỡ của cửa sổ này"),
        ("Update automatically", "Tự cập nhật", "Installs when idle, then reopens mig", "Cài khi máy rảnh, sau đó mở lại mig"),
        ("Start with Windows", "Mở cùng Windows", "Open mig when you sign in", "Mở mig khi bạn đăng nhập"),
        ("Over windowed games", "Hiện trên game cửa sổ", "Stay on top of games in a window", "Vẫn hiện trên game chạy dạng cửa sổ"),
        ("Dynamic in full screen", "Dynamic khi toàn màn hình", "Still pop up for music and calls in full screen", "Vẫn hiện nhạc, cuộc gọi khi toàn màn hình"),
        ("Shrink when not in use", "Tự thu nhỏ khi không dùng", "Just two little eyes; point at it to bring it back", "Chỉ còn đôi mắt nhỏ, chỉ chuột vào là hiện lại"),
        ("Thin line in full screen & browsers", "Vạch nhỏ khi toàn màn hình, lướt web", "A tiny line at the edge; the cursor on it opens it", "Thu thành vạch nhỏ, rê chuột lên là mở xuống"),
        ("Thin line over games too", "Vạch nhỏ cả khi chơi game", "A full-screen game leaves a line too; it opens only while the cursor shows", "Game toàn màn hình cũng thu thành vạch; chỉ mở khi đang thấy chuột"),
        ("Thin line for", "Vạch nhỏ cho app", "Click an app to turn the line off for it", "Bấm vào app để tắt vạch nhỏ cho app đó"),
        ("Visible in captures", "Hiện trong ảnh chụp", "Screenshots and recordings show the island", "Ảnh chụp và video quay có island"),
        ("Lock position", "Khoá vị trí", "The island can't be dragged", "Không kéo island đi được"),
        ("Reopen after a crash", "Tự mở lại khi lỗi", "Starts again by itself if it stops", "Tự chạy lại nếu bị tắt đột ngột"),
        ("Run as administrator", "Chạy quyền admin", "Works over apps that run as admin", "Dùng được trên app chạy quyền admin"),
        ("Suggest features", "Gợi ý tính năng", "Now and then, a tip about what mig can do", "Thỉnh thoảng gợi ý tính năng của mig"),
        ("Shelf reminders", "Nhắc file trong Kệ", "Reminds you of files left on the shelf", "Nhắc file còn để trong Kệ"),
        ("Theme", "Chủ đề", "The colors of the island and this window", "Màu của island và cửa sổ này"),
        ("Accent", "Màu nhấn", "Switches, bars and highlights", "Công tắc, thanh và điểm nhấn"),
        ("Size", "Kích thước", "How big the island is", "Island to hay nhỏ"),
        ("Shape", "Kiểu dáng", "The island's corners and outline", "Góc và viền của island"),
        ("Vinyl record","Đĩa Vinyl","Album art spins during playback","Ảnh bìa xoay khi phát, dừng khi tạm dừng"),
        ("Slide on track change","Trượt khi chuyển bài","Slide the cover left or right","Bìa trượt theo hướng chuyển bài"),
        ("Music effect", "Hiệu ứng nhạc", "Follows playback", "Chuyển động theo nhạc"),
        ("Tab bar", "Thanh tab", "The row of tabs at the top of the panel", "Hàng tab ở đầu bảng"),
        ("Style", "Kiểu mắt", "How the eyes are drawn", "Kiểu vẽ đôi mắt"),
        ("Personality", "Tính cách", "How lively the eyes are", "Mắt lanh lợi hay điềm tĩnh"),
        ("Blink speed", "Tốc độ chớp mắt", "How fast the eyes close and reopen", "Thời gian nhắm và mở mắt"),
        ("Bounce to the bass", "Nhún theo nhịp bass", "For lyrics, enable Eyes under Music", "Khi có lời hát, bật Mắt trong mục Nhạc"),
        ("Area", "Vùng quay", "The whole screen or a part of it", "Cả màn hình hay một vùng"),
        ("Frame rate", "Khung hình", "Smoother video, bigger files", "Mượt hơn thì file nặng hơn"),
        ("Computer sound", "Tiếng máy", "Record what the computer plays", "Thu âm thanh máy đang phát"),
        ("Microphone", "Mic", "Record your voice too", "Thu cả giọng bạn"),
        ("Show the song on Discord", "Hiện bài đang nghe lên Discord", "Your Discord status shows what plays", "Trạng thái Discord hiện bài đang phát"),
        ("Music apps only", "Chỉ app nghe nhạc", "Turn off to show TikTok and browser videos", "Tắt để hiện TikTok và video trong trình duyệt"),
        ("Album art", "Ảnh bìa", "The cover of what plays", "Ảnh bìa của bài đang phát"),
        ("Music wave", "Sóng nhạc", "Water along the edge", "Sóng nước dọc viền island"),
        ("Background", "Nền", "Behind the player", "Phía sau trình phát"),
        ("Phone remote", "Điều khiển bằng điện thoại", "Music, volume, files and the clipboard", "Nhạc, âm lượng, file và clipboard"),
        ("Warn on high ping", "Báo khi ping cao", "The island tells you when the network lags", "Island báo khi mạng bị lag"),
        ("Ping to", "Ping tới", "Where the ping widget measures", "Nơi widget ping đo tới"),
        ("Water a day", "Uống nước mỗi ngày", "Your goal, in glasses", "Mục tiêu, tính bằng cốc"),
    ];
    HINTS.iter().find(|h| label == h.0 || label == h.1).map(|h| if i18n::is_vi() { h.3 } else { h.2 })
}

/// How wide a row's name and its help line are (to keep the controls clear of them).
fn label_w(c: &Canvas, label: &str) -> f32 {
    let hint = row_hint(label).map_or(0.0, |h| c.text_width(h, 11.5).min(HINT_W));
    c.text_width(label, 13.5).max(hint)
}

/// The widest a help line under a row's name gets.
const HINT_W: f32 = 270.0;

fn row_label(c: &mut Canvas, text: &str, x: f32, ry: f32, a: f32) {
    let mid = ry + ROW_H / 2.0;
    match row_hint(text) {
        Some(h) => {
            c.text(text, x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
            let h = c.fit(h, 11.5, HINT_W);
            c.text(&h, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
        }
        None => c.text(text, x + IN + 4.0, mid, 13.5, 0.0, 0.5, WHITE, a * 0.95),
    }
}

/// A small title above a card.
fn caption(c: &mut Canvas, text: &str, x: f32, y: f32, a: f32) {
    home::bold(c, text, x + 2.0, y + 5.0, 12.5, 0.0, 0.5, WHITE, a * 0.75);
}

/// The soft highlight of a row under the cursor.
fn row_hover(c: &mut Canvas, x: f32, ry: f32, w: f32, h: f32, k: f32, a: f32) {
    if k > 0.0 {
        c.rrect(x, ry + 2.0, w, h - 4.0, 7.0, WHITE, a * 0.04 * k);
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
    if BUTTONS.with(|b| b.get()) {
        pick_buttons(c, cx, label, (x, ry, w), items, chosen, other, a, hits);
        return None;
    }
    let open = cx.menu == Some(id);
    let hit = Hit::Set(Setting::Menu(id));
    row_hover(c, x, ry, w, ROW_H, if open { 1.0 } else { cx.hv(hit) }, a);
    row_label(c, label, x, ry, a);
    let value = items.iter().find(|i| i.1 == chosen).map_or(other, |i| i.0);
    let (right, mid) = (x + w - IN + 6.0, ry + ROW_H / 2.0);
    // the chosen value on a button, a chevron pointing where the list goes
    let room = w - 2.0 * IN - label_w(c, label) - 44.0;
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

thread_local! {
    /// The settings window shows every choice as buttons, no drop-down lists.
    static BUTTONS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

const IC_PREV: char = '\u{E76B}';
const IC_NEXT: char = '\u{E76C}';

/// A choice row as buttons: every choice side by side when they fit, else ‹ chosen › to step
/// through them.
#[allow(clippy::too_many_arguments)]
fn pick_buttons(c: &mut Canvas, cx: &Ctx, label: &str, (x, ry, w): (f32, f32, f32), items: &[(&str, Setting)], chosen: Setting, other: &str, a: f32, hits: &mut Hits) {
    row_label(c, label, x, ry, a);
    let (right, mid) = (x + w - IN + 6.0, ry + ROW_H / 2.0);
    hits.add(x,ry,w,ROW_H,Hit::Hint(chosen));
    let room = right - (x + IN + label_w(c, label) + 24.0);
    let (px, pad, h, inset) = (12.5, 13.0, 32.0, 3.0);
    let widths: Vec<f32> = items.iter().map(|i| c.text_width(i.0, px) + 2.0 * pad).collect();
    let total = widths.iter().sum::<f32>() + 2.0 * inset;
    let (py, ph) = (mid - h / 2.0 + inset, h - 2.0 * inset);
    let accent = crate::theme::BASE_ACCENT;
    if total <= room {
        let x0 = right - total;
        // a tray with a faint edge
        c.rrect(x0 - 1.0, mid - h / 2.0 - 1.0, total + 2.0, h + 2.0, 7.0, WHITE, a * 0.07);
        c.rrect(x0, mid - h / 2.0, total, h, 6.0, BLACK, a * 0.35);
        let starts: Vec<f32> = widths.iter().scan(x0 + inset, |at, w| {
            let s = *at;
            *at += w;
            Some(s)
        }).collect();
        // under the cursor, then the lit tile sliding to the chosen one (an accent line under
        // its name), then the names
        for (i, (_, set)) in items.iter().enumerate() {
            let hv = cx.hv(Hit::Set(*set));
            if *set != chosen && hv > 0.0 {
                c.rrect(starts[i], py, widths[i], ph, 4.5, WHITE, a * 0.06 * hv);
            }
        }
        let (pos, shown) = pill(mkey("pick", items.first().map(|i| i.1)), items.iter().position(|i| i.1 == chosen));
        if shown > 0.0 {
            let (px0, pw) = along(pos, &starts, &widths);
            c.rrect(px0, py, pw, ph, 4.5, WHITE, a * 0.12 * shown);
            c.rrect(px0 + pw / 2.0 - 8.0, py + ph - 4.5, 16.0, 3.0, 1.5, accent, a * shown);
        }
        for (i, (t, set)) in items.iter().enumerate() {
            let (on, sw, hit) = (*set == chosen, widths[i], Hit::Set(*set));
            let k = chosen_k(pos, i, shown);
            if !on {
                hits.add(starts[i], ry, sw, ROW_H, hit);
            }
            let ty = mid - 1.5 * k;
            if k > 0.5 {
                home::bold(c, t, starts[i] + sw / 2.0, ty, px, 0.5, 0.5, WHITE, a);
            } else {
                c.text(t, starts[i] + sw / 2.0, ty, px, 0.5, 0.5, WHITE, a * mix(0.7, 0.95, cx.hv(hit)));
            }
        }
        return;
    }
    // too many to show at once: step through them
    let n = items.len();
    if n == 0 {
        return;
    }
    let cur = items.iter().position(|i| i.1 == chosen);
    let prev = items[cur.map_or(n - 1, |i| (i + n - 1) % n)].1;
    let next = items[cur.map_or(0, |i| (i + 1) % n)].1;
    let widest = items.iter().map(|i| c.text_width(i.0, 12.0)).fold(c.text_width(other, 12.0), f32::max);
    let bw = 32.0;
    let vw = widest.min(room - 2.0 * bw - 12.0).max(50.0) + 12.0;
    let total = vw + 2.0 * bw;
    let x0 = right - total;
    c.rrect(x0 - 1.0, mid - h / 2.0 - 1.0, total + 2.0, h + 2.0, 7.0, WHITE, a * 0.07);
    c.rrect(x0, mid - h / 2.0, total, h, 6.0, BLACK, a * 0.35);
    for (bx, set, icon, fb) in [(x0, prev, IC_PREV, "<"), (right - bw, next, IC_NEXT, ">")] {
        let hit = Hit::Set(set);
        let hv = cx.hv(hit);
        c.rrect(bx + inset, py, bw - 2.0 * inset, ph, 4.5, WHITE, a * mix(0.06, 0.16, hv));
        ic(c, icon, fb, bx + bw / 2.0, mid, 9.0 * bump(cx, hit), WHITE, a * mix(0.7, 1.0, hv));
        hits.add(bx, ry, bw, ROW_H, hit);

    }
    let value = cur.map_or(other, |i| items[i].0);
    let v = c.fit(value, 12.0, vw - 8.0);
    c.text(&v, x0 + bw + vw / 2.0, mid, 12.0, 0.5, 0.5, WHITE, a * 0.95);
}

/// Choices as buttons (the settings window) or drop-down lists (elsewhere).
pub(crate) fn set_buttons(on: bool) {
    BUTTONS.with(|b| b.set(on));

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

pub(crate) mod hover_help;

// ---------------------------------------------------------------- settings preview



/// The setting a hovered control stands for: a choice in a list or a switch is itself, a row
/// with a list shows what it is set to now.
fn preview_of(cx: &Ctx, hit: Hit) -> Option<Setting> {
    let Hit::Set(s) = hit else { return None };
    Some(match s {
        Setting::Studio(crate::studio::Action::Vinyl | crate::studio::Action::Slide)=>s,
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
            18 => Setting::EyeBlink(0, crate::eyes::speed(0)),
            19 => Setting::EyeBlink(1, crate::eyes::speed(1)),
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
        Setting::Page(_) | Setting::MenuClose | Setting::ControlsReset | Setting::ShowPowerMode | Setting::PhoneAsk | Setting::BackdropPick | Setting::MirrorBg(_) | Setting::MirrorPick | Setting::VCam => return None,
        Setting::Studio(_) | Setting::SettingsReset | Setting::SettingsFolder | Setting::SettingsExport | Setting::SettingsImport | Setting::SettingsBack | Setting::SettingsMin | Setting::OcrGet => return None,
        Setting::Accent(_) | Setting::Tone(_) => return None,
        Setting::ConvFormat(_) | Setting::ConvSize(_) | Setting::ConvQuality(_) => return None,
        // the widget page shows its own pictures
        Setting::WShow(_) | Setting::WGal(_) | Setting::WSide(_) | Setting::WPinMode(_) | Setting::WTab | Setting::WCity(..) => return None,
        Setting::WaterGoal(_) | Setting::PingTarget(_) | Setting::PingAlert(_) => return None,
        s => s,
    })
}

/// One line or two on what a setting does.
fn preview_text(s: Setting) -> String {
    use crate::keys;
    let t = |en: &'static str, vi: &'static str| tr(en, vi).to_string();
    match s {
        Setting::DarkLight => t("Light or dark look", "Giao diện sáng hoặc tối"),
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
        Setting::HomeWide => t("Home opens wide: music (or recent copies, or the sound), eight tools and your pinned apps", "Trang Chính mở rộng: nhạc (hoặc mục vừa copy, âm lượng), 8 ô công cụ và app ghim"),
        Setting::AutoRestart => t("A small helper opens mig again if it ever crashes", "Một tiến trình nhỏ mở lại mig nếu nó tắt đột ngột"),
        Setting::AutoUpdate => t("When a new version is out, mig installs it by itself while you are away from the computer, then opens again", "Có bản mới thì mig tự cài lúc bạn không dùng máy, rồi tự mở lại"),
        Setting::Tips => t("Now and then the island suggests something mig can do that is still off; click it to turn it on", "Thỉnh thoảng island gợi ý một tính năng bạn chưa bật, bấm vào để bật"),
        Setting::ShelfRemind => t("Files on the shelf you haven't opened after a day, or haven't used for a month: the island says so, once a day at most", "File trong Kệ file để một ngày chưa mở, hoặc một tháng không dùng: island nhắc, nhiều nhất mỗi ngày một lần"),
        Setting::Nap => t(
            "Left alone for a while, the island shrinks to a little pair of eyes peeking over the edge; point at it or click it and it comes back, click again to open it",
            "Không dùng một lúc thì island thu lại thành đôi mắt nhỏ bé ló ra ở mép trên; chỉ chuột hoặc bấm vào là hiện ra, bấm thêm lần nữa mới mở",
        ),
        Setting::FsLine => t(
            "Over a full-screen video, or a browser filling the screen, the island shrinks to a thin line; put the cursor on it and it comes back",
            "Khi xem video toàn màn hình hoặc lướt web phóng to, island thu lại thành một vạch nhỏ; rê chuột lên là mở xuống",
        ),
        Setting::FsLineGame => t(
            "A full-screen game shrinks the island to a thin line too, instead of hiding it. It opens only while the cursor shows: in a game that hides the cursor (aiming), the line stays a line",
            "Game toàn màn hình cũng thu island thành vạch nhỏ thay vì ẩn hẳn. Chỉ mở khi đang thấy con trỏ chuột: game giấu chuột (lúc ngắm bắn) thì kéo chuột lên cũng không mở",
        ),
        Setting::FsWindowed => t(
            "On: a game played in a window (not full screen) leaves the island up. Off: the island hides over a game even in a window",
            "Bật: chơi game ở dạng cửa sổ (không toàn màn hình) thì island vẫn hiện. Tắt: cứ mở game là island ẩn, kể cả khi game ở dạng cửa sổ",
        ),
        Setting::FsDynamic => t(
            "Over a full-screen game or video the island stays hidden, but drops down for a moment when something happens (a notification, the volume, an alarm), then hides again. Clicks go on to the game",
            "Khi game hoặc video toàn màn hình, island vẫn ẩn, nhưng có gì mới (thông báo, âm lượng, báo thức) thì nó hiện lên một lát rồi tự ẩn lại. Bấm chuột vẫn vào game, không bị island chặn",
        ),
        Setting::RunAsAdmin => t("Works over apps run as admin (Task Manager, some games); Windows asks once. Afterwards mig starts as admin without asking, so only turn it on if you need it", "Dùng được trên app chạy bằng quyền admin (Task Manager, một số game); Windows hỏi một lần. Sau đó mig tự chạy quyền admin không hỏi lại, nên chỉ bật khi cần"),
        Setting::NotifMode(0) => t("App notifications drop down from the island; click one to open its app", "Thông báo hiện trên island, bấm để mở app"),
        Setting::NotifMode(1) => t("Only the app and how many: what they say stays hidden", "Chỉ hiện tên app và số tin, không hiện nội dung"),
        Setting::NotifMode(_) => t("No notifications on the island", "Không hiện thông báo trên island"),

        Setting::SettingsFolder => t("Show settings.ini in File Explorer", "Mở thư mục và chọn tệp settings.ini"),
        Setting::SettingsReset => t("Back up preferences and restart mig after confirmation", "Sao lưu cài đặt và mở lại mig sau khi xác nhận"),
        Setting::SettingsExport => t("Save every setting to a file, to bring to another PC", "Lưu mọi cài đặt ra file để mang sang máy khác"),
        Setting::SettingsImport => t("Take the settings from a saved file (mig starts over)", "Lấy cài đặt từ file đã lưu (mig sẽ mở lại)"),
        Setting::NotifUnmute => t("Apps turned off with the bell button show again", "Các app đã tắt bằng nút chuông sẽ hiện lại"),
        Setting::Theme(i) => format!("{} · {}", tr("Colors", "Màu"), crate::theme::theme_names()[i.min(crate::theme::THEME_COUNT - 1)]),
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
        Setting::Discord => t("Your Discord profile shows the song, its cover and a link to its video (Discord must be open)", "Hồ sơ Discord hiện bài đang nghe, ảnh bìa và link mở video (cần mở Discord)"),
        Setting::ShutdownIn(_) => t("Choose how long to wait before shutdown","Chọn thời gian chờ trước khi tắt máy"),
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
        Setting::EyeStyle(crate::eyes::OFF) => t("No eyes: the clock shows instead", "Không có mắt, hiện đồng hồ"),
        Setting::EyeStyle(i) => format!("{} · {}", tr("Eyes", "Mắt"), crate::eyes::style_names()[i]),
        Setting::EyeColor(i) => format!("{} · {}", tr("Eye color", "Màu mắt"), crate::eyes::color_names()[i.min(crate::eyes::CUSTOM)]),
        Setting::EyeBlink(0, _) => t("How fast the eyes close and open", "Thời gian mắt nhắm và mở lại"),
        Setting::EyeBlink(_, 3) => t("Keep the eyes open between reactions", "Tắt chớp mắt tự động"),
        Setting::EyeBlink(..) => t("How often the eyes blink", "Khoảng cách giữa hai lần chớp mắt"),
        Setting::EyeBounce => t("A small bounce to the bass while music plays", "Mắt nhún nhẹ theo tiếng bass khi phát nhạc"),
        Setting::EyeMood(0) => t("Calm: slow blinks, the eyes follow lazily", "Điềm tĩnh: chớp chậm, liếc theo thong thả"),
        Setting::EyeMood(2) => t("Lively: quick blinks, the eyes dart after the cursor", "Lanh lợi: chớp nhanh, liếc theo chuột ngay"),
        Setting::EyeMood(_) => t("Blinks and follows the cursor at a normal pace", "Chớp và liếc theo chuột vừa phải"),
        Setting::RecRegion(false) => t("Records the whole screen the island is on", "Quay cả màn hình đang có island"),
        Setting::RecRegion(true) => t("Drag a box first: only that part is recorded", "Kéo một khung trước, chỉ quay phần đó"),
        Setting::RecFps(i) => format!("{} fps · {}", crate::record::FPS[i.min(crate::record::FPS.len() - 1)], tr("smoother video, bigger file", "càng cao video càng mượt, file càng nặng")),
        Setting::TimerFocus(m) => format!("{} {m} {}", tr("Counts down", "Đếm ngược"), tr("min, then tells you", "phút rồi báo")),
        Setting::TimerBreak(0) => t("No break: the timer stops when the time is up", "Không nghỉ: hết giờ là dừng"),
        Setting::TimerBreak(m) => format!("{} {m} {}", tr("Then a", "Sau đó nghỉ"), tr("min break", "phút")),
        Setting::RecSys => t("Records what the computer plays", "Thu tiếng máy đang phát"),
        Setting::RecMic => t("Records your microphone too", "Thu cả tiếng mic"),
        Setting::Hotkey(keys::HK_TEXT) => t("Drag around text on screen to copy it", "Kéo quanh chữ trên màn hình để copy"),
        Setting::Hotkey(slot) => format!("{} · {}", keys::shortcut_name(slot), tr("Click and press a key", "Bấm rồi nhấn phím muốn gán")),
        Setting::HotkeyRemove(_) => t("Remove this shortcut", "Xóa phím tắt này"),
        Setting::GestureSet(g, i) => format!("{} → {}", keys::gesture_name(g), keys::ACTIONS[i.min(keys::ACTIONS.len() - 1)].name()),
        _ => String::new(),
    }
}

/// While a setting is under the cursor, a card beside the panel shows what it does: a small
/// picture of the island (or the screen) with that setting, and a line about it.
fn preview_card(c:&mut Canvas,cx:&Ctx,(x,y,w,h):(f32,f32,f32,f32),a:f32) {
    let Some(hover)=cx.hover else{return};
    let hit=if let Hit::Hint(s)=hover{Hit::Set(s)}else{hover};
    let a=a*cx.hv(hover);
    if a<=0. || h<42. {return}
    let set=preview_of(cx,hit);
    let text=hover_help::describe(set.map(Hit::Set).unwrap_or(hit));
    if text.is_empty(){return}
    let scene=set.filter(|s| !matches!(s,Setting::HomeWide|Setting::PanelWide(_)|Setting::SetSize(_)|Setting::SetGlass(_)|Setting::SetBg(_)|Setting::FsLineApp(_)|Setting::Discord|Setting::DiscordSrc(_)|Setting::LyricExtra(_)|Setting::EyeBlink(..)|Setting::EyeBounce|Setting::BackdropOwn(_)|Setting::BackdropDel(_)|Setting::TimerFocus(_)|Setting::TimerBreak(_)|Setting::ShutdownIn(_)|Setting::WCity(..)|Setting::PingTarget(_)|Setting::PingAlert(_)));
    let lines=wrap(c,&text,11.5,w-20.,if scene.is_some(){4}else{6});
    let height=lines.len() as f32*15.;
    let picture=if height+84.<=h {scene}else{None};
    let ch=height+if picture.is_some(){84.}else{22.};
    let top=y+(h-ch)/2.;
    c.rrect(x,top,w,ch,12.,WHITE,a*0.065);
    if let Some(s)=picture {
        let (sx,sy)=(x+(w-104.)/2.,top+8.);
        c.fill_vgrad(draw::rrect_path(sx,sy,104.,60.,9.),sy,[88,104,150],a,sy+60.,[44,50,78],a);
        preview_scene(c,cx,s,(sx,sy,104.,60.),a);
    }
    let ty=top+ch-height-3.;
    for (i,line) in lines.iter().enumerate(){
        c.text(line,x+w/2.,ty+i as f32*15.,11.5,0.5,0.5,WHITE,a*0.90);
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
    let eye = crate::theme::eye_color(crate::eyes::rgb(crate::eyes::color()));
    match s {
        Setting::Studio(crate::studio::Action::Vinyl)=>{
            let cy=y+h/2.;
            c.circle(mx,cy,24.,[20,19,32],a);
            for r in [17.,19.,21.,23.] { c.ring(mx,cy,r,0.6,WHITE,a*0.3,1.); }
            c.fill_vgrad(draw::rrect_path(mx-15.,cy-15.,30.,30.,15.),cy-15.,[255,108,159],a,cy+15.,[113,67,246],a);
            c.circle(mx,cy,3.,WHITE,a);
            c.circle(mx,cy,1.7,BLACK,a);
        }
        Setting::Studio(crate::studio::Action::Slide)=>{
            for (dx,col) in [(7.,[231,113,139]),(67.,[135,112,250])]{
                c.rrect(x+dx,y+15.,30.,30.,6.,col,a);
                c.circle(x+dx+15.,y+30.,10.,BLACK,a*0.55);
                c.circle(x+dx+15.,y+30.,3.,col,a);
            }
            c.line(mx-8.,y+30.,mx+8.,y+30.,1.5,WHITE,a);
            for d in [-5.,5.]{c.line(mx+3.,y+30.+d,mx+8.,y+30.,1.5,WHITE,a);}
        }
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
        Setting::AutoUpdate => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, crate::remind::IC_UPDATE, "U", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Tips => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E82F}', "T", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::ShelfRemind => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E8B7}', "F", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Nap => {
            // the small island: just its two eyes
            c.rrect(mx - 16.0, y, 32.0, 12.0, 6.0, BLACK, a);
            c.circle(mx - 5.0, y + 5.0, 1.8, WHITE, a);
            c.circle(mx + 5.0, y + 5.0, 1.8, WHITE, a);
        }
        Setting::FsLine => {
            // a browser filling the screen, its tabs along the top, the island a line over them
            c.rrect(mx - 40.0, y + 4.0, 80.0, 50.0, 4.0, WHITE, a * 0.2);
            for i in 0..3 {
                c.rrect(mx - 36.0 + i as f32 * 24.0, y + 7.0, 20.0, 6.0, 2.0, WHITE, a * 0.35);
            }
            c.rrect(mx - 9.0, y, 18.0, 3.0, 1.5, WHITE, a * 0.95);
        }
        Setting::FsLineGame => {
            // a game filling the screen (a crosshair in it), the island a line at its top
            c.rrect(mx - 40.0, y + 4.0, 80.0, 50.0, 4.0, WHITE, a * 0.2);
            c.rrect(mx - 6.0, y + 28.5, 12.0, 1.5, 0.75, WHITE, a * 0.6);
            c.rrect(mx - 0.75, y + 23.0, 1.5, 12.0, 0.75, WHITE, a * 0.6);
            c.rrect(mx - 9.0, y, 18.0, 3.0, 1.5, WHITE, a * 0.95);
        }
        Setting::FsWindowed => {
            // a game window on the screen, the island above it
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            c.rrect(mx - 26.0, y + 22.0, 52.0, 30.0, 4.0, WHITE, a * 0.25);
            c.rrect(mx - 26.0, y + 22.0, 52.0, 6.0, 3.0, WHITE, a * 0.45);
            ic(c, '\u{E7FC}', "G", mx, y + 40.0, 14.0, WHITE, a * 0.9);
        }
        Setting::FsDynamic => {
            // the screen filled by a game, the island dropping in with a notification
            c.rrect(x + 6.0, y + 2.0, w - 12.0, h - 8.0, 4.0, WHITE, a * 0.18);
            ic(c, '\u{E7FC}', "G", mx, y + 40.0, 16.0, WHITE, a * 0.5);
            c.fill(draw::hanging_path(mx - 34.0, y + 2.0, 68.0, y + 22.0, 9.0, 3.0), BLACK, a);
            c.circle(mx - 22.0, y + 12.0, 4.5, [90, 170, 255], a);
            c.rrect(mx - 13.0, y + 10.5, 36.0, 3.0, 1.5, WHITE, a * 0.8);
        }
        Setting::RunAsAdmin => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E7EF}', "A", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Theme(i) => {
            let p = &theme::theme_palette(i);
            // dodge the base colors the canvas remaps, like the swatches do
            let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) { [col[0], col[1], col[2] ^ 1] } else { col };
            c.fill_hgrad(draw::hanging_path(mx - 40.0, y, 80.0, y + 46.0, 12.0, 3.0), mx - 40.0, raw(p.sides[0]), mx + 40.0, raw(p.sides[1]), a);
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
            if style == crate::eyes::OFF {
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

    if let Some(reason) = crate::update::problem() {
        card(c,x,ry,w,&[ROW_H],a);
        let mid = ry + ROW_H/2.;
        let busy = crate::update::status().0 || crate::update::busy();
        let label = if busy { tr("Checking…", "Đang kiểm tra…") } else { reason };
        c.text(&c.fit(label,12.,w-260.),x+IN,mid,12.,0.,0.5,[255,160,145],a);
        button(c,cx,tr("Manual download","Tải thủ công"),right-218.,mid-15.,120.,30.,Hit::UpdateManual,false,a,hits);
        if !busy { button(c,cx,tr("Retry","Thử lại"),right-90.,mid-15.,90.,30.,Hit::UpdateCheck,true,a,hits); }
        ry += ROW_H+GAP;
    } else if let Some(v) = &cx.update {
        let h = 64.0;
        let mid = ry + h / 2.0;
        c.rrect(x, ry, w, h, 14.0, GREEN, a * 0.16);
        c.rrect(x + 1.0, ry + 1.0, w - 2.0, h - 2.0, 13.0, BLACK, a * 0.35);
        c.rrect(x, ry, w, h, 14.0, GREEN, a * 0.08);
        c.circle(x + IN + 16.0, mid, 16.0, GREEN, a);
        ic(c, crate::remind::IC_UPDATE, "^", x + IN + 16.0, mid, 15.0, BLACK, a);
        let tx = x + IN + 42.0;
        home::bold(c, &format!("{} v{v}", tr("New version", "Có bản mới")), tx, mid - 9.0, 14.0, 0.0, 0.5, WHITE, a);
        let sub = if crate::update::auto_on() {
            tr("After 3 idle minutes with Settings closed", "Tự cài sau 3 phút không dùng máy khi đã đóng Cài đặt")
        } else {
            tr("You are on", "Bạn đang dùng")
        };
        let sub = if crate::update::auto_on() { sub.to_string() } else { format!("{sub} v{}", env!("CARGO_PKG_VERSION")) };
        let hit = Hit::Update;
        let busy = crate::update::busy();
        let t = if busy { tr("Downloading…", "Đang tải…") } else { tr("Update now", "Cập nhật ngay") };
        let k = 1.0 + (bump(cx, hit) - 1.0) * 0.3;
        let (bw, bh) = ((c.text_width(t, 12.5) + 32.0) * k, 32.0 * k);
        let bx = x + w - IN - bw;
        let sub = c.fit(&sub, 11.5, bx - tx - 12.0);
        c.text(&sub, tx, mid + 10.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
        let hov = cx.hv(hit);
        c.rrect(bx, mid - bh / 2.0, bw, bh, bh / 2.0, GREEN, a * mix(0.88, 1.0, hov));
        home::bold(c, t, bx + bw / 2.0, mid, 12.5 * k, 0.5, 0.5, BLACK, a);
        if !busy { hits.add(bx - 4.0, mid - 20.0, bw + 8.0, 40.0, hit); }
        ry += h + GAP;
    } else {
        // no newer one known: this version, when GitHub was last asked, and a button to ask now
        let (checking, last) = crate::update::status();
        card(c, x, ry, w, &[ROW_H], a);
        let mid = ry + ROW_H / 2.0;
        c.text(&format!("mig v{}", env!("CARGO_PKG_VERSION")), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
        let state = match (checking, &last) {
            (true, _) => tr("Checking for a newer version…", "Đang kiểm tra bản mới…").to_string(),
            (false, Some((at, true))) => format!("{} · {} {at}", tr("Up to date", "Đang là bản mới nhất"), tr("checked at", "kiểm tra lúc")),
            (false, Some((at, false))) => format!("{} {at}", tr("Could not reach GitHub at", "Không kết nối được GitHub lúc")),
            (false, None) => tr("Not checked yet", "Chưa kiểm tra").to_string(),
        };
        c.text(&state, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
        let hit = Hit::UpdateCheck;
        let t = if checking { tr("Checking…", "Đang kiểm tra…") } else { tr("Check for updates", "Kiểm tra cập nhật") };
        let (bw, bh) = (c.text_width(t, 12.5) + 28.0, 30.0);
        let bx = right - bw;
        c.rrect(bx, mid - bh / 2.0, bw, bh, bh / 2.0, WHITE, a * mix(0.10, 0.18, cx.hv(hit)));
        c.text(t, bx + bw / 2.0, mid, 12.5, 0.5, 0.5, WHITE, a * if checking { 0.55 } else { 0.95 });
        if !checking {
            hits.add(bx - 4.0, mid - 18.0, bw + 8.0, 36.0, hit);
        }
        let report = tr("Report a problem", "Báo lỗi");
        let rw = c.text_width(report, 12.5) + 28.0;
        let rx = bx - 10.0 - rw;
        c.rrect(rx, mid - bh / 2.0, rw, bh, bh / 2.0, WHITE, a * mix(0.06, 0.14, cx.hv(Hit::Report)));
        c.text(report, rx + rw / 2.0, mid, 12.5, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(rx - 4.0, mid - 18.0, rw + 8.0, 36.0, Hit::Report);
        ry += ROW_H + GAP;
    }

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
    // how big the settings panel is, %: − / + by tens, a click on it to type any (Ctrl + wheel
    // over the panel too)
    let glass = crate::setwin::bg() == crate::setwin::BG_GLASS;
    card(c, x, ry, w, &vec![ROW_H; if glass { 3 } else { 2 }], a);
    let bgs = [(tr("Solid", "Đặc"), Setting::SetBg(0)), (tr("Frosted glass", "Kính mờ"), Setting::SetBg(1)), (tr("Glass + taskbar", "Kính mờ + taskbar"), Setting::SetBg(2))];
    menu = pick_row(c, cx, 71, tr("Island & settings", "Island và Cài đặt"), (x, ry, w), &bgs, Setting::SetBg(if glass && crate::reg::get_bool("ShellGlass",false){2}else{crate::setwin::bg()}), "", a, hits).or(menu);
    ry += ROW_H;
    if glass {
        // how much of the panel's color lies over the blur: low, the desktop glows through
        let now = crate::setwin::glass() as u32;
        let tens: Vec<u32> = (crate::setwin::GLASS_MIN as u32..=crate::setwin::GLASS_MAX as u32).step_by(10).collect();
        let (dec, inc) = steps(now, &tens);
        num_row(c, cx, tr("Glass strength", "Độ đậm kính mờ"), (x, ry, w), N_GLASS, &format!("{now} %"), dec.map(|n| Setting::SetGlass(n as u8)), inc.map(|n| Setting::SetGlass(n as u8)), a, hits);
        ry += ROW_H;
    }
    let now = crate::setwin::size() as u32;
    let tens: Vec<u32> = (crate::setwin::SIZE_MIN as u32..=crate::setwin::SIZE_MAX as u32).step_by(10).collect();
    let (dec, inc) = steps(now, &tens);
    num_row(c, cx, tr("Settings size", "Cỡ bảng Cài đặt"), (x, ry, w), N_SETSIZE, &format!("{now} %"), dec.map(|n| Setting::SetSize(n as u8)), inc.map(|n| Setting::SetSize(n as u8)), a, hits);
    ry += ROW_H + GAP;

    // the switches, two to a row (the whole page fits the window, no scrolling)
    let toggles = [
        (tr("Update automatically", "Tự cập nhật"), crate::update::auto_on(), Setting::AutoUpdate),
        (tr("Start with Windows", "Mở cùng Windows"), autostart, Setting::Autostart),
        (tr("Over windowed games", "Hiện trên game cửa sổ"), crate::fs_windowed(), Setting::FsWindowed),
        (tr("Dynamic in full screen", "Dynamic khi toàn màn hình"), crate::fs_dynamic(), Setting::FsDynamic),
        (tr("Shrink when not in use", "Tự thu nhỏ khi không dùng"), crate::nap_on(), Setting::Nap),
        (tr("Thin line in full screen & browsers", "Vạch nhỏ khi toàn màn hình, lướt web"), crate::fs_line_on(), Setting::FsLine),
        (tr("Thin line over games too", "Vạch nhỏ cả khi chơi game"), crate::fs_line_game(), Setting::FsLineGame),
        (tr("Visible in captures", "Hiện trong ảnh chụp"), capture, Setting::Capture),
        (tr("Lock position", "Khoá vị trí"), cx.place.1, Setting::DragLock),
        (tr("Reopen after a crash", "Tự mở lại khi lỗi"), crate::guard::enabled(), Setting::AutoRestart),
        (tr("Run as administrator", "Chạy quyền admin"), crate::admin::wanted(), Setting::RunAsAdmin),
        (tr("Suggest features", "Gợi ý tính năng"), crate::tips::enabled(), Setting::Tips),
        (tr("Shelf reminders", "Nhắc file trong Kệ"), crate::shelf::remind_on(), Setting::ShelfRemind),
    ];
    // one switch a row, its help under its name
    let rows = toggles.len();
    let heights = vec![ROW_H; rows];
    card(c, x, ry, w, &heights, a);
    for (i, (text, on, set)) in toggles.iter().enumerate() {
        let cy0 = ry + i as f32 * ROW_H;
        // the whole row flips the switch
        row_hover(c, x, cy0, w, ROW_H, cx.hv(Hit::Set(*set)), a);
        hits.add(x, cy0, w, ROW_H, Hit::Set(*set));
        row_label(c, text, x, cy0, a);
        switch(c, cx, right, cy0 + ROW_H / 2.0, *on, *set, a, hits);
    }
    ry += rows as f32 * ROW_H;

    ry += 12.0;
    let options = [
        (tr("Screen sharing privacy", "Riêng tư khi chia sẻ màn hình"),
         tr("Hide mig in supported apps and pause notifications and clipboard sharing.", "Ẩn mig nếu ứng dụng quay hỗ trợ. Tạm ngừng thông báo và gửi clipboard.")),
        (tr("Scheduled theme", "Đổi giao diện theo giờ"),
         tr("Light from 7 am to 7 pm. Choosing a theme manually disables the schedule.", "Dùng nền sáng từ 7h đến 19h. Chọn giao diện thủ công sẽ tắt lịch này.")),
        (tr("Birthday and holiday greetings", "Chào sinh nhật và ngày lễ"),
         tr("Add “birthday” to a calendar note. Christmas and New Year are automatic.", "Ghi “sinh nhật” vào lịch để mig chào đúng ngày. Tết và Giáng sinh có sẵn.")),
        (tr("Save power when idle", "Tiết kiệm điện khi nghỉ"),
         tr("Check less often and free cached text after a minute with panels closed.", "Giảm tần suất kiểm tra và giải phóng bộ nhớ đệm chữ sau một phút đóng bảng.")),
        (tr("Low phone battery alert", "Báo pin điện thoại yếu"),
         tr("Alert at 20% or less if the connected phone shares its battery level.", "Báo khi pin còn 20% trở xuống nếu điện thoại đang kết nối có gửi mức pin.")),
        (tr("Auto-hide notifications while presenting","Tự ẩn thông báo khi trình chiếu"),
         tr("Uses presentation mode, mig recordings and known sharing titles.","Nhận diện chế độ trình chiếu, quay bằng mig và một số tiêu đề chia sẻ.")),
    ];
    for (id,(label,hint)) in options.iter().enumerate() {
        let hit=Hit::Extra(if id==5{12}else{id as u8});
        card(c,x,ry,w,&[ROW_H],a);
        row_hover(c,x,ry,w,ROW_H,cx.hv(hit),a);
        let mid = ry + ROW_H / 2.0;
        c.text(label,x+IN+4.0,mid-8.0,13.5,0.0,0.5,WHITE,a*0.95);
        let hint = c.fit(hint,11.5,w-118.0);
        c.text(&hint,x+IN+4.0,mid+9.0,11.5,0.0,0.5,WHITE,a*0.60);
        toggle(c,cx,right,ry+ROW_H/2.0,crate::extras::on(id as u8),hit,a,hits);
        hits.add(x,ry,w,ROW_H,hit);
        ry+=ROW_H;
    }
    button(c,cx,tr("Save diagnostic report","Lưu báo cáo chẩn đoán"),x,ry+6.0,205.0,30.0,Hit::Extra(5),false,a,hits);
    let hint = tr("Saved on this PC. Nothing is sent automatically.", "Chỉ lưu trên máy. Bạn tự quyết định có gửi tệp hay không.");
    c.text(hint,x+219.0,ry+21.0,11.5,0.0,0.5,WHITE,a*0.6);
    ry+=46.0;
    // the thin line, app by app (the browsers and players seen lately): lit = line on
    let apps = crate::fs_line_apps();
    if crate::fs_line_on() && !apps.is_empty() {
        let label = tr("Thin line for", "Vạch nhỏ cho app");
        card(c, x, ry, w, &[ROW_H], a);
        row_label(c, label, x, ry, a);
        let mid = ry + ROW_H / 2.0;
        let mut bx = right + 6.0;
        let left_end = x + IN + label_w(c, label) + 20.0;
        for (i, (name, _, on)) in apps.iter().enumerate().rev() {
            let bw = c.text_width(name, 12.0) + 22.0;
            if bx - bw < left_end {
                break;
            }
            bx -= bw;
            let hit = Hit::Set(Setting::FsLineApp(i));
            let hv = cx.hv(hit);
            let accent = crate::theme::BASE_ACCENT;
            if *on {
                c.rrect(bx, mid - 13.0, bw, 26.0, 13.0, accent, a * mix(0.22, 0.32, hv));
            } else {
                c.rrect(bx, mid - 13.0, bw, 26.0, 13.0, WHITE, a * mix(0.06, 0.12, hv));
            }
            c.text(name, bx + bw / 2.0, mid, 12.0, 0.5, 0.5, WHITE, a * if *on { 1.0 } else { 0.45 });
            hits.add(bx, mid - 15.0, bw, 30.0, hit);
            bx -= 6.0;
        }
        ry += ROW_H;
    }

    ry=studio_ui::rows(c,cx,(x,ry,w),a,hits,0);
    // the version (or the update), and the settings to / from a file on the right
    card(c, x, ry, w, &[ROW_H], a);
    let mid_v = ry + ROW_H / 2.0;
    let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    c.text(&ver, x + IN, mid_v, 12.0, 0.0, 0.5, WHITE, a * 0.5);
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
    ry += ROW_H + GAP;
    card(c, x, ry, w, &[ROW_H; 2], a);
    for (set, title, action, color) in [
        (Setting::SettingsFolder, tr("Settings file", "Tệp cài đặt"), tr("Open folder", "Mở thư mục"), WHITE),
        (Setting::SettingsReset, tr("Restore defaults", "Khôi phục mặc định"), tr("Reset…", "Đặt lại…"), RED),
    ] {
        let hit = Hit::Set(set);
        let mid = ry + ROW_H / 2.;
        let bw = c.text_width(action, 12.) + 28.;
        row_label(c, title, x, ry, a);
        if set == Setting::SettingsFolder {
            c.text("settings.ini", x + IN + label_w(c, title) + 12., mid, 12., 0., 0.5, WHITE, a * 0.58);
        }
        c.rrect(right-bw, mid-14., bw, 28., 8., color, a * mix(0.10, 0.19, cx.hv(hit)));
        c.text(action, right-bw/2., mid, 12., 0.5, 0.5, color, a);
        hits.add(x, ry, w, ROW_H, hit);
        ry += ROW_H;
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
        // the volume between the name (and its help) and the switch with its "On"
        let sx = x + IN + 4.0 + label_w(c, name) + 28.0;
        let sw = (right - 84.0 - 48.0 - sx).max(60.0);
        slider(c, cx, sx, mid, sw, vol, Hit::RecVol(mic), a * al, hits);
        num_field(c, cx, if mic { N_MIC } else { N_SYS }, &pct(vol), (right - 84.0, mid), 1.0, 11.5, 0.6 * al, a, hits);
        switch(c, cx, right, mid, on, set, a, hits);
        ry += ROW_H;
    }
    ry += GAP;

    // the timer on the Controls tab: how long a round is, and the break after it; and when the
    // computer shuts itself down
    card(c, x, ry, w, &[ROW_H; 3], a);
    // minutes: − / + step through the usual lengths, a click on the number types any
    let (focus, rest) = (cx.timer_len.0 as u32, cx.timer_len.1 as u32);
    let (dec, inc) = steps(focus, &FOCUS_MIN);
    let text = format!("{focus} {}", tr("min", "phút"));
    num_row(c, cx, tr("Timer", "Hẹn giờ"), (x, ry, w), N_FOCUS, &text, dec.map(|m| Setting::TimerFocus(m as usize)), inc.map(|m| Setting::TimerFocus(m as usize)), a, hits);
    ry += ROW_H;
    let (dec, inc) = steps(rest, &BREAK_MIN);
    let text = if rest == 0 { tr("No break", "Không nghỉ").to_string() } else { format!("{rest} {}", tr("min", "phút")) };
    num_row(c, cx, tr("Break after", "Nghỉ sau đó"), (x, ry, w), N_BREAK, &text, dec.map(|m| Setting::TimerBreak(m as usize)), inc.map(|m| Setting::TimerBreak(m as usize)), a, hits);
    ry += ROW_H;
    // shut the computer down in so many minutes (0: not); − / + from the minutes left now
    let left = cx.shutdown_left.unwrap_or(0);
    let (dec, inc) = steps(left, &SHUTDOWN_MIN);
    let text = if left == 0 { tr("Off", "Tắt").to_string() } else { format!("{left} {}", tr("min", "phút")) };
    num_row(c, cx, tr("Shut down in", "Tắt máy sau"), (x, ry, w), N_SHUTDOWN, &text, dec.map(|m| Setting::ShutdownIn(m as usize)), inc.map(|m| Setting::ShutdownIn(m as usize)), a, hits);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Saved to Videos\\mig", "Lưu vào Videos\\mig"), x, ry, a);
    let t = tr("Open folder", "Mở thư mục");
    let bw = c.text_width(t, 11.0) + 22.0;
    button_small(c, cx, t, right - bw, ry + ROW_H / 2.0 - 10.0, bw, Hit::RecFolder, a, hits);
    ry += ROW_H;
    // copy text (OCR), on this PC: the bundled Tesseract keeps Vietnamese accents, Windows' own OCR does not
    // (Vietnamese with its accents needs Tesseract, fetched once on demand: not in the installer)
    let vi = crate::ocr::has_vietnamese();
    let mid = ry + ROW_H / 2.0;
    c.text(tr("Copy text", "Copy chữ"), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let note = if vi {
        tr("Reads the text on screen, on this PC", "Đọc chữ trên màn hình, ngay trên máy")
    } else {
        tr("Without the Vietnamese pack, accents are dropped", "Chưa có gói tiếng Việt thì chữ sẽ mất dấu")
    };
    c.text(note, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    let keys = crate::keys::name(cx.hotkeys[crate::keys::HK_TEXT]);
    c.text(&keys, right, mid, 12.0, 1.0, 0.5, WHITE, a * 0.6);
    if !vi {
        let kw = c.text_width(&keys, 12.0) + 14.0;
        let t = match crate::ocr::getting() {
            Some(p) => format!("{} {p}%", tr("Downloading", "Đang tải")),
            None if crate::ocr::get_failed() => tr("Retry download", "Tải lại").to_string(),
            None => tr("Get Vietnamese (21 MB)", "Tải tiếng Việt (21 MB)").to_string(),
        };
        let bw = c.text_width(&t, 11.0) + 22.0;
        button_small(c, cx, &t, right - kw - bw, mid - 10.0, bw, Hit::Set(Setting::OcrGet), a, hits);
        if crate::ocr::getting().is_some() {
            motion_keep();
        }
    }
    ry += ROW_H;
    let _ = ry;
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
    (IC_MIC, "W"),
    (IC_WIFI, "N"),
    (IC_BT, "B"),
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
        8 => tr("Copy text", "Copy chữ"),
        10 => "Wi-Fi",
        11 => "Bluetooth",
        _ => tr("Voice note", "Ghi âm"),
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
        // a tab-bar button in its color
        let col = if let Hit::TabChip(p) = hit { page_color(*p) } else { WHITE };
        ic(c, *code, fb, dx, mid, 14.0, col, a * if off { 0.3 } else { 0.9 });
        if off {
            // struck through: hidden
            c.poly(&[(dx - 10.0, mid + 8.5), (dx + 8.5, mid - 10.0), (dx + 10.0, mid - 8.5), (dx - 8.5, mid + 10.0)], WHITE, a * 0.5);
        }
        hits.add(dx - cw / 2.0 - 2.0, mid - 16.0, cw + 4.0, 32.0, *hit);
    }
}

/// Settings, "Buttons" page: what clicks on the closed island do, and which
/// buttons the Controls tab shows.
fn buttons_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::keys;
    let right = x + w - IN;
    let mut menu = None;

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
    ry += 40.0 + GAP;
    card(c, x, ry, w, &[ROW_H], a);
    row_label(c, tr("Show Windows power modes", "Hiện chế độ nguồn Windows"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2., crate::reg::get_bool("ShowPowerMode", true), Setting::ShowPowerMode, a, hits);
    menu
}

/// A small rounded text button.
fn button_small(c: &mut Canvas, cx: &Ctx, label: &str, x: f32, y: f32, w: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let k = 1.0 + (bump(cx, hit) - 1.0) * 0.35;
    let (bw, bh) = (w * k, 20.0 * k);
    let (fl, _, _) = flash(cx, hit);
    c.rrect(x + (w - bw) / 2.0, y + 10.0 - bh / 2.0, bw, bh, bh / 2.0, WHITE, a * (mix(0.1, 0.2, hov) + fl));
    c.text(label, x + w / 2.0, y + 10.0, 11.0 * k, 0.5, 0.5, WHITE, a * 0.85);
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
    let sw = ROW_H + 6.0;
    // a card per theme, each a small picture of the open island in its colors (the chosen one
    // ringed); a click puts it on at once, so the whole window shows it too
    let cols = 3usize;
    let rows = theme::THEME_COUNT.div_ceil(cols);
    let (tg, tw) = (10.0, (w - 2.0 * IN + 6.0 - 2.0 * 10.0) / 3.0);
    let tcard = 92.0;
    let gh = 30.0 + rows as f32 * (tcard + tg);
    c.rrect(x, ry, w, gh, 14.0, WHITE, a * 0.06);
    c.text(tr("Theme", "Chủ đề"), x + IN + 4.0, ry + 16.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    for i in 0..theme::THEME_COUNT {
        let p = &theme::theme_palette(i);
        let (col, row) = (i % cols, i / cols);
        let (tx, ty) = (x + IN - 3.0 + col as f32 * (tw + tg), ry + 30.0 + row as f32 * (tcard + tg));
        let set = Setting::Theme(i);
        let on = theme::theme() == i;
        let hov = cx.hv(Hit::Set(set));
        if on {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, tcard - 14.0, 14.0, raw(p.accent), a);
        } else if hov > 0.0 {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, tcard - 14.0, 14.0, WHITE, a * 0.25 * hov);
        }
        let ph = tcard - 20.0;
        // its colors running in from both sides, as on the open island
        c.fill_hgrad(draw::rrect_path(tx, ty, tw, ph, 11.0), tx, raw(p.sides[0]), tx + tw, raw(p.sides[1]), a);
        // the island's tab bar: a row of dots, the first in the accent
        for k in 0..5 {
            let dx = tx + tw / 2.0 + (k as f32 - 2.0) * 11.0;
            c.circle(dx, ty + 10.0, 2.6, if k == 0 { raw(p.accent) } else { raw(p.fg) }, a * if k == 0 { 1.0 } else { 0.35 });
        }
        // a music card: a cover, two lines, a seek bar
        c.rrect(tx + 7.0, ty + 19.0, tw - 14.0, 28.0, 7.0, raw(p.card), a);
        c.rrect(tx + 11.0, ty + 23.0, 20.0, 20.0, 5.0, raw(p.accent), a * 0.85);
        c.rrect(tx + 36.0, ty + 26.0, (tw - 56.0).max(10.0), 4.0, 2.0, raw(p.fg), a * 0.9);
        c.rrect(tx + 36.0, ty + 35.0, ((tw - 56.0) * 0.6).max(6.0), 3.5, 1.75, raw(p.fg), a * 0.45);
        c.rrect(tx + 7.0, ty + 54.0, tw - 14.0, 4.0, 2.0, raw(p.fg), a * 0.18);
        c.rrect(tx + 7.0, ty + 54.0, (tw - 14.0) * 0.55, 4.0, 2.0, raw(p.accent), a);
        c.text(theme::theme_names()[i], tx + tw / 2.0, ty + ph + 10.0, 11.0, 0.5, 0.5, WHITE, a * if on { 0.95 } else { 0.6 });
        hits.add(tx - 3.0, ty - 3.0, tw + 6.0, tcard, Hit::Set(set));
    }
    ry += gh + GAP;
    // the custom theme: the color on each side and how light, on sliders (shown when it is on)
    if theme::theme() == theme::CUSTOM {
        let rh = 40.0;
        card(c, x, ry, w, &[rh, rh, rh], a);
        let tune = theme::custom_tune();
        let labels = [tr("Left color", "Màu bên trái"), tr("Right color", "Màu bên phải"), tr("Lightness", "Độ sáng")];
        let (bx, bw) = (x + 130.0, w - 130.0 - IN - 6.0);
        for (i, label) in labels.iter().enumerate() {
            let mid = ry + rh / 2.0;
            row_label(c, label, x, mid - ROW_H / 2.0, a);
            let hit = Hit::ThemeTune(i as u8);
            let hov = cx.hv(hit);
            let th = mix(8.0, 10.0, hov);
            let bar = draw::rrect_path(bx, mid - th / 2.0, bw, th, th / 2.0);
            if i < 2 {
                // the color wheel, laid out flat
                for k in 0..6 {
                    let (h0, h1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                    let seg = draw::rrect_path(bx + bw * h0 - 0.5, mid - th / 2.0, bw / 6.0 + 1.0, th, 0.0);
                    if seg.is_some() {
                        c.fill_hgrad(seg, bx + bw * h0, raw(theme::hsv(h0, 0.75, 0.95)), bx + bw * h1, raw(theme::hsv(h1, 0.75, 0.95)), a);
                    }
                }
                // round ends over the flat strip
                c.circle(bx, mid, th / 2.0, raw(theme::hsv(0.0, 0.75, 0.95)), a);
                c.circle(bx + bw, mid, th / 2.0, raw(theme::hsv(1.0, 0.75, 0.95)), a);
            } else {
                // dark to pale, in the left hue
                c.fill_hgrad(bar, bx, raw(theme::hsv(tune[0], 0.6, 0.12)), bx + bw, raw(theme::hsv(tune[0], 0.08, 0.98)), a);
            }
            let kx = bx + bw * tune[i];
            let knob = if i < 2 { theme::hsv(tune[i], 0.75, 0.95) } else { theme::theme_palette(theme::CUSTOM).bg };
            c.circle(kx, mid, 9.0, raw([255, 255, 254]), a);
            c.circle(kx, mid, 7.0, raw(knob), a);
            hits.add(bx - 6.0, mid - 14.0, bw + 12.0, 28.0, hit);
            ry += rh;
        }
        ry += GAP;
    }
    card(c, x, ry, w, &[sw, sw], a);
    // the accent: the theme's own first (a ring with its color inside), then fixed colors
    row_label(c, tr("Accent", "Màu nhấn"), x, ry + 3.0, a);
    let mid = ry + sw / 2.0;
    let n = theme::ACCENTS.len();
    let own = theme::theme_palette(theme::theme()).accent;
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
    let light = theme::theme_palette(theme::theme()).light;
    row_label(c, tr("Background", "Tông nền"), x, ry + 3.0, a * if light { 0.5 } else { 1.0 });
    let mid = ry + sw / 2.0;
    let n = theme::TONES.len();
    let own = theme::theme_palette(theme::theme());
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
    card(c, x, ry, w, &[ROW_H, ROW_H, ROW_H], a);
    let names = theme::skin_names();
    let skins: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::Skin(i))).collect();
    menu = pick_row(c, cx, 10, tr("Shape", "Kiểu dáng"), (x, ry, w), &skins, Setting::Skin(theme::skin()), "", a, hits).or(menu);
    ry += ROW_H;
    // the size: − 115% +, in steps of SIZE_STEP
    let pct = cx.ui.0;
    let dec = (pct > SIZE_MIN).then(|| Setting::Size(pct.saturating_sub(SIZE_STEP).max(SIZE_MIN) as usize));
    let inc = (pct < SIZE_MAX).then(|| Setting::Size((pct + SIZE_STEP).min(SIZE_MAX) as usize));
    num_row(c, cx, tr("Size", "Kích thước"), (x, ry, w), N_SIZE, &format!("{pct}%"), dec, inc, a, hits);
    ry += ROW_H;
    // the open panel: the same size on every tab, compact or wide
    let widths = [(tr("Compact", "Gọn"), Setting::PanelWide(false)), (tr("Wide", "Rộng"), Setting::PanelWide(true))];
    menu = pick_row(c, cx, 22, tr("Panel", "Cỡ bảng"), (x, ry, w), &widths, Setting::PanelWide(cx.music.home_wide), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    // The sample uses the actual palette and panel radius, including the taskbar variant.
    let radius=crate::extras::radius(if cx.taskbar{22.}else{30.});
    let speed=crate::extras::speed();
    card(c,x,ry,w,&[70.],a);
    let base=crate::theme::palette();
    c.rrect(x+12.,ry+9.,114.,52.,(radius*0.64).min(26.),base.bg,a);
    c.circle(x+34.,ry+35.,6.,base.accent,a);
    c.rrect(x+48.,ry+28.,58.,4.,2.,base.fg,a*0.86);
    c.rrect(x+48.,ry+39.,38.,3.,1.5,base.fg,a*0.42);
    let bw=(w-156.)/2.;
    let corner=if radius==12.{tr("Small","Nhỏ")}else if radius==34.{tr("Large","Lớn")}else{tr("Default","Mặc định")};
    let label=format!("{} · {corner}",tr("Corners","Bo góc"));
    button(c,cx,&label,x+134.,ry+16.,bw,38.,Hit::Extra(10),false,a,hits);
    let label=format!("{} · {:.0}%",tr("Motion","Chuyển động"),speed*100.);
    button(c,cx,&label,x+142.+bw,ry+16.,bw,38.,Hit::Extra(11),false,a,hits);
    ry+=70.+GAP;
    // ---- the tab bar: tap a button to hide / show it, drag it to move it
    let colored = tab_colors().0;
    card(c, x, ry, w, if colored { &[40.0, 40.0, 34.0][..] } else { &[40.0, 40.0][..] }, a);
    let label = match cx.hover {
        Some(Hit::TabChip(p)) => page_name(p),
        _ => tr("Tab bar", "Thanh tab"),
    };
    c.text(label, x + IN + 4.0, ry + 20.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let chips: Vec<_> = cx.page_order.iter().map(|&p| {
        let (code, fb) = page_icon(p);
        (code, fb, cx.hidden_pages & (1 << p), Hit::TabChip(p))
    }).collect();
    chip_row(c, cx, (x+98., ry, w-98.), &chips, cx.dragging_chip.map(Hit::TabChip), a, hits);
    // ---- the icons' colors: on / off, back to the defaults, and a dot under each icon (a
    // click gives it the next color)
    let mid = ry + 60.0;
    c.text(tr("Colored icons", "Icon màu"), x + IN + 4.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    toggle(c, cx, x + w - IN, mid, colored, Hit::Extra(13), a, hits);
    if colored {
        let bw = c.text_width(tr("Default", "Mặc định"), 11.5) + 22.0;
        button(c, cx, tr("Default", "Mặc định"), x + w - IN - 96.0 - bw, mid - 14.0, bw, 28.0, Hit::Extra(14), false, a, hits);
        let mid = ry + 97.0;
        let n = chips.len() as f32;
        let step = ((w - 98.0 - 2.0 * IN + 4.0) / n).min(42.0);
        let x0 = x + w - IN - step * n + 2.0;
        for (i, &p) in cx.page_order.iter().enumerate() {
            let dx = x0 + step * i as f32 + (step - 4.0) / 2.0;
            let hit = Hit::Extra(TAB_COLOR_HIT + p);
            let r = 7.0 + 1.5 * cx.hv(hit);
            c.circle(dx, mid, r + 2.0, WHITE, a * 0.12 * cx.hv(hit));
            c.circle(dx, mid, r, page_color(p), a * if cx.hidden_pages & (1 << p) != 0 { 0.35 } else { 1.0 });
            hits.add(dx - 11.0, mid - 13.0, 22.0, 26.0, hit);
        }
        c.text(tr("Click a dot to recolor", "Bấm chấm để đổi màu"), x + IN + 4.0, mid, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    }
    ry += if colored { 114.0 } else { 80.0 } + GAP;
    // ---- the island with music: wave, effect, color, background pictures
    menu = music_look(c, cx, (x, ry, w), a, hits).or(menu);
    menu
}


/// Settings → Eyes: compact when idle, the style, color and personality of the eyes.
mod studio_ui;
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
    let eh = 46.0;
    let designing = eyes::style() == eyes::DESIGN;
    let editor_h = if designing { 124.0 } else { 108.0 };
    let preview = eyes::Eyes { look: (0.0, 0.0), blink: 0.0, mood: eyes::Mood::Normal, charging: false, t: 0.0 };
    let names = eyes::style_names();
    let cell = w / eyes::STYLES as f32;
    for (slot, style) in eyes::ORDER.into_iter().enumerate() {
        let mid = x + (slot as f32 + 0.5) * cell;
        let hit = Hit::Set(Setting::EyeStyle(style));
        let active = eyes::style() == style;
        c.rrect(mid - cell / 2.0 + 1.5, ry + 2.0, cell - 3.0, 56.0, 8.0, WHITE, a * (if active { 0.16 } else { 0.055 } + 0.055 * cx.hv(hit)));
        if style == eyes::OFF {
            c.text("9:41", mid, ry + 19.0, 11.0, 0.5, 0.5, WHITE, a * 0.7);
        } else {
            eyes::draw_as(c, preview, mid, ry + 19.0, a, style, eyes::color());
        }
        c.text(names[style], mid, ry + 39.0, 11.5, 0.5, 0.5, WHITE, a * if active { 1.0 } else { 0.78 });
        if active {
            c.rrect(mid - 9.0, ry + 51.0, 18.0, 3.0, 1.5, theme::BASE_ACCENT, a);
        }
        hits.add(mid - cell / 2.0, ry, cell, 60.0, hit);
    }
    ry += 60.0;
    card(c, x, ry, w, &[eh, editor_h], a);
    c.text(tr("Color", "Màu mắt"), x + IN + 4.0, ry + eh / 2.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let mid = ry + eh / 2.0;
    let n = eyes::COLORS.len();
    for (i, col) in eyes::COLORS.iter().enumerate() {
        let dx = right - 135.0 - (n - 1 - i) as f32 * 28.0;
        let set = Setting::EyeColor(i);
        ring(c, dx, mid, 7.5, eyes::color() == i, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 7.5, theme::eye_color(*col), a);
        hits.add(dx - 13.0, mid - 13.0, 26.0, 26.0, Hit::Set(set));
    }
    let custom = Hit::Set(Setting::EyeColor(eyes::CUSTOM));
    let rgb = eyes::rgb(eyes::CUSTOM);
    let selected = eyes::color() == eyes::CUSTOM;
    c.rrect(right - 111.0, mid - 15.0, 116.0, 30.0, 7.0, WHITE, a * (if selected { 0.13 } else { 0.05 } + 0.05 * cx.hv(custom)));
    ring(c, right - 94.0, mid, 7.5, selected, cx.hv(custom));
    c.circle(right - 94.0, mid, 7.5, rgb, a);
    c.text(tr("Custom", "Tùy chỉnh"), right - 43.0, mid, 12.5, 0.5, 0.5, WHITE, a);
    hits.add(right - 111.0, mid - 16.0, 116.0, 32.0, custom);
    ry += eh;
    let [r, g, b] = rgb;
    let (px, py, hex_x, hex_y) = if designing {
        let labels = [tr("Width", "Chiều rộng"), tr("Height", "Chiều cao"), tr("Rounding", "Bo góc"), tr("Spacing", "Khoảng cách")];
        let values = eyes::shape();
        let (bx, bw) = (x + 108.0, w * 0.5 - 166.0);
        for (i, name) in labels.iter().enumerate() {
            let hit = Hit::EyeShape(i as u8);
            let mid = ry + 20.0 + 28.0 * i as f32;
            let fill = bw * values[i] as f32 / 100.0;
            c.text(name, x + IN + 4.0, mid, 12.0, 0.0, 0.5, WHITE, a * 0.9);
            c.rrect(bx, mid - 2.5, bw, 5.0, 2.5, WHITE, a * 0.16);
            c.rrect(bx, mid - 2.5, fill, 5.0, 2.5, theme::BASE_ACCENT, a);
            c.circle(bx + fill, mid, 6.5 + cx.hv(hit), WHITE, a);
            c.text(&format!("{}%", values[i]), bx + bw + 43.0, mid, 11.5, 1.0, 0.5, WHITE, a * 0.75);
            hits.add(bx - 6.0, mid - 13.0, bw + 12.0, 26.0, hit);
        }
        let center = x + w * 0.5;
        c.rect(center, ry + 14.0, 1.0, 96.0, WHITE, a * 0.12);
        (center + 101.0, ry + 20.0, center + 181.0, ry + 20.0)
    } else {
        (x + 66.0, ry + 39.0, x + 66.0, ry + 76.0)
    };
    let ph = if designing { 24.0 } else { 36.0 };
    c.rrect(px - 36.0, py - ph / 2.0, 72.0, ph, ph / 2.0, BLACK, a);
    eyes::draw_as(c, preview, px, py, a, if eyes::off() { 0 } else { eyes::style() }, eyes::CUSTOM);
    c.text(&format!("#{r:02X}{g:02X}{b:02X}"), hex_x, hex_y, 12.5, 0.5, 0.5, WHITE, a * 0.85);
    hits.add(px - 36.0, py - ph / 2.0, 72.0, ph, custom);
    for (i, label) in ["R", "G", "B"].iter().enumerate() {
        let hit = Hit::EyeTune(i as u8);
        let mid = ry + if designing { 48.0 + 28.0 * i as f32 } else { 22.0 + 32.0 * i as f32 };
        let bx = if designing { x + w * 0.5 + 51.0 } else { x + 164.0 };
        let bw = right - bx - 46.0;
        let mut lo = rgb;
        let mut hi = rgb;
        lo[i] = 0;
        hi[i] = 255;
        c.text(label, bx - 24.0, mid, 12.5, 0.5, 0.5, WHITE, a * 0.8);
        c.text(&rgb[i].to_string(), right, mid, 12.5, 1.0, 0.5, WHITE, a * 0.9);
        c.fill_hgrad(draw::rrect_path(bx, mid - 4.0, bw, 8.0, 4.0), bx, lo, bx + bw, hi, a);
        let knob = bx + bw * rgb[i] as f32 / 255.0;
        c.circle(knob, mid, 8.0 + cx.hv(hit), WHITE, a);
        c.circle(knob, mid, 5.5, rgb, a);
        hits.add(bx - 6.0, mid - 14.0, bw + 12.0, 28.0, hit);
    }
    ry += editor_h + GAP;
    card(c, x, ry, w, &[ROW_H; 4], a);
    let moods = [
        (tr("Calm", "Điềm tĩnh"), Setting::EyeMood(0)),
        (tr("Normal", "Bình thường"), Setting::EyeMood(1)),
        (tr("Lively", "Lanh lợi"), Setting::EyeMood(2)),
    ];
    let s = eyes::speed(0);
    let preset = eyes::speed(2) == s && (!eyes::blinking() || eyes::speed(1) == s);
    let now = if preset { Setting::EyeMood(s) } else { Setting::EyeMood(9) };
    menu = pick_row(c, cx, 13, tr("Personality", "Tính cách"), (x, ry, w), &moods, now, tr("Custom", "Tuỳ chỉnh"), a, hits).or(menu);
    ry += ROW_H;
    let speeds = [
        (tr("Slow", "Chậm"), Setting::EyeBlink(0, 0)),
        (tr("Normal", "Vừa"), Setting::EyeBlink(0, 1)),
        (tr("Fast", "Nhanh"), Setting::EyeBlink(0, 2)),
    ];
    menu = pick_row(c, cx, 18, tr("Blink speed", "Tốc độ chớp mắt"), (x, ry, w), &speeds, Setting::EyeBlink(0, s), "", a, hits).or(menu);
    ry += ROW_H;
    let rates = [
        (tr("Rarely", "Thưa"), Setting::EyeBlink(1, 0)),
        (tr("Normal", "Vừa"), Setting::EyeBlink(1, 1)),
        (tr("Often", "Thường xuyên"), Setting::EyeBlink(1, 2)),
        (tr("Never", "Không chớp"), Setting::EyeBlink(1, 3)),
    ];
    menu = pick_row(c, cx, 19, tr("Blink frequency", "Tần suất chớp mắt"), (x, ry, w), &rates, Setting::EyeBlink(1, eyes::speed(1)), "", a, hits).or(menu);
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::EyeBounce)), a);
    row_label(c, tr("Bounce to the bass", "Nhún theo nhịp bass"), x, ry, a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::EyeBounce));
    switch(c, cx, right, ry + ROW_H / 2.0, eyes::bounce(), Setting::EyeBounce, a, hits);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::Minimal)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::Minimal));
    row_label(c, tr("Only the eyes when idle", "Chỉ hiện mắt khi nghỉ"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, cx.ui.1, Setting::Minimal, a, hits);
    studio_ui::rows(c,cx,(x,ry+ROW_H+GAP,w),a,hits,2);
    menu
}

/// Look → the island with music: its wave, effect and their color, then the background as a
/// grid of small pictures (a click puts one on; the last tile is the user's own picture).
fn music_look(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let mut menu = None;
    let m = &cx.music;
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
    menu = pick_row(c, cx, 15, tr("Music effect", "Hiệu ứng nhạc"), (x, ry, w), &effects, Setting::MusicFx(m.fx), "", a, hits).or(menu);
    ry += ROW_H;
    let colors = [(tr("Album art", "Ảnh bìa"), Setting::FxColor(0)), (tr("Theme", "Chủ đề"), Setting::FxColor(1))];
    menu = pick_row(c, cx, 16, tr("Color", "Màu"), (x, ry, w), &colors, Setting::FxColor(m.color), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    ry=studio_ui::rows(c,cx,(x,ry,w),a,hits,1);
    // the background: every picture side by side, the user's own after the built-in ones and a
    // "+" to add one more; the chosen one ringed in the accent
    use crate::backdrop::{OWN, OWN_MAX};
    #[derive(Clone, Copy)]
    enum Tile {
        Built(usize),
        Own(usize),
        Add,
    }
    let names = crate::backdrop::names();
    let mut tiles: Vec<Tile> = (0..OWN).map(Tile::Built).collect();
    tiles.extend((0..m.files.len()).map(Tile::Own));
    if m.files.len() < OWN_MAX {
        tiles.push(Tile::Add);
    }
    let n = tiles.len();
    let cols = 5usize;
    let rows = n.div_ceil(cols);
    let tg = 10.0;
    let tw = (w - 2.0 * IN + 6.0 - (cols as f32 - 1.0) * tg) / cols as f32;
    let th = (tw * 0.6).round();
    let cell = th + 24.0;
    let gh = 30.0 + rows as f32 * (cell + 4.0) + 6.0;
    c.rrect(x, ry, w, gh, 14.0, WHITE, a * 0.06);
    c.text(tr("Background", "Nền"), x + IN + 4.0, ry + 16.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let kept = format!("{}/{OWN_MAX}", m.files.len());
    c.text(&format!("{} {kept}", tr("Your pictures", "Ảnh của bạn")), right, ry + 16.0, 11.0, 1.0, 0.5, WHITE, a * 0.45);
    let media = cx.info.media.as_ref();
    let key = media.map(|m| format!("{}|{}", m.title, m.artist)).unwrap_or_default();
    let cover = media.and_then(|m| m.cover.as_deref().map(|v| v.as_slice()));
    for (k, tile) in tiles.iter().enumerate() {
        let (col, row) = (k % cols, k / cols);
        let (tx, ty) = (x + IN - 3.0 + col as f32 * (tw + tg), ry + 30.0 + row as f32 * (cell + 4.0));
        let (set, on, name) = match *tile {
            Tile::Built(i) => (Setting::Backdrop(i), m.backdrop == i, names[i].to_string()),
            Tile::Own(j) => (Setting::BackdropOwn(j), m.backdrop == OWN && m.file == m.files[j], format!("{} {}", tr("Picture", "Ảnh"), j + 1)),
            Tile::Add => (Setting::BackdropPick, false, tr("Add picture", "Thêm ảnh").to_string()),
        };
        let hov = cx.hv(Hit::Set(set)).max(match *tile {
            Tile::Own(j) => cx.hv(Hit::Set(Setting::BackdropDel(j))),
            _ => 0.0,
        });
        if on {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, th + 6.0, 12.0, cx.accent, a);
        } else if hov > 0.0 {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, th + 6.0, 12.0, WHITE, a * 0.25 * hov);
        }
        let Some(shape) = draw::rrect_path(tx, ty, tw, th, 9.0) else { continue };
        let pm = match *tile {
            Tile::Built(i) => crate::backdrop::get(i, cover, &key, cx.accent, &m.file),
            Tile::Own(j) => crate::backdrop::get(OWN, None, "", cx.accent, &m.files[j]),
            Tile::Add => None,
        };
        match (&pm, *tile) {
            (Some(pm), _) => {
                c.fill(Some(shape.clone()), BLACK, a);
                c.fill_pixmap(Some(shape), pm, (tx, ty, tw, th), a);
            }
            (None, Tile::Add) => {
                // a plus that opens the picker; the picture picked is kept here
                c.rrect(tx, ty, tw, th, 9.0, WHITE, a * mix(0.08, 0.14, hov));
                ic(c, '\u{E710}', "+", tx + tw / 2.0, ty + th / 2.0, 14.0, WHITE, a * 0.7);
            }
            _ => c.fill(Some(shape), BLACK, a),
        }
        // a hint of the island on it: a cover and two lines
        if pm.is_some() || matches!(tile, Tile::Built(0)) {
            let s = th / 60.0;
            c.rrect(tx + 8.0 * s, ty + 9.0 * s, 14.0 * s, 14.0 * s, 3.0 * s, cx.accent, a * 0.9);
            c.rrect(tx + 27.0 * s, ty + 11.0 * s, (tw - 40.0 * s).max(8.0) * 0.8, 3.0 * s, 1.5 * s, WHITE, a * 0.85);
            c.rrect(tx + 27.0 * s, ty + 18.0 * s, (tw - 40.0 * s).max(8.0) * 0.5, 2.5 * s, 1.2 * s, WHITE, a * 0.5);
        }
        let label = c.fit(&name, 11.0, tw + 4.0);
        c.text(&label, tx + tw / 2.0, ty + th + 12.0, 11.0, 0.5, 0.5, WHITE, a * if on { 0.95 } else { 0.6 });
        hits.add(tx - 3.0, ty - 3.0, tw + 6.0, cell, Hit::Set(set));
        // the user's pictures: a small × in the corner, on hover, takes one off
        if let Tile::Own(j) = *tile {
            let del = Setting::BackdropDel(j);
            if hov > 0.0 {
                let (dx, dy, dr) = (tx + tw - 9.0, ty + 9.0, 8.0);
                c.circle(dx, dy, dr + 1.0, BLACK, a * 0.55 * hov);
                c.circle(dx, dy, dr, WHITE, a * mix(0.18, 0.32, cx.hv(Hit::Set(del))) * hov);
                ic(c, '\u{E711}', "×", dx, dy, 8.0, WHITE, a * hov);
            }
            hits.add(tx + tw - 19.0, ty - 1.0, 20.0, 20.0, Hit::Set(del));
        }
    }
    menu
}

/// Settings → Music: what rides beside the lyric, which players count, Discord, the wide panel.
fn music_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let menu = None;
    let m = &cx.music;

    // while a song plays: what rides beside the lyric, and which players count
    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Beside the lyric", "Hiện cạnh lời hát"), x, ry, a);
    hits.add(x,ry,w,ROW_H,Hit::Hint(Setting::LyricExtra(0)));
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

    // the Home page: wide with tools and pinned apps, or the compact card
    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::HomeWide)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::HomeWide));
    row_label(c, tr("Wide panel (Home: tools, pinned apps)", "Bảng rộng (trang Chính có công cụ, app ghim)"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, m.home_wide, Setting::HomeWide, a, hits);

    menu
}

/// Settings → Discord: Discord itself (and how it answers), then a switch for each player or site.
fn discord_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::discord::{SOURCES, on, source_on, status};
    let right = x + w - IN;
    // a row's name, and under it a smaller line
    let two = |c: &mut Canvas, ry: f32, name: &str, sub: &str, k: f32| {
        let mid = ry + ROW_H / 2.0;
        c.text(name, x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95 * k);
        let sub = c.fit(sub, 11.5, w - 2.0 * IN - 62.0);
        c.text(&sub, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.7 * k);
    };
    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::Discord)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::Discord));
    two(c, ry, tr("Show on Discord", "Hiện lên Discord"), &status(), 1.0);
    switch(c, cx, right, ry + ROW_H / 2.0, on(), Setting::Discord, a, hits);
    ry += ROW_H + GAP;

    caption(c, tr("What to show", "Hiện những gì"), x, ry, a);
    ry += 18.0;
    card(c, x, ry, w, &[ROW_H; SOURCES.len()], a);
    // (with Discord off, every source waits for it)
    let k = if on() { 1.0 } else { 0.5 };
    for (i, (_, _, en, vi, about_en, about_vi)) in SOURCES.iter().enumerate() {
        let set = Setting::DiscordSrc(i as u8);
        row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(set)), a);
        hits.add(x, ry, w, ROW_H, Hit::Set(set));
        // videos are not followed at all with "Music apps only"
        let sub = if i >= 3 && cx.music.only {
            tr("Turn off Music apps only (Music) to detect videos", "Tắt “Chỉ app nghe nhạc” (mục Nhạc) để nhận video")
        } else {
            tr(about_en, about_vi)
        };
        two(c, ry, tr(en, vi), sub, k);
        switch(c, cx, right, ry + ROW_H / 2.0, source_on(i), set, a, hits);
        ry += ROW_H;
    }
    None
}

/// A row of choices ending at `right`, each `seg_w` wide; `chosen` is filled.
fn segments(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, seg_w: f32, items: &[(&str, Setting)], chosen: Setting, a: f32, hits: &mut Hits) {
    let h = 22.0;
    let total = seg_w * items.len() as f32;
    let x0 = right - total;
    c.rrect(x0, mid - h / 2.0, total, h, h / 2.0, WHITE, a * 0.08);
    let (pos, shown) = pill(mkey("seg", items.first().map(|i| i.1)), items.iter().position(|i| i.1 == chosen));
    for (i, (_, set)) in items.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        if *set != chosen && cx.hv(Hit::Set(*set)) > 0.0 {
            c.rrect(sx + 2.0, mid - h / 2.0 + 2.0, seg_w - 4.0, h - 4.0, (h - 4.0) / 2.0, WHITE, a * 0.14 * cx.hv(Hit::Set(*set)));
        }
    }
    if shown > 0.0 {
        c.rrect(x0 + seg_w * pos + 2.0, mid - h / 2.0 + 2.0, seg_w - 4.0, h - 4.0, (h - 4.0) / 2.0, WHITE, a * 0.92 * shown);
    }
    for (i, (text, set)) in items.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let on = *set == chosen;
        let k = chosen_k(pos, i, shown);
        let t = c.fit(text, 11.0, seg_w - 8.0);
        c.text(&t, sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
        if !on {
            hits.add(sx, mid - h / 2.0 - 4.0, seg_w, h + 8.0, Hit::Set(*set));
        }
    }
}

/// The settings window's switch: "On" / "Off" beside it, an outlined track that fills with the
/// accent as the knob slides over (and grows a little).
fn wide_switch(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, hit: Hit, a: f32) {
    let (w, h) = (40.0, 20.0);
    let x0 = right - w;
    let hov = cx.hv(hit);
    let t = glide(mkey("switch", hit), on as u8 as f32);
    let k = t.clamp(0.0, 1.0);
    let accent = crate::theme::BASE_ACCENT;
    if k < 1.0 {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, WHITE, a * mix(0.55, 0.75, hov) * (1.0 - k));
        c.rrect(x0 + 1.0, mid - h / 2.0 + 1.0, w - 2.0, h - 2.0, h / 2.0 - 1.0, BLACK, a * 0.85 * (1.0 - k));
        c.rrect(x0 + 1.0, mid - h / 2.0 + 1.0, w - 2.0, h - 2.0, h / 2.0 - 1.0, WHITE, a * 0.04 * hov * (1.0 - k));
    }
    if k > 0.0 {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, accent, a * k * mix(1.0, 0.9, hov));
    }
    let r = mix(5.0, 6.5, k) + hov;
    let kx = x0 + h / 2.0 + (w - h) * t;
    c.circle(kx, mid, r, mix_rgb(WHITE, [18, 18, 22], k), a * mix(0.8, 1.0, k));
    let word = if on { tr("On", "Bật") } else { tr("Off", "Tắt") };
    c.text(word, x0 - 10.0, mid, 13.0, 1.0, 0.5, WHITE, a * 0.85);
}

/// An on / off switch ending at `right`.
fn switch(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, set: Setting, a: f32, hits: &mut Hits) {
    knob_switch(c, cx, right, mid, on, Hit::Set(set), a);
    hits.add(right - 42.0, mid - 13.0, 48.0, 26.0, Hit::Set(set));
}

/// An on / off switch: the knob slides over (a little past, then back) as the green fills in.
fn knob_switch(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, hit: Hit, a: f32) {
    if BUTTONS.with(|b| b.get()) {
        return wide_switch(c, cx, right, mid, on, hit, a);
    }
    let (w, h) = (36.0, 21.0);
    let x0 = right - w;
    let hov = cx.hv(hit);
    let t = glide(mkey("switch", hit), on as u8 as f32);
    let k = t.clamp(0.0, 1.0);
    if k < 1.0 {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, WHITE, a * mix(0.18, 0.28, hov) * (1.0 - k));
    }
    if k > 0.0 {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, GREEN, a * k);
    }
    let r = h / 2.0 - 2.5;
    // on the way the knob stretches a little, like a drop of something
    let travel = w - h;
    let kx = x0 + h / 2.0 + travel * t;
    let stretch = 5.0 * (1.0 - (2.0 * k - 1.0).abs());
    let left = kx - r - stretch * (1.0 - k);
    c.rrect(left, mid - r, 2.0 * r + stretch, 2.0 * r, r, WHITE, a);
}

// ---------------------------------------------------------------- reminders

fn alarm_slots(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, width: f32, h: f32, a: f32, hits: &mut Hits) {
    let count = cx.alarm_count;
    let more = count < cx.alarms.len();
    let n = cx.alarms.len() as f32;
    // the last column deletes the selected alarm (a bin, apart from the time's − / +)
    let tw = if h > 20. { 40. } else { width / (n + 1.) };
    let step = (width - tw) / n;
    let tx = x + width - tw;
    let hot = cx.hv(Hit::AlarmDel);
    c.rrect(tx + 1., mid - h * 0.5, tw - 2., h, h * 0.36, WHITE, a * (0.05 + 0.1 * hot));
    ic(c, IC_TRASH, "×", tx + tw / 2., mid, if h > 20. { 13. } else { 10. },
        if hot > 0. { [255, 135, 125] } else { WHITE }, a * if hot > 0. { 1. } else { 0.6 });
    hits.add(tx, mid - h * 0.5, tw, h, Hit::AlarmDel);
    if more {
        let left = x + step * count as f32;
        let bw = if h > 20. { 40. } else { step };
        c.rrect(left+1.,mid-h*0.5,bw-2.,h,h*0.36,GREEN,a*(0.14+0.14*cx.hv(Hit::AlarmAdd)));
        let r = h.min(bw)*0.22;
        c.rrect(left+bw/2.-r,mid-0.9,2.*r,1.8,0.9,GREEN,a);
        c.rrect(left+bw/2.-0.9,mid-r,1.8,2.*r,0.9,GREEN,a);
        hits.add(left,mid-h*0.5,bw,h,Hit::AlarmAdd);
    }
    for (i, alarm) in cx.alarms[..count].iter().enumerate() {
        let hit = Hit::AlarmSlot(i);
        let left = x + i as f32 * step;
        let selected = i == cx.alarm_slot;
        let color = if alarm.on { crate::TIMER_FOCUS } else { WHITE };
        c.rrect(left + 1.0, mid - h * 0.5, step - 2.0, h, h * 0.36, color,
            a * if selected { 0.25 } else { 0.05 + 0.1 * cx.hv(hit) });
        let text = if step >= 57.0 { crate::remind::hhmm(alarm.at) } else { (i + 1).to_string() };
        c.text(&text, left + step * 0.5, mid, if h > 20.0 { 12.5 } else { 11.0 },
            0.5, 0.5, color, a * if selected || alarm.on { 1.0 } else { 0.6 });
        if selected {
            c.rrect(left + step * 0.3, mid + h * 0.5 - 1.5, step * 0.4, 1.5, 0.75, color, a);
        }
        hits.add(left, mid - h * 0.5, step, h, hit);
    }
}

fn todo_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let right = x + w;
    // the alarm and the break reminder share a card, like the settings rows
    c.rrect(x - 6.0, y - 4.0, w + 12.0, 70.0, 12.0, WHITE, a * 0.06);
    c.rect(x + 6.0, y + 31.0, w - 12.0, 1.0, WHITE, a * 0.07);
    // the alarm: icon, label, time with - / +, switch
    let mid = y + 14.0;
    let alarm = cx.alarms[cx.alarm_slot];
    let (on, at) = (alarm.on, alarm.at);
    alarm_slots(c, cx, x + 22.0, mid - 8.0, (w - 180.0).min(150.0), 17.0, a, hits);
    ic(c, crate::remind::IC_ALARM, "A", x + 9.0, mid, 15.0, if on { crate::TIMER_FOCUS } else { WHITE }, a);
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
    hits.add(nx - 4.0, mid + 1.0, room + 8.0, 15.0, Hit::AlarmLabel);
    toggle(c, cx, right, mid, on, Hit::AlarmToggle, a, hits);
    let tx = right - 38.0 - 14.0 - 22.0 - 52.0 - 22.0;
    for (up, bx) in [(false, tx + 11.0), (true, tx + 22.0 + 52.0 + 11.0)] {
        let hov = cx.hv(Hit::AlarmStep(up));
        let k = bump(cx, Hit::AlarmStep(up));
        c.circle(bx, mid, 11.0 * k, WHITE, a * mix(0.12, 0.24, hov));
        // minus / plus drawn as bars
        c.rrect(bx - 5.0 * k, mid - k, 10.0 * k, 2.0 * k, k, WHITE, a);
        if up {
            c.rrect(bx - k, mid - 5.0 * k, 2.0 * k, 10.0 * k, k, WHITE, a);
        }
        hits.add(bx - 13.0, mid - 13.0, 26.0, 26.0, Hit::AlarmStep(up));
    }
    // the time: click it and type one (7:30, 0730, or just the hour)
    num_field(c, cx, N_ALARM, &crate::remind::hhmm(at), (tx + 22.0 + 26.0, mid), 0.5, 17.0, if on { 1.0 } else { 0.55 }, a, hits);

    // the break reminder
    let mid = y + 48.0;
    ic(c, crate::remind::IC_EYE, "E", x + 9.0, mid, 15.0, WHITE, a * 0.8);
    c.text(tr("Break reminder", "Nhắc nghỉ mắt"), x + 26.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    let seg_w = 38.0;
    let n = crate::remind::BREAKS.len() as f32;
    let x0 = right - seg_w * n;
    c.rrect(x0, mid - 11.0, seg_w * n, 22.0, 11.0, WHITE, a * 0.08);
    let (pos, shown) = pill(mkey("breaks", 0), crate::remind::BREAKS.iter().position(|m| *m == cx.break_every));
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        if cx.break_every != *m && cx.hv(Hit::Break(*m)) > 0.0 {
            c.rrect(x0 + seg_w * i as f32 + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.14 * cx.hv(Hit::Break(*m)));
        }
    }
    if shown > 0.0 {
        c.rrect(x0 + seg_w * pos + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.92 * shown);
    }
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let k = chosen_k(pos, i, shown);
        let t = if *m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m}'") };
        c.text(&t, sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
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
        let hov = matches!(cx.hover, Some(Hit::TodoToggle(j)) | Some(Hit::TodoDel(j)) | Some(Hit::TodoPin(j)) | Some(Hit::TodoRemind(j)) if j == i);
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
        // the pin and the reminder: shown when set, or under the cursor
        let now = crate::remind::unix_now();
        let bx = right - 34.0;
        let when = (t.at > now).then(|| crate::remind::left_text(t.at, now));
        let rw = when.as_ref().map_or(22.0, |s| c.text_width(s, 10.0) + 28.0);
        let rx = bx - rw - 5.0;
        if hov || when.is_some() {
            let on = when.is_some();
            c.rrect(rx, mid - 10.0, rw, 20.0, 10.0, if on { [255, 200, 80] } else { WHITE }, a * if on { 0.9 } else { mix(0.06, 0.16, cx.hv(Hit::TodoRemind(i))) });
            ic(c, '\u{EA8F}', "R", rx + 11.0, mid, 10.0, if on { BLACK } else { WHITE }, a * 0.9);
            if let Some(s) = &when {
                c.text(s, rx + 20.0, mid, 10.0, 0.0, 0.5, BLACK, a);
            }
            hits.add(rx, mid - 11.0, rw, 22.0, Hit::TodoRemind(i));
        }
        if hov || t.pin {
            c.circle(bx + 10.0, mid, 10.0, if t.pin { [90, 170, 255] } else { WHITE }, a * if t.pin { 0.9 } else { mix(0.06, 0.16, cx.hv(Hit::TodoPin(i))) });
            ic(c, if t.pin { IC_PINNED } else { IC_PIN }, "P", bx + 10.0, mid, 10.0, WHITE, a * 0.95);
            hits.add(bx, mid - 11.0, 21.0, 22.0, Hit::TodoPin(i));
        }
        let label = c.fit(&t.text, 12.5, rx - x - 32.0);
        let alpha = if t.done { 0.4 } else { 0.9 };
        c.text(&label, x + 24.0, mid, 12.5, 0.0, 0.5, WHITE, a * alpha);
        if t.done {
            let lw = c.text_width(&label, 12.5);
            c.rrect(x + 24.0, mid - 0.5, lw, 1.2, 0.6, WHITE, a * 0.45);
        }
        hits.add(x - 4.0, ry, rx - x - 2.0, row, Hit::TodoToggle(i));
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
    knob_switch(c, cx, right, mid, on, hit, a);
    hits.add(right - 42.0, mid - 15.0, 48.0, 30.0, hit);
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
pub const TOOL_SHARPEN: u8 = 7;

fn tool_name(t: u8) -> &'static str {
    match t {
        TOOL_PLAIN => tr("Plain text", "Chữ trơn"),
        TOOL_UPPER => tr("UPPER", "VIẾT HOA"),
        TOOL_LOWER => tr("lower", "viết thường"),
        TOOL_NO_ACCENTS => tr("No accents", "Bỏ dấu"),
        TOOL_JOIN => tr("Join lines", "Gộp dòng"),
        TOOL_QR => "QR",
        TOOL_SHARPEN => tr("Sharpen", "Làm nét"),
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
    /// video / music, not images
    pub media: bool,
    /// PDFs: pictures of their pages, or their text
    pub pdf: bool,
}

/// The converter over the whole panel: format, size, quality, then Convert / Cancel.
fn conv_sheet(c: &mut Canvas, cx: &Ctx, cv: &ConvView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::convert::{FORMATS, MEDIA, PDF, TXT, quality_names, size_names};
    // everything under it is dimmed and does not react
    c.rrect(x, y, w, h, 48.0, BLACK, a * 0.72); // the open island's corner radius
    hits.add(x, y, w, h, Hit::ConvBlock);
    let (cw, ch) = (w - 28.0, 262.0);
    let (cx0, cy0) = (x + 14.0, y + (h - ch) / 2.0);
    c.rrect(cx0, cy0, cw, ch, 22.0, [28, 28, 32], a);
    let (lx, right) = (cx0 + 18.0, cx0 + cw - 18.0);
    ic(c, if cv.pdf { '\u{E8A5}' } else if cv.media { '\u{E8B2}' } else { IC_IMAGE }, "", lx + 9.0, cy0 + 28.0, 16.0, WHITE, a);
    let title = if cv.pdf { tr("Convert PDF", "Chuyển đổi PDF") } else if cv.media { tr("Convert video / music", "Đổi định dạng video / nhạc") } else { tr("Convert image", "Chuyển đổi ảnh") };
    c.text(title, lx + 26.0, cy0 + 22.0, 15.0, 0.0, 0.5, WHITE, a);
    let label = c.fit(&cv.label, 11.0, cw - 62.0);
    c.text(&label, lx + 26.0, cy0 + 40.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    let o = cv.opts;
    let row = |c: &mut Canvas, mid: f32, name: &str, dim: f32| c.text(name, lx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.8 * dim);
    let go_fmt;
    let note;
    if cv.pdf {
        use crate::convert::PDF_TO;
        let mid = cy0 + 76.0;
        row(c, mid, tr("Into", "Thành"), 1.0);
        let names = [tr("PNG pages", "Ảnh PNG"), tr("JPG pages", "Ảnh JPG"), tr("Text", "Chữ")];
        let f: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvPdf(i))).collect();
        segments(c, cx, right, mid, 72.0, &f, Setting::ConvPdf(o.pdf), a, hits);
        let txt = o.pdf == 2;
        let mid = cy0 + 112.0;
        row(c, mid, tr("Page width", "Độ rộng trang"), if txt { 0.45 } else { 1.0 });
        if txt {
            c.text(tr("Read at full size", "Đọc ở kích thước gốc"), right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = ["2000px", "1000px", "1920px", "1280px"];
            let s: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvSize(i))).collect();
            segments(c, cx, right, mid, 56.0, &s, Setting::ConvSize(o.size), a, hits);
        }
        let what = if txt {
            tr("The text read off each page, in a .txt file", "Đọc chữ trên từng trang, lưu ra file .txt")
        } else {
            tr("A picture of each page; several pages go in a folder", "Mỗi trang một ảnh; nhiều trang thì gom vào một thư mục")
        };
        let what = c.fit(what, 11.0, cw - 36.0);
        c.text(&what, lx, cy0 + 148.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
        note = tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên");
        go_fmt = PDF_TO[o.pdf.min(PDF_TO.len() - 1)];
    } else if cv.media {
        let mid = cy0 + 76.0;
        row(c, mid, tr("Format", "Định dạng"), 1.0);
        let f: Vec<(&str, Setting)> = MEDIA.iter().enumerate().map(|(i, n)| (*n, Setting::ConvMedia(i))).collect();
        segments(c, cx, right, mid, 50.0, &f, Setting::ConvMedia(o.media), a, hits);
        let mid = cy0 + 112.0;
        row(c, mid, tr("Quality", "Chất lượng"), 1.0);
        let names = if o.media == 0 { ["1080p", "720p", "480p"] } else { quality_names() };
        let q: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvQuality(i))).collect();
        segments(c, cx, right, mid, 52.0, &q, Setting::ConvQuality(o.quality), a, hits);
        let what = if o.media == 0 {
            tr("Picture and sound, never bigger than it is; 480p for a small file", "Giữ hình và tiếng, không phóng to; chọn 480p để file nhỏ")
        } else if o.media == 3 {
            tr("Only the sound, uncompressed (a big file)", "Chỉ lấy tiếng, không nén (file lớn)")
        } else if o.media == 4 {
            tr("Only the sound, lossless and smaller than WAV", "Chỉ lấy tiếng, không mất chất lượng, nhỏ hơn WAV")
        } else {
            tr("Only the sound, the picture is left out", "Chỉ lấy tiếng, bỏ phần hình")
        };
        let what = c.fit(what, 11.0, cw - 36.0);
        c.text(&what, lx, cy0 + 148.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
        note = tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên");
        go_fmt = MEDIA[o.media.min(MEDIA.len() - 1)];
    } else {
        let mid = cy0 + 76.0;
        row(c, mid, tr("Format", "Định dạng"), 1.0);
        let seg = ((right - lx - 72.0) / FORMATS.len() as f32).min(56.0);
        let f: Vec<(&str, Setting)> = FORMATS.iter().enumerate().map(|(i, n)| (*n, Setting::ConvFormat(i))).collect();
        segments(c, cx, right, mid, seg, &f, Setting::ConvFormat(o.format), a, hits);
        let txt = o.format == TXT;
        // size: the text is always read from the full picture
        let mid = cy0 + 112.0;
        row(c, mid, tr("Size", "Kích thước"), if txt { 0.45 } else { 1.0 });
        if txt {
            c.text(tr("Read at full size", "Đọc ở kích thước gốc"), right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = size_names();
            let s: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvSize(i))).collect();
            segments(c, cx, right, mid, 52.0, &s, Setting::ConvSize(o.size), a, hits);
        }
        // quality: PNG keeps every pixel, TXT has none
        let mid = cy0 + 148.0;
        // (TIFF and BMP keep every pixel too)
        let none = matches!(o.format, 0 | crate::convert::TIFF | crate::convert::BMP) || txt;
        row(c, mid, tr("Quality", "Chất lượng"), if none { 0.45 } else { 1.0 });
        if none {
            let t = if txt { tr("Text only", "Chỉ có chữ") } else { tr("Keeps every pixel", "Giữ nguyên từng điểm ảnh") };
            c.text(t, right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = quality_names();
            let q: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvQuality(i))).collect();
            segments(c, cx, right, mid, 52.0, &q, Setting::ConvQuality(o.quality), a, hits);
        }
        note = match o.format {
            PDF => tr("All the images in one PDF, a page each", "Các ảnh gộp thành một file PDF, mỗi ảnh một trang"),
            TXT => tr("The text in the image, saved as a .txt file", "Đọc chữ trong ảnh, lưu ra file .txt"),
            _ if cv.to_downloads => tr("Saved in Downloads\\mig, and put on the shelf", "Lưu vào Downloads\\mig và lên kệ"),
            _ => tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên"),
        };
        go_fmt = FORMATS[o.format.min(FORMATS.len() - 1)];
    }
    let note = c.fit(note, 11.0, cw - 36.0);
    c.text(&note, lx, cy0 + 180.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    let bw = (cw - 36.0 - 10.0) / 2.0;
    let by = cy0 + ch - 54.0;
    button(c, cx, tr("Cancel", "Huỷ"), lx, by, bw, 36.0, Hit::ConvCancel, false, a, hits);
    let go = format!("{} {go_fmt}", tr("Convert to", "Đổi sang"));
    button(c, cx, &go, lx + bw + 10.0, by, bw, 36.0, Hit::ConvGo, true, a, hits);
}

/// Every setting, for the search in Ask: (English, Vietnamese, settings page, more words to match).
pub const SETTINGS_INDEX: &[(&str, &str, u8, &str)] = &[
    ("Language", "Ngôn ngữ", 0, "english tieng viet language"),
    ("Widgets: pin left / right, show in the tab", "Widget: ghim trái / phải, hiện trong tab", SP_WIDGETS, "widget ghim pin week tuan moon trang battery cpu ram ping water"),
    ("Phone remote, over the internet", "Điều khiển bằng điện thoại, qua internet", SP_PHONE, "phone dien thoai relay internet remote qr"),
    ("Alarm, break reminder", "Báo thức, nhắc nghỉ mắt", SP_ALARM, "alarm bao thuc bao thuc gio nghi mat break reminder chuong"),
    ("Open by click or hover", "Mở bằng bấm hay rê chuột", 0, "hover click re chuot"),
    ("Position: top edge or taskbar", "Vị trí: mép trên hay thanh tác vụ", 0, "taskbar dock thanh tac vu"),
    ("Placed left / middle / right", "Đặt ở trái / giữa / phải", 0, "align canh"),
    ("Notifications", "Thông báo", 0, "notification an noi dung tat app"),
    ("Start with Windows", "Mở cùng Windows", 0, "autostart khoi dong"),
    ("Visible in captures", "Hiện trong ảnh chụp", 0, "screenshot chup man hinh capture"),
    ("Lock position", "Khoá vị trí", 0, "lock keo drag"),
    ("Reopen after a crash", "Tự mở lại khi lỗi", 0, "crash restart loi"),
    ("Update automatically", "Tự cập nhật", 0, "update cap nhat tu dong phien ban version moi"),
    ("Suggest features", "Gợi ý tính năng", 0, "tip goi y meo suggest"),
    ("Update", "Cập nhật", 0, "version phien ban update"),
    ("Theme colors", "Chủ đề màu", 1, "theme mau sac color"),
    ("Accent color", "Màu nhấn", 1, "accent mau"),
    ("Background tone", "Tông nền", 1, "tone nen toi dark"),
    ("Shape", "Kiểu dáng", 1, "skin notch pill dao noi"),
    ("Size", "Kích thước", 1, "size scale to nho zoom phong"),
    ("Panel: compact or wide", "Cỡ bảng: Gọn hay Rộng", 1, "panel bang rong gon wide compact tab"),
    ("Tab bar", "Thanh tab", 1, "tabs an hien"),
    ("Eye style", "Kiểu mắt", 2, "eyes mat custom tu tao robot tim sao cuoi chieu rong cao bo goc khoang cach"),
    ("Eye color", "Màu mắt", 2, "eyes mat mau rgb custom tuy chinh"),
    ("Blink speed", "Tốc độ chớp mắt", 2, "blink speed nhay mat chop mat"),
    ("Blink frequency", "Tần suất chớp mắt", 2, "never khong chop tat nhay mat"),
    ("Bounce to the bass", "Nhún theo nhịp bass", 2, "bass nhip nhac music eyes"),
    ("Personality", "Tính cách", 2, "mood toc do speed"),
    ("Only the eyes when idle", "Chỉ hiện mắt khi nghỉ", 2, "compact minimal gon nghi"),
    ("Beside the lyric", "Hiện cạnh lời hát", 3, "lyrics loi bai hat gio thoi tiet"),
    ("Music apps only", "Chỉ app nghe nhạc", 3, "music browser video nhac tiktok youtube"),
    ("Vinyl record","Đĩa Vinyl",1,"album anh bia dia xoay"),
    ("Slide on track change","Trượt khi chuyển bài",1,"slide anh bia"),
    ("Discord", "Discord", SP_DISCORD, "discord spotify youtube music soundcloud tiktok reels facebook instagram"),
    ("Music wave", "Sóng nhạc", 1, "wave song"),
    ("Music effect", "Hiệu ứng nhạc", 1, "effect hieu ung aurora eq"),
    ("Island background", "Nền island", 1, "backdrop nen anh hinh"),
    ("Settings file", "Tệp cài đặt", 0, "settings.ini thu muc file backup"),
    ("Restore defaults", "Khôi phục mặc định", 0, "reset dat lai mac dinh"),
    ("Hotkeys", "Phím tắt", SP_SHORTCUTS, "hotkey phim tat keyboard mic f10 quay man hinh ghi am record voice"),
    ("Click actions", "Bấm vào island làm gì", 4, "click chuot giua phai gesture"),
    ("Windows power modes", "Chế độ nguồn Windows", 4, "pin tiet kiem can bang hieu nang power"),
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
        SP_WIDGETS => tr("Widgets", "Widget"),
        SP_PHONE => tr("Phone", "Điện thoại"),
        SP_ALARM => tr("Alarm", "Báo thức"),
        SP_SHORTCUTS => tr("Shortcuts", "Phím tắt"),
        SP_DISCORD => tr("Discord", "Discord"),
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
/// The longest a timer round or break can be typed, minutes.
pub const TIMER_MAX: usize = 600;


#[cfg(test)]
mod tab_color_tests {
    use super::*;
    #[test]
    fn tab_colors_cycle_save_and_come_back() {
        set_tab_colors(true, [None; 16]);
        assert_eq!(page_color(T_HOME), [255, 214, 10]);
        // every page's own color is in the round, so a full round brings it back
        for p in 0..16 {
            assert!(TAB_PALETTE.contains(&default_page_color(p)), "page {p}");
        }
        assert!(tab_color_click(TAB_COLOR_HIT + T_HOME));
        assert_eq!(page_color(T_HOME), [255, 159, 10]);
        // kept: read back from the settings file
        *TAB_COLORS.lock().unwrap() = None;
        assert_eq!(page_color(T_HOME), [255, 159, 10]);
        for _ in 1..TAB_PALETTE.len() { tab_color_click(TAB_COLOR_HIT + T_HOME); }
        assert_eq!(tab_colors().1[T_HOME as usize], None);
        // off: all white; the defaults button clears every choice
        tab_color_click(TAB_COLOR_HIT + T_SUN);
        assert!(tab_color_click(13));
        assert_eq!(page_color(T_SUN), WHITE);
        tab_color_click(13);
        assert!(tab_color_click(14));
        assert_eq!(page_color(T_SUN), [255, 159, 10]);
        assert!(!tab_color_click(5));
    }
}
