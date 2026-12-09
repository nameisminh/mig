//! The mirror's background: keep the person, blur what is behind them or put a picture there.
//! There is no person cut-out model here: Windows' own face detector finds the face, and the
//! person is guessed from it (a head with hair around the face, then neck and shoulders
//! widening down to the bottom), with soft edges so the guess doesn't show as a hard line.
//! The face box is followed smoothly; with no face for a moment the frame is left as it is.

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::FaceAnalysis::FaceDetector;
use windows::Storage::Streams::DataWriter;

/// The camera as it is.
pub const NONE: usize = 0;
/// Behind the person, blurred.
pub const BLUR: usize = 1;
/// Behind the person, a picture of the user's.
pub const PICTURE: usize = 2;

/// usize::MAX: not read from the settings yet
static MODE: AtomicUsize = AtomicUsize::new(usize::MAX);
static FILE: Mutex<Option<String>> = Mutex::new(None);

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
    n: u32,
    /// the picture scaled to cover the frame: (its file, w, h, RGBA)
    picture: Option<(String, u32, u32, Vec<u8>)>,
}

impl Bg {
    pub fn new() -> Self {
        let detector = FaceDetector::CreateAsync().and_then(|op| op.join()).map_err(|e| crate::events::log(&format!("mirror: face detector: {e}"))).ok();
        Bg { detector, face: None, seen: Instant::now() - Duration::from_secs(10), n: 0, picture: None }
    }

    /// Change `px` (w x h RGBA, opaque) in place to the chosen background.
    pub fn apply(&mut self, w: u32, h: u32, px: &mut [u8]) {
        let m = mode();
        if m == NONE {
            return;
        }
        // the face every third frame (detection costs more than the rest), followed smoothly
        if self.n % 3 == 0 {
            if let Some(f) = self.detector.as_ref().and_then(|d| detect(d, w, h, px)) {
                self.face = Some(match self.face {
                    Some(o) if self.seen.elapsed() < Duration::from_millis(600) => {
                        let k = 0.45;
                        (o.0 + (f.0 - o.0) * k, o.1 + (f.1 - o.1) * k, o.2 + (f.2 - o.2) * k, o.3 + (f.3 - o.3) * k)
                    }
                    _ => f,
                });
                self.seen = Instant::now();
            }
        }
        self.n = self.n.wrapping_add(1);
        // nobody there for a moment: show the room as it is rather than a guess
        let Some(face) = self.face.filter(|_| self.seen.elapsed() < Duration::from_millis(1200)) else { return };
        let mask = person_mask(w, h, face);
        let behind: Vec<u8> = match m {
            PICTURE => match self.picture_for(w, h) {
                Some(p) => p,
                None => blurred(w, h, px),
            },
            _ => blurred(w, h, px),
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

/// How much of each pixel is the person, 0..255: a head around the face (with room for hair),
/// then a neck widening into shoulders down to the bottom of the frame, edges feathered.
fn person_mask(w: u32, h: u32, (fx, fy, fw, fh): Face) -> Vec<u8> {
    let cx = fx + fw / 2.0;
    // the head: a bit taller and wider than the face box, lifted for the hair
    let (hx, hy, rx, ry) = (cx, fy + fh * 0.42, fw * 0.78, fh * 0.98);
    let feather = (fw * 0.14).max(4.0);
    let neck_top = fy + fh * 0.95;
    let shoulders = fy + fh * 1.55;
    let mut out = vec![0u8; (w * h) as usize];
    for y in 0..h {
        let yf = y as f32 + 0.5;
        // the body's half width at this row: narrow neck, then shoulders, then a little wider
        let half = if yf < neck_top {
            -1.0
        } else if yf < shoulders {
            let t = smooth((yf - neck_top) / (shoulders - neck_top));
            fw * (0.36 + (1.45 - 0.36) * t)
        } else {
            fw * (1.45 + 0.35 * ((yf - shoulders) / fh).min(1.0))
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

/// A soft blur of the frame: averaged down 8x, smoothed, and stretched back smoothly.
fn blurred(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    const K: u32 = 8;
    let (sw, sh) = ((w / K).max(1), (h / K).max(1));
    let mut small = vec![0f32; (sw * sh * 3) as usize];
    for sy in 0..sh {
        for sx in 0..sw {
            let mut acc = [0u32; 3];
            let mut n = 0;
            for y in sy * K..((sy + 1) * K).min(h) {
                for x in sx * K..((sx + 1) * K).min(w) {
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
    // two passes of a 3x3 average on the small picture: soft, with no blocks left
    for _ in 0..2 {
        let prev = small.clone();
        for sy in 0..sh as i32 {
            for sx in 0..sw as i32 {
                let mut acc = [0f32; 3];
                let mut n = 0.0;
                for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                    let (x, y) = (sx + dx, sy + dy);
                    if x >= 0 && y >= 0 && x < sw as i32 && y < sh as i32 {
                        let s = ((y as u32 * sw + x as u32) * 3) as usize;
                        for c in 0..3 {
                            acc[c] += prev[s + c];
                        }
                        n += 1.0;
                    }
                }
                let o = ((sy as u32 * sw + sx as u32) * 3) as usize;
                for c in 0..3 {
                    small[o + c] = acc[c] / n;
                }
            }
        }
    }
    let mut out = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / K as f32 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy as u32, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / K as f32 - 0.5).clamp(0.0, (sw - 1) as f32);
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
    fn the_mask_keeps_the_face_and_shoulders_not_the_corners() {
        let (w, h) = (320, 240);
        let m = person_mask(w, h, (130.0, 50.0, 60.0, 70.0));
        let at = |x: u32, y: u32| m[(y * w + x) as usize];
        assert_eq!(at(160, 85), 255, "face");
        assert!(at(160, 40) > 200, "hair above the face");
        assert!(at(160, 230) > 200, "chest");
        assert!(at(100, 200) > 200, "shoulder");
        assert_eq!(at(5, 5), 0, "top corner");
        assert_eq!(at(20, 100), 0, "beside the head");
    }

    #[test]
    fn blur_keeps_a_flat_color_and_softens_an_edge() {
        let (w, h) = (64, 48);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let o = ((y * w + x) * 4) as usize;
                let v = if x < 32 { 0 } else { 200 };
                px[o..o + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let b = blurred(w, h, &px);
        let at = |x: u32| b[((20 * w + x) * 4) as usize];
        assert!(at(2) < 10 && at(61) > 190, "far from the edge: as it was");
        assert!(at(31) > 40 && at(32) < 160, "the edge is soft: {} {}", at(31), at(32));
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
        let t = std::time::Instant::now();
        for _ in 0..10 {
            let _ = super::detect(&d, w, h, &px);
        }
        println!("detect: {:.1} ms", t.elapsed().as_secs_f32() * 100.0);
        let t = std::time::Instant::now();
        for _ in 0..10 {
            let _ = super::person_mask(w, h, (200.0, 80.0, 80.0, 95.0));
        }
        println!("mask: {:.1} ms", t.elapsed().as_secs_f32() * 100.0);
        let t = std::time::Instant::now();
        for _ in 0..10 {
            let _ = super::blurred(w, h, &px);
        }
        println!("blur: {:.1} ms", t.elapsed().as_secs_f32() * 100.0);
    }
}
