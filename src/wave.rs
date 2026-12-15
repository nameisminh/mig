//! The island's liquid edge while music plays: the bottom edge (top edge on the taskbar) is a
//! string of springs. The cursor coming near pulls a drop out of it, the music makes it ripple,
//! and every point tugs at its neighbours so the ripples run along it. Only the part bulging
//! outward is drawn, so it reads as drops hanging off the island.

/// Points along the edge (enough for the small waves of the busiest level).
const N: usize = 110;

/// How much wave: 0 off, 1 a little, 2 normal, 3 a lot (Settings → Look → Music wave).
pub const LEVELS: usize = 4;

/// The wave at a level: (depth when quiet, extra depth at full loudness, small waves per px,
/// drips per px, how deep the drips go).
fn shape(level: usize) -> (f32, f32, f32, f32, f32) {
    match level {
        1 => (2.0, 4.0, 0.10, 0.028, 1.0),
        3 => (4.4, 9.0, 0.24, 0.075, 1.9),
        _ => (3.4, 7.0, 0.15, 0.041, 1.5),
    }
}

pub struct Liquid {
    h: [f32; N], // how far each point bulges out (logical px)
    v: [f32; N],
    t: f32,
    level: f32, // the music's loudness, smoothed
}

impl Default for Liquid {
    fn default() -> Self {
        Liquid { h: [0.0; N], v: [0.0; N], t: 0.0, level: 0.0 }
    }
}

/// What pulls on the edge this frame.
pub struct Pull {
    /// the cursor across the edge, 0..1, and how near it is, 0 (far) ..1 (touching)
    pub cursor: Option<(f32, f32)>,
    /// the music's loudness now, 0..1 (0 when nothing plays)
    pub level: f32,
    /// how wide the edge is (logical px): drops keep their size whatever the width
    pub width: f32,
    /// how much wave, 1..LEVELS-1
    pub amount: usize,
    /// the song low to high (0..1 each): the wave rises where it plays, bass on the left
    pub bands: Option<[f32; crate::spectrum::BANDS]>,
}

impl Liquid {
    /// Advance by `dt` seconds.
    pub fn step(&mut self, dt: f32, p: &Pull) {
        let dt = dt.min(0.05);
        self.t += dt;
        // loudness eases up fast and down slowly, like a VU meter
        let k = if p.level > self.level { 0.5 } else { 0.08 };
        self.level += (p.level - self.level) * k;
        let w = p.width.max(40.0);
        // nothing in the bands (the capture is just starting): only the loudness
        let spec = p.bands.as_ref().filter(|b| b.iter().any(|v| *v > 0.02));
        let mut target = [0.0f32; N];
        for (i, tg) in target.iter_mut().enumerate() {
            let u = i as f32 / (N - 1) as f32;
            let x = u * w;
            // the ends sit under the rounded corners: they stay put
            let ends = smooth((x / 14.0).min((w - x) / 14.0).clamp(0.0, 1.0));
            // the music: a fringe of small waves all along the edge (a little even when quiet),
            // with a few pointed drips sliding along it, all deeper the louder it plays
            let t = self.t;
            let (base, loud, fine_k, drip_k, drip_d) = shape(p.amount);
            let amp = base + self.level * loud;
            let fine = 0.5 + 0.5 * (x * fine_k - t * 2.4).sin();
            let broad = 0.5 + 0.5 * (x * 0.057 + t * 1.5).sin();
            let drips = (x * drip_k - t * 0.9).sin().max(0.0).powi(10) * (0.6 + 0.4 * (x * 0.011 + t * 0.6).sin());
            let music = match spec {
                // the song's pitch: high where it plays, a small fringe everywhere else
                Some(b) => {
                    let pitch = band_at(b, u);
                    base * 0.4 * (0.45 * fine + 0.55 * fine * broad) + loud * 1.8 * pitch.powf(1.3) * (0.75 + 0.25 * fine) + amp * 0.4 * drip_d * drips
                }
                None => amp * (0.45 * fine + 0.55 * fine * broad + drip_d * drips),
            };
            // the cursor: a deep drop right under it
            let drop = p.cursor.map_or(0.0, |(cx, near)| {
                let d = (x - cx * w) / 13.0;
                near * 17.0 * (-d * d).exp()
            });
            *tg = (music + drop) * ends;
        }
        // springs: toward the target, toward the neighbours, with some damping
        let sub = 4;
        let h = dt / sub as f32;
        for _ in 0..sub {
            let prev = self.h;
            for i in 0..N {
                let l = if i > 0 { prev[i - 1] } else { 0.0 };
                let r = if i + 1 < N { prev[i + 1] } else { 0.0 };
                let acc = 110.0 * (target[i] - prev[i]) + 240.0 * (l + r - 2.0 * prev[i]) - 9.0 * self.v[i];
                self.v[i] += acc * h;
                self.h[i] += self.v[i] * h;
            }
        }
    }

    /// Still moving (or still bulging): the frame loop keeps going.
    #[cfg(test)]
    pub fn moving(&self) -> bool {
        self.h.iter().zip(&self.v).any(|(h, v)| h.abs() > 0.15 || v.abs() > 0.3)
    }

    /// A drop is still hanging or swinging back after the cursor left: worth every frame.
    pub fn pulled(&self) -> bool {
        self.h.iter().zip(&self.v).any(|(h, v)| *h > 11.0 || v.abs() > 60.0)
    }

    /// Back to a flat edge at once (nothing plays any more, the island changed shape).
    pub fn reset(&mut self) {
        self.h = [0.0; N];
        self.v = [0.0; N];
        self.level = 0.0;
    }

    /// The drops along the island's edge *and round its two corners* (rounded with radius `r`,
    /// as `draw::hanging_path` / `standing_path` draw them): the edge at `edge` from x to x + w,
    /// bulging out by `dir` (1 down, -1 up). Gives the outer line and the island's own outline
    /// under it (1 px inside), the same length, to fill between.
    pub fn around(&self, x: f32, edge: f32, w: f32, r: f32, dir: f32, clockwise: bool, amount: f32) -> (Vec<(f32, f32)>, Vec<(f32, f32)>) {
        let r = r.clamp(0.0, w / 2.0);
        let len = perimeter(w, r);
        let arc = QUAD_LEN * r;
        let mut outer = Vec::with_capacity(N);
        let mut base = Vec::with_capacity(N);
        // a quadratic corner: from p0 through the corner c to p1
        let quad = |p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32| {
            let m = 1.0 - t;
            let p = (m * m * p0.0 + 2.0 * m * t * c.0 + t * t * p1.0, m * m * p0.1 + 2.0 * m * t * c.1 + t * t * p1.1);
            let d = (2.0 * m * (c.0 - p0.0) + 2.0 * t * (p1.0 - c.0), 2.0 * m * (c.1 - p0.1) + 2.0 * t * (p1.1 - c.1));
            (p, d)
        };
        for (i, h) in self.h.iter().enumerate() {
            let s = i as f32 / (N - 1) as f32 * len;
            let (p, d) = if s < arc && r > 0.0 {
                quad((x, edge - dir * r), (x, edge), (x + r, edge), s / arc)
            } else if s > len - arc && r > 0.0 {
                quad((x + w - r, edge), (x + w, edge), (x + w, edge - dir * r), (s - (len - arc)) / arc)
            } else {
                ((x + r + (s - arc), edge), (1.0, 0.0))
            };
            let k = (d.0 * d.0 + d.1 * d.1).sqrt().max(1e-4);
            // outward: the tangent turned a quarter, away from the island
            let n = (-d.1 / k * dir, d.0 / k * dir);
            let out = h.max(0.0) * amount;
            outer.push((p.0 + n.0 * out, p.1 + n.1 * out));
            base.push((p.0 - n.0, p.1 - n.1));
        }
        // A clockwise outline goes left to right on top, right to left on the bottom.
        // Keep the heights at their original x positions, including the cursor's drop.
        if clockwise != (dir < 0.0) {
            outer.reverse();
            base.reverse();
        }
        (outer, base)
    }
}

/// How long a rounded corner of radius 1 is (the quadratic curve the island's outline uses).
const QUAD_LEN: f32 = 1.1478;

/// The length of the edge the drops run along: the straight part and both rounded corners.
pub fn perimeter(w: f32, r: f32) -> f32 {
    let r = r.clamp(0.0, w / 2.0);
    w - 2.0 * r + 2.0 * QUAD_LEN * r
}

/// Where `cx` (from the island's left, px) falls along `perimeter`, 0..1.
pub fn along(cx: f32, w: f32, r: f32) -> f32 {
    let r = r.clamp(0.0, w / 2.0);
    ((cx - r + QUAD_LEN * r) / perimeter(w, r)).clamp(0.0, 1.0)
}

/// The bands at `u` (0 left .. 1 right), eased between neighbours.
fn band_at(b: &[f32; crate::spectrum::BANDS], u: f32) -> f32 {
    let f = u.clamp(0.0, 1.0) * (b.len() - 1) as f32;
    let i = (f as usize).min(b.len() - 2);
    b[i] + (b[i + 1] - b[i]) * smooth(f - i as f32)
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// A color for the glow from the album art: the average of its most colorful pixels, made
/// bright enough to glow. `px` is RGBA.
pub fn accent(px: &[u8]) -> Option<[u8; 3]> {
    let mut sum = [0.0f32; 3];
    let mut weight = 0.0;
    for p in px.chunks_exact(4).step_by(3) {
        let (r, g, b) = (p[0] as f32, p[1] as f32, p[2] as f32);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        // colorful and not too dark counts most
        let wgt = ((mx - mn) / 255.0).powi(2) * (mx / 255.0);
        sum[0] += r * wgt;
        sum[1] += g * wgt;
        sum[2] += b * wgt;
        weight += wgt;
    }
    if weight < 1.0 {
        return None;
    }
    let c = [sum[0] / weight, sum[1] / weight, sum[2] / weight];
    // lift it so the brightest channel reaches ~235
    let mx = c[0].max(c[1]).max(c[2]).max(1.0);
    let k = 235.0 / mx;
    Some([(c[0] * k).min(255.0) as u8, (c[1] * k).min(255.0) as u8, (c[2] * k).min(255.0) as u8])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drop_forms_under_the_cursor_and_settles_flat() {
        let mut l = Liquid::default();
        let near = Pull { cursor: Some((0.5, 1.0)), level: 0.0, width: 300.0, amount: 2, bands: None };
        for _ in 0..120 {
            l.step(1.0 / 60.0, &near);
        }
        let mid = l.h[N / 2];
        assert!(mid > 6.0, "drop under the cursor: {mid}");
        assert!(l.h[2].abs() < 1.0, "corners stay put: {}", l.h[2]);
        let away = Pull { cursor: None, level: 0.0, width: 300.0, amount: 2, bands: None };
        for _ in 0..600 {
            l.step(1.0 / 60.0, &away);
        }
        // only the small fringe is left
        assert!(l.h.iter().all(|h| *h < 7.0), "drop gone: {:?}", &l.h[30..40]);
        assert!(!l.pulled());
        assert!(l.moving());
    }

    #[test]
    fn accent_picks_the_colorful_part() {
        // half gray, half purple: the purple wins
        let mut px = Vec::new();
        for i in 0..200 {
            px.extend_from_slice(if i % 2 == 0 { &[90, 90, 90, 255] } else { &[110, 60, 220, 255] });
        }
        let c = accent(&px).unwrap();
        assert!(c[2] > c[0] && c[2] > c[1], "{c:?}");
        assert!(accent(&[100, 100, 100, 255].repeat(50)).is_none());
    }
}
