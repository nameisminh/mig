//! Sets of colors for the tab bar's icons, chosen in Settings → Look: some easy on the eyes, some
//! loud. A color chosen for one icon goes over its set.

use std::sync::atomic::{AtomicU8, Ordering};

use super::*;

enum How {
    /// each page's own color, so far towards grey and then towards white
    Own(f32, f32),
    /// ... as strong as it gets
    Neon,
    /// from the first icon to the last
    Along(&'static [Rgb]),
    /// in turns
    Turns(&'static [Rgb]),
    /// all in the accent of mig's look
    Accent,
}
use How::*;

/// The first CALM are the ones easy on the eyes. (A set is kept by its number: leave them in place.)
pub(super) const CALM: usize = 8;
const SETS: [(&str, &str, How); 16] = [
    ("Default", "Mặc định", Own(0.0, 0.0)),
    ("Pastel", "Pastel", Own(0.0, 0.45)),
    ("Soft", "Dịu", Own(0.5, 0.08)),
    ("Ocean", "Biển", Along(&[[120, 220, 210], [90, 190, 240], [100, 150, 245], [135, 135, 235]])),
    ("Forest", "Rừng", Along(&[[205, 220, 130], [130, 200, 120], [80, 180, 140], [185, 160, 115]])),
    ("Coffee", "Cà phê", Along(&[[238, 218, 188], [208, 172, 128], [180, 135, 100], [220, 190, 160]])),
    ("Blossom", "Anh đào", Along(&[[255, 225, 232], [255, 180, 200], [240, 140, 175], [215, 165, 215]])),
    ("One color", "Một màu", Accent),
    ("Rainbow", "Cầu vồng", Along(&[[255, 80, 80], [255, 160, 40], [255, 225, 60], [80, 220, 100], [60, 210, 230], [80, 140, 255], [170, 100, 255], [255, 90, 190]])),
    ("Sunset", "Hoàng hôn", Along(&[[255, 214, 90], [255, 150, 60], [255, 90, 90], [230, 75, 150], [160, 95, 230]])),
    ("Aurora", "Cực quang", Along(&[[90, 255, 170], [60, 225, 225], [90, 150, 255], [190, 100, 255], [255, 110, 210]])),
    ("Neon", "Neon", Neon),
    ("Candy", "Kẹo ngọt", Turns(&[[255, 110, 180], [120, 220, 255], [255, 220, 90], [150, 240, 160], [190, 150, 255]])),
    ("Cyber", "Cyber", Turns(&[[0, 240, 255], [255, 40, 170], [250, 240, 60]])),
    ("Fire", "Lửa", Along(&[[255, 240, 120], [255, 180, 40], [255, 110, 30], [255, 65, 50]])),
    ("Jewels", "Đá quý", Turns(&[[240, 70, 100], [70, 135, 255], [40, 205, 135], [175, 100, 245], [255, 190, 60], [60, 210, 220]])),
];
pub(super) const COUNT: usize = SETS.len();

pub(super) fn name(set: usize) -> &'static str {
    let s = &SETS[set.min(COUNT - 1)];
    tr(s.0, s.1)
}

/// Where each page stands in the bar, and how many there are.
static PLACE: [AtomicU8; PAGE_IDS] = [const { AtomicU8::new(u8::MAX) }; PAGE_IDS];
static PLACES: AtomicU8 = AtomicU8::new(PAGE_IDS as u8);

/// These pages, then the gear.
pub(super) fn placed(pages: &[u8]) {
    for (i, p) in pages.iter().chain([&T_SETTINGS]).enumerate() {
        PLACE[*p as usize].store(i as u8, Ordering::Relaxed);
    }
    PLACES.store(pages.len() as u8 + 1, Ordering::Relaxed);
}

/// A page's color in this set.
pub(super) fn color(set: usize, page: u8) -> Rgb {
    let at = PLACE.get(page as usize).map_or(u8::MAX, |p| p.load(Ordering::Relaxed));
    let at = if at == u8::MAX { page } else { at };
    pick(set, page, at as usize, PLACES.load(Ordering::Relaxed) as usize)
}

/// A few of its colors, to show what it is like.
pub(super) fn sample(set: usize) -> [Rgb; 6] {
    let pages = [T_HOME, T_CONTROLS, T_LOVE, T_LAUNCH, T_WIDGET, T_PHONE];
    std::array::from_fn(|i| pick(set, pages[i], i, pages.len()))
}

fn light(c: Rgb) -> f32 {
    c[0] as f32 * 0.3 + c[1] as f32 * 0.59 + c[2] as f32 * 0.11
}

fn pick(set: usize, page: u8, at: usize, of: usize) -> Rgb {
    let own = default_page_color(page);
    match &SETS[set.min(COUNT - 1)].2 {
        Own(grey, white) => mix_rgb(mix_rgb(own, [light(own) as u8; 3], *grey), WHITE, *white),
        Neon => {
            // (nearly no grey left in it, the strongest part all the way up)
            let low = *own.iter().min().unwrap() as f32 * 0.85;
            let high = *own.iter().max().unwrap() as f32 - low;
            let col = own.map(|v| ((v as f32 - low) * 255.0 / high.max(1.0)) as u8);
            // (a pure blue is hard to see on black)
            let l = light(col);
            mix_rgb(col, WHITE, ((95.0 - l) / (255.0 - l)).max(0.0))
        }
        Along(stops) => {
            let t = at.min(of.saturating_sub(1)) as f32 / of.saturating_sub(1).max(1) as f32 * (stops.len() - 1) as f32;
            let i = (t as usize).min(stops.len() - 2);
            mix_rgb(stops[i], stops[i + 1], t - i as f32)
        }
        Turns(all) => all[at % all.len()],
        Accent => crate::theme::palette().accent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_set_can_be_seen_on_a_dark_panel() {
        for set in 0..COUNT {
            assert!(!name(set).is_empty());
            for page in 0..PAGE_IDS as u8 {
                for of in [1, 2, PAGE_IDS] {
                    let c = pick(set, page, (page as usize).min(of - 1), of);
                    assert!(light(c) > 85.0 || SETS[set].2.is_accent(), "{} page {page}: {c:?}", SETS[set].0);
                }
            }
        }
        // the first and the last of a run are its ends; the default set changes nothing
        assert_eq!(pick(14, 0, 0, 9), [255, 240, 120]);
        assert_eq!(pick(14, 0, 8, 9), [255, 65, 50]);
        assert_eq!(pick(0, T_HOME, 3, 9), default_page_color(T_HOME));
        // (a number from a newer mig)
        assert_eq!(pick(99, 0, 0, 9), pick(COUNT - 1, 0, 0, 9));
    }

    impl How {
        fn is_accent(&self) -> bool {
            matches!(self, Accent)
        }
    }
}
