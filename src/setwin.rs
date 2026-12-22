//! The settings panel: a borderless see-through window anchored on the island, that grows out of
//! the island's own shape when it opens and folds back into it when it closes. The island's own
//! canvas draws into it. Only what makes the window lives here; what it shows is
//! panel::settings_window, and its clicks go through the island's own handlers (settings_app.rs).

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use windows::Win32::Foundation::{COLORREF, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDC, GetMonitorInfoW, HBITMAP, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ReleaseDC, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForMonitor;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::draw::Canvas;
use crate::panel::{Hit, Hits};

/// The panel draws larger than the island (easier to read and click): its rows were made for
/// the island's small panel. The user picks how much, in % of the screen's own scale (140 at
/// first).
pub const SIZE_MIN: u8 = 60;
pub const SIZE_MAX: u8 = 160;
static SIZE: AtomicU8 = AtomicU8::new(0);

/// The panel's size, % (SIZE_MIN ..= SIZE_MAX).
pub fn size() -> u8 {
    let s = SIZE.load(Ordering::Relaxed);
    if s != 0 {
        return s;
    }
    let s = match crate::reg::get_string("SettingsSize").and_then(|v| v.parse::<u8>().ok()) {
        // small / medium / large, as 0.24.4 kept it
        Some(i @ 0..=2) => [100, 120, 140][i as usize],
        Some(p) => p.clamp(SIZE_MIN, SIZE_MAX),
        None => 140,
    };
    SIZE.store(s, Ordering::Relaxed);
    s
}

/// The panel's background: solid, or frosted glass (what is behind blurred, like TranslucentTB's
/// acrylic). (A clear one, 2, was dropped: saved, it reads as solid.)
pub const BG_SOLID: u8 = 0;
pub const BG_GLASS: u8 = 1;
static BG: AtomicU8 = AtomicU8::new(u8::MAX);

pub fn bg() -> u8 {
    let b = BG.load(Ordering::Relaxed);
    if b != u8::MAX {
        return b;
    }
    let b = crate::reg::get_string("SettingsBg").and_then(|v| v.parse::<u8>().ok()).filter(|&b| b <= BG_GLASS).unwrap_or(BG_GLASS);
    BG.store(b, Ordering::Relaxed);
    b
}

pub fn set_bg(b: u8) {
    let b = if b <= BG_GLASS { b } else { BG_SOLID };
    BG.store(b, Ordering::Relaxed);
    crate::reg::set_string("SettingsBg", &b.to_string());
}

/// How strong the glass's tint is, % (the panel's own color over the blur): low, the desktop
/// shows through bright and colorful; high, the panel's color covers it.
pub const GLASS_MIN: u8 = 20;
pub const GLASS_MAX: u8 = 90;
static GLASS: AtomicU8 = AtomicU8::new(u8::MAX);

pub fn glass() -> u8 {
    let g = GLASS.load(Ordering::Relaxed);
    if g != u8::MAX {
        return g;
    }
    let g = crate::reg::get_string("SettingsGlass").and_then(|v| v.parse::<u8>().ok()).unwrap_or(55).clamp(GLASS_MIN, GLASS_MAX);
    GLASS.store(g, Ordering::Relaxed);
    g
}

pub fn set_glass(g: u8) {
    let g = g.clamp(GLASS_MIN, GLASS_MAX);
    GLASS.store(g, Ordering::Relaxed);
    crate::reg::set_string("SettingsGlass", &g.to_string());
}

/// How dimmed the open panel is now (0 .. 1), for its drawing.
static DIM_NOW: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn set_dim_now(d: f32) {
    DIM_NOW.store(d.to_bits(), Ordering::Relaxed);
}

/// How opaque the panel's own fill is over what is behind it. Dimmed (the cursor off it), only
/// the fill thins out: the words and controls stay as they are.
pub fn bg_alpha() -> f32 {
    match bg() {
        // on glass the blur stays when dimmed: the tint thins less, so the words keep a ground
        BG_GLASS => glass() as f32 / 100.0 * (1.0 - (1.0 - GLASS_DIM) * f32::from_bits(DIM_NOW.load(Ordering::Relaxed))),
        _ => dim_k(),
    }
}

/// What the dim leaves of the glass's tint (its blur stays).
const GLASS_DIM: f32 = 0.45;

/// What the dim leaves of the panel's background (1 not dimmed .. DIM_ALPHA).
pub fn dim_k() -> f32 {
    1.0 - (1.0 - DIM_ALPHA) * f32::from_bits(DIM_NOW.load(Ordering::Relaxed))
}

// Undocumented but long-standing (TranslucentTB, the taskbar itself): SetWindowCompositionAttribute.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq)]
struct AccentPolicy {
    state: u32,
    flags: u32,
    color: u32,
    anim: u32,
}

#[repr(C)]
struct CompAttr {
    attr: u32,
    data: *mut std::ffi::c_void,
    size: usize,
}

// Match the tint on Explorer's existing taskbars. Never hide, clip or replace them.
#[derive(Default)]
pub struct ShellGlass {
    saved: Vec<(HWND,u32,AccentPolicy,AccentPolicy)>,
    checked:Option<std::time::Instant>,
    level:Option<u8>,
}
fn policy(hwnd: HWND, mut value: Option<AccentPolicy>)->Option<AccentPolicy>{
    type F=unsafe extern "system" fn(HWND,*mut CompAttr)->i32;
    unsafe {
        let user=GetModuleHandleW(w!("user32.dll")).ok()?;
        let name=if value.is_some(){windows::core::s!("SetWindowCompositionAttribute")}else{windows::core::s!("GetWindowCompositionAttribute")};
        let f:F=std::mem::transmute(windows::Win32::System::LibraryLoader::GetProcAddress(user,name)?);
        let accent=value.get_or_insert_with(Default::default);
        let mut data=CompAttr{attr:19,data:accent as *mut _ as *mut _,size:size_of::<AccentPolicy>()};
        (f(hwnd,&mut data)!=0).then_some(*accent)
    }
}
fn shell_id(hwnd:HWND)->u32 {
    let mut pid=0;
    unsafe{GetWindowThreadProcessId(hwnd,Some(&mut pid));}
    pid
}
impl ShellGlass{
    fn restore(&mut self){
        for (h,pid,original,ours) in self.saved.drain(..){
            if shell_id(h)==pid && policy(h,None)==Some(ours){policy(h,Some(original));}
        }
    }
    pub fn sync(&mut self){
        let level=(bg()==BG_GLASS && crate::glass_on() && crate::reg::get_bool("ShellGlass",false)).then(glass);
        if self.level!=level {self.restore();self.checked=None;self.level=level;}
        let Some(level)=level else{return};
        if self.checked.is_some_and(|t|t.elapsed().as_secs()<2){return;}
        self.checked=Some(std::time::Instant::now());
        self.saved.retain(|(h,pid,_,_)|shell_id(*h)==*pid);
        let light=crate::reg::get_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","SystemUsesLightTheme")==Some(1);
        let tint=if light{0x00f7f4f1}else{0x00140c0e};
        let desired=AccentPolicy{state:4,flags:0,color:((level as u32*255/100)<<24)|tint,anim:0};
        for class in [w!("Shell_TrayWnd"),w!("Shell_SecondaryTrayWnd")]{
            let mut after=None;
            while let Ok(h)=unsafe{FindWindowExW(None,after,class,None)}{
                after=Some(h);
                let pid=shell_id(h);
                if pid==0 || self.saved.iter().any(|e|e.0==h){continue;}
                let Some(original)=policy(h,None) else{continue};
                if original==desired || original.state>5{continue;}
                if policy(h,Some(desired)).is_some(){
                    if policy(h,None)==Some(desired){self.saved.push((h,pid,original,desired));}
                    else if shell_id(h)==pid {policy(h,Some(original));}
                }
            }
        }
    }
}
impl Drop for ShellGlass{fn drop(&mut self){self.restore();}}

/// Choose the panel's size, % (kept); an open panel takes it at its next frame.
pub fn set_size(s: u8) {
    let s = s.clamp(SIZE_MIN, SIZE_MAX);
    SIZE.store(s, Ordering::Relaxed);
    crate::reg::set_string("SettingsSize", &s.to_string());
}
/// The open panel's corner radius (logical px).
pub const RADIUS: f32 = 26.0;

// Use the allocated bitmap dimensions, including the last pixel at fractional DPI.
fn panel_mask(w: u32, h: u32, scale: f32) -> tiny_skia::Mask {
    let mut mask = tiny_skia::Mask::new(w, h).expect("settings mask");
    if let Some(path) = crate::draw::rrect_path(0., 0., w as f32, h as f32, RADIUS * scale) {
        mask.fill_path(&path, tiny_skia::FillRule::Winding, true, tiny_skia::Transform::identity());
    }
    mask
}


/// The blurred screen behind the window, at the window's size.
pub struct Glass {
    pub pm: tiny_skia::Pixmap,
    /// another number for each picture made
    pub id: u32,
    /// how far from the window's place it was taken (px)
    off: (i32, i32),
}

pub struct Win {
    pub hwnd: HWND,
    pub canvas: Canvas,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    /// where the window sits on screen (px)
    pos: (i32, i32),
    /// the island it grows out of (screen px)
    pub anchor: RECT,
    /// 0 folded into the island .. 1 open; `closing` heads back to 0 (then the window goes)
    pub open_k: f32,
    /// how fast `open_k` moves, and where it was last sent (a spring, like the island's shape)
    pub open_v: f32,
    pub open_to: f32,
    pub closing: bool,
    /// the rounded corners' coverage of the open panel, worked out once (size, scale)
    corners: Option<((u32, u32), tiny_skia::Mask)>,
    pub hits: Hits,
    pub mouse: Option<(f32, f32)>,
    /// hover highlights fading in and out, like the island's
    pub fx: Vec<(Hit, f32)>,
    /// where the page is scrolled to; `shown` glides there after a wheel notch
    pub scroll: f32,
    pub shown: f32,
    pub glide: bool,
    /// the highlights or the page moved last frame
    pub moving: bool,
    /// how tall the page is (logical px)
    pub height: f32,
    pub dirty: bool,
    /// a WM_MOUSELEAVE is asked for
    pub tracking: bool,
    /// when it was last drawn (live values redraw once a second)
    pub drawn_at: std::time::Instant,
    /// the last frame (for the highlights' fading)
    pub ticked: std::time::Instant,
    /// the cursor has been over the panel since it opened (before that it never dims)
    pub entered: bool,
    /// the glass behind it is on (only while it is open and clear)
    pub blurred: bool,
    /// the screen behind it, blurred: the picture, where the window was
    glass: Option<(tiny_skia::Pixmap, (i32, i32))>,
    /// that picture grown to the window's size: made once, not every frame
    pub glass_big: Option<Glass>,
    /// the picture is to be taken again
    glass_old: bool,
    /// it was the front window at the last look
    front: bool,
    /// where the window was seen last, and since when (still dragged, or let go)
    seen_at: ((i32, i32), std::time::Instant),
    /// the size it was placed at (%): another chosen, it is placed again
    pub sized: u8,
    /// 0 clear .. 1 dimmed: the cursor went off the panel, so the apps behind it are in use
    pub dim: f32,
    /// a switch of language or light / dark playing: the frame before it, when it began, how
    pub trans: Option<(tiny_skia::Pixmap, std::time::Instant, Trans)>,
}

/// How the window changes over to a new language or light / dark (like the author's site):
/// a line sweeping across (to the right into English, back to the left into Vietnamese), or
/// the new look spreading as a circle from the switch at (x, y) (logical px).
#[derive(Clone, Copy)]
pub enum Trans {
    Sweep { back: bool },
    Circle { x: f32, y: f32 },
}

impl Trans {
    pub fn secs(self) -> f32 {
        match self {
            Trans::Sweep { .. } => 0.75,
            Trans::Circle { .. } => 0.62,
        }
    }
}

/// Lay the old frame over the new one where the change has not reached yet (`p` 0..1, eased),
/// and draw the sweeping line.
pub fn draw_trans(c: &mut Canvas, old: &tiny_skia::Pixmap, t: Trans, p: f32, accent: crate::draw::Rgb) {
    let (w, h) = (c.pm.width() as usize, c.pm.height() as usize);
    if old.width() as usize != w || old.height() as usize != h {
        return;
    }
    let s = c.scale;
    let (src, dst) = (old.data(), c.pm.data_mut());
    // per row: the new frame shows over [a, b); the old one stays outside it
    let span = |y: usize| -> (usize, usize) {
        match t {
            Trans::Sweep { back: false } => (0, (p * w as f32) as usize),
            Trans::Sweep { back: true } => (((1.0 - p) * w as f32) as usize, w),
            Trans::Circle { x, y: cy } => {
                let (cx, cy) = (x * s, cy * s);
                let far = (cx.max(w as f32 - cx)).hypot(cy.max(h as f32 - cy));
                let r = p * far;
                let dy = y as f32 + 0.5 - cy;
                if dy.abs() >= r {
                    return (0, 0);
                }
                let half = (r * r - dy * dy).sqrt();
                ((cx - half).max(0.0) as usize, ((cx + half).max(0.0) as usize).min(w))
            }
        }
    };
    for y in 0..h {
        let (a, b) = span(y);
        let (a, b) = (a.min(w), b.min(w).max(a.min(w)));
        let row = y * w * 4;
        dst[row..row + a * 4].copy_from_slice(&src[row..row + a * 4]);
        dst[row + b * 4..row + w * 4].copy_from_slice(&src[row + b * 4..row + w * 4]);
    }
    // the line, with a faint glow trailing behind it
    if let Trans::Sweep { back } = t {
        let (lw, lh) = (w as f32 / s, h as f32 / s);
        let x = if back { (1.0 - p) * lw } else { p * lw };
        let dir = if back { 1.0 } else { -1.0 };
        for i in 0..12 {
            let k = 1.0 - i as f32 / 12.0;
            c.rect(x + dir * (i as f32 * 5.0) - if back { 0.0 } else { 5.0 }, 0.0, 5.0, lh, accent, 0.16 * k * k);
        }
        c.rect(x - 1.0, 0.0, 2.0, lh, accent, 1.0);
    }
}

/// The ease of the site's switches: slow off, quick through the middle, soft landing.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// How see-through the panel's background gets while the cursor is off it (its opacity then).
pub const DIM_ALPHA: f32 = 0.25;

/// Open the panel over the island at `anchor` (screen px), folded into it: `show` it, then let
/// `open_k` run up to 1.
pub fn create(proc_: WNDPROC, title: &str, anchor: RECT) -> Option<Win> {
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let class = w!("migSettings");
        if !REGISTERED.swap(true, Ordering::Relaxed) {
            let wc = WNDCLASSW {
                lpfnWndProc: proc_,
                hInstance: hinst.into(),
                lpszClassName: class,
                hIcon: LoadIconW(Some(hinst.into()), PCWSTR(1 as _)).unwrap_or_default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
        // a window of its own: on the taskbar (it can be minimized there and brought back), not
        // above every other window
        let ex = WS_EX_LAYERED | WS_EX_APPWINDOW;
        let style = WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU;
        let hwnd = CreateWindowExW(ex, class, &HSTRING::from(title), style, 0, 0, 1, 1, None, None, Some(hinst.into()), None).ok()?;
        let canvas = Canvas::new(crate::panel::SW_W, crate::panel::SW_H, 1.0);
        let dc = CreateCompatibleDC(None);
        let (bmp, bits) = dib(dc, &canvas)?;
        SelectObject(dc, bmp.into());
        let mut win = Win {
            hwnd,
            canvas,
            dc,
            bmp,
            bits,
            pos: (0, 0),
            anchor,
            open_k: 0.0,
            open_v: 0.0,
            open_to: 0.0,
            closing: false,
            corners: None,
            hits: Hits(Vec::new()),
            mouse: None,
            fx: Vec::new(),
            scroll: 0.0,
            shown: 0.0,
            glide: false,
            moving: false,
            height: 0.0,
            dirty: true,
            tracking: false,
            drawn_at: std::time::Instant::now(),
            entered: false,
            blurred: false,
            glass: None,
            glass_big: None,
            glass_old: false,
            front: false,
            seen_at: ((0, 0), std::time::Instant::now()),
            sized: 0,
            dim: 0.0,
            ticked: std::time::Instant::now(),
            trans: None,
        };
        win.place();
        Some(win)
    }
}

unsafe fn dib(dc: HDC, canvas: &Canvas) -> Option<(HBITMAP, *mut u8)> {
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

impl Win {
    /// Size the panel for its screen and put it where it was dragged to last, or in the middle of
    /// the screen the island is on.
    pub fn place(&mut self) {
        unsafe {
            // where it was dragged to: that screen (if it is still there)
            let kept = crate::reg::get_string("SettingsPos").and_then(|v| {
                let (x, y) = v.split_once(',')?;
                Some((x.trim().parse::<i32>().ok()?, y.trim().parse::<i32>().ok()?))
            });
            let at = kept.map_or(self.anchor, |(x, y)| RECT { left: x, top: y, right: x.saturating_add(200), bottom: y.saturating_add(100) });
            let mon = MonitorFromRect(&at, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (wa, mr) = (mi.rcWork, mi.rcMonitor);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, windows::Win32::UI::HiDpi::MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let dpi = dx.max(96) as f32 / 96.0;
            // whole on the free area (on a small or highly scaled screen it is drawn smaller)
            let margin = 10.0 * dpi;
            let _ = mr;
            let fit_h = ((wa.bottom - wa.top) as f32 - 2.0 * margin) / crate::panel::SW_H;
            let fit_w = ((wa.right - wa.left) as f32 - 2.0 * margin) / crate::panel::SW_W;
            let scale = (dpi * size() as f32 / 100.0).min(fit_h).min(fit_w).max(0.5);
            self.sized = size();
            if (scale - self.canvas.scale).abs() > 0.001 {
                self.set_blur(false);
                let dc=self.dc;
                let Some((bmp,bits))=self.canvas.resize_with(crate::panel::SW_W,crate::panel::SW_H,scale,|c|dib(dc,c)) else{return};
                // An HBITMAP must be deselected before DeleteObject can release it.
                SelectObject(dc,bmp.into());
                let _=DeleteObject(self.bmp.into());
                (self.bmp,self.bits)=(bmp,bits);
                self.corners = None;
            }
            let (w, h) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
            self.pos = fit_position(wa, w, h, kept);
            let _ = SetWindowPos(self.hwnd, None, self.pos.0, self.pos.1, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
        }
        self.dirty = true;
    }

    /// The window was dragged to `(x, y)` (screen px): it stays there, and opens there next time.
    pub fn moved_to(&mut self, x: i32, y: i32) {
        if (x, y) != self.pos {
            self.pos = (x, y);
            crate::reg::set_string("SettingsPos", &format!("{x},{y}"));
        }
    }

    /// The island it grows out of, in the panel's logical px.
    fn origin(&self) -> (f32, f32, f32, f32) {
        let s = self.canvas.scale;
        let a = self.anchor;
        ((a.left - self.pos.0) as f32 / s, (a.top - self.pos.1) as f32 / s, (a.right - a.left) as f32 / s, (a.bottom - a.top) as f32 / s)
    }

    /// The panel's outline at `k` (0 the island, 1 open), logical px: (x, y, w, h, radius).
    pub fn outline(&self, k: f32) -> (f32, f32, f32, f32, f32) {
        let (ox, oy, ow, oh) = self.origin();
        let (fw, fh) = (crate::panel::SW_W, crate::panel::SW_H);
        let l = |a: f32, b: f32| a + (b - a) * k;
        (l(ox, 0.0), l(oy, 0.0), l(ow, fw), l(oh, fh), l((oh / 2.0).min(RADIUS), RADIUS))
    }

    fn ensure_corners(&mut self) {
        let size = (self.canvas.pm.width(), self.canvas.pm.height());
        if self.corners.as_ref().is_none_or(|c| c.0 != size) {
            self.corners = Some((size, panel_mask(size.0, size.1, self.canvas.scale)));
        }
    }

    /// Cut the drawn canvas to the panel's outline at `k`; while it grows the content comes up
    /// out of the island's black.
    pub fn shape(&mut self, k: f32) {
        // the spring is the ease already (its small swing past open is held at the full panel)
        let e = k.clamp(0.0, 1.0);
        let (x, y, w, h, r) = self.outline(e);
        let s = self.canvas.scale;
        let (pw, ph) = (self.canvas.pm.width(), self.canvas.pm.height());
        if e >= 0.999 {
            // open: only the four corners need cutting, with coverage worked out once
            self.ensure_corners();
            let m = &self.corners.as_ref().unwrap().1;
            let band = ((RADIUS * s).ceil() as usize + 1).min(ph as usize / 2);
            let (cov, data) = (m.data(), self.canvas.pm.data_mut());
            let (pw, ph) = (pw as usize, ph as usize);
            for row in (0..band).chain(ph - band..ph) {
                for col in (0..band).chain(pw - band..pw) {
                    let c = cov[row * pw + col] as u32;
                    if c != 255 {
                        let i = (row * pw + col) * 4;
                        for v in &mut data[i..i + 4] {
                            *v = (*v as u32 * c / 255) as u8;
                        }
                    }
                }
            }
            return;
        }
        let Some(path) = crate::draw::rrect_path(x, y, w.max(1.0), h.max(1.0), r) else { return };
        // the content fades in over the second half
        let dark = 1.0 - ((e - 0.35) / 0.65).clamp(0.0, 1.0);
        if dark > 0.0 {
            self.canvas.fill(Some(path.clone()), crate::draw::BLACK, dark);
        }
        let mut m = tiny_skia::Mask::new(pw, ph).expect("mask");
        m.fill_path(&path, tiny_skia::FillRule::Winding, true, tiny_skia::Transform::from_scale(s, s));
        self.canvas.pm.apply_mask(&m);
    }

    /// Put the drawn canvas on screen (see-through outside the panel's outline).
    pub fn present(&self) {
        let pm = &self.canvas.pm;
        let src = pm.data();
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, src.len()) };
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            // RGBA to BGRA, as whole words (the compiler does several at once)
            let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
            d.copy_from_slice(&((v & 0xff00_ff00) | (v & 0xff) << 16 | (v >> 16) & 0xff).to_le_bytes());
        }
        // folding away it also fades, so it melts into the island under it instead of vanishing
        let fade = if self.closing { (1.0 - (1.0 - self.open_k).powi(2)).clamp(0.0, 1.0) } else { 1.0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (255.0 * fade).round() as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let screen = GetDC(None);
            let _ = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&POINT { x: self.pos.0, y: self.pos.1 }),
                Some(&SIZE { cx: pm.width() as i32, cy: pm.height() as i32 }),
                Some(self.dc),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
            ReleaseDC(None, screen);
        }
    }
}

impl Win {
    /// The glass behind the panel on or off. mig blurs the screen behind itself (like the
    /// island): Windows' acrylic covers the whole window rectangle, square corners included, and
    /// no window region or attribute cuts it to a 26 px rounded outline.
    pub fn set_blur(&mut self, on: bool) {
        if self.blurred == on {
            return;
        }
        self.blurred = on;
        self.glass = None;
        self.glass_big = None;
        if on {
            let pos = self.pos;
            self.glass = frost_behind(self.hwnd.0 as isize, self.screen_rect(), self.shrink()).map(|pm| (pm, pos));
            self.front = true;
            self.glass_old = false;
        }
    }

    fn screen_rect(&self) -> RECT {
        let (w, h) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
        RECT { left: self.pos.0, top: self.pos.1, right: self.pos.0 + w, bottom: self.pos.1 + h }
    }

    fn shrink(&self) -> i32 {
        (6.0 * self.canvas.scale).round().max(4.0) as i32
    }

    /// Take the picture behind again once the window was moved (and let go) or came back to the
    /// front (on a thread: a large window takes a frame's worth). True when a new one came.
    pub fn refresh_glass(&mut self) -> bool {
        use std::sync::Mutex;
        static FRESH: Mutex<Option<(tiny_skia::Pixmap, (i32, i32))>> = Mutex::new(None);
        static BUSY: AtomicBool = AtomicBool::new(false);
        let came = FRESH.lock().unwrap().take();
        if !self.blurred {
            return false;
        }
        let new = came.is_some();
        if let Some((pm, at)) = came {
            self.glass = Some((pm, at));
            self.glass_big = None;
        }
        // only when it can have changed: each picture hides the window from captures for a moment, so
        // one a second would make it flicker in a recording or a shared screen
        let front = unsafe { GetForegroundWindow() } == self.hwnd;
        let back = front && !std::mem::replace(&mut self.front, front);
        self.front = front;
        self.glass_old |= back;
        if self.seen_at.0 != self.pos {
            self.seen_at = (self.pos, std::time::Instant::now());
        }
        let moved = self.glass.as_ref().is_some_and(|g| g.1 != self.pos) && self.seen_at.1.elapsed().as_millis() >= 200;
        if (self.glass_old || moved) && !BUSY.swap(true, Ordering::AcqRel) {
            self.glass_old = false;
            let (hwnd, r, shrink, pos) = (self.hwnd.0 as isize, self.screen_rect(), self.shrink(), self.pos);
            std::thread::spawn(move || {
                *FRESH.lock().unwrap() = frost_behind(hwnd, r, shrink).map(|pm| (pm, pos));
                BUSY.store(false, Ordering::Release);
                crate::events::emit(crate::events::Event::Redraw);
            });
        }
        new
    }

    /// Make the glass picture ready to be drawn on, if it is on.
    pub fn grow_glass(&mut self) {
        let Some((pm, at)) = self.glass.as_ref().filter(|_| self.blurred) else { return };
        let (w, h) = (self.canvas.pm.width(), self.canvas.pm.height());
        // taken where the window was: it stays on the screen under it while the window moves
        let off = (at.0 - self.pos.0, at.1 - self.pos.1);
        if self.glass_big.as_ref().is_none_or(|g| g.off != off || (g.pm.width(), g.pm.height()) != (w, h)) {
            let k = self.shrink() as f32;
            let paint = tiny_skia::Paint {
                shader: tiny_skia::Pattern::new(pm.as_ref(), tiny_skia::SpreadMode::Pad, tiny_skia::FilterQuality::Bilinear, 1.0, tiny_skia::Transform::from_row(k, 0.0, 0.0, k, off.0 as f32, off.1 as f32)),
                blend_mode: tiny_skia::BlendMode::Source,
                ..Default::default()
            };
            let (Some(mut big), Some(r)) = (tiny_skia::Pixmap::new(w, h), tiny_skia::Rect::from_xywh(0.0, 0.0, w as f32, h as f32)) else { return };
            big.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
            static ID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            self.glass_big = Some(Glass { pm: big, id: ID.fetch_add(1, Ordering::Relaxed) + 1, off });
        }
    }
}

/// Lay the opaque `under` below `over` (premultiplied, 4 bytes a pixel).
pub fn lay_under(over: &mut [u8], under: &[u8]) {
    for (o, u) in over.chunks_exact_mut(4).zip(under.chunks_exact(4)) {
        let left = 255 - o[3] as u32;
        for i in 0..4 {
            // (x * 257 + 257) >> 16: x / 255 without dividing
            o[i] = (o[i] as u32 + (((u[i] as u32 * left + 127) * 257 + 257) >> 16)).min(255) as u8;
        }
    }
}

/// The screen inside `r`, blurred, with the window left out of it just while it is taken
/// (screenshots and screen sharing still show the window).
fn frost_behind(hwnd: isize, r: RECT, shrink: i32) -> Option<tiny_skia::Pixmap> {
    let hwnd = HWND(hwnd as _);
    unsafe {
        let mut was = WDA_NONE.0;
        let _ = GetWindowDisplayAffinity(hwnd, &mut was);
        let out = was == WDA_EXCLUDEFROMCAPTURE.0 || SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE).is_ok();
        // never blur the window into its own glass
        let pm = if out { crate::frosted(r, shrink) } else { None };
        // (private mode may have been switched on meanwhile: then it stays hidden)
        if was != WDA_EXCLUDEFROMCAPTURE.0 && !crate::extras::private() {
            let _ = SetWindowDisplayAffinity(hwnd, WINDOW_DISPLAY_AFFINITY(was));
        }
        pm
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

fn fit_position(wa: RECT, w:i32, h:i32, kept:Option<(i32,i32)>)->(i32,i32) {
    let (x,y)=kept.unwrap_or((wa.left+(wa.right-wa.left-w)/2,wa.top+(wa.bottom-wa.top-h)/2));
    (x.clamp(wa.left,(wa.right-w).max(wa.left)),y.clamp(wa.top,(wa.bottom-h).max(wa.top)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_follow_work_area_after_monitor_change(){
        let left=RECT{left:-1920,top:-180,right:0,bottom:860};
        let main=RECT{left:0,top:0,right:2560,bottom:1400};
        for scale in [1.,1.25,1.5,2.] {
            let (w,h)=((720.*scale) as i32,(480.*scale) as i32);
            let pos=fit_position(left,w,h,Some((600,1200)));
            assert_eq!(pos,(-w,860-h));
            assert_eq!(fit_position(main,w,h,Some(pos)),(0,pos.1.max(0)));
        }
    }

    #[test]
    fn language_sweep_shows_the_new_frame_behind_the_line_only() {
        // old frame red, new frame blue; halfway into English the left half is new, the right old
        let mut old = tiny_skia::Pixmap::new(100, 10).unwrap();
        old.fill(tiny_skia::Color::from_rgba8(255, 0, 0, 255));
        let mut c = Canvas::new(100.0, 10.0, 1.0);
        c.pm.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
        draw_trans(&mut c, &old, Trans::Sweep { back: false }, 0.5, [0, 255, 0]);
        let px = |c: &Canvas, x: u32| c.pm.pixel(x, 5).unwrap();
        // (the line's faint glow trails over the new side)
        assert!(px(&c, 10).red() == 0 && px(&c, 10).blue() > 200);
        assert_eq!((px(&c, 90).red(), px(&c, 90).blue()), (255, 0));
        // back into Vietnamese: the new frame comes in from the right
        let mut c = Canvas::new(100.0, 10.0, 1.0);
        c.pm.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
        draw_trans(&mut c, &old, Trans::Sweep { back: true }, 0.2, [0, 255, 0]);
        assert_eq!(px(&c, 10).red(), 255);
        assert!(px(&c, 95).red() == 0 && px(&c, 95).blue() > 200);
        assert_eq!((ease(0.0), ease(1.0)), (0.0, 1.0));
    }

    #[test]
    fn glass_shows_only_through_what_is_see_through() {
        // solid, clear, half clear (premultiplied)
        let mut over = [10, 20, 30, 255, 0, 0, 0, 0, 50, 0, 0, 128];
        lay_under(&mut over, &[200, 100, 0, 255, 200, 100, 0, 255, 200, 100, 0, 255]);
        assert_eq!(over, [10, 20, 30, 255, 200, 100, 0, 255, 150, 50, 0, 255]);
    }

    // Shows two windows on the screen for a moment: a checkerboard, then the glass panel on it.
    #[test]
    #[ignore]
    fn glass_leaves_the_corners_clear() {
        use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
        unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
        unsafe { let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
        let wait = |ms: u64| unsafe {
            let t = std::time::Instant::now();
            while t.elapsed().as_millis() < ms as u128 {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { DispatchMessageW(&m); }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        let r = RECT { left: 300, top: 300, right: 400, bottom: 340 };
        let mut back = create(Some(wp), "checker", r).unwrap();
        let w = back.canvas.pm.width();
        for (i, px) in back.canvas.pm.pixels_mut().iter_mut().enumerate() {
            let v = if (i as u32 % w + i as u32 / w) % 2 == 0 { 255 } else { 0 };
            *px = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).unwrap();
        }
        back.pos = (100, 100);
        back.present();
        let mut f = create(Some(wp), "glass", r).unwrap();
        f.pos = (100, 100);
        f.canvas.pm.fill(tiny_skia::Color::from_rgba8(14, 12, 20, 200));
        f.present();
        unsafe { let _ = ShowWindow(back.hwnd, SW_SHOWNOACTIVATE); let _ = ShowWindow(f.hwnd, SW_SHOWNOACTIVATE); }
        wait(500);
        f.set_blur(true);
        f.canvas.pm.fill(tiny_skia::Color::from_rgba8(14, 12, 20, 200));
        f.grow_glass();
        lay_under(f.canvas.pm.data_mut(), f.glass_big.as_ref().unwrap().pm.data());
        f.shape(1.0);
        f.present();
        wait(500);
        // how much neighboring pixels differ: 255 the checkerboard, ~0 glass
        let edges = |x0: i32, y0: i32| unsafe {
            let dc = GetDC(None);
            let d: u32 = (0..6).map(|x| ((windows::Win32::Graphics::Gdi::GetPixel(dc, x0 + x, y0).0 & 0xff) as i32 - (windows::Win32::Graphics::Gdi::GetPixel(dc, x0 + x + 1, y0).0 & 0xff) as i32).unsigned_abs()).sum();
            ReleaseDC(None, dc);
            d / 6
        };
        let (pw, ph) = (f.canvas.pm.width() as i32, f.canvas.pm.height() as i32);
        for (x, y) in [(102, 102), (100 + pw - 9, 102), (102, 100 + ph - 3), (100 + pw - 9, 100 + ph - 3)] {
            assert!(edges(x, y) > 200, "corner at {x},{y} covered");
        }
        assert!(f.glass.is_some());
        assert!(edges(100 + pw / 2, 100 + ph / 2) < 20, "the middle is not frosted");
        // left alone, no picture is taken again (each one hides the window from captures a moment)
        let was = |h: HWND| unsafe { let mut v = 0; let _ = GetWindowDisplayAffinity(h, &mut v); v };
        let hidden = |f: &mut Win, ms: u64| {
            let (t, mut n) = (std::time::Instant::now(), std::time::Duration::ZERO);
            let mut last = t;
            while t.elapsed().as_millis() < ms as u128 {
                f.refresh_glass();
                std::thread::sleep(std::time::Duration::from_millis(1));
                if was(f.hwnd) != WDA_NONE.0 { n += last.elapsed(); }
                last = std::time::Instant::now();
            }
            n
        };
        f.front = true; // (another window is in front here: no coming back to be seen)
        let idle = hidden(&mut f, 3000);
        assert!(idle.is_zero(), "hidden {idle:?} while left alone");
        f.pos.0 += 40;
        let moved = hidden(&mut f, 1500);
        println!("hidden from captures after a move: {moved:?}");
        assert!(!moved.is_zero() && f.glass.as_ref().unwrap().1 == f.pos);
    }
}
