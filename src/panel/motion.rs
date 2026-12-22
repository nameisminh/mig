//! Things that slide, fade or follow between frames, kept by key.

use super::*;

/// Where a control's moving part is (a switch's knob, a choice's pill): (place, speed, aimed
/// at, the frame it was last drawn in).
pub(super) type Glide = (f32, f32, f32, u64);

pub(super) struct Motion {
    ns: usize,
    frame: [u64; 2],
    dt: [f32; 2],
    last: [Option<std::time::Instant>; 2],
    busy: [bool; 2],
    vals: std::collections::HashMap<(usize, u64), Glide>,
}

thread_local! {
    static MOTION: std::cell::RefCell<Motion> = std::cell::RefCell::new(Motion {
        ns: 0,
        frame: [0; 2],
        dt: [0.0; 2],
        last: [None; 2],
        busy: [false; 2],
        vals: std::collections::HashMap::new(),
    });
}

/// A window starts drawing a frame: its controls move on by the time since its last one.
pub fn motion_frame(ns: usize) {
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        m.ns = ns;
        m.frame[ns] += 1;
        // the first frame after a rest moves one refresh, not the whole rest
        m.dt[ns] = m.last[ns].map_or(0.0, |t| t.elapsed().as_secs_f32().min(1.0 / 30.0));
        m.last[ns] = Some(std::time::Instant::now());
        m.busy[ns] = false;
    });
}

/// Something of that window's controls is still moving: keep drawing it.
pub fn motion_busy(ns: usize) -> bool {
    MOTION.with(|m| m.borrow().busy[ns])
}

/// Keep the window drawing this frame (an animation timed some other way).
pub(super) fn motion_keep() {
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        let ns = m.ns;
        m.busy[ns] = true;
    });
}

/// A key for a control's motion: what it is and which one.
pub(super) fn mkey(tag: &str, which: impl std::fmt::Debug) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    tag.hash(&mut h);
    format!("{which:?}").hash(&mut h);
    h.finish()
}

/// Where a control's moving part is now, on its way to `to`: the island's own spring (a quick
/// start, a hint of swing past, settled in ~0.45 s). A control seen for the first time, or not
/// drawn in the last frame (another page), is simply there.
pub(super) fn glide(key: u64, to: f32) -> f32 {
    if crate::sys::reduce_motion() {
        return to;
    }
    MOTION.with(|m| {
        let mut m = m.borrow_mut();
        let m: &mut Motion = &mut m;
        let ns = m.ns;
        let (frame, dt) = (m.frame[ns], m.dt[ns]);
        let e = m.vals.entry((ns, key)).or_insert((to, 0.0, to, 0));
        if e.3 + 1 < frame {
            *e = (to, 0.0, to, frame);
        }
        e.3 = frame;
        if e.2 != to {
            e.2 = to;
            e.1 = crate::SHAPE_KICK * (to - e.0);
        }
        if e.0 != to || e.1 != 0.0 {
            let mut left = dt;
            while left > 0.0 {
                let s = left.min(1.0 / 480.0);
                e.1 += (crate::SHAPE_K * (to - e.0) - crate::SHAPE_C * e.1) * s;
                e.0 += e.1 * s;
                left -= s;
            }
            if (to - e.0).abs() < 0.002 && e.1.abs() < 0.02 {
                (e.0, e.1) = (to, 0.0);
            } else {
                m.busy[ns] = true;
            }
        }
        e.0
    })
}

/// How full a slider shows on its way to `to`: it follows within ~0.1 s and never swings past, so a
/// drag feels direct and a jump (muted, a key pressed) flows.
pub(super) fn level(key: u64, to: f32) -> f32 {
    follow(key, to, 0.035, true)
}

/// The same with its own pace (`tau`: how soon two thirds of the way are done, s).
/// `keep`: draw at the full rate on the way there; else at the pace the page is drawn anyway.
pub(super) fn follow(key: u64, to: f32, tau: f32, keep: bool) -> f32 {
    if crate::sys::reduce_motion() {
        return to;
    }
    MOTION.with(|m| {
        let m: &mut Motion = &mut m.borrow_mut();
        let (ns, frame) = (m.ns, m.frame[m.ns]);
        let e = m.vals.entry((ns, key)).or_insert((to, 0.0, to, frame));
        if e.3 + 1 < frame || (to - e.0).abs() < 0.002 {
            e.0 = to;
        } else {
            e.0 += (to - e.0) * (1.0 - (-m.dt[ns] / tau).exp());
            m.busy[ns] |= keep;
        }
        e.3 = frame;
        e.0
    })
}

/// How chosen the `i`th of a row of choices looks while its pill slides at `pos` (1 under it).
pub(super) fn chosen_k(pos: f32, i: usize, shown: f32) -> f32 {
    (1.0 - (pos - i as f32).abs()).clamp(0.0, 1.0) * shown
}

/// The pill of a row of choices: (where it is, in choices; how much it shows). It slides to the
/// chosen one, and fades when none is chosen.
pub(super) fn pill(key: u64, chosen: Option<usize>) -> (f32, f32) {
    let shown = glide(key ^ 1, chosen.is_some() as u8 as f32).clamp(0.0, 1.0);
    let pos = match chosen {
        Some(i) => glide(key, i as f32),
        // none chosen: it stays where it was while it fades
        None => MOTION.with(|m| {
            let m = m.borrow();
            m.vals.get(&(m.ns, key)).map_or(0.0, |v| v.0)
        }),
    };
    (pos, shown)
}

/// A place along choices of different widths (starts and widths, in order): (x, width).
pub(super) fn along(pos: f32, starts: &[f32], widths: &[f32]) -> (f32, f32) {
    let n = starts.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let p = pos.clamp(0.0, (n - 1) as f32);
    let (i, f) = (p.floor() as usize, p.fract());
    let j = (i + 1).min(n - 1);
    // a swing past either end carries on at the end's width
    let over = pos - p;
    let x = mix(starts[i], starts[j], f) + over * widths[if over < 0.0 { 0 } else { n - 1 }];
    (x, mix(widths[i], widths[j], f))
}

/// How long the last tile of a page takes to land (`pop` with up to 16 tiles).
pub const POP_SECS: f32 = 0.03 * 16.0 + 0.4;

pub(super) fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}
