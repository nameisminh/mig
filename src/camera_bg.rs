//! The mirror's background: keep the person, frost what is behind them or put a picture there.
//! There is no person cut-out model here. Windows' own face detector finds the face, and the
//! person is first guessed from it (a head with room for hair, then neck and shoulders widening
//! down to the bottom). The guess is then fitted to the picture: the colors that are surely the
//! person (deep inside the guess) and surely the room (far outside it) are counted, and along
//! the guess's edge each pixel goes to whichever side its color belongs to. So the edge follows
//! the real hair and shoulders where they differ from the room. The cut-out is softened and
//! eased over frames so it doesn't flicker.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::FaceAnalysis::FaceDetector;
use windows::Storage::Streams::DataWriter;

/// The camera as it is.
pub const NONE: usize = 0;
/// Behind the person, frosted.
pub const BLUR: usize = 1;
/// Behind the person, a picture of the user's.
pub const PICTURE: usize = 2;

/// usize::MAX: not read from the settings yet
static MODE: AtomicUsize = AtomicUsize::new(usize::MAX);
static FILE: Mutex<Option<String>> = Mutex::new(None);
/// how frosted, 0..1 (f32 bits); u32::MAX: not read yet
static FROST: AtomicU32 = AtomicU32::new(u32::MAX);

pub fn mode() -> usize {
    let m = MODE.load(Ordering::Relaxed);
    if m != usize::MAX {
        return m;
    }
    let m = (crate::reg::get_dword(crate::reg::SETTINGS, "MirrorBg").unwrap_or(0) as usize).min(PICTURE);
    MODE.store(m, Ordering::Relaxed);
    m
}

pub fn set_mode(m: usize) {
    MODE.store(m.min(PICTURE), Ordering::Relaxed);
    crate::reg::set_dword(crate::reg::SETTINGS, "MirrorBg", m as u32);
}

/// How frosted the background is, 0 (a light blur) ..1 (thick frosted glass).
pub fn frost() -> f32 {
    let v = FROST.load(Ordering::Relaxed);
    if v != u32::MAX {
        return f32::from_bits(v);
    }
    let f = crate::reg::get_dword(crate::reg::SETTINGS, "MirrorFrost").map_or(0.6, |p| p.min(100) as f32 / 100.0);
    FROST.store(f.to_bits(), Ordering::Relaxed);
    f
}

/// Set while dragging; `save` once it is let go.
pub fn set_frost(f: f32, save: bool) {
    let f = f.clamp(0.0, 1.0);
    FROST.store(f.to_bits(), Ordering::Relaxed);
    if save {
        crate::reg::set_dword(crate::reg::SETTINGS, "MirrorFrost", (f * 100.0).round() as u32);
    }
}

/// The background picture's file ("" none yet).
pub fn file() -> String {
    let mut f = FILE.lock().unwrap();
    f.get_or_insert_with(|| crate::reg::get_string("MirrorBgFile").unwrap_or_default()).clone()
}

pub fn set_file(path: &str) {
    *FILE.lock().unwrap() = Some(path.to_string());
    crate::reg::set_string("MirrorBgFile", path);
}

/// A face box in frame pixels: x, y, w, h.
type Face = (f32, f32, f32, f32);

/// Lives on the camera thread while the mirror runs.
pub struct Bg {
    detector: Option<FaceDetector>,
    face: Option<Face>,
    seen: Instant,
    /// last frame's cut-out (eased into the next)
    prev: Vec<u8>,
    /// the picture scaled to cover the frame: (its file, w, h, RGBA)
    picture: Option<(String, u32, u32, Vec<u8>)>,
}

impl Bg {
    pub fn new() -> Self {
        let detector = FaceDetector::CreateAsync().and_then(|op| op.join()).map_err(|e| crate::events::log(&format!("mirror: face detector: {e}"))).ok();
        Bg { detector, face: None, seen: Instant::now() - Duration::from_secs(10), prev: Vec::new(), picture: None }
    }

    /// Change `px` (w x h RGBA, opaque) in place to the chosen background.
    pub fn apply(&mut self, w: u32, h: u32, px: &mut [u8]) {
        let m = mode();
        if m == NONE {
            self.prev.clear();
            return;
        }
        // the face, every frame (half size: ~4 ms), followed closely so the cut-out keeps up
        if let Some(f) = self.detector.as_ref().and_then(|d| detect(d, w, h, px)) {
            self.face = Some(match self.face {
                Some(o) if self.seen.elapsed() < Duration::from_millis(600) => {
                    let k = 0.7;
                    (o.0 + (f.0 - o.0) * k, o.1 + (f.1 - o.1) * k, o.2 + (f.2 - o.2) * k, o.3 + (f.3 - o.3) * k)
                }
                _ => f,
            });
            self.seen = Instant::now();
        }
        // nobody there for a moment: show the room as it is rather than a guess
        let Some(face) = self.face.filter(|_| self.seen.elapsed() < Duration::from_millis(1200)) else {
            self.prev.clear();
            return;
        };
        let mut mask = cut_out(w, h, px, face);
        // ease over frames: steadier edges, still quick to follow
        if self.prev.len() == mask.len() {
            for (m, p) in mask.iter_mut().zip(&self.prev) {
                *m = ((*m as u32 * 3 + *p as u32 * 2) / 5) as u8;
            }
        }
        self.prev.clone_from(&mask);
        let behind: Vec<u8> = match m {
            PICTURE => match self.picture_for(w, h) {
                Some(p) => p,
                None => frosted(w, h, px, frost()),
            },
            _ => frosted(w, h, px, frost()),
        };
        for (i, k) in mask.iter().enumerate() {
            let o = i * 4;
            let k = *k as u32;
            for c in 0..3 {
                px[o + c] = ((px[o + c] as u32 * k + behind[o + c] as u32 * (255 - k)) / 255) as u8;
            }
        }
    }

    /// The user's picture, scaled and cut to cover w x h (read once per file and size).
    fn picture_for(&mut self, w: u32, h: u32) -> Option<Vec<u8>> {
        let path = file();
        if path.is_empty() {
            return None;
        }
        if !self.picture.as_ref().is_some_and(|p| p.0 == path && p.1 == w && p.2 == h) {
            let (pw, ph, src) = crate::convert::load_rgba(&path).ok()?;
            let k = (w as f32 / pw as f32).max(h as f32 / ph as f32);
            let (ox, oy) = ((pw as f32 * k - w as f32) / 2.0, (ph as f32 * k - h as f32) / 2.0);
            let mut out = vec![0u8; (w * h * 4) as usize];
            for y in 0..h {
                let sy = (((y as f32 + oy) / k) as u32).min(ph - 1);
                for x in 0..w {
                    let sx = (((x as f32 + ox) / k) as u32).min(pw - 1);
                    let s = ((sy * pw + sx) * 4) as usize;
                    let o = ((y * w + x) * 4) as usize;
                    out[o..o + 4].copy_from_slice(&src[s..s + 4]);
                }
            }
            self.picture = Some((path, w, h, out));
        }
        self.picture.as_ref().map(|p| p.3.clone())
    }
}

/// The biggest face in the frame.
fn detect(d: &FaceDetector, w: u32, h: u32, px: &[u8]) -> Option<Face> {
    // half size in gray: a face at mirror distance is still plenty big, at a third of the cost
    let (gw, gh) = ((w / 2).max(1), (h / 2).max(1));
    let mut gray = Vec::with_capacity((gw * gh) as usize);
    for y in 0..gh {
        for x in 0..gw {
            let p = &px[(((y * 2) * w + x * 2) * 4) as usize..][..3];
            gray.push(((p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8) as u8);
        }
    }
    let writer = DataWriter::new().ok()?;
    writer.WriteBytes(&gray).ok()?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer().ok()?, BitmapPixelFormat::Gray8, gw as i32, gh as i32).ok()?;
    let faces = d.DetectFacesAsync(&bmp).ok()?.join().ok()?;
    faces
        .into_iter()
        .filter_map(|f| f.FaceBox().ok())
        .max_by_key(|b| b.Width * b.Height)
        .map(|b| (b.X as f32 * 2.0, b.Y as f32 * 2.0, b.Width as f32 * 2.0, b.Height as f32 * 2.0))
}

/// The person, 0..255 per pixel: the guess from the face, fitted to the picture's colors.
fn cut_out(w: u32, h: u32, px: &[u8], face: Face) -> Vec<u8> {
    // the guess, and a narrower and a wider one: inside the narrow one is surely the person,
    // outside the wide one surely the room; the band between is decided by color
    let guess = person_mask(w, h, face, 1.0);
    let sure_in = person_mask(w, h, face, 0.72);
    let maybe = person_mask(w, h, face, 1.35);
    // color counts, 4 bits per channel, from every other pixel
    let bin = |p: &[u8]| ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
    let mut fg = vec![0u32; 4096];
    let mut bg = vec![0u32; 4096];
    let (mut nf, mut nb) = (0u32, 0u32);
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let i = (y * w + x) as usize;
            let b = bin(&px[i * 4..i * 4 + 3]);
            if sure_in[i] == 255 {
                fg[b] += 1;
                nf += 1;
            } else if maybe[i] == 0 {
                bg[b] += 1;
                nb += 1;
            }
        }
    }
    if nf < 50 || nb < 50 {
        return guess; // too little to learn from (face at the frame's edge): the plain guess
    }
    let (nf, nb) = (nf as f32, nb as f32);
    let mut out = guess;
    for i in 0..(w * h) as usize {
        if sure_in[i] == 255 || maybe[i] == 0 {
            out[i] = if sure_in[i] == 255 { 255 } else { 0 };
            continue;
        }
        // how likely this color is the person, weighed with how likely the guess says
        let b = bin(&px[i * 4..i * 4 + 3]);
        let pf = (fg[b] as f32 + 0.5) / nf;
        let pb = (bg[b] as f32 + 0.5) / nb;
        let prior = (out[i] as f32 / 255.0).clamp(0.08, 0.92);
        let post = pf * prior / (pf * prior + pb * (1.0 - prior));
        out[i] = (post * 255.0).round() as u8;
    }
    soften(w, h, &mut out);
    out
}

/// Two passes of a 3x3 average: no speckles, soft edges.
fn soften(w: u32, h: u32, m: &mut [u8]) {
    let (w, h) = (w as usize, h as usize);
    let mut tmp = vec![0u8; m.len()];
    for _ in 0..2 {
        // across, then down
        for y in 0..h {
            let r = &m[y * w..(y + 1) * w];
            for x in 0..w {
                let (l, rr) = (r[x.saturating_sub(1)] as u32, r[(x + 1).min(w - 1)] as u32);
                tmp[y * w + x] = ((l + r[x] as u32 * 2 + rr) / 4) as u8;
            }
        }
        for y in 0..h {
            let (u, d) = (y.saturating_sub(1), (y + 1).min(h - 1));
            for x in 0..w {
                m[y * w + x] = ((tmp[u * w + x] as u32 + tmp[y * w + x] as u32 * 2 + tmp[d * w + x] as u32) / 4) as u8;
            }
        }
    }
}

/// The guessed person, 0..255: a head around the face (with room for hair), then a neck
/// widening into shoulders down to the bottom, edges feathered. `grow` scales the widths.
fn person_mask(w: u32, h: u32, (fx, fy, fw, fh): Face, grow: f32) -> Vec<u8> {
    let cx = fx + fw / 2.0;
    // the head: a bit taller and wider than the face box, lifted for the hair
    let (hx, hy, rx, ry) = (cx, fy + fh * 0.42, fw * 0.8 * grow, fh * 1.0 * grow);
    let feather = (fw * 0.12).max(3.0);
    let neck_top = fy + fh * (0.95 - 0.25 * (grow - 1.0));
    let shoulders = fy + fh * 1.5;
    let mut out = vec![0u8; (w * h) as usize];
    for y in 0..h {
        let yf = y as f32 + 0.5;
        // the body's half width at this row: narrow neck, then shoulders, then a little wider
        let half = if yf < neck_top {
            -1.0
        } else if yf < shoulders {
            let t = smooth(((yf - neck_top) / (shoulders - neck_top)).clamp(0.0, 1.0));
            fw * (0.36 + (1.5 - 0.36) * t) * grow
        } else {
            fw * (1.5 + 0.4 * ((yf - shoulders) / fh).min(1.0)) * grow
        };
        let body_in = smooth(((yf - neck_top) / feather + 0.5).clamp(0.0, 1.0));
        for x in 0..w {
            let xf = x as f32 + 0.5;
            let (dx, dy) = ((xf - hx) / rx, (yf - hy) / ry);
            // distance outside the head's edge, in px (roughly)
            let d_head = ((dx * dx + dy * dy).sqrt() - 1.0) * rx.min(ry);
            let head = 1.0 - smooth((d_head / feather + 0.5).clamp(0.0, 1.0));
            let body = if half > 0.0 { (1.0 - smooth((((xf - cx).abs() - half) / feather + 0.5).clamp(0.0, 1.0))) * body_in } else { 0.0 };
            out[(y * w + x) as usize] = (head.max(body) * 255.0).round() as u8;
        }
    }
    out
}

/// Frosted glass over the frame: averaged down (more for more frost), smoothed, stretched back
/// smoothly, and turned milky (a light veil and a little less color).
fn frosted(w: u32, h: u32, px: &[u8], frost: f32) -> Vec<u8> {
    let k = (6.0 + frost * 14.0).round() as u32; // 6..20 px blocks
    let (sw, sh) = (w.div_ceil(k).max(1), h.div_ceil(k).max(1));
    let mut small = vec![0f32; (sw * sh * 3) as usize];
    for sy in 0..sh {
        for sx in 0..sw {
            let mut acc = [0u32; 3];
            let mut n = 0;
            for y in (sy * k..((sy + 1) * k).min(h)).step_by(2) {
                for x in (sx * k..((sx + 1) * k).min(w)).step_by(2) {
                    let s = ((y * w + x) * 4) as usize;
                    acc[0] += px[s] as u32;
                    acc[1] += px[s + 1] as u32;
                    acc[2] += px[s + 2] as u32;
                    n += 1;
                }
            }
            let o = ((sy * sw + sx) * 3) as usize;
            for c in 0..3 {
                small[o + c] = acc[c] as f32 / n.max(1) as f32;
            }
        }
    }
    // a few passes of a 3x3 average on the small picture: soft, with no blocks left
    for _ in 0..3 {
        let prev = small.clone();
        for sy in 0..sh as i32 {
            for sx in 0..sw as i32 {
                let mut acc = [0f32; 3];
                let mut n = 0.0;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (x, y) = (sx + dx, sy + dy);
                        if x >= 0 && y >= 0 && x < sw as i32 && y < sh as i32 {
                            let s = ((y as u32 * sw + x as u32) * 3) as usize;
                            for c in 0..3 {
                                acc[c] += prev[s + c];
                            }
                            n += 1.0;
                        }
                    }
                }
                let o = ((sy as u32 * sw + sx as u32) * 3) as usize;
                for c in 0..3 {
                    small[o + c] = acc[c] / n;
                }
            }
        }
    }
    // milky: part gray (less color), then a light veil, both thicker with more frost
    let desat = 0.15 + 0.3 * frost;
    let veil = 0.12 + 0.28 * frost;
    for p in small.chunks_exact_mut(3) {
        let l = p[0] * 0.3 + p[1] * 0.59 + p[2] * 0.11;
        for c in p.iter_mut() {
            let v = *c + (l - *c) * desat;
            *c = v + (235.0 - v) * veil;
        }
    }
    let mut out = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / k as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy as u32, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / k as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx as u32, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            let at = |xx: u32, yy: u32, c: usize| small[((yy * sw + xx) * 3) as usize + c];
            let o = ((y * w + x) * 4) as usize;
            for c in 0..3 {
                let top = at(x0, y0, c) + (at(x1, y0, c) - at(x0, y0, c)) * tx;
                let bot = at(x0, y1, c) + (at(x1, y1, c) - at(x0, y1, c)) * tx;
                out[o + c] = (top + (bot - top) * ty).round() as u8;
            }
        }
    }
    out
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guess_keeps_the_face_and_shoulders_not_the_corners() {
        let (w, h) = (320, 240);
        let m = person_mask(w, h, (130.0, 50.0, 60.0, 70.0), 1.0);
        let at = |x: u32, y: u32| m[(y * w + x) as usize];
        assert_eq!(at(160, 85), 255, "face");
        assert!(at(160, 40) > 200, "hair above the face");
        assert!(at(160, 230) > 200, "chest");
        assert!(at(100, 200) > 200, "shoulder");
        assert_eq!(at(5, 5), 0, "top corner");
        assert_eq!(at(20, 100), 0, "beside the head");
    }

    #[test]
    fn the_cut_out_follows_the_colors() {
        // a dark person (a wide block) on a light room: the block is wider than the guess at
        // the shoulders' height, so its edge comes from the colors, not from the guess
        let (w, h) = (320u32, 240u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let person = (y > 40 && (130..190).contains(&x)) || (y > 135 && (60..260).contains(&x));
                let v = if person { 40 } else { 220 };
                let o = ((y * w + x) * 4) as usize;
                px[o..o + 4].copy_from_slice(&[v, v / 2, v, 255]);
            }
        }
        let m = cut_out(w, h, &px, (130.0, 50.0, 60.0, 70.0));
        let at = |x: u32, y: u32| m[(y * w + x) as usize];
        assert!(at(66, 220) > 180, "the person's side, past the guess: {}", at(66, 220));
        assert!(at(52, 220) < 60, "the room beside it: {}", at(52, 220));
        assert!(at(160, 90) > 240, "face");
        assert!(at(10, 10) < 10, "corner");
    }

    #[test]
    fn frost_keeps_a_flat_color_milky_and_softens_an_edge() {
        let (w, h) = (64, 48);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let o = ((y * w + x) * 4) as usize;
                let v = if x < 32 { 0 } else { 200 };
                px[o..o + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let b = frosted(w, h, &px, 0.5);
        let at = |x: u32| b[((20 * w + x) * 4) as usize];
        assert!(at(1) > 20 && at(1) < 90, "black turns milky: {}", at(1));
        assert!(at(31).abs_diff(at(32)) < 30, "the edge is soft: {} {}", at(31), at(32));
    }
}

#[cfg(test)]
mod timing {
    /// cargo test --release -- --ignored --nocapture mirror_costs
    #[test]
    #[ignore]
    fn mirror_costs() {
        let (w, h) = (480u32, 360u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| [(i % 251) as u8, (i % 97) as u8, 120, 255]).collect();
        let d = windows::Media::FaceAnalysis::FaceDetector::CreateAsync().unwrap().join().unwrap();
        let time = |name: &str, f: &mut dyn FnMut()| {
            let t = std::time::Instant::now();
            for _ in 0..10 {
                f();
            }
            println!("{name}: {:.1} ms", t.elapsed().as_secs_f32() * 100.0);
        };
        time("detect", &mut || { let _ = super::detect(&d, w, h, &px); });
        time("cut_out", &mut || drop(super::cut_out(w, h, &px, (200.0, 80.0, 80.0, 95.0))));
        time("frost 0", &mut || drop(super::frosted(w, h, &px, 0.0)));
        time("frost 1", &mut || drop(super::frosted(w, h, &px, 1.0)));
    }
}
