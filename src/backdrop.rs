//! Island backgrounds (Settings → Look → Background): soft color pictures drawn here in code
//! (sunset, ocean, emerald, nebula, aurora), the album art (its color, or the art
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

const W: u32 = 320;
const H: u32 = 192;

pub fn names() -> [&'static str; COUNT] {
    [
        tr("Plain", "Mặc định"),
        tr("Album color", "Màu ảnh bìa"),
        tr("Album art, blurred", "Ảnh bìa mờ"),
        tr("Sunset", "Hoàng hôn"),
        tr("Ocean", "Đại dương"),
        tr("Emerald", "Ngọc lục bảo"),
        tr("Nebula", "Tinh vân"),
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

fn disc(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&path, &paint_solid(c, a), FillRule::Winding, Transform::identity(), None);
    }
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
//
// Soft "mesh gradient" pictures: a dark base with large, overlapping pools of color, a fine
// grain so the gradients don't band, and a darker bottom so white text stays easy to read.

/// A wide, soft pool of color (falls off like a gaussian rather than a hard disc).
fn blob(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
    let stops = vec![
        GradientStop::new(0.0, rgba(c, a)),
        GradientStop::new(0.3, rgba(c, a * 0.72)),
        GradientStop::new(0.6, rgba(c, a * 0.3)),
        GradientStop::new(0.85, rgba(c, a * 0.07)),
        GradientStop::new(1.0, rgba(c, 0.0)),
    ];
    if let Some(sh) = RadialGradient::new(Point::from_xy(cx, cy), 0.0, Point::from_xy(cx, cy), r, stops, SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default();
        p.shader = sh;
        if let Some(rect) = Rect::from_xywh(0.0, 0.0, W as f32, H as f32) {
            pm.fill_rect(rect, &p, Transform::identity(), None);
        }
    }
}

/// Fine film grain: a tiny random shift per pixel, so smooth gradients don't show bands.
fn grain(pm: &mut Pixmap, amount: f32, seed: u32) {
    let mut s = seed;
    for px in pm.data_mut().chunks_exact_mut(4) {
        s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let n = ((s >> 24) as f32 / 255.0 - 0.5) * amount;
        for c in &mut px[..3] {
            *c = (*c as f32 + n).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Darker toward the bottom (where the buttons and the wave are), clear at the top.
fn shade_bottom(pm: &mut Pixmap, a: f32) {
    let stops = vec![GradientStop::new(0.0, rgba([0, 0, 0], 0.0)), GradientStop::new(0.45, rgba([0, 0, 0], 0.0)), GradientStop::new(1.0, rgba([0, 0, 0], a))];
    if let Some(sh) = LinearGradient::new(Point::from_xy(0.0, 0.0), Point::from_xy(0.0, H as f32), stops, SpreadMode::Pad, Transform::identity()) {
        let mut p = Paint::default();
        p.shader = sh;
        if let Some(r) = Rect::from_xywh(0.0, 0.0, W as f32, H as f32) {
            pm.fill_rect(r, &p, Transform::identity(), None);
        }
    }
}

/// The finish every picture gets: grain, a darker bottom, a light overall dimming.
fn finish(pm: &mut Pixmap, seed: u32) {
    shade_bottom(pm, 0.38);
    scrim(pm, 0.10);
    grain(pm, 7.0, seed);
}

fn scene(id: usize) -> Option<Pixmap> {
    let mut pm = Pixmap::new(W, H)?;
    let (w, h) = (W as f32, H as f32);
    // (x, y, radius) as fractions of the width / height / width, color, strength
    let pools: &[(f32, f32, f32, Rgb, f32)] = match id {
        3 => {
            // sunset: warm orange and rose over a deep plum
            sky(&mut pm, &[(0.0, [34, 16, 52]), (1.0, [58, 20, 48])]);
            &[(0.15, 0.10, 0.55, [120, 60, 200], 0.55), (0.25, 0.70, 0.60, [230, 70, 130], 0.62), (0.78, 0.85, 0.70, [255, 122, 80], 0.78), (0.92, 0.35, 0.35, [255, 190, 110], 0.40)]
        }
        4 => {
            // ocean: teal and blue drifting over navy
            sky(&mut pm, &[(0.0, [6, 14, 36]), (1.0, [4, 22, 44])]);
            &[(0.80, 0.15, 0.60, [40, 90, 220], 0.62), (0.45, 0.30, 0.40, [70, 50, 170], 0.32), (0.20, 0.80, 0.60, [20, 170, 190], 0.62), (0.68, 0.95, 0.35, [90, 220, 230], 0.36)]
        }
        5 => {
            // emerald: greens and teal in the dark
            sky(&mut pm, &[(0.0, [4, 18, 18]), (1.0, [6, 26, 22])]);
            &[(0.10, 0.15, 0.50, [10, 90, 120], 0.55), (0.32, 0.75, 0.60, [20, 180, 120], 0.58), (0.85, 0.30, 0.50, [40, 200, 180], 0.48), (0.62, 0.98, 0.35, [150, 220, 120], 0.32)]
        }
        6 => {
            // nebula: violet, magenta and blue with a sprinkle of fine stars
            sky(&mut pm, &[(0.0, [10, 8, 30]), (1.0, [18, 10, 40])]);
            &[(0.25, 0.35, 0.60, [110, 70, 240], 0.60), (0.55, 0.05, 0.40, [40, 120, 255], 0.36), (0.76, 0.70, 0.55, [210, 60, 180], 0.58), (0.92, 0.20, 0.30, [255, 120, 170], 0.26)]
        }
        7 => {
            // aurora: a ribbon of green into teal into violet across a night sky
            sky(&mut pm, &[(0.0, [3, 8, 20]), (1.0, [8, 16, 30])]);
            for i in 0..10 {
                let u = i as f32 / 9.0;
                let col = if u < 0.5 { mix([60, 240, 160], [40, 200, 210], u * 2.0) } else { mix([40, 200, 210], [150, 100, 255], (u - 0.5) * 2.0) };
                blob(&mut pm, u * w, h * (0.38 + 0.14 * (u * 5.5 + 0.8).sin()), w * 0.2, col, 0.32);
            }
            &[]
        }
        _ => return None,
    };
    for (px, py, r, col, a) in pools {
        blob(&mut pm, px * w, py * h, r * w, *col, *a);
    }
    if matches!(id, 6 | 7) {
        stars(&mut pm, h * 0.9, 46, 17 + id as u32);
    }
    finish(&mut pm, 7 + id as u32);
    Some(pm)
}

/// The album's color as the same soft pools: deep, then lighter, over near black.
fn tint(acc: Rgb) -> Pixmap {
    let mut pm = Pixmap::new(W, H).expect("pixmap");
    let (w, h) = (W as f32, H as f32);
    sky(&mut pm, &[(0.0, mix([0, 0, 0], acc, 0.16)), (1.0, mix([0, 0, 0], acc, 0.08))]);
    blob(&mut pm, w * 0.18, h * 0.25, w * 0.65, mix([0, 0, 0], acc, 0.75), 0.75);
    blob(&mut pm, w * 0.85, h * 0.85, w * 0.5, mix(acc, [255, 255, 255], 0.15), 0.38);
    blob(&mut pm, w * 0.6, h * 0.1, w * 0.35, [acc[2], acc[0], acc[1]], 0.18);
    finish(&mut pm, 3);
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
        box_blur(&mut data, W as usize, H as usize, 14);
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

// ---------------------------------------------------------------- the user's pictures

/// How many pictures of the user's are kept for the background.
pub const OWN_MAX: usize = 6;

/// The user's kept pictures, newest first (copies in %APPDATA%\mig\backgrounds, so moving or
/// deleting the original keeps them). An older mig kept one path in BackdropFile: it is the first.
pub fn own_files() -> Vec<String> {
    let saved = crate::reg::get_string("BackdropFiles");
    let migrate = saved.is_none();
    let saved = saved.unwrap_or_default();
    let mut v: Vec<String> = saved.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
    if migrate {
        if let Some(f) = crate::reg::get_string("BackdropFile").filter(|f| !f.trim().is_empty()) {
            v.push(f);
        }
    }
    v.retain(|f| std::path::Path::new(f).is_file());
    v.truncate(OWN_MAX);
    v
}

fn save_own_files(v: &[String]) {
    crate::reg::set_string("BackdropFiles", &v.join("\n"));
}

/// The folder the user's pictures are copied into.
fn own_dir() -> std::path::PathBuf {
    crate::reg::settings_path().parent().map(|p| p.join("backgrounds")).unwrap_or_else(|| "backgrounds".into())
}

/// Keep a picture the user picked: copied into the backgrounds folder and put first. The oldest
/// falls off past OWN_MAX (its copy deleted). Returns the kept path.
pub fn keep_own(src: &str) -> String {
    let dir = own_dir();
    let ext = std::path::Path::new(src).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_else(|| "jpg".into());
    let kept = if std::path::Path::new(src).starts_with(&dir) {
        src.to_string()
    } else {
        let to = dir.join(format!("{}.{ext}", crate::remote::token()));
        match std::fs::create_dir_all(&dir).and_then(|_| std::fs::copy(src, &to)) {
            Ok(_) => to.to_string_lossy().to_string(),
            Err(_) => src.to_string(),
        }
    };
    let mut v = own_files();
    v.retain(|f| f != &kept);
    v.insert(0, kept.clone());
    for gone in v.drain(OWN_MAX.min(v.len())..) {
        forget_copy(&gone);
    }
    save_own_files(&v);
    kept
}

/// Take picture `i` off the list (and delete mig's copy of it). Returns the list left.
pub fn drop_own(i: usize) -> Vec<String> {
    let mut v = own_files();
    if i < v.len() {
        let gone = v.remove(i);
        forget_copy(&gone);
        save_own_files(&v);
    }
    v
}

/// Delete a picture only if it is mig's own copy (never the user's original).
fn forget_copy(path: &str) {
    if std::path::Path::new(path).starts_with(own_dir()) {
        let _ = std::fs::remove_file(path);
    }
}
