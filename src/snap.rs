//! Capture & annotate (Alt+Shift+A) and the color loupe (Alt+Shift+C). The monitor is grabbed
//! once and shown frozen over itself, so what gets marked is exactly what gets copied.
//! Capture: drag an area (a 2.5x loupe and the size in pixels follow the pointer), then draw
//! arrows, numbered steps, boxes, blur and a spotlight on it; Enter copies and saves it, and it
//! can be pinned on the screen or its text read; or the page in it is scrolled to its
//! end and captured whole (longshot.rs). Color: a loupe of 11 x 11 pixels; a click copies
//! the color (HEX), shown with the nearest Tailwind class and its WCAG contrast on white and black.

use std::cell::RefCell;

use tiny_skia::{PathBuilder, Pixmap};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

use crate::draw::{Canvas, Rgb};
use crate::events::{self, Event};
use crate::i18n::tr;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Shot,
    Color,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Arrow,
    Step,
    Box,
    Blur,
    Spot,
}

const TOOLS: [Tool; 5] = [Tool::Arrow, Tool::Step, Tool::Box, Tool::Blur, Tool::Spot];
const COLORS: [Rgb; 4] = [[239, 68, 68], [250, 204, 21], [34, 197, 94], [59, 130, 246]];

/// x0, y0, x1, y1 (monitor pixels)
type R = (f32, f32, f32, f32);
type P = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Arrow(P, P, Rgb),
    Step(P, u32, Rgb),
    Box(R, Rgb),
    Blur(R),
    Spot(R),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Tool(Tool),
    Color(usize),
    Undo,
    Text,
    Long,
    Pin,
    Close,
    Done,
}

struct Snap {
    hwnd: HWND,
    mode: Mode,
    /// the monitor's top left on the desktop
    origin: (i32, i32),
    w: u32,
    h: u32,
    /// display scale (1.0 at 96 dpi)
    k: f32,
    /// the monitor as grabbed, top-down BGRA, and the same dimmed
    frozen: Vec<u8>,
    dim: Vec<u8>,
    /// draws the frame (its pixmap holds BGRA: colors go in as BGR)
    canvas: Option<Canvas>,
    sel: Option<R>,
    /// where the mouse went down (dragging an area or a mark)
    from: Option<P>,
    at: P,
    tool: Tool,
    color: usize,
    marks: Vec<Mark>,
}

thread_local! {
    static SNAP: RefCell<Option<Snap>> = const { RefCell::new(None) };
    static PINS: RefCell<Vec<Pin>> = const { RefCell::new(Vec::new()) };
}

pub fn active() -> bool {
    crate::longshot::active() || SNAP.with(|s| s.try_borrow().map_or(true, |s| s.is_some()))
}

fn bgr(c: Rgb) -> Rgb {
    [c[2], c[1], c[0]]
}

fn norm(a: P, b: P) -> R {
    (a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
}

fn inside(r: R, p: P) -> bool {
    p.0 >= r.0 && p.0 <= r.2 && p.1 >= r.1 && p.1 <= r.3
}

/// Freeze `mon` (desktop pixels) and cover it. Call with the island hidden.
pub fn open(mon: RECT, mode: Mode) {
    if active() {
        return;
    }
    let (w, h) = (mon.right - mon.left, mon.bottom - mon.top);
    let Some((w, h, frozen)) = crate::controls::capture_area(mon.left, mon.top, w, h) else { return };
    let dim = frozen.iter().enumerate().map(|(i, &b)| if i % 4 == 3 { 255 } else { (b as u32 * 110 / 255) as u8 }).collect();
    let k = unsafe {
        use windows::Win32::Graphics::Gdi::{MONITOR_DEFAULTTONEAREST, MonitorFromPoint};
        use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
        let m = MonitorFromPoint(POINT { x: mon.left + 1, y: mon.top + 1 }, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        dx as f32 / 96.0
    };
    let hwnd = unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.snap");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW, class, None, WS_POPUP, mon.left, mon.top, w as i32, h as i32, None, None, Some(inst.into()), None)
        else {
            return;
        };
        hwnd
    };
    let mut cur = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut cur);
    }
    let at = ((cur.x - mon.left) as f32, (cur.y - mon.top) as f32);
    let mut s = Snap {
        hwnd,
        mode,
        origin: (mon.left, mon.top),
        w,
        h,
        k,
        frozen,
        dim,
        canvas: Some(Canvas::new(w as f32, h as f32, 1.0)),
        sel: None,
        from: None,
        at,
        tool: Tool::Arrow,
        color: 0,
        marks: Vec::new(),
    };
    compose(&mut s);
    SNAP.with(|c| *c.borrow_mut() = Some(s));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
}

// ---------------------------------------------------------------- drawing

/// The marks, drawn on `c` whose pixel (0, 0) is monitor pixel `off`; nothing leaves `clip`.
fn apply_marks(c: &mut Canvas, marks: &[Mark], clip: R, off: P, k: f32) {
    let (pw, ph) = (c.pm.width() as i32, c.pm.height() as i32);
    let ix = |v: f32, max: i32| (v.round() as i32).clamp(0, max);
    let local = |r: R| -> (i32, i32, i32, i32) {
        let r = (r.0.max(clip.0) - off.0, r.1.max(clip.1) - off.1, r.2.min(clip.2) - off.0, r.3.min(clip.3) - off.1);
        (ix(r.0, pw), ix(r.1, ph), ix(r.2, pw), ix(r.3, ph))
    };
    // pixels first: blur, then the spotlight's shade
    for m in marks {
        if let Mark::Blur(r) = *m {
            pixelate(&mut c.pm, local(r), (10.0 * k).max(6.0) as i32);
        }
    }
    let spots: Vec<(i32, i32, i32, i32)> = marks.iter().filter_map(|m| if let Mark::Spot(r) = *m { Some(local(r)) } else { None }).collect();
    if !spots.is_empty() {
        shade(&mut c.pm, local(clip), &spots);
    }
    let o = |p: P| (p.0 - off.0, p.1 - off.1);
    for m in marks {
        match *m {
            Mark::Box(r, col) => {
                let (a, b) = (o((r.0, r.1)), o((r.2, r.3)));
                if let Some(path) = crate::draw::rrect_path(a.0, a.1, b.0 - a.0, b.1 - a.1, 3.0 * k) {
                    c.stroke(&path, 3.0 * k, bgr(col), 1.0);
                }
            }
            Mark::Arrow(a, b, col) => arrow(c, o(a), o(b), k, bgr(col)),
            Mark::Step(p, n, col) => {
                let p = o(p);
                c.circle(p.0, p.1, 15.0 * k, [255, 255, 255], 1.0);
                c.circle(p.0, p.1, 13.0 * k, bgr(col), 1.0);
                let ink = if col == COLORS[1] { [20, 20, 20] } else { [255, 255, 255] };
                c.text(&n.to_string(), p.0, p.1, 15.0 * k, 0.5, 0.5, ink, 1.0);
            }
            Mark::Blur(_) | Mark::Spot(_) => {}
        }
    }
}

fn arrow(c: &mut Canvas, a: P, b: P, k: f32, col: Rgb) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 2.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let head = (16.0 * k).min(len * 0.6);
    let base = (b.0 - ux * head, b.1 - uy * head);
    c.line(a.0, a.1, base.0 + ux * 2.0, base.1 + uy * 2.0, 4.0 * k, col, 1.0);
    let half = head * 0.6;
    let mut pb = PathBuilder::new();
    pb.move_to(b.0, b.1);
    pb.line_to(base.0 - uy * half, base.1 + ux * half);
    pb.line_to(base.0 + uy * half, base.1 - ux * half);
    pb.close();
    c.fill(pb.finish(), col, 1.0);
}

/// Blocks of `n` pixels, each its average color.
fn pixelate(pm: &mut Pixmap, (x0, y0, x1, y1): (i32, i32, i32, i32), n: i32) {
    let w = pm.width() as i32;
    let d = pm.data_mut();
    let mut by = y0;
    while by < y1 {
        let mut bx = x0;
        while bx < x1 {
            let (ex, ey) = ((bx + n).min(x1), (by + n).min(y1));
            let mut sum = [0u32; 3];
            let cnt = ((ex - bx) * (ey - by)) as u32;
            for y in by..ey {
                for x in bx..ex {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += d[i + c] as u32;
                    }
                }
            }
            for y in by..ey {
                for x in bx..ex {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..3 {
                        d[i + c] = (sum[c] / cnt.max(1)) as u8;
                    }
                }
            }
            bx += n;
        }
        by += n;
    }
}

/// Darken `area` except inside the spots.
fn shade(pm: &mut Pixmap, (x0, y0, x1, y1): (i32, i32, i32, i32), spots: &[(i32, i32, i32, i32)]) {
    let w = pm.width() as i32;
    let d = pm.data_mut();
    for y in y0..y1 {
        for x in x0..x1 {
            if spots.iter().any(|s| x >= s.0 && x < s.2 && y >= s.1 && y < s.3) {
                continue;
            }
            let i = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                d[i + c] = (d[i + c] as u32 * 90 / 255) as u8;
            }
        }
    }
}

/// The toolbar's buttons and their boxes (below the area, else above it, else inside).
fn buttons(s: &Snap, sel: R) -> Vec<(Button, R)> {
    let k = s.k;
    let (b, gap, sep) = (34.0 * k, 2.0 * k, 12.0 * k);
    let mut items: Vec<(Button, f32)> = TOOLS.iter().map(|&t| (Button::Tool(t), 0.0)).collect();
    items.extend((0..COLORS.len()).map(|i| (Button::Color(i), if i == 0 { sep } else { 0.0 })));
    items.extend([(Button::Undo, sep), (Button::Text, 0.0), (Button::Long, 0.0), (Button::Pin, 0.0), (Button::Close, sep), (Button::Done, 0.0)]);
    let width = items.iter().map(|(_, pre)| pre + b + gap).sum::<f32>() - gap + 12.0 * k;
    let height = b + 12.0 * k;
    let (sw, sh) = (s.w as f32, s.h as f32);
    let x = (sel.2 - width).clamp(0.0, (sw - width).max(0.0));
    let y = if sel.3 + 8.0 * k + height <= sh {
        sel.3 + 8.0 * k
    } else if sel.1 - 8.0 * k - height >= 0.0 {
        sel.1 - 8.0 * k - height
    } else {
        sel.3 - height - 8.0 * k
    };
    let mut out = Vec::new();
    let mut cx = x + 6.0 * k;
    for (btn, pre) in items {
        cx += pre;
        out.push((btn, (cx, y + 6.0 * k, cx + b, y + 6.0 * k + b)));
        cx += b + gap;
    }
    out
}

fn bar_box(s: &Snap, sel: R) -> Option<R> {
    let bs = buttons(s, sel);
    let (first, last) = (bs.first()?.1, bs.last()?.1);
    let p = 6.0 * s.k;
    Some((first.0 - p, first.1 - p, last.2 + p, last.3 + p))
}

fn tip(btn: Button) -> String {
    match btn {
        Button::Tool(Tool::Arrow) => tr("Arrow (A)", "Mũi tên (A)").into(),
        Button::Tool(Tool::Step) => tr("Numbered steps (N)", "Đánh số ①②③ (N)").into(),
        Button::Tool(Tool::Box) => tr("Box (R)", "Khung (R)").into(),
        Button::Tool(Tool::Blur) => tr("Blur (B)", "Che mờ (B)").into(),
        Button::Tool(Tool::Spot) => tr("Spotlight (S)", "Làm nổi (S)").into(),
        Button::Color(_) => tr("Color", "Màu").into(),
        Button::Undo => tr("Undo (Ctrl+Z)", "Hoàn tác (Ctrl+Z)").into(),
        Button::Text => tr("Copy the text in it (T)", "Copy chữ trong ảnh (T)").into(),
        Button::Long => tr("Scroll and capture the whole page (L)", "Chụp cuộn cả trang dài (L)").into(),
        Button::Pin => tr("Pin on screen (P)", "Ghim lên màn hình (P)").into(),
        Button::Close => tr("Cancel (Esc)", "Huỷ (Esc)").into(),
        Button::Done => tr("Copy + save (Enter)", "Copy + lưu (Enter)").into(),
    }
}

const BAR: Rgb = [28, 28, 32];
const INK: Rgb = [240, 240, 244];
const ACCENT: Rgb = [37, 99, 235];

fn draw_button(c: &mut Canvas, btn: Button, r: R, s: &Snap, hover: bool) {
    let k = s.k;
    let (cx, cy) = ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    let on = matches!(btn, Button::Tool(t) if t == s.tool) || matches!(btn, Button::Color(i) if i == s.color);
    if btn == Button::Done {
        c.rrect(r.0, r.1, r.2 - r.0, r.3 - r.1, 8.0 * k, bgr(ACCENT), 1.0);
    } else if on || hover {
        c.rrect(r.0, r.1, r.2 - r.0, r.3 - r.1, 8.0 * k, bgr(INK), if on { 0.2 } else { 0.1 });
    }
    let u = k;
    let ink = bgr(INK);
    match btn {
        Button::Tool(Tool::Arrow) => arrow(c, (cx - 7.0 * u, cy + 7.0 * u), (cx + 7.0 * u, cy - 7.0 * u), u * 0.7, ink),
        Button::Tool(Tool::Step) => {
            c.circle(cx, cy, 9.0 * u, ink, 1.0);
            c.text("1", cx, cy, 12.0 * u, 0.5, 0.5, bgr(BAR), 1.0);
        }
        Button::Tool(Tool::Box) => {
            if let Some(p) = crate::draw::rrect_path(cx - 8.0 * u, cy - 6.0 * u, 16.0 * u, 12.0 * u, 2.0 * u) {
                c.stroke(&p, 2.0 * u, ink, 1.0);
            }
        }
        Button::Tool(Tool::Blur) => {
            for i in 0..3 {
                for j in 0..3 {
                    let a = if (i + j) % 2 == 0 { 1.0 } else { 0.4 };
                    c.rrect(cx - 7.5 * u + i as f32 * 5.0 * u, cy - 7.5 * u + j as f32 * 5.0 * u, 4.5 * u, 4.5 * u, 1.0 * u, ink, a);
                }
            }
        }
        Button::Tool(Tool::Spot) => {
            c.circle(cx, cy, 9.0 * u, ink, 0.3);
            c.circle(cx, cy, 5.0 * u, ink, 1.0);
        }
        Button::Color(i) => {
            if on {
                c.circle(cx, cy, 11.0 * u, ink, 1.0);
            }
            c.circle(cx, cy, 8.0 * u, bgr(COLORS[i]), 1.0);
        }
        Button::Undo => {
            c.icon('\u{E7A7}', cx, cy, 15.0 * u, ink, if s.marks.is_empty() { 0.35 } else { 1.0 });
        }
        Button::Text => {
            c.icon('\u{E8D2}', cx, cy, 15.0 * u, ink, 1.0);
        }
        Button::Long => {
            // (what is drawn belongs to the screen as it was: only before drawing)
            c.icon('\u{E74B}', cx, cy, 15.0 * u, ink, if s.marks.is_empty() { 1.0 } else { 0.35 });
        }
        Button::Pin => {
            c.icon('\u{E718}', cx, cy, 15.0 * u, ink, 1.0);
        }
        Button::Close => {
            c.icon('\u{E711}', cx, cy, 14.0 * u, ink, 1.0);
        }
        Button::Done => {
            c.icon('\u{E73E}', cx, cy, 15.0 * u, [255, 255, 255], 1.0);
        }
    }
}

/// A dark rounded label with white text, its top left at (x, y) kept on screen.
fn label(c: &mut Canvas, s: &Snap, text: &str, x: f32, y: f32) {
    let k = s.k;
    let px = 12.5 * k;
    let w = c.text_width(text, px) + 16.0 * k;
    let h = 24.0 * k;
    let x = x.clamp(0.0, (s.w as f32 - w).max(0.0));
    let y = y.clamp(0.0, (s.h as f32 - h).max(0.0));
    c.rrect(x, y, w, h, 7.0 * k, bgr(BAR), 0.92);
    c.text(text, x + 8.0 * k, y + h / 2.0, px, 0.0, 0.5, bgr(INK), 1.0);
}

fn pixel(s: &Snap, x: i32, y: i32) -> Option<Rgb> {
    if x < 0 || y < 0 || x >= s.w as i32 || y >= s.h as i32 {
        return None;
    }
    let i = ((y as u32 * s.w + x as u32) * 4) as usize;
    Some([s.frozen[i + 2], s.frozen[i + 1], s.frozen[i]])
}

/// The pixels around the pointer, enlarged: `n` x `n` cells of `cell` px in a circle centered
/// at (cx, cy), the middle one outlined.
fn loupe(c: &mut Canvas, s: &Snap, (cx, cy): P, n: i32, cell: f32) {
    use tiny_skia::{FillRule, FilterQuality, Paint, Pattern, SpreadMode, Transform};
    let (px, py) = (s.at.0.floor() as i32, s.at.1.floor() as i32);
    let r = n as f32 * cell / 2.0;
    let Some(mut small) = Pixmap::new(n as u32, n as u32) else { return };
    for j in 0..n {
        for i in 0..n {
            let col = bgr(pixel(s, px - n / 2 + i, py - n / 2 + j).unwrap_or([0, 0, 0]));
            let at = ((j * n + i) * 4) as usize;
            small.data_mut()[at..at + 4].copy_from_slice(&[col[0], col[1], col[2], 255]);
        }
    }
    // the cells, cut round: the small picture stretched with hard edges, painted in the circle
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.shader = Pattern::new(small.as_ref(), SpreadMode::Pad, FilterQuality::Nearest, 1.0, Transform::from_scale(cell, cell).post_translate(cx - r, cy - r));
    let Some(circle) = PathBuilder::from_circle(cx, cy, r) else { return };
    c.pm.fill_path(&circle, &paint, FillRule::Winding, Transform::identity(), None);
    c.stroke(&circle, 3.0 * s.k, [255, 255, 255], 1.0);
    let m = cx - cell / 2.0;
    if let Some(p) = crate::draw::rrect_path(m, cy - cell / 2.0, cell, cell, 0.0) {
        c.stroke(&p, 1.5 * s.k, [255, 255, 255], 1.0);
        if let Some(p) = crate::draw::rrect_path(m - 1.5 * s.k, cy - cell / 2.0 - 1.5 * s.k, cell + 3.0 * s.k, cell + 3.0 * s.k, 0.0) {
            c.stroke(&p, 1.0 * s.k, [0, 0, 0], 0.8);
        }
    }
}

/// Where a box of `w` x `h` goes beside the pointer (right and below, flipped at the edges).
fn beside(s: &Snap, w: f32, h: f32) -> P {
    let g = 24.0 * s.k;
    let x = if s.at.0 + g + w <= s.w as f32 { s.at.0 + g } else { s.at.0 - g - w };
    let y = if s.at.1 + g + h <= s.h as f32 { s.at.1 + g } else { s.at.1 - g - h };
    (x, y)
}

/// The mark being drawn now (the mouse is down in the area).
fn drawing(s: &Snap) -> Option<Mark> {
    let from = s.from?;
    s.sel?;
    let col = COLORS[s.color];
    let r = norm(from, s.at);
    let big = (r.2 - r.0) >= 3.0 || (r.3 - r.1) >= 3.0;
    match s.tool {
        Tool::Arrow => big.then_some(Mark::Arrow(from, s.at, col)),
        Tool::Box => big.then_some(Mark::Box(r, col)),
        Tool::Blur => big.then_some(Mark::Blur(r)),
        Tool::Spot => big.then_some(Mark::Spot(r)),
        Tool::Step => None,
    }
}

fn compose(s: &mut Snap) {
    let k = s.k;
    if s.mode == Mode::Color {
        let Some(mut c) = s.canvas.take() else { return };
        c.pm.data_mut().copy_from_slice(&s.frozen);
        let n = 11;
        let cell = (10.0 * k).round();
        let size = n as f32 * cell + 6.0 * k;
        let (lx, ly) = beside(s, size, size);
        loupe(&mut c, s, (lx + size / 2.0, ly + size / 2.0), n, cell);
        if let Some(col) = pixel(s, s.at.0 as i32, s.at.1 as i32) {
            let hex = format!("#{:02X}{:02X}{:02X}", col[0], col[1], col[2]);
            let tw = tailwind(col);
            let (white, black) = (contrast(col, [255, 255, 255]), contrast(col, [0, 0, 0]));
            let lines = [
                format!("{hex}   {tw}"),
                format!("{} {white:.1}:1 {}   ·   {} {black:.1}:1 {}", tr("on white", "nền trắng"), grade(white), tr("on black", "nền đen"), grade(black)),
            ];
            let px = 12.5 * k;
            let w = lines.iter().map(|l| c.text_width(l, px)).fold(0.0, f32::max) + 46.0 * k;
            let h = 52.0 * k;
            let x = if lx + size + 8.0 * k + w <= s.w as f32 { lx + size + 8.0 * k } else { lx - 8.0 * k - w };
            let y = (ly + size / 2.0 - h / 2.0).clamp(0.0, (s.h as f32 - h).max(0.0));
            let x = x.max(0.0);
            c.rrect(x, y, w, h, 10.0 * k, bgr(BAR), 0.94);
            c.circle(x + 19.0 * k, y + h / 2.0, 10.0 * k, [255, 255, 255], 1.0);
            c.circle(x + 19.0 * k, y + h / 2.0, 8.5 * k, bgr(col), 1.0);
            c.text(&lines[0], x + 36.0 * k, y + 16.0 * k, 13.5 * k, 0.0, 0.5, bgr(INK), 1.0);
            c.text(&lines[1], x + 36.0 * k, y + 36.0 * k, 11.5 * k, 0.0, 0.5, bgr(INK), 0.75);
        }
        label(&mut c, s, tr("Click to copy the color · arrows move 1 px · Esc to cancel", "Bấm để copy màu · phím mũi tên dịch 1 px · Esc để huỷ"), s.w as f32 / 2.0 - 180.0 * k, 16.0 * k);
        s.canvas = Some(c);
        return;
    }
    let Some(mut c) = s.canvas.take() else { return };
    c.pm.data_mut().copy_from_slice(&s.dim);
    let area = s.sel.or_else(|| s.from.map(|f| norm(f, s.at)));
    if let Some(r) = area {
        let (x0, y0, x1, y1) = (r.0.max(0.0) as usize, r.1.max(0.0) as usize, (r.2 as usize).min(s.w as usize), (r.3 as usize).min(s.h as usize));
        let w = s.w as usize;
        let d = c.pm.data_mut();
        for y in y0..y1 {
            d[(y * w + x0) * 4..(y * w + x1) * 4].copy_from_slice(&s.frozen[(y * w + x0) * 4..(y * w + x1) * 4]);
        }
        if s.sel.is_some() {
            let mut marks = s.marks.clone();
            marks.extend(drawing(s));
            apply_marks(&mut c, &marks, r, (0.0, 0.0), k);
        }
        if let Some(p) = crate::draw::rrect_path(r.0 - 1.0, r.1 - 1.0, r.2 - r.0 + 2.0, r.3 - r.1 + 2.0, 0.0) {
            c.stroke(&p, 1.5 * k, [255, 255, 255], 0.95);
        }
        let size = format!("{} × {}", (r.2 - r.0).round(), (r.3 - r.1).round());
        label(&mut c, s, &size, r.0, r.1 - 30.0 * k);
    }
    match s.sel {
        Some(sel) => {
            if let Some(b) = bar_box(s, sel) {
                c.rrect(b.0, b.1, b.2 - b.0, b.3 - b.1, 12.0 * k, bgr(BAR), 0.95);
            }
            let hover = buttons(s, sel).into_iter().find(|(_, r)| inside(*r, s.at));
            for (btn, r) in buttons(s, sel) {
                draw_button(&mut c, btn, r, s, hover.is_some_and(|(h, _)| h == btn));
            }
            if let Some((btn, r)) = hover {
                let t = tip(btn);
                let w = c.text_width(&t, 12.5 * k) + 16.0 * k;
                let above = r.1 - 36.0 * k;
                let y = if above >= 0.0 { above } else { r.3 + 12.0 * k };
                label(&mut c, s, &t, (r.0 + r.2) / 2.0 - w / 2.0, y);
            }
        }
        None => {
            // the 2.5x loupe with where the pointer is, in pixels
            let (n, cell) = (19, (2.5 * k).max(2.5) * 2.0);
            let size = n as f32 * cell + 6.0 * k;
            let (lx, ly) = beside(s, size, size + 30.0 * k);
            loupe(&mut c, s, (lx + size / 2.0, ly + size / 2.0), n, cell);
            label(&mut c, s, &format!("{}, {}", s.at.0 as i32, s.at.1 as i32), lx, ly + size + 6.0 * k);
            if s.from.is_none() {
                let hint = tr("Drag to pick the area · Esc to cancel", "Kéo để chọn vùng cần chụp · Esc để huỷ");
                let w = c.text_width(hint, 12.5 * k) + 16.0 * k;
                label(&mut c, s, hint, s.w as f32 / 2.0 - w / 2.0, 16.0 * k);
            }
        }
    }
    s.canvas = Some(c);
}

// ---------------------------------------------------------------- colors

/// WCAG contrast ratio of two colors (1..21).
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let lum = |c: Rgb| {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * ch(c[0]) + 0.7152 * ch(c[1]) + 0.0722 * ch(c[2])
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// AAA (7:1), AA (4.5:1), AA for large text only (3:1), or not enough.
fn grade(ratio: f32) -> &'static str {
    if ratio >= 7.0 {
        "AAA"
    } else if ratio >= 4.5 {
        "AA"
    } else if ratio >= 3.0 {
        tr("AA large", "AA chữ lớn")
    } else {
        "✗"
    }
}

const SHADES: [u16; 11] = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950];
/// Tailwind CSS's color palette (v3): each name with its shades 50..950.
const TAILWIND: [(&str, [u32; 11]); 22] = [
    ("slate", [0xf8fafc, 0xf1f5f9, 0xe2e8f0, 0xcbd5e1, 0x94a3b8, 0x64748b, 0x475569, 0x334155, 0x1e293b, 0x0f172a, 0x020617]),
    ("gray", [0xf9fafb, 0xf3f4f6, 0xe5e7eb, 0xd1d5db, 0x9ca3af, 0x6b7280, 0x4b5563, 0x374151, 0x1f2937, 0x111827, 0x030712]),
    ("zinc", [0xfafafa, 0xf4f4f5, 0xe4e4e7, 0xd4d4d8, 0xa1a1aa, 0x71717a, 0x52525b, 0x3f3f46, 0x27272a, 0x18181b, 0x09090b]),
    ("neutral", [0xfafafa, 0xf5f5f5, 0xe5e5e5, 0xd4d4d4, 0xa3a3a3, 0x737373, 0x525252, 0x404040, 0x262626, 0x171717, 0x0a0a0a]),
    ("stone", [0xfafaf9, 0xf5f5f4, 0xe7e5e4, 0xd6d3d1, 0xa8a29e, 0x78716c, 0x57534e, 0x44403c, 0x292524, 0x1c1917, 0x0c0a09]),
    ("red", [0xfef2f2, 0xfee2e2, 0xfecaca, 0xfca5a5, 0xf87171, 0xef4444, 0xdc2626, 0xb91c1c, 0x991b1b, 0x7f1d1d, 0x450a0a]),
    ("orange", [0xfff7ed, 0xffedd5, 0xfed7aa, 0xfdba74, 0xfb923c, 0xf97316, 0xea580c, 0xc2410c, 0x9a3412, 0x7c2d12, 0x431407]),
    ("amber", [0xfffbeb, 0xfef3c7, 0xfde68a, 0xfcd34d, 0xfbbf24, 0xf59e0b, 0xd97706, 0xb45309, 0x92400e, 0x78350f, 0x451a03]),
    ("yellow", [0xfefce8, 0xfef9c3, 0xfef08a, 0xfde047, 0xfacc15, 0xeab308, 0xca8a04, 0xa16207, 0x854d0e, 0x713f12, 0x422006]),
    ("lime", [0xf7fee7, 0xecfccb, 0xd9f99d, 0xbef264, 0xa3e635, 0x84cc16, 0x65a30d, 0x4d7c0f, 0x3f6212, 0x365314, 0x1a2e05]),
    ("green", [0xf0fdf4, 0xdcfce7, 0xbbf7d0, 0x86efac, 0x4ade80, 0x22c55e, 0x16a34a, 0x15803d, 0x166534, 0x14532d, 0x052e16]),
    ("emerald", [0xecfdf5, 0xd1fae5, 0xa7f3d0, 0x6ee7b7, 0x34d399, 0x10b981, 0x059669, 0x047857, 0x065f46, 0x064e3b, 0x022c22]),
    ("teal", [0xf0fdfa, 0xccfbf1, 0x99f6e4, 0x5eead4, 0x2dd4bf, 0x14b8a6, 0x0d9488, 0x0f766e, 0x115e59, 0x134e4a, 0x042f2e]),
    ("cyan", [0xecfeff, 0xcffafe, 0xa5f3fc, 0x67e8f9, 0x22d3ee, 0x06b6d4, 0x0891b2, 0x0e7490, 0x155e75, 0x164e63, 0x083344]),
    ("sky", [0xf0f9ff, 0xe0f2fe, 0xbae6fd, 0x7dd3fc, 0x38bdf8, 0x0ea5e9, 0x0284c7, 0x0369a1, 0x075985, 0x0c4a6e, 0x082f49]),
    ("blue", [0xeff6ff, 0xdbeafe, 0xbfdbfe, 0x93c5fd, 0x60a5fa, 0x3b82f6, 0x2563eb, 0x1d4ed8, 0x1e40af, 0x1e3a8a, 0x172554]),
    ("indigo", [0xeef2ff, 0xe0e7ff, 0xc7d2fe, 0xa5b4fc, 0x818cf8, 0x6366f1, 0x4f46e5, 0x4338ca, 0x3730a3, 0x312e81, 0x1e1b4b]),
    ("violet", [0xf5f3ff, 0xede9fe, 0xddd6fe, 0xc4b5fd, 0xa78bfa, 0x8b5cf6, 0x7c3aed, 0x6d28d9, 0x5b21b6, 0x4c1d95, 0x2e1065]),
    ("purple", [0xfaf5ff, 0xf3e8ff, 0xe9d5ff, 0xd8b4fe, 0xc084fc, 0xa855f7, 0x9333ea, 0x7e22ce, 0x6b21a8, 0x581c87, 0x3b0764]),
    ("fuchsia", [0xfdf4ff, 0xfae8ff, 0xf5d0fe, 0xf0abfc, 0xe879f9, 0xd946ef, 0xc026d3, 0xa21caf, 0x86198f, 0x701a75, 0x4a044e]),
    ("pink", [0xfdf2f8, 0xfce7f3, 0xfbcfe8, 0xf9a8d4, 0xf472b6, 0xec4899, 0xdb2777, 0xbe185d, 0x9d174d, 0x831843, 0x500724]),
    ("rose", [0xfff1f2, 0xffe4e6, 0xfecdd3, 0xfda4af, 0xfb7185, 0xf43f5e, 0xe11d48, 0xbe123c, 0x9f1239, 0x881337, 0x4c0519]),
];

/// The nearest Tailwind background class ("bg-blue-700"; "bg-white", "bg-black").
pub fn tailwind(c: Rgb) -> String {
    // "redmean": closer to how far apart colors look than plain RGB distance
    let dist = |v: u32| {
        let (r, g, b) = ((v >> 16) as f32, ((v >> 8) & 0xFF) as f32, (v & 0xFF) as f32);
        let rm = (c[0] as f32 + r) / 2.0;
        let (dr, dg, db) = (c[0] as f32 - r, c[1] as f32 - g, c[2] as f32 - b);
        (2.0 + rm / 256.0) * dr * dr + 4.0 * dg * dg + (2.0 + (255.0 - rm) / 256.0) * db * db
    };
    let mut best = ("bg-white".to_string(), dist(0xffffff));
    if dist(0) < best.1 {
        best = ("bg-black".into(), dist(0));
    }
    for (name, shades) in TAILWIND {
        for (i, v) in shades.iter().enumerate() {
            let d = dist(*v);
            if d < best.1 {
                best = (format!("bg-{name}-{}", SHADES[i]), d);
            }
        }
    }
    best.0
}

// ---------------------------------------------------------------- input

enum After {
    Nothing,
    Redraw,
    Close,
    /// the finished picture: copy and save it, pin it, or read its text
    Done,
    Pin,
    Text,
    /// the area scrolled down to its end (longshot.rs)
    Long,
    Color(Rgb),
}

fn point(lp: LPARAM) -> P {
    ((lp.0 & 0xFFFF) as i16 as f32, ((lp.0 >> 16) & 0xFFFF) as i16 as f32)
}

fn press(s: &mut Snap, btn: Button) -> After {
    match btn {
        Button::Tool(t) => s.tool = t,
        Button::Color(i) => s.color = i,
        Button::Undo => {
            s.marks.pop();
        }
        Button::Text => return After::Text,
        Button::Long if s.marks.is_empty() => return After::Long,
        Button::Long => return After::Nothing,
        Button::Pin => return After::Pin,
        Button::Close => return After::Close,
        Button::Done => return After::Done,
    }
    After::Redraw
}

fn key(s: &mut Snap, vk: u16) -> After {
    let ctrl = unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0;
    if vk == VK_ESCAPE.0 {
        if s.from.take().is_some() {
            return After::Redraw;
        }
        return After::Close;
    }
    if s.mode == Mode::Color {
        let (dx, dy) = match VIRTUAL_KEY(vk) {
            VK_LEFT => (-1, 0),
            VK_RIGHT => (1, 0),
            VK_UP => (0, -1),
            VK_DOWN => (0, 1),
            VK_RETURN => return pixel(s, s.at.0 as i32, s.at.1 as i32).map_or(After::Close, After::Color),
            _ => return After::Nothing,
        };
        unsafe {
            let _ = SetCursorPos(s.origin.0 + s.at.0 as i32 + dx, s.origin.1 + s.at.1 as i32 + dy);
        }
        return After::Nothing;
    }
    if s.sel.is_none() {
        return After::Nothing;
    }
    match (ctrl, vk as u8) {
        (true, b'Z') => press(s, Button::Undo),
        (true, b'C') => After::Done,
        (false, _) if vk == VK_RETURN.0 => After::Done,
        (false, b'A') => press(s, Button::Tool(Tool::Arrow)),
        (false, b'N') => press(s, Button::Tool(Tool::Step)),
        (false, b'R') => press(s, Button::Tool(Tool::Box)),
        (false, b'B') => press(s, Button::Tool(Tool::Blur)),
        (false, b'S') => press(s, Button::Tool(Tool::Spot)),
        (false, b'P') => After::Pin,
        (false, b'T') => After::Text,
        (false, b'L') => press(s, Button::Long),
        (false, c @ b'1'..=b'4') => press(s, Button::Color((c - b'1') as usize)),
        _ => After::Nothing,
    }
}

fn down(s: &mut Snap, p: P) -> After {
    s.at = p;
    if s.mode == Mode::Color {
        return pixel(s, p.0 as i32, p.1 as i32).map_or(After::Close, After::Color);
    }
    let Some(sel) = s.sel else {
        s.from = Some(p);
        return After::Redraw;
    };
    if let Some((btn, _)) = buttons(s, sel).into_iter().find(|(_, r)| inside(*r, p)) {
        return press(s, btn);
    }
    if bar_box(s, sel).is_some_and(|b| inside(b, p)) {
        return After::Nothing;
    }
    if inside(sel, p) {
        if s.tool == Tool::Step {
            let n = s.marks.iter().filter(|m| matches!(m, Mark::Step(..))).count() as u32 + 1;
            s.marks.push(Mark::Step(p, n, COLORS[s.color]));
        } else {
            s.from = Some(p);
        }
        return After::Redraw;
    }
    // outside the area with nothing drawn yet: pick another
    if s.marks.is_empty() {
        s.sel = None;
        s.from = Some(p);
        return After::Redraw;
    }
    After::Nothing
}

fn up(s: &mut Snap, p: P) -> After {
    s.at = p;
    let Some(from) = s.from else { return After::Nothing };
    if s.sel.is_some() {
        let m = drawing(s);
        s.marks.extend(m);
        s.from = None;
        return After::Redraw;
    }
    s.from = None;
    let r = norm(from, p);
    let r = (r.0.max(0.0), r.1.max(0.0), r.2.min(s.w as f32), r.3.min(s.h as f32));
    if r.2 - r.0 >= 8.0 && r.3 - r.1 >= 8.0 {
        s.sel = Some((r.0.round(), r.1.round(), r.2.round(), r.3.round()));
    }
    After::Redraw
}

/// The area with its marks, top-down BGRA, and where it is on the desktop.
fn render(s: &mut Snap) -> Option<(i32, i32, u32, u32, Vec<u8>)> {
    let r = s.sel?;
    let (x0, y0, x1, y1) = (r.0 as u32, r.1 as u32, (r.2 as u32).min(s.w), (r.3 as u32).min(s.h));
    let (w, h) = (x1.checked_sub(x0)?.max(1), y1.checked_sub(y0)?.max(1));
    let mut pm = Pixmap::new(w, h)?;
    for y in 0..h {
        let src = (((y0 + y) * s.w + x0) * 4) as usize;
        pm.data_mut()[(y * w * 4) as usize..((y + 1) * w * 4) as usize].copy_from_slice(&s.frozen[src..src + (w * 4) as usize]);
    }
    let c = s.canvas.as_mut()?;
    let frame = std::mem::replace(&mut c.pm, pm);
    let marks = s.marks.clone();
    apply_marks(c, &marks, r, (x0 as f32, y0 as f32), s.k);
    let out = std::mem::replace(&mut c.pm, frame);
    Some((s.origin.0 + x0 as i32, s.origin.1 + y0 as i32, w, h, out.take()))
}

fn finish(after: After) {
    let taken = SNAP.with(|c| {
        let mut c = c.borrow_mut();
        let s = c.as_mut()?;
        let pic = if matches!(after, After::Done | After::Pin | After::Text) { render(s) } else { None };
        let s = c.take()?;
        if let (After::Long, Some(r)) = (&after, s.sel) {
            crate::longshot::start(s.origin.0 + r.0 as i32, s.origin.1 + r.1 as i32, (r.2 - r.0) as u32, (r.3 - r.1) as u32, s.k);
        }
        Some((s.hwnd, pic))
    });
    let Some((hwnd, pic)) = taken else { return };
    match (after, pic) {
        (After::Done, Some((_, _, w, h, px))) => {
            let copied = crate::clip::write_image(hwnd, w, h, &px);
            std::thread::spawn(move || {
                let saved = crate::controls::save_png(w, h, &px).is_some();
                events::emit(Event::Screenshot(saved || copied));
            });
        }
        (After::Pin, Some((x, y, w, h, px))) => pin(x, y, w, h, px),
        (After::Text, Some((_, _, w, h, px))) => {
            let rgba = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            crate::ocr::start_image(w, h, rgba);
        }
        (After::Color(c), _) => events::emit(Event::ColorPicked(Some(c))),
        _ => {}
    }
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
}

pub fn paint(w: u32, h: u32, data: &[u8], dc: HDC) {
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
        ..Default::default()
    };
    unsafe {
        SetDIBitsToDevice(dc, 0, 0, w, h, 0, 0, 0, h, data.as_ptr() as _, &bmi, DIB_RGB_COLORS);
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let with = |f: &mut dyn FnMut(&mut Snap) -> After| SNAP.try_with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(|s| f(s)))).ok().flatten().unwrap_or(After::Nothing);
    let after = match msg {
        WM_MOUSEMOVE => with(&mut |s| {
            s.at = point(lp);
            After::Redraw
        }),
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(hwnd) };
            with(&mut |s| down(s, point(lp)))
        }
        WM_LBUTTONUP => {
            let _ = unsafe { ReleaseCapture() };
            with(&mut |s| up(s, point(lp)))
        }
        WM_RBUTTONUP => with(&mut |s| {
            // right click steps back: the mark being drawn, the last mark, the area, then closes
            if s.from.take().is_some() {
                After::Redraw
            } else if s.marks.pop().is_some() {
                After::Redraw
            } else if s.sel.take().is_some() {
                After::Redraw
            } else {
                After::Close
            }
        }),
        WM_KEYDOWN => with(&mut |s| key(s, wp.0 as u16)),
        WM_SETCURSOR => {
            let on_bar = with(&mut |s| match s.sel.and_then(|sel| bar_box(s, sel)) {
                Some(b) if inside(b, s.at) => After::Redraw,
                _ => After::Nothing,
            });
            unsafe { SetCursor(LoadCursorW(None, if matches!(on_bar, After::Redraw) { IDC_ARROW } else { IDC_CROSS }).ok()) };
            return LRESULT(1);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(hwnd, &mut ps) };
            SNAP.with(|c| {
                if let Ok(c) = c.try_borrow() {
                    if let Some(s) = c.as_ref() {
                        if let Some(cv) = &s.canvas { paint(s.w, s.h, cv.pm.data(), dc); }
                    }
                }
            });
            let _ = unsafe { EndPaint(hwnd, &ps) };
            return LRESULT(0);
        }
        WM_KILLFOCUS => After::Nothing,
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    match after {
        After::Nothing => {}
        After::Redraw => {
            SNAP.with(|c| {
                if let Ok(mut c) = c.try_borrow_mut() {
                    if let Some(s) = c.as_mut() {
                        compose(s);
                    }
                }
            });
            let _ = unsafe { InvalidateRect(Some(hwnd), None, false) };
        }
        other => finish(other),
    }
    LRESULT(0)
}

// ---------------------------------------------------------------- pinned pictures

struct Pin {
    hwnd: HWND,
    w: u32,
    h: u32,
    px: Vec<u8>,
    zoom: f32,
    /// 0.2 .. 1 (Ctrl + wheel)
    alpha: f32,
}

/// A picture pinned over everything at (x, y): drag it, the wheel zooms, Ctrl + wheel makes it
/// see-through, T keeps it on top or not, Ctrl+C copies it, double click / right click / Esc closes it.
fn pin(x: i32, y: i32, w: u32, h: u32, px: Vec<u8>) {
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.pin");
        let wc = WNDCLASSW { lpfnWndProc: Some(pin_proc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(), ..Default::default() };
        RegisterClassW(&wc);
        let Ok(hwnd) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED, class, None, WS_POPUP, x, y, w as i32, h as i32, None, None, Some(inst.into()), None) else { return };
        PINS.with(|p| p.borrow_mut().push(Pin { hwnd, w, h, px, zoom: 1.0, alpha: 1.0 }));
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

unsafe extern "system" fn pin_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let close = || unsafe {
        let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
    };
    match msg {
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_NCLBUTTONDBLCLK | WM_NCRBUTTONUP => {
            close();
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
            close();
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == b'T' as u16 => {
            // on top of everything, or an ordinary window other windows can cover
            let top = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0;
            unsafe { let _ = SetWindowPos(hwnd, Some(if top { HWND_NOTOPMOST } else { HWND_TOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 as u16 == b'C' as u16 && unsafe { GetKeyState(VK_CONTROL.0 as i32) } < 0 => {
            let pic = PINS.with(|p| p.borrow().iter().find(|p| p.hwnd == hwnd).map(|p| (p.w, p.h, p.px.clone())));
            if let Some((w, h, px)) = pic {
                crate::clip::write_image(hwnd, w, h, &px);
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let up = (wp.0 >> 16) as u16 as i16 > 0;
            if wp.0 & 0x0008 != 0 {
                // MK_CONTROL: Ctrl held as the wheel turned
                let alpha = PINS.with(|p| {
                    let mut p = p.borrow_mut();
                    let pin = p.iter_mut().find(|p| p.hwnd == hwnd)?;
                    pin.alpha = (pin.alpha + if up { 0.1 } else { -0.1 }).clamp(0.2, 1.0);
                    Some(pin.alpha)
                });
                if let Some(a) = alpha {
                    unsafe { let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), (a * 255.0).round() as u8, LWA_ALPHA); }
                }
                return LRESULT(0);
            }
            let size = PINS.with(|p| {
                let mut p = p.borrow_mut();
                let pin = p.iter_mut().find(|p| p.hwnd == hwnd)?;
                pin.zoom = (if up { pin.zoom * 1.1 } else { pin.zoom / 1.1 }).clamp(0.2, 4.0);
                Some(((pin.w as f32 * pin.zoom) as i32, (pin.h as f32 * pin.zoom) as i32))
            });
            if let Some((w, h)) = size {
                unsafe {
                    let _ = SetWindowPos(hwnd, None, 0, 0, w.max(16), h.max(16), SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            unsafe {
                let dc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                PINS.with(|p| {
                    if let Some(p) = p.borrow().iter().find(|p| p.hwnd == hwnd) {
                        let bmi = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: p.w as i32, biHeight: -(p.h as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                            ..Default::default()
                        };
                        SetStretchBltMode(dc, HALFTONE);
                        StretchDIBits(dc, 0, 0, rc.right, rc.bottom, 0, 0, p.w as i32, p.h as i32, Some(p.px.as_ptr() as _), &bmi, DIB_RGB_COLORS, SRCCOPY);
                    }
                });
                let edge = CreateSolidBrush(COLORREF(0x00EB6325)); // the accent blue (BGR)
                FrameRect(dc, &rc, edge);
                let _ = DeleteObject(edge.into());
                let _ = EndPaint(hwnd, &ps);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            // (try_with: mig quit with it open, and the list is gone already)
            let _ = PINS.try_with(|p| p.borrow_mut().retain(|p| p.hwnd != hwnd));
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // A layered window shows nothing until it is told how see-through it is.
    fn shows(hwnd: HWND) -> bool {
        unsafe {
            let layered = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 != 0;
            !layered || GetLayeredWindowAttributes(hwnd, None, None, None).is_ok()
        }
    }

    #[test]
    #[ignore = "opens windows (off the screen)"]
    fn the_cover_shows_and_a_pin_can_be_seen_through() {
        // (each on a thread that ends with its window still open, as mig does when it quits)
        std::thread::spawn(|| {
            open(RECT { left: -30000, top: -30000, right: -29900, bottom: -29900 }, Mode::Shot);
            let hwnd = SNAP.with(|s| s.borrow().as_ref().map(|s| s.hwnd)).expect("the cover");
            assert!(shows(hwnd));
        }).join().unwrap();
        std::thread::spawn(|| {
            pin(-30000, -30000, 20, 20, vec![255; 20 * 20 * 4]);
            let hwnd = PINS.with(|p| p.borrow()[0].hwnd);
            assert!(shows(hwnd));
            unsafe { SendMessageW(hwnd, WM_MOUSEWHEEL, Some(WPARAM((-120i32 as u32 as usize) << 16 | 8)), Some(LPARAM(0))) };
            let mut alpha = 0u8;
            unsafe { GetLayeredWindowAttributes(hwnd, None, Some(&mut alpha), None) }.expect("see-through");
            assert_eq!(alpha, 230);
        }).join().unwrap();
        // Windows closes the windows of a thread a moment after it ended
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    #[test]
    fn colors() {
        assert_eq!(tailwind([0x1d, 0x4e, 0xd8]), "bg-blue-700");
        assert_eq!(tailwind([0x00, 0x50, 0xc3]), "bg-blue-700");
        assert_eq!(tailwind([255, 255, 255]), "bg-white");
        assert_eq!(tailwind([0xef, 0x44, 0x44]), "bg-red-500");
        assert!((contrast([255, 255, 255], [0, 0, 0]) - 21.0).abs() < 0.01);
        assert!((contrast([0x76, 0x76, 0x76], [255, 255, 255]) - 4.54).abs() < 0.02);
        assert_eq!((grade(21.0), grade(4.6), grade(1.2)), ("AAA", "AA", "✗"));
    }

    /// Pictures of both modes on a made-up screen: SNAP_PREVIEW=<folder> cargo test -- --ignored snap_preview
    #[test]
    #[ignore]
    fn snap_preview() {
        let dir = std::env::var("SNAP_PREVIEW").unwrap();
        let (w, h) = (1280u32, 800u32);
        let mut frozen = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let band = (x / 160 + y / 160) % 3;
                let base: [u8; 3] = [[235, 99, 37], [245, 245, 248], [60, 40, 120]][band as usize];
                let grain = ((x * 31 ^ y * 17) % 70) as u8;
                frozen.extend_from_slice(&[base[0].saturating_sub(grain), base[1].saturating_sub(grain), (base[2] as u32 + y / 8) as u8, 255]);
            }
        }
        let dim = frozen.iter().enumerate().map(|(i, &b)| if i % 4 == 3 { 255 } else { (b as u32 * 110 / 255) as u8 }).collect();
        let mut s = Snap {
            hwnd: HWND::default(),
            mode: Mode::Shot,
            origin: (0, 0),
            w,
            h,
            k: 1.25,
            frozen,
            dim,
            canvas: Some(Canvas::new(w as f32, h as f32, 1.0)),
            sel: Some((200.0, 150.0, 900.0, 560.0)),
            from: None,
            at: (520.0, 615.0),
            tool: Tool::Arrow,
            color: 0,
            marks: vec![
                Mark::Arrow((300.0, 480.0), (520.0, 300.0), COLORS[0]),
                Mark::Step((560.0, 280.0), 1, COLORS[0]),
                Mark::Step((700.0, 420.0), 2, COLORS[3]),
                Mark::Box((620.0, 360.0, 860.0, 480.0), COLORS[2]),
                Mark::Blur((230.0, 170.0, 420.0, 260.0)),
            ],
        };
        let save = |s: &Snap, name: &str| {
            let mut pm = s.canvas.as_ref().unwrap().pm.clone();
            for p in pm.data_mut().chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            pm.save_png(format!("{dir}\\{name}.png")).unwrap();
        };
        compose(&mut s);
        save(&s, "shot");
        s.sel = None;
        s.marks.clear();
        s.from = Some((300.0, 200.0));
        s.at = (700.0, 450.0);
        compose(&mut s);
        save(&s, "select");
        s.mode = Mode::Color;
        s.from = None;
        s.at = (330.0, 330.0);
        compose(&mut s);
        save(&s, "color");
        let (_, _, pw, ph, _) = {
            s.mode = Mode::Shot;
            s.sel = Some((200.0, 150.0, 900.0, 560.0));
            render(&mut s).unwrap()
        };
        assert_eq!((pw, ph), (700, 410));
    }

    #[test]
    fn marks_change_only_their_area() {
        let mut pm = Pixmap::new(40, 40).unwrap();
        for (i, p) in pm.data_mut().chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 40 * 6) as u8, 100, 200, 255]);
        }
        let before = pm.clone();
        pixelate(&mut pm, (0, 0, 20, 20), 10);
        let px = |pm: &Pixmap, x: usize, y: usize| pm.data()[(y * 40 + x) * 4..(y * 40 + x) * 4 + 4].to_vec();
        assert_eq!(px(&pm, 0, 0), px(&pm, 9, 9));
        assert_eq!(px(&pm, 30, 30), px(&before, 30, 30));
        shade(&mut pm, (20, 0, 40, 40), &[(30, 0, 40, 10)]);
        assert!(px(&pm, 25, 25)[1] < 100 && px(&pm, 35, 5) == px(&before, 35, 5));
    }
}
