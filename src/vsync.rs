//! Frame timing locked to the display: DWM's refresh period, and frame steps snapped to it.
//!
//! The frame loop waits on `DwmFlush`, so every frame it draws reaches the screen exactly one
//! (or a few) refreshes after the last one. But the thread wakes a little late now and then
//! (measured on a 180 Hz screen: 2.6 to 8.2 ms between frames instead of an even 5.56), and an
//! animation stepped by that wall time lands a bit ahead or behind where the screen shows it:
//! a fine shiver in every slide. `Clock` steps animations by whole refreshes instead.

use std::cell::Cell;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Performance::QueryPerformanceFrequency;

/// Seconds between two display refreshes (DWM's composition rate), asked again every 2 s since
/// the refresh rate can change; 1/60 if DWM can't say.
pub fn period() -> f32 {
    thread_local!(static P: Cell<(f32, Option<Instant>)> = const { Cell::new((1.0 / 60.0, None)) });
    P.with(|p| {
        let (v, at) = p.get();
        if at.is_some_and(|t| t.elapsed() < Duration::from_secs(2)) {
            return v;
        }
        let new = ask().unwrap_or(v);
        if at.is_none() || (new - v).abs() > 1e-5 {
            crate::events::log(&format!("vsync: {:.3} ms a refresh", new * 1000.0));
        }
        let v = new;
        p.set((v, Some(Instant::now())));
        v
    })
}

fn ask() -> Option<f32> {
    unsafe {
        let mut t = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        DwmGetCompositionTimingInfo(HWND::default(), &mut t).ok()?;
        let mut f = 0i64;
        QueryPerformanceFrequency(&mut f).ok()?;
        let s = t.qpcRefreshPeriod as f64 / f as f64;
        // 24 to 500 Hz, anything else is a bad answer
        (0.002..=0.042).contains(&s).then_some(s as f32)
    }
}

/// How the frame loop waited before this frame.
#[derive(Clone, Copy, PartialEq)]
pub enum Wait {
    /// on `DwmFlush`: this frame shows a whole number of refreshes after the last
    Vsync,
    /// a timed sleep while only the slow things move (bars on battery)
    Timer,
    /// asleep until input: nothing was moving
    Idle,
}

pub struct Clock {
    last: Instant,
    /// wall time not yet given out as steps (or given out ahead of time, when negative)
    debt: f32,
    /// the moment this frame stands for on screen (wall time, less the debt)
    pub at: Instant,
}

impl Clock {
    pub fn new() -> Self {
        Self { last: Instant::now(), debt: 0.0, at: Instant::now() }
    }

    /// The next frame's steps: (`dt` for things that keep moving on a timer, like the eyes
    /// and the liquid edge; `adt` for springs and fades, which were at rest unless the last
    /// frame was on vsync).
    pub fn next(&mut self, wait: Wait) -> (f32, f32) {
        let now = Instant::now();
        let raw = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let p = period();
        let (dt, adt) = match wait {
            Wait::Vsync if raw < 0.05 => {
                let n = ((raw + self.debt) / p).round().max(1.0);
                let step = n * p;
                self.debt = (self.debt + raw - step).clamp(-p, p);
                (step, step)
            }
            // a long stall: don't try to catch up on it
            Wait::Vsync => {
                self.debt = 0.0;
                (0.05, 0.05)
            }
            Wait::Timer => {
                self.debt = 0.0;
                (raw.min(0.05), raw.min(p))
            }
            // something just started: its first step is one refresh, not the whole nap before it
            Wait::Idle => {
                self.debt = 0.0;
                (raw.min(p), raw.min(p))
            }
        };
        self.at = if self.debt >= 0.0 {
            now.checked_sub(Duration::from_secs_f32(self.debt)).unwrap_or(now)
        } else {
            now + Duration::from_secs_f32(-self.debt)
        };
        (dt, adt)
    }
}

/// Eases `v` toward `to` (time constant `tau` s); true while it still moves.
pub fn glide(v: &mut f32, to: f32, dt: f32, tau: f32) -> bool {
    glide_to(v, to, dt, tau, 0.3)
}

/// `glide`, landing once within `eps` (for values not in pixels).
pub fn glide_to(v: &mut f32, to: f32, dt: f32, tau: f32, eps: f32) -> bool {
    if (*v - to).abs() < eps {
        let moved = *v != to;
        *v = to;
        return moved;
    }
    *v += (to - *v) * (1.0 - (-dt / tau).exp());
    true
}

/// The least time (us) between frames of small, steady motion (the music wave, the eyes): every
/// refresh up to 120 Hz, every other one on a faster screen (`period`: of one refresh, s). It
/// looks the same there and costs half.
pub fn calm_gap(period: f32) -> u64 {
    if period < 0.0075 { (period * 1.5e6) as u64 } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_motion_runs_at_the_screens_rate_up_to_120_hz() {
        for (hz, want) in [(60.0, 60.0), (75.0, 75.0), (120.0, 120.0), (144.0, 72.0), (165.0, 82.5), (180.0, 90.0), (240.0, 120.0)] {
            let p = 1.0f32 / hz;
            // the frame loop waits for refreshes until the gap has passed (one may come 10 % early)
            let n = (1..).find(|n| p * (*n as f32 - 0.1) * 1e6 >= calm_gap(p) as f32).unwrap();
            assert_eq!(hz / n as f32, want);
        }
    }

    #[test]
    fn late_wakeups_still_step_whole_refreshes() {
        let mut c = Clock::new();
        let p = period();
        c.debt = 0.0;
        // a frame late by almost half a refresh, then one early: two steps of exactly one refresh
        let mut steps = Vec::new();
        for raw in [p * 1.45, p * 0.55, p, p * 2.02] {
            let n = ((raw + c.debt) / p).round().max(1.0);
            c.debt = (c.debt + raw - n * p).clamp(-p, p);
            steps.push(n);
        }
        assert_eq!(steps, vec![1.0, 1.0, 1.0, 2.0]);
    }

    #[test]
    fn glide_lands() {
        let mut v = 0.0;
        let mut frames = 0;
        while glide(&mut v, 100.0, 1.0 / 60.0, 0.06) {
            frames += 1;
        }
        assert_eq!(v, 100.0);
        assert!((10..40).contains(&frames), "{frames}");
    }
}
