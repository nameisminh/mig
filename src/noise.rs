//! Sounds to work or fall asleep by: rain, the sea, brown noise. Made here sample by sample, so
//! there is nothing to download and no loop to hear.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use crate::i18n::tr;

pub const RAIN: u8 = 1;
pub const SEA: u8 = 2;
pub const BROWN: u8 = 3;
/// the choices, off first
pub const KINDS: [u8; 4] = [0, RAIN, SEA, BROWN];

const RATE: u32 = 48_000;

/// What should be heard (0: nothing).
static WANT: AtomicU8 = AtomicU8::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn now() -> u8 {
    WANT.load(Ordering::Acquire)
}

pub fn name(kind: u8) -> &'static str {
    match kind {
        RAIN => tr("Rain", "Tiếng mưa"),
        SEA => tr("Sea", "Sóng biển"),
        BROWN => tr("Brown noise", "Ồn nâu"),
        _ => tr("Off", "Tắt"),
    }
}

/// Play this one (0: none); one that plays fades into it.
pub fn set(kind: u8) {
    WANT.store(kind, Ordering::Release);
    // (debug: ISLAND_MUTE, as for the alarm)
    if kind == 0 || std::env::var_os("ISLAND_MUTE").is_some() || RUNNING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let mut sound = Sound::new(1);
        loop {
            // (an error: the speakers went away or another took their place: open them again)
            if let Err(e) = unsafe { play(&mut sound) } {
                crate::events::log(&format!("sounds: {e}"));
                std::thread::sleep(Duration::from_secs(1));
            }
            if now() == 0 {
                RUNNING.store(false, Ordering::Release);
                // asked for again just now?
                if now() == 0 || RUNNING.swap(true, Ordering::AcqRel) {
                    break;
                }
            }
        }
        unsafe { windows::Win32::System::Com::CoUninitialize() };
    });
}

/// Fill the speakers until nothing is wanted any more and it has faded out.
unsafe fn play(sound: &mut Sound) -> windows::core::Result<()> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let id = || -> windows::core::Result<Vec<u16>> {
            let p = en.GetDefaultAudioEndpoint(eRender, eConsole)?.GetId()?;
            let id = p.as_wide().to_vec();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            Ok(id)
        };
        let device = id()?;
        let client: IAudioClient = en.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)?;
        let fmt = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 2, nSamplesPerSec: RATE, nAvgBytesPerSec: RATE * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
        // a third of a second ahead: a busy moment is not heard
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, 3_500_000, 0, &fmt, None)?;
        let size = client.GetBufferSize()?;
        let out: IAudioRenderClient = client.GetService()?;
        let mut started = false;
        for turn in 1u64.. {
            // headphones chosen instead of the speakers: go on there
            if turn % 25 == 0 && id().is_ok_and(|now| now != device) {
                break;
            }
            let want = now();
            if want == 0 && sound.gain <= 0.0 {
                // what is left in the buffer is silence
                let _ = client.Stop();
                return Ok(());
            }
            let free = size - client.GetCurrentPadding()?;
            if free > 0 {
                let to = std::slice::from_raw_parts_mut(out.GetBuffer(free)? as *mut i16, free as usize * 2);
                for frame in to.chunks_exact_mut(2) {
                    for (s, v) in frame.iter_mut().zip(sound.next(want)) {
                        *s = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
                    }
                }
                // (a test opens the speakers but is not heard)
                out.ReleaseBuffer(free, if cfg!(test) { AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 } else { 0 })?;
            }
            if !started {
                client.Start()?;
                started = true;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        let _ = client.Stop();
        Ok(())
    }
}

/// One drop of rain: a short ping dying away.
#[derive(Clone, Copy, Default)]
struct Drop {
    phase: f32,
    step: f32,
    level: f32,
    fade: f32,
    right: f32,
}

struct Sound {
    seed: u32,
    kind: u8,
    /// 0..1: fades in, out, and from one sound to the next
    gain: f32,
    /// samples so far
    t: u64,
    brown: [f32; 2],
    pink: [[f32; 3]; 2],
    soft: [f32; 2],
    drops: [Drop; 10],
}

impl Sound {
    fn new(seed: u32) -> Self {
        Sound { seed, kind: 0, gain: 0.0, t: 0, brown: [0.0; 2], pink: [[0.0; 3]; 2], soft: [0.0; 2], drops: [Drop::default(); 10] }
    }

    /// 0..1 (xorshift: plenty for noise)
    fn roll(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 24) as f32
    }

    /// The next sample, left and right.
    fn next(&mut self, want: u8) -> [f32; 2] {
        const FADE: f32 = 1.0 / (RATE as f32 * 0.6);
        if want != self.kind {
            self.gain -= FADE;
            if self.gain <= 0.0 {
                (self.gain, self.kind) = (0.0, want);
            }
        } else if want != 0 {
            self.gain = (self.gain + FADE).min(1.0);
        }
        if self.kind == 0 {
            return [0.0; 2];
        }
        self.t += 1;
        let secs = (self.t % (RATE as u64 * 3600)) as f32 / RATE as f32;
        let turn = |every: f32| (secs * std::f32::consts::TAU / every).sin();
        let mut out = [0.0; 2];
        for side in 0..2 {
            let white = self.roll() * 2.0 - 1.0;
            // white noise through Paul Kellet's filter: equal power in every octave
            let p = &mut self.pink[side];
            p[0] = 0.99765 * p[0] + white * 0.0990460;
            p[1] = 0.96300 * p[1] + white * 0.2965164;
            p[2] = 0.57000 * p[2] + white * 1.0526913;
            let (low, pink) = (p[0], p[0] + p[1] + p[2] + white * 0.1848);
            self.brown[side] = (self.brown[side] + 0.02 * white) / 1.02;
            out[side] = match self.kind {
                // a hiss without its rumble, coming and going a little
                RAIN => (pink - low) * 0.045 * (1.0 + 0.12 * turn(11.0)) + self.brown[side] * 0.25,
                // waves: they swell and draw back, never two alike, the far sea under them
                SEA => {
                    let swell = ((turn(9.0) + 0.5 * turn(13.7) + 0.3 * turn(23.0)) / 1.8 * 0.5 + 0.5).powi(3);
                    self.soft[side] += (pink - self.soft[side]) * (0.06 + 0.5 * swell);
                    self.soft[side] * (0.012 + 0.075 * swell) + self.brown[side] * 0.5
                }
                _ => self.brown[side] * 1.5,
            };
        }
        if self.kind == RAIN {
            if self.roll() < 34.0 / RATE as f32 {
                let new = Drop {
                    phase: 0.0,
                    step: (900.0 + 3600.0 * self.roll()) * std::f32::consts::TAU / RATE as f32,
                    level: 0.012 + 0.05 * self.roll().powi(3),
                    fade: 1.0 - 1.0 / (RATE as f32 * (0.003 + 0.012 * self.roll())),
                    right: self.roll(),
                };
                if let Some(d) = self.drops.iter_mut().find(|d| d.level < 0.0005) {
                    *d = new;
                }
            }
            for d in self.drops.iter_mut().filter(|d| d.level >= 0.0005) {
                let v = d.phase.sin() * d.level;
                d.phase += d.step;
                d.level *= d.fade;
                out[0] += v * (1.0 - d.right);
                out[1] += v * d.right;
            }
        }
        out.map(|v| v * self.gain)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_are_quiet_and_unlike_each_other() {
        let mut crossings = Vec::new();
        for kind in [RAIN, SEA, BROWN] {
            let mut s = Sound::new(7);
            assert_eq!(s.next(kind), [0.0; 2]);
            let all: Vec<[f32; 2]> = (0..RATE * 20).map(|_| s.next(kind)).collect();
            let peak = all.iter().flatten().fold(0f32, |m, v| m.max(v.abs()));
            let rms = (all.iter().flatten().map(|v| (v * v) as f64).sum::<f64>() / all.len() as f64 / 2.0).sqrt();
            println!("{}: peak {peak:.3}, rms {rms:.4}", name(kind));
            assert!(peak < 0.7 && (0.015..0.12).contains(&rms), "{kind}: {peak} {rms}");
            assert!(all.iter().any(|v| v[0] != v[1]));
            crossings.push(all.windows(2).filter(|w| (w[0][0] > 0.0) != (w[1][0] > 0.0)).count());
            // no click as it stops, and then silence
            let tail: Vec<f32> = (0..RATE).map(|_| s.next(0)[0]).collect();
            assert!(tail[..RATE as usize / 2].iter().any(|v| *v != 0.0) && tail[RATE as usize * 3 / 4..].iter().all(|v| *v == 0.0));
        }
        // the rain hisses, brown noise rumbles
        assert!(crossings[0] > 2 * crossings[1].max(crossings[2]), "{crossings:?}");
    }

    #[test]
    #[ignore = "opens the speakers (silently)"]
    fn plays_until_asked_to_stop() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        WANT.store(RAIN, Ordering::Release);
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_millis(1500));
            WANT.store(0, Ordering::Release);
        });
        let (from, mut sound) = (std::time::Instant::now(), Sound::new(3));
        unsafe { play(&mut sound) }.unwrap();
        let took = from.elapsed().as_secs_f32();
        println!("{took:.1} s, {} samples", sound.t);
        assert!((1.6..3.5).contains(&took) && sound.t as f32 > RATE as f32 * 1.4 && sound.gain == 0.0);
    }
}
