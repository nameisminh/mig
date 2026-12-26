//! The lyrics over a whole screen: the cover and the song at the left, its lines rolling at the
//! right, over slow light in the cover's own colors. A window and a thread of its own, there only
//! while it shows. Esc closes it, Space pauses, ← → jump 5 s, ↑ ↓ or the wheel set the volume,
//! a click on a line goes to it.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{GetDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MonitorFromPoint, ReleaseDC, ValidateRect};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, SetThreadExecutionState};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::draw::{Canvas, Rgb};
use crate::i18n::tr;
use crate::sys::{self, MediaCmd};
use crate::{audio, lyrics, monitors, reg};

/// (one off pure white: a light theme turns that one dark, and this is always on dark)
const INK: Rgb = [254, 254, 254];
/// the light is worked out on this many points, then spread over the screen
const GRID: (usize, usize) = (64, 36);
/// how long the buttons and the cursor stay after the mouse stops
const UI_STAY: f32 = 2.5;

/// 0: closed, -1: opening, else its window
static WINDOW: AtomicIsize = AtomicIsize::new(0);

/// What it reads and tells: the player, the lyrics and who fetches them.
pub struct Links {
    pub info: sys::Shared,
    pub cmd: Sender<MediaCmd>,
    pub lyrics: lyrics::Shared,
    pub ask: Sender<lyrics::Request>,
}

pub fn is(hwnd: isize) -> bool {
    hwnd != 0 && WINDOW.load(Ordering::Relaxed) == hwnd
}

/// Open it, or close it when it is open.
pub fn toggle(links: Links) {
    match WINDOW.compare_exchange(0, -1, Ordering::AcqRel, Ordering::Acquire) {
        Ok(_) => {
            std::thread::spawn(move || {
                run(links);
                WINDOW.store(0, Ordering::Release);
            });
        }
        Err(-1) => {}
        Err(h) => unsafe {
            let _ = PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Do {
    Media(MediaCmd),
    /// to this share of the song
    Bar,
    Line(usize),
    Screen,
    Close,
}

/// One lyric line, broken to the width: each row with the share of the line before and after it.
struct Line {
    rows: Vec<(String, f32, f32)>,
    y: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Words {
    Looking,
    Missing,
    Here,
}

struct Stage {
    c: Canvas,
    /// its size in its own units (about 1080 high)
    size: (f32, f32),
    links: Links,
    key: String,
    words: Words,
    /// start, text, word times (copied once a song)
    song: Vec<(f64, String, Vec<(f64, f32)>)>,
    lines: Vec<Line>,
    shift: f64,
    scroll: f32,
    /// the line sung now
    cur: Option<usize>,
    cover: Option<Arc<Vec<u8>>>,
    /// it as drawn (see `bgra`), and a bigger one once that is read
    small: Option<Vec<u8>>,
    big: Option<(Vec<u8>, u32)>,
    big_rx: Option<Receiver<(Vec<u8>, u32)>>,
    colors: [[f32; 3]; 4],
    goal: [[f32; 3]; 4],
    /// eased 0..1: just opened, a new song, no lyrics (the cover moves to the middle), buttons
    intro: f32,
    fresh: f32,
    solo: f32,
    ui: f32,
    beat: crate::fx::Meter,
    t: f32,
    /// the light's own time: it rests while the lines roll
    slow: f32,
    mouse: Option<(f32, f32)>,
    moved: Instant,
    zones: Vec<((f32, f32, f32, f32), Do)>,
    note: Option<(String, Instant)>,
    volume: Option<(f32, Instant)>,
    screens: usize,
    light: Light,
    /// the light, the cover and the names, as last drawn: they change slowly, so most pictures
    /// only add the lines to a copy
    ground: tiny_skia::Pixmap,
    ground_at: Option<Instant>,
}

fn ease(v: &mut f32, to: f32, dt: f32, tau: f32) -> bool {
    *v += (to - *v) * (1.0 - (-dt / tau).exp());
    if (*v - to).abs() < 0.002 {
        *v = to;
    }
    *v != to
}

/// Red and blue changed over. The picture is drawn that way round from the start, as the screen
/// takes it (all else on it is gray), so it need not be turned each time.
fn bgra(px: &[u8]) -> Vec<u8> {
    px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect()
}

/// Break `s` into rows at most `w` wide: at spaces, or anywhere in what has none (Chinese, Japanese).
fn rows(c: &Canvas, s: &str, px: f32, w: f32) -> Vec<(String, f32, f32)> {
    let mut out: Vec<String> = Vec::new();
    let mut row = String::new();
    for word in s.split_inclusive(' ') {
        if !row.is_empty() && c.text_width(format!("{row}{word}").trim_end(), px) > w {
            out.push(std::mem::take(&mut row));
        }
        if c.text_width(word.trim_end(), px) <= w {
            row.push_str(word);
            continue;
        }
        for ch in word.chars() {
            if !row.is_empty() && c.text_width(&format!("{row}{ch}"), px) > w {
                out.push(std::mem::take(&mut row));
            }
            row.push(ch);
        }
    }
    if !row.is_empty() {
        out.push(row);
    }
    let all = s.chars().count().max(1) as f32;
    let mut at = 0;
    out.into_iter()
        .map(|r| {
            let from = at as f32 / all;
            at += r.chars().count();
            (r.trim_end().to_string(), from, at as f32 / all)
        })
        .collect()
}

/// Four dark colors of a cover, one from each quarter.
fn colors(px: Option<&[u8]>) -> [[f32; 3]; 4] {
    const PLAIN: [[f32; 3]; 4] = [[66.0, 46.0, 130.0], [22.0, 74.0, 112.0], [96.0, 40.0, 104.0], [28.0, 42.0, 100.0]];
    let n = sys::COVER_PX as usize;
    let Some(px) = px.filter(|p| p.len() == n * n * 4) else { return PLAIN };
    let Some(whole) = crate::wave::accent(px) else {
        // a cover without color: grays
        return [[52.0; 3], [38.0; 3], [46.0; 3], [30.0; 3]];
    };
    std::array::from_fn(|q| {
        let (x0, y0) = (q % 2 * n / 2, q / 2 * n / 2);
        let part: Vec<u8> = (y0..y0 + n / 2).flat_map(|y| px[(y * n + x0) * 4..(y * n + x0 + n / 2) * 4].iter().copied()).collect();
        let c = crate::wave::accent(&part).unwrap_or(whole);
        // words stay readable on any of them: light colors (yellow, white) go down more
        let light = 0.3 * c[0] as f32 + 0.59 * c[1] as f32 + 0.11 * c[2] as f32;
        let k = (62.0 / light.max(1.0)).min(0.5);
        c.map(|v| v as f32 * k)
    })
}

/// The light behind: a small grid of colors spread smoothly over the screen, with a fine grain so
/// the dark slopes show no steps.
#[derive(Default)]
struct Light {
    w: usize,
    /// one grid row across the whole width, 8.8 fixed, for the two rows around the line drawn
    a: Vec<u16>,
    b: Vec<u16>,
    grain: Vec<u16>,
}

impl Light {
    fn paint(&mut self, data: &mut [u8], w: usize, h: usize, grid: &[[f32; 3]]) {
        const BAYER: [[u16; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
        if self.w != w {
            self.w = w;
            self.a = vec![0; w * 4];
            self.b = vec![0; w * 4];
            self.grain = (0..4).flat_map(|y| (0..w * 4).map(move |i| BAYER[y][i / 4 % 4] * 16 + 8)).collect();
        }
        let (gw, gh) = GRID;
        let spread = |row: usize, out: &mut [u16]| {
            for (x, p) in out.chunks_exact_mut(4).enumerate() {
                let f = x as f32 * (gw - 1) as f32 / w as f32;
                let (i, f) = (f as usize, f.fract());
                let (l, r) = (grid[row * gw + i], grid[row * gw + i + 1]);
                for k in 0..3 {
                    p[k] = ((l[k] + (r[k] - l[k]) * f).clamp(0.0, 254.0) * 256.0) as u16;
                }
                p[3] = 255 << 8;
            }
        };
        let mut have = usize::MAX;
        for (y, line) in data.chunks_exact_mut(w * 4).take(h).enumerate() {
            let f = y as f32 * (gh - 1) as f32 / h as f32;
            let (row, f) = (f as usize, (f.fract() * 256.0) as u32);
            if row != have {
                if have != usize::MAX && row == have + 1 {
                    std::mem::swap(&mut self.a, &mut self.b);
                } else {
                    spread(row, &mut self.a);
                }
                spread(row + 1, &mut self.b);
                have = row;
            }
            let grain = &self.grain[y % 4 * w * 4..][..w * 4];
            for (((d, a), b), g) in line.iter_mut().zip(&self.a).zip(&self.b).zip(grain) {
                *d = ((((*a as u32 * (256 - f) + *b as u32 * f) >> 8) + *g as u32) >> 8) as u8;
            }
        }
    }
}

impl Stage {
    fn new(links: Links, w: u32, h: u32) -> Stage {
        let (scale, size) = Self::measure(w, h);
        let plain = colors(None);
        let now = Instant::now();
        Stage {
            c: Canvas::new(w as f32 / scale, h as f32 / scale, scale),
            size,
            links,
            key: String::new(),
            words: Words::Looking,
            song: Vec::new(),
            lines: Vec::new(),
            shift: 0.0,
            scroll: 0.0,
            cur: None,
            cover: None,
            small: None,
            big: None,
            big_rx: None,
            colors: plain,
            goal: plain,
            intro: 0.0,
            fresh: 0.0,
            solo: 0.0,
            ui: 1.0,
            beat: Default::default(),
            t: 0.0,
            slow: 0.0,
            mouse: None,
            moved: now,
            zones: Vec::new(),
            note: None,
            volume: None,
            screens: 1,
            light: Light::default(),
            ground: tiny_skia::Pixmap::new(w, h).expect("pixmap"),
            ground_at: None,
        }
    }

    fn measure(w: u32, h: u32) -> (f32, (f32, f32)) {
        let scale = (h as f32 / 1080.0).min(w as f32 / 900.0);
        (scale, (w as f32 / scale, h as f32 / scale))
    }

    fn resize(&mut self, w: u32, h: u32) {
        let (scale, size) = Self::measure(w, h);
        self.c.resize(size.0, size.1, scale);
        self.c.trim_idle();
        self.size = size;
        self.ground = tiny_skia::Pixmap::new(self.c.pm.width(), self.c.pm.height()).expect("pixmap");
        self.ground_at = None;
        self.lay();
    }

    fn wide(&self) -> bool {
        self.size.0 > self.size.1 * 1.25
    }

    /// Where the lines go: (left, width, middle, letters' size).
    fn column(&self) -> (f32, f32, f32, f32) {
        let (w, h) = self.size;
        if self.wide() {
            let left = w * 0.08 + 400.0 + w * 0.06;
            (left, w * 0.94 - left, h * 0.45, 66.0)
        } else {
            (w * 0.08, w * 0.84, h * 0.52, 54.0)
        }
    }

    /// Break the song's lines to the width and stack them.
    fn lay(&mut self) {
        let (_, width, _, px) = self.column();
        let mut y = 0.0;
        self.lines = self
            .song
            .iter()
            .map(|(_, s, _)| {
                let r = rows(&self.c, if s.trim().is_empty() { "♪" } else { s }, px, width);
                let l = Line { y, rows: r };
                y += l.rows.len() as f32 * px * 1.25 + px * 0.7;
                l
            })
            .collect();
    }

    fn middle_of(&self, i: usize) -> f32 {
        self.lines.get(i).map_or(0.0, |l| l.y + l.rows.len() as f32 * self.column().3 * 1.25 / 2.0)
    }

    /// One step in time. Answers whether something moves (else it can rest).
    fn step(&mut self, dt: f32, media: Option<&sys::Media>) -> bool {
        let quiet = sys::reduce_motion();
        let playing = media.is_some_and(|m| m.playing);
        let key = media.map_or(String::new(), |m| format!("{}\u{1}{}", m.title, m.artist));
        if key != self.key {
            self.key = key.clone();
            self.fresh = 0.0;
            self.song.clear();
            self.lines.clear();
            self.cur = None;
            self.words = Words::Missing;
            if let Some(m) = media.filter(|m| !m.is_tiktok()) {
                self.words = Words::Looking;
                let _ = self.links.ask.send(lyrics::Request { key: key.clone(), title: m.title.clone(), artist: m.artist.clone(), duration: m.duration });
            }
        }
        if self.words == Words::Looking {
            let found = self.links.lyrics.lock().unwrap().as_ref().filter(|l| l.key == key).map(|l| {
                l.lines.iter().enumerate().map(|(i, (t, s))| (*t, s.clone(), l.words.get(i).cloned().unwrap_or_default())).collect::<Vec<_>>()
            });
            if let Some(song) = found {
                self.words = if song.is_empty() { Words::Missing } else { Words::Here };
                self.shift = crate::load_shifts().get(&key).copied().unwrap_or(0.0);
                self.song = song;
                self.lay();
                self.scroll = self.middle_of(0) + 60.0;
                self.fresh = 0.0;
            }
        }
        let cover = media.and_then(|m| m.cover.clone());
        if cover.as_ref().map(Arc::as_ptr) != self.cover.as_ref().map(Arc::as_ptr) {
            self.goal = colors(cover.as_deref().map(Vec::as_slice));
            self.big = None;
            self.big_rx = cover.is_some().then(|| {
                let (tx, rx) = channel();
                std::thread::spawn(move || {
                    if let Some(px) = sys::big_cover(BIG) {
                        let _ = tx.send((bgra(&px), BIG));
                    }
                });
                rx
            });
            self.small = cover.as_deref().map(|p| bgra(p));
            self.cover = cover;
            self.ground_at = None;
        }
        if let Some(b) = self.big_rx.as_ref().and_then(|r| r.try_recv().ok()) {
            self.big = Some(b);
            self.big_rx = None;
            self.ground_at = None;
        }
        self.cur = media.and_then(|m| {
            let at = m.position_now() + self.shift + 0.25;
            self.song.partition_point(|l| l.0 <= at).checked_sub(1)
        });
        let to = self.middle_of(self.cur.unwrap_or(0));
        let seen = self.moved.elapsed().as_secs_f32() < UI_STAY || !playing;
        let mut moves = false;
        let mut ground = false;
        if quiet {
            (self.scroll, self.intro, self.fresh) = (to, 1.0, 1.0);
            self.solo = (self.words != Words::Here) as u8 as f32;
            self.ui = seen as u8 as f32;
            self.colors = self.goal;
        } else {
            let far = (to - self.scroll).abs();
            moves |= ease(&mut self.scroll, to, dt, 0.16);
            if far < 0.3 {
                self.scroll = to;
                moves = false;
            }
            ground |= ease(&mut self.intro, 1.0, dt, 0.18);
            ground |= ease(&mut self.fresh, 1.0, dt, 0.25);
            if self.words != Words::Looking {
                ground |= ease(&mut self.solo, (self.words != Words::Here) as u8 as f32, dt, 0.22);
            }
            moves |= ease(&mut self.ui, seen as u8 as f32, dt, 0.12);
            for (c, g) in self.colors.iter_mut().zip(self.goal) {
                for k in 0..3 {
                    ease(&mut c[k], g[k], dt, 0.6);
                }
            }
            if playing && !sys::power_saving() {
                self.t += dt;
                self.beat.step(dt, audio::peak());
                if reg::get_bool("Vinyl", false) {
                    crate::studio::ANGLE.set((crate::studio::ANGLE.get() + dt * 0.94) % std::f32::consts::TAU);
                }
            }
        }
        let spins = playing && !quiet && !sys::power_saving() && reg::get_bool("Vinyl", false);
        if !moves {
            self.slow += dt * playing as u8 as f32;
        }
        // (not while the lines roll: a longer picture among short ones would show as a jerk)
        if ground || spins || !moves && self.ground_at.is_some_and(|t| t.elapsed().as_millis() > 85) {
            self.ground_at = None;
        }
        moves || ground || self.note.as_ref().is_some_and(|n| n.1.elapsed().as_secs_f32() < 1.6)
    }

    fn light(&mut self) {
        let (gw, gh) = GRID;
        let ratio = self.size.0 / self.size.1;
        // each color wanders on its own slow loop
        let spots: [(f32, f32, f32); 4] = std::array::from_fn(|i| {
            let t = self.slow * [0.11, 0.083, 0.097, 0.071][i] + i as f32 * 1.7;
            let (bx, by) = [(0.18, 0.2), (0.85, 0.15), (0.2, 0.88), (0.82, 0.8)][i];
            ((bx + 0.17 * t.sin()) * ratio, by + 0.17 * (t * 1.31).cos(), 0.62 + 0.08 * (t * 0.7).sin())
        });
        let lift = (0.95 + 0.12 * self.beat.level) * self.intro;
        let grid: Vec<[f32; 3]> = (0..gw * gh)
            .map(|i| {
                let (x, y) = ((i % gw) as f32 / (gw - 1) as f32 * ratio, (i / gw) as f32 / (gh - 1) as f32);
                let mut p = [11.0f32, 7.0, 7.0];
                for ((sx, sy, r), col) in spots.iter().zip(&self.colors) {
                    let d = ((x - sx).powi(2) + (y - sy).powi(2)) / (r * r);
                    let k = (-d * 2.2).exp() * lift;
                    for c in 0..3 {
                        p[c] += col[2 - c] * k;
                    }
                }
                p
            })
            .collect();
        let (w, h) = (self.c.pm.width() as usize, self.c.pm.height() as usize);
        self.light.paint(self.c.pm.data_mut(), w, h, &grid);
    }

    fn draw(&mut self, media: Option<&sys::Media>) {
        self.zones.clear();
        if self.ground_at.is_none() {
            self.ground_at = Some(Instant::now());
            self.light();
            self.names(media);
            self.ground.data_mut().copy_from_slice(self.c.pm.data());
        } else {
            self.c.pm.data_mut().copy_from_slice(self.ground.data());
        }
        if let Some(m) = media {
            self.sing(m);
        }
        self.buttons(media);
    }

    /// Where the cover is: (side, middle, top).
    fn cover_at(&self) -> (f32, f32, f32) {
        let (w, h) = self.size;
        let mix = |a: f32, b: f32| a + (b - a) * self.solo;
        if self.wide() { (mix(400.0, 440.0), mix(w * 0.08 + 200.0, w / 2.0), h * 0.45 - mix(270.0, 300.0)) } else { (mix(150.0, 420.0), mix(w * 0.08 + 75.0, w / 2.0), mix(h * 0.06, h * 0.2)) }
    }

    /// The cover, and the song under it (beside it on a tall screen).
    fn names(&mut self, media: Option<&sys::Media>) {
        let (w, h) = self.size;
        let a = self.intro;
        let left = self.column().0;
        let wide = self.wide();
        let solo = self.solo;
        let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
        let Some(m) = media else {
            self.c.text(tr("Play a song", "Hãy phát một bài hát"), w / 2.0, h / 2.0, 40.0, 0.5, 0.5, INK, a * 0.6);
            return;
        };
        let fresh = a * mix(0.25, 1.0, self.fresh);
        let (side, cx, top) = self.cover_at();
        let c = &mut self.c;
        let (s, x0, y0) = (side, cx - side / 2.0, top);
        match (&self.big, &self.small) {
            (Some((p, n)), _) => c.cover(p, *n, x0, y0, s, s, 26.0, fresh),
            (None, Some(p)) => c.cover(p, sys::COVER_PX, x0, y0, s, s, 26.0, fresh),
            _ => {
                c.rrect(x0, y0, s, s, 26.0, INK, fresh * 0.08);
                c.icon('\u{EC4F}', cx, top + side / 2.0, side * 0.32, INK, fresh * 0.5);
            }
        }
        let beside = !wide && solo < 0.5;
        let (tx, ty, ha, room) = if beside { (cx + side / 2.0 + 28.0, top + side / 2.0 - 18.0, 0.0, w * 0.92 - (cx + side / 2.0 + 28.0)) } else {
            (cx, top + side + 58.0, 0.5, if wide { mix(left - w * 0.08 - 24.0, w * 0.7, solo).max(side) } else { w * 0.84 })
        };
        let title = c.fit(&m.title, 34.0, room);
        c.text(&title, tx, ty, 34.0, ha, 0.5, INK, fresh);
        c.text(&title, tx + 0.7, ty, 34.0, ha, 0.5, INK, fresh * 0.7);
        let artist = c.fit(&m.artist, 23.0, room);
        c.text(&artist, tx, ty + 42.0, 23.0, ha, 0.5, INK, fresh * 0.62);
        if self.words != Words::Here {
            let s = if self.words == Words::Looking { tr("Looking for the lyrics…", "Đang tìm lời…") } else { tr("No lyrics for this song", "Bài này chưa có lời") };
            c.text(s, cx, ty + 92.0, 19.0, 0.5, 0.5, INK, fresh * 0.4 * solo);
        }
    }

    /// The lines, clearest at the middle.
    fn sing(&mut self, m: &sys::Media) {
        let h = self.size.1;
        let (left, width, mid, px) = self.column();
        let fresh = self.intro * (0.25 + 0.75 * self.fresh);
        let (side, _, top) = self.cover_at();
        let c = &mut self.c;
        let pos = m.position_now() + self.shift;
        let (y_top, y_end) = (if self.size.0 > h * 1.25 { 40.0 } else { top + side + 40.0 }, h - 150.0);
        for (i, l) in self.lines.iter().enumerate() {
            let y = mid + l.y - self.scroll;
            let tall = l.rows.len() as f32 * px * 1.25;
            if y + tall < y_top || y > y_end {
                continue;
            }
            // (they fade out toward both ends)
            let edge = ((y + tall / 2.0 - y_top) / 130.0).min((y_end - y - tall / 2.0) / 130.0).clamp(0.0, 1.0);
            let on = self.cur == Some(i);
            let hot = self.ui > 0.3 && self.mouse.is_some_and(|(mx, my)| mx >= left - 20.0 && mx <= left + width && my >= y - 10.0 && my <= y + tall + 10.0);
            let away = self.cur.map_or(i + 1, |k| i.abs_diff(k)) as f32;
            let dim = if hot { 0.7 } else { (0.42 - 0.06 * away).max(0.16) };
            let k = if !on { 0.0 } else {
                let (t0, s, words) = &self.song[i];
                lyrics::sung_words(words, pos).unwrap_or_else(|| crate::sung(s, *t0, self.song.get(i + 1).map(|n| n.0), pos))
            };
            for (j, (row, from, to)) in l.rows.iter().enumerate() {
                let ry = y + (j as f32 + 0.5) * px * 1.25;
                let al = fresh * edge;
                let k = ((k - from) / (to - from).max(0.001)).clamp(0.0, 1.0);
                let lo = if on { 0.5 } else { dim };
                // twice, a hair apart: heavier letters
                for (dx, f) in [(0.0, 1.0), (1.1, 0.75)] {
                    c.text_sweep(row, left + dx, ry, px, 0.0, 0.5, (INK, al * lo * f), (INK, al * f), if on { k } else { 0.0 });
                }
            }
            if m.duration > 0.0 {
                self.zones.push(((left - 20.0, y - 10.0, width + 20.0, tall + 20.0), Do::Line(i)));
            }
        }
    }

    /// The song's progress and the buttons, while the mouse moves.
    fn buttons(&mut self, media: Option<&sys::Media>) {
        let (w, h) = self.size;
        let a = self.ui * self.intro;
        let c = &mut self.c;
        if let Some((s, at)) = &self.note {
            let k = (1.6 - at.elapsed().as_secs_f32()).clamp(0.0, 0.3) / 0.3;
            let tw = c.text_width(s, 20.0) + 44.0;
            c.rrect((w - tw) / 2.0, 36.0, tw, 44.0, 22.0, [12, 12, 16], k * 0.7);
            c.text(s, w / 2.0, 58.0, 20.0, 0.5, 0.5, INK, k);
        }
        if a < 0.02 {
            return;
        }
        let mouse = self.mouse;
        let over = |x: f32, y: f32, zw: f32, zh: f32| mouse.is_some_and(|(mx, my)| mx >= x && mx <= x + zw && my >= y && my <= y + zh);
        let (x0, x1) = (w * 0.08, w * 0.92);
        if let Some(m) = media.filter(|m| m.duration > 0.0) {
            let y = h - 112.0;
            let pos = m.position_now();
            let at = x0 + (x1 - x0) * (pos / m.duration).clamp(0.0, 1.0) as f32;
            let hot = over(x0 - 10.0, y - 20.0, x1 - x0 + 20.0, 40.0);
            c.line(at, y, x1, y, if hot { 5.0 } else { 3.0 }, INK, a * 0.24);
            // mig's own wave, as on the music card
            let amp = if m.playing { 5.0 } else { 1.6 };
            let mut pts: Vec<(f32, f32)> = Vec::new();
            let mut x = x0;
            while x < at {
                pts.push((x, y + amp * ((at - x) / 24.0).min(1.0) * ((x - x0) * 0.24 - self.t * 5.0).sin()));
                x += 2.5;
            }
            pts.push((at, y));
            if pts.len() > 1 {
                c.polyline(&pts, 4.0, INK, a * 0.85);
            }
            c.rrect(at - 3.0, y - 13.0, 6.0, 26.0, 3.0, INK, a);
            c.text(&crate::mmss(pos), x0, y + 34.0, 18.0, 0.0, 0.5, INK, a * 0.6);
            c.text(&format!("-{}", crate::mmss(m.duration - pos)), x1, y + 34.0, 18.0, 1.0, 0.5, INK, a * 0.6);
            self.zones.push(((x0 - 10.0, y - 20.0, x1 - x0 + 20.0, 40.0), Do::Bar));
        }
        let y = h - 54.0;
        let mut list: Vec<(char, f32, f32, Do, &str)> = Vec::new();
        if let Some(m) = media {
            list.push(('\u{E892}', w / 2.0 - 84.0, 24.0, Do::Media(MediaCmd::Prev), ""));
            list.push((if m.playing { '\u{E769}' } else { '\u{E768}' }, w / 2.0, 30.0, Do::Media(MediaCmd::Toggle), ""));
            list.push(('\u{E893}', w / 2.0 + 84.0, 24.0, Do::Media(MediaCmd::Next), ""));
        }
        // (over the times: a corner of their own, at the top)
        list.push(('\u{E73F}', w - 56.0, 22.0, Do::Close, tr("Close · Esc", "Đóng · Esc")));
        if self.screens > 1 {
            list.push(('\u{E7F4}', w - 116.0, 22.0, Do::Screen, tr("Next screen", "Sang màn hình khác")));
        }
        for (icon, x, size, act, label) in list {
            let y = if label.is_empty() { y } else { 56.0 };
            let hot = over(x - 28.0, y - 28.0, 56.0, 56.0);
            c.circle(x, y, 28.0, INK, a * if hot { 0.2 } else if label.is_empty() { 0.0 } else { 0.08 });
            c.icon(icon, x, y, size, INK, a * if hot { 1.0 } else { 0.85 });
            if hot && !label.is_empty() {
                c.text(label, w - 28.0, y + 50.0, 17.0, 1.0, 0.5, INK, a * 0.75);
            }
            self.zones.push(((x - 28.0, y - 28.0, 56.0, 56.0), act));
        }
    }

    fn at(&self, p: (f32, f32)) -> Option<Do> {
        self.zones.iter().rev().find(|((x, y, w, h), _)| p.0 >= *x && p.0 <= x + w && p.1 >= *y && p.1 <= y + h).map(|z| z.1)
    }

    fn seek(&self, to: impl FnOnce(&sys::Media) -> f64) {
        if let Some(m) = self.links.info.lock().unwrap().media.as_ref().filter(|m| m.duration > 0.0) {
            let _ = self.links.cmd.send(MediaCmd::Seek(to(m).clamp(0.0, m.duration)));
        }
    }

    fn louder(&mut self, by: f32) {
        // (its own number while turning fast: the audio thread is a little behind)
        let now = self.volume.filter(|v| v.1.elapsed().as_millis() < 600).map_or_else(|| audio::state().level, |v| v.0);
        let v = (now + by).clamp(0.0, 1.0);
        self.volume = Some((v, Instant::now()));
        audio::send(audio::Cmd::SetVolume(v));
        self.note = Some((format!("{} {:.0}%", tr("Volume", "Âm lượng"), v * 100.0), Instant::now()));
    }
}

/// The cover asked for at this size (px).
const BIG: u32 = 400;

thread_local! {
    static STAGE: RefCell<Option<Box<Stage>>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Stage) -> R) -> Option<R> {
    STAGE.with(|s| s.try_borrow_mut().ok().and_then(|mut s| s.as_deref_mut().map(f)))
}

/// The screen it was last on, else the one the mouse is on.
fn screen() -> Option<monitors::Mon> {
    let all = monitors::list();
    let last = reg::get_dword(reg::SETTINGS, "StageScreen").unwrap_or(0);
    let (x, y) = sys::cursor_pos().unwrap_or_default();
    let under: HMONITOR = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let i = all.iter().position(|m| last != 0 && m.num == last).or_else(|| all.iter().position(|m| m.handle == under)).unwrap_or(0);
    all.into_iter().nth(i)
}

fn place(hwnd: HWND, r: RECT) {
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let _ = SetWindowPos(hwnd, None, r.left, r.top, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
    }
    with(|s| {
        s.resize(w.max(1) as u32, h.max(1) as u32);
        s.screens = monitors::list().len();
    });
}

fn run(links: Links) {
    let Some(mon) = screen() else { return };
    let r = mon.rect;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.stage");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        let title = windows::core::HSTRING::from(format!("mig · {}", tr("Full-screen lyrics", "Lời toàn màn hình")));
        let Ok(hwnd) = CreateWindowExW(WS_EX_APPWINDOW, class, &title, WS_POPUP, r.left, r.top, w, h, None, None, Some(inst.into()), None) else { return };
        let mut stage = Stage::new(links, w.max(1) as u32, h.max(1) as u32);
        stage.screens = monitors::list().len();
        STAGE.with(|s| *s.borrow_mut() = Some(Box::new(stage)));
        WINDOW.store(hwnd.0 as isize, Ordering::Release);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut last = Instant::now() - Duration::from_millis(16);
        let mut awake = false;
        let mut msg = MSG::default();
        'show: loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    break 'show;
                }
                DispatchMessageW(&msg);
            }
            let from = Instant::now();
            let dt = (from - last).as_secs_f32().min(0.1);
            last = from;
            let (moves, playing) = with(|s| {
                let media = s.links.info.lock().unwrap().media.clone();
                let moves = s.step(dt, media.as_ref());
                s.draw(media.as_ref());
                let dc = GetDC(Some(hwnd));
                crate::snap::paint(s.c.pm.width(), s.c.pm.height(), s.c.pm.data(), dc);
                ReleaseDC(Some(hwnd), dc);
                (moves, media.is_some_and(|m| m.playing))
            })
            .unwrap_or_default();
            // the screen stays on while it plays
            if playing != awake {
                awake = playing;
                SetThreadExecutionState(if playing { ES_CONTINUOUS | ES_DISPLAY_REQUIRED } else { ES_CONTINUOUS });
            }
            // a roll at 60 a second, the slow light at 30, and never more than a third of the time
            // drawing (a 4K screen on a slow computer gets fewer pictures instead)
            let gap = Duration::from_millis(if moves { 14 } else if playing && !sys::power_saving() { 30 } else { 90 }).max(from.elapsed() * 3);
            while from.elapsed() < gap {
                if !moves && !playing {
                    MsgWaitForMultipleObjects(None, false, (gap - from.elapsed().min(gap)).as_millis() as u32, QS_ALLINPUT);
                    break;
                }
                if DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
        SetThreadExecutionState(ES_CONTINUOUS);
        STAGE.with(|s| *s.borrow_mut() = None);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let point = |s: &Stage| ((lp.0 as i16) as f32 / s.c.scale, ((lp.0 >> 16) as i16) as f32 / s.c.scale);
    let close = || unsafe {
        let _ = DestroyWindow(hwnd);
    };
    unsafe {
        match msg {
            WM_PAINT => {
                let _ = ValidateRect(Some(hwnd), None);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_MOUSEMOVE => {
                with(|s| {
                    let p = point(s);
                    // (Windows sends one when a window appears under a mouse at rest)
                    if s.mouse != Some(p) {
                        s.mouse = Some(p);
                        s.moved = Instant::now();
                    }
                });
            }
            WM_SETCURSOR => {
                let shape = with(|s| (s.ui > 0.05 || s.moved.elapsed().as_secs_f32() < UI_STAY).then(|| if s.mouse.and_then(|p| s.at(p)).is_some() { IDC_HAND } else { IDC_ARROW })).flatten();
                SetCursor(shape.and_then(|c| LoadCursorW(None, c).ok()));
                return LRESULT(1);
            }
            WM_LBUTTONDOWN => {
                let hit = with(|s| {
                    let p = point(s);
                    s.moved = Instant::now();
                    let hit = s.at(p);
                    match hit {
                        Some(Do::Media(c)) => {
                            let _ = s.links.cmd.send(c);
                        }
                        Some(Do::Bar) => {
                            let k = ((p.0 / s.size.0 - 0.08) / 0.84).clamp(0.0, 1.0) as f64;
                            s.seek(|m| k * m.duration);
                        }
                        Some(Do::Line(i)) => {
                            let t = s.song.get(i).map_or(0.0, |l| l.0) - s.shift;
                            s.seek(|_| t);
                        }
                        _ => {}
                    }
                    hit
                });
                match hit.flatten() {
                    Some(Do::Close) => close(),
                    Some(Do::Screen) => {
                        let all = monitors::list();
                        let mut r = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut r);
                        let i = all.iter().position(|m| m.rect == r).map_or(0, |i| (i + 1) % all.len());
                        if let Some(m) = all.get(i) {
                            reg::set_dword(reg::SETTINGS, "StageScreen", m.num);
                            place(hwnd, m.rect);
                        }
                    }
                    _ => {}
                }
            }
            WM_MOUSEWHEEL => {
                with(|s| s.louder((wp.0 >> 16) as i16 as f32 / 120.0 * 0.02));
            }
            WM_KEYDOWN => match VIRTUAL_KEY(wp.0 as u16) {
                VK_ESCAPE | VK_F11 => close(),
                VK_SPACE => {
                    with(|s| s.links.cmd.send(MediaCmd::Toggle));
                }
                k @ (VK_LEFT | VK_RIGHT) => {
                    with(|s| s.seek(|m| m.position_now() + if k == VK_LEFT { -5.0 } else { 5.0 }));
                }
                k @ (VK_UP | VK_DOWN) => {
                    with(|s| s.louder(if k == VK_UP { 0.05 } else { -0.05 }));
                }
                _ => {}
            },
            WM_DISPLAYCHANGE => {
                // a screen went, or changed its size
                if let Some(m) = screen() {
                    place(hwnd, m.rect);
                }
            }
            WM_CLOSE => close(),
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(w: u32, h: u32) -> (Stage, sys::Media) {
        let links = Links { info: Default::default(), cmd: channel().0, lyrics: Default::default(), ask: channel().0 };
        let n = sys::COVER_PX;
        let cover: Vec<u8> = (0..n * n).flat_map(|i| { let (x, y) = (i % n, i / n); [(60 + x * 2) as u8, (40 + y) as u8, (230 - y * 2) as u8, 255] }).collect();
        let words = ["Down by the river the lanterns glow", "", "We carried the summer home in our hands and never once looked over our shoulders", "Đêm nay gió hát trên đồi", "And the stars came out to see", "夜の川に灯りが揺れて歌が聞こえるまで歩いていこう", "Hold on to the light"];
        let m = sys::Media { title: "Evening over the hills".into(), artist: "The Paper Lanterns".into(), playing: true, position: 13.6, duration: 60.0, sampled: Instant::now(), cover: Some(Arc::new(cover)), source: String::new(), players: 1, shuffle: None, repeat: None, video_url: None, avatar: None };
        *links.lyrics.lock().unwrap() = Some(lyrics::Lyrics { key: format!("{}\u{1}{}", m.title, m.artist), lines: words.iter().enumerate().map(|(i, s)| (4.0 * i as f64 + 1.0, s.to_string())).collect(), words: vec![Vec::new(); words.len()] });
        (Stage::new(links, w, h), m)
    }

    #[test]
    fn follows_the_song_and_a_click_finds_its_line() {
        let (mut s, m) = stage(1920, 1080);
        for _ in 0..200 {
            s.step(0.03, Some(&m));
        }
        assert_eq!(s.cur, Some(3));
        assert!((s.scroll - s.middle_of(3)).abs() < 0.5 && s.solo == 0.0);
        s.draw(Some(&m));
        let (left, _, mid, _) = s.column();
        assert_eq!(s.at((left + 30.0, mid)), Some(Do::Line(3)));
        assert!(s.lines[2].rows.len() > 1 && s.lines[5].rows.len() > 1, "long lines break");
        // no lyrics: the cover goes to the middle
        let other = sys::Media { title: "Else".into(), ..m };
        *s.links.lyrics.lock().unwrap() = Some(lyrics::Lyrics { key: "Else\u{1}The Paper Lanterns".into(), lines: Vec::new(), words: Vec::new() });
        for _ in 0..200 {
            s.step(0.03, Some(&other));
        }
        assert!(s.solo == 1.0 && s.lines.is_empty());
        s.draw(Some(&other));
        s.draw(None);
    }

    #[test]
    fn rows_keep_every_letter() {
        let c = Canvas::new(10.0, 10.0, 1.0);
        for s in ["one two three four five six seven", "không gian rộnglắmkhôngcódấucáchnàocả đâu", "夜の川に灯りが揺れて歌が聞こえる", ""] {
            let r = rows(&c, s, 30.0, 200.0);
            assert_eq!(r.iter().flat_map(|r| r.0.chars()).filter(|c| *c != ' ').collect::<String>(), s.replace(' ', ""));
            assert!(r.iter().all(|r| c.text_width(&r.0, 30.0) <= 200.0));
            assert!(r.windows(2).all(|p| p[0].2 == p[1].1) && r.last().is_none_or(|r| r.2 == 1.0));
        }
    }

    #[test]
    fn light_is_even_and_words_stay_readable() {
        let mut l = Light::default();
        let (w, h) = (333, 101);
        let mut px = vec![0u8; w * h * 4];
        l.paint(&mut px, w, h, &vec![[40.0, 80.5, 120.0]; GRID.0 * GRID.1]);
        assert!(px.chunks_exact(4).all(|p| p[0].abs_diff(40) < 2 && p[1].abs_diff(80) < 2 && p[2].abs_diff(120) < 2 && p[3] == 255));
        let n = (sys::COVER_PX * sys::COVER_PX) as usize;
        for cover in [[255u8, 255, 255, 255], [255, 240, 0, 255], [0, 0, 0, 255], [10, 20, 255, 255]] {
            for c in colors(Some(&cover.repeat(n))) {
                assert!(0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2] < 70.0, "{cover:?} {c:?}");
            }
        }
    }

    /// cargo test --release stage::tests::pictures -- --ignored --nocapture (STAGE_OUT: a folder)
    #[test]
    #[ignore = "writes pictures"]
    fn pictures() {
        let out = std::env::var("STAGE_OUT").unwrap();
        for (name, w, h, words, ui) in [("wide", 1920, 1080, true, 1.0), ("rest", 2560, 1440, true, 0.0), ("tall", 1080, 1920, true, 1.0), ("none", 1920, 1080, false, 1.0), ("4k", 3840, 2160, true, 1.0)] {
            let (mut s, m) = stage(w, h);
            if !words {
                s.links.lyrics.lock().unwrap().as_mut().unwrap().lines.clear();
            }
            for _ in 0..200 {
                s.step(0.03, Some(&m));
            }
            s.ui = ui;
            s.screens = 2;
            s.draw(Some(&m));
            let t = Instant::now();
            for _ in 0..20 {
                s.draw(Some(&m));
            }
            let all = t.elapsed() / 20;
            let t = Instant::now();
            for _ in 0..20 {
                s.light();
            }
            println!("{name} {w}x{h}: {all:?} a picture, {:?} the light", t.elapsed() / 20);
            s.ground_at = None;
            let t = Instant::now();
            s.draw(Some(&m));
            println!("    with the ground {:?}", t.elapsed());
            for p in s.c.pm.data_mut().chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            s.c.pm.save_png(format!("{out}/stage-{name}.png")).unwrap();
        }
    }
}
