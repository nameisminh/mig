//! The QR codes read from the screen, newest first (settings key QrHistory), to show again.

const KEY: &str = "QrHistory";
/// as many as the wide Home page's list shows
pub const MAX: usize = 4;
const SEP: char = '\u{1E}';

pub fn list() -> Vec<String> {
    crate::reg::get_string(KEY).unwrap_or_default().split(SEP).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn save(items: &[String]) {
    crate::reg::set_string(KEY, &items.join(&SEP.to_string()));
}

/// Put `text` first (once), keeping the newest MAX.
pub fn add(text: &str) {
    let text = text.replace(SEP, " ");
    let mut items = list();
    items.retain(|t| *t != text);
    items.insert(0, text);
    items.truncate(MAX);
    save(&items);
}

pub fn remove(i: usize) {
    let mut items = list();
    if i < items.len() {
        items.remove(i);
        save(&items);
    }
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
        let saved = crate::reg::get_string(super::KEY).unwrap_or_default();
        crate::reg::set_string(super::KEY, "");
        for t in ["a", "b", "a", "c", "d", "e"] {
            super::add(t);
        }
        assert_eq!(super::list(), ["e", "d", "c", "a"]);
        super::remove(1);
        assert_eq!(super::list(), ["e", "c", "a"]);
        assert!(super::picture("https://ming-dev.id.vn/").is_some());
        crate::reg::set_string(super::KEY, &saved);
    }
}
