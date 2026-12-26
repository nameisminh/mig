//! A long capture (the ↓ button of Capture & annotate): the area is scrolled down step by step by
//! the mouse wheel and each new part is joined under the last, into one tall picture. It ends at
//! the bottom of the page, on Esc or a click, when the mouse is moved away, or at `MAX_H`.
//! How far a step went is read off the pictures themselves, so any app that scrolls will do; bars
//! that stay put at the top or bottom are kept once.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::draw::Canvas;
use crate::events::{self, Event};
use crate::i18n::tr;

/// The tallest picture made (px).
const MAX_H: usize = 20_000;
/// Each row of pixels is compared in this many pieces.
const PARTS: usize = 16;

static BUSY: AtomicBool = AtomicBool::new(false);

/// One is being taken: the island stays out of the way.
pub fn active() -> bool {
    BUSY.load(Ordering::Relaxed)
}

// ---------------------------------------------------------------- joining

/// A picture's rows, each piece of a row as one number.
struct Rows {
    h: usize,
    hash: Vec<u32>,
    /// a piece of a single color: it matches anywhere, so it proves nothing
    flat: Vec<bool>,
}

impl Rows {
    fn of(px: &[u8], w: usize) -> Rows {
        let h = px.len() / (w * 4);
        // (not the right edge: a scroll bar moves there by itself)
        let part = ((w - (w / 10).min(24)) / PARTS).max(1);
        let (mut hash, mut flat) = (Vec::with_capacity(h * PARTS), Vec::with_capacity(h * PARTS));
        for row in px.chunks_exact(w * 4) {
            for b in 0..PARTS {
                let s = &row[(b * part).min(w - 1) * 4..((b + 1) * part).min(w) * 4];
                let first = s.first_chunk::<4>().copied().unwrap_or_default();
                let mut v = 0x811c_9dc5u32;
                let mut one = true;
                for p in s.chunks_exact(4) {
                    let p = [p[0], p[1], p[2], p[3]];
                    one &= p == first;
                    v = (v ^ u32::from_le_bytes(p)).wrapping_mul(0x0100_0193).rotate_left(5);
                }
                hash.push(v);
                flat.push(one);
            }
        }
        Rows { h, hash, flat }
    }

    /// How much of what can be told apart is at the same place in both: (moved, stayed).
    fn moved(&self, was: &Rows) -> (usize, usize) {
        let mut n = (0, 0);
        for i in (0..self.hash.len()).filter(|&i| !self.flat[i] || !was.flat[i]) {
            if self.hash[i] == was.hash[i] { n.1 += 1 } else { n.0 += 1 }
        }
        n
    }

    /// The same picture, but for a blinking caret or a hovered link.
    fn still(&self, was: &Rows) -> bool {
        let (moved, stayed) = self.moved(was);
        moved < 6 || moved * 50 < moved + stayed
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Still,
    /// scrolled by `by` rows; the last `foot` rows stay put (a bar at the bottom)
    By { by: usize, foot: usize },
    /// changed, and not by scrolling a part of its height
    Lost,
}

/// How far the page went from `was` to `now`. `expect`: about how far it should be (0: not known),
/// to choose by when several answers fit (a table of equal rows).
fn step(was: &Rows, now: &Rows, expect: usize) -> Step {
    if now.still(was) {
        return Step::Still;
    }
    let h = now.h;
    let same = |y: &usize| was.hash[y * PARTS..(y + 1) * PARTS] == now.hash[y * PARTS..(y + 1) * PARTS];
    let head = (0..h).take_while(same).count();
    let foot = (0..h).rev().take_while(same).count();
    // the pieces that moved (what stayed is a side bar, or empty)
    let live: Vec<(usize, usize)> = (head..h - foot)
        .flat_map(|y| (0..PARTS).map(move |b| (y, b)))
        .filter(|(y, b)| !now.flat[y * PARTS + b] && now.hash[y * PARTS + b] != was.hash[y * PARTS + b])
        .collect();
    let mut fits: Vec<(f32, usize, usize)> = Vec::new(); // (share that fits, how many, by)
    for by in 1..(h - foot - head).saturating_sub(8) {
        let end = h - foot - by;
        let (mut all, mut hit) = (0usize, 0usize);
        for &(y, b) in live.iter().take_while(|l| l.0 < end) {
            all += 1;
            hit += (now.hash[y * PARTS + b] == was.hash[(y + by) * PARTS + b]) as usize;
        }
        // (a video playing in it, or a page that loads, never fits; what is unrelated fits nowhere)
        if hit >= 12 && hit * 10 >= all * 4 {
            fits.push((hit as f32 / all as f32, hit, by));
        }
    }
    let best = fits.iter().map(|f| f.0).fold(0.0, f32::max);
    let good = fits.iter().filter(|f| f.0 >= best - 0.03);
    let chosen = if expect > 0 { good.min_by_key(|f| f.2.abs_diff(expect)) } else { good.max_by_key(|f| f.1) };
    chosen.map_or(Step::Lost, |f| Step::By { by: f.2, foot })
}

/// The tall picture so far (top-down BGRA).
struct Long {
    w: usize,
    px: Vec<u8>,
    last: Rows,
}

impl Long {
    fn new(w: usize, px: Vec<u8>) -> Long {
        Long { last: Rows::of(&px, w), w, px }
    }

    fn height(&self) -> usize {
        self.px.len() / (self.w * 4)
    }

    /// Join the next look at the page.
    fn push(&mut self, px: &[u8], rows: Rows, expect: usize) -> Step {
        let s = step(&self.last, &rows, expect);
        if let Step::By { by, foot } = s {
            // the bar at the bottom moves down with the end
            self.px.truncate(self.px.len() - foot * self.w * 4);
            self.px.extend_from_slice(&px[(rows.h - foot - by) * self.w * 4..]);
            self.last = rows;
        }
        s
    }
}

/// Scroll and join until the end. `grab`: the area now; `wheel`: turn it down so many notches;
/// `stop`: asked to end (told how tall the picture is).
fn take(w: usize, mut grab: impl FnMut() -> Option<Vec<u8>>, mut wheel: impl FnMut(usize), mut stop: impl FnMut(usize) -> bool, pause: Duration) -> Option<Long> {
    let mut long = Long::new(w, grab()?);
    let (mut notches, mut notch, mut missed) = (1usize, 0usize, 0);
    while !stop(long.height()) && long.height() < MAX_H {
        wheel(notches);
        // wait until it has moved and come to rest (smooth scrolling takes a while)
        let asked = Instant::now();
        std::thread::sleep(pause * 2);
        let mut px = grab()?;
        let mut rows = Rows::of(&px, w);
        while asked.elapsed() < pause * 25 {
            std::thread::sleep(pause);
            let next = grab()?;
            let now = Rows::of(&next, w);
            let rest = now.still(&rows);
            (px, rows) = (next, now);
            if rest && (!rows.still(&long.last) || asked.elapsed() > pause * 12) {
                break;
            }
        }
        let mut s = long.push(&px, rows, notch * notches);
        if s == Step::Lost {
            // something was still loading: one more look
            std::thread::sleep(pause * 10);
            px = grab()?;
            s = long.push(&px, Rows::of(&px, w), notch * notches);
        }
        match s {
            Step::By { by, foot } => {
                missed = 0;
                // (the last step of a page is a short one)
                notch = notch.max(by / notches);
                // half the page at a time, so each look overlaps the last
                notches = ((long.last.h - foot) / 2 / notch.max(1)).clamp(1, 10);
            }
            Step::Still if missed == 0 => missed = 1,
            _ => break,
        }
    }
    Some(long)
}

// ---------------------------------------------------------------- on screen

thread_local!(static LABEL: std::cell::RefCell<Option<Box<Canvas>>> = const { std::cell::RefCell::new(None) });

/// Take one of the area at (x, y) on the desktop, on a thread of its own. `k`: display scale.
pub fn start(x: i32, y: i32, w: u32, h: u32, k: f32) {
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let done = run(x, y, w, h, k);
        BUSY.store(false, Ordering::Release);
        events::emit(Event::LongShot(done));
    });
}

/// How tall the picture came out (None: it could not be scrolled, or not be kept).
fn run(x: i32, y: i32, w: u32, h: u32, k: f32) -> Option<u32> {
    let label = Label::new(x, y, w as i32, h as i32, k);
    // the frozen screen that lay over it is gone after a refresh or two
    std::thread::sleep(Duration::from_millis(200));
    let mid = POINT { x: x + w as i32 / 2, y: y + h as i32 / 2 };
    let mut was = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut was);
        let _ = SetCursorPos(mid.x, mid.y);
        // (what was pressed before counts no more)
        for key in [VK_ESCAPE, VK_LBUTTON, VK_RBUTTON] {
            GetAsyncKeyState(key.0 as i32);
        }
    }
    let away = (60.0 * k) as i32;
    let moved = || unsafe {
        let mut p = POINT::default();
        GetCursorPos(&mut p).is_ok() && ((p.x - mid.x).abs() > away || (p.y - mid.y).abs() > away)
    };
    let long = take(
        w as usize,
        || crate::controls::capture_area(x, y, w as i32, h as i32).map(|g| g.2),
        |n| crate::input::scroll(-120 * n as i32),
        |tall| {
            label.say(tall);
            moved() || [VK_ESCAPE, VK_LBUTTON, VK_RBUTTON].iter().any(|key| unsafe { GetAsyncKeyState(key.0 as i32) } != 0)
        },
        Duration::from_millis(40),
    );
    if !moved() {
        unsafe {
            let _ = SetCursorPos(was.x, was.y);
        }
    }
    let long = long.filter(|l| l.height() > h as usize)?;
    let tall = long.height() as u32;
    let copied = crate::clip::write_image(label.0, w, tall, &long.px);
    drop(label);
    (crate::controls::save_png(w, tall, &long.px).is_some() || copied).then_some(tall)
}

/// A line of text by the area while it runs (never in the picture: kept out of captures).
struct Label(HWND);

impl Label {
    fn new(x: i32, y: i32, w: i32, h: i32, k: f32) -> Label {
        let (lw, lh) = ((330.0 * k) as i32, (30.0 * k) as i32);
        let gap = (8.0 * k) as i32;
        LABEL.with(|l| *l.borrow_mut() = Some(Box::new(Canvas::new(330.0, 30.0, k))));
        unsafe {
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromPoint(POINT { x: x + w / 2, y: y + h / 2 }, MONITOR_DEFAULTTONEAREST), &mut mi);
            let m = mi.rcMonitor;
            // above it, else below, else inside at its top
            let ly = if y - gap - lh >= m.top { y - gap - lh } else if y + h + gap + lh <= m.bottom { y + h + gap } else { y + gap };
            let lx = (x + (w - lw) / 2).clamp(m.left, (m.right - lw).max(m.left));
            let inst = GetModuleHandleW(None).unwrap_or_default();
            let class = w!("mig.longshot");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
                class, None, WS_POPUP, lx, ly, lw, lh, None, None, Some(inst.into()), None,
            ).unwrap_or_default();
            let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 240, LWA_ALPHA);
            let out = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok();
            // (an old Windows can't keep it out of the picture: then only beside the area)
            if out || ly + lh <= y || ly >= y + h {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            Label(hwnd)
        }
    }

    fn say(&self, tall: usize) {
        LABEL.with(|l| {
            if let Some(c) = l.borrow_mut().as_mut() {
                // (its pixels go to the screen as BGRA: these colors are grey, so it makes no difference)
                c.pm.fill(tiny_skia::Color::from_rgba8(28, 28, 28, 255));
                let text = format!("{} · {tall} px · {}", tr("Scrolling", "Đang chụp cuộn"), tr("Esc to finish", "Esc để dừng và lưu"));
                c.text(&text, 165.0, 15.0, 12.5, 0.5, 0.5, [240, 240, 240], 1.0);
            }
        });
        unsafe {
            let _ = InvalidateRect(Some(self.0), None, false);
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
        }
    }
}

impl Drop for Label {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
        LABEL.with(|l| *l.borrow_mut() = None);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg != WM_PAINT {
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    }
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut ps);
        LABEL.with(|l| {
            if let Some(c) = l.borrow().as_ref() {
                crate::snap::paint(c.pm.width(), c.pm.height(), c.pm.data(), dc);
            }
        });
        let _ = EndPaint(hwnd, &ps);
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 320;

    /// A made-up page: lines of "text" with gaps between, a picture now and then.
    fn page(h: usize) -> Vec<u8> {
        let mut px = vec![255u8; W * h * 4];
        let noise = |a: usize, b: usize| ((a * 7919 + b * 104_729) ^ (a * b * 31 + 17)) % 251;
        for y in 0..h {
            let (line, inside) = (y / 24, y % 24);
            // (some long empty stretches too)
            if inside < 12 && line % 19 < 14 {
                for x in 10..W - 40 {
                    let v = if noise(x / 3 + line * 53, line * 97 + inside / 2) > 120 { 30 } else { 255 };
                    px[(y * W + x) * 4..(y * W + x) * 4 + 3].fill(v);
                }
            }
        }
        px
    }

    /// The page through a window `h` high, scrolled to `at`: a bar stays at the top and one at the
    /// bottom, a side bar at the left, a scroll bar at the right, and a video plays in a corner.
    fn look(page: &[u8], at: usize, h: usize, t: usize, bars: bool) -> Vec<u8> {
        let mut v = page[at * W * 4..(at + h) * W * 4].to_vec();
        for y in 0..h {
            for x in 0..W {
                let col = if bars && (y < 30 || y >= h - 20) {
                    Some([(x * 3 % 200) as u8, 90, (y * 5) as u8])
                } else if bars && x < 40 {
                    Some([(y * 3 % 250) as u8, (x * 5) as u8, 60])
                } else if x >= W - 12 {
                    Some(if y.abs_diff(at * h / (page.len() / W / 4)) < 20 { [90; 3] } else { [230; 3] })
                } else if bars && (60..100).contains(&y) && (200..260).contains(&x) {
                    Some([(x * y * (t + 1)) as u8, (t * 40) as u8, 10])
                } else {
                    None
                };
                if let Some(c) = col {
                    v[(y * W + x) * 4..(y * W + x) * 4 + 3].copy_from_slice(&c);
                }
            }
        }
        v
    }

    fn capture(tall: usize, h: usize, notch: usize, bars: bool, begin: usize) -> (Vec<u8>, Long) {
        let page = page(tall);
        let at = std::cell::Cell::new(begin);
        let t = std::cell::Cell::new(0);
        let long = take(
            W,
            || {
                t.set(t.get() + 1);
                Some(look(&page, at.get(), h, t.get(), bars))
            },
            |n| at.set((at.get() + n * notch).min(tall - h)),
            |_| false,
            Duration::from_millis(1),
        );
        (page, long.unwrap())
    }

    #[test]
    fn joins_a_page_exactly() {
        for (tall, h, notch, begin) in [(3000, 400, 100, 0), (2777, 500, 53, 0), (1500, 300, 120, 211), (700, 600, 100, 0)] {
            let (page, long) = capture(tall, h, notch, false, begin);
            assert_eq!(long.height(), tall - begin, "{tall} {h} {notch}");
            for y in 0..tall - begin {
                let (a, b) = (&long.px[y * W * 4..(y * W + W - 12) * 4], &page[(begin + y) * W * 4..((begin + y) * W + W - 12) * 4]);
                assert!(a == b, "row {y} of {tall} {h} {notch}");
            }
        }
    }

    #[test]
    fn bars_that_stay_put_are_kept_once() {
        let (tall, h) = (2400, 420);
        let (page, long) = capture(tall, h, 90, true, 0);
        assert_eq!(long.height(), tall);
        // between the bars: the page, right of the side bar (and left of where the video was)
        for y in 110..tall - 20 {
            assert!(long.px[(y * W + 40) * 4..(y * W + 190) * 4] == page[(y * W + 40) * 4..(y * W + 190) * 4], "row {y}");
        }
        let bar = look(&page, 0, h, 0, true);
        assert!(long.px[(tall - 20) * W * 4..] == bar[(h - 20) * W * 4..]);
    }

    #[test]
    fn what_does_not_scroll_stays_as_it_is() {
        assert_eq!(capture(400, 400, 100, false, 0).1.height(), 400);
        // another page altogether is not joined
        let a = Rows::of(&page(300), W);
        let other: Vec<u8> = (0..300 * W).flat_map(|i| [(i * i % 253) as u8, (i % 241) as u8, 9, 255]).collect();
        assert_eq!(step(&a, &Rows::of(&other, W), 0), Step::Lost);
    }

    // A full-screen step must stay quick.
    #[test]
    #[ignore = "timing"]
    fn cost() {
        let (w, h) = (1900, 1000);
        let make = |at: usize| (0..h * w).flat_map(|i| { let (x, y) = (i % w, i / w + at); [((x / 4 * 7919 + y * 104_729) % 251) as u8, ((y * y * 31 + y) % 241) as u8, 0, 255] }).collect::<Vec<u8>>();
        let (a, b) = (make(0), make(400));
        let t = Instant::now();
        let (ra, rb) = (Rows::of(&a, w), Rows::of(&b, w));
        let t1 = t.elapsed();
        let s = step(&ra, &rb, 0);
        println!("rows {t1:?}, step {:?}: {s:?}", t.elapsed() - t1);
        assert_eq!(s, Step::By { by: 400, foot: 0 });
    }
}
