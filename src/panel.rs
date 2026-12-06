//! The open island: a tab bar with seven small pages and a settings page, plus the call pill.
//! Every clickable thing is recorded as a hit rect while drawing, so layout lives in one place.

use std::sync::Arc;

use crate::draw::{BLACK, Canvas, Rgb, WHITE};
use crate::i18n::{self, tr};
use crate::sys::{MediaCmd, SysInfo};
use crate::{CAM_GREEN, GREEN, MIC_ORANGE, RED, audio, remote, shelf, weather};

pub const TABS: u8 = 9;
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
/// size setting choices, percent
pub const SIZES: [u32; 4] = [100, 115, 130, 150];

/// Tab-bar buttons. A group holds one page or two (switched at the top of the page); the gear
/// (settings) always comes last and is not one of these. Users can hide and reorder groups.
pub const GROUPS: usize = 5;
pub const G_PAGES: [&[u8]; GROUPS] = [&[T_HOME, T_WEATHER], &[T_CONTROLS], &[T_CLIP, T_SHELF], &[T_PHONE], &[T_ASK, T_TODO]];
const G_ICONS: [(char, &str); GROUPS] = [(IC_HOME, "H"), (IC_EQ, "C"), (IC_PASTE, "P"), (IC_PHONE, "M"), (IC_SEARCH, "?")];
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
        _ => tr("Ask & reminders", "Hỏi & nhắc việc"),
    }
}

const PAD: f32 = 22.0;
const TOP_BAR: f32 = 60.0;

const IC_HOME: char = '\u{E80F}';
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
const IC_X: char = '\u{E711}';
const IC_TRASH: char = '\u{E74D}';
const IC_HEADSET: char = '\u{E7F6}';
const IC_TASKBAR: char = '\u{E7C4}'; // Task View
const IC_TIMER: char = '\u{E916}'; // Stopwatch
const IC_GEAR: char = '\u{E713}';
const IC_PIN: char = '\u{E718}';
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
    /// recording settings: the computer-sound (false) or mic (true) volume slider
    RecVol(bool),
    /// recording settings: open the folder videos are saved in
    RecFolder,
    Clip(usize),
    /// pin / unpin a clip
    ClipPin(usize),
    ClipClear,
    Shelf(u32),
    ShelfDel(u32),
    /// send this shelf file to the phone that has mig open
    ShelfPhone(u32),
    /// the phone question on the island: Accept (true) or Decline
    Offer(bool),
    /// empty the shelf
    ShelfClear,
    Phone,
    /// phone remote: replace the key (unpairs every phone)
    PhoneKey,
    CallMute,
    /// the Ask box: click to type
    AskField,
    /// Pomodoro: start / stop a focus round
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
    /// eye speeds: (which, choice) as in eyes::speed
    EyeSpeed(usize, usize),
    /// index into SIZES
    Size(usize),
    Minimal,
    /// the island can't be dragged sideways
    DragLock,
    /// 0 = left, 1 = center, 2 = right
    Align(usize),
    /// index into theme::THEMES
    Theme(usize),
    /// one of the theme::SKIN_* shapes
    Skin(usize),
    /// settings sub-page: 0 = general, 1 = look
    Page(u8),
    /// true = open the island and switch tabs by hovering, false = by clicking
    HoverMode(bool),
    /// recording: pick a region first (false: whole screen)
    RecRegion(bool),
    /// recording: index into record::FPS
    RecFps(usize),
    /// recording: the computer's sound on / off
    RecSys,
    /// recording: the microphone on / off
    RecMic,
    /// buttons: wait for a key press to become this hotkey slot (keys::HK_*)
    Hotkey(usize),
    /// buttons: the next (false) or previous (true) action of a click on the island (keys::CLICK..)
    Gesture(usize, bool),
    /// buttons: every Controls button back, in the first order
    ControlsReset,
    /// phone: ask before taking files from it
    PhoneAsk,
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
    /// Pomodoro: seconds left, focus round
    pub timer: Option<(u64, bool)>,
    /// Ask box: typed text, answer, focused (typing)
    pub ask: (&'a str, &'a str, bool),
    pub taskbar: bool,
    /// settings page: notifications on, start with Windows, shown in captures
    pub settings: (bool, bool, bool),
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
    if let Some(pages) = G_PAGES.get(g as usize).filter(|p| p.len() > 1) {
        let seg_w = 96.0;
        let total = seg_w * pages.len() as f32;
        let (x0, mid) = (x + w / 2.0 - total / 2.0, area.1 + 9.0);
        let sh = 22.0;
        c.rrect(x0, mid - sh / 2.0, total, sh, sh / 2.0, WHITE, a * 0.08);
        for (i, p) in pages.iter().enumerate() {
            let sx = x0 + seg_w * i as f32;
            let on = *p == cx.tab;
            if on {
                c.rrect(sx + 2.0, mid - sh / 2.0 + 2.0, seg_w - 4.0, sh - 4.0, (sh - 4.0) / 2.0, WHITE, a * 0.92);
            } else if cx.hv(Hit::Tab(*p)) > 0.0 {
                c.rrect(sx + 2.0, mid - sh / 2.0 + 2.0, seg_w - 4.0, sh - 4.0, (sh - 4.0) / 2.0, WHITE, a * 0.14 * cx.hv(Hit::Tab(*p)));
            }
            c.text(page_name(*p), sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.75 });
            if !on {
                hits.add(sx, mid - sh / 2.0 - 4.0, seg_w, sh + 8.0, Hit::Tab(*p));
            }
        }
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
        _ => home_tab(c, cx, area, a, hits),
    }
}

// ---------------------------------------------------------------- home

fn home_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let info = cx.info;
    c.text(&info.clock, x, y - 2.0, 32.0, 0.0, 0.0, WHITE, a);
    let mut right = x + w;
    if let Some(b) = info.battery {
        let col = if b.charging { GREEN } else { WHITE };
        let txt = format!("{}%", b.percent);
        c.text(&txt, right, y + 8.0, 14.0, 1.0, 0.0, col, a * 0.85);
        right -= c.text_width(&txt, 14.0) + 12.0;
    }
    crate::draw_dots(c, info, right - 4.0, y + 17.0, a);
    let (yy, mm, dd, dow) = info.ymd;
    let date = i18n::date_line(yy, mm, dd, dow);
    c.text(&date, x, y + 40.0, 13.0, 0.0, 0.0, WHITE, a * 0.6);

    // Bluetooth battery: the weakest device on the date line, "+N" for the others
    if let Some((name, pct)) = cx.bt.first() {
        let col = if *pct < crate::bt::LOW { RED } else { WHITE };
        let more = if cx.bt.len() > 1 { format!("  +{}", cx.bt.len() - 1) } else { String::new() };
        let tail = format!("{pct}%{more}");
        let room = w - c.text_width(&date, 13.0) - c.text_width(&tail, 12.0) - 40.0;
        let name = c.fit(name, 12.0, room.max(30.0));
        let ty = y + 48.0;
        let tw = c.text_width(&tail, 12.0);
        c.text(&tail, x + w, ty, 12.0, 1.0, 0.5, col, a * 0.85);
        let nx = x + w - tw - 6.0;
        c.text(&name, nx, ty, 12.0, 1.0, 0.5, WHITE, a * 0.6);
        ic(c, IC_HEADSET, "", nx - c.text_width(&name, 12.0) - 10.0, ty, 12.0, WHITE, a * 0.6);
    }

    let Some(m) = &info.media else {
        c.text(tr("Nothing playing", "Không có nhạc đang phát"), x + w / 2.0, y + 150.0, 13.0, 0.5, 0.5, WHITE, a * 0.45);
        return;
    };
    // album art beside the title, when the player provides it
    let tx = if let Some(px) = &m.cover {
        c.image(px, crate::sys::COVER_PX, x, y + 66.0, 44.0, 44.0, 10.0, a);
        x + 56.0
    } else {
        x
    };
    let title = c.fit(&m.title, 17.0, x + w - tx);
    let artist = c.fit(&m.artist, 13.0, x + w - tx);
    c.text(&title, tx, y + 68.0, 17.0, 0.0, 0.0, WHITE, a);
    c.text(&artist, tx, y + 92.0, 13.0, 0.0, 0.0, WHITE, a * 0.6);
    if let Some(l) = &cx.lyric {
        // lines roll up like a music app's lyrics: the sung line leaves upward, the next one
        // rises into its place (growing, turning green), and a new next line comes up from below
        let p = l.p;
        let (top, low) = (y + 118.0, y + 139.0);
        if p < 1.0 && !l.old.is_empty() {
            let size = 14.0;
            let old = c.fit(&l.old, size, w);
            c.text(&old, x, top - 12.0 * p, size, 0.0, 0.0, GREEN, a * 0.95 * (1.0 - p) * (1.0 - p));
        }
        let size = 12.0 + 2.0 * p;
        let cur = c.fit(&l.cur, 14.0, w); // cut at its final size, so the "…" stays put while it grows
        c.text(&cur, x, low + (top - low) * p, size, 0.0, 0.0, mix_rgb(WHITE, GREEN, p), a * mix(0.4, 0.95, p));
        let next = c.fit(&l.next, 12.0, w);
        c.text(&next, x, low + 14.0 * (1.0 - p), 12.0, 0.0, 0.0, WHITE, a * 0.4 * p);
    }
    if m.duration > 0.0 {
        // while dragging, show where it will jump to
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let by = y + 166.0;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 7.0 } else { 5.0 };
        let ty = by + 2.5 - th / 2.0;
        c.rrect(x, ty, w, th, th / 2.0, WHITE, a * 0.2);
        c.rrect(x, ty, (w * frac).max(th), th, th / 2.0, WHITE, a * 0.9);
        if active {
            c.circle(x + w * frac, by + 2.5, 6.5, WHITE, a);
        }
        hits.add(x - 6.0, by - 10.0, w + 12.0, 25.0, Hit::Seek);
        c.text(&crate::mmss(pos), x, by + 10.0, 11.0, 0.0, 0.0, WHITE, a * 0.5);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x + w, by + 10.0, 11.0, 1.0, 0.0, WHITE, a * 0.5);
    }
    let cy = y + 222.0;
    // volume right in the music page: speaker to mute, slider to set
    let muted = cx.audio.muted;
    let (vx, vw) = (x + w - 84.0, 56.0);
    slider(c, cx, vx, cy, vw, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    let sx = x + w - 12.0;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 15.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 15.0, if muted { RED } else { WHITE }, a * 0.85);
    hits.add(sx - 16.0, cy - 16.0, 32.0, 32.0, Hit::VolumeMute);
    // ⏪ 10 s · ⏮ · ⏯ · ⏭ · 10 s ⏩
    let mid = x + (w - 92.0) / 2.0;
    let gap = 42.0;
    for (ahead, bx) in [(false, mid - 2.0 * gap), (true, mid + 2.0 * gap)] {
        let hit = Hit::Skip(ahead);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 18.0, WHITE, a * 0.15 * cx.hv(hit));
        }
        skip_icon(c, bx, cy - 3.0, ahead, a * 0.8);
        c.text("10", bx, cy + 10.0, 9.0, 0.5, 0.5, WHITE, a * 0.6);
        hits.add(bx - 20.0, cy - 22.0, 40.0, 44.0, hit);
    }
    for (cmd, bx) in [(MediaCmd::Prev, mid - gap), (MediaCmd::Toggle, mid), (MediaCmd::Next, mid + gap)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 20.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.9);
        hits.add(bx - 21.0, cy - 22.0, 42.0, 44.0, Hit::Media(cmd));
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
    match &cx.weather {
        Some(wt) => {
            let code = match wt.code {
                0 | 1 if !wt.day => IC_MOON,
                0 | 1 => IC_SUN,
                _ => IC_CLOUD,
            };
            ic(c, code, "*", x + 18.0, y + 20.0, 28.0, WHITE, a);
            c.text(&format!("{:.0}°", wt.temp), x + 44.0, y + 20.0, 30.0, 0.0, 0.5, WHITE, a);
            c.text(i18n::weather_text(wt.code), x + w, y + 4.0, 14.0, 1.0, 0.0, WHITE, a);
            let sub = format!("{} · {:.0}° / {:.0}°", wt.city, wt.hi, wt.lo);
            let sub = c.fit(&sub, 12.0, w - 110.0);
            c.text(&sub, x + w, y + 24.0, 12.0, 1.0, 0.0, WHITE, a * 0.55);
        }
        None => {
            c.text(tr("Loading weather…", "Đang tải thời tiết…"), x, y + 20.0, 13.0, 0.0, 0.5, WHITE, a * 0.5);
        }
    }

    // month grid, Monday first
    let (yy, mm, dd, dow) = cx.info.ymd;
    if yy == 0 {
        return;
    }
    c.text(&i18n::month_title(mm, yy), x, y + 56.0, 14.0, 0.0, 0.0, WHITE, a);
    let col = w / 7.0;
    for (i, hd) in i18n::weekday_heads().iter().enumerate() {
        let weekend = i >= 5;
        c.text(hd, x + col * (i as f32 + 0.5), y + 88.0, 11.0, 0.5, 0.5, if weekend { RED } else { WHITE }, a * 0.5);
    }
    let first_dow = (dow as i32 - (dd as i32 - 1)).rem_euclid(7); // 0 = Sunday
    let offset = (first_dow + 6) % 7; // column of day 1 when Monday is first
    let days = days_in_month(yy, mm);
    for d in 1..=days {
        let i = offset + d as i32 - 1;
        let (r, k) = (i / 7, i % 7);
        let px = x + col * (k as f32 + 0.5);
        let py = y + 110.0 + r as f32 * 23.0;
        let today = d == dd;
        if today {
            c.circle(px, py, 11.0, WHITE, a);
        }
        let colr = if today { BLACK } else { WHITE };
        c.text(&d.to_string(), px, py, 12.0, 0.5, 0.5, colr, a * if today { 1.0 } else { 0.85 });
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

fn controls_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let muted = cx.audio.muted;
    let mic_muted = cx.audio.mic_muted;
    let vol_label = if muted { tr("Muted", "Tắt tiếng").to_string() } else { pct(cx.volume) };
    let bright_label = cx.bright.map(pct).unwrap_or_else(|| tr("Brightness", "Độ sáng").into());

    // a grid of round buttons, 4 per row, in the user's order (Settings → Buttons); by keys::CONTROLS id
    let btns: [(Hit, char, &str, String, bool, Rgb); crate::keys::CONTROLS] = [
        (Hit::VolumeBtn, if muted { IC_MUTE } else { IC_VOL }, "V", vol_label, cx.slider == Some(Hit::Volume), WHITE),
        (Hit::BrightBtn, IC_SUN, "B", bright_label, cx.slider == Some(Hit::Bright), WHITE),
        (
            Hit::MicMute,
            if mic_muted == Some(true) { IC_MIC_OFF } else { IC_MIC },
            "M",
            if mic_muted.is_none() { tr("No mic", "Không có mic") } else { tr("Mic", "Mic") }.into(),
            mic_muted == Some(true),
            RED,
        ),
        (Hit::Dark, IC_MOON, "D", tr("Dark", "Tối").into(), cx.dark, [94, 92, 230]),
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
            cx.timer.map_or_else(|| "Pomodoro".to_string(), |(s, _)| crate::mmss(s as f64)),
            cx.timer.is_some(),
            if cx.timer.is_some_and(|t| !t.1) { GREEN } else { [255, 159, 10] },
        ),
        (Hit::Ocr, IC_OCR, "A", tr("Copy text", "Copy chữ").into(), false, WHITE),
    ];
    let size = 56.0;
    let col_w = w / 4.0;
    let (order, hidden, _) = cx.ctrls;
    let visible: Vec<_> = order.iter().filter(|id| hidden & (1 << **id) == 0).map(|id| &btns[*id as usize]).collect();
    if visible.is_empty() {
        let t = tr("Every button is hidden: Settings → Buttons", "Mọi nút đang ẩn: bật lại ở Cài đặt → Nút");
        c.text(t, x + w / 2.0, y + 60.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
    }
    // an open slider takes the bottom, where the third row would be
    let shown = if cx.slider.is_some() { 8 } else { visible.len() };
    for (i, (hit, code, fb, label, on, col)) in visible.into_iter().enumerate().take(shown) {
        let (r, k) = (i / 4, i % 4);
        let bx = x + col_w * k as f32 + (col_w - size) / 2.0;
        let by = y + 4.0 + r as f32 * 88.0;
        let hov = cx.hv(*hit);
        let bg = if *on { *col } else { WHITE };
        let alpha = if *on { 0.95 } else { mix(0.13, 0.22, hov) };
        c.rrect(bx, by, size, size, 18.0, bg, a * alpha);
        let fg = if *on && *col == WHITE { BLACK } else { WHITE };
        let fg = match hit {
            Hit::Record if cx.rec.0.is_none() => RED,
            Hit::VolumeBtn if muted => RED,
            _ => fg,
        };
        let dim = if *hit == Hit::MicMute && mic_muted.is_none() { 0.4 } else { 1.0 };
        if *hit == Hit::Dock {
            dock_icon(c, bx + size / 2.0, by + size / 2.0, !cx.taskbar, a);
        } else {
            ic(c, *code, fb, bx + size / 2.0, by + size / 2.0, 20.0, fg, a * dim);
        }
        let label = c.fit(label, 11.0, col_w - 4.0);
        c.text(&label, bx + size / 2.0, by + size + 14.0, 11.0, 0.5, 0.5, WHITE, a * 0.65);
        hits.add(bx, by, size, size, *hit);
    }

    // the slider of the opened button, at the bottom
    let Some(open) = cx.slider else { return };
    let (sh, sy) = (44.0, y + h - 50.0);
    c.rrect(x, sy, w, sh, sh / 2.0, WHITE, a * 0.08);
    let (mid, ix) = (sy + sh / 2.0, x + 24.0);
    let (sx, sw) = (x + 48.0, w - 48.0 - 58.0);
    match open {
        Hit::Volume => {
            if cx.hv(Hit::VolumeMute) > 0.0 {
                c.circle(ix, mid, 16.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
            }
            ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", ix, mid, 16.0, if muted { RED } else { WHITE }, a);
            hits.add(ix - 18.0, sy, 36.0, sh, Hit::VolumeMute);
            slider(c, cx, sx, mid, sw, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
            let t = if muted { tr("Muted", "Tắt").to_string() } else { pct(cx.volume) };
            c.text(&t, x + w - 18.0, mid, 12.0, 1.0, 0.5, WHITE, a * 0.7);
        }
        _ => {
            ic(c, IC_SUN, "B", ix, mid, 16.0, WHITE, a);
            match cx.bright {
                Some(b) => {
                    slider(c, cx, sx, mid, sw, b, Hit::Bright, a, hits);
                    c.text(&pct(b), x + w - 18.0, mid, 12.0, 1.0, 0.5, WHITE, a * 0.7);
                }
                None => {
                    let t = tr("Monitor has no DDC/CI brightness", "Màn hình không hỗ trợ chỉnh sáng");
                    c.text(t, sx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.4);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- clipboard history

fn clip_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    c.text(tr("Clipboard", "Clipboard"), x, y + 2.0, 12.0, 0.0, 0.0, WHITE, a * 0.5);
    if cx.clips.is_empty() {
        let t = tr("Copy some text, it shows up here", "Copy chữ bất kỳ, nó sẽ hiện ở đây");
        c.text(t, x + w / 2.0, y + h / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.45);
        return;
    }
    let clear = tr("Clear", "Xoá hết");
    let cw = c.text_width(clear, 12.0) + 26.0;
    let hov = cx.hv(Hit::ClipClear);
    c.rrect(x + w - cw, y - 3.0, cw, 22.0, 11.0, WHITE, a * mix(0.1, 0.2, hov));
    ic(c, IC_TRASH, "", x + w - cw + 11.0, y + 8.0, 10.0, WHITE, a * 0.8);
    c.text(clear, x + w - 8.0, y + 8.0, 12.0, 1.0, 0.5, WHITE, a * 0.8);
    hits.add(x + w - cw, y - 3.0, cw, 22.0, Hit::ClipClear);

    let row = 29.0;
    for (i, it) in cx.clips.iter().enumerate().take(crate::clip::MAX_ITEMS) {
        let ry = y + 26.0 + i as f32 * (row + 2.0);
        let hov = matches!(cx.hover, Some(Hit::Clip(j)) | Some(Hit::ClipPin(j)) if j == i);
        c.rrect(x, ry, w, row, 9.0, WHITE, a * mix(0.07, 0.16, cx.hv(Hit::Clip(i)).max(cx.hv(Hit::ClipPin(i)))));
        // held down: the row fills up until it pastes
        if let Some((j, k)) = cx.hold {
            if j == i && k > 0.0 {
                c.rrect(x, ry, (w * ease_out(k)).max(18.0), row, 9.0, WHITE, a * 0.14);
            }
        }
        // a bar in the color of the kind: text, image, pinned
        let bar = if it.pinned { CLIP_PIN } else if it.image.is_some() { GREEN } else { CLIP_TEXT };
        c.rrect(x + 8.0, ry + 7.0, 3.0, row - 14.0, 1.5, bar, a);
        let mut tx = x + 18.0;
        let label = match &it.image {
            Some(img) => {
                c.image(&img.thumb, crate::clip::THUMB, tx, ry + 4.0, row - 8.0, row - 8.0, 4.0, a);
                tx += row - 2.0;
                format!("{} · {}×{}", tr("Image", "Ảnh"), img.w, img.h)
            }
            None => it.text.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let pin_w = 26.0;
        let tag = if it.pinned { tr(" · Pinned", " · Đã ghim") } else { "" };
        let tag_w = if tag.is_empty() { 0.0 } else { c.text_width(tag, 12.0) };
        let one = c.fit(&label, 13.0, x + w - pin_w - 6.0 - tx - tag_w);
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
    }
    if cx.clips.len() > 1 && cx.hold.is_none() {
        let hint = tr("Hold to paste right away, or drag it out", "Nhấn giữ để dán ngay, hoặc kéo ra ngoài");
        c.text(hint, x + w / 2.0, y + h - 6.0, 11.0, 0.5, 0.5, WHITE, a * 0.35);
    }
}

/// The lyrics as drawn: the line just sung, the current one, the next one, and how far the
/// roll from the old line to the current one has gone (0..1, 1 = settled).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LyricView {
    pub old: String,
    pub cur: String,
    pub next: String,
    pub p: f32,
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
        c.rrect(x, y + 4.0, w, h - 34.0, 18.0, WHITE, a * 0.06);
        ic(c, IC_FOLDER, "", x + w / 2.0, y + h / 2.0 - 30.0, 30.0, WHITE, a * 0.5);
        let t = tr("Drop files here", "Thả file vào đây");
        c.text(t, x + w / 2.0, y + h / 2.0 + 6.0, 14.0, 0.5, 0.5, WHITE, a * 0.7);
        let s = tr("Drag them out later, or open on your phone", "Kéo ra lại khi cần, hoặc tải trên điện thoại");
        c.text(s, x + w / 2.0, y + h - 12.0, 11.0, 0.5, 0.5, WHITE, a * 0.4);
        return;
    }
    let col = w / 4.0;
    for (i, it) in cx.shelf.iter().enumerate().take(shelf::MAX) {
        let (r, k) = (i / 4, i % 4);
        let tx = x + col * k as f32;
        let ty = y + 4.0 + r as f32 * 104.0;
        let hov = matches!(cx.hover, Some(Hit::Shelf(id)) | Some(Hit::ShelfDel(id)) | Some(Hit::ShelfPhone(id)) if id == it.id);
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
        ic(c, IC_PHONE, "", x + w / 2.0, y + 34.0, 32.0, WHITE, a * 0.9);
        c.text(tr("Phone as a remote", "Điện thoại làm remote"), x + w / 2.0, y + 78.0, 16.0, 0.5, 0.5, WHITE, a);
        let lines = [
            tr("Touchpad, keyboard and media keys,", "Bàn di chuột, gõ phím, nút nhạc,"),
            tr("plus download files from the shelf.", "và tải file trên kệ sang điện thoại."),
            tr("Phone must be on the same Wi-Fi.", "Điện thoại phải chung mạng Wi-Fi."),
        ];
        for (i, l) in lines.iter().enumerate() {
            c.text(l, x + w / 2.0, y + 108.0 + i as f32 * 19.0, 12.0, 0.5, 0.5, WHITE, a * 0.55);
        }
        button(c, cx, tr("Turn on", "Bật"), x + w / 2.0 - 70.0, y + h - 52.0, 140.0, 38.0, Hit::Phone, true, a, hits);
        return;
    };
    // QR on a white card; snap module size to whole device pixels so it stays crisp
    let card = 162.0;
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
    let tx = x + card + 16.0;
    let tw = w - card - 16.0;
    c.text(tr("Scan with", "Quét bằng"), tx, y + 10.0, 13.0, 0.0, 0.0, WHITE, a);
    c.text(tr("the phone camera", "camera điện thoại"), tx, y + 28.0, 13.0, 0.0, 0.0, WHITE, a);
    c.text(tr("Same Wi-Fi only", "Chung mạng Wi-Fi"), tx, y + 54.0, 11.0, 0.0, 0.0, WHITE, a * 0.5);
    let (dot, txt) = if cx.clients > 0 {
        (GREEN, tr("Phone connected", "Đã kết nối"))
    } else {
        (MIC_ORANGE, tr("Waiting…", "Đang chờ…"))
    };
    c.circle(tx + 4.0, y + 90.0, 4.0, dot, a);
    let txt = c.fit(txt, 12.0, tw - 14.0);
    c.text(&txt, tx + 14.0, y + 90.0, 12.0, 0.0, 0.5, WHITE, a * 0.85);
    let host = info.url.split("/?").next().unwrap_or("").trim_start_matches("http://").to_string();
    let host = c.fit(&host, 10.0, tw);
    c.text(&host, tx, y + 112.0, 10.0, 0.0, 0.0, WHITE, a * 0.4);
    let _ = CAM_GREEN;
    let bw = (tw - 8.0) / 2.0;
    button(c, cx, tr("New code", "Mã mới"), tx, y + card - 36.0, bw, 34.0, Hit::PhoneKey, false, a, hits);
    button(c, cx, tr("Turn off", "Tắt"), tx + bw + 8.0, y + card - 36.0, bw, 34.0, Hit::Phone, false, a, hits);
    // files from the phone: ask first (like LocalSend), saved in Downloads\mig
    let mid = y + h - 13.0;
    let ask = crate::remote::ask_first();
    let label = tr("Ask before receiving files", "Hỏi trước khi nhận file");
    c.text(label, x, mid - 1.0, 12.0, 0.0, 0.5, WHITE, a * 0.85);
    let lw = c.text_width(label, 12.0);
    let note = c.fit(tr("· to Downloads\\mig", "· vào Downloads\\mig"), 11.0, w - lw - 60.0);
    c.text(&note, x + lw + 6.0, mid - 1.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    switch(c, cx, x + w, mid, ask, Setting::PhoneAsk, a, hits);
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
    // what it can do
    let tips = [
        tr("Time and date: \"what time\", \"today\"", "Ngày giờ: \"mấy giờ\", \"hôm nay\""),
        tr("Math: 12*7, (3+4)^2, 15% of 200", "Tính toán: 12*7, (3+4)^2, 15% của 200"),
        tr("Currency: 100 usd, 50k vnd to usd", "Tiền tệ: 100 usd, 50k vnd sang usd"),
        tr("Translate: \"translate hello\" (alone: the clipboard)", "Dịch: \"dịch hello\" (chỉ \"dịch\": chữ trong clipboard)"),
        tr("Anything else: Enter searches the web", "Câu khác: Enter để tìm trên web"),
    ];
    let hk = cx.hotkeys[crate::keys::HK_ASK];
    let anywhere = (hk.vk != 0).then(|| format!("{} {}", tr("From anywhere:", "Mở từ bất cứ đâu:"), crate::keys::name(hk)));
    for (i, t) in tips.iter().copied().chain(anywhere.as_deref()).enumerate() {
        c.text(t, x + 4.0, fy + fh + 74.0 + i as f32 * 22.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
    }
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

fn settings_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let vi = i18n::is_vi();
    let (notif, autostart, capture) = cx.settings;
    let row_h = 23.0;
    let right = x + w;
    let mut ry = y + 2.0;
    let label = |c: &mut Canvas, text: &str, ry: f32| c.text(text, x + 2.0, ry + row_h / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.8);

    let pages = [
        (tr("General", "Chung"), Setting::Page(0)),
        (tr("Look", "Giao diện"), Setting::Page(1)),
        (tr("Screen", "Màn hình"), Setting::Page(2)),
        (tr("Buttons", "Nút"), Setting::Page(3)),
    ];
    segments(c, cx, x + w / 2.0 + 150.0, ry + row_h / 2.0, 75.0, &pages, Setting::Page(cx.settings_page), a, hits);
    ry += row_h + 6.0;

    match cx.settings_page {
        1 => return look_page(c, cx, (x, ry, w), a, hits),
        2 => return rec_page(c, cx, (x, ry, w), a, hits),
        3 => return buttons_page(c, cx, (x, ry, w), a, hits),
        _ => {}
    }

    label(c, tr("Language", "Ngôn ngữ"), ry);
    segments(c, cx, right, ry + row_h / 2.0, 62.0, &[("English", Setting::Lang(false)), ("Tiếng Việt", Setting::Lang(true))], Setting::Lang(vi), a, hits);
    ry += row_h;

    label(c, tr("Size", "Kích thước"), ry);
    let sizes: Vec<(String, Setting)> = SIZES.iter().enumerate().map(|(i, p)| (format!("{p}%"), Setting::Size(i))).collect();
    let sizes: Vec<(&str, Setting)> = sizes.iter().map(|(t, s)| (t.as_str(), *s)).collect();
    let chosen = SIZES.iter().position(|p| *p == cx.ui.0).unwrap_or(1);
    segments(c, cx, right, ry + row_h / 2.0, 48.0, &sizes, Setting::Size(chosen), a, hits);
    ry += row_h;

    // how the island opens and tabs switch: a click, or resting the cursor on it
    label(c, tr("Open & switch tabs", "Mở bảng, đổi tab"), ry);
    let modes = [(tr("Click", "Bấm"), Setting::HoverMode(false)), (tr("Hover", "Rê chuột"), Setting::HoverMode(true))];
    segments(c, cx, right, ry + row_h / 2.0, 72.0, &modes, Setting::HoverMode(cx.hover_mode), a, hits);
    ry += row_h;

    label(c, tr("Position", "Vị trí"), ry);
    let dock = [(tr("Top edge", "Mép trên"), Setting::Dock(false)), ("Taskbar", Setting::Dock(true))];
    segments(c, cx, right, ry + row_h / 2.0, 62.0, &dock, Setting::Dock(cx.taskbar), a, hits);
    let sides = [(tr("Left", "Trái"), Setting::Align(0)), (tr("Middle", "Giữa"), Setting::Align(1)), (tr("Right", "Phải"), Setting::Align(2))];
    let chosen = cx.place.0.map_or(Setting::Align(9), Setting::Align);
    segments(c, cx, right - 2.0 * 62.0 - 8.0, ry + row_h / 2.0, 40.0, &sides, chosen, a, hits);
    ry += row_h;

    for (text, on, set) in [
        (tr("Show notifications", "Hiện thông báo"), notif, Setting::Notif),
        (tr("Start with Windows", "Khởi động cùng Windows"), autostart, Setting::Autostart),
        (tr("Show in screen recordings", "Hiện khi chụp / quay màn hình"), capture, Setting::Capture),
        (tr("Compact when idle", "Thu gọn khi nghỉ (chỉ có mắt)"), cx.ui.1, Setting::Minimal),
        (tr("Lock position (no dragging)", "Khoá vị trí (không kéo được)"), cx.place.1, Setting::DragLock),
    ] {
        label(c, text, ry);
        switch(c, cx, right, ry + row_h / 2.0, on, set, a, hits);
        ry += row_h;
    }

    label(c, tr("Version", "Phiên bản"), ry);
    let mid_v = ry + row_h / 2.0;
    match &cx.update {
        Some(v) => {
            let t = format!("{} v{v}", tr("Get", "Tải bản"));
            let bw = c.text_width(&t, 11.0) + 22.0;
            let hov = cx.hv(Hit::Update);
            c.rrect(right - bw, mid_v - 11.0, bw, 22.0, 11.0, GREEN, a * mix(0.85, 1.0, hov));
            c.text(&t, right - bw / 2.0, mid_v, 11.0, 0.5, 0.5, BLACK, a);
            hits.add(right - bw, mid_v - 13.0, bw, 26.0, Hit::Update);
        }
        None => {
            let t = format!("v{}", env!("CARGO_PKG_VERSION"));
            c.text(&t, right, mid_v, 11.5, 1.0, 0.5, WHITE, a * 0.55);
        }
    }
}

/// Settings, "Screen" page: recording (area, frame rate, the two sound sources with their
/// volumes), then copying text off the screen.
fn rec_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let p = cx.rec.1;
    let row_h = 25.0;
    let right = x + w;
    let label = |c: &mut Canvas, text: &str, ry: f32, al: f32| c.text(text, x + 2.0, ry + row_h / 2.0, 12.5, 0.0, 0.5, WHITE, a * al);

    label(c, tr("Area", "Vùng quay"), ry, 0.8);
    let areas = [(tr("Whole screen", "Cả màn hình"), Setting::RecRegion(false)), (tr("Pick a region", "Chọn vùng"), Setting::RecRegion(true))];
    segments(c, cx, right, ry + row_h / 2.0, 86.0, &areas, Setting::RecRegion(p.region), a, hits);
    ry += row_h;

    label(c, tr("Frame rate", "Khung hình"), ry, 0.8);
    let names: Vec<String> = crate::record::FPS.iter().map(|f| format!("{f} fps")).collect();
    let rates: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (n.as_str(), Setting::RecFps(i))).collect();
    segments(c, cx, right, ry + row_h / 2.0, 50.0, &rates, Setting::RecFps(p.fps), a, hits);
    ry += row_h + 6.0;

    // each sound source: a switch, then its volume
    for (name, on, set, vol, mic) in [
        (tr("Computer sound", "Tiếng máy"), p.sys, Setting::RecSys, p.sys_vol, false),
        (tr("Microphone", "Mic"), p.mic, Setting::RecMic, p.mic_vol, true),
    ] {
        label(c, name, ry, 0.8);
        switch(c, cx, right, ry + row_h / 2.0, on, set, a, hits);
        ry += row_h;
        let al = if on { 1.0 } else { 0.4 };
        c.text(tr("Volume", "Âm lượng"), x + 14.0, ry + row_h / 2.0, 11.5, 0.0, 0.5, WHITE, a * 0.55 * al);
        let (sx, sw) = (x + 96.0, w - 96.0 - 46.0);
        slider(c, cx, sx, ry + row_h / 2.0, sw, vol, Hit::RecVol(mic), a * al, hits);
        c.text(&pct(vol), right, ry + row_h / 2.0, 11.5, 1.0, 0.5, WHITE, a * 0.7 * al);
        ry += row_h + 6.0;
    }

    // where videos go
    label(c, tr("Saved to Videos\\mig", "Lưu vào Videos\\mig"), ry, 0.6);
    let t = tr("Open folder", "Mở thư mục");
    let bw = c.text_width(t, 11.0) + 24.0;
    button_small(c, cx, t, right - bw, ry + row_h / 2.0 - 11.0, bw, Hit::RecFolder, a, hits);
    ry += row_h + 6.0;

    // copy text (OCR), on this PC: the bundled Tesseract keeps Vietnamese accents, Windows' own OCR does not
    label(c, tr("Copy text", "Copy chữ"), ry, 0.8);
    let keys = crate::keys::name(cx.hotkeys[crate::keys::HK_TEXT]);
    c.text(&keys, right, ry + row_h / 2.0, 11.5, 1.0, 0.5, WHITE, a * 0.6);
    ry += row_h;
    let note = if cx.ocr_vi {
        tr("Reads the text on screen, on this PC", "Đọc chữ trên màn hình, ngay trên máy")
    } else {
        tr("Windows' OCR has no Vietnamese: accents are dropped", "OCR của Windows chưa có tiếng Việt: chữ sẽ mất dấu")
    };
    c.text(note, x + 2.0, ry + 6.0, 10.5, 0.0, 0.5, WHITE, a * 0.45);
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
        7 => "Pomodoro",
        _ => tr("Copy text", "Copy chữ"),
    }
}

/// Settings, "Buttons" page: the two hotkeys, what clicks on the closed island do, and which
/// buttons the Controls tab shows.
fn buttons_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::keys;
    let row_h = 23.0;
    let right = x + w;
    let label = |c: &mut Canvas, text: &str, ry: f32| c.text(text, x + 2.0, ry + row_h / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.8);
    let section = |c: &mut Canvas, text: &str, ry: f32| c.text(text, x + 2.0, ry + 7.0, 10.5, 0.0, 0.5, WHITE, a * 0.45);
    // a rounded value on the right: `lit` while it waits for something
    let chip = |c: &mut Canvas, hits: &mut Hits, text: &str, ry: f32, set: Setting, lit: bool, warn: bool| {
        let mid = ry + row_h / 2.0;
        let cw = (c.text_width(text, 11.0) + 26.0).max(110.0);
        let hov = cx.hv(Hit::Set(set));
        if lit {
            c.rrect(right - cw, mid - 11.0, cw, 22.0, 11.0, crate::theme::BASE_ACCENT, a * 0.9);
        } else {
            c.rrect(right - cw, mid - 11.0, cw, 22.0, 11.0, WHITE, a * mix(0.1, 0.2, hov));
        }
        let col = if warn { RED } else if lit { BLACK } else { WHITE };
        c.text(text, right - cw / 2.0, mid, 11.0, 0.5, 0.5, col, a * if lit { 1.0 } else { 0.85 });
        hits.add(right - cw, mid - 13.0, cw, 26.0, Hit::Set(set));
        cw
    };

    // ---- hotkeys
    section(c, tr("HOTKEYS (FROM ANYWHERE)", "PHÍM TẮT (DÙNG Ở BẤT CỨ ĐÂU)"), ry);
    ry += 16.0;
    for (slot, name) in [(keys::HK_ASK, tr("Quick ask", "Hỏi nhanh")), (keys::HK_TEXT, tr("Copy text", "Copy chữ"))] {
        label(c, name, ry);
        let editing = cx.hk_edit == Some(slot);
        let failed = cx.hk_fail == Some(slot);
        let text = if editing {
            tr("Press the keys…", "Nhấn tổ hợp phím…").to_string()
        } else if failed {
            tr("Taken by another app", "App khác đang dùng").to_string()
        } else {
            keys::name(cx.hotkeys[slot])
        };
        chip(c, hits, &text, ry, Setting::Hotkey(slot), editing, failed);
        ry += row_h + 2.0;
    }
    let hint = if cx.hk_edit.is_some() {
        tr("Ctrl / Alt / Win + a key, or an F-key · Esc: cancel · Delete: off", "Ctrl / Alt / Win + một phím, hoặc phím F · Esc: huỷ · Delete: tắt")
    } else {
        tr("Click a hotkey to change it", "Bấm vào phím tắt để đổi")
    };
    c.text(hint, right, ry + 4.0, 10.5, 1.0, 0.5, WHITE, a * 0.45);
    ry += 16.0;

    // ---- clicks on the closed island
    section(c, tr("CLICKS ON THE ISLAND", "BẤM VÀO ISLAND (KHI THU GỌN)"), ry);
    ry += 16.0;
    for g in 0..keys::GESTURES {
        label(c, keys::gesture_name(g), ry);
        let act = keys::action(g).name();
        let text = format!("‹   {act}   ›");
        let cw = chip(c, hits, &text, ry, Setting::Gesture(g, false), false, false);
        // the left third of the chip goes back
        hits.add(right - cw, ry + row_h / 2.0 - 13.0, cw / 3.0, 26.0, Hit::Set(Setting::Gesture(g, true)));
        ry += row_h + 2.0;
    }
    // one click always opens the panel (keys::cycle_action keeps it so)
    let openers = (0..keys::GESTURES).filter(|g| keys::action(*g) == keys::Action::Open).count();
    let hint = if openers == 1 {
        tr("One click must open the panel: set another to \"Open panel\" first", "Phải có một cú bấm mở bảng: đặt cú khác là \"Mở bảng\" trước")
    } else {
        tr("Click the box: next · its left end: back", "Bấm vào ô để đổi · bấm đầu trái để lùi")
    };
    c.text(hint, right, ry + 4.0, 10.5, 1.0, 0.5, WHITE, a * 0.45);
    ry += 18.0;

    // ---- Controls tab buttons: tap to hide / show, drag to move
    let (order, hidden, dragging) = cx.ctrls;
    section(c, tr("CONTROLS TAB BUTTONS", "NÚT Ở TAB ĐIỀU KHIỂN"), ry);
    let t = tr("Reset", "Mặc định");
    let bw = c.text_width(t, 11.0) + 22.0;
    button_small(c, cx, t, right - bw, ry - 4.0, bw, Hit::Set(Setting::ControlsReset), a, hits);
    ry += 24.0;
    let mid = ry + 15.0;
    let n = keys::CONTROLS;
    // as wide as fits: the row spans the page
    let step = (w / n as f32).min(38.0);
    let cw = step - 4.0;
    for (i, id) in order.iter().enumerate() {
        let dx = right - step / 2.0 - (n - 1 - i) as f32 * step;
        let off = hidden & (1 << id) != 0;
        let hit = Hit::CtrlChip(*id);
        let held = dragging == Some(*id);
        let bg = if held { 0.32 } else if cx.hover == Some(hit) { 0.2 } else if off { 0.05 } else { 0.12 };
        c.rrect(dx - cw / 2.0, mid - 15.0, cw, 30.0, 10.0, WHITE, a * bg);
        let (code, fb) = CTRL_ICONS[*id as usize];
        ic(c, code, fb, dx, mid, 14.0, WHITE, a * if off { 0.3 } else { 0.9 });
        if off {
            c.poly(&[(dx - 10.0, mid + 8.5), (dx + 8.5, mid - 10.0), (dx + 10.0, mid - 8.5), (dx - 8.5, mid + 10.0)], WHITE, a * 0.55);
        }
        hits.add(dx - cw / 2.0 - 2.0, mid - 17.0, cw + 4.0, 34.0, hit);
    }
    let hint = match cx.hover {
        Some(Hit::CtrlChip(id)) => ctrl_name(id).to_string(),
        _ => tr("Tap to hide or show · drag to move", "Bấm để ẩn / hiện · kéo để đổi chỗ").to_string(),
    };
    c.text(&hint, right, mid + 26.0, 10.5, 1.0, 0.5, WHITE, a * 0.45);
}

/// A small rounded text button.
fn button_small(c: &mut Canvas, cx: &Ctx, label: &str, x: f32, y: f32, w: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    c.rrect(x, y, w, 22.0, 11.0, WHITE, a * mix(0.1, 0.2, hov));
    c.text(label, x + w / 2.0, y + 11.0, 11.0, 0.5, 0.5, WHITE, a * 0.85);
    hits.add(x, y - 4.0, w, 30.0, hit);
}

/// Settings, "Look" page: theme, skin, eyes.
fn look_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::theme;
    let row_h = 23.0;
    let right = x + w;
    let label = |c: &mut Canvas, text: &str, ry: f32| c.text(text, x + 2.0, ry + row_h / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.8);
    // swatches show the real colors, so dodge the base colors the canvas would remap
    let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) {
        [col[0], col[1], col[2] ^ 1]
    } else {
        col
    };

    label(c, tr("Theme", "Chủ đề"), ry);
    c.text(theme::theme_names()[theme::theme()], x + 2.0, ry + row_h + 4.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    let mid = ry + row_h / 2.0 + 6.0;
    let n = theme::THEMES.len();
    for (i, p) in theme::THEMES.iter().enumerate() {
        let dx = right - 13.0 - (n - 1 - i) as f32 * 32.0;
        let set = Setting::Theme(i);
        if theme::theme() == i {
            c.circle(dx, mid, 13.5, WHITE, a * 0.9);
            c.circle(dx, mid, 11.5, BLACK, a);
        } else if cx.hv(Hit::Set(set)) > 0.0 {
            c.circle(dx, mid, 13.5, WHITE, a * 0.25 * cx.hv(Hit::Set(set)));
        }
        c.circle(dx, mid, 10.0, raw(p.bg), a);
        c.circle(dx, mid, 10.0 - 1.0, raw(p.card), a * 0.6);
        c.circle(dx, mid, 4.0, raw(p.accent), a);
        hits.add(dx - 15.0, mid - 15.0, 30.0, 30.0, Hit::Set(set));
    }
    ry += row_h + 16.0;

    label(c, tr("Shape", "Kiểu dáng"), ry);
    let names = theme::skin_names();
    let skins: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::Skin(i))).collect();
    segments(c, cx, right, ry + row_h / 2.0, 58.0, &skins, Setting::Skin(theme::skin()), a, hits);
    ry += row_h;
    if cx.taskbar {
        c.text(tr("Shapes apply at the top edge", "Kiểu dáng chỉ dùng khi ở mép trên"), right, ry + 6.0, 10.5, 1.0, 0.5, WHITE, a * 0.45);
    }
    ry += 14.0;

    label(c, tr("Eyes", "Mắt"), ry);
    let names = crate::eyes::style_names();
    let styles: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::EyeStyle(i))).collect();
    segments(c, cx, right, ry + row_h / 2.0, 52.0, &styles, Setting::EyeStyle(crate::eyes::style()), a, hits);
    ry += row_h + 4.0;

    label(c, tr("Eye color", "Màu mắt"), ry);
    let mid = ry + row_h / 2.0;
    let n = crate::eyes::COLORS.len();
    for (i, col) in crate::eyes::COLORS.iter().enumerate() {
        let dx = right - 12.0 - (n - 1 - i) as f32 * 30.0;
        let set = Setting::EyeColor(i);
        if crate::eyes::color() == i {
            c.circle(dx, mid, 11.5, WHITE, a * 0.9);
            c.circle(dx, mid, 9.5, BLACK, a);
        } else if cx.hv(Hit::Set(set)) > 0.0 {
            c.circle(dx, mid, 11.5, WHITE, a * 0.25 * cx.hv(Hit::Set(set)));
        }
        c.circle(dx, mid, 8.0, crate::theme::eye_color(*col), a);
        hits.add(dx - 14.0, mid - 14.0, 28.0, 28.0, Hit::Set(set));
    }
    ry += row_h + 4.0;

    // how fast a blink is, how often, how quickly they follow the cursor
    let rows = [tr("Blink speed", "Tốc độ chớp"), tr("Blinks", "Hay chớp"), tr("Follow cursor", "Nhìn theo chuột")];
    for (which, name) in rows.iter().enumerate() {
        label(c, name, ry);
        let names = crate::eyes::speed_names(which);
        let items: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::EyeSpeed(which, i))).collect();
        let now = Setting::EyeSpeed(which, crate::eyes::speed(which));
        segments(c, cx, right, ry + row_h / 2.0, 56.0, &items, now, a, hits);
        ry += row_h + 4.0;
    }
    ry += 6.0;

    // the tab bar: tap a button to hide / show it, drag it to move it
    let (order, hidden, dragging) = cx.tabs;
    label(c, tr("Tab bar", "Thanh tab"), ry);
    let mid = ry + row_h / 2.0;
    let cw = 38.0;
    for (i, g) in order.iter().enumerate() {
        let dx = right - cw / 2.0 - (GROUPS - 1 - i) as f32 * (cw + 4.0);
        let off = hidden & (1 << g) != 0;
        let hit = Hit::TabChip(*g);
        let held = dragging == Some(*g);
        let bg = if held { 0.32 } else if cx.hover == Some(hit) { 0.2 } else if off { 0.05 } else { 0.12 };
        c.rrect(dx - cw / 2.0, mid - 15.0, cw, 30.0, 10.0, WHITE, a * bg);
        let (code, fb) = G_ICONS[*g as usize];
        ic(c, code, fb, dx, mid, 15.0, WHITE, a * if off { 0.3 } else { 0.9 });
        if off {
            // struck through: hidden from the bar
            c.poly(&[(dx - 11.0, mid + 9.5), (dx + 9.5, mid - 11.0), (dx + 11.0, mid - 9.5), (dx - 9.5, mid + 11.0)], WHITE, a * 0.55);
        }
        hits.add(dx - cw / 2.0 - 2.0, mid - 17.0, cw + 4.0, 34.0, hit);
    }
    // name of the button under the cursor, else how it works
    let hint = match cx.hover {
        Some(Hit::TabChip(g)) => group_name(g).to_string(),
        _ => tr("Tap to hide or show · drag to move", "Bấm để ẩn / hiện · kéo để đổi chỗ").to_string(),
    };
    c.text(&hint, right, ry + row_h + 12.0, 10.5, 1.0, 0.5, WHITE, a * 0.45);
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
    let (w, h) = (38.0, 22.0);
    let x0 = right - w;
    let hov = cx.hv(Hit::Set(set));
    if on {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, GREEN, a);
    } else {
        c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, WHITE, a * mix(0.18, 0.28, hov));
    }
    let kx = if on { x0 + w - h / 2.0 } else { x0 + h / 2.0 };
    c.circle(kx, mid, h / 2.0 - 2.5, WHITE, a);
    hits.add(x0 - 6.0, mid - 15.0, w + 12.0, 30.0, Hit::Set(set));
}

// ---------------------------------------------------------------- reminders

fn todo_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let right = x + w;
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
    c.rrect(x, y + 66.0, w, 1.0, 0.5, WHITE, a * 0.1);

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
    let (w, h) = (38.0, 22.0);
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
