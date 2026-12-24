//! Arranging right where the buttons are: the Controls page opens onto all of its buttons, or all
//! the pages of the tab bar. A click hides one or brings it back, a drag moves it.

use std::sync::atomic::{AtomicU8, Ordering};

use super::*;

/// What is being arranged (0: nothing; leaving the Controls page ends it).
static NOW: AtomicU8 = AtomicU8::new(0);
const BUTTONS_SET: u8 = 1;
pub const PAGES_SET: u8 = 2;

pub fn arranging() -> u8 {
    NOW.load(Ordering::Relaxed)
}

pub fn arrange(what: u8) {
    NOW.store(what, Ordering::Relaxed);
}

/// The way in, at the foot of the Controls page.
pub(super) fn way_in(c: &mut Canvas, cx: &Ctx, right: f32, y: f32, a: f32, hits: &mut Hits) {
    let hit = Hit::Arrange(BUTTONS_SET);
    let t = tr("Arrange buttons", "Sắp xếp nút");
    let bw = c.text_width(t, 11.5) + 42.0;
    c.rrect(right - bw, y, bw, 26.0, 13.0, WHITE, a * mix(0.07, 0.16, cx.hv(hit)));
    ic(c, '\u{E70F}', "/", right - bw + 17.0, y + 13.0, 11.0, WHITE, a * 0.8);
    c.text(t, right - bw + 29.0, y + 13.0, 11.5, 0.0, 0.5, WHITE, a * 0.85);
    hits.add(right - bw, y - 2.0, bw, 30.0, hit);
}

pub(super) fn sheet(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let pages = arranging() == PAGES_SET;
    // ---- which of the two; back to how they were; done
    let done = tr("Done", "Xong");
    let dw = c.text_width(done, 12.0) + 26.0;
    let hit = Hit::Arrange(0);
    c.rrect(x + w - dw, y, dw, 26.0, 13.0, cx.accent, a * mix(0.85, 1.0, cx.hv(hit)));
    home::bold(c, done, x + w - dw / 2.0, y + 13.0, 12.0, 0.5, 0.5, BLACK, a);
    hits.add(x + w - dw, y - 2.0, dw, 30.0, hit);
    let reset = tr("Default", "Mặc định");
    let (rw, hit) = (c.text_width(reset, 11.5) + 16.0, Hit::ArrangeReset);
    c.text(reset, x + w - dw - 8.0 - rw / 2.0, y + 13.0, 11.5, 0.5, 0.5, WHITE, a * mix(0.6, 1.0, cx.hv(hit)));
    hits.add(x + w - dw - 8.0 - rw, y - 2.0, rw, 30.0, hit);
    let kw = ((w - dw - rw - 24.0) / 2.0).min(110.0);
    c.rrect(x, y, kw * 2.0, 26.0, 13.0, WHITE, a * 0.07);
    let (pos, lit) = pill(mkey("arrange", 0), Some(pages as usize));
    c.rrect(x + kw * pos + 2.0, y + 2.0, kw - 4.0, 22.0, 11.0, WHITE, a * 0.2 * lit);
    for (i, t) in [tr("Buttons", "Nút bấm"), tr("Pages", "Các trang")].into_iter().enumerate() {
        let hit = Hit::Arrange(i as u8 + 1);
        home::bold(c, t, x + kw * (i as f32 + 0.5), y + 13.0, 12.0, 0.5, 0.5, WHITE, a * if pages == (i == 1) { 1.0 } else { mix(0.55, 0.85, cx.hv(hit)) });
        hits.add(x + kw * i as f32, y, kw, 26.0, hit);
    }
    c.text(&c.fit(tr("Drag to move · click to hide or show", "Kéo để đổi chỗ · bấm để ẩn hoặc hiện"), 11.0, w), x + 2.0, y + 40.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);

    // ---- every one of them, the hidden ones dim
    struct Chip { icon: (char, &'static str), name: &'static str, off: bool, col: Rgb, hit: Hit }
    let chips: Vec<Chip> = if pages {
        cx.page_order.iter().map(|&p| Chip { icon: page_icon(p), name: page_name(p), off: cx.hidden_pages & (1 << p) != 0, col: page_color(p), hit: Hit::TabChip(p) }).collect()
    } else {
        let (order, hidden, _) = cx.ctrls;
        order.iter().map(|&id| Chip { icon: pages::CTRL_ICONS[id as usize], name: pages::ctrl_name(id), off: hidden & (1 << id) != 0, col: WHITE, hit: Hit::CtrlChip(id) }).collect()
    };
    let held = if pages { cx.dragging_chip.map(Hit::TabChip) } else { cx.ctrls.2.map(Hit::CtrlChip) };
    let (top, gap) = (y + 52.0, 6.0);
    let cols = if w >= 420.0 { 3 } else { 2 };
    let rows = chips.len().div_ceil(cols).max(1) as f32;
    let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let th = ((y + h - top - gap * (rows - 1.0)) / rows).min(48.0);
    for (i, chip) in chips.iter().enumerate() {
        let (bx, by) = (x + (i % cols) as f32 * (tw + gap), top + (i / cols) as f32 * (th + gap));
        let (hov, mid) = (cx.hv(chip.hit), by + th / 2.0);
        let on = if chip.off { 0.4 } else { 1.0 };
        let bg = if held == Some(chip.hit) { 0.26 } else { mix(if chip.off { 0.03 } else { 0.09 }, 0.17, hov) };
        c.rrect(bx, by, tw, th, 11.0, if held == Some(chip.hit) { cx.accent } else { WHITE }, a * bg);
        ic(c, chip.icon.0, chip.icon.1, bx + 17.0, mid, 14.0, chip.col, a * on);
        c.text(&c.fit(chip.name, 11.5, tw - 54.0), bx + 31.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.92 * on);
        // the sign at its end: what a click does
        ic(c, if chip.off { '\u{E710}' } else { IC_HIDE }, if chip.off { "+" } else { "-" }, bx + tw - 13.0, mid, 10.0, WHITE, a * mix(if chip.off { 0.55 } else { 0.25 }, 0.95, hov));
        c.say(crate::reader::state(!chip.off), bx + tw - 16.0, mid, 6.0);
        hits.add(bx, by, tw, th, chip.hit);
    }
}
