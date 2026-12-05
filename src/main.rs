#![windows_subsystem = "windows"]

//! Dynamic Island for Windows. Raw Win32 layered window + CPU rendering (tiny-skia),
//! so it needs no GPU driver and stays very light on RAM.

mod draw;
mod sys;

use std::cell::RefCell;
use std::sync::mpsc::Sender;
use std::time::Instant;

use draw::{BLACK, Canvas, Rgb, WHITE};
use sys::{MediaCmd, SysInfo};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, GetDC, HDC, ReleaseDC, SelectObject,
};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

// Window canvas (logical px) big enough for the largest state.
const WIN_W: f32 = 320.0;
const WIN_H: f32 = 270.0;
const TOP: f32 = 8.0;

const PILL_IDLE: (f32, f32) = (120.0, 34.0);
const PILL_MUSIC: (f32, f32) = (190.0, 34.0);
const SQUARE: (f32, f32) = (250.0, 250.0);
const SQUARE_RADIUS: f32 = 42.0;
const IDLE_MS: u32 = 60;
const GREEN: Rgb = [120, 220, 140];

const WM_MOUSELEAVE: u32 = 0x02A3;

#[derive(Clone, Copy, PartialEq)]
enum Motion {
    Still,
    Bars,
    Shape,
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
    canvas: Canvas,
    dib_dc: HDC,
    dib_bits: *mut u8,
    w: Spring,
    h: Spring,
    last: Instant,
    start: Instant,
    open: bool,
    was_down: bool,
    mouse: Option<(f32, f32)>, // logical, inside our window
    last_key: String,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

impl App {
    /// Current island rect (logical): x, y, w, h.
    fn shape(&self) -> (f32, f32, f32, f32) {
        let (w, h) = (self.w.pos.max(20.0), self.h.pos.max(20.0));
        ((WIN_W - w) / 2.0, TOP, w, h)
    }

    fn contains(&self, p: (f32, f32), pad: f32) -> bool {
        let (x, y, w, h) = self.shape();
        p.0 >= x - pad && p.0 <= x + w + pad && p.1 >= y - pad && p.1 <= y + h + pad
    }

    /// Media buttons (cmd, center) inside the open square.
    fn buttons(&self, playing: bool) -> [(MediaCmd, f32, f32, bool); 3] {
        let (x, y, w, h) = self.shape();
        let cx = x + w / 2.0;
        let cy = y + h - 24.0 - 16.0;
        [
            (MediaCmd::Prev, cx - 62.0, cy, false),
            (MediaCmd::Toggle, cx, cy, playing),
            (MediaCmd::Next, cx + 62.0, cy, false),
        ]
    }

    fn hovered_button(&self, info: &SysInfo) -> Option<usize> {
        let m = self.mouse?;
        let playing = info.media.as_ref()?.playing;
        if !self.open {
            return None;
        }
        self.buttons(playing)
            .iter()
            .position(|&(_, bx, by, _)| (m.0 - bx).powi(2) + (m.1 - by).powi(2) <= 20.0f32.powi(2))
    }

    fn click(&mut self) {
        let Some(m) = self.mouse else { return };
        let info = self.info.lock().unwrap().clone();
        if !self.open {
            if self.contains(m, 0.0) {
                self.open = true;
            }
            return;
        }
        if let (Some(i), Some(media)) = (self.hovered_button(&info), &info.media) {
            let _ = self.cmd.send(self.buttons(media.playing)[i].0);
        } else {
            // click anywhere else on the open square folds it back into the pill
            self.open = false;
        }
    }

    /// Advance + redraw. Returns true while something is moving (=> run at display refresh rate).
    fn tick(&mut self) -> Motion {
        let dt = self.last.elapsed().as_secs_f32().min(0.05);
        self.last = Instant::now();
        let info = self.info.lock().unwrap().clone();

        // Click outside the open square closes it (polled globally: those clicks never reach us).
        let down = sys::left_down();
        if down && !self.was_down && self.open {
            let mut r = RECT::default();
            unsafe { GetWindowRect(self.hwnd, &mut r).ok() };
            let s = self.canvas.scale;
            let over = sys::cursor_pos()
                .map(|(x, y)| ((x - r.left) as f32 / s, (y - r.top) as f32 / s))
                .is_some_and(|p| self.contains(p, 2.0));
            if !over {
                self.open = false;
            }
        }
        self.was_down = down;

        let target = if self.open {
            SQUARE
        } else if info.media.is_some() {
            PILL_MUSIC
        } else {
            PILL_IDLE
        };
        // Fixed small sub-steps: identical motion no matter how uneven the frame times are.
        const SUB: f32 = 1.0 / 480.0;
        let mut left = dt;
        while left > 0.0 {
            let s = left.min(SUB);
            self.w.step(target.0, s);
            self.h.step(target.1, s);
            left -= s;
        }
        let animating = !(self.w.settled(target.0) && self.h.settled(target.1));
        if !animating {
            self.w.snap(target.0);
            self.h.snap(target.1);
        }
        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        let bars_moving = playing && !self.open;

        // Only redraw when something visible changed.
        let key = format!(
            "{:.2}|{:.2}|{}|{}|{:?}|{:?}|{:?}",
            self.w.pos,
            self.h.pos,
            info.clock,
            info.date,
            info.media.as_ref().map(|m| (&m.title, &m.artist, m.playing)),
            info.battery.map(|b| (b.percent, b.charging)),
            self.hovered_button(&info),
        );
        if key != self.last_key || bars_moving {
            self.render(&info);
            self.present();
            self.last_key = key;
        }

        if animating {
            Motion::Shape
        } else if bars_moving {
            Motion::Bars
        } else {
            Motion::Still
        }
    }

    fn render(&mut self, info: &SysInfo) {
        let (x, y, w, h) = self.shape();
        // Content follows the shape: pill text fades out early, square content fades in
        // only once the square is mostly open (and fades out first when closing).
        let p = ((h - PILL_IDLE.1) / (SQUARE.1 - PILL_IDLE.1)).clamp(0.0, 1.0);
        let a = smoothstep(0.55, 0.95, p);
        let pa = 1.0 - smoothstep(0.0, 0.2, p);
        let slide = (1.0 - a) * 8.0; // square content drifts up into place
        let hover = self.hovered_button(info);
        let t = self.start.elapsed().as_secs_f32();
        let c = &mut self.canvas;
        c.clear();
        c.rrect(x, y, w, h, (h / 2.0).min(SQUARE_RADIUS), BLACK, 1.0);

        // ---- pill content ----
        if pa > 0.01 {
            let cy = y + h / 2.0;
            match &info.media {
                Some(m) => {
                    c.text(&info.clock, x + 20.0, cy, 14.0, 0.0, 0.5, WHITE, pa);
                    for k in 0..4 {
                        let amp = if m.playing { (t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5 } else { 0.0 };
                        let bh = 4.0 + 10.0 * amp;
                        let bx = x + w - 38.0 + k as f32 * 5.5;
                        c.rrect(bx, cy - bh / 2.0, 3.0, bh, 1.5, GREEN, pa);
                    }
                }
                None => c.text(&info.clock, x + w / 2.0, cy, 14.0, 0.5, 0.5, WHITE, pa),
            }
        }

        // ---- square content ----
        if a > 0.01 {
            let (ix, iy, iw) = (x + 24.0, y + 24.0 + slide, w - 48.0);
            c.text(&info.clock, ix, iy, 30.0, 0.0, 0.0, WHITE, a);
            if let Some(b) = info.battery {
                let col = if b.charging { GREEN } else { WHITE };
                c.text(&format!("{}%", b.percent), ix + iw, iy + 8.0, 14.0, 1.0, 0.0, col, a * 0.85);
            }
            c.text(&info.date, ix, iy + 42.0, 13.0, 0.0, 0.0, WHITE, a * 0.6);

            match &info.media {
                Some(m) => {
                    let title = c.fit(&m.title, 16.0, iw);
                    let artist = c.fit(&m.artist, 13.0, iw);
                    c.text(&title, ix, iy + 84.0, 16.0, 0.0, 0.0, WHITE, a);
                    c.text(&artist, ix, iy + 106.0, 13.0, 0.0, 0.0, WHITE, a * 0.6);
                    let btns = self.buttons(m.playing);
                    let c = &mut self.canvas;
                    for (i, &(cmd, bx, by, playing)) in btns.iter().enumerate() {
                        if hover == Some(i) {
                            c.circle(bx, by, 20.0, WHITE, a * 0.15);
                        }
                        icon(c, cmd, playing, bx, by, a);
                    }
                }
                None => {
                    c.text("Không có nhạc đang phát", x + w / 2.0, y + h - 34.0, 13.0, 0.5, 0.5, WHITE, a * 0.45);
                }
            }
        }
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
            SourceConstantAlpha: 255,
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

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn icon(c: &mut Canvas, cmd: MediaCmd, playing: bool, x: f32, y: f32, a: f32) {
    match cmd {
        MediaCmd::Toggle if playing => {
            c.rrect(x - 7.0, y - 9.0, 5.0, 18.0, 1.5, WHITE, a);
            c.rrect(x + 2.0, y - 9.0, 5.0, 18.0, 1.5, WHITE, a);
        }
        MediaCmd::Toggle => c.poly(&[(x - 6.0, y - 10.0), (x - 6.0, y + 10.0), (x + 10.0, y)], WHITE, a),
        MediaCmd::Next => {
            c.poly(&[(x - 8.0, y - 8.0), (x - 8.0, y + 8.0), (x + 4.0, y)], WHITE, a);
            c.rrect(x + 4.0, y - 8.0, 3.0, 16.0, 1.0, WHITE, a);
        }
        MediaCmd::Prev => {
            c.poly(&[(x + 8.0, y - 8.0), (x + 8.0, y + 8.0), (x - 4.0, y)], WHITE, a);
            c.rrect(x - 7.0, y - 8.0, 3.0, 16.0, 1.0, WHITE, a);
        }
    }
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
            a.mouse = Some((x, y));
        }),
        WM_MOUSELEAVE => with_app(|a| a.mouse = None),
        WM_LBUTTONUP => with_app(|a| a.click()),
        WM_SETCURSOR => {
            unsafe { SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
            return LRESULT(1);
        }
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn main() -> windows::core::Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let scale = GetDpiForSystem() as f32 / 96.0;
        let hinst = GetModuleHandleW(None)?;
        let class = w!("RustDynamicIsland");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: hinst.into(),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let canvas = Canvas::new(WIN_W, WIN_H, scale);
        let (pw, ph) = (canvas.pm.width() as i32, canvas.pm.height() as i32);
        let sx = (GetSystemMetrics(SM_CXSCREEN) - pw) / 2;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            w!("Dynamic Island"),
            WS_POPUP,
            sx,
            0,
            pw,
            ph,
            None,
            None,
            Some(hinst.into()),
            None,
        )?;

        // Persistent 32-bit top-down DIB the canvas is copied into each frame.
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
        let dib_dc = CreateCompatibleDC(None);
        let mut bits = std::ptr::null_mut();
        let dib = CreateDIBSection(Some(dib_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        SelectObject(dib_dc, dib.into());

        let (info, cmd) = sys::spawn();
        let app = App {
            hwnd,
            info,
            cmd,
            canvas,
            dib_dc,
            dib_bits: bits as *mut u8,
            w: Spring::new(PILL_IDLE.0),
            h: Spring::new(PILL_IDLE.1),
            last: Instant::now(),
            start: Instant::now(),
            open: false,
            was_down: false,
            mouse: None,
            last_key: String::new(),
        };
        APP.with(|c| *c.borrow_mut() = Some(app));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);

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
                        std::thread::sleep(std::time::Duration::from_millis(8));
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
