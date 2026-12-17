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
    /// The open panel's background runs from `sides[0]` on the left to `sides[1]` on the right
    /// (`bg` is their middle, for everything drawn in one flat color).
    pub sides: [Rgb; 2],
}

/// The colors the UI is written in; the canvas maps these to the palette.
pub const BASE_BG: Rgb = [0, 0, 0];
pub const BASE_CARD: Rgb = [22, 22, 26];
pub const BASE_FG: Rgb = [255, 255, 255];
pub const BASE_ACCENT: Rgb = [120, 220, 140];

/// The built-in themes; one more, CUSTOM, is made from the user's own colors.
pub const THEMES: [Palette; 9] = [
    // classic: pure black like the camera notch, white letters, green accent
    Palette { bg: BASE_BG, card: BASE_CARD, fg: BASE_FG, accent: BASE_ACCENT, light: false, sides: [BASE_BG, BASE_BG] },
    // midnight: ink blue into deep indigo, a periwinkle accent
    Palette { bg: [14, 18, 40], card: [30, 36, 70], fg: [232, 236, 255], accent: [128, 150, 255], light: false, sides: [[10, 20, 44], [22, 16, 52]] },
    // grape: plum into wine, a lilac accent
    Palette { bg: [28, 14, 38], card: [50, 30, 66], fg: [246, 236, 255], accent: [206, 150, 255], light: false, sides: [[34, 14, 50], [40, 12, 34]] },
    // forest: pine into moss, a mint accent
    Palette { bg: [12, 28, 22], card: [26, 50, 40], fg: [230, 246, 236], accent: [110, 226, 168], light: false, sides: [[8, 30, 26], [22, 32, 16]] },
    // sunset: plum dusk into ember, a warm apricot accent
    Palette { bg: [38, 16, 22], card: [66, 32, 36], fg: [255, 238, 228], accent: [255, 160, 100], light: false, sides: [[36, 14, 36], [52, 22, 14]] },
    // light: cool paper white into a soft sky, white cards, a blue accent
    Palette { bg: [238, 241, 249], card: [255, 255, 255], fg: [22, 24, 34], accent: [40, 110, 240], light: true, sides: [[246, 246, 251], [228, 236, 252]] },
    // ocean: deep teal into navy, an aqua accent
    Palette { bg: [8, 26, 38], card: [20, 48, 62], fg: [226, 246, 252], accent: [70, 212, 230], light: false, sides: [[4, 32, 38], [10, 20, 44]] },
    // graphite: charcoal, barely cooler on the right, a quiet silver-blue accent
    Palette { bg: [26, 27, 31], card: [46, 48, 54], fg: [238, 240, 244], accent: [156, 184, 222], light: false, sides: [[24, 24, 27], [28, 31, 38]] },
    // sakura: blush white into lilac mist, a rose accent
    Palette { bg: [250, 240, 245], card: [255, 255, 255], fg: [48, 24, 38], accent: [222, 70, 132], light: true, sides: [[253, 242, 244], [244, 238, 252]] },
];

/// The theme made from the user's colors (Settings → Look → Custom).
pub const CUSTOM: usize = 9;
pub const WALLPAPER: usize = 10;
pub const THEME_COUNT: usize = 11;

pub fn theme_names() -> [&'static str; THEME_COUNT] {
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
        tr("Custom", "Tự chỉnh"),
        tr("Wallpaper", "Hình nền"),
    ]
}

/// Theme `i`'s own colors (before the custom accent and tone).
pub fn theme_palette(i: usize) -> Palette {
    if i == WALLPAPER {
        let rgb = (WALL_COLOR.load(Ordering::Relaxed) as u32).to_be_bytes();
        let color = [rgb[1],rgb[2],rgb[3]];
        let tint = |base: u8, strength: u16| color.map(|v| base + (v as u16 * strength / 255) as u8);
        return Palette { bg: tint(12,38), card: tint(27,52), fg: [245,246,250],
            accent: tint(118,137), light: false, sides: [tint(8,27),tint(16,54)] };
    }
    if i == CUSTOM { custom() } else { THEMES[i.min(THEMES.len() - 1)] }
}

static WALL_COLOR: AtomicUsize = AtomicUsize::new(0x628ac5);

fn dominant(pixels: &[u8]) -> Option<usize> {
    let mut bins = [[0usize;4];512];
    for rgb in pixels.chunks_exact(4).step_by((pixels.len()/65536).max(1)) {
        let [r,g,b] = [rgb[0],rgb[1],rgb[2]].map(usize::from);
        let bin = &mut bins[(r>>5)*64+(g>>5)*8+(b>>5)];
        bin[0]+=1; bin[1]+=r; bin[2]+=g; bin[3]+=b;
    }
    let [n,r,g,b] = *bins.iter().max_by_key(|bin| bin[0])?;
    (n > 0).then(|| ((r/n)<<16) | ((g/n)<<8) | (b/n))
}

fn watch_wallpaper() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        std::thread::spawn(|| {
            let Some(base) = std::env::var_os("APPDATA") else {return};
            let path = std::path::PathBuf::from(base).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
            let mut last = None;
            loop {
                let changed = path.metadata().ok().and_then(|m| m.modified().ok());
                if theme() == WALLPAPER && changed != last {
                    if let Ok((_,_,pixels)) = crate::convert::load_rgba(&path.to_string_lossy()) {
                        if let Some(color) = dominant(&pixels) {
                            WALL_COLOR.store(color, Ordering::Relaxed);
                            last = changed;
                            crate::events::emit(crate::events::Event::Redraw);
                        }
                    }
                }
                std::thread::sleep(std::time::Duration::from_secs(15));
            }
        });
    });
}

/// The custom theme's settings: the left and right hue (0..1 around the color wheel) and how
/// light it is (0 deep dark .. 1 pale; past the middle it turns into a light theme).
pub fn custom_tune() -> [f32; 3] {
    let g = |k: &str, d: u32| crate::reg::get_dword(crate::reg::SETTINGS, k).unwrap_or(d).min(1000) as f32 / 1000.0;
    [g("CustomHueL", 620), g("CustomHueR", 880), g("CustomShade", 250)]
}

pub fn save_custom_tune(i: usize, v: f32) {
    let k = ["CustomHueL", "CustomHueR", "CustomShade"][i.min(2)];
    crate::reg::set_dword(crate::reg::SETTINGS, k, (v.clamp(0.0, 1.0) * 1000.0).round() as u32);
    CUSTOM_CACHE.with(|c| c.set(None));
}

thread_local! {
    static CUSTOM_CACHE: std::cell::Cell<Option<Palette>> = const { std::cell::Cell::new(None) };
}

/// A color from hue (0..1), saturation and value.
pub fn hsv(h: f32, s: f32, v: f32) -> Rgb {
    let h = (h.rem_euclid(1.0)) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8]
}

fn custom() -> Palette {
    if let Some(p) = CUSTOM_CACHE.with(|c| c.get()) {
        return p;
    }
    let [hl, hr, shade] = custom_tune();
    let light = shade > 0.55;
    let mid = |a: Rgb, b: Rgb| [((a[0] as u16 + b[0] as u16) / 2) as u8, ((a[1] as u16 + b[1] as u16) / 2) as u8, ((a[2] as u16 + b[2] as u16) / 2) as u8];
    let p = if light {
        // pale: a whisper of each color on white, dark letters
        let t = (shade - 0.55) / 0.45;
        let (s, v) = (0.16 - 0.08 * t, 0.94 + 0.05 * t);
        let sides = [hsv(hl, s, v), hsv(hr, s, v)];
        Palette { bg: mid(sides[0], sides[1]), card: [255, 255, 255], fg: hsv(hl, 0.35, 0.16), accent: hsv(hr, 0.75, 0.78), light: true, sides }
    } else {
        // dark: deep, rich colors, lighter as the slider goes up
        let v = 0.07 + shade / 0.55 * 0.28;
        let sides = [hsv(hl, 0.72, v), hsv(hr, 0.72, v)];
        let bg = mid(sides[0], sides[1]);
        let card = hsv((hl + hr) / 2.0 + if (hl - hr).abs() > 0.5 { 0.5 } else { 0.0 }, 0.45, (v + 0.12).min(1.0));
        Palette { bg, card, fg: hsv(hl, 0.06, 0.98), accent: hsv(hr, 0.55, 1.0), light: false, sides }
    };
    CUSTOM_CACHE.with(|c| c.set(Some(p)));
    p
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
    THEME.store(i.min(THEME_COUNT - 1), Ordering::Relaxed);
    if i == WALLPAPER { watch_wallpaper(); }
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
    let mut p = theme_palette(theme());
    let a = accent();
    if a > 0 && a < ACCENTS.len() {
        p.accent = ACCENTS[a];
    }
    let t = tone();
    if t > 0 && t < TONES.len() && !p.light {
        (p.bg, p.card) = TONES[t];
        p.sides = [p.bg, p.bg];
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

/// The open panel's two side colors (left, right) when they differ; None while the island
/// blends into the taskbar or shows a background picture, or for a flat theme.
pub fn sides() -> Option<[Rgb; 2]> {
    let p = palette();
    (!NEUTRAL.load(Ordering::Relaxed) && p.sides[0] != p.sides[1]).then_some(p.sides)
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
    fn wallpaper_samples_the_most_frequent_color() {
        assert_eq!(dominant(&[]), None);
        assert_eq!(dominant(&[20, 80, 245, 255, 200, 50, 10, 255, 22, 80, 245, 255]), Some(0x1550f5));
    }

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
