//! Short-lived transitions owned by the renderer. Never mutate the media session's art.
use crate::{ACCENT, Rgb, fx, wave};
use std::sync::Arc;

type Cover = Option<Arc<Vec<u8>>>;

fn ease(p: f32) -> f32 {
    p * p * (3.0 - 2.0 * p)
}

static SKIP: std::sync::Mutex<Option<(std::time::Instant, bool)>> = std::sync::Mutex::new(None);
pub fn skipped(previous: bool) {
    *SKIP.lock().unwrap() = Some((std::time::Instant::now(), previous));
}

pub struct Artwork {
    slide: Option<bool>,
    pub target: Cover,
    pub shown: Cover,
    from: Cover,
    progress: f32,
    pub accent: Rgb,
    from_color: Rgb,
    pub target_color: Rgb,
    pub revision: u64,
}

impl Default for Artwork {
    fn default() -> Self {
        Self {
            slide: None,
            target: None,
            shown: None,
            from: None,
            progress: 1.0,
            accent: ACCENT,
            from_color: ACCENT,
            target_color: ACCENT,
            revision: 0,
        }
    }
}

impl Artwork {
    /// Returns true through the final frame. A skip mid-fade starts at the visible image.
    pub fn step(&mut self, incoming: Cover, dt: f32, instant: bool) -> bool {
        let changed = match (&self.target, &incoming) {
            (Some(a), Some(b)) => !Arc::ptr_eq(a, b) && a != b,
            (None, None) => false,
            _ => true,
        };
        if changed {
            self.slide = SKIP
                .lock()
                .unwrap()
                .take()
                .filter(|(at, _)| at.elapsed().as_secs() < 4 && crate::reg::get_bool("Slide", true))
                .map(|(_, prev)| prev);
            self.from = self.shown.clone();
            self.from_color = self.accent;
            self.target_color = incoming
                .as_ref()
                .and_then(|px| wave::accent(px))
                .unwrap_or(ACCENT);
            self.target = incoming;
            self.progress = 0.0;
            self.revision += 1;
        }
        if self.progress >= 1.0 {
            return false;
        }
        self.progress = if instant {
            1.0
        } else {
            (self.progress + dt / 0.4).min(1.0)
        };
        if self.progress >= 1.0 {
            self.shown = self.target.clone();
            self.from = None;
            self.accent = self.target_color;
            return true;
        }
        let k = (ease(self.progress) * 256.0).round() as u32;
        let blend = |a: u8, b: u8| ((a as u32 * (256 - k) + b as u32 * k + 128) >> 8) as u8;
        self.accent = std::array::from_fn(|i| blend(self.from_color[i], self.target_color[i]));
        // Covers are premultiplied RGBA, so a missing endpoint is transparent black.
        let a = self.from.as_deref().map_or(&[][..], Vec::as_slice);
        let b = self.target.as_deref().map_or(&[][..], Vec::as_slice);
        let len = a.len().max(b.len());
        let pixels = Arc::make_mut(self.shown.get_or_insert_with(|| Arc::new(Vec::new())));
        pixels.resize(len, 0);
        let width = crate::sys::COVER_PX as usize;
        if let Some(prev) = self
            .slide
            .filter(|_| a.len() == width * width * 4 && b.len() == a.len())
        {
            let cut = (width * k as usize + 128) / 256 * 4;
            for ((dst, old), new) in pixels
                .chunks_mut(width * 4)
                .zip(a.chunks(width * 4))
                .zip(b.chunks(width * 4))
            {
                let rest = dst.len() - cut;
                if prev {
                    dst[..cut].copy_from_slice(&new[rest..]);
                    dst[cut..].copy_from_slice(&old[..rest]);
                } else {
                    dst[..rest].copy_from_slice(&old[cut..]);
                    dst[rest..].copy_from_slice(&new[..cut]);
                }
            }
            return true;
        }
        for (i, v) in pixels.iter_mut().enumerate() {
            *v = blend(
                a.get(i).copied().unwrap_or(0),
                b.get(i).copied().unwrap_or(0),
            );
        }
        true
    }
}

#[derive(Default)]
pub struct Motion {
    phase: f32,
    bass: fx::Meter,
    pub lift: f32,
}

impl Motion {
    pub fn wave(&mut self, dt: f32, playing: bool, instant: bool) -> f32 {
        let goal = playing as u8 as f32;
        let step = dt / if playing { 0.30 } else { 0.36 };
        self.phase = if instant {
            goal
        } else {
            self.phase + (goal - self.phase).clamp(-step, step)
        };
        ease(self.phase)
    }

    pub fn eyes(&mut self, dt: f32, bass: Option<f32>) {
        if let Some(peak) = bass {
            self.bass.step(dt, peak);
        } else {
            self.bass = fx::Meter::default();
        }
        let target = self.bass.beat * 2.2;
        let rate = if target > self.lift { 30.0 } else { 13.0 };
        self.lift += (target - self.lift) * (1.0 - (-rate * dt).exp());
        if self.lift < 0.01 {
            self.lift = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opposite_skips_slide_in_from_opposite_edges() {
        let n = crate::sys::COVER_PX as usize;
        for prev in [true, false] {
            let mut art = Artwork::default();
            let red = Some(Arc::new([220, 0, 0, 255].repeat(n * n)));
            let blue = Some(Arc::new([0, 0, 220, 255].repeat(n * n)));
            art.step(red, 0., true);
            art.step(blue.clone(), 0., false);
            art.slide = Some(prev);
            art.step(blue, 0.2, false);
            let frame = art.shown.unwrap();
            assert_eq!(frame[0], if prev { 0 } else { 220 });
            assert_eq!(frame[n * 4 - 4], if prev { 220 } else { 0 });
        }
    }

    #[test]
    fn skips_blend_from_the_current_cover_and_late_art_replaces_it() {
        let mut art = Artwork::default();
        let red = Some(Arc::new([240, 0, 0, 255].repeat(16)));
        let blue = Some(Arc::new([0, 0, 240, 255].repeat(16)));
        art.step(red.clone(), 0.0, true);
        art.step(blue.clone(), 0.2, false);
        assert_eq!(&art.shown.as_ref().unwrap()[..4], &[120, 0, 120, 255]);
        assert_eq!(art.accent[0], art.accent[2]);
        art.step(red.clone(), 0.2, false);
        assert_eq!(&art.shown.as_ref().unwrap()[..4], &[180, 0, 60, 255]);
        art.step(None, 0.4, false);
        assert!(art.shown.is_none());
        art.step(blue.clone(), 0.4, false);
        assert_eq!(art.shown, blue);
        assert!(!art.step(blue, 0.1, false));
    }

    #[test]
    fn late_art_and_reduced_motion() {
        let mut art = Artwork::default();
        let cover = Some(Arc::new(vec![32, 64, 96, 128]));
        art.step(cover.clone(), 0.2, false);
        assert_eq!(art.shown.as_deref().unwrap().as_slice(), &[16, 32, 48, 64]);
        art.step(cover.clone(), 0.0, true);
        assert_eq!(art.shown, cover);
        let mut motion = Motion::default();
        assert_eq!(motion.wave(0.0, true, true), 1.0);
        assert_eq!(motion.wave(0.0, false, true), 0.0);
    }

    #[test]
    fn wave_reverses_smoothly_and_bass_settles() {
        let mut m = Motion::default();
        let halfway = m.wave(0.15, true, false);
        assert!((halfway - 0.5).abs() < 0.001);
        let down = m.wave(0.05, false, false);
        assert!(down > 0.0 && down < halfway);
        assert!(m.wave(0.05, true, false) > down);
        assert_eq!(m.wave(0.4, false, false), 0.0);
        for _ in 0..30 {
            m.eyes(0.02, Some(0.0));
        }
        m.eyes(0.02, Some(0.9));
        assert!(m.lift > 0.0 && m.lift < 2.2);
        for _ in 0..30 {
            m.eyes(0.02, None);
        }
        assert_eq!(m.lift, 0.0);
    }
}
