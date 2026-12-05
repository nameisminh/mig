//! The idle island's eyes: style and color picked in the tray menu, a blink curve, and moods.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::draw::{Canvas, Rgb};
use crate::reg;

/// How long one blink takes, shut and open again.
pub const BLINK: Duration = Duration::from_millis(240);

pub const STYLES: usize = 4; // capsule, round, square, off
pub const COLORS: [Rgb; 5] = [[210, 232, 255], [255, 255, 255], [120, 230, 150], [255, 150, 200], [255, 205, 110]];

static STYLE: AtomicU32 = AtomicU32::new(0);
static COLOR: AtomicU32 = AtomicU32::new(0);

pub fn load() {
    STYLE.store(reg::get_dword(reg::SETTINGS, "EyeStyle").unwrap_or(0).min(STYLES as u32 - 1), Ordering::Relaxed);
    COLOR.store(reg::get_dword(reg::SETTINGS, "EyeColor").unwrap_or(0).min(COLORS.len() as u32 - 1), Ordering::Relaxed);
}

pub fn style() -> usize {
    STYLE.load(Ordering::Relaxed) as usize
}

pub fn color() -> usize {
    COLOR.load(Ordering::Relaxed) as usize
}

pub fn set_style(i: usize) {
    STYLE.store(i as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, "EyeStyle", i as u32);
}

pub fn set_color(i: usize) {
    COLOR.store(i as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, "EyeColor", i as u32);
}

/// Eyes turned off in the menu: the idle island shows only the clock.
pub fn off() -> bool {
    style() == STYLES - 1
}

pub fn style_names() -> [&'static str; STYLES] {
    use crate::i18n::tr;
    [tr("Capsule", "Viên nhộng"), tr("Round", "Tròn"), tr("Square", "Vuông"), tr("Off", "Tắt")]
}

pub fn color_names() -> [&'static str; 5] {
    use crate::i18n::tr;
    [tr("Ice blue", "Xanh băng"), tr("White", "Trắng"), tr("Green", "Xanh lá"), tr("Pink", "Hồng"), tr("Amber", "Vàng")]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mood {
    Normal,
    /// ^ ^ for a moment after an activity
    Happy,
    /// shut, with a small z: no input for a while, or late at night
    Sleep,
    /// half shut: battery low and not charging
    Tired,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eyes {
    /// where they look, -1..1 each way
    pub look: (f32, f32),
    /// 0 open .. 1 shut
    pub blink: f32,
    pub mood: Mood,
    /// glow green while plugged in
    pub charging: bool,
}

/// How shut the eyes are `p` (0..1) of the way through a blink: they close quickly and
/// open a little slower, eased at both ends, like a real blink.
pub fn blink_curve(p: f32) -> f32 {
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    if p <= 0.0 || p >= 1.0 {
        0.0
    } else if p < 0.38 {
        ease(p / 0.38)
    } else {
        1.0 - ease((p - 0.38) / 0.62)
    }
}

pub fn draw(c: &mut Canvas, e: Eyes, cx: f32, cy: f32, a: f32) {
    let col = COLORS[color()];
    let glow: Rgb = if e.charging { [120, 230, 150] } else { col };
    let style = style();
    for side in [-1.0f32, 1.0] {
        let ex = cx + side * 6.5 + e.look.0 * 2.5;
        let ey = cy + e.look.1 * 2.0;
        c.circle(ex, ey, 5.5, glow, a * if e.charging { 0.22 } else { 0.12 });
        match e.mood {
            Mood::Happy => {
                // ^ : two strokes meeting at the top
                let pts = [(ex - 4.0, ey + 2.0), (ex, ey - 2.5), (ex + 4.0, ey + 2.0), (ex + 4.0, ey + 4.2), (ex, ey - 0.2), (ex - 4.0, ey + 4.2)];
                c.poly(&pts, col, a);
            }
            Mood::Sleep => c.rrect(ex - 3.5, ey + 1.0, 7.0, 1.8, 0.9, col, a * 0.8),
            Mood::Normal | Mood::Tired => {
                let (w, full): (f32, f32) = match style {
                    1 => (7.0, 7.0),
                    2 => (6.5, 7.0),
                    _ => (5.2, 10.0),
                };
                let open = if e.mood == Mood::Tired { 0.45 } else { 1.0 };
                let h = (full * open * (1.0 - e.blink)).max(1.6);
                // a blink shuts from the top down a little more than from below
                let top = ey - full * open / 2.0 + (full * open - h) * 0.6;
                let r = match style {
                    2 => 1.8_f32.min(h / 2.0),
                    _ => (w / 2.0).min(h / 2.0),
                };
                c.rrect(ex - w / 2.0, top, w, h, r, col, a);
            }
        }
    }
    if e.mood == Mood::Sleep {
        c.text("z", cx + 13.0, cy - 5.0, 9.0, 0.0, 0.5, col, a * 0.7);
    }
}
