//! How mig hands its Mirror frames to the virtual camera: one named shared-memory block,
//! shared by mig (it writes) and the camera's media source in Windows' Frame Server (it reads).
//! This file is compiled into both: the `vcam` DLL and mig itself (`src/vcam.rs`).
//!
//! The block is a 64-byte header and one frame of up to MAX_W x MAX_H RGBA pixels. A sequence
//! number guards the frame (a seqlock): odd while mig writes, even when the frame is whole. The
//! reader copies the frame and keeps the copy only if the number did not move meanwhile. The
//! camera also writes the time it last handed a frame to an app, so mig knows the camera is in
//! use and keeps its own camera on even with the Mirror page closed.
//!
//! The camera's media source runs as a service (LOCAL SERVICE): it makes the block in the
//! `Global\` namespace (an ordinary app may not) and lets everyone open it; mig only opens it.

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering, fence};

/// the shared block's name (made by the camera, opened by mig)
pub const MAP_NAME: &str = "Global\\mig.vcam.1";
/// the friendly name apps show
pub const CAMERA_NAME: &str = "mig Camera";
/// the media source's COM class (the DLL's CLSID)
pub const CLSID: u128 = 0x7c073077_59ba_405e_a18f_9de6e042e6cf;
pub const CLSID_STR: &str = "{7C073077-59BA-405E-A18F-9DE6E042E6CF}";

/// "MIGV"
pub const MAGIC: u32 = u32::from_le_bytes(*b"MIGV");
pub const HEADER: usize = 64;
/// the largest frame mig may write
pub const MAX_W: u32 = 1280;
pub const MAX_H: u32 = 720;
pub const MAP_SIZE: usize = HEADER + (MAX_W * MAX_H * 4) as usize;

/// what the camera gives apps: NV12, 1280 x 720, 30 frames a second
pub const OUT_W: u32 = 1280;
pub const OUT_H: u32 = 720;
pub const FPS: u32 = 30;
pub const NV12_SIZE: usize = (OUT_W * OUT_H * 3 / 2) as usize;

/// the frame is mirrored (as the Mirror page shows it): the camera flips it back
pub const MIRRORED: u32 = 1;
/// a frame older than this is stale: mig stopped feeding, the camera shows its placeholder
pub const STALE_MS: u64 = 1500;
/// the camera handed a frame to an app within this: it is in use
pub const IN_USE_MS: u64 = 2500;

const O_MAGIC: usize = 0;
const O_SEQ: usize = 4;
const O_W: usize = 8;
const O_H: usize = 12;
const O_FLAGS: usize = 16;
const O_WRITER: usize = 24;
const O_READER: usize = 32;

/// A frame read back: its size, flags and when mig wrote it (milliseconds since boot).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub flags: u32,
    pub seq: u32,
    pub at_ms: u64,
}

/// A view of the shared block (or of any 8-byte aligned memory of MAP_SIZE bytes, in tests).
pub struct Shared {
    base: *mut u8,
}

unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

impl Shared {
    /// # Safety
    /// `base` points to at least MAP_SIZE writable bytes, 8-byte aligned, alive as long as this.
    pub unsafe fn new(base: *mut u8) -> Self {
        let s = Shared { base };
        // a new block is all zeros: stamp it (both sides may, the result is the same)
        if s.u32(O_MAGIC).load(Ordering::Acquire) != MAGIC {
            s.u32(O_MAGIC).store(MAGIC, Ordering::Release);
        }
        s
    }

    /// The start of the block (to unmap it).
    pub fn base(&self) -> *mut u8 {
        self.base
    }

    fn u32(&self, o: usize) -> &AtomicU32 {
        unsafe { &*(self.base.add(o) as *const AtomicU32) }
    }

    fn u64(&self, o: usize) -> &AtomicU64 {
        unsafe { &*(self.base.add(o) as *const AtomicU64) }
    }

    /// mig: write a frame of RGBA pixels (alpha ignored). False when it does not fit.
    pub fn write(&self, w: u32, h: u32, flags: u32, rgba: &[u8], now_ms: u64) -> bool {
        let n = (w as usize) * (h as usize) * 4;
        if w == 0 || h == 0 || w > MAX_W || h > MAX_H || rgba.len() < n {
            return false;
        }
        let seq = self.u32(O_SEQ);
        // odd while writing (a writer that died mid-frame left it odd: start from even)
        let s = seq.load(Ordering::Relaxed) & !1;
        seq.store(s.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        self.u32(O_W).store(w, Ordering::Relaxed);
        self.u32(O_H).store(h, Ordering::Relaxed);
        self.u32(O_FLAGS).store(flags, Ordering::Relaxed);
        unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), self.base.add(HEADER), n) };
        self.u64(O_WRITER).store(now_ms, Ordering::Relaxed);
        // skip 0 on wrap: 0 means "never written"
        let end = match s.wrapping_add(2) {
            0 => 2,
            e => e,
        };
        seq.store(end, Ordering::Release);
        true
    }

    /// The sequence number of the newest whole frame (0: none yet; odd: being written).
    pub fn seq(&self) -> u32 {
        self.u32(O_SEQ).load(Ordering::Acquire)
    }

    /// camera: copy the newest whole frame into `out` (resized to w * h * 4).
    pub fn read(&self, out: &mut Vec<u8>) -> Option<Frame> {
        let seq = self.u32(O_SEQ);
        for _ in 0..4 {
            let s1 = seq.load(Ordering::Acquire);
            if s1 == 0 {
                return None;
            }
            if s1 & 1 == 1 {
                std::thread::yield_now();
                continue;
            }
            let w = self.u32(O_W).load(Ordering::Relaxed);
            let h = self.u32(O_H).load(Ordering::Relaxed);
            let flags = self.u32(O_FLAGS).load(Ordering::Relaxed);
            let at_ms = self.u64(O_WRITER).load(Ordering::Relaxed);
            if w == 0 || h == 0 || w > MAX_W || h > MAX_H {
                return None;
            }
            let n = (w * h * 4) as usize;
            out.resize(n, 0);
            unsafe { std::ptr::copy_nonoverlapping(self.base.add(HEADER), out.as_mut_ptr(), n) };
            fence(Ordering::Acquire);
            if seq.load(Ordering::Relaxed) == s1 {
                return Some(Frame {
                    w,
                    h,
                    flags,
                    seq: s1,
                    at_ms,
                });
            }
        }
        None
    }

    /// When mig last wrote a frame.
    pub fn writer_ms(&self) -> u64 {
        self.u64(O_WRITER).load(Ordering::Relaxed)
    }

    /// camera: "an app just took a frame".
    pub fn touch_reader(&self, now_ms: u64) {
        self.u64(O_READER).store(now_ms, Ordering::Relaxed);
    }

    /// When the camera last handed a frame to an app.
    pub fn reader_ms(&self) -> u64 {
        self.u64(O_READER).load(Ordering::Relaxed)
    }

    /// mig: is an app using the camera right now?
    pub fn in_use(&self, now_ms: u64) -> bool {
        let r = self.reader_ms();
        r != 0 && now_ms.saturating_sub(r) < IN_USE_MS
    }
}

/// BT.601 limited range, as webcams send it.
fn yuv(r: i32, g: i32, b: i32) -> (u8, u8, u8) {
    let y = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
    let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
    let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
    (
        y.clamp(16, 235) as u8,
        u.clamp(16, 240) as u8,
        v.clamp(16, 240) as u8,
    )
}

/// Scale an RGBA frame to fill OUT_W x OUT_H (cut to its shape from the middle, smoothly) and
/// turn it into NV12: OUT_H rows of Y, then OUT_H / 2 rows of interleaved U, V. A mirrored frame
/// is flipped back, so the other side of the call sees you the right way round.
pub fn to_nv12(src: &[u8], sw: u32, sh: u32, flags: u32, out: &mut [u8]) {
    let (ow, oh) = (OUT_W as usize, OUT_H as usize);
    if out.len() < NV12_SIZE {
        return;
    }
    if sw == 0 || sh == 0 || src.len() < (sw * sh * 4) as usize {
        placeholder(out);
        return;
    }
    // the part of the source with the output's shape
    let (cw, ch) = if sw as u64 * oh as u64 > sh as u64 * ow as u64 {
        ((sh as u64 * ow as u64 / oh as u64) as u32, sh)
    } else {
        (sw, (sw as u64 * oh as u64 / ow as u64) as u32)
    };
    let (cw, ch) = (cw.clamp(1, sw), ch.clamp(1, sh));
    let (x0, y0) = ((sw - cw) / 2, (sh - ch) / 2);
    let flip = flags & MIRRORED != 0;
    // where each output column / row samples, in 16.16 fixed point (pixel centers lined up)
    let map = |n_out: usize, n_in: u32, off: u32| -> Vec<(usize, usize, u32)> {
        (0..n_out)
            .map(|i| {
                let f = ((i as f64 + 0.5) * n_in as f64 / n_out as f64 - 0.5).max(0.0);
                let a = (f as u32).min(n_in - 1);
                let b = (a + 1).min(n_in - 1);
                let t = ((f - a as f64) * 65536.0) as u32;
                ((off + a) as usize, (off + b) as usize, t.min(65535))
            })
            .collect()
    };
    let mut xs = map(ow, cw, x0);
    if flip {
        // column i shows the source's column from the other side
        for p in xs.iter_mut() {
            let (a, b, t) = *p;
            *p = (sw as usize - 1 - a, sw as usize - 1 - b, t);
        }
    }
    let ys = map(oh, ch, y0);
    let row = sw as usize * 4;
    let px = |x: &(usize, usize, u32), y: &(usize, usize, u32)| -> (i32, i32, i32) {
        let (xa, xb, tx) = (x.0 * 4, x.1 * 4, x.2 as i64);
        let (ra, rb, ty) = (y.0 * row, y.1 * row, y.2 as i64);
        let mut c = [0i32; 3];
        for (k, v) in c.iter_mut().enumerate() {
            let p00 = src[ra + xa + k] as i64;
            let p01 = src[ra + xb + k] as i64;
            let p10 = src[rb + xa + k] as i64;
            let p11 = src[rb + xb + k] as i64;
            let top = p00 * (65536 - tx) + p01 * tx;
            let bot = p10 * (65536 - tx) + p11 * tx;
            *v = (((top >> 16) * (65536 - ty) + (bot >> 16) * ty) >> 16) as i32;
        }
        (c[0], c[1], c[2])
    };
    let (ys_plane, uv_plane) = out.split_at_mut(ow * oh);
    for j in (0..oh).step_by(2) {
        for i in (0..ow).step_by(2) {
            let mut sum = (0, 0, 0);
            for (dj, di) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let (r, g, b) = px(&xs[i + di], &ys[j + dj]);
                ys_plane[(j + dj) * ow + i + di] = yuv(r, g, b).0;
                sum = (sum.0 + r, sum.1 + g, sum.2 + b);
            }
            let (_, u, v) = yuv(sum.0 / 4, sum.1 / 4, sum.2 / 4);
            let o = (j / 2) * ow + i;
            uv_plane[o] = u;
            uv_plane[o + 1] = v;
        }
    }
}

/// What apps see while mig is not feeding: a dark frame with the island (a pill) in the middle.
pub fn placeholder(out: &mut [u8]) {
    let (ow, oh) = (OUT_W as usize, OUT_H as usize);
    if out.len() < NV12_SIZE {
        return;
    }
    let (ys, uv) = out.split_at_mut(ow * oh);
    ys.fill(22);
    uv[..ow * oh / 2].fill(128);
    // the pill: 360 x 96, round ends
    let (pw, ph) = (360.0f32, 96.0f32);
    let (cx, cy) = (ow as f32 / 2.0, oh as f32 / 2.0);
    let r = ph / 2.0;
    for y in (cy - r) as usize..(cy + r) as usize {
        for x in (cx - pw / 2.0) as usize..(cx + pw / 2.0) as usize {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // distance outside the pill's middle line
            let dx = (fx - cx).abs() - (pw / 2.0 - r);
            let d = (dx.max(0.0).powi(2) + (fy - cy).powi(2)).sqrt();
            if d <= r {
                // a soft edge
                let k = (r - d).min(1.0);
                ys[y * ow + x] = (22.0 + (5.0 - 22.0) * k) as u8;
            }
        }
    }
    // two eyes, like the island's
    for ex in [cx - 34.0, cx + 34.0] {
        for y in (cy - 16.0) as usize..(cy + 16.0) as usize {
            for x in (ex - 10.0) as usize..(ex + 10.0) as usize {
                let (fx, fy) = (x as f32 + 0.5 - ex, y as f32 + 0.5 - cy);
                if (fx / 10.0).powi(2) + (fy / 16.0).powi(2) <= 1.0 {
                    ys[y * ow + x] = 225;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Vec<u64> {
        vec![0u64; MAP_SIZE.div_ceil(8)]
    }

    #[test]
    fn a_written_frame_reads_back() {
        let mut mem = block();
        let s = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        let mut out = Vec::new();
        assert_eq!(s.read(&mut out), None, "nothing written yet");
        let px: Vec<u8> = (0..4 * 3 * 4).map(|i| i as u8).collect();
        assert!(s.write(4, 3, MIRRORED, &px, 1234));
        let f = s.read(&mut out).unwrap();
        assert_eq!((f.w, f.h, f.flags, f.at_ms), (4, 3, MIRRORED, 1234));
        assert_eq!(out, px);
        assert_eq!(f.seq % 2, 0);
        // a second frame moves the sequence on
        assert!(s.write(2, 2, 0, &[9; 16], 2000));
        let g = s.read(&mut out).unwrap();
        assert!(g.seq > f.seq);
        assert_eq!(out, vec![9; 16]);
    }

    #[test]
    fn frames_that_do_not_fit_are_refused() {
        let mut mem = block();
        let s = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        assert!(!s.write(0, 10, 0, &[], 1));
        assert!(!s.write(MAX_W + 1, 1, 0, &vec![0; (MAX_W as usize + 1) * 4], 1));
        assert!(!s.write(4, 4, 0, &[0; 10], 1), "too few pixels");
        assert_eq!(s.seq(), 0);
    }

    #[test]
    fn a_frame_being_written_is_not_read() {
        let mut mem = block();
        let s = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        assert!(s.write(1, 1, 0, &[1, 2, 3, 4], 5));
        // a writer stopped half way: the sequence is odd
        s.u32(O_SEQ).fetch_add(1, Ordering::SeqCst);
        let mut out = Vec::new();
        assert_eq!(s.read(&mut out), None);
        // the next write recovers
        assert!(s.write(1, 1, 0, &[5, 6, 7, 8], 6));
        assert_eq!(s.read(&mut out).map(|f| f.at_ms), Some(6));
        assert_eq!(out, [5, 6, 7, 8]);
    }

    #[test]
    fn the_sequence_skips_zero_when_it_wraps() {
        let mut mem = block();
        let s = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        s.u32(O_SEQ).store(u32::MAX - 1, Ordering::SeqCst);
        assert!(s.write(1, 1, 0, &[0; 4], 1));
        assert_ne!(s.seq(), 0);
        assert_eq!(s.seq() % 2, 0);
    }

    #[test]
    fn in_use_follows_the_reader() {
        let mut mem = block();
        let s = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        assert!(!s.in_use(10_000), "never read");
        s.touch_reader(10_000);
        assert!(s.in_use(10_000 + IN_USE_MS - 1));
        assert!(!s.in_use(10_000 + IN_USE_MS));
    }

    #[test]
    fn a_second_view_sees_the_same_block() {
        let mut mem = block();
        let a = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        let b = unsafe { Shared::new(mem.as_mut_ptr() as *mut u8) };
        a.write(2, 1, 0, &[1; 8], 77);
        b.touch_reader(88);
        let mut out = Vec::new();
        assert_eq!(b.read(&mut out).unwrap().at_ms, 77);
        assert_eq!(a.reader_ms(), 88);
    }

    #[test]
    fn nv12_of_a_flat_color() {
        // pure white, any size: Y 235, U = V = 128 everywhere
        let px = vec![255u8; 64 * 36 * 4];
        let mut out = vec![0u8; NV12_SIZE];
        to_nv12(&px, 64, 36, 0, &mut out);
        let (y, uv) = out.split_at(OUT_W as usize * OUT_H as usize);
        assert!(y.iter().all(|&v| v == 235));
        assert!(uv.iter().all(|&v| v == 128));
    }

    #[test]
    fn nv12_flips_a_mirrored_frame_back() {
        // left half black, right half white (as stored)
        let (w, h) = (16u32, 9u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in w / 2..w {
                let o = ((y * w + x) * 4) as usize;
                px[o..o + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        let mut out = vec![0u8; NV12_SIZE];
        let row = OUT_H as usize / 2 * OUT_W as usize;
        to_nv12(&px, w, h, 0, &mut out);
        assert!(
            out[row + 10] < 40 && out[row + OUT_W as usize - 10] > 200,
            "as stored"
        );
        to_nv12(&px, w, h, MIRRORED, &mut out);
        assert!(
            out[row + 10] > 200 && out[row + OUT_W as usize - 10] < 40,
            "flipped back"
        );
    }

    #[test]
    fn nv12_cuts_a_square_frame_to_wide() {
        // a square with a red band at the very top and bottom: cut away when filling 16:9
        let (w, h) = (100u32, 100u32);
        let mut px = vec![128u8; (w * h * 4) as usize];
        for y in (0..5).chain(95..100) {
            for x in 0..w {
                let o = ((y * w + x) * 4) as usize;
                px[o..o + 4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        let mut out = vec![0u8; NV12_SIZE];
        to_nv12(&px, w, h, 0, &mut out);
        let y = &out[..(OUT_W * OUT_H) as usize];
        let grey = yuv(128, 128, 128).0;
        assert!(y.iter().all(|&v| v == grey), "the red bands are cut off");
    }

    #[test]
    fn the_placeholder_is_dark_with_eyes() {
        let mut out = vec![0u8; NV12_SIZE];
        placeholder(&mut out);
        let ow = OUT_W as usize;
        assert_eq!(out[0], 22);
        let (cx, cy) = (OUT_W as usize / 2, OUT_H as usize / 2);
        assert_eq!(out[cy * ow + cx - 34], 225, "an eye");
        assert!(out[cy * ow + cx] < 10, "the pill");
        assert!(
            out[(OUT_W * OUT_H) as usize..NV12_SIZE]
                .iter()
                .all(|&v| v == 128)
        );
    }
}
