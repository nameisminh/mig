//! The alarm's banner: a strip across the whole screen with the time and the alarm's name, running
//! right to left or standing in the middle, hard to miss while the sound rings. It slides in from
//! the right and out to the left. A click on it stops the alarm.
//! Lives on the island's thread: `sync` is called every frame and draws at most 60 times a second.

use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, CreateCompatibleDC,
    DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, MONITORINFO, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use tiny_skia::Pixmap;

use crate::draw::{Canvas, Rgb};
use crate::events::{self, Event};
use crate::i18n::tr;

/// Height of the strip (logical px), and how fast the words run (logical px a second).
const H: f32 = 96.0;
const SPEED: f32 = 190.0;
/// Seconds to slide in and out.
const IN: f32 = 0.7;
const OUT: f32 = 0.4;
// colors kept off the theme's base colors, so the light theme can't turn them around
const INK: Rgb = [250, 250, 252];
const GLASS: Rgb = [16, 16, 22];
const HOT: Rgb = [255, 96, 64];

/// The banner on screen. Its pictures are drawn once when it opens (the strip, one piece of
/// running words, the "click to stop" end); a frame only copies them into place, so it can run
/// at the screen's full refresh rate for next to no CPU.
struct Banner {
    hwnd: HWND,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    pos: POINT,
    size: SIZE,
    started: Instant,
    /// the alarm stopped: fading out since then
    closing: Option<Instant>,
    /// device pixels per logical one
    scale: f32,
    /// the strip with the running words already on it, one piece longer than the screen: a frame
    /// copies a slice of it (no blending), then lays the still end on the right over it
    tape: Pixmap,
    /// one piece's width: the tape repeats every `period` px (none: the words stand still)
    period: Option<i32>,
    end: Pixmap,
    /// when the banner last asked to stay on top (a full-screen game may push itself above)
    raised: Instant,
    /// the last frame's (piece offset, slide, opacity): nothing to do while all stay the same
    last: (i32, i32, u8),
}

thread_local! {
    static BANNER: RefCell<Option<Banner>> = const { RefCell::new(None) };
}

/// Keep the banner up while `ring` holds (time, alarm name, standing still); when it is None the
/// banner slides out and goes. Call it every frame: the words move by the clock, so every frame the screen shows
/// is drawn (no frame skipped, no step in the motion).
pub fn sync(ring: Option<(&str, &str, bool)>) {
    if let Some((time, label, still)) = ring {
        if BANNER.with(|b| b.borrow().is_none()) {
            open(time, label, still);
        }
    }
    let done = BANNER.with(|b| {
        let mut g = b.borrow_mut();
        let Some(b) = g.as_mut() else { return false };
        b.closing = match (ring.is_some(), b.closing) {
            (true, _) => None,
            (false, None) => Some(Instant::now()),
            (false, c) => c,
        };
        if b.closing.is_some_and(|t| t.elapsed().as_secs_f32() >= OUT) {
            return true;
        }
        draw(b);
        false
    });
    if done {
        close();
    }
}

/// Is the banner on screen (or still fading)? The island then draws at full frame rate.
pub fn busy() -> bool {
    BANNER.with(|b| b.borrow().is_some())
}

fn open(time: &str, label: &str, still: bool) {
    // (the hidden self-check rings one too: nothing of it on the real screen)
    if std::env::var_os("ISLAND_OFFSCREEN").is_some() {
        return;
    }
    unsafe {
        let mon = crate::monitors::pick();
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let scale = dx as f32 / 96.0;
        let r = mi.rcMonitor;
        let (mw, mh) = (r.right - r.left, r.bottom - r.top);
        let ph = (H * scale).ceil() as i32;
        // a little above the middle: in sight, not over the title bars
        let pos = POINT { x: r.left, y: r.top + (mh as f32 * 0.22) as i32 };
        let Some((strip, piece, end)) = pictures(mw as f32 / scale, scale, time, label, still) else { return };
        let (pw, ew) = (piece.width() as i32, end.width() as i32);
        // in the middle, or as near to it as the end leaves room
        let Some(tape) = tape(&strip, &piece, mw, still.then(|| ((mw - pw) / 2).min(mw - ew - pw).max(0))) else { return };
        let period = (!still).then_some(pw);

        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.alarm");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc); // fails harmlessly when already registered
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            PCWSTR::null(),
            WS_POPUP,
            pos.x,
            pos.y,
            mw,
            ph,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            return;
        };
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        ReleaseDC(None, screen);
        let Some((bmp, bits)) = crate::sys::bitmap(Some(dc), mw, ph) else {
            let _ = DeleteDC(dc);
            let _ = DestroyWindow(hwnd);
            return;
        };
        SelectObject(dc, bmp.into());
        let b = Banner {
            hwnd,
            dc,
            bmp,
            bits,
            pos,
            size: SIZE { cx: mw, cy: ph },
            started: Instant::now(),
            closing: None,
            scale,
            tape,
            period,
            end,
            raised: Instant::now(),
            last: (i32::MIN, 0, 0),
        };
        BANNER.with(|s| *s.borrow_mut() = Some(b));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

/// The window wants blue first (BGRA): draw everything with red and blue swapped, so a frame is
/// a straight copy.
fn bgr(c: Rgb) -> Rgb {
    [c[2], c[1], c[0]]
}

/// The banner's three pictures, `w` logical px wide in all: (strip, one piece of words, the end).
fn pictures(w: f32, scale: f32, time: &str, label: &str, still: bool) -> Option<(Pixmap, Pixmap, Pixmap)> {
    let (glass, hot, ink) = (bgr(GLASS), bgr(HOT), bgr(INK));
    // the strip: dark glass, a warm glow along both edges
    let mut c = Canvas::new(w, H, scale);
    c.rect(0.0, 0.0, w, H, glass, 0.96);
    c.fill_vgrad(crate::draw::rrect_path(0.0, 0.0, w, 26.0, 0.0), 0.0, hot, 0.26, 26.0, hot, 0.0);
    c.fill_vgrad(crate::draw::rrect_path(0.0, H - 26.0, w, 26.0, 0.0), H - 26.0, hot, 0.0, H, hot, 0.26);
    c.rect(0.0, 0.0, w, 2.0, hot, 0.9);
    c.rect(0.0, H - 2.0, w, 2.0, hot, 0.9);
    let strip = c.pm.clone();

    let hint = tr("Click to stop", "Bấm để tắt");
    let hw = c.text_width(hint, 17.0) + 40.0;
    let fade = 120.0;
    let ew = fade + 28.0 + hw + 28.0;

    // one piece: ⏰ 07:00 · name, and the gap to the next (standing still: cut to what fits)
    let mut name = if label.trim().is_empty() { tr("Alarm", "Báo thức").to_string() } else { label.to_string() };
    let tw = c.text_width(time, 40.0);
    if still {
        name = c.fit(&name, 32.0, w - ew - 24.0 - 44.0 - tw - 34.0);
    }
    let nw = c.text_width(&name, 32.0);
    let pw = 44.0 + tw + 34.0 + nw + if still { 4.0 } else { 140.0 };
    c.resize(pw, H, scale);
    let mid = H / 2.0;
    if !c.icon('\u{E823}', 16.0, mid, 30.0, hot, 1.0) {
        c.circle(16.0, mid, 9.0, hot, 1.0);
    }
    c.text(time, 44.0, mid, 40.0, 0.0, 0.5, ink, 1.0);
    c.text(time, 44.6, mid, 40.0, 0.0, 0.5, ink, 0.7);
    c.circle(44.0 + tw + 17.0, mid, 3.5, ink, 0.5);
    c.text(&name, 44.0 + tw + 34.0, mid, 32.0, 0.0, 0.5, ink, 0.92);
    let piece = c.pm.clone();

    // the end on the right: the words fade out, then "Click to stop"
    c.resize(ew, H, scale);
    // (its ground is the strip's own, coming up column by column until nothing shows through)
    let (cols, across) = (c.pm.width() as usize, strip.width() as usize * 4);
    for (i, px) in c.pm.data_mut().chunks_exact_mut(4).enumerate() {
        let s = &strip.data()[i / cols * across..][..4];
        let k = ((i % cols) as f32 / (fade * scale)).min(1.0) * 255.0 / s[3].max(1) as f32;
        px.iter_mut().zip(s).for_each(|(d, s)| *d = (*s as f32 * k) as u8);
    }
    let hx = fade + 28.0;
    c.rrect(hx, mid - 20.0, hw, 40.0, 20.0, hot, 0.95);
    c.text(hint, hx + hw / 2.0, mid, 17.0, 0.5, 0.5, ink, 1.0);
    let end = c.pm.clone();
    (strip.width() > 0).then_some((strip, piece, end))
}

/// The strip `mw` + one piece wide, with the pieces laid end to end on it (or one, standing `at`).
fn tape(strip: &Pixmap, piece: &Pixmap, mw: i32, at: Option<i32>) -> Option<Pixmap> {
    let (pw, h) = (piece.width(), strip.height());
    let tw = mw as u32 + pw;
    let mut tape = Pixmap::new(tw, h)?;
    // the strip is the same all the way across: stretch its first column
    let (src, sw) = (strip.data(), strip.width() as usize);
    for (y, row) in tape.data_mut().chunks_exact_mut(tw as usize * 4).enumerate() {
        let px = &src[y * sw * 4..y * sw * 4 + 4];
        for d in row.chunks_exact_mut(4) {
            d.copy_from_slice(px);
        }
    }
    let paint = tiny_skia::PixmapPaint::default();
    let mut x = at.unwrap_or(0);
    while x < tw as i32 {
        tape.draw_pixmap(x, 0, piece.as_ref(), &paint, tiny_skia::Transform::identity(), None);
        if at.is_some() {
            break;
        }
        x += pw as i32;
    }
    Some(tape)
}

/// One frame into `dst`, `w` x `h`: a slice of the tape from `shift` on, row by row (plain copies),
/// then the still end over it; all of it `dx` px to the right (negative: left), nothing beside it.
fn lay(dst: &mut [u8], (w, h): (usize, usize), tape: &Pixmap, shift: usize, end: &Pixmap, dx: i32) {
    let (src, tw) = (tape.data(), tape.width() as usize);
    let (to, skip) = (dx.max(0) as usize, (-dx).max(0) as usize);
    let n = w.saturating_sub(to + skip) * 4;
    if dx != 0 {
        dst.fill(0);
    }
    for y in 0..h {
        let (d, s) = ((y * w + to) * 4, (y * tw + shift + skip) * 4);
        dst[d..d + n].copy_from_slice(&src[s..s + n]);
    }
    if let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(dst, w as u32, h as u32) {
        pm.draw_pixmap(w as i32 - end.width() as i32 + dx, 0, end.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
}

/// How far the banner is to the side (parts of its width, right of its place) and how much of it
/// shows, `t` seconds after it opened and `out` after it was told to go.
fn slide(t: f32, out: Option<f32>) -> (f32, f32) {
    let come = 1.0 - (1.0 - (t / IN).clamp(0.0, 1.0)).powi(3);
    let go = out.map_or(0.0, |s| (s / OUT).clamp(0.0, 1.0).powi(2));
    ((1.0 - come - go).max(-1.0), come * (1.0 - go))
}

fn close() {
    BANNER.with(|s| {
        if let Some(b) = s.borrow_mut().take() {
            unsafe {
                let _ = DestroyWindow(b.hwnd);
                let _ = DeleteDC(b.dc);
                let _ = DeleteObject(HGDIOBJ(b.bmp.0));
            }
        }
    });
}

fn draw(b: &mut Banner) {
    // a full-screen game can put itself on top: ask to be above it again now and then
    if b.raised.elapsed().as_secs_f32() > 1.0 {
        b.raised = Instant::now();
        unsafe {
            let _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
    }
    let t = b.started.elapsed().as_secs_f32();
    let (side, a) = slide(t, b.closing.map(|c| c.elapsed().as_secs_f32()));
    let alpha = (a * 255.0).round() as u8;
    let dx = if crate::sys::reduce_motion() { 0 } else { (side * b.size.cx as f32) as i32 };
    // the words move by whole device pixels: crisp, and at 60 Hz and up a step is under 4 px
    let shift = b.period.map_or(0, |p| (t * SPEED * b.scale) as i32 % p);
    if (shift, dx, alpha) == b.last {
        return;
    }
    let moved = (shift, dx) != (b.last.0, b.last.1);
    b.last = (shift, dx, alpha);
    let t0 = Instant::now();
    if moved {
        let (w, h) = (b.size.cx as usize, b.size.cy as usize);
        let dst = unsafe { std::slice::from_raw_parts_mut(b.bits, w * h * 4) };
        lay(dst, (w, h), &b.tape, shift as usize, &b.end, dx);
    }
    let t1 = Instant::now();
    present(b, alpha);
    bprof(t1 - t0, t1.elapsed());
}

fn present(b: &Banner, alpha: u8) {
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8 };
    unsafe {
        let screen = GetDC(None);
        let _ = UpdateLayeredWindow(
            b.hwnd,
            Some(screen),
            Some(&b.pos),
            Some(&b.size),
            Some(b.dc),
            Some(&POINT { x: 0, y: 0 }),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        ReleaseDC(None, screen);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        // never take the focus from what the user is typing in
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP | WM_RBUTTONUP => {
            events::emit(Event::AlarmStop);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

fn bprof(d: std::time::Duration, p: std::time::Duration) {
    thread_local! { static P: std::cell::Cell<(u32, f32, f32)> = const { std::cell::Cell::new((0, 0.0, 0.0)) }; }
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("ISLAND_PROF").is_some()) { return; }
    P.with(|c| {
        let (n, a, b) = c.get();
        let v = (n + 1, a + d.as_secs_f32() * 1000.0, b + p.as_secs_f32() * 1000.0);
        if v.0 == 120 { crate::events::log(&format!("banner: draw {:.2} ms, present {:.2} ms", v.1 / 120.0, v.2 / 120.0)); c.set((0, 0.0, 0.0)); } else { c.set(v) }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_in_from_the_right_and_out_to_the_left() {
        assert_eq!((slide(0.0, None), slide(IN, None), slide(9.0, Some(OUT))), ((1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)));
        assert!(slide(0.0, Some(OUT)).0 >= -1.0);
        // a tape whose columns are numbered, 10 px of it on screen, the last 2 the still end
        let mut tape = Pixmap::new(30, 2).unwrap();
        for (i, px) in tape.data_mut().chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i % 30) as u8 + 1, 0, 0, 255]);
        }
        let mut end = Pixmap::new(2, 2).unwrap();
        end.fill(tiny_skia::Color::from_rgba8(200, 0, 0, 255));
        let row = |shift, dx| {
            let mut dst = vec![9; 10 * 2 * 4];
            lay(&mut dst, (10, 2), &tape, shift, &end, dx);
            dst.chunks_exact(4).skip(10).map(|p| p[0]).collect::<Vec<_>>()
        };
        assert_eq!(row(3, 0), [4, 5, 6, 7, 8, 9, 10, 11, 200, 200]);
        assert_eq!(row(3, 4), [0, 0, 0, 0, 4, 5, 6, 7, 8, 9]);
        assert_eq!(row(3, -4), [8, 9, 10, 11, 200, 200, 0, 0, 0, 0]);
        assert_eq!((row(20, 10), row(20, -10)), (vec![0; 10], vec![0; 10]));
    }

    #[test]
    fn standing_words_never_reach_the_end() {
        for name in ["", "Đi đánh răng", &"dậy đi ".repeat(40)] {
            let (_, piece, end) = pictures(853.0, 1.0, "07:00", name, true).unwrap();
            assert!(piece.width() + end.width() <= 853, "{name}");
        }
    }

    /// Pictures of it, to look at: BANNER_OUT=<folder>.
    #[test]
    #[ignore]
    fn pictures_to_look_at() {
        crate::i18n::set_vi(true);
        let dir = std::path::PathBuf::from(std::env::var("BANNER_OUT").unwrap());
        let (w, scale) = (1920, 1.25);
        for still in [false, true] {
            let (strip, piece, end) = pictures(w as f32 / scale, scale, "23:00", "Đi đánh răng", still).unwrap();
            let (pw, ew) = (piece.width() as i32, end.width() as i32);
            let tape = tape(&strip, &piece, w, still.then(|| ((w - pw) / 2).min(w - ew - pw).max(0))).unwrap();
            for (name, t, out) in [("a", 0.12, None), ("b", 0.3, None), ("c", 2.0, None), ("d", 2.0, Some(0.25))] {
                let mut pm = Pixmap::new(w as u32, strip.height()).unwrap();
                let (side, alpha) = slide(t, out);
                let shift = if still { 0 } else { (t * SPEED * scale) as usize % pw as usize };
                lay(pm.data_mut(), (w as usize, strip.height() as usize), &tape, shift, &end, (side * w as f32) as i32);
                for px in pm.data_mut().chunks_exact_mut(4) {
                    px.swap(0, 2);
                    px.iter_mut().for_each(|v| *v = (*v as f32 * alpha) as u8);
                }
                pm.save_png(dir.join(format!("ring-{}-{name}.png", still as u8))).unwrap();
            }
        }
    }
}
