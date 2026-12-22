//! The widget cards' look and pictures: a tinted card, a gauge that sweeps in as its page opens,
//! a ring of rippling water, a clock face, and the sky's small drawings.

use super::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const GOLD: Rgb = [255, 200, 74];
const CLOUD: Rgb = [214, 224, 240];
const RAIN: Rgb = [96, 178, 255];

/// A card in its color: the color runs down from the top, and a hairline of light edges it.
pub(super) fn tile(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), col: Rgb, a: f32) {
    let r = 18.0_f32.min(h / 2.0);
    c.rrect(x, y, w, h, r, WHITE, a * 0.045);
    c.plate((x, y, w, h), r, col, a * 0.19, a * 0.035);
    c.stroke_vgrad(draw::rrect_path(x + 0.5, y + 0.5, w - 1.0, h - 1.0, r - 0.5), 1.0, y, WHITE, a * 0.17, y + h, WHITE, a * 0.04);
}

/// A light theme: dark words on a pale panel.
fn pale() -> bool {
    crate::theme::map(WHITE)[1] < 128
}

/// A card's color for words and icons: deeper on a light theme, where the bright one would fade away.
pub(super) fn ink(col: Rgb) -> Rgb {
    if pale() { mix_rgb(col, BLACK_INK, 0.45) } else { col }
}
const BLACK_INK: Rgb = [20, 24, 40];

/// How far the `i`th gauge of a page has swept in (0..1): it starts as its card rises.
pub(super) fn sweep(cx: &Ctx, i: usize) -> f32 {
    let p = ((cx.pop_t - 0.06 - 0.035 * i.min(6) as f32) / 0.55).clamp(0.0, 1.0);
    1.0 - (1.0 - p).powi(4)
}

/// A gauge: the whole ring dim, `k` of it lit, round-ended. It glides when its value changes.
pub(super) fn gauge(c: &mut Canvas, key: u64, (x, y, r, width): (f32, f32, f32, f32), k: f32, sweep: f32, col: Rgb, a: f32) {
    let k = glide(key, k.clamp(0.0, 1.0)).clamp(0.0, 1.0) * sweep;
    c.ring(x, y, r, width, WHITE, a * 0.10, 1.0);
    if k > 0.004 {
        c.ring(x, y, r, width, col, a, k);
    }
}

/// The part of the disc (x, y, r) under a wave `k` of the way up it, `phase` along.
fn water(x: f32, y: f32, r: f32, k: f32, phase: f32, amp: f32) -> Vec<(f32, f32)> {
    const N: usize = 36;
    let level = y + r * (1.0 - 2.0 * k);
    let at = |i: usize| {
        let dx = r * (2.0 * i as f32 / N as f32 - 1.0);
        (dx, (r * r - dx * dx).max(0.0).sqrt())
    };
    let mut pts: Vec<(f32, f32)> = (0..=N)
        .map(|i| {
            let (dx, s) = at(i);
            (x + dx, (level + amp * (dx / r * PI * 1.3 + phase).sin()).clamp(y - s, y + s))
        })
        .collect();
    pts.extend((0..=N).rev().map(|i| {
        let (dx, s) = at(i);
        (x + dx, y + s)
    }));
    pts
}

/// Water in a round glass, `k` full, two waves rolling over it as `t` (s) goes on.
pub(super) fn glass(c: &mut Canvas, (x, y, r): (f32, f32, f32), k: f32, t: f32, col: Rgb, a: f32) {
    c.circle(x, y, r, col, a * 0.10);
    if k < 0.01 {
        return;
    }
    let amp = r * 0.07 * (4.0 * k * (1.0 - k)).clamp(0.0, 1.0).sqrt();
    c.poly(&water(x, y, r, k, t * 1.7 + 2.0, amp), col, a * 0.35);
    c.poly(&water(x, y, r, k, t * 2.3, amp), col, a * 0.60);
}

/// A clock face showing `h`:`m`, and `s` seconds on a thin orange hand.
pub(super) fn dial(c: &mut Canvas, (x, y, r): (f32, f32, f32), (h, m, s): (f32, f32, f32), a: f32) {
    let on = |turn: f32, d: f32| {
        let t = turn * TAU - FRAC_PI_2;
        (x + d * t.cos(), y + d * t.sin())
    };
    c.circle(x, y, r, WHITE, a * 0.09);
    for i in 0..12 {
        let (t, big) = (i as f32 / 12.0, i % 3 == 0);
        let (p, q) = (on(t, r * if big { 0.78 } else { 0.84 }), on(t, r * 0.91));
        c.line(p.0, p.1, q.0, q.1, if big { 1.8 } else { 1.1 }, WHITE, a * if big { 0.85 } else { 0.4 });
    }
    let hand = |c: &mut Canvas, turn: f32, back: f32, len: f32, w: f32, col: Rgb| {
        let (p, q) = (on(turn + 0.5, r * back), on(turn, r * len));
        c.line(p.0, p.1, q.0, q.1, w, col, a);
    };
    hand(c, (h % 12.0 + m / 60.0) / 12.0, 0.0, 0.48, 3.2, WHITE);
    hand(c, (m + s / 60.0) / 60.0, 0.0, 0.70, 2.4, WHITE);
    hand(c, s / 60.0, 0.16, 0.78, 1.1, crate::TIMER_FOCUS);
    c.circle(x, y, 2.6, crate::TIMER_FOCUS, a);
}

/// What the sky looks like, from a WMO weather code.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sky { Clear, Partly, Cloudy, Rain, Snow, Storm }

fn sky(code: u32) -> Sky {
    match code {
        0 => Sky::Clear,
        1 | 2 => Sky::Partly,
        71..=77 | 85 | 86 => Sky::Snow,
        95.. => Sky::Storm,
        51..=67 | 80..=82 => Sky::Rain,
        _ => Sky::Cloudy,
    }
}

/// The color a card about this weather takes.
pub(super) fn sky_color(code: u32, day: bool) -> Rgb {
    match (sky(code), day) {
        (Sky::Clear | Sky::Partly, true) => [255, 176, 72],
        (Sky::Clear | Sky::Partly, false) => [118, 122, 235],
        (Sky::Cloudy, _) => [140, 166, 205],
        (Sky::Snow, _) => [170, 210, 255],
        _ => [72, 140, 235],
    }
}

fn cloud(c: &mut Canvas, x: f32, y: f32, r: f32, a: f32) {
    // one outline, so the parts do not show through each other
    let ball = |cx: f32, cy: f32, q: f32, from: f32, to: f32| (0..=14).map(move |i| {
        let t = from + (to - from) * i as f32 / 14.0;
        (cx + q * t.cos(), cy + q * t.sin())
    });
    let mut p: Vec<(f32, f32)> = ball(x - r * 0.52, y + r * 0.22, r * 0.36, FRAC_PI_2, PI * 1.45).collect();
    p.extend(ball(x - r * 0.08, y - r * 0.12, r * 0.50, PI * 1.08, PI * 1.86));
    p.extend(ball(x + r * 0.52, y + r * 0.18, r * 0.40, -PI * 0.55, FRAC_PI_2));
    c.poly(&p, if pale() { [142, 162, 196] } else { CLOUD }, a);
}

/// The weather as a small colored drawing, about `r` around (x, y). `turn`: 0..1, how far its
/// parts have come in (the rays open out, the drops fall into place).
pub(super) fn sky_icon(c: &mut Canvas, code: u32, day: bool, (x, y, r): (f32, f32, f32), turn: f32, a: f32) {
    let k = sky(code);
    let light = |c: &mut Canvas, x: f32, y: f32, r: f32| {
        if day {
            c.circle(x, y, r * 0.85, GOLD, a * 0.16);
            for i in 0..8 {
                let t = i as f32 / 8.0 * TAU + (1.0 - turn) * 1.2;
                let (p, q) = (r * 0.68, r * (0.68 + 0.24 * turn));
                c.line(x + p * t.cos(), y + p * t.sin(), x + q * t.cos(), y + q * t.sin(), (r * 0.12).max(1.0), GOLD, a * turn);
            }
            c.circle(x, y, r * 0.48, GOLD, a);
        } else {
            // a crescent: the disc's right side, its inner edge a wider circle
            let n = 16;
            let q = r * 0.66;
            let mut p: Vec<(f32, f32)> = (0..=n).map(|i| { let t = -2.2 + 4.0 * i as f32 / n as f32; (x + q * t.cos(), y + q * t.sin()) }).collect();
            let (s, e) = (p[0], p[n]);
            let (mx, my) = ((s.0 + e.0) / 2.0 + q * 0.42, (s.1 + e.1) / 2.0 - q * 0.10);
            p.extend((1..n).map(|i| {
                let t = i as f32 / n as f32;
                let u = 1.0 - t;
                (u * u * e.0 + 2.0 * u * t * mx + t * t * s.0, u * u * e.1 + 2.0 * u * t * my + t * t * s.1)
            }));
            c.poly(&p, [255, 226, 150], a);
        }
    };
    match k {
        Sky::Clear => light(c, x, y, r),
        Sky::Partly => {
            light(c, x + r * 0.32, y - r * 0.30, r * 0.78);
            cloud(c, x - r * 0.12, y + r * 0.22, r * 0.88, a);
        }
        Sky::Cloudy => cloud(c, x, y, r, a),
        _ => {
            cloud(c, x, y - r * 0.25, r * 0.92, a);
            let top = y + r * 0.42 - (1.0 - turn) * r * 0.3;
            match k {
                Sky::Snow => for i in 0..3 {
                    c.circle(x + (i as f32 - 1.0) * r * 0.42, top + r * if i == 1 { 0.34 } else { 0.12 }, r * 0.10, WHITE, a * turn);
                },
                Sky::Storm => c.poly(&[(x + r * 0.14, y - r * 0.02), (x - r * 0.26, top + r * 0.18), (x, top + r * 0.18), (x - r * 0.12, top + r * 0.62), (x + r * 0.30, top + r * 0.02), (x + r * 0.04, top + r * 0.02)], GOLD, a * turn),
                _ => for i in 0..3 {
                    let dx = x + (i as f32 - 1.0) * r * 0.42;
                    c.line(dx + r * 0.07, top, dx - r * 0.07, top + r * 0.34, (r * 0.12).max(1.0), RAIN, a * turn);
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_stays_in_its_glass() {
        for k in [0.0, 0.05, 0.5, 0.97, 1.0] {
            for (px, py) in water(50.0, 40.0, 20.0, k, 1.3, 2.0) {
                assert!((px - 50.0).hypot(py - 40.0) < 20.01, "{px} {py} at {k}");
            }
        }
        // half full: the wave rolls around the middle
        assert!(water(0.0, 0.0, 20.0, 0.5, 0.0, 1.0)[18].1.abs() < 1.01);
    }

    #[test]
    fn weather_codes() {
        assert_eq!([0, 2, 3, 45, 61, 75, 81, 86, 95, 99].map(sky), [Sky::Clear, Sky::Partly, Sky::Cloudy, Sky::Cloudy, Sky::Rain, Sky::Snow, Sky::Rain, Sky::Snow, Sky::Storm, Sky::Storm]);
    }
}
