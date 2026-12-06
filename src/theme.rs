//! Themes (color palettes) and skins (the island's shape at the top edge).
//!
//! The UI is drawn with a few fixed colors (`BLACK` background, `WHITE` text, `GREEN` accent,
//! `CARD_BG` cards). The canvas swaps exactly those for the chosen palette as it paints, so
//! every page follows the theme without each draw call knowing about it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use crate::draw::Rgb;
use crate::i18n::tr;

pub struct Palette {
    pub bg: Rgb,
    pub card: Rgb,
    pub fg: Rgb,
    pub accent: Rgb,
    /// light background: eyes that would vanish on it are drawn in the text color
    pub light: bool,
}

/// The colors the UI is written in; the canvas maps these to the palette.
pub const BASE_BG: Rgb = [0, 0, 0];
pub const BASE_CARD: Rgb = [22, 22, 26];
pub const BASE_FG: Rgb = [255, 255, 255];
pub const BASE_ACCENT: Rgb = [120, 220, 140];

pub const THEMES: [Palette; 6] = [
    // classic: black and white, green accent
    Palette { bg: BASE_BG, card: BASE_CARD, fg: BASE_FG, accent: BASE_ACCENT, light: false },
    // midnight blue
    Palette { bg: [12, 17, 36], card: [24, 30, 54], fg: [226, 233, 255], accent: [118, 164, 255], light: false },
    // grape
    Palette { bg: [26, 12, 38], card: [40, 24, 56], fg: [246, 232, 255], accent: [206, 140, 255], light: false },
    // forest
    Palette { bg: [9, 26, 20], card: [20, 40, 32], fg: [226, 246, 236], accent: [104, 222, 160], light: false },
    // sunset
    Palette { bg: [36, 15, 12], card: [54, 26, 22], fg: [255, 238, 228], accent: [255, 154, 92], light: false },
    // light
    Palette { bg: [244, 244, 247], card: [232, 232, 238], fg: [22, 22, 28], accent: [30, 160, 84], light: true },
];

pub fn theme_names() -> [&'static str; 6] {
    [
        tr("Classic", "Cổ điển"),
        tr("Midnight", "Đêm xanh"),
        tr("Grape", "Tím nho"),
        tr("Forest", "Rừng"),
        tr("Sunset", "Hoàng hôn"),
        tr("Light", "Sáng"),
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

pub fn palette() -> &'static Palette {
    &THEMES[theme()]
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
