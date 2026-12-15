//! The island's eyes: style, color and speeds picked in the settings / tray menu, a blink
//! curve, and moods. They show in every collapsed pill (idle, music, call, timer).

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use crate::draw::{BLACK, Canvas, Rgb};
use crate::reg;

pub const STYLES: usize = 10;
pub const CAT: usize = 3;
// EyeKind is persistent. Keep Off at its original index, last only in the UI.
pub const OFF: usize = 4;
const HEART: usize = 5;
const SPARK: usize = 6;
const SMILE: usize = 7;
const ROBOT: usize = 8;
pub const DESIGN: usize = 9;
pub const ORDER: [usize; STYLES] = [0, 1, 2, CAT, HEART, SPARK, SMILE, ROBOT, DESIGN, OFF];
const DEFAULT_SHAPE: u32 = u32::from_be_bytes([55, 70, 40, 50]);
static SHAPE: AtomicU32 = AtomicU32::new(DEFAULT_SHAPE);
pub const COLORS: [Rgb; 5] = [[210, 232, 255], [255, 255, 255], [120, 230, 150], [255, 150, 200], [255, 205, 110]];

static STYLE: AtomicU32 = AtomicU32::new(0);
static COLOR: AtomicU32 = AtomicU32::new(0);
pub const CUSTOM: usize = COLORS.len();
static CUSTOM_RGB: AtomicU32 = AtomicU32::new(0xA88AFF);
static BOUNCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// 0 slow, 1 normal, 2 fast
static BLINK_SPEED: AtomicU32 = AtomicU32::new(1);
/// 0 rarely, 1 normal, 2 often, 3 never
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
            let v = v.min(OFF as u32);
            reg::set_dword(reg::SETTINGS, "EyeKind", v);
            v
        }
    };
    STYLE.store(if style < STYLES as u32 { style } else { OFF as u32 }, Ordering::Relaxed);
    SHAPE.store(reg::get_dword(reg::SETTINGS, "EyeShape").unwrap_or(DEFAULT_SHAPE), Ordering::Relaxed);
    COLOR.store(reg::get_dword(reg::SETTINGS, "EyeColor").unwrap_or(0).min(CUSTOM as u32), Ordering::Relaxed);
    CUSTOM_RGB.store(reg::get_dword(reg::SETTINGS, "EyeCustomRGB").unwrap_or(0xA88AFF), Ordering::Relaxed);
    BOUNCE.store(reg::get_bool("EyeBounce", true), Ordering::Relaxed);
    let three = |name: &str| reg::get_dword(reg::SETTINGS, name).unwrap_or(1).min(2);
    BLINK_SPEED.store(three("EyeBlinkSpeed"), Ordering::Relaxed);
    BLINK_OFTEN.store(reg::get_dword(reg::SETTINGS, "EyeBlinkOften").unwrap_or(1).min(3), Ordering::Relaxed);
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
    let i = i.min(CUSTOM);
    COLOR.store(i as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, "EyeColor", i as u32);
}

pub fn rgb(i: usize) -> Rgb {
    COLORS.get(i).copied().unwrap_or_else(|| {
        let [_, r, g, b] = CUSTOM_RGB.load(Ordering::Relaxed).to_be_bytes();
        [r, g, b]
    })
}

pub fn tune(channel: usize, v: f32) {
    let mut col = rgb(CUSTOM);
    col[channel] = (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let [r, g, b] = col;
    let packed = u32::from_be_bytes([0, r, g, b]);
    CUSTOM_RGB.store(packed, Ordering::Relaxed);
    if color() != CUSTOM {
        set_color(CUSTOM);
    }
}

/// Save once on release instead of rewriting settings for every pointer movement.
pub fn save_custom() {
    reg::set_dword(reg::SETTINGS, "EyeCustomRGB", CUSTOM_RGB.load(Ordering::Relaxed));
}

/// Width, height, corner rounding and spacing as four percentages.
pub fn shape() -> [u8; 4] {
    SHAPE.load(Ordering::Relaxed).to_be_bytes().map(|n| n.min(100))
}

pub fn tune_shape(i: usize, v: f32) {
    let mut values = shape();
    values[i] = (v.clamp(0.0, 1.0) * 100.0).round() as u8;
    SHAPE.store(u32::from_be_bytes(values), Ordering::Relaxed);
}

pub fn save_shape() {
    reg::set_dword(reg::SETTINGS, "EyeShape", SHAPE.load(Ordering::Relaxed));
}

fn geometry(values: [u8; 4]) -> (f32, f32, f32, f32) {
    let [w, h, round, gap] = values.map(|n| n.min(100) as f32 / 100.0);
    let width = 2.0 + w * 7.0;
    let height = 3.0 + h * 9.0;
    // Keep both eyes inside the smallest music slot, including a full sideways glance.
    let min = (width / 2.0 + 1.0).max(3.5);
    let offset = min + ((12.0 - width / 2.0).min(8.5) - min) * gap;
    (width, height, round * width.min(height) * 0.5, offset)
}

pub fn bounce() -> bool {
    BOUNCE.load(Ordering::Relaxed)
}

pub fn set_bounce(on: bool) {
    BOUNCE.store(on, Ordering::Relaxed);
    reg::set_bool("EyeBounce", on);
}

pub fn blinking() -> bool {
    speed(1) != 3
}

/// Which speed: 0 how fast a blink is, 1 how often they blink, 2 how fast they follow the cursor.
pub fn speed(which: usize) -> usize {
    [&BLINK_SPEED, &BLINK_OFTEN, &FOLLOW][which.min(2)].load(Ordering::Relaxed) as usize
}

pub fn set_speed(which: usize, v: usize) {
    let v = v.min(if which == 1 { 3 } else { 2 });
    [&BLINK_SPEED, &BLINK_OFTEN, &FOLLOW][which.min(2)].store(v as u32, Ordering::Relaxed);
    reg::set_dword(reg::SETTINGS, ["EyeBlinkSpeed", "EyeBlinkOften", "EyeFollow"][which.min(2)], v as u32);
}

/// How long one blink takes, shut and open again.
pub fn blink_len() -> Duration {
    Duration::from_millis([380, 240, 150][speed(0)])
}

/// The wait before the next blink, from a random number: now and then a quick double blink.
pub fn blink_gap(rnd: u32) -> Duration {
    let (lo, span) = [(5000, 7000), (2500, 4000), (1200, 2300)][speed(1).min(2)];
    Duration::from_millis(if rnd % 5 == 0 { 320 } else { lo + (rnd % span) as u64 })
}

/// How quickly the eyes catch up with the cursor (per second).
pub fn follow_rate() -> f32 {
    [4.0, 12.0, 28.0][speed(2)]
}

/// Eyes turned off in the menu: the island shows only the clock.
pub fn off() -> bool {
    style() == OFF
}

pub fn style_names() -> [&'static str; STYLES] {
    use crate::i18n::tr;
    [tr("Capsule", "Nhộng"), tr("Round", "Tròn"), tr("Square", "Vuông"), tr("Cat", "Mèo"), tr("Off", "Tắt"),
     tr("Heart", "Tim"), tr("Spark", "Sao"), tr("Smile", "Cười"), tr("Robot", "Robot"), tr("Custom", "Tự tạo")]
}

pub fn color_names() -> [&'static str; CUSTOM + 1] {
    use crate::i18n::tr;
    [tr("Ice blue", "Xanh băng"), tr("White", "Trắng"), tr("Green", "Xanh lá"), tr("Pink", "Hồng"), tr("Amber", "Vàng"), tr("Custom", "Tùy chỉnh")]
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
    /// ^ ^ and a little hand waving hello: at start, when you come back, when the cursor drops by
    Wave,
    /// one eye shut in a ^: something went well (a screenshot, copied text)
    Wink,
    /// beating hearts: a to-do ticked off
    Love,
}

impl Mood {
    /// Moods that move on their own (the hand waves, the hearts beat): the frame loop keeps going.
    pub fn moving(self) -> bool {
        matches!(self, Mood::Wave | Mood::Love)
    }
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
    /// seconds since the mood began (the wave and the heartbeat run on it)
    pub t: f32,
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
    if crate::studio::get("EyeMode")==1 {
        c.gradient_pair(cx,cy,|c,warm|pair(c,e,cx,cy,a,style(),color(),true,warm));
    } else {pair(c,e,cx,cy,a,style(),color(),true,false);}

}

/// The eyes in a given style and color (the settings preview shows a choice before it is made).
pub fn draw_as(c: &mut Canvas, e: Eyes, cx: f32, cy: f32, a: f32, style: usize, color: usize) {
    pair(c,e,cx,cy,a,style,color,false,false);
}

fn pair(c: &mut Canvas,e:Eyes,cx:f32,cy:f32,a:f32,style:usize,color:usize,live:bool,warm:bool) {
    if style == OFF { return; }
    let col = crate::theme::eye_color(rgb(color));
    for side in [-1.0f32, 1.0] {
    let (style,raw,values)=if live {crate::studio::side((side>0.) as usize,style,rgb(color))} else {(style,rgb(color),shape())};
    if style==OFF {continue}
    let col=crate::theme::eye_color(if warm {[255,125,204]} else {raw});
    let glow: Rgb = if e.charging { [120, 230, 150] } else { col };
    let design = style == DESIGN && matches!(e.mood, Mood::Normal | Mood::Tired);
    let (width, height, radius, offset) = if design { geometry(values) } else { (5.2, 10.0, 2.6, 6.5) };
        let ex = cx + side * offset + e.look.0 * 2.5;
        let ey = cy + e.look.1 * 2.0;
        c.circle(ex, ey, 5.5, glow, a * if e.charging { 0.22 } else { 0.12 });
        // what this eye does: a wink shuts only the right one, a wave smiles with both
        let mood = match e.mood {
            Mood::Wink if side > 0.0 => Mood::Happy,
            Mood::Wink => Mood::Normal,
            Mood::Wave => Mood::Happy,
            m => m,
        };
        match mood {
            Mood::Love => {
                // a heart that beats: a quick double thump, then rest
                let beat = (e.t * 2.2).fract();
                let k = 1.0 + 0.16 * ((beat * std::f32::consts::TAU * 2.0).sin().max(0.0)) * (beat < 0.5) as u8 as f32;
                c.poly(&heart(ex, ey, 0.30 * k), [255, 95, 130], a);
            }
            Mood::Wave | Mood::Wink => {}
            Mood::Happy => {
                // ^ : two strokes meeting at the top
                let pts = [(ex - 4.0, ey + 2.0), (ex, ey - 2.5), (ex + 4.0, ey + 2.0), (ex + 4.0, ey + 4.2), (ex, ey - 0.2), (ex - 4.0, ey + 4.2)];
                c.poly(&pts, col, a);
            }
            Mood::Sleep => c.rrect(ex - 3.5, ey + 1.0, 7.0, 1.8, 0.9, col, a * 0.8),
            Mood::Normal | Mood::Tired if style == CAT => cat_eye(c, Eyes { mood, ..e }, ex, ey, side, col, a),
            Mood::Normal | Mood::Tired if matches!(style, HEART | SPARK | SMILE | ROBOT) => {
                let open = (1.0 - e.blink) * if mood == Mood::Tired { 0.45 } else { 1.0 };
                let y = ey + (1.0 - open) * 0.8;
                if open < 0.16 {
                    c.rrect(ex - 4.0, y - 0.8, 8.0, 1.6, 0.8, col, a);
                } else if style == HEART {
                    let mut pts = heart(ex, y, 0.30);
                    for p in &mut pts { p.1 = y + (p.1 - y) * open; }
                    c.poly(&pts, col, a);
                } else if style == SPARK {
                    let pts = [(0.0, -6.0), (1.6, -1.7), (5.2, 0.0), (1.6, 1.7),
                               (0.0, 6.0), (-1.6, 1.7), (-5.2, 0.0), (-1.6, -1.7)];
                    c.poly(&pts.map(|(dx, dy)| (ex + dx, y + dy * open)), col, a);
                } else if style == SMILE {
                    let pts: [_; 13] = std::array::from_fn(|i| {
                        let t = i as f32 / 6.0 - 1.0;
                        (ex + t * 4.1, y + (t * t * 4.4 - 2.0) * open)
                    });
                    c.polyline(&pts, 2.1, col, a);
                } else {
                    let h = (7.6 * open).max(1.6);
                    c.rrect(ex - 4.8, y - h * 0.5, 9.6, h, 2.0, col, a);
                    if h > 3.8 {
                        c.rrect(ex - 3.0, y - h * 0.26, 6.0, h * 0.52, 0.8, BLACK, a);
                        c.circle(ex + e.look.0 * 1.8, y, 1.0, col, a);
                    }
                }
            }
            Mood::Normal | Mood::Tired => {
                let (w, full): (f32, f32) = match style {
                    1 => (7.0, 7.0),
                    2 => (6.5, 7.0),
                    _ => (width, height),
                };
                let open = if mood == Mood::Tired { 0.45 } else { 1.0 };
                let h = (full * open * (1.0 - e.blink)).max(1.6);
                // a blink shuts from the top down a little more than from below
                let top = ey - full * open / 2.0 + (full * open - h) * 0.6;
                let r = match style {
                    2 => 1.8_f32.min(h / 2.0),
                    DESIGN => radius.min(h * 0.5),
                    _ => (w / 2.0).min(h / 2.0),
                };
                c.rrect(ex - w / 2.0, top, w, h, r, col, a);
            }
        }
    }
    if e.mood == Mood::Sleep {
        c.text("z", cx + 13.0, cy - 5.0, 9.0, 0.0, 0.5, col, a * 0.7);
    }
    if e.mood == Mood::Wave {
        hand(c, cx + 18.5, cy + 1.0, e.t, col, a);
    }
}

/// A heart around (x, y), about 30 * `s` wide (the classic curve, point down).
fn heart(x: f32, y: f32, s: f32) -> Vec<(f32, f32)> {
    (0..28)
        .map(|i| {
            let t = i as f32 / 28.0 * std::f32::consts::TAU;
            let hx = 16.0 * t.sin().powi(3);
            let hy = 13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            (x + hx * s, y - hy * s - 1.0 * s)
        })
        .collect()
}

/// A small open hand waving from the wrist at (x, y): it swings back and forth a few times,
/// quick at first and settling, like a real wave.
fn hand(c: &mut Canvas, x: f32, y: f32, t: f32, col: Rgb, a: f32) {
    // pop in, then wave about 2.5 times a second, the swing fading over two seconds
    let grow = (t / 0.18).min(1.0);
    let fade = (1.0 - (t - 1.6).max(0.0) / 0.5).clamp(0.0, 1.0);
    let swing = (t * 15.0).sin() * 0.42 * (1.0 - (t / 2.6).min(1.0) * 0.5);
    let a = a * fade;
    if a <= 0.01 {
        return;
    }
    open_hand(c, x, y, swing, 0.85 + 0.15 * grow, 1.0, col, a);
}

/// The open hand itself, its wrist at (x, y), turned by `swing` (radians), `s` its size and
/// `flip` -1 for a left hand (the thumb on the other side).
#[allow(clippy::too_many_arguments)]
fn open_hand(c: &mut Canvas, x: f32, y: f32, swing: f32, s: f32, flip: f32, col: Rgb, a: f32) {
    let (sn, cs) = swing.sin_cos();
    // a point given relative to the wrist (y up is negative), turned by the swing
    let p = |dx: f32, dy: f32| {
        let dx = dx * flip;
        (x + (dx * cs - dy * sn) * s, y + (dx * sn + dy * cs) * s)
    };
    let palm = p(0.0, -3.4);
    c.circle(palm.0, palm.1, 2.9 * s, col, a);
    // four fingers fanning up, the middle ones longest, and a thumb out to the side
    for (fx, len, tilt) in [(-2.0, 3.6, -0.22), (-0.7, 4.4, -0.07), (0.7, 4.4, 0.07), (2.0, 3.6, 0.22)] {
        let base = (fx, -4.6);
        let tip = (fx + tilt * len, -4.6 - len);
        capsule(c, p(base.0, base.1), p(tip.0, tip.1), 0.78 * s, col, a);
    }
    capsule(c, p(-2.4, -2.6), p(-4.6, -4.3), 0.8 * s, col, a);
    // the wrist
    capsule(c, p(0.0, -1.0), p(0.0, 0.6), 1.5 * s, col, a);
}

/// A stroke with round ends from p to q, `r` thick on each side.
fn capsule(c: &mut Canvas, p: (f32, f32), q: (f32, f32), r: f32, col: Rgb, a: f32) {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let len = (dx * dx + dy * dy).sqrt().max(0.001);
    let (nx, ny) = (-dy / len * r, dx / len * r);
    c.poly(&[(p.0 + nx, p.1 + ny), (q.0 + nx, q.1 + ny), (q.0 - nx, q.1 - ny), (p.0 - nx, p.1 - ny)], col, a);
    c.circle(p.0, p.1, r, col, a);
    c.circle(q.0, q.1, r, col, a);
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
    fn custom_geometry_fits_and_never_overlaps() {
        for w in 0..=100 {
            for gap in [0, 50, 100] {
                for height in [0, 100] {
                    let (width, h, radius, offset) = geometry([w, height, 100, gap]);
                    assert!(offset + width * 0.5 <= 12.001);
                    assert!(2.0 * offset - width >= 1.999);
                    assert!(radius <= width.min(h) * 0.5);
                }
            }
        }
    }

    #[test]
    fn every_style_draws_during_a_blink_except_legacy_off() {
        let mut order = ORDER;
        order.sort_unstable();
        assert_eq!(order, std::array::from_fn(|i| i));
        let mut canvas = Canvas::new(40.0, 20.0, 2.0);
        for style in ORDER {
            for blink in [0.0, 0.5, 1.0] {
                canvas.pm.fill(tiny_skia::Color::TRANSPARENT);
                let e = Eyes { look: (1.0, 0.5), blink, mood: Mood::Normal, charging: false, t: 0.0 };
                draw_as(&mut canvas, e, 20.0, 10.0, 1.0, style, CUSTOM);
                assert_eq!(canvas.pm.pixels().iter().any(|p| p.alpha() > 120), style != 4, "{style} {blink}");
            }
        }
    }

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
    fn heart_and_hand_shapes_are_finite() {
        assert!(heart(10.0, 10.0, 0.3).iter().all(|p| p.0.is_finite() && p.1.is_finite()));
        // the heart is about as wide as an eye
        let xs: Vec<f32> = heart(0.0, 0.0, 0.3).iter().map(|p| p.0).collect();
        let w = xs.iter().cloned().fold(f32::MIN, f32::max) - xs.iter().cloned().fold(f32::MAX, f32::min);
        assert!((8.0..11.0).contains(&w), "{w}");
        assert!(Mood::Wave.moving() && Mood::Love.moving() && !Mood::Wink.moving());
    }

    #[test]
    fn speeds_stay_in_range() {
        assert!(blink_gap(1) >= Duration::from_millis(320));
        assert_eq!(blink_gap(5), Duration::from_millis(320));
        assert!(follow_rate() > 0.0);
    }
}

/// The napping island's size.
pub fn nap_size() -> (f32, f32) {
    (40.0, 20.0)
}

/// The napping island (a small pill at the top edge, `x`..`x + w`, `y`..`y + h`): its two eyes.
pub fn draw_nap(c: &mut Canvas, e: Eyes, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let col = crate::theme::eye_color(rgb(color()));
    let mx = x + w / 2.0;
    let my = y + h / 2.0 - 1.0;
    if !off() {
        match e.mood {
            Mood::Normal | Mood::Tired if style() >= HEART || style() == CAT || crate::studio::get("EyeMode")!=0 || crate::studio::get("EyeLeft")!=0 || crate::studio::get("EyeRight")!=0 => draw(c, e, mx, my, a),
            Mood::Normal | Mood::Tired => {
                for side in [-1.0f32, 1.0] {
                    let ex = mx + side * 5.5 + e.look.0 * 1.5;
                    let ey = my + e.look.1 * 1.0;
                    let full = if e.mood == Mood::Tired { 4.6 } else { 8.0 };
                    let ew = 4.4;
                    let eh = (full * (1.0 - e.blink)).max(1.4);
                    let top = ey - full / 2.0 + (full - eh) * 0.6;
                    c.rrect(ex - ew / 2.0, top, ew, eh, (ew / 2.0).min(eh / 2.0), col, a);
                }
            }
            Mood::Sleep => {
                for side in [-1.0f32, 1.0] {
                    let ex = mx + side * 5.5;
                    let pts: Vec<(f32, f32)> = (0..=8)
                        .map(|i| {
                            let t = i as f32 / 8.0;
                            (ex - 2.4 + 4.8 * t, my + 0.5 + (t * std::f32::consts::PI).sin() * 1.2)
                        })
                        .collect();
                    c.polyline(&pts, 1.3, col, a * 0.85);
                }
            }
            // a wave or a wink: as on the island, its own hand comes with it
            _ => draw(c, e, mx, my, a),
        }
    }
}
