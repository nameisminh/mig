//! The mirror's background: keep the person, frost what is behind them or put a picture there.
//! The person comes from a small AI model (crate::segment, run by Windows ML). Where Windows
//! can't run it, the person is guessed from the face as described below.
//! The fallback: Windows' own face detector finds the face, and the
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
    /// the AI person model (crate::segment), loaded on first use; None: not loaded or failed
    ai: Option<crate::segment::Segmenter>,
    ai_tried: bool,
    /// the model's last answer (before it is fitted to the frame), kept for the next frame when
    /// little moves: the model runs every other frame then
    ai_last: Vec<u8>,
    ai_skip: bool,
    detector: Option<FaceDetector>,
    face: Option<Face>,
    /// how far the face moved per frame lately (x, y): carries it on through a frame or two
    /// the detector misses (fast moves blur the face)
    vel: (f32, f32),
    seen: Instant,
    /// last frame's cut-out (eased into the next where nothing moves)
    prev: Vec<u8>,
    colors: Colors,
    motion: Option<Motion>,
    /// the picture scaled to cover the frame: (its file, w, h, RGBA)
    picture: Option<(String, u32, u32, Vec<u8>)>,
}

impl Bg {
    pub fn new() -> Self {
        let detector = FaceDetector::CreateAsync().and_then(|op| op.join()).map_err(|e| crate::events::log(&format!("mirror: face detector: {e}"))).ok();
        Bg {
            detector,
            ai: None,
            ai_tried: false,
            ai_last: Vec::new(),
            ai_skip: false,
            face: None,
            vel: (0.0, 0.0),
            seen: Instant::now() - Duration::from_secs(10),
            prev: Vec::new(),
            colors: Colors::new(),
            motion: None,
            picture: None,
        }
    }

    /// The person as the AI model sees them. Loaded the first time it is needed (~0.4 s); if
    /// Windows can't load or run it, it is dropped and the face guess takes over for good.
    fn ai_mask(&mut self, w: u32, h: u32, px: &[u8]) -> Option<Vec<u8>> {
        if !self.ai_tried {
            self.ai_tried = true;
            self.ai = crate::segment::Segmenter::new().map_err(|e| crate::events::log(&format!("mirror: AI model: {e}"))).ok();
        }
        let ai = self.ai.as_ref()?;
        // little moving (under 3% of the frame): last frame's answer still fits, and the fitting
        // below follows the small move; anything more and the model looks again
        let still = self.motion.as_ref().is_some_and(|m| m.busy() < 0.03);
        self.ai_skip = still && !self.ai_skip && self.ai_last.len() == (w * h) as usize;
        if self.ai_skip {
            return Some(refine(w, h, px, &self.ai_last));
        }
        match ai.person(w, h, px) {
            // the model sees the frame at 256 x 256: its edge is right but coarse. Fitted to the
            // full-size frame's own edges (hair, shoulders), then made a little crisper
            Ok(m) => {
                let out = refine(w, h, px, &m);
                self.ai_last = m;
                Some(out)
            }
            Err(e) => {
                crate::events::log(&format!("mirror: AI model: {e}"));
                self.ai = None;
                None
            }
        }
    }

    /// Follow the face: straight to where it is when it moves (no trailing), smoothed only
    /// while it is nearly still (no shaking); missed by the detector, carried on its way a bit.
    fn track(&mut self, found: Option<Face>) {
        let recent = self.seen.elapsed() < Duration::from_millis(500);
        match (found, self.face) {
            (Some(f), Some(o)) if recent => {
                let (dx, dy) = ((f.0 + f.2 / 2.0) - (o.0 + o.2 / 2.0), (f.1 + f.3 / 2.0) - (o.1 + o.3 / 2.0));
                // a move of over ~6% of the face is a real move: take it whole
                let moved = (dx * dx + dy * dy).sqrt() / f.2.max(1.0);
                let k = (0.35 + moved * 10.0).min(1.0);
                // the center by k, the size slowly (it changes slowly anyway: keep it steady)
                let (ocx, ocy) = (o.0 + o.2 / 2.0, o.1 + o.3 / 2.0);
                let (cx, cy) = (ocx + dx * k, ocy + dy * k);
                let (fw, fh) = (o.2 + (f.2 - o.2) * 0.35, o.3 + (f.3 - o.3) * 0.35);
                self.face = Some((cx - fw / 2.0, cy - fh / 2.0, fw, fh));
                self.vel = (self.vel.0 * 0.4 + dx * 0.6, self.vel.1 * 0.4 + dy * 0.6);
                self.seen = Instant::now();
            }
            (Some(f), _) => {
                self.face = Some(f);
                self.vel = (0.0, 0.0);
                self.seen = Instant::now();
            }
            (None, Some(o)) if recent => {
                // carried on the way it was going, slowing down
                self.face = Some((o.0 + self.vel.0, o.1 + self.vel.1, o.2, o.3));
                self.vel = (self.vel.0 * 0.6, self.vel.1 * 0.6);
            }
            _ => {}
        }
    }

    /// Change `px` (w x h RGBA, opaque) in place to the chosen background.
    pub fn apply(&mut self, w: u32, h: u32, px: &mut [u8]) {
        let m = mode();
        if m == NONE {
            self.prev.clear();
            return;
        }
        // what moved since the last frame (keeps a moving edge from being eased)
        Motion::update(&mut self.motion, w, h, px);
        // the person from the AI model (~6 ms); without it, guessed from the face
        let mut mask = match self.ai_mask(w, h, px) {
            Some(m) => m,
            None => {
                // the face, every frame (half size: ~4 ms)
                let found = self.detector.as_ref().and_then(|d| detect(d, w, h, px));
                self.track(found);
                // nobody there for a moment: show the room as it is rather than a guess
                let Some(face) = self.face.filter(|_| self.seen.elapsed() < Duration::from_millis(1200)) else {
                    self.prev.clear();
                    return;
                };
                cut_out(w, h, px, face, &mut self.colors, self.motion.as_ref())
            }
        };
        // ease over frames where nothing moves (steady edges); where it moves, this frame as it is
        if self.prev.len() == mask.len() {
            for y in 0..h {
                for x in 0..w {
                    let i = (y * w + x) as usize;
                    let still = 255 - self.motion.as_ref().map_or(0, |m| m.at(x, y)) as u32;
                    // still: 3 parts new to 2 old; moving: all new
                    let old = 2 * still;
                    mask[i] = ((mask[i] as u32 * (1275 - old) + self.prev[i] as u32 * old) / 1275) as u8;
                }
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

/// Colors seen on the person and in the room, 4 bits per channel, kept across frames (older
/// frames count less) so one dark or blurry frame doesn't throw the edge off.
struct Colors {
    fg: Vec<f32>,
    bg: Vec<f32>,
}

impl Colors {
    fn new() -> Self {
        Colors { fg: vec![0.0; 4096], bg: vec![0.0; 4096] }
    }
}

/// What moved since the last frame, at a quarter of the size: 0..255 per cell.
struct Motion {
    w: u32,
    h: u32,
    gray: Vec<u8>,
    moved: Vec<u8>,
}

impl Motion {
    /// The frame in gray at a quarter size (each cell the average of 4x4 pixels: little noise).
    fn small_gray(w: u32, h: u32, px: &[u8]) -> (u32, u32, Vec<u8>) {
        let (mw, mh) = ((w / 4).max(1), (h / 4).max(1));
        let mut g = vec![0u8; (mw * mh) as usize];
        for my in 0..mh {
            for mx in 0..mw {
                let mut acc = 0u32;
                for y in my * 4..(my * 4 + 4).min(h) {
                    for x in mx * 4..(mx * 4 + 4).min(w) {
                        let p = &px[((y * w + x) * 4) as usize..][..3];
                        acc += (p[0] as u32 * 77 + p[1] as u32 * 150 + p[2] as u32 * 29) >> 8;
                    }
                }
                g[(my * mw + mx) as usize] = (acc / 16) as u8;
            }
        }
        (mw, mh, g)
    }

    /// Compare with the last frame; None the first time (nothing to compare with).
    fn update(prev: &mut Option<Motion>, w: u32, h: u32, px: &[u8]) {
        let (mw, mh, gray) = Self::small_gray(w, h, px);
        match prev {
            Some(m) if m.w == mw && m.h == mh => {
                for (i, (g, o)) in gray.iter().zip(&m.gray).enumerate() {
                    // camera noise stays under ~10 after averaging; a moving hand or head is far over
                    let d = g.abs_diff(*o) as u32;
                    let now = (d.saturating_sub(10) * 12).min(255) as u8;
                    // a moving spot stays marked a little while, so the edge doesn't snap back at once
                    m.moved[i] = now.max((m.moved[i] as u32 * 3 / 5) as u8);
                }
                m.gray = gray;
            }
            _ => *prev = Some(Motion { w: mw, h: mh, moved: vec![0; gray.len()], gray }),
        }
    }

    fn at(&self, x: u32, y: u32) -> u8 {
        self.moved[((y / 4).min(self.h - 1) * self.w + (x / 4).min(self.w - 1)) as usize]
    }

    /// The part of the frame that is moving now (0..1).
    fn busy(&self) -> f32 {
        self.moved.iter().filter(|&&m| m > 64).count() as f32 / self.moved.len().max(1) as f32
    }
}

/// The person, 0..255 per pixel: the guess from the face, fitted to the picture's colors; what
/// moves close to the person (a raised hand, swinging hair) leans toward being the person.
fn cut_out(w: u32, h: u32, px: &[u8], face: Face, colors: &mut Colors, motion: Option<&Motion>) -> Vec<u8> {
    // the guess, and a narrower and a wider one: inside the narrow one is surely the person,
    // outside the wide one surely the room; the band between is decided by color and motion.
    // `reach`: how far a moving hand can be and still count
    let guess = person_mask(w, h, face, 1.0);
    let sure_in = person_mask(w, h, face, 0.72);
    let maybe = person_mask(w, h, face, 1.35);
    let reach = person_mask(w, h, face, 1.9);
    let bin = |p: &[u8]| ((p[0] as usize >> 4) << 8) | ((p[1] as usize >> 4) << 4) | (p[2] as usize >> 4);
    // this frame's colors, from every other pixel, added to what the last frames taught
    for v in colors.fg.iter_mut().chain(colors.bg.iter_mut()) {
        *v *= 0.75;
    }
    for y in (0..h).step_by(2) {
        for x in (0..w).step_by(2) {
            let i = (y * w + x) as usize;
            let moving = motion.map_or(0, |m| m.at(x, y));
            let b = bin(&px[i * 4..i * 4 + 3]);
            if sure_in[i] == 255 {
                colors.fg[b] += 1.0;
            } else if reach[i] == 0 && moving < 60 {
                // the room: far from the person and still (someone walking behind isn't learned as room)
                colors.bg[b] += 1.0;
            }
        }
    }
    let (nf, nb): (f32, f32) = (colors.fg.iter().sum(), colors.bg.iter().sum());
    if nf < 50.0 || nb < 50.0 {
        return guess; // too little to learn from (face at the frame's edge): the plain guess
    }
    let mut out = guess;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            if sure_in[i] == 255 || reach[i] == 0 {
                out[i] = if sure_in[i] == 255 { 255 } else { 0 };
                continue;
            }
            // how likely the guess says, raised where something moves next to the person
            let mut prior = if maybe[i] > 0 { out[i] as f32 / 255.0 } else { 0.0 };
            if let Some(m) = motion {
                let mv = m.at(x, y) as f32 / 255.0;
                prior = prior.max(mv * 0.8 * (reach[i] as f32 / 255.0));
            }
            let prior = prior.clamp(0.04, 0.94);
            // ... weighed with how likely this color is the person's or the room's
            let b = bin(&px[i * 4..i * 4 + 3]);
            let pf = (colors.fg[b] + 0.5) / nf;
            let pb = (colors.bg[b] + 0.5) / nb;
            let post = pf * prior / (pf * prior + pb * (1.0 - prior));
            out[i] = (post * 255.0).round() as u8;
        }
    }
    soften(w, h, &mut out);
    out
}

/// Two passes of a 3x3 average: no speckles, soft edges.
/// A coarse person mask fitted to the frame's own edges: a guided filter (He, Sun & Tang),
/// with the frame in gray as the guide. Near an edge in the picture the mask takes that edge's
/// shape (a strand of hair, the line of a shoulder); in flat areas it stays as it was. Then the
/// soft band is narrowed so the cut-out reads crisp, not hazy.
fn refine(w: u32, h: u32, px: &[u8], mask: &[u8]) -> Vec<u8> {
    let (wu, hu) = (w as usize, h as usize);
    let guide: Vec<f32> = px.chunks_exact(4).map(|p| (p[0] as f32 * 0.299 + p[1] as f32 * 0.587 + p[2] as f32 * 0.114) / 255.0).collect();
    // the fast guided filter: the line fitted in each window (a, b) is worked out at half size,
    // where it changes slowly anyway, then spread back and applied to the full-size picture
    let s = if wu >= 320 && hu >= 240 { 2 } else { 1 };
    let (lw, lh) = (wu / s, hu / s);
    let shrink = |src: &dyn Fn(usize) -> f32| -> Vec<f32> {
        let mut out = vec![0f32; lw * lh];
        for y in 0..lh {
            for x in 0..lw {
                let mut acc = 0.0;
                for dy in 0..s {
                    for dx in 0..s {
                        acc += src((y * s + dy) * wu + x * s + dx);
                    }
                }
                out[y * lw + x] = acc / (s * s) as f32;
            }
        }
        out
    };
    let gi = shrink(&|k| guide[k]);
    let p = shrink(&|k| mask[k] as f32 / 255.0);
    // window radius ~1% of the width (4 px at 480), and how much an edge must stand out
    let r = ((wu / 120).max(2) / s).max(1);
    let eps = 0.004;
    let n = lw * lh;
    let ip: Vec<f32> = gi.iter().zip(&p).map(|(a, b)| a * b).collect();
    let ii: Vec<f32> = gi.iter().map(|a| a * a).collect();
    let (mi, mp, mip, mii) = (box_mean(lw, lh, &gi, r), box_mean(lw, lh, &p, r), box_mean(lw, lh, &ip, r), box_mean(lw, lh, &ii, r));
    let mut a = vec![0f32; n];
    let mut b = vec![0f32; n];
    for k in 0..n {
        let var = mii[k] - mi[k] * mi[k];
        let cov = mip[k] - mi[k] * mp[k];
        a[k] = cov / (var + eps);
        b[k] = mp[k] - a[k] * mi[k];
    }
    let (ma, mb) = (box_mean(lw, lh, &a, r), box_mean(lw, lh, &b, r));
    // where each column / row falls between the half-size ones (cell centers)
    let place = |i: usize, len: usize| {
        let f = ((i as f32 + 0.5) / s as f32 - 0.5).clamp(0.0, (len - 1) as f32);
        (f as usize, (f as usize + 1).min(len - 1), f.fract())
    };
    let cols: Vec<(usize, usize, f32)> = (0..wu).map(|x| place(x, lw)).collect();
    let mut out = vec![0u8; wu * hu];
    let (mut ra, mut rb) = (vec![0f32; lw], vec![0f32; lw]);
    for y in 0..hu {
        // this row of a and b, between the two half-size rows around it
        let (y0, y1, ty) = place(y, lh);
        for x in 0..lw {
            ra[x] = ma[y0 * lw + x] * (1.0 - ty) + ma[y1 * lw + x] * ty;
            rb[x] = mb[y0 * lw + x] * (1.0 - ty) + mb[y1 * lw + x] * ty;
        }
        for (x, &(x0, x1, tx)) in cols.iter().enumerate() {
            let k = y * wu + x;
            let v = (ra[x0] * (1.0 - tx) + ra[x1] * tx) * guide[k] + rb[x0] * (1.0 - tx) + rb[x1] * tx;
            // crisper: 0.25 .. 0.75 spread to 0 .. 1, smoothly
            let t = ((v - 0.25) / 0.5).clamp(0.0, 1.0);
            out[k] = (smooth(t) * 255.0).round() as u8;
        }
    }
    out
}

/// The mean of each (2r+1)² window, clipped at the edges: two sliding sums, across then down.
fn box_mean(w: usize, h: usize, src: &[f32], r: usize) -> Vec<f32> {
    let mut tmp = vec![0f32; w * h];
    for y in 0..h {
        let row = &src[y * w..(y + 1) * w];
        let mut sum: f32 = row[..(r + 1).min(w)].iter().sum();
        for x in 0..w {
            let (lo, hi) = (x.saturating_sub(r), (x + r).min(w - 1));
            tmp[y * w + x] = sum / (hi - lo + 1) as f32;
            if x + r + 1 < w {
                sum += row[x + r + 1];
            }
            if x >= r {
                sum -= row[x - r];
            }
        }
    }
    let mut out = vec![0f32; w * h];
    for x in 0..w {
        let mut sum: f32 = (0..(r + 1).min(h)).map(|y| tmp[y * w + x]).sum();
        for y in 0..h {
            let (lo, hi) = (y.saturating_sub(r), (y + r).min(h - 1));
            out[y * w + x] = sum / (hi - lo + 1) as f32;
            if y + r + 1 < h {
                sum += tmp[(y + r + 1) * w + x];
            }
            if y >= r {
                sum -= tmp[(y - r) * w + x];
            }
        }
    }
    out
}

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
        let m = cut_out(w, h, &px, (130.0, 50.0, 60.0, 70.0), &mut Colors::new(), None);
        let at = |x: u32, y: u32| m[(y * w + x) as usize];
        assert!(at(66, 220) > 180, "the person's side, past the guess: {}", at(66, 220));
        assert!(at(52, 220) < 60, "the room beside it: {}", at(52, 220));
        assert!(at(160, 90) > 240, "face");
        assert!(at(10, 10) < 10, "corner");
    }

    /// A frame: light room, dark person (head + shoulders), and maybe a dark raised hand.
    fn scene(w: u32, h: u32, hand: Option<(u32, u32)>) -> Vec<u8> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let person = (y > 40 && (130..190).contains(&x)) || (y > 150 && (80..240).contains(&x));
                let hand = hand.is_some_and(|(hx, hy)| (hx..hx + 24).contains(&x) && (hy..hy + 30).contains(&y));
                let v = if person || hand { 40 } else { 220 };
                let o = ((y * w + x) * 4) as usize;
                px[o..o + 4].copy_from_slice(&[v, v / 2, v, 255]);
            }
        }
        px
    }

    #[test]
    fn a_moving_hand_beside_the_head_stays_with_the_person() {
        let (w, h) = (320u32, 240u32);
        let face = (130.0, 50.0, 60.0, 70.0);
        let (mut colors, mut motion) = (Colors::new(), None);
        // the hand comes up beside the head, outside the guess
        let mut m = Vec::new();
        for hy in [120u32, 100, 80] {
            let px = scene(w, h, Some((70, hy)));
            Motion::update(&mut motion, w, h, &px);
            m = cut_out(w, h, &px, face, &mut colors, motion.as_ref());
        }
        let at = |x: u32, y: u32| m[(y * w + x) as usize];
        assert!(at(82, 95) > 150, "the moving hand: {}", at(82, 95));
        assert!(at(30, 95) < 30, "the still room beside it: {}", at(30, 95));
        // and with nothing moving there, that spot is room
        let still = scene(w, h, None);
        let m = cut_out(w, h, &still, face, &mut Colors::new(), None);
        assert!(m[(95 * w + 82) as usize] < 60, "no hand: room");
    }

    #[test]
    fn the_face_follows_a_fast_move_without_trailing() {
        let mut bg = Bg { ai: None, ai_tried: true, ai_last: Vec::new(), ai_skip: false, detector: None, face: None, vel: (0.0, 0.0), seen: Instant::now(), prev: Vec::new(), colors: Colors::new(), motion: None, picture: None };
        bg.track(Some((100.0, 50.0, 60.0, 70.0)));
        // a big move: taken whole
        bg.track(Some((140.0, 50.0, 60.0, 70.0)));
        let f = bg.face.unwrap();
        assert!((f.0 - 140.0).abs() < 1.0, "x {}", f.0);
        // a tiny wobble: smoothed
        bg.track(Some((141.0, 50.0, 60.0, 70.0)));
        let g = bg.face.unwrap();
        assert!(g.0 > 140.0 && g.0 < 140.9, "x {}", g.0);
        // missed while moving: carried on the way it went
        bg.track(Some((170.0, 50.0, 60.0, 70.0)));
        let before = bg.face.unwrap().0;
        bg.track(None);
        assert!(bg.face.unwrap().0 > before + 5.0, "carried on");
    }

    #[test]
    fn refine_snaps_a_coarse_edge_to_the_picture() {
        // the picture: dark person left of x = 40, light room right of it; the model's mask
        // edge is coarse, a ramp from x = 30 to x = 50
        let (w, h) = (80u32, 20u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut mask = vec![0u8; (w * h) as usize];
        for y in 0..h {
            for x in 0..w {
                let o = ((y * w + x) * 4) as usize;
                let v = if x < 40 { 30 } else { 220 };
                px[o..o + 4].copy_from_slice(&[v, v, v, 255]);
                mask[(y * w + x) as usize] = ((50.0 - x as f32) / 20.0 * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
        let m = refine(w, h, &px, &mask);
        let at = |x: u32| m[(10 * w + x) as usize];
        assert!(at(37) > 220, "just inside the real edge: {}", at(37));
        assert!(at(43) < 35, "just outside it: {}", at(43));
        assert!(at(5) > 250 && at(75) < 5, "far from it: as it was");
    }

    #[test]
    fn box_mean_averages_windows() {
        let v: Vec<f32> = (0..25).map(|i| i as f32).collect();
        let m = box_mean(5, 5, &v, 1);
        assert!((m[12] - 12.0).abs() < 1e-4, "middle: {}", m[12]);
        assert!((m[0] - 3.0).abs() < 1e-4, "corner: mean of 0, 1, 5, 6 = {}", m[0]);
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
        let mut colors = super::Colors::new();
        let mut motion = None;
        super::Motion::update(&mut motion, w, h, &px);
        time("motion", &mut || super::Motion::update(&mut motion, w, h, &px));
        time("cut_out", &mut || drop(super::cut_out(w, h, &px, (200.0, 80.0, 80.0, 95.0), &mut colors, motion.as_ref())));
        let mask: Vec<u8> = (0..w * h).map(|i| (i % 256) as u8).collect();
        time("refine", &mut || drop(super::refine(w, h, &px, &mask)));
        time("frost 0", &mut || drop(super::frosted(w, h, &px, 0.0)));
        time("frost 1", &mut || drop(super::frosted(w, h, &px, 1.0)));
    }
}
