//! The alarm's banner: a strip across the whole screen with the time and the alarm's name running
//! right to left, hard to miss while the sound rings. A click on it stops the alarm.
//! Lives on the island's thread: `sync` is called every frame and draws at most 60 times a second.

use std::cell::RefCell;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, MONITORINFO, ReleaseDC, SelectObject,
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
/// Seconds to fade in and out.
const IN: f32 = 0.35;
const OUT: f32 = 0.28;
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
    /// one piece's width: the tape repeats every `period` px
    period: i32,
    end: Pixmap,
    end_x: i32,
    /// when the banner last asked to stay on top (a full-screen game may push itself above)
    raised: Instant,
    /// the last frame's (piece offset, opacity): nothing to do while both stay the same
    last: (i32, u8),
}

thread_local! {
    static BANNER: RefCell<Option<Banner>> = const { RefCell::new(None) };
}

/// Keep the banner up while `ring` holds (time, alarm name); when it is None the banner fades out
/// and goes. Call it every frame: the words move by the clock, so every frame the screen shows
/// is drawn (no frame skipped, no step in the motion).
pub fn sync(ring: Option<(&str, &str)>) {
    if let Some((time, label)) = ring {
        if BANNER.with(|b| b.borrow().is_none()) {
            open(time, label);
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

fn open(time: &str, label: &str) {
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
        let Some((strip, piece, end)) = pictures(mw as f32 / scale, scale, time, label) else { return };
        let Some(tape) = tape(&strip, &piece, mw) else { return };
        let period = piece.width() as i32;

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
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: mw,
                biHeight: -ph, // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let Ok(bmp) = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(dc);
            let _ = DestroyWindow(hwnd);
            return;
        };
        SelectObject(dc, bmp.into());
        let end_x = mw - end.width() as i32;
        let b = Banner {
            hwnd,
            dc,
            bmp,
            bits: bits as *mut u8,
            pos,
            size: SIZE { cx: mw, cy: ph },
            started: Instant::now(),
            closing: None,
            scale,
            tape,
            period,
            end,
            end_x,
            raised: Instant::now(),
            last: (i32::MIN, 0),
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

/// The banner's three pictures, `w` logical px wide in all: (strip, one running piece, the end).
fn pictures(w: f32, scale: f32, time: &str, label: &str) -> Option<(Pixmap, Pixmap, Pixmap)> {
    let (glass, hot, ink) = (bgr(GLASS), bgr(HOT), bgr(INK));
    // the strip: dark glass, a warm glow along both edges
    let mut c = Canvas::new(w, H, scale);
    c.rect(0.0, 0.0, w, H, glass, 0.96);
    c.fill_vgrad(crate::draw::rrect_path(0.0, 0.0, w, 26.0, 0.0), 0.0, hot, 0.26, 26.0, hot, 0.0);
    c.fill_vgrad(crate::draw::rrect_path(0.0, H - 26.0, w, 26.0, 0.0), H - 26.0, hot, 0.0, H, hot, 0.26);
    c.rect(0.0, 0.0, w, 2.0, hot, 0.9);
    c.rect(0.0, H - 2.0, w, 2.0, hot, 0.9);
    let strip = c.pm.clone();

    // one piece: ⏰ 07:00 · name, and the gap to the next
    let name = if label.trim().is_empty() { tr("Alarm", "Báo thức").to_string() } else { label.to_string() };
    let (tw, nw) = (c.text_width(time, 40.0), c.text_width(&name, 32.0));
    let pw = 44.0 + tw + 34.0 + nw + 140.0;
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
    let hint = tr("Click to stop", "Bấm để tắt");
    let hw = c.text_width(hint, 17.0) + 40.0;
    let fade = 120.0;
    let ew = fade + 28.0 + hw + 28.0;
    c.resize(ew, H, scale);
    for i in 0..24 {
        let k = i as f32 / 23.0;
        c.rect(k * fade, 2.0, fade / 23.0 + 1.0, H - 4.0, glass, k * 0.96);
    }
    c.rect(fade, 2.0, ew - fade, H - 4.0, glass, 0.96);
    let hx = fade + 28.0;
    c.rrect(hx, mid - 20.0, hw, 40.0, 20.0, hot, 0.95);
    c.text(hint, hx + hw / 2.0, mid, 17.0, 0.5, 0.5, ink, 1.0);
    let end = c.pm.clone();
    (strip.width() > 0).then_some((strip, piece, end))
}

/// The strip `mw` + one piece wide, with the pieces laid end to end on it.
fn tape(strip: &Pixmap, piece: &Pixmap, mw: i32) -> Option<Pixmap> {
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
    let mut x = 0;
    while x < tw as i32 {
        tape.draw_pixmap(x, 0, piece.as_ref(), &paint, tiny_skia::Transform::identity(), None);
        x += pw as i32;
    }
    Some(tape)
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
    let t = b.started.elapsed().as_secs_f32();
    // eases in and fades out (the whole window's opacity: no redrawing for it)
    let ease = |k: f32| 1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3);
    let a = ease(t / IN) * (1.0 - b.closing.map_or(0.0, |c| ease(c.elapsed().as_secs_f32() / OUT)));
    let alpha = (a * 255.0).round() as u8;
    // the words move by whole device pixels: crisp, and at 60 Hz and up a step is under 4 px
    let shift = ((t * SPEED * b.scale) as i64 % b.period as i64) as usize;
    if (shift as i32, alpha) == b.last {
        return;
    }
    let moved = shift as i32 != b.last.0;
    b.last = (shift as i32, alpha);
    let t0 = Instant::now();
    if moved {
        // a slice of the tape, row by row (plain copies), then the still end over it
        let (w, h) = (b.size.cx as usize, b.size.cy as usize);
        let dst = unsafe { std::slice::from_raw_parts_mut(b.bits, w * h * 4) };
        let (src, tw) = (b.tape.data(), b.tape.width() as usize);
        for y in 0..h {
            let s = (y * tw + shift) * 4;
            dst[y * w * 4..(y + 1) * w * 4].copy_from_slice(&src[s..s + w * 4]);
        }
        let Some(mut pm) = tiny_skia::PixmapMut::from_bytes(dst, w as u32, h as u32) else { return };
        pm.draw_pixmap(b.end_x, 0, b.end.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
    }
    // a full-screen game can put itself on top: ask to be above it again now and then
    if b.raised.elapsed().as_secs_f32() > 1.0 {
        b.raised = Instant::now();
        unsafe {
            let _ = SetWindowPos(b.hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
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
