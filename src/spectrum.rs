//! What the music sounds like right now, low notes to high: the computer's sound (loopback)
//! split into bands, each 0..1. The island's wave rises where the song is (bass on the left,
//! treble on the right). Only runs while the wave wants it.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::Media::Audio::eRender;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

use crate::record::Source;

/// How many bands, low to high.
pub const BANDS: usize = 16;
/// Samples per look (48 kHz mono): ~21 ms, about 47 Hz per FFT bin.
const N: usize = 1024;
const RATE: f32 = 48_000.0;
/// Lowest and highest pitch shown (Hz).
const LO: f32 = 50.0;
const HI: f32 = 9_000.0;
/// How many dB below the loudest band still shows.
const RANGE: f32 = 24.0;

static WANT: AtomicBool = AtomicBool::new(false);
static OUT: Mutex<[f32; BANDS]> = Mutex::new([0.0; BANDS]);

/// The wave is showing (true) or not: the capture runs only while it is.
pub fn want(on: bool) {
    WANT.store(on, Ordering::Relaxed);
}

/// The bands now, low to high, 0..1 (all 0 when quiet or not running).
pub fn bands() -> [f32; BANDS] {
    *OUT.lock().unwrap()
}

pub fn spawn() {
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut src: Option<Source> = None;
        let mut seen = u32::MAX;
        let mut mono: VecDeque<f32> = VecDeque::with_capacity(N * 2);
        let mut a = Analyzer::default();
        loop {
            if !WANT.load(Ordering::Relaxed) {
                if src.take().is_some() {
                    *OUT.lock().unwrap() = [0.0; BANDS];
                    a = Analyzer::default();
                    mono.clear();
                }
                std::thread::sleep(Duration::from_millis(150));
                continue;
            }
            // a new default output device (headphones plugged in): listen to that one instead
            let g = crate::audio::DEVICE_GEN.load(Ordering::Relaxed);
            if src.is_none() || g != seen {
                seen = g;
                src = Source::open(eRender).map_err(|e| crate::events::log(&format!("spectrum: {e:?}"))).ok();
                if src.is_none() {
                    std::thread::sleep(Duration::from_secs(2));
                    continue;
                }
            }
            if let Some(s) = &mut src {
                s.drain();
                // stereo 16-bit -> mono -1..1
                while s.buf.len() >= 2 {
                    let (l, r) = (s.buf.pop_front().unwrap(), s.buf.pop_front().unwrap());
                    mono.push_back((l as f32 + r as f32) / 65536.0);
                }
                while mono.len() > N {
                    mono.pop_front();
                }
            }
            if mono.len() == N {
                let (x, y) = mono.as_slices();
                let mut buf = [0.0f32; N];
                buf[..x.len()].copy_from_slice(x);
                buf[x.len()..].copy_from_slice(y);
                let v = a.step(&buf);
                *OUT.lock().unwrap() = v;
                // Debug: what the wave is fed, about twice a second (needs ISLAND_LOG)
                if std::env::var_os("ISLAND_SPECTRUM").is_some() && a.n % 30 == 0 {
                    let bars: String = v.iter().map(|x| b" .:-=+*#%@"[(x * 9.0).round() as usize] as char).collect();
                    crate::events::log(&format!("spectrum [{bars}] top {:.0} dB", a.top));
                }
            }
            crate::events::thread_cpu("spectrum");
            // the wave draws at 30 fps: a new look every ~33 ms is all it can show
            std::thread::sleep(Duration::from_millis(33));
        }
    });
}

/// Turns sound into bands, with a slowly-falling reference so quiet songs show as much as
/// loud ones, and bands that jump up fast and fall back slowly.
struct Analyzer {
    top: f32, // the loudest band lately (dB)
    n: u32,   // looks so far
    out: [f32; BANDS],
}

impl Default for Analyzer {
    fn default() -> Self {
        Analyzer { top: -60.0, n: 0, out: [0.0; BANDS] }
    }
}

impl Analyzer {
    fn step(&mut self, s: &[f32; N]) -> [f32; BANDS] {
        self.n = self.n.wrapping_add(1);
        let db = levels(s);
        let loudest = db.iter().cloned().fold(f32::MIN, f32::max);
        // the reference follows the music up at once and drifts down ~3 dB a second (30 looks a second)
        self.top = if loudest > self.top { loudest } else { (self.top - 0.1).max(-60.0) };
        for (o, d) in self.out.iter_mut().zip(db) {
            let v = if self.top <= -59.0 { 0.0 } else { ((d - (self.top - RANGE)) / RANGE).clamp(0.0, 1.0) };
            // per ~33 ms look: the same speed as 0.6 / 0.12 at 60 looks a second
            let k = if v > *o { 0.84 } else { 0.2256 };
            *o += (v - *o) * k;
        }
        self.out
    }
}

/// Each band's level in dB (very low when silent), tilted so treble counts as much as bass.
fn levels(s: &[f32; N]) -> [f32; BANDS] {
    let mut re = [0.0f32; N];
    let mut im = [0.0f32; N];
    for ((r, x), w) in re.iter_mut().zip(s).zip(tables().0.iter()) {
        *r = x * w; // Hann
    }
    fft(&mut re, &mut im);
    let bin = RATE / N as f32;
    let mut out = [-120.0f32; BANDS];
    for (b, o) in out.iter_mut().enumerate() {
        let f0 = LO * (HI / LO).powf(b as f32 / BANDS as f32);
        let f1 = LO * (HI / LO).powf((b + 1) as f32 / BANDS as f32);
        let k0 = ((f0 / bin).round() as usize).max(1);
        let k1 = ((f1 / bin).round() as usize).max(k0 + 1).min(N / 2);
        let p = (k0..k1).map(|k| re[k] * re[k] + im[k] * im[k]).sum::<f32>() / (k1 - k0) as f32;
        // music has less energy up high: +4.5 dB per octave evens it out
        let tilt = 15.0 * ((f0 * f1).sqrt() / 500.0).log10();
        *o = 10.0 * (p + 1e-12).log10() + tilt;
    }
    // silence: nothing to show
    if s.iter().map(|x| x * x).sum::<f32>() / (N as f32) < 1e-8 {
        return [-120.0; BANDS];
    }
    out
}

/// The Hann window and the FFT's twiddles (cos, sin of -2πk/N), worked out once (~6 KB) instead of
/// ~11k sin/cos every look.
fn tables() -> &'static ([f32; N], [(f32, f32); N / 2]) {
    static T: std::sync::OnceLock<([f32; N], [(f32, f32); N / 2])> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let pi = std::f32::consts::PI;
        let hann = std::array::from_fn(|i| 0.5 - 0.5 * (2.0 * pi * i as f32 / N as f32).cos());
        let tw = std::array::from_fn(|k| {
            let ang = -2.0 * pi * k as f32 / N as f32;
            (ang.cos(), ang.sin())
        });
        (hann, tw)
    })
}

/// In-place radix-2 FFT (N a power of two).
fn fft(re: &mut [f32; N], im: &mut [f32; N]) {
    let mut j = 0;
    for i in 1..N {
        let mut bit = N >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= N {
        let tw = &tables().1;
        let step = N / len; // the twiddle for k at this size is the table's k * step
        for start in (0..N).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = tw[k * step];
                let (a, b) = (start + k, start + k + len / 2);
                let (xr, xi) = (re[b] * wr - im[b] * wi, re[b] * wi + im[b] * wr);
                re[b] = re[a] - xr;
                im[b] = im[a] - xi;
                re[a] += xr;
                im[a] += xi;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32) -> [f32; N] {
        std::array::from_fn(|i| 0.5 * (2.0 * std::f32::consts::PI * hz * i as f32 / RATE).sin())
    }

    fn top_band(v: &[f32; BANDS]) -> usize {
        (0..BANDS).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap()
    }

    #[test]
    fn low_notes_left_high_notes_right() {
        let mut a = Analyzer::default();
        let low = (0..10).map(|_| a.step(&tone(110.0))).last().unwrap();
        let mut a = Analyzer::default();
        let high = (0..10).map(|_| a.step(&tone(4000.0))).last().unwrap();
        assert!(top_band(&low) < 4, "110 Hz: {low:?}");
        assert!(top_band(&high) > 10, "4 kHz: {high:?}");
        let mut a = Analyzer::default();
        let quiet = a.step(&[0.0; N]);
        assert!(quiet.iter().all(|v| *v == 0.0));
    }
}
