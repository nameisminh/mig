//! What the wide Home page's Saved list keeps, newest first: the QR codes read from the screen
//! (settings key QrHistory) and the colors picked (ColorHistory, "#RRGGBB").

const QR_KEY: &str = "QrHistory";
const COLOR_KEY: &str = "ColorHistory";
/// as many as the list shows
pub const MAX: usize = 3;
pub const MAX_COLORS: usize = 8;
const SEP: char = '\u{1E}';

fn items(key: &str) -> Vec<String> {
    crate::reg::get_string(key).unwrap_or_default().split(SEP).filter(|s| !s.is_empty()).map(String::from).collect()
}

/// Put `text` first (once), keeping the newest `max`.
fn push(key: &str, max: usize, text: &str) {
    let text = text.replace(SEP, " ");
    let mut list = items(key);
    list.retain(|t| *t != text);
    list.insert(0, text);
    list.truncate(max);
    crate::reg::set_string(key, &list.join(&SEP.to_string()));
}

fn remove_at(key: &str, i: usize) {
    let mut list = items(key);
    if i < list.len() {
        list.remove(i);
        crate::reg::set_string(key, &list.join(&SEP.to_string()));
    }
}

pub fn list() -> Vec<String> {
    items(QR_KEY)
}

pub fn add(text: &str) {
    push(QR_KEY, MAX, text);
}

pub fn remove(i: usize) {
    remove_at(QR_KEY, i);
}

/// The colors picked, as RGB.
pub fn colors() -> Vec<[u8; 3]> {
    items(COLOR_KEY)
        .iter()
        .filter_map(|h| {
            let v = u32::from_str_radix(h.strip_prefix('#')?, 16).ok().filter(|_| h.len() == 7)?;
            Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
        })
        .collect()
}

pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

pub fn add_color(c: [u8; 3]) {
    push(COLOR_KEY, MAX_COLORS, &hex(c));
}

pub fn remove_color(i: usize) {
    remove_at(COLOR_KEY, i);
}

/// The code drawn again, sharp (3 px a module, a 2-module margin), as opaque RGBA.
pub fn picture(text: &str) -> Option<(u32, u32, Vec<u8>)> {
    let q = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium).ok()?;
    let side = (q.size() + 4) as u32 * 3;
    let px = (0..side * side)
        .flat_map(|i| {
            let (x, y) = ((i % side) as i32 / 3 - 2, (i / side) as i32 / 3 - 2);
            let v = if q.get_module(x, y) { 0 } else { 255 };
            [v, v, v, 255]
        })
        .collect();
    Some((side, side, px))
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_newest_once_and_removes() {
        // (put back afterwards: a run without ISLAND_SETTINGS uses the real settings)
        let saved = [super::QR_KEY, super::COLOR_KEY].map(|k| crate::reg::get_string(k).unwrap_or_default());
        crate::reg::set_string(super::QR_KEY, "");
        crate::reg::set_string(super::COLOR_KEY, "");
        for t in ["a", "b", "a", "c", "d"] {
            super::add(t);
        }
        assert_eq!(super::list(), ["d", "c", "a"]);
        super::remove(1);
        assert_eq!(super::list(), ["d", "a"]);
        assert!(super::picture("https://ming-dev.id.vn/").is_some());
        super::add_color([255, 0, 16]);
        super::add_color([1, 2, 3]);
        super::add_color([255, 0, 16]);
        assert_eq!(super::colors(), [[255, 0, 16], [1, 2, 3]]);
        assert_eq!(super::hex([255, 0, 16]), "#FF0010");
        super::remove_color(0);
        assert_eq!(super::colors(), [[1, 2, 3]]);
        crate::reg::set_string(super::QR_KEY, &saved[0]);
        crate::reg::set_string(super::COLOR_KEY, &saved[1]);
    }
}
