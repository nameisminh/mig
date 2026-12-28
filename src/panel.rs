//! The open island: a tab bar with seven small pages and a settings page, plus the call pill.
//! Every clickable thing is recorded as a hit rect while drawing, so layout lives in one place.

use std::sync::Arc;

use crate::draw::{self, BLACK, Canvas, Rgb, WHITE};
use crate::i18n::{self, tr};
use crate::sys::{MediaCmd, SysInfo};
use crate::{CAM_GREEN, GREEN, MIC_ORANGE, RED, audio, remote, shelf, weather};

pub(crate) mod home;
mod hub;
pub use hub::{set_stats_days, site, stats_clear_click, stats_days};
mod sun;
mod tiles;
mod today;
mod icon_sets;
mod love_ui;
mod arrange;
pub use arrange::{PAGES_SET, arrange, arranging};
pub use love_ui::{love_called, love_copied, love_days, love_days_on, love_got, love_photo, love_line, love_log, love_said, love_plays, love_shot, love_unit, love_link, love_moods, love_song, love_sure, love_touch, love_words};
mod setwin;
mod widget;
mod desk;
mod ask_ui;
mod clip_ui;
mod controls_ui;
mod conv_ui;
mod motion;
mod pages;
mod peek_ui;
mod phone_ui;
mod preview;
mod shelf_ui;
mod studio_ui;
mod todo_ui;
pub use desk::tool_name as text_tool_name;
pub use setwin::{TOP as SW_TOP, WIN_H as SW_H, WIN_W as SW_W, dark_switch as sw_dark_switch, drag_zone as sw_drag_zone, drop_ground, settings_window};
pub use home::weather_icon;
use home::{bold, home_tab};
pub use widget::WidgetView;
use widget::widget_tab;
pub use ask_ui::*;
use clip_ui::*;
pub use controls_ui::*;
pub use conv_ui::*;
pub use motion::*;
use pages::*;
pub use peek_ui::*;
use phone_ui::*;
use preview::*;
pub use shelf_ui::*;
use todo_ui::*;

pub const TABS: u8 = 17;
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
/// what came in, what is next, what is left to do (beside Home)
pub const T_TODAY: u8 = 11;
/// the camera as a mirror (beside Controls and Shortcuts)
pub const T_MIRROR: u8 = 12;
/// screen time: the apps used today or this week (beside the widgets)
pub const T_STATS: u8 = 13;
/// AI chat sites, a tile each (beside Ask)
pub const T_AI: u8 = 14;
/// a translator like Google Translate (beside Ask)
pub const T_TRANSLATE: u8 = 15;
/// a couple's days (beside Weather)
pub const T_LOVE: u8 = 16;
/// How many pages there are numbers for.
const PAGE_IDS: usize = TABS as usize;
/// size setting choices, percent
/// The island's size range and step (Settings → Look), percent.
pub const SIZE_MIN: u32 = 80;
pub const SIZE_MAX: u32 = 150;
pub const SIZE_STEP: u32 = 5;

/// Groups control visibility. Each page can move independently, except the fixed settings gear.
pub const GROUPS: usize = 6;
pub const G_PAGES: [&[u8]; GROUPS] = [&[T_HOME, T_TODAY, T_WEATHER, T_LOVE], &[T_CONTROLS, T_LAUNCH, T_MIRROR], &[T_CLIP, T_SHELF], &[T_PHONE], &[T_ASK, T_TRANSLATE, T_AI, T_TODO], &[T_WIDGET, T_STATS]];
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

pub fn page_list(order: &[u8], hidden: u32) -> Vec<u8> {
    order.iter().copied().filter(|&p| hidden & (1 << p) == 0).collect()
}

pub fn expanded_hidden(groups: u8) -> u32 {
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

pub(crate) fn page_name(p: u8) -> &'static str {
    match p {
        T_HOME => tr("Home","Trang chính"),
        T_TODAY => tr("Today","Hôm nay"),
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
        T_LOVE => tr("Love & single days","Ngày yêu, độc thân"),
        _ => "AI",
    }
}

/// The pages one can go to, and their names.
pub fn page_names() -> Vec<(u8, &'static str)> {
    G_PAGES.iter().flat_map(|g| g.iter()).filter(|p| **p != T_SETTINGS).map(|&p| (p, page_name(p))).collect()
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
const IC_POWER: char = '\u{E7E8}';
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
    /// Controls: the list of apps with their volumes, shown or not; an app's volume; its mute
    Mixer,
    AppVol(u32),
    AppMute(u32),
    /// ... where sound comes out: the list of devices, one of them
    Outputs,
    Output(u32),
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
    /// the lyrics over the whole screen
    Stage,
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
    ClipKind(u8),
    /// a widget card held to be moved: (which grid, which card)
    WCard(u8, u8),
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
    /// a PDF's next page (true) or the one before
    PeekPage(bool),
    /// Today: a kept notification (its id) opens its app; link a calendar in Settings
    Note(u32),
    CalendarLink,
    /// Weather: a line of the city list (0: this computer's own place)
    Place(u8),
    TodoOpen,
    PeekBack,
    PeekImage,
    /// a picture in the document shown (its block)
    PeekPicture(usize),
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
    /// the recording pill: pause, or go on
    RecPause,
    /// Controls: the timed shutdown's page (and back), in so many minutes (0: call it off), the
    /// clock time a step later / earlier, and shut down at that time
    OffTile,
    /// ... the computer (false) or only the music (true)
    OffKind(bool),
    OffIn(u16),
    OffClock(bool),
    OffSet,
    /// the love page: the heart, a kiss, a hug… (love::HEART); a picture (of the second?); the
    /// count on the closed island; the first day is day 1
    LoveTouch(u8),
    LovePic(bool),
    LovePin,
    LoveFirst,
    /// ... what went between the two (or back); one of its lines, whole
    LoveLog(bool),
    LoveSaid(u8),
    /// ... the count in weeks, months, hours
    LoveUnit,
    /// ... what the two call each other in mig's lines
    LoveCall,
    /// ... the count as a picture, saved and copied
    LovePhoto,
    /// ... a picture for the other one, or from them (love_pic::CHOOSE…)
    LoveShot(u8),
    /// ... what is counted (love::mode)
    LoveMode(u8),
    /// ... what the two are to each other: one of love::BONDS, or past them what was typed
    LoveBond(u8),
    /// ... the words on show: copied, or put away; the couple's own days: their sheet, its next
    /// part, a name to begin with, add the one typed, take one away
    LoveLine(bool),
    /// the moods to choose from: open, or away; one of them (love::MOODS, from 1)
    LoveMoods(bool),
    LoveMood(u8),
    LoveDays(bool),
    LoveDaysMore,
    LoveDayName(u8),
    LoveDayAdd,
    LoveDayDel(u8),
    /// the love widget: to its page
    LoveOpen,
    /// two pages joined: the sheet for it, an invitation made (or copied again), the pasted one
    /// taken, alone again
    LoveLink(bool),
    LoveInvite,
    LoveJoin,
    LoveLeave,
    LoveSign(bool),
    LoveAside(u8),
    LoveOut,
    LoveWipe,
    LoveErase,
    /// ... the love count itself, once the password is typed
    LoveWipeDays,
    /// arranging the Controls page's buttons or the pages (arrange::NOW), and all as at first
    Arrange(u8),
    ArrangeReset,
    /// alarms page: a sound to work by (noise::KINDS)
    Noise(u8),
    /// Screen time: an app's limit a day (widgets::app_key of its name)
    AppLimit(u32),
    /// Controls: keep the computer awake (each click a longer time), take the USB drive out, the
    /// Wi-Fi's QR code
    Awake,
    EjectUsb,
    WifiQr,
    /// ... keep the window worked in above the others
    OnTop,
    /// Today: join the meeting of that event (index into ical::upcoming)
    Join(usize),
    /// a button on a card: Eject; the disk's (app_tools::DISK_*); cutting a video, 1 Save, 0 Cancel;
    /// join the event's meeting
    CardBtn(u8),
    /// cutting a video: its strip, with the two ends to drag
    Trim,
    /// the ringing alarm: snooze (true) or stop (false); a long recording: keep going or stop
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
    /// on that card: make a GIF of the recording
    ClipGif,
    /// ... cut it shorter
    ClipTrim,
    /// the lyrics come sooner (true) or later by half a second, for this song
    LyricShift(bool),
    /// the next line is being sung this very moment: shift this song's lyrics to match
    LyricNow,
    /// open the image converter for this shelf file / clipboard image
    ShelfConvert(u32),
    ClipConvert(usize),
    /// the converter sheet: convert, cancel, and the dimmed rest of the panel (does nothing)
    ConvGo,
    ConvCancel,
    /// ... or cut the video shorter instead
    ConvTrim,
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
    /// a row of the search's list (palette.rs)
    Found(usize),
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
    /// how the day's name comes back: once, every year, every lunar year
    CalendarRepeat(crate::calendar::Date),
    AlarmDay(u8),
    AlarmTone(usize),
    /// the words across the screen: standing (true) or running
    AlarmStill(bool),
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
    /// mig's icon in a voice channel (discord::badge)
    DiscordBadge,
    /// the line being sung on Discord (discord::line)
    DiscordLyrics,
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
    /// ... forget it (the user's file stays)
    MirrorForget,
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
    /// recording: say so every this many minutes (0: never)
    RecWarn(u32),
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
    /// general: tell when a disk is almost full
    DiskWarn,
    /// general: tell when it is about to rain
    RainWarn,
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
    /// what a video is made to fit in (convert::FIT), and a picture (convert::IMG_FIT)
    ConvFit(usize),
    ConvImgFit(usize),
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
        matches!(self, Hit::Volume | Hit::AppVol(_) | Hit::Bright | Hit::Seek | Hit::Trim | Hit::RecVol(_) | Hit::MirrorFrost | Hit::ThemeTune(_) | Hit::EyeTune(_) | Hit::EyeShape(_))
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
    /// minutes the computer is still kept awake (0: until turned off)
    pub awake: Option<u32>,
    /// minutes until the music stops
    pub music_left: Option<u32>,
    /// the app window last worked in: its title, pinned on top or not
    pub front: Option<(String, bool)>,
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
    pub hidden_pages: u32,
    pub dragging_chip: Option<u8>,
    pub page_order: &'a [u8],
    pub home: &'a home::Layout,
    pub dragged_page: Option<u8>,
    /// Controls tab: button order, hidden buttons (bit per button), the chip being dragged
    pub ctrls: ([u8; crate::keys::CONTROLS], u32, Option<u8>),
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
        // (eased at both ends)
        self.fx.iter().find(|f| f.0 == h).map_or(0.0, |f| f.1 * f.1 * (3.0 - 2.0 * f.1))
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
        T_TODAY => ('\u{E8BF}', "T"),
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
        T_LOVE => (crate::love::IC_HEART, "\u{2665}"),
        _ => (IC_GEAR, "*"),
    }
}

/// Settings → Look, the tab bar's color dots: Hit::Extra(TAB_COLOR_HIT + page).
pub const TAB_COLOR_HIT: u8 = 20;
/// ... and a set of colors for all of them: Hit::Extra(TAB_SET_HIT + set).
pub const TAB_SET_HIT: u8 = 100;

/// The colors a click on a page's dot goes through.
const TAB_PALETTE: [Rgb; 17] = [
    [255, 214, 10], [255, 159, 10], [255, 105, 97], [255, 69, 58], [255, 55, 95], [191, 90, 242], [218, 143, 255], [94, 92, 230],
    [10, 132, 255], [90, 200, 250], [138, 180, 248], [102, 212, 207], [52, 199, 89], [48, 176, 199], [172, 142, 104], [152, 152, 162], [255, 255, 255],
];

/// Whether the tab bar is in color, its set (icon_sets), and the colors chosen per page (none: the
/// set's). Kept as "TabColorsOn", "TabSet" and, for each set, "TabColors" ("page:rrggbb,...").
type TabColors = (bool, usize, [Option<Rgb>; PAGE_IDS]);

fn own_key(set: usize) -> String {
    if set == 0 { "TabColors".into() } else { format!("TabColors{set}") }
}

pub fn tab_colors() -> TabColors {
    *TAB_COLORS.lock().unwrap().get_or_insert_with(|| {
        let set = (crate::reg::get_dword(crate::reg::SETTINGS, "TabSet").unwrap_or(0) as usize).min(icon_sets::COUNT - 1);
        let mut own = [None; PAGE_IDS];
        for (p, hex) in crate::reg::get_string(&own_key(set)).unwrap_or_default().split(',').filter_map(|e| e.split_once(':')) {
            if let (Ok(p), Ok(v)) = (p.trim().parse::<usize>(), u32::from_str_radix(hex.trim(), 16)) {
                if p < PAGE_IDS && hex.trim().len() == 6 {
                    own[p] = Some([(v >> 16) as u8, (v >> 8) as u8, v as u8]);
                }
            }
        }
        (crate::reg::get_bool("TabColorsOn", true), set, own)
    })
}

/// Save the tab bar's colors (and use them from now on).
fn set_tab_colors(on: bool, own: [Option<Rgb>; PAGE_IDS]) {
    let set = tab_colors().1;
    crate::reg::set_bool("TabColorsOn", on);
    let s: Vec<String> = own.iter().enumerate().filter_map(|(p, c)| c.map(|c| format!("{p}:{:02x}{:02x}{:02x}", c[0], c[1], c[2]))).collect();
    crate::reg::set_string(&own_key(set), &s.join(","));
    *TAB_COLORS.lock().unwrap() = Some((on, set, own));
}
static TAB_COLORS: std::sync::Mutex<Option<TabColors>> = std::sync::Mutex::new(None);

/// Settings clicks on the tab bar's colors: 13 on / off, 14 all back to their set's,
/// TAB_COLOR_HIT + page the next color for that page, TAB_SET_HIT + set another set for all.
/// False: not one of these.
pub fn tab_color_click(id: u8) -> bool {
    let (on, set, mut own) = tab_colors();
    match id {
        13 => set_tab_colors(!on, own),
        14 => set_tab_colors(on, [None; PAGE_IDS]),
        _ if (TAB_COLOR_HIT..TAB_COLOR_HIT + PAGE_IDS as u8).contains(&id) => {
            let p = id - TAB_COLOR_HIT;
            // round the palette, by way of the set's own color (none)
            let its = icon_sets::color(set, p);
            let mut round = vec![None];
            round.extend(TAB_PALETTE.into_iter().filter(|c| *c != its).map(Some));
            let i = round.iter().position(|c| *c == own[p as usize]).unwrap_or(0);
            own[p as usize] = round[(i + 1) % round.len()];
            set_tab_colors(on, own);
        }
        _ if (TAB_SET_HIT..TAB_SET_HIT + icon_sets::COUNT as u8).contains(&id) => {
            crate::reg::set_dword(crate::reg::SETTINGS, "TabSet", (id - TAB_SET_HIT) as u32);
            // (read again, with the colors chosen in that set)
            *TAB_COLORS.lock().unwrap() = None;
        }
        _ => return false,
    }
    true
}

/// A page's color in the tab bar: the one chosen in Settings, else its set's; white with the
/// colors off.
pub fn page_color(page: u8) -> Rgb {
    let (on, set, own) = tab_colors();
    if !on {
        return WHITE;
    }
    own.get(page as usize).copied().flatten().unwrap_or_else(|| icon_sets::color(set, page))
}

/// A page's own color (the palette of the Settings side bar).
fn default_page_color(page: u8) -> Rgb {
    match page {
        T_HOME => [255, 214, 10],
        T_WEATHER => [90, 200, 250],
        T_TODAY => [255, 159, 10],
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
        T_LOVE => crate::love::COLOR,
        _ => [152, 152, 162],
    }
}

/// The tab bar: one small icon per page of the shown groups (in the user's order), then the
/// gear, each in its own color; the page shown sits in a soft circle of its color, with a dot
/// under it that slides to the next one chosen.
fn tab_bar(c: &mut Canvas, cx: &Ctx, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let pages = page_list(cx.page_order, cx.hidden_pages);
    icon_sets::placed(&pages);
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
    // the light behind the page shown: one, gliding along with the dot
    if s_to.is_some() {
        let col = |i: f32| page_color(pages.get(i.max(0.0) as usize).copied().unwrap_or(cx.tab));
        c.circle(bx + tw * at + tw / 2.0, cy, 12.5, mix_rgb(col(at.floor()), col(at.ceil()), at.fract()), a * 0.2);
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
        ic(c, code, fb, tx + tw / 2.0, cy - 1.5 * hov, 14.0 + hov, col, a * (0.72 + 0.15 * hov + 0.28 * near).min(1.0));
        hits.add(tx, cy - 16.0, tw, 34.0, hit);
    }
}

pub fn draw(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    tab_bar(c, cx, (x, y, w), a, hits);
    let (from, k) = cx.tab_anim;
    let e = 1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(4);
    let slot = |p| cx.page_order.iter().position(|&page| page == p).unwrap_or(cx.page_order.len());
    let dir = (slot(cx.tab) as f32 - slot(from) as f32).signum();
    let shift = if crate::sys::reduce_motion() { 0. } else { dir * (1.0 - e) * (w * 0.16).min(68.) };
    let a_page = a * (0.15 + 0.85 * e);
    let mut area = (x + PAD, y + TOP_BAR, w - 2.0 * PAD, h - TOP_BAR - PAD + 4.0);
    area.0 += shift;
    let a = a_page;
    match cx.tab {
        T_WEATHER => weather_tab(c, cx, area, a, hits),
        T_CONTROLS => controls_tab(c, cx, area, a, hits),
        T_LAUNCH => launch_tab(c, cx, area, a, hits),
        T_TODAY => today::today_tab(c, cx, area, a, hits),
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
        T_LOVE => love_ui::love_tab(c, cx, area, a, hits),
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
    // the wide panel: the sky and the days ahead on the left, the month on the right
    let picking = cx.typing.as_ref().is_some_and(|t| t.0 == weather::EDIT);
    if w > 400.0 {
        let lw = (w * 0.43).round();
        if picking { city_list(c, cx, (x, y, lw, h), a, hits) } else { sky_card(c, cx, (x, y, lw, h), a, hits) }
        return month_part(c, cx, (x + lw + 18.0, y - 66.0, w - lw - 18.0, h + 66.0), a, hits);
    }
    if picking {
        return city_list(c, cx, (x, y, w, h), a, hits);
    }
    // the weather on a card
    let (ch, mid) = (58.0, y + 29.0);
    tiles::tile(c, (x, y, w, ch), cx.weather.as_ref().map_or(WHITE, |wt| tiles::sky_color(wt.code, wt.day)), a);
    match &cx.weather {
        Some(wt) => {
            tiles::sky_icon(c, wt.code, wt.day, (x + 32.0, mid, 17.0), tiles::sweep(cx, 0), a);
            c.text(&format!("{:.0}°", wt.temp), x + 54.0, mid, 28.0, 0.0, 0.5, WHITE, a);
            let right = x + w - 16.0;
            let desc = c.fit(i18n::weather_text(wt.code), 13.5, w - 150.0);
            c.text(&desc, right, mid - 9.0, 13.5, 1.0, 0.5, WHITE, a * 0.95);
            let sub = format!("{} · {:.0}° / {:.0}°", wt.city, wt.hi, wt.lo);
            let sub = c.fit(&sub, 12.0, w - 150.0);
            city_name(c, cx, &sub, right - c.text_width(&sub, 12.0), mid + 10.0, 12.0, a, hits);
        }
        None => {
            // placeholder bars while it loads
            ic(c, IC_CLOUD, "*", x + 30.0, mid, 24.0, WHITE, a * 0.35);
            c.rrect(x + 56.0, mid - 11.0, 54.0, 10.0, 5.0, WHITE, a * 0.10);
            c.rrect(x + 56.0, mid + 4.0, 90.0, 7.0, 3.5, WHITE, a * 0.07);
            c.text(tr("Loading weather…", "Đang tải thời tiết…"), x + w - 16.0, mid, 12.0, 1.0, 0.5, WHITE, a * 0.45);
        }
    }
    month_part(c, cx, (x, y, w, h), a, hits);
}

/// The city's name with a small arrow: a click opens the list to pick another.
fn city_name(c: &mut Canvas, cx: &Ctx, name: &str, x: f32, mid: f32, px: f32, a: f32, hits: &mut Hits) {
    let hit = Hit::WEdit(weather::EDIT);
    let hov = cx.hv(hit);
    let tw = c.text_width(name, px);
    // the arrow before the name where the name ends at the card's edge, else after it
    let (ax, x0, w) = if px == 12.0 { (x - 11.0, x - 22.0, tw + 28.0) } else { (x + tw + 11.0, x - 8.0, tw + 28.0) };
    c.rrect(x0, mid - 11.0, w, 22.0, 11.0, WHITE, a * mix(0.07, 0.17, hov));
    c.text(name, x, mid, px, 0.0, 0.5, WHITE, a * mix(0.75, 1.0, hov));
    ic(c, '\u{E70D}', "v", ax, mid + 0.5, 7.5, WHITE, a * mix(0.6, 1.0, hov));
    hits.add(x0, mid - 14.0, w, 28.0, hit);
}

/// Picking a city: a field to type its name in, then this computer's own place and the last
/// cities picked, or the cities found.
fn city_list(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    tiles::tile(c, (x, y, w, h), page_color(T_WEATHER), a);
    let typed = cx.typing.as_ref().map_or("", |t| t.1.as_str());
    let mid = y + 26.0;
    c.rrect(x + 10.0, mid - 15.0, w - 20.0, 30.0, 15.0, WHITE, a * 0.10);
    ic(c, IC_SEARCH, "?", x + 25.0, mid, 11.0, WHITE, a * 0.6);
    widget::edit_text(c, cx, weather::EDIT, "", tr("City name", "Tên thành phố"), (x + 40.0, mid, w - 64.0), 12.5, 0.95, a, hits);

    let (cities, note) = weather::listed(typed);
    let now = weather::chosen();
    let own = typed.trim().is_empty();
    let row = 38.0;
    let fits = ((h - 54.0) / row) as usize;
    let here = own.then(|| (0u8, tr("My location", "Vị trí của tôi"), tr("Found by itself", "Tự tìm theo máy"), now.is_none()));
    let rows = here.into_iter().chain(cities.iter().enumerate().map(|(i, s)| (i as u8 + 1, s.name.as_str(), s.area.as_str(), now.as_ref() == Some(s))));
    let top = y + 50.0;
    for (k, (id, name, area, on)) in rows.take(fits).enumerate() {
        let (ry, hit) = (top + k as f32 * row, Hit::Place(id));
        c.rrect(x + 8.0, ry + 1.0, w - 16.0, row - 2.0, 11.0, WHITE, a * (0.11 * cx.hv(hit) + if on { 0.07 } else { 0.0 }));
        ic(c, if id == 0 { '\u{E81D}' } else { '\u{E707}' }, "o", x + 24.0, ry + row / 2.0, 13.0, if on { GREEN } else { WHITE }, a * if on { 1.0 } else { 0.6 });
        let room = w - 40.0 - 16.0;
        let two = !area.is_empty();
        c.text(&c.fit(name, 12.5, room), x + 40.0, ry + row / 2.0 - if two { 7.0 } else { 0.0 }, 12.5, 0.0, 0.5, WHITE, a * 0.95);
        if two {
            c.text(&c.fit(area, 10.5, room), x + 40.0, ry + row / 2.0 + 8.0, 10.5, 0.0, 0.5, WHITE, a * 0.5);
        }
        hits.add(x + 8.0, ry, w - 16.0, row, hit);
    }
    if !note.is_empty() {
        c.text(note, x + w / 2.0, top + 22.0, 12.0, 0.5, 0.5, WHITE, a * 0.5);
    }
}

/// The weather now, large, and the next days: each one's low and high on a scale they share.
fn sky_card(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let Some(wt) = &cx.weather else {
        tiles::tile(c, (x, y, w, h), WHITE, a);
        c.text(tr("Loading weather…", "Đang tải thời tiết…"), x + w / 2.0, y + h / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.45);
        // (no weather there, or no connection: another place can still be picked)
        let name = weather::chosen().map_or(tr("Choose a city", "Chọn thành phố").to_string(), |s| s.name);
        city_name(c, cx, &c.fit(&name, 12.5, w - 48.0), x + 16.0, y + 20.0, 12.5, a, hits);
        return;
    };
    tiles::tile(c, (x, y, w, h), tiles::sky_color(wt.code, wt.day), a);
    let (left, right) = (x + 16.0, x + w - 16.0);
    let grow = tiles::sweep(cx, 0);
    city_name(c, cx, &c.fit(&wt.city, 12.5, w - 48.0), left, y + 20.0, 12.5, a, hits);
    tiles::sky_icon(c, wt.code, wt.day, (right - 28.0, y + 64.0, 28.0), grow, a);
    home::bold(c, &format!("{:.0}°", wt.temp), left - 2.0, y + 60.0, 46.0, 0.0, 0.5, WHITE, a);
    let rain = wt.rain_ahead(crate::ai::unix_now()).map(|(at, secs, _)| match secs {
        0 => tr(" · rain any moment", " · sắp mưa").to_string(),
        _ => format!(" · {} {}", tr("rain", "mưa"), crate::remind::hhmm(at)),
    });
    c.text(&c.fit(&format!("{}{}", i18n::weather_text(wt.code), rain.unwrap_or_default()), 13.0, w - 32.0), left, y + 98.0, 13.0, 0.0, 0.5, WHITE, a * 0.92);
    let range = format!("{} {:.0}°   {} {:.0}°", tr("High", "Cao"), wt.hi, tr("Low", "Thấp"), wt.lo);
    c.text(&range, left, y + 117.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);

    let days: Vec<_> = wt.days.iter().skip(1).take(4).collect();
    if days.is_empty() {
        return;
    }
    c.rect(left, y + 135.0, w - 32.0, 1.0, WHITE, a * 0.10);
    let lo = days.iter().map(|d| d.2).fold(f32::MAX, f32::min);
    let span = (days.iter().map(|d| d.3).fold(f32::MIN, f32::max) - lo).max(1.0);
    let row = (h - 146.0) / 4.0;
    for (i, (wd, code, l, u)) in days.iter().enumerate() {
        let mid = y + 141.0 + row * (i as f32 + 0.5);
        c.text(i18n::weekday_heads()[*wd as usize % 7], left, mid, 12.0, 0.0, 0.5, WHITE, a * 0.85);
        tiles::sky_icon(c, *code, true, (left + 37.0, mid, 9.0), 1.0, a);
        c.text(&format!("{l:.0}°"), left + 76.0, mid, 11.5, 1.0, 0.5, WHITE, a * 0.55);
        c.text(&format!("{u:.0}°"), right, mid, 11.5, 1.0, 0.5, WHITE, a * 0.95);
        let (bx, bw) = (left + 84.0, right - 30.0 - left - 84.0);
        c.rrect(bx, mid - 2.5, bw, 5.0, 2.5, WHITE, a * 0.10);
        let (p, q) = (bx + bw * (l - lo) / span, bx + bw * (u - lo) / span);
        let len = ((q - p) * tiles::sweep(cx, i + 1)).max(5.0);
        c.fill_hgrad(draw::rrect_path(p, mid - 2.5, len, 5.0, 2.5), bx, [92, 200, 190], bx + bw, [255, 184, 77], a);
    }
}

/// A month's name (a click: today) between the ways to the months beside it, and with `years` to
/// the years.
fn month_head(c: &mut Canvas, cx: &Ctx, selected: crate::calendar::Date, (x, mid, w): (f32, f32, f32), years: bool, a: f32, hits: &mut Hits) {
    let mut ways = vec![(x + 10.0, "‹", -1), (x + w - 10.0, "›", 1)];
    if years {
        ways = vec![(x + 10.0, "«", -12), (x + 36.0, "‹", -1), (x + w - 36.0, "›", 1), (x + w - 10.0, "»", 12)];
    }
    let title = i18n::month_title(selected.1, selected.0);
    let room = w - if years { 104.0 } else { 60.0 };
    for (pos, label, by) in ways.into_iter().chain([(x + w * 0.5, &*title, 0)]) {
        let hit = Hit::Calendar((by != 0).then(|| crate::calendar::month(selected, by)));
        let (width, px) = if by == 0 { (room, 14.0) } else { (26.0, 22.0) };
        c.text(label, pos, mid, px, 0.5, 0.5, WHITE, a * (0.85 + 0.15 * cx.hv(hit)));
        hits.add(pos - width / 2.0, mid - 12.0, width, 24.0, hit);
    }
}

/// The days of a month under their weekdays (`y`: the middle of those), each a button; a dot on
/// the ones that are something, pink for the couple's. The Google / Outlook events of that month.
fn month_days(c: &mut Canvas, cx: &Ctx, today: crate::calendar::Date, selected: crate::calendar::Date, (x, y, w, step): (f32, f32, f32, f32), a: f32, hits: &mut Hits) -> Vec<(crate::calendar::Date, crate::ical::Found)> {
    use crate::calendar as cal;
    let (yy,mm,_)=selected;
    let col=w/7.;
    for (i,hd) in i18n::weekday_heads().iter().enumerate() {
        c.text(hd,x+col*(i as f32+0.5),y,11.,0.5,0.5,if i>=5 {RED}else{WHITE},a*0.65);
    }
    let offset=cal::weekday((yy,mm,1));
    let synced=crate::ical::month(yy,mm);
    let theirs=crate::love::on((1..=cal::days(yy,mm)).map(|d| (yy,mm,d)));
    for d in 1..=cal::days(yy,mm) {
        let date=(yy,mm,d);
        let i=offset+d-1;
        let px=x+col*((i%7) as f32+0.5);
        let py=y+9.+step*((i/7) as f32+0.5);
        let hit=Hit::Calendar(Some(date));
        if date==selected || date==today || cx.hv(hit)>0. {
            c.circle(px,py,(step*0.46).min(col*0.42),if date==today {GREEN}else{WHITE},
                a*if date==today {1.}else if date==selected {0.26}else{0.12});
        }
        let fg=if date==today {BLACK}else if i%7>=5 {RED}else{WHITE};
        c.text(&d.to_string(),px,py,12.,0.5,0.5,fg,a);
        let love=theirs.iter().any(|t| t.0==date);
        if love || !cal::own(date).is_empty() || cal::holiday(date).is_some() || synced.iter().any(|e| e.0 == date) {
            c.circle(px+12.,py-4.,if love {2.6}else{2.},if love {crate::love::COLOR}else{crate::TIMER_FOCUS},a);
        }
        hits.add(px-col/2.,py-step/2.,col,step,hit);
    }
    synced
}

/// The month, its marks, and the day picked. (It starts 66 px down: the card's place.)
fn month_part(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::calendar as cal;
    let (year,month,day,_) = cx.info.ymd;
    if year==0 { return; }
    let today=(year,month,day);
    let selected=cx.calendar_date.unwrap_or(today);
    let (yy,mm,dd)=selected;
    let (sat,sun)=cal::weekends(yy,mm);
    month_head(c,cx,selected,(x,y+76.,w),false,a,hits);
    let weekends=format!("{sat} {}   ·   {sun} {}",tr("Saturdays","thứ Bảy"),tr("Sundays","Chủ nhật"));
    c.text(&weekends,x+w/2.,y+95.,11.5,0.5,0.5,WHITE,a*0.65);
    let synced=month_days(c,cx,today,selected,(x,y+114.,w,(h-170.)/6.),a,hits);
    let title=cal::title(selected);
    let (repeat,name)=cal::entry(selected);
    // (an anniversary of the couple, or which one it is)
    let theirs=crate::love::on(std::iter::once(selected)).into_iter().next();
    let label=theirs.as_ref().map(|l| l.1.as_str()).or(cal::holiday(selected)).unwrap_or(tr("Personal event","Sự kiện cá nhân"));
    let day:Vec<_>=synced.iter().filter(|e| e.0==selected).collect();
    // today: the next one still to come (all over: the last)
    let now=crate::ai::unix_now();
    let label=match day.iter().find(|e| e.1.at>=now).or(day.last()) {
        Some((_,e)) => {
            let more=if day.len()>1 {format!(" · {} {}",day.len(),tr("events","sự kiện"))}else{String::new()};
            let at=if e.all_day {tr("All day","Cả ngày").to_string()}else{crate::ical::hhmm(e.at)};
            format!("{at} · {}{more}",e.title)
        }
        None => label.to_string(),
    };
    let mid=y+h-11.;
    let named=!name.is_empty() || cx.typing.as_ref().is_some_and(|(id,t)| *id==cal::EDIT && !t.trim().is_empty());
    let pin=!title.is_empty() || named;
    // whether the name comes back (a click: every year, every lunar year, once)
    let mut room=w-4.;
    if named {
        let text=match repeat {
            cal::Repeat::Once=>tr("Once","Một lần"),
            cal::Repeat::Year=>tr("Every year","Hằng năm"),
            cal::Repeat::Lunar=>tr("Lunar, yearly","Âm lịch, hằng năm"),
            cal::Repeat::Couple=>tr("Love days","Ngày yêu"),
        };
        // (one of the couple's: to their list, open on this day)
        let (hit,sign,color)=match repeat {
            cal::Repeat::Couple=>(Hit::LoveDays(true),crate::love::IC_HEART,crate::love::COLOR),
            cal::Repeat::Once=>(Hit::CalendarRepeat(selected),'\u{E8EE}',WHITE),
            _=>(Hit::CalendarRepeat(selected),'\u{E8EE}',crate::TIMER_FOCUS),
        };
        let cw=c.text_width(text,11.)+32.;
        let left=x+w-cw;
        c.rrect(left,y+h-44.,cw,20.,7.,color,a*(if repeat!=cal::Repeat::Once {0.18}else{0.08}+0.08*cx.hv(hit)));
        ic(c,sign,"R",left+13.,y+h-34.,10.,color,a*0.85);
        c.text(text,left+24.,y+h-34.,11.,0.,0.5,color,a*0.95);
        hits.add(left,y+h-46.,cw,24.,hit);
        room-=cw+6.;
    }
    // (the lunar day too: it is the one to look for when a giỗ is set)
    let lunar=if i18n::is_vi() || repeat==cal::Repeat::Lunar {
        let (ld,lm,_,leap)=cal::lunar(selected);
        format!(" ({ld}/{lm}{} {})",if leap {tr(" leap"," nhuận")}else{""},tr("lunar","âm"))
    }else{String::new()};
    let line=c.fit(&format!("{dd:02}/{mm:02}{lunar} · {label}"),11.5,room);
    c.text(&line,x+2.,y+h-34.,11.5,0.,0.5,WHITE,a*0.78);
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

// ---------------------------------------------------------------- file shelf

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
        c.rrect(x, ry + 2.0, w, rh - 4.0, 11.0, WHITE, a * 0.055);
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
        ("Warn when a disk is full", "Báo ổ đĩa sắp đầy", "Under a tenth and 20 GB free, once a week", "Khi còn dưới 10% và 20 GB, mỗi tuần một lần"),
        ("Warn before it rains", "Báo sắp mưa", "Up to an hour and a half ahead, where the weather is shown", "Trước tối đa 90 phút, ở nơi đang xem thời tiết"),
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
        ("Remind me it's recording", "Nhắc khi quay lâu", "Says how long the video is by now, over full-screen games too", "Báo video đã dài bao lâu, kể cả khi đang chơi toàn màn hình"),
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
        c.rrect(x, ry + 2.0, w, h - 4.0, 11.0, WHITE, a * 0.04 * k);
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
        // (a word too wide is written a little smaller before it is cut)
        let size = if c.text_width(text, 11.0) > seg_w - 8.0 { 10.0 } else { 11.0 };
        let t = c.fit(text, size, seg_w - if size < 11.0 { 3.0 } else { 8.0 });
        c.text(&t, sx + seg_w / 2.0, mid, size, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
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
    if a > 0.01 {
        c.say(crate::reader::state(on), right - 28.0, mid, 20.0);
    }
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

/// An on / off switch ending at `right` for any hit.
fn toggle(c: &mut Canvas, cx: &Ctx, right: f32, mid: f32, on: bool, hit: Hit, a: f32, hits: &mut Hits) {
    knob_switch(c, cx, right, mid, on, hit, a);
    hits.add(right - 42.0, mid - 15.0, 48.0, 30.0, hit);
}

// ---------------------------------------------------------------- preview sheet

// ---------------------------------------------------------------- image converter

/// Every setting, for the search in Ask: (English, Vietnamese, settings page, more words to match).
pub const SETTINGS_INDEX: &[(&str, &str, u8, &str)] = &[
    ("Language", "Ngôn ngữ", 0, "english tieng viet language"),
    ("Modes: gaming, working, watching", "Tự đổi khi chơi game, làm việc, xem phim", 0, "profile mode che do game phim work lam viec im lang thong bao hieu ung"),
    ("Battery saver", "Tiết kiệm pin", 0, "battery saver pin laptop tiet kiem dien fps"),
    ("Widgets: pin left / right, show in the tab", "Widget: ghim trái / phải, hiện trong tab", SP_WIDGETS, "widget ghim pin week tuan moon trang battery cpu ram ping water"),
    ("Phone remote, over the internet", "Điều khiển bằng điện thoại, qua internet", SP_PHONE, "phone dien thoai relay internet remote qr"),
    ("Alarm, break reminder", "Báo thức, nhắc nghỉ mắt", SP_ALARM, "alarm bao thuc bao thuc gio nghi mat break reminder chuong lich google outlook calendar ical hop meeting"),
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
    ("Warn when a disk is full", "Báo ổ đĩa sắp đầy", 0, "disk full o dia day dung luong don rac recycle bin storage"),
    ("Warn before it rains", "Báo sắp mưa", 0, "rain umbrella weather mua o du thoi tiet"),
    ("Update", "Cập nhật", 0, "version phien ban update"),
    ("Theme colors", "Chủ đề màu", 1, "theme mau sac color"),
    ("Accent color", "Màu nhấn", 1, "accent mau"),
    ("Background tone", "Tông nền", 1, "tone nen toi dark"),
    ("Shape", "Kiểu dáng", 1, "skin notch pill dao noi"),
    ("Size", "Kích thước", 1, "size scale to nho zoom phong"),
    ("Panel: compact or wide", "Cỡ bảng: Gọn hay Rộng", 1, "panel bang rong gon wide compact tab"),
    ("Tab bar", "Thanh tab", 1, "tabs an hien"),
    ("Colored icons", "Icon màu", 1, "bo mau icon colors set pastel neon rainbow cau vong"),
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
    ("Discord", "Discord", SP_DISCORD, "discord voice phong thoai icon lyrics loi bai hat spotify youtube music soundcloud tiktok reels facebook instagram"),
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
    ("Remind me it's recording", "Nhắc khi quay lâu", 5, "canh bao quay video quen phut warn long"),
    ("Recording sound", "Tiếng khi quay", 5, "mic microphone am thanh"),
    ("Copy text from screen", "Copy chữ trên màn hình", 5, "ocr doc chu"),
    ("Background sound", "Tiếng nền", SP_ALARM, "rain sea waves brown white noise sleep focus tieng mua song bien on nau on trang ngu tap trung"),
    ("Timer", "Hẹn giờ", SP_ALARM, "pomodoro bam gio dem nguoc tap trung nghi timer"),
    ("Shutdown timer", "Hẹn giờ tắt máy", SP_ALARM, "shut down power off tat may tinh hen gio sleep"),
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
        // (a run cut short leaves another set in the settings file)
        tab_color_click(TAB_SET_HIT);
        set_tab_colors(true, [None; PAGE_IDS]);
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
        assert_eq!(tab_colors().2[T_HOME as usize], None);
        // another set for all; a color chosen in one is there again when that one is
        tab_color_click(TAB_COLOR_HIT + T_HOME);
        let chosen = page_color(T_HOME);
        assert!(tab_color_click(TAB_SET_HIT + 1));
        assert_eq!(page_color(T_HOME), icon_sets::color(1, T_HOME));
        assert!(page_color(T_HOME) != chosen && page_color(T_LOVE) != default_page_color(T_LOVE));
        assert!(tab_color_click(TAB_COLOR_HIT + T_LOVE) && TAB_PALETTE.contains(&page_color(T_LOVE)));
        assert!(tab_color_click(TAB_SET_HIT));
        assert_eq!((page_color(T_HOME), page_color(T_LOVE)), (chosen, default_page_color(T_LOVE)));
        assert!(!tab_color_click(TAB_SET_HIT + icon_sets::COUNT as u8));
        tab_color_click(14);
        // off: all white; the defaults button clears every choice
        tab_color_click(TAB_COLOR_HIT + T_TODAY);
        assert!(tab_color_click(13));
        assert_eq!(page_color(T_TODAY), WHITE);
        tab_color_click(13);
        assert!(tab_color_click(14));
        assert_eq!(page_color(T_TODAY), [255, 159, 10]);
        assert!(!tab_color_click(5));
    }
}
