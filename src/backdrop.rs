//! Island backgrounds (Settings → Music → Background): small scenes drawn here in code
//! (sunset, night mountains, sea, misty forest, aurora), the album art (its color, or the art
//! itself blurred), or a picture of the user's own. Each is a small picture (W x H), stretched
//! over the island; small and soft is what a background behind text wants anyway, and it
//! keeps the per-frame cost to one pattern fill.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode, Transform};

use crate::draw::Rgb;
use crate::i18n::tr;

pub const NONE: usize = 0;
pub const TINT: usize = 1;
pub const BLUR: usize = 2;
pub const OWN: usize = 8;
pub const COUNT: usize = 9;

const W: u32 = 200;
const H: u32 = 120;

pub fn names() -> [&'static str; COUNT] {
    [
        tr("Plain", "Mặc định"),
        tr("Album color", "Màu ảnh bìa"),
        tr("Album art, blurred", "Ảnh bìa mờ"),
        tr("Sunset", "Hoàng hôn"),
        tr("Night mountains", "Núi đêm"),
        tr("Sea at dusk", "Biển chiều"),
        tr("Misty forest", "Rừng sương"),
        tr("Aurora", "Cực quang"),
        tr("Your picture", "Ảnh của bạn"),
    ]
}

thread_local! {
    static CACHE: RefCell<HashMap<String, Option<Rc<Pixmap>>>> = RefCell::new(HashMap::new());
}

/// The background picture for `id`: `cover` (COVER_PX square, premultiplied) and `acc` (its
/// color) for the album ones, `own` (a file path) for the user's. Built once, then cached.
pub fn get(id: usize, cover: Option<&[u8]>, cover_key: &str, acc: Rgb, own: &str) -> Option<Rc<Pixmap>> {
    if id == NONE || id >= COUNT {
        return None;
    }
    let key = match id {
        TINT => format!("{id}|{acc:?}"),
        BLUR => format!("{id}|{cover_key}"),
        OWN => format!("{id}|{own}"),
        _ => id.to_string(),
    };
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if let Some(p) = c.get(&key) {
            return p.clone();
        }
        let made = match id {
            TINT => Some(tint(acc)),
            BLUR => cover.map(blurred_cover).or_else(|| Some(tint(acc))),
            OWN => own_picture(own),
            _ => scene(id),
        }
        .map(Rc::new);
        if c.len() > 16 {
            c.clear();
        }
        c.insert(key, made.clone());
        made
    })
}

// ---------------------------------------------------------------- drawing helpers

fn rgba(c: Rgb, a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}

fn paint_solid(c: Rgb, a: f32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgba(c, a));
    p.anti_alias = true;
    p
}

/// A vertical gradient over the whole picture through `stops` (position 0..1, color).
fn sky(pm: &mut Pixmap, stops: &[(f32, Rgb)]) {
    let stops = stops.iter().map(|(t, c)| GradientStop::new(*t, rgba(*c, 1.0))).collect();
    if let Some(sh) = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, H as f32), stops, SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default();
        p.shader = sh;
        if let Some(r) = Rect::from_xywh(0.0, 0.0, W as f32, H as f32) {
            pm.fill_rect(r, &p, Transform::identity(), None);
        }
    }
}

/// A soft round glow (a sun, a moon's halo).
fn glow(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    let stops = vec![GradientStop::new(0.0, rgba(c, a)), GradientStop::new(1.0, rgba(c, 0.0))];
    if let Some(sh) = RadialGradient::new(Point::from_xy(cx, cy), 0.0, Point::from_xy(cx, cy), r, stops, SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default();
        p.shader = sh;
        if let Some(rect) = Rect::from_xywh(cx - r, cy - r, 2.0 * r, 2.0 * r) {
            pm.fill_rect(rect, &p, Transform::identity(), None);
        }
    }
}

fn disc(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&path, &paint_solid(c, a), FillRule::Winding, Transform::identity(), None);
    }
}

fn poly(pm: &mut Pixmap, pts: &[(f32, f32)], c: Rgb, a: f32) {
    let mut pb = PathBuilder::new();
    for (i, (x, y)) in pts.iter().enumerate() {
        if i == 0 { pb.move_to(*x, *y) } else { pb.line_to(*x, *y) }
    }
    pb.close();
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &paint_solid(c, a), FillRule::Winding, Transform::identity(), None);
    }
}

/// A ridge line across the picture, filled down to the bottom: a few sines (seeded) make
/// the hills, `sharp` > 0 folds them into peaks.
fn ridge(pm: &mut Pixmap, base: f32, height: f32, seed: f32, sharp: f32, c: Rgb) {
    let mut pts = vec![(0.0, H as f32)];
    let n = 80;
    for i in 0..=n {
        let x = W as f32 * i as f32 / n as f32;
        let u = x / W as f32;
        let s = (u * 7.0 + seed).sin() * 0.5 + (u * 13.0 + seed * 2.3).sin() * 0.3 + (u * 29.0 + seed * 4.1).sin() * 0.12;
        // folding the curve turns its tops into peaks
        let s = s * (1.0 - sharp) + sharp * (1.0 - 2.0 * (s.abs() - 0.5).abs());
        pts.push((x, base - height * (0.5 + 0.5 * s)));
    }
    pts.push((W as f32, H as f32));
    poly(pm, &pts, c, 1.0);
}

/// Stars: a fixed scatter in the top part, a few brighter.
fn stars(pm: &mut Pixmap, upto: f32, n: usize, seed: u32) {
    let mut s = seed;
    let mut rnd = || {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (s >> 8) as f32 / (1u32 << 24) as f32
    };
    for _ in 0..n {
        let (x, y, b) = (rnd() * W as f32, rnd() * upto, rnd());
        disc(pm, x, y, 0.35 + 0.5 * b, [255, 255, 255], 0.35 + 0.6 * b);
    }
}

/// Darken the whole picture a little, so white text on it stays easy to read.
fn scrim(pm: &mut Pixmap, a: f32) {
    if let Some(r) = Rect::from_xywh(0.0, 0.0, W as f32, H as f32) {
        pm.fill_rect(r, &paint_solid([0, 0, 0], a), Transform::identity(), None);
    }
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
}

// ---------------------------------------------------------------- the scenes

fn scene(id: usize) -> Option<Pixmap> {
    let mut pm = Pixmap::new(W, H)?;
    let (w, h) = (W as f32, H as f32);
    match id {
        3 => {
            // sunset: a warm sky, the sun low behind three ranges of hills
            sky(&mut pm, &[(0.0, [44, 26, 78]), (0.45, [196, 84, 110]), (0.75, [255, 160, 96]), (1.0, [255, 196, 120])]);
            glow(&mut pm, w * 0.62, h * 0.66, 70.0, [255, 214, 150], 0.7);
            disc(&mut pm, w * 0.62, h * 0.66, 13.0, [255, 236, 190], 1.0);
            ridge(&mut pm, h * 0.80, 26.0, 1.3, 0.3, [150, 66, 104]);
            ridge(&mut pm, h * 0.90, 24.0, 4.2, 0.4, [92, 40, 84]);
            ridge(&mut pm, h * 1.02, 26.0, 7.7, 0.2, [40, 20, 52]);
            scrim(&mut pm, 0.22);
        }
        4 => {
            // night mountains: stars, a crescent moon, blue ranges fading into the distance
            sky(&mut pm, &[(0.0, [6, 9, 26]), (0.7, [26, 38, 82]), (1.0, [44, 60, 112])]);
            stars(&mut pm, h * 0.6, 70, 7);
            glow(&mut pm, w * 0.78, h * 0.24, 30.0, [200, 214, 255], 0.35);
            disc(&mut pm, w * 0.78, h * 0.24, 9.0, [236, 240, 255], 1.0);
            disc(&mut pm, w * 0.78 + 4.0, h * 0.24 - 2.5, 8.0, [14, 20, 44], 1.0);
            ridge(&mut pm, h * 0.78, 40.0, 2.0, 0.85, [40, 54, 98]);
            ridge(&mut pm, h * 0.92, 36.0, 5.5, 0.8, [24, 32, 64]);
            ridge(&mut pm, h * 1.04, 28.0, 9.1, 0.6, [10, 14, 32]);
            scrim(&mut pm, 0.12);
        }
        5 => {
            // the sea at dusk: a pink sky, the sun's path on the water, a few swells
            let hz = h * 0.52;
            sky(&mut pm, &[(0.0, [34, 52, 104]), (0.4, [222, 128, 140]), (0.52, [255, 190, 150]), (0.53, [60, 70, 120]), (1.0, [10, 16, 40])]);
            glow(&mut pm, w * 0.35, hz, 46.0, [255, 210, 170], 0.6);
            disc(&mut pm, w * 0.35, hz - 2.0, 10.0, [255, 230, 200], 1.0);
            poly(&mut pm, &[(0.0, hz), (w, hz), (w, hz + 1.5), (0.0, hz + 1.5)], [60, 70, 120], 1.0);
            for i in 0..14 {
                let y = hz + 4.0 + (i * i) as f32 * 0.28;
                let half = 4.0 + i as f32 * 2.2;
                poly(&mut pm, &[(w * 0.35 - half, y), (w * 0.35 + half, y), (w * 0.35 + half * 0.8, y + 1.2), (w * 0.35 - half * 0.8, y + 1.2)], [255, 206, 160], 0.5 - i as f32 * 0.03);
            }
            for i in 0..6 {
                let y = hz + 10.0 + i as f32 * 9.0;
                let mut pts = Vec::new();
                for k in 0..=40 {
                    let x = w * k as f32 / 40.0;
                    pts.push((x, y + 1.6 * (x * 0.09 + i as f32 * 1.7).sin()));
                }
                for k in (0..=40).rev() {
                    let x = w * k as f32 / 40.0;
                    pts.push((x, y + 1.0 + 1.6 * (x * 0.09 + i as f32 * 1.7).sin()));
                }
                poly(&mut pm, &pts, [120, 140, 200], 0.18);
            }
            scrim(&mut pm, 0.18);
        }
        6 => {
            // misty forest: rows of pines, paler the further away
            sky(&mut pm, &[(0.0, [26, 48, 46]), (0.55, [118, 150, 136]), (1.0, [186, 206, 190])]);
            for (row, col, base, size) in [(0, [96, 128, 116], 0.62, 14.0), (1, [60, 90, 80], 0.78, 18.0), (2, [30, 52, 46], 0.94, 24.0), (3, [12, 26, 22], 1.08, 30.0)] {
                let mut x = -(row as f32) * 5.0;
                let mut k = row as f32 * 3.7;
                while x < w + size {
                    k += 1.3;
                    let tall = size * (0.75 + 0.35 * (k * 2.1).sin().abs());
                    let b = h * base;
                    poly(&mut pm, &[(x - tall * 0.32, b), (x, b - tall * 1.5), (x + tall * 0.32, b)], col, 1.0);
                    x += size * (0.45 + 0.25 * (k * 1.3).cos().abs());
                }
                poly(&mut pm, &[(0.0, h * base - 1.0), (w, h * base - 1.0), (w, h), (0.0, h)], col, 1.0);
                // mist between the rows
                if row < 3 {
                    let my = h * base - size * 0.4;
                    for i in 0..3 {
                        glow(&mut pm, w * (0.2 + 0.3 * i as f32 + 0.1 * row as f32), my, 40.0, [210, 226, 214], 0.18);
                    }
                }
            }
            scrim(&mut pm, 0.20);
        }
        7 => {
            // aurora: green and violet curtains over a dark snowy ridge
            sky(&mut pm, &[(0.0, [4, 8, 22]), (1.0, [14, 26, 46])]);
            stars(&mut pm, h * 0.8, 60, 31);
            for (i, (col, a)) in [([80, 255, 170], 0.30), ([60, 220, 200], 0.24), ([170, 110, 255], 0.20)].iter().enumerate() {
                for k in 0..10 {
                    let off = k as f32 * 2.2;
                    let mut pts = Vec::new();
                    for j in 0..=50 {
                        let x = w * j as f32 / 50.0;
                        let y = h * (0.30 + 0.08 * i as f32) + 14.0 * (x * 0.03 + i as f32 * 2.0).sin() + 6.0 * (x * 0.08 + i as f32).sin();
                        pts.push((x, y + off));
                    }
                    for j in (0..=50).rev() {
                        let x = w * j as f32 / 50.0;
                        let y = h * (0.30 + 0.08 * i as f32) + 14.0 * (x * 0.03 + i as f32 * 2.0).sin() + 6.0 * (x * 0.08 + i as f32).sin();
                        pts.push((x, y + off + 2.4));
                    }
                    poly(&mut pm, &pts, *col, a * (1.0 - k as f32 / 10.0));
                }
            }
            ridge(&mut pm, h * 0.96, 30.0, 3.3, 0.7, [30, 40, 60]);
            ridge(&mut pm, h * 1.04, 20.0, 8.8, 0.4, [8, 12, 22]);
            scrim(&mut pm, 0.10);
        }
        _ => return None,
    }
    Some(pm)
}

/// The album's color: from a deep shade of it on the left into black, with a soft light.
fn tint(acc: Rgb) -> Pixmap {
    let mut pm = Pixmap::new(W, H).expect("pixmap");
    let deep = mix([0, 0, 0], acc, 0.55);
    let stops = vec![GradientStop::new(0.0, rgba(deep, 1.0)), GradientStop::new(1.0, rgba(mix([0, 0, 0], acc, 0.12), 1.0))];
    if let Some(sh) = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(W as f32, H as f32), stops, SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default();
        p.shader = sh;
        if let Some(r) = Rect::from_xywh(0.0, 0.0, W as f32, H as f32) {
            pm.fill_rect(r, &p, Transform::identity(), None);
        }
    }
    glow(&mut pm, W as f32 * 0.2, H as f32 * 0.2, 90.0, mix(acc, [255, 255, 255], 0.2), 0.35);
    pm
}

/// The album art, blown up and blurred (three box blurs ≈ a gaussian), a little darker.
fn blurred_cover(px: &[u8]) -> Pixmap {
    let side = (px.len() / 4) as f32;
    let side = side.sqrt() as u32;
    let mut pm = Pixmap::new(W, H).expect("pixmap");
    // cover-fit the square art into the wide picture
    let mut data: Vec<[f32; 3]> = vec![[0.0; 3]; (W * H) as usize];
    let k = side as f32 / W as f32; // the art's width spans the picture's width
    let oy = (side as f32 - H as f32 * k) / 2.0;
    for y in 0..H {
        for x in 0..W {
            let sx = ((x as f32 * k) as u32).min(side - 1);
            let sy = ((oy + y as f32 * k).max(0.0) as u32).min(side - 1);
            let i = ((sy * side + sx) * 4) as usize;
            data[(y * W + x) as usize] = [px[i] as f32, px[i + 1] as f32, px[i + 2] as f32];
        }
    }
    for _ in 0..3 {
        box_blur(&mut data, W as usize, H as usize, 9);
    }
    let out = pm.data_mut();
    for (i, p) in data.iter().enumerate() {
        for c in 0..3 {
            out[i * 4 + c] = (p[c] * 0.62).min(255.0) as u8;
        }
        out[i * 4 + 3] = 255;
    }
    pm
}

fn box_blur(d: &mut [[f32; 3]], w: usize, h: usize, r: usize) {
    let mut tmp = d.to_vec();
    let n = (2 * r + 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut s = [0.0; 3];
            for k in 0..=2 * r {
                let xx = (x + k).saturating_sub(r).min(w - 1);
                let p = d[y * w + xx];
                for c in 0..3 {
                    s[c] += p[c];
                }
            }
            tmp[y * w + x] = [s[0] / n, s[1] / n, s[2] / n];
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut s = [0.0; 3];
            for k in 0..=2 * r {
                let yy = (y + k).saturating_sub(r).min(h - 1);
                let p = tmp[yy * w + x];
                for c in 0..3 {
                    s[c] += p[c];
                }
            }
            d[y * w + x] = [s[0] / n, s[1] / n, s[2] / n];
        }
    }
}

/// The user's own picture, scaled down to fill the picture (cropped to fit), a little darker.
fn own_picture(path: &str) -> Option<Pixmap> {
    if path.is_empty() {
        return None;
    }
    let (iw, ih, px) = crate::convert::load_rgba(path).ok()?;
    if iw == 0 || ih == 0 {
        return None;
    }
    // sample with area averaging into a bigger picture, so a photo keeps some detail
    let (tw, th) = (W * 2, H * 2);
    let k = (iw as f32 / tw as f32).min(ih as f32 / th as f32);
    let (ox, oy) = ((iw as f32 - tw as f32 * k) / 2.0, (ih as f32 - th as f32 * k) / 2.0);
    let mut pm = Pixmap::new(tw, th)?;
    let out = pm.data_mut();
    for y in 0..th {
        let (y0, y1) = ((oy + y as f32 * k) as u32, ((oy + (y + 1) as f32 * k).ceil() as u32).min(ih));
        for x in 0..tw {
            let (x0, x1) = ((ox + x as f32 * k) as u32, ((ox + (x + 1) as f32 * k).ceil() as u32).min(iw));
            let mut s = [0u32; 3];
            let mut n = 0u32;
            for sy in y0..y1.max(y0 + 1).min(ih) {
                for sx in x0..x1.max(x0 + 1).min(iw) {
                    let i = ((sy * iw + sx) * 4) as usize;
                    for c in 0..3 {
                        s[c] += px[i + c] as u32;
                    }
                    n += 1;
                }
            }
            let o = ((y * tw + x) * 4) as usize;
            for c in 0..3 {
                out[o + c] = ((s[c] / n.max(1)) as f32 * 0.7) as u8;
            }
            out[o + 3] = 255;
        }
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    #[test]
    fn scenes_draw() {
        for id in 3..super::OWN {
            let pm = super::scene(id).expect("scene");
            // not empty, not one flat color
            let d = pm.data();
            assert!(d.chunks(4).all(|p| p[3] == 255));
            assert!(d.chunks(4).any(|p| p[..3] != d[..3]));
        }
        let t = super::tint([200, 40, 90]);
        assert_eq!(t.width(), super::W);
    }
}
