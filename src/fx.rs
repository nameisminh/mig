//! Music effects (Settings → Music → Effect): drawn over the island while a song plays, in
//! the album's color or the theme's. They all follow how loud it plays (`level`, 0..1) and
//! a beat guess (`beat`, 1 on a beat, fading), and run at 30 fps.

use tiny_skia::Path;

use crate::draw::{self, Canvas, Rgb, WHITE};
use crate::i18n::tr;

pub const COUNT: usize = 8;

pub fn names() -> [&'static str; COUNT] {
    [
        tr("None", "Không"),
        tr("Neon rim", "Viền neon"),
        tr("Breathing glow", "Nhịp thở"),
        tr("EQ bars", "Cột EQ"),
        tr("Aurora", "Cực quang"),
        tr("Sparkles", "Lấp lánh"),
        tr("Heartbeat", "Nhịp tim"),
        tr("Marquee lights", "Đèn chạy"),
    ]
}

/// One frame of the effect.
pub struct Frame<'a> {
    /// the island's outline (for the rims), and its box and corner radius
    pub body: Option<&'a Path>,
    pub rect: (f32, f32, f32, f32),
    pub r: f32,
    /// the edge the music sits on (y) and which way is out of the island (1 down, -1 up)
    pub edge: f32,
    pub dir: f32,
    pub color: Rgb,
    pub t: f32,
    pub level: f32,
    pub beat: f32,
    pub a: f32,
}

/// A color turned around the color wheel by a third (for a second aurora curtain).
fn shift(c: Rgb) -> Rgb {
    [c[2], c[0], c[1]]
}

fn lighten(c: Rgb, t: f32) -> Rgb {
    let m = |x: u8| (x as f32 + (255.0 - x as f32) * t) as u8;
    [m(c[0]), m(c[1]), m(c[2])]
}

pub fn draw(c: &mut Canvas, fx: usize, f: &Frame) {
    let (x, y, w, h) = f.rect;
    let (col, a, t, lv) = (f.color, f.a, f.t, f.level.clamp(0.0, 1.0));
    let rim = |c: &mut Canvas, width: f32, alpha: f32| {
        if let Some(p) = f.body {
            c.stroke(p, width, col, alpha);
        }
    };
    // the inner band along the music's edge, `depth` deep
    let inner = |depth: f32| if f.dir > 0.0 { (f.edge - depth, f.edge) } else { (f.edge, f.edge + depth) };
    match fx {
        1 => {
            // neon rim: a bright line round the island with a halo, brighter when it's loud
            let k = 0.55 + 0.45 * lv;
            for (width, alpha) in [(9.0, 0.05), (5.0, 0.12), (2.6, 0.30), (1.2, 0.95)] {
                rim(c, width * (0.8 + 0.4 * lv), alpha * k * a);
            }
        }
        2 => {
            // breathing: a soft glow rising from the music's edge, slowly in and out
            let b = 0.5 + 0.5 * (t * 1.9).sin();
            let deep = (h * 0.55).min(70.0);
            let (y0, y1) = inner(deep);
            let (from, to) = if f.dir > 0.0 { (y0, y1) } else { (y1, y0) };
            let alpha = (0.12 + 0.30 * b) * (0.6 + 0.6 * lv) * a;
            c.fill_vgrad(draw::rrect_path(x, y0, w, y1 - y0, f.r.min((y1 - y0) / 2.0)), from, col, 0.0, to, col, alpha.min(0.6));
            rim(c, 1.4, (0.15 + 0.35 * b) * a);
        }
        3 => {
            // EQ bars standing on the music's edge
            let pad = f.r.max(10.0);
            let n = ((w - 2.0 * pad) / 7.0).floor().max(4.0) as usize;
            let gap = (w - 2.0 * pad) / n as f32;
            let tall = (h * 0.32).min(16.0);
            for i in 0..n {
                let fi = i as f32;
                let wob = 0.5 + 0.5 * (fi * 1.7 + t * (4.0 + (i % 3) as f32 * 1.3)).sin() * (fi * 0.63 + t * 2.9).cos();
                let bh = 2.0 + tall * (0.25 + 0.75 * lv) * wob;
                let bx = x + pad + fi * gap + gap / 2.0 - 1.6;
                let by = if f.dir > 0.0 { f.edge - 3.0 - bh } else { f.edge + 3.0 };
                c.rrect(bx, by, 3.2, bh, 1.6, col, a * 0.7);
            }
        }
        4 => {
            // aurora: two curtains swaying along the music's edge
            let deep = (h * 0.6).min(60.0);
            for (k, cc) in [(0.0, col), (2.1, shift(col))] {
                let mut pts = Vec::new();
                let n = 40;
                for j in 0..=n {
                    let u = j as f32 / n as f32;
                    let px = x + f.r + u * (w - 2.0 * f.r);
                    let s = 0.55 + 0.25 * (u * 6.0 + t * 0.9 + k).sin() + 0.2 * (u * 13.0 - t * 1.4 + k).sin();
                    pts.push((px, f.edge - f.dir * deep * s * (0.6 + 0.5 * lv)));
                }
                pts.push((x + w - f.r, f.edge));
                pts.push((x + f.r, f.edge));
                let (y0, y1) = inner(deep);
                let (from, to) = if f.dir > 0.0 { (y0, y1) } else { (y1, y0) };
                c.fill_vgrad(draw::poly_path(&pts), from, cc, 0.0, to, cc, 0.35 * a);
            }
        }
        5 => {
            // sparkles: little four-point stars twinkling here and there
            let mut s: u32 = 9;
            let mut rnd = || {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (s >> 8) as f32 / (1u32 << 24) as f32
            };
            let n = ((w * h) / 1400.0).clamp(6.0, 22.0) as usize;
            for _ in 0..n {
                let (u, v, ph, sp) = (rnd(), rnd(), rnd() * 6.28, 0.8 + rnd() * 1.6);
                let tw = ((t * sp + ph).sin().max(0.0)).powi(4) * (0.5 + 0.5 * lv + 0.3);
                if tw < 0.03 {
                    continue;
                }
                let px = x + f.r * 0.6 + u * (w - 1.2 * f.r);
                let py = y + 6.0 + v * (h - 12.0);
                let sz = 2.0 + 3.5 * tw;
                let lc = lighten(col, 0.5);
                c.rrect(px - sz, py - 0.6, 2.0 * sz, 1.2, 0.6, lc, a * tw.min(1.0));
                c.rrect(px - 0.6, py - sz, 1.2, 2.0 * sz, 0.6, lc, a * tw.min(1.0));
                c.circle(px, py, 1.1, WHITE, a * tw.min(1.0));
            }
        }
        6 => {
            // heartbeat: the rim flashes on each beat and fades
            let b = f.beat.clamp(0.0, 1.0);
            for (width, alpha) in [(10.0, 0.08), (5.0, 0.22), (2.0, 0.9)] {
                rim(c, width * (0.6 + 0.6 * b), alpha * (0.15 + 0.85 * b) * a);
            }
        }
        7 => {
            // marquee lights: dots round the island, chasing each other
            let inset = 6.0;
            let pts = rim_points(x + inset, y + inset, w - 2.0 * inset, h - 2.0 * inset, (f.r - inset).max(2.0), 11.0);
            let step = (t * (6.0 + 6.0 * lv)) as usize;
            for (i, (px, py)) in pts.iter().enumerate() {
                let on = (i + step) % 3 == 0;
                c.circle(*px, *py, if on { 1.9 } else { 1.3 }, if on { lighten(col, 0.3) } else { col }, a * if on { 0.95 } else { 0.3 });
            }
        }
        _ => {}
    }
}

/// Points every `step` px around a rounded rect, clockwise from the top-left corner's end.
fn rim_points(x: f32, y: f32, w: f32, h: f32, r: f32, step: f32) -> Vec<(f32, f32)> {
    let r = r.min(w / 2.0).min(h / 2.0);
    let (sw, sh) = (w - 2.0 * r, h - 2.0 * r);
    let arc = std::f32::consts::FRAC_PI_2 * r;
    let total = 2.0 * (sw + sh) + 4.0 * arc;
    let n = (total / step).floor().max(4.0) as usize;
    let corner = |cx: f32, cy: f32, a0: f32, d: f32| {
        let ang = a0 + d / r.max(0.01);
        (cx + r * ang.cos(), cy + r * ang.sin())
    };
    (0..n)
        .map(|i| {
            let mut d = total * i as f32 / n as f32;
            use std::f32::consts::{FRAC_PI_2 as Q, PI};
            if d < sw {
                return (x + r + d, y);
            }
            d -= sw;
            if d < arc {
                return corner(x + w - r, y + r, -Q, d);
            }
            d -= arc;
            if d < sh {
                return (x + w, y + r + d);
            }
            d -= sh;
            if d < arc {
                return corner(x + w - r, y + h - r, 0.0, d);
            }
            d -= arc;
            if d < sw {
                return (x + w - r - d, y + h);
            }
            d -= sw;
            if d < arc {
                return corner(x + r, y + h - r, Q, d);
            }
            d -= arc;
            if d < sh {
                return (x, y + h - r - d);
            }
            d -= sh;
            corner(x + r, y + r, PI, d)
        })
        .collect()
}

/// Follows the music's loudness: a smoothed level and a beat guess (a jump above the recent
/// average), stepped once a frame.
#[derive(Default)]
pub struct Meter {
    pub level: f32,
    pub beat: f32,
    avg: f32,
    since: f32,
}

impl Meter {
    pub fn step(&mut self, dt: f32, peak: f32) {
        let k = 1.0 - (-dt * 14.0).exp();
        self.level += (peak.min(1.0) - self.level) * k;
        self.avg += (peak - self.avg) * (1.0 - (-dt * 1.5).exp());
        self.since += dt;
        self.beat *= (-dt * 4.5).exp();
        if peak > 0.08 && peak > self.avg * 1.35 && self.since > 0.28 {
            self.beat = 1.0;
            self.since = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rim_goes_round() {
        let pts = super::rim_points(0.0, 0.0, 100.0, 40.0, 10.0, 5.0);
        assert!(pts.len() > 40);
        // every point sits on the box's border, within a hair
        for (x, y) in pts {
            assert!((-0.1..=100.1).contains(&x) && (-0.1..=40.1).contains(&y));
            let on_edge = x < 10.1 || x > 89.9 || y < 0.1 || y > 39.9;
            assert!(on_edge, "{x},{y}");
        }
    }

    #[test]
    fn meter_finds_a_beat() {
        let mut m = super::Meter::default();
        for _ in 0..60 {
            m.step(1.0 / 30.0, 0.1);
        }
        assert!(m.beat < 0.5);
        m.step(1.0 / 30.0, 0.6);
        assert!(m.beat > 0.9);
    }
}

#[cfg(test)]
mod bench {
    /// cargo test --release bench_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn bench_cost() {
        let mut c = crate::draw::Canvas::new(600.0, 432.0, 1.3);
        let bd = crate::backdrop::get(3, None, "", [200, 100, 200], "").unwrap();
        for (name, (w, h)) in [("pill", (480.0, 46.0)), ("panel", (500.0, 200.0))] {
            let body = crate::draw::hanging_path(50.0, 0.0, w, h, 20.0, 10.0);
            let n = 300;
            let t = std::time::Instant::now();
            for _ in 0..n {
                c.fill(body.clone(), [0, 0, 0], 1.0);
            }
            let solid = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            let t = std::time::Instant::now();
            for _ in 0..n {
                c.fill_pixmap(body.clone(), &bd, (50.0, 0.0, w, h), 1.0);
            }
            let pic = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
            let (sp, px, py) = c.pixmap_sprite(body.as_ref().unwrap(), &bd, (50.0, 0.0, w, h)).unwrap();
            let t = std::time::Instant::now();
            for _ in 0..n {
                c.stamp(&sp, px, py);
            }
            println!("{name}: sprite {:.3} ms", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
            let mut fxs = Vec::new();
            for fx in 1..super::COUNT {
                let t = std::time::Instant::now();
                for i in 0..n {
                    let f = super::Frame { body: body.as_ref(), rect: (50.0, 0.0, w, h), r: 20.0, edge: h, dir: 1.0, color: [200, 100, 255], t: i as f32 * 0.03, level: 0.6, beat: 0.5, a: 1.0 };
                    super::draw(&mut c, fx, &f);
                }
                fxs.push(format!("{fx}:{:.3}", t.elapsed().as_secs_f64() * 1000.0 / n as f64));
            }
            println!("{name}: solid {solid:.3} ms, picture {pic:.3} ms, fx {}", fxs.join(" "));
        }
    }
}
