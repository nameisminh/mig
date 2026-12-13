//! Themes (color palettes) and skins (the island's shape at the top edge).
//!
//! The UI is drawn with a few fixed colors (`BLACK` background, `WHITE` text, `GREEN` accent,
//! `CARD_BG` cards). The canvas swaps exactly those for the chosen palette as it paints, so
//! every page follows the theme without each draw call knowing about it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::draw::Rgb;
use crate::i18n::tr;

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Rgb,
    pub card: Rgb,
    pub fg: Rgb,
    pub accent: Rgb,
    /// light background: eyes that would vanish on it are drawn in the text color
    pub light: bool,
    /// Two soft pools of colored light over the open panel (color, strength): one from the top
    /// right, one from the bottom left. Strength 0: none.
    pub pools: [(Rgb, f32); 2],
}

/// The colors the UI is written in; the canvas maps these to the palette.
pub const BASE_BG: Rgb = [0, 0, 0];
pub const BASE_CARD: Rgb = [22, 22, 26];
pub const BASE_FG: Rgb = [255, 255, 255];
pub const BASE_ACCENT: Rgb = [120, 220, 140];

pub const THEMES: [Palette; 9] = [
    // classic: pure black like the camera notch, white letters, green accent
    Palette { bg: BASE_BG, card: BASE_CARD, fg: BASE_FG, accent: BASE_ACCENT, light: false, pools: NO_POOLS },
    // midnight: deep navy, an electric-blue glow from the top right and a cyan one from the bottom left
    Palette { bg: [10, 14, 32], card: [24, 32, 62], fg: [230, 237, 255], accent: [106, 156, 255], light: false, pools: [([64, 110, 255], 0.30), ([0, 190, 230], 0.16)] },
    // grape: violet night, lit by purple and a touch of pink
    Palette { bg: [20, 10, 34], card: [42, 26, 66], fg: [248, 236, 255], accent: [196, 128, 255], light: false, pools: [([168, 76, 255], 0.30), ([255, 84, 170], 0.16)] },
    // forest: pine green, with emerald and lime light
    Palette { bg: [7, 22, 18], card: [18, 44, 36], fg: [228, 248, 238], accent: [84, 222, 158], light: false, pools: [([24, 196, 132], 0.24), ([150, 220, 70], 0.12)] },
    // sunset: warm dusk, orange and rose light
    Palette { bg: [30, 12, 14], card: [60, 28, 30], fg: [255, 240, 230], accent: [255, 146, 84], light: false, pools: [([255, 112, 60], 0.28), ([240, 60, 120], 0.16)] },
    // light: soft paper white, white cards, a blue accent and a faint pastel sky
    Palette { bg: [242, 243, 248], card: [255, 255, 255], fg: [20, 22, 30], accent: [10, 122, 255], light: true, pools: [([140, 176, 255], 0.22), ([255, 184, 214], 0.16)] },
    // ocean: deep sea teal, aqua and blue light
    Palette { bg: [4, 22, 30], card: [14, 44, 56], fg: [226, 248, 252], accent: [56, 214, 226], light: false, pools: [([0, 170, 210], 0.28), ([60, 100, 255], 0.14)] },
    // graphite: neutral dark grey, a quiet silver-blue light, no strong color
    Palette { bg: [24, 25, 28], card: [44, 46, 52], fg: [240, 242, 246], accent: [150, 178, 216], light: false, pools: [([160, 176, 210], 0.12), ([110, 116, 130], 0.10)] },
    // sakura: a second light theme, blush white with pink and lilac light
    Palette { bg: [251, 243, 246], card: [255, 255, 255], fg: [44, 22, 34], accent: [232, 72, 136], light: true, pools: [([255, 150, 190], 0.26), ([186, 160, 255], 0.16)] },
];

/// No pools of light: the plain classic black.
const NO_POOLS: [(Rgb, f32); 2] = [([0, 0, 0], 0.0), ([0, 0, 0], 0.0)];

pub fn theme_names() -> [&'static str; 9] {
    [
        tr("Classic", "Cổ điển"),
        tr("Midnight", "Đêm xanh"),
        tr("Grape", "Tím nho"),
        tr("Forest", "Rừng"),
        tr("Sunset", "Hoàng hôn"),
        tr("Light", "Sáng"),
        tr("Ocean", "Đại dương"),
        tr("Graphite", "Than chì"),
        tr("Sakura", "Anh đào"),
    ]
}

/// Skins for the top edge (the taskbar mode keeps its own look).
pub const SKIN_NOTCH: usize = 0; // hangs from the edge, sides curve into it
pub const SKIN_FLOAT: usize = 1; // a floating pill a few px below the edge, like the iPhone
pub const SKIN_TAB: usize = 2; // a flat tab with small square-ish corners
pub const SKIN_GLOW: usize = 3; // the notch with a thin glowing rim in the accent color
pub const SKINS: usize = 4;

pub fn skin_names() -> [&'static str; SKINS] {
    [tr("Notch", "Notch"), tr("Floating", "Đảo nổi"), tr("Tab", "Thẻ"), tr("Glow", "Viền sáng")]
}

static THEME: AtomicUsize = AtomicUsize::new(0);
static SKIN: AtomicUsize = AtomicUsize::new(0);
/// While set, only the accent follows the theme (the island is blending into the taskbar).
static NEUTRAL: AtomicBool = AtomicBool::new(false);

pub fn theme() -> usize {
    THEME.load(Ordering::Relaxed)
}

pub fn set_theme(i: usize) {
    THEME.store(i.min(THEMES.len() - 1), Ordering::Relaxed);
}

pub fn skin() -> usize {
    SKIN.load(Ordering::Relaxed)
}

pub fn set_skin(i: usize) {
    SKIN.store(i.min(SKINS - 1), Ordering::Relaxed);
}

/// Reads the saved theme and skin.
pub fn load() {
    set_theme(crate::reg::get_dword(crate::reg::SETTINGS, "Theme").unwrap_or(0) as usize);
    set_skin(crate::reg::get_dword(crate::reg::SETTINGS, "Skin").unwrap_or(SKIN_NOTCH as u32) as usize);
    ACCENT.store((crate::reg::get_dword(crate::reg::SETTINGS, "AccentColor").unwrap_or(0) as usize).min(ACCENTS.len() - 1), Ordering::Relaxed);
    TONE.store((crate::reg::get_dword(crate::reg::SETTINGS, "BgTone").unwrap_or(0) as usize).min(TONES.len() - 1), Ordering::Relaxed);
}

pub fn save_theme(i: usize) {
    set_theme(i);
    crate::reg::set_dword(crate::reg::SETTINGS, "Theme", theme() as u32);
}

pub fn save_skin(i: usize) {
    set_skin(i);
    crate::reg::set_dword(crate::reg::SETTINGS, "Skin", skin() as u32);
}

pub fn set_neutral(on: bool) {
    NEUTRAL.store(on, Ordering::Relaxed);
}

/// Whether the island is blending in (white letters whatever the theme) right now.
pub fn neutral() -> bool {
    NEUTRAL.load(Ordering::Relaxed)
}

/// Custom accent colors (Settings → Look), on top of the theme; 0 is the theme's own.
pub const ACCENTS: [Rgb; 9] = [
    BASE_ACCENT, // (unused: the theme's own)
    [120, 220, 140],
    [80, 160, 255],
    [160, 120, 255],
    [255, 110, 170],
    [255, 92, 92],
    [255, 150, 70],
    [255, 210, 80],
    [70, 210, 210],
];

/// Custom background tones (dark themes only): (background, cards); 0 is the theme's own.
pub const TONES: [(Rgb, Rgb); 6] = [
    (BASE_BG, BASE_CARD), // (unused: the theme's own)
    ([0, 0, 0], [22, 22, 26]),
    ([20, 20, 23], [36, 36, 41]),
    ([10, 14, 30], [22, 28, 50]),
    ([22, 12, 30], [38, 24, 50]),
    ([8, 22, 18], [20, 38, 32]),
];

static ACCENT: AtomicUsize = AtomicUsize::new(0);
static TONE: AtomicUsize = AtomicUsize::new(0);

pub fn accent() -> usize {
    ACCENT.load(Ordering::Relaxed)
}

pub fn tone() -> usize {
    TONE.load(Ordering::Relaxed)
}

pub fn save_accent(i: usize) {
    ACCENT.store(i.min(ACCENTS.len() - 1), Ordering::Relaxed);
    crate::reg::set_dword(crate::reg::SETTINGS, "AccentColor", accent() as u32);
}

pub fn save_tone(i: usize) {
    TONE.store(i.min(TONES.len() - 1), Ordering::Relaxed);
    crate::reg::set_dword(crate::reg::SETTINGS, "BgTone", tone() as u32);
}

/// The palette in use: the theme, with the custom accent and background tone on top.
pub fn palette() -> Palette {
    let mut p = THEMES[theme()];
    let a = accent();
    if a > 0 && a < ACCENTS.len() {
        p.accent = ACCENTS[a];
    }
    let t = tone();
    if t > 0 && t < TONES.len() && !p.light {
        (p.bg, p.card) = TONES[t];
    }
    p
}

/// The palette color for one of the base colors; any other color is left alone.
pub fn map(c: Rgb) -> Rgb {
    let p = palette();
    if c == BASE_ACCENT {
        return p.accent;
    }
    if NEUTRAL.load(Ordering::Relaxed) {
        return c;
    }
    match c {
        BASE_BG => p.bg,
        BASE_FG => p.fg,
        BASE_CARD => p.card,
        _ => c,
    }
}


/// The tint over the frosted glass for a light theme (its background, so the dark words stay
/// readable over whatever is behind); `None` for the usual dark tint.
pub fn glass_tint() -> Option<Rgb> {
    let p = palette();
    (p.light && !NEUTRAL.load(Ordering::Relaxed)).then_some(p.bg)
}

/// The theme's pools of light for the open panel `(x, y, w, h)`: (center x, center y, radius,
/// color, strength), ready for `Canvas::glow_pools`; `k` fades them in as the panel opens.
/// None while the island blends into the taskbar or shows a background picture.
pub fn pools(x: f32, y: f32, w: f32, h: f32, k: f32) -> Vec<(f32, f32, f32, Rgb, f32)> {
    let p = palette();
    if NEUTRAL.load(Ordering::Relaxed) || k <= 0.0 {
        return Vec::new();
    }
    let r = (w * 0.55).max(h * 0.9);
    let [(c0, a0), (c1, a1)] = p.pools;
    [(x + w * 0.88, y + h * 0.05, r, c0, a0 * k), (x + w * 0.08, y + h * 1.0, r * 0.9, c1, a1 * k)].into_iter().filter(|q| q.4 > 0.0).collect()
}
/// Eye colors: on a light theme the pale eyes would vanish, so they are darkened toward the
/// text color (white becomes it), keeping the colors apart.
pub fn eye_color(c: Rgb) -> Rgb {
    let p = palette();
    if !p.light || NEUTRAL.load(Ordering::Relaxed) {
        return c;
    }
    if c == BASE_FG {
        return p.fg;
    }
    let mix = |a: u8, b: u8| (a as f32 * 0.45 + b as f32 * 0.55) as u8;
    [mix(c[0], p.fg[0]), mix(c[1], p.fg[1]), mix(c[2], p.fg[2])]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_only_base_colors() {
        set_theme(5);
        assert_eq!(map(BASE_BG), THEMES[5].bg);
        assert_eq!(map(BASE_FG), THEMES[5].fg);
        assert_eq!(map([1, 2, 3]), [1, 2, 3]);
        set_neutral(true);
        assert_eq!(map(BASE_BG), BASE_BG);
        assert_eq!(map(BASE_ACCENT), THEMES[5].accent);
        set_neutral(false);
        set_theme(0);
        assert_eq!(map(BASE_FG), BASE_FG);
    }
}
