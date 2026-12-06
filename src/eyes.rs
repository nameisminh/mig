//! The island's eyes: style, color and speeds picked in the settings / tray menu, a blink
//! curve, and moods. They show in every collapsed pill (idle, music, call, timer).

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::draw::{BLACK, Canvas, Rgb};
use crate::reg;

pub const STYLES: usize = 5; // capsule, round, square, cat, off
pub const CAT: usize = 3;
pub const COLORS: [Rgb; 5] = [[210, 232, 255], [255, 255, 255], [120, 230, 150], [255, 150, 200], [255, 205, 110]];

static STYLE: AtomicU32 = AtomicU32::new(0);
static COLOR: AtomicU32 = AtomicU32::new(0);
/// 0 slow, 1 normal, 2 fast
static BLINK_SPEED: AtomicU32 = AtomicU32::new(1);
/// 0 rarely, 1 normal, 2 often
static BLINK_OFTEN: AtomicU32 = AtomicU32::new(1);
/// 0 slow, 1 normal, 2 fast
static FOLLOW: AtomicU32 = AtomicU32::new(1);

pub fn load() {
    // "EyeKind" replaced "EyeStyle" when Cat came in before Off: an old 3 meant Off, now 4
    let style = match reg::get_dword(reg::SETTINGS, "EyeKind") {
        Some(v) => v,
        None => {
            let v = match reg::get_dword(reg::SETTINGS, "EyeStyle").unwrap_or(0) {
                3 => 4,
                v => v,
            };
            reg::set_dword(reg::SETTINGS, "EyeKind", v.min(STYLES as u32 - 1));
            v
        }
    };
    STYLE.store(style.min(STYLES as u32 - 1), Ordering::Relaxed);
    COLOR.store(reg::get_dword(reg::SETTINGS, "EyeColor").unwrap_or(0).min(COLORS.len() as u32 - 1), Ordering::Relaxed);
    let three = |name: &str| reg::get_dword(reg::SETTINGS, name).unwrap_or(1).min(2);
    BLINK_SPEED.store(three("EyeBlinkSpeed"), Ordering::Relaxed);
    BLINK_OFTEN.store(three("EyeBlinkOften"), Ordering::Relaxed);
    FOLLOW.store(three("EyeFollow"), Ordering::Relaxed);
}

pub fn style() -> usize {
    STYLE.load(Ordering::Relaxed) as usize
}

pub fn color() -> usize {
    COLOR.load(Ordering::Relaxed) as usize
}

pub fn set_style(i: usize) {
    STYLE.store(i as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, "EyeKind", i as u32);
}

pub fn set_color(i: usize) {
    COLOR.store(i as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, "EyeColor", i as u32);
}

/// Which speed: 0 how fast a blink is, 1 how often they blink, 2 how fast they follow the cursor.
pub fn speed(which: usize) -> usize {
    [&BLINK_SPEED, &BLINK_OFTEN, &FOLLOW][which.min(2)].load(Ordering::Relaxed) as usize
}

pub fn set_speed(which: usize, v: usize) {
    let v = v.min(2);
    [&BLINK_SPEED, &BLINK_OFTEN, &FOLLOW][which.min(2)].store(v as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, ["EyeBlinkSpeed", "EyeBlinkOften", "EyeFollow"][which.min(2)], v as u32);
}

/// How long one blink takes, shut and open again.
pub fn blink_len() -> Duration {
    Duration::from_millis([380, 240, 150][speed(0)])
}

/// The wait before the next blink, from a random number: now and then a quick double blink.
pub fn blink_gap(rnd: u32) -> Duration {
    let (lo, span) = [(5000, 7000), (2500, 4000), (1200, 2300)][speed(1)];
    Duration::from_millis(if rnd % 5 == 0 { 320 } else { lo + (rnd % span) as u64 })
}

/// How quickly the eyes catch up with the cursor (per second).
pub fn follow_rate() -> f32 {
    [4.0, 12.0, 28.0][speed(2)]
}

/// Eyes turned off in the menu: the island shows only the clock.
pub fn off() -> bool {
    style() == STYLES - 1
}

pub fn style_names() -> [&'static str; STYLES] {
    use crate::i18n::tr;
    [tr("Capsule", "Nhộng"), tr("Round", "Tròn"), tr("Square", "Vuông"), tr("Cat", "Mèo"), tr("Off", "Tắt")]
}

/// The three choices of every speed row, `which` as in speed().
pub fn speed_names(which: usize) -> [&'static str; 3] {
    use crate::i18n::tr;
    match which {
        1 => [tr("Rarely", "Ít"), tr("Normal", "Vừa"), tr("Often", "Nhiều")],
        _ => [tr("Slow", "Chậm"), tr("Normal", "Vừa"), tr("Fast", "Nhanh")],
    }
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
    let col = crate::theme::eye_color(COLORS[color()]);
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
            Mood::Normal | Mood::Tired if style == CAT => cat_eye(c, e, ex, ey, side, col, a),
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

/// The almond outline of a cat eye, `h` tall: pointed corners, the outer corner (`side`) lifted.
fn almond(ex: f32, ey: f32, w: f32, h: f32, side: f32) -> Vec<(f32, f32)> {
    const N: usize = 12;
    let lift = 1.1;
    let at = |t: f32, up: f32| {
        let x = ex - w / 2.0 + w * t;
        // -1 inner corner .. 1 outer corner, so the outer one sits higher
        let tilt = (t - 0.5) * 2.0 * side;
        (x, ey - tilt * lift + up * (h / 2.0) * (std::f32::consts::PI * t).sin().max(0.0).powf(0.75))
    };
    let mut pts: Vec<(f32, f32)> = (0..=N).map(|i| at(i as f32 / N as f32, -1.0)).collect();
    pts.extend((0..=N).rev().map(|i| at(i as f32 / N as f32, 1.0)));
    pts
}

/// A cat eye: an almond in the eye color with a slit pupil that looks around inside it.
fn cat_eye(c: &mut Canvas, e: Eyes, ex: f32, ey: f32, side: f32, col: Rgb, a: f32) {
    let (w, full) = (9.0, 7.6);
    let open = if e.mood == Mood::Tired { 0.45 } else { 1.0 };
    let h = (full * open * (1.0 - e.blink)).max(1.2);
    // shutting from the top: the lower lid stays nearly where it is
    let cy = ey + (full * open - h) * 0.3;
    c.poly(&almond(ex, cy, w, h, side), col, a);
    if h > 2.6 {
        // the slit narrows when they look far to the side, like a real cat's
        let px = ex + e.look.0 * 1.6;
        let pw = 1.7 - e.look.0.abs() * 0.4;
        let ph = h * 0.86;
        c.rrect(px - pw / 2.0, cy - ph / 2.0 + e.look.1 * 0.6, pw, ph, pw / 2.0, BLACK, a * 0.92);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cat_almond_has_no_nan_corners() {
        for side in [-1.0, 1.0] {
            for h in [1.2, 4.0, 7.6] {
                let pts = almond(10.0, 10.0, 9.0, h, side);
                assert!(pts.iter().all(|p| p.0.is_finite() && p.1.is_finite()), "{pts:?}");
            }
        }
    }

    #[test]
    fn speeds_stay_in_range() {
        assert!(blink_gap(1) >= Duration::from_millis(320));
        assert_eq!(blink_gap(5), Duration::from_millis(320));
        assert!(follow_rate() > 0.0);
    }
}
