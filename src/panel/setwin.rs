//! The settings window: a sidebar of pages on the left, the chosen page on the right. The pages
//! are the same rows the island's settings tab used to draw, with room to breathe, plus the
//! widget gallery and the phone.

use super::widget::{card_preview, edit_text};
use super::*;

/// The window's size (logical px).
pub const WIN_W: f32 = 880.0;
pub const WIN_H: f32 = 600.0;
const SIDEBAR: f32 = 220.0;
/// where a page's rows start (its title and the line under it above)
pub const TOP: f32 = 104.0;
/// the page's left edge and width
const CONTENT_X: f32 = SIDEBAR + 36.0;
const CONTENT_W: f32 = WIN_W - CONTENT_X - 36.0;
/// the sidebar's page rows: where the first one starts, how tall each is
const NAV_Y: f32 = 88.0;
const NAV_H: f32 = 38.0;

/// A point of the window (logical px) that drags it: the title strip and the top of the
/// sidebar (where nothing else is clicked).
pub fn drag_zone(x: f32, y: f32) -> bool {
    y >= 0.0 && ((y < TOP - 18.0) || (x < SIDEBAR && y < NAV_Y - 4.0))
}

/// What each page holds, in a line under its title.
pub(super) fn page_about(page: u8) -> &'static str {
    match page {
        1 => tr("Themes, colors, size and the background picture", "Chủ đề, màu sắc, kích thước và ảnh nền"),
        2 => tr("The eyes on the island and how they look", "Đôi mắt trên island và kiểu dáng của chúng"),
        3 => tr("The player, lyrics and how music looks", "Trình phát, lời bài hát và giao diện nhạc"),
        4 => tr("Clicks and controls on the island", "Thao tác chuột và nút điều khiển"),
        SP_SHORTCUTS => tr("Works even while another app is in front", "Dùng được cả khi đang mở ứng dụng khác"),
        5 => tr("Area, frame rate, sound and where videos go", "Vùng quay, khung hình, âm thanh và nơi lưu video"),
        SP_WIDGETS => tr("The Widget tab, pinned widgets and their options", "Tab Widget, widget ghim và tuỳ chọn"),
        SP_PHONE => tr("Music, volume and files from your phone", "Nhạc, âm lượng và file từ điện thoại"),
        SP_ALARM => tr("Alarms, breaks, timer and shutting down", "Báo thức, nhắc nghỉ, hẹn giờ và tắt máy"),
        SP_DISCORD => tr("What your Discord status shows, player by player", "Trạng thái Discord hiện gì, bật tắt từng nguồn"),
        _ => tr("Language, startup, updates and where the island shows", "Ngôn ngữ, khởi động, cập nhật và vị trí island"),
    }
}

/// The pages: name, icon, its square's color.
fn page_list() -> [(&'static str, char, Rgb); SETTINGS_PAGES as usize] {
    [
        (tr("General", "Chung"), '\u{E713}', [142, 142, 152]),
        (tr("Look", "Giao diện"), '\u{E790}', [175, 82, 222]),
        (tr("Eyes", "Mắt"), '\u{E7B3}', [48, 176, 199]),
        (tr("Music", "Nhạc"), '\u{EC4F}', [255, 55, 95]),
        (tr("Buttons", "Nút điều khiển"), '\u{E9E9}', [255, 149, 0]),
        (tr("Screen recording", "Quay màn hình"), '\u{E714}', [255, 69, 58]),
        (tr("Widgets", "Widget"), '\u{ECA5}', [10, 132, 255]),
        (tr("Phone", "Điện thoại"), '\u{E8EA}', [52, 199, 89]),
        (tr("Alarm", "Báo thức"), crate::remind::IC_ALARM, [94, 92, 230]),
        (tr("Shortcuts", "Phím tắt"), '\u{E765}', [90, 145, 255]),
        (tr("Discord", "Discord"), '\u{E8BD}', [88, 101, 242]),
    ]
}

/// The pages in the sidebar, top to bottom.
const ORDER: [u8; SETTINGS_PAGES as usize] = [0, SP_ALARM, 1, 2, 3, SP_DISCORD, 4, SP_SHORTCUTS, 5, 6, SP_PHONE];

/// Draw the whole window. `glass`: the blurred screen behind it. Returns how tall the page is (logical px, for scrolling).
pub fn settings_window(c: &mut Canvas, cx: &Ctx, glass: Option<&crate::setwin::Glass>, scroll: f32, (ww, wh): (f32, f32), hits: &mut Hits) -> f32 {
    let a = 1.0;
    motion_frame(NS_SETTINGS);
    // everything that stands still behind the page is one ready picture: copied whole now, and
    // around the page afterwards (over rows scrolled up under the title)
    let ground = ground(c, glass, (ww, wh));
    c.copy_outside(&ground, (0.0, 0.0, 0.0, 0.0));
    let page = cx.settings_page.min(SETTINGS_PAGES - 1);
    let pages = page_list();
    let (x, w) = (CONTENT_X, CONTENT_W);
    let (query, typing) = cx.set_find;
    let searching = !query.trim().is_empty();
    // a new page (or the search results) slides in from the side of the sidebar it is on
    let (dy, pa) = page_in(if searching { u8::MAX } else { page });
    let top = TOP - scroll + dy;
    set_buttons(true);
    let menu = if searching {
        results_page(c, cx, query, (x, top, w), a * pa, hits);
        None
    } else {
        draw_page(c, cx, page, (x, top, w), a * pa, hits)
    };
    set_buttons(false);
    // a setting just jumped to glows for a moment
    if let Some((_, fy, k)) = cx.set_flash.filter(|f| f.0 == page && !searching) {
        c.rrect(x + 2.0, fy - scroll - 17.0, w - 4.0, 34.0, 10.0, cx.accent, a * 0.28 * k);
    }
    // how far the page reaches (its lowest control), unscrolled
    let height = hits.0.iter().map(|r| r.y + r.h).fold(top, f32::max) - dy + scroll - TOP + 28.0;
    // rows scrolled up under the title can't be clicked there
    hits.0.retain(|r| r.y + r.h / 2.0 > TOP - 16.0);

    // the title, over what scrolled under it
    c.copy_outside(&ground, (SIDEBAR, TOP - 18.0, ww, wh));
    let title = if searching { tr("Search", "Tìm kiếm") } else { pages[page as usize].0 };
    home::bold(c, title, x, 44.0, 28.0, 0.0, 0.5, WHITE, a);
    let about = if searching { tr("Every page's settings", "Cài đặt của mọi trang") } else { page_about(page) };
    let about = c.fit(about, 13.0, w - 240.0);
    c.text(&about, x + 1.0, 75.0, 13.0, 0.0, 0.5, WHITE, a * 0.55);
    if scroll > 1.0 {
        c.rect(SIDEBAR, TOP - 18.0, ww - SIDEBAR, 1.0, WHITE, a * 0.08);
    }
    search_box(c, cx, query, typing, (x + w - 220.0, 48.0, 220.0, 30.0), a, hits);
    settings_rest(c, cx, page, searching, (ww, wh), menu, a, hits);
    height
}

/// The page shown just changed: how far from its place it is (px) and how much it shows. It
/// comes 14 px from where it lies in the sidebar (below or above the last one) and settles over
/// 0.3 s, fading in; the search results just fade in.
fn page_in(page: u8) -> (f32, f32) {
    thread_local!(static SHOWN: std::cell::Cell<Option<(u8, std::time::Instant, f32)>> = const { std::cell::Cell::new(None) });
    let now = std::time::Instant::now();
    let (at, dir) = match SHOWN.with(|s| s.get()) {
        Some((p, at, dir)) if p == page => (at, dir),
        Some((was, _, _)) => {
            let place = |p: u8| ORDER.iter().position(|&o| o == p).map(|i| i as f32);
            let dir = match (place(was), place(page)) {
                (Some(a), Some(b)) => (b - a).signum(),
                _ => 0.0,
            };
            SHOWN.with(|s| s.set(Some((page, now, dir))));
            (now, dir)
        }
        // the window just opened: it grows in as a whole
        None => {
            SHOWN.with(|s| s.set(Some((page, now - std::time::Duration::from_secs(1), 0.0))));
            return (0.0, 1.0);
        }
    };
    let p = (now.duration_since(at).as_secs_f32() * crate::extras::speed() / 0.3).min(1.0);
    if p >= 1.0 || crate::sys::reduce_motion() {
        return (0.0, 1.0);
    }
    motion_keep();
    let e = 1.0 - (1.0 - p).powi(3);
    (dir * 14.0 * (1.0 - e), e.min(1.0))
}

/// One settings page, its rows from `top`.
fn draw_page(c: &mut Canvas, cx: &Ctx, page: u8, (x, top, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    match page {
        1 => look_page(c, cx, (x, top, w), a, hits),
        2 => eyes_page(c, cx, (x, top, w), a, hits),
        3 => music_page(c, cx, (x, top, w), a, hits),
        SP_SHORTCUTS => shortcut_page(c, cx, (x, top, w), a, hits),
        4 => buttons_page(c, cx, (x, top, w), a, hits),
        5 => rec_page(c, cx, (x, top, w), a, hits),
        SP_WIDGETS => widgets_page(c, cx, (x, top, w), a, hits),
        SP_PHONE => phone_page(c, cx, (x, top, w), a, hits),
        SP_ALARM => alarm_page(c, cx, (x, top, w), a, hits),
        SP_DISCORD => discord_page(c, cx, (x, top, w), a, hits),
        _ => general_page(c, cx, (x, top, w), a, hits),
    }
}

fn shortcut_page(c: &mut Canvas, cx: &Ctx, (x, mut y, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::keys;
    let order: [usize; keys::HOTKEYS] = [
        keys::HK_RECORD, keys::HK_PAUSE, keys::HK_VOICE, keys::HK_MIC, 3, 9, 10, 4, 5, 6, 15, 11, 12, 13, 14, 16, keys::HK_STAGE, 17, 7, keys::HK_TEXT, 24, 25,
        keys::HK_SNAP, keys::HK_COLOR, keys::HK_ASK, keys::HK_AWAKE, keys::HK_EJECT, keys::HK_WIFI, keys::HK_ONTOP, keys::HK_NOISE, 8, 18, 19, 20, 21,
    ];
    let icons: [char; keys::HOTKEYS] = [IC_SEARCH, IC_PASTE, IC_MIC, IC_VOL, '\u{E768}', IC_PREV, IC_NEXT, IC_CAMERA, IC_HOME,
        '\u{E995}', '\u{E993}', '\u{E892}', '\u{E893}', '\u{E8B1}', '\u{E8EE}', '\u{E8AB}', '\u{E8D2}', '\u{E8D6}', '\u{E8B7}', '\u{E77F}', '\u{E9E9}', '\u{E713}', IC_RECORD, IC_MIC, '\u{F2B7}', '\u{ED14}', '\u{E70F}', '\u{E790}', '\u{E740}', '\u{E769}', crate::IC_AWAKE, crate::IC_USB, crate::IC_QR, IC_PIN, crate::IC_NOISE];
    let active = |i: usize| cx.hotkeys[i].vk != 0;
    let count = order.iter().filter(|&&i| active(i)).count();
    let adding = cx.menu == Some(210);
    let accent = crate::theme::BASE_ACCENT;
    let head = if adding { tr("Choose an action", "Chọn thao tác") } else { tr("My shortcuts", "Phím tắt của tôi") };
    home::bold(c, head, x, y + 16., 15., 0., 0.5, WHITE, a);
    let count_text = format!("{count}");
    let bx = x + c.text_width(head, 15.) + 19.;
    if !adding {
        c.circle(bx, y + 16., 10., accent, a * 0.18);
        c.text(&count_text, bx, y + 16., 11., 0.5, 0.5, accent, a);
    }
    if count < order.len() || adding {
        let hit = Hit::Set(Setting::Menu(210));
        let label = if adding { tr("Cancel", "Hủy") } else { tr("+  Add shortcut", "+  Thêm phím tắt") };
        let bw = c.text_width(label, 13.) + 30.;
        let left = x + w - bw;
        c.rrect(left, y, bw, 32., 9., accent, a * mix(0.85, 1., cx.hv(hit)));
        home::bold(c, label, left + bw/2., y+16., 13., 0.5, 0.5, BLACK, a);
        hits.add(left, y, bw, 32., hit);
    }
    y += 48.;
    if adding {
        let width = (w - 10.) / 2.;
        for (j, i) in order.into_iter().filter(|&i| !active(i)).enumerate() {
            let left = x + (j % 2) as f32 * (width + 10.);
            let top = y + (j / 2) as f32 * 58.;
            let hit = Hit::Set(Setting::Hotkey(i));
            c.rrect(left, top, width, 48., 10., WHITE, a * mix(0.07, 0.15, cx.hv(hit)));
            ic(c, icons[i], "", left+24., top+24., 16., accent, a);
            c.text(keys::shortcut_name(i), left+46., top+24., 13.5, 0., 0.5, WHITE, a);
            c.text("+", left+width-22., top+24., 18., 0.5, 0.5, WHITE, a*0.65);
            hits.add(left, top, width, 48., hit);
        }
        return None;
    }
    if let Some(i) = cx.hk_edit {
        c.rrect(x, y, w, 88., 12., accent, a*0.12);
        home::bold(c, &format!("{}  ·  {}", keys::shortcut_name(i), tr("Press the keys…", "Nhấn phím muốn gán…")), x+16., y+24., 14., 0., 0.5, accent, a);
        c.text(tr("Use F1–F24 or Ctrl / Alt / Win + a key", "Dùng F1–F24 hoặc Ctrl / Alt / Win + một phím"), x+16., y+47., 12., 0., 0.5, WHITE, a*0.85);
        c.text(tr("Esc to cancel · Delete to remove", "Esc để hủy · Delete để xóa"), x+16., y+67., 12., 0., 0.5, WHITE, a*0.65);
        hits.add(x, y, w, 88., Hit::Set(Setting::Hotkey(i)));
        y += 100.;
    } else if let Some(i) = cx.hk_fail {
        c.text(&format!("{} · {}", keys::shortcut_name(i), tr("Key in use. Try a different one.", "Phím đã được dùng. Hãy chọn phím khác.")), x, y+10., 13., 0., 0.5, RED, a);
        y += 34.;
    }
    if count == 0 && cx.hk_edit.is_none() {
        c.rrect(x, y, w, 176., 14., WHITE, a*0.055);
        let mid = x + w / 2.;
        c.circle(mid, y+49., 24., accent, a*0.14);
        ic(c, '\u{E765}', "", mid, y+49., 23., accent, a);
        home::bold(c, tr("No shortcuts yet", "Chưa có phím tắt"), mid, y+96., 16., 0.5, 0.5, WHITE, a);
        c.text(tr("Choose Add shortcut, then an action and a key.", "Chọn Thêm phím tắt, chọn thao tác rồi nhấn phím."), mid, y+123., 13., 0.5, 0.5, WHITE, a*0.65);
    }
    for i in order.into_iter().filter(|&i| active(i)) {
        let edit = Hit::Set(Setting::Hotkey(i));
        let remove = Hit::Set(Setting::HotkeyRemove(i));
        let mid = y+24.;
        c.rrect(x, y, w, 48., 10., WHITE, a*mix(0.07, 0.12, cx.hv(edit)));
        ic(c, icons[i], "", x+24., mid, 16., accent, a);
        c.text(keys::shortcut_name(i), x+46., mid, 13.5, 0., 0.5, WHITE, a);
        let label = keys::name(cx.hotkeys[i]);
        let bw = (c.text_width(&label, 12.)+22.).max(50.);
        c.rrect(x+w-54.-bw, mid-13., bw, 26., 7., WHITE, a*0.11);
        c.text(&label, x+w-54.-bw/2., mid, 12., 0.5, 0.5, WHITE, a);
        ic(c, IC_TRASH, "×", x+w-24., mid, 14., if cx.hv(remove)>0. {RED} else {WHITE}, a*0.8);
        hits.add(x, y, w-46., 48., edit);
        hits.add(x+w-46., y, 46., 48., remove);
        y += 54.;
    }
    None
}

/// Every page's words, for the search: what each page writes (its text, caught by a canvas
/// that notes text instead of drawing it), with where on the page. Built once per language.
fn index(cx: &Ctx) -> std::rc::Rc<Vec<(u8, String, f32)>> {
    thread_local!(static INDEX: std::cell::RefCell<Option<(bool, std::rc::Rc<Vec<(u8, String, f32)>>)>> = const { std::cell::RefCell::new(None) });
    let vi = crate::i18n::is_vi();
    if let Some(ix) = INDEX.with(|i| i.borrow().as_ref().filter(|(v, _)| *v == vi).map(|(_, ix)| ix.clone())) {
        return ix;
    }
    let mut rc = Canvas::new(1.0, 1.0, 1.0);
    let pages = page_list();
    let mut out = Vec::new();
    set_buttons(true);
    for &p in &ORDER {
        rc.record = Some(Vec::new());
        let mut hits = Hits(Vec::new());
        let _ = draw_page(&mut rc, cx, p, (CONTENT_X, TOP, CONTENT_W), 1.0, &mut hits);
        // the page itself, then each thing it says once (a few letters at least: no bare values)
        out.push((p, pages[p as usize].0.to_string(), TOP));
        let mut seen = std::collections::HashSet::new();
        for (s, y) in rc.record.take().unwrap_or_default() {
            let s = s.trim().to_string();
            if s.chars().filter(|ch| ch.is_alphabetic()).count() >= 3 && seen.insert(s.clone()) {
                out.push((p, s, y));
            }
        }
    }
    set_buttons(false);
    let ix = std::rc::Rc::new(out);
    // without the widget gallery's data its page drew nothing: build it again next time
    if cx.widgets.is_some() {
        INDEX.with(|i| *i.borrow_mut() = Some((vi, ix.clone())));
    }
    ix
}

/// The settings matching `query` (accents and case don't matter), best first: a name that
/// starts with it, then one with a word that does, then any; page by page in sidebar order.
fn search(cx: &Ctx, query: &str) -> Vec<(u8, String, f32)> {
    let q = fold(query.trim());
    let ix = index(cx);
    // (rank, place in the sidebar, page, text, y)
    let mut found: Vec<(u8, usize, u8, String, f32)> = ix
        .iter()
        .filter_map(|(p, s, y)| {
            let f = fold(s);
            let at = f.find(&q)?;
            let rank = if at == 0 { 0 } else if f[..at].ends_with([' ', '(', '/', '-']) { 1 } else { 2 };
            Some((rank, ORDER.iter().position(|o| o == p).unwrap_or(0), *p, s.clone(), *y))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.4.total_cmp(&b.4)));
    found.into_iter().map(|(_, _, p, s, y)| (p, s, y)).take(9).collect()
}

/// The search results in place of a page: each setting with the page it is on.
fn results_page(c: &mut Canvas, cx: &Ctx, query: &str, (x, top, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let found = search(cx, query);
    cx.set_first.set(found.first().map(|f| (f.0, f.2)));
    if found.is_empty() {
        c.text(tr("No setting has that", "Không có cài đặt nào khớp"), x + w / 2.0, top + 60.0, 13.0, 0.5, 0.5, WHITE, a * 0.5);
        return;
    }
    let pages = page_list();
    let rh = 44.0;
    caption(c, tr("Enter opens the first one", "Enter để mở kết quả đầu"), x, top, a);
    let ry0 = top + 16.0;
    card(c, x, ry0, w, &vec![rh; found.len()], a);
    for (k, (p, label, y)) in found.iter().enumerate() {
        let ry = ry0 + k as f32 * rh;
        let mid = ry + rh / 2.0;
        let hit = Hit::SetResult(*p, y.clamp(0.0, 60_000.0) as u16);
        row_hover(c, x, ry, w, rh, cx.hv(hit), a);
        let (name, icon, col) = &pages[*p as usize];
        c.rrect(x + IN, mid - 11.0, 22.0, 22.0, 6.0, *col, a);
        if !c.icon(*icon, x + IN + 11.0, mid, 12.0, [255, 255, 254], a) {
            c.circle(x + IN + 11.0, mid, 3.0, [255, 255, 254], a);
        }
        let name_w = c.text_width(name, 12.0);
        let one = c.fit(label, 13.0, w - 2.0 * IN - 34.0 - name_w - 16.0);
        c.text(&one, x + IN + 34.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
        c.text(name, x + w - IN, mid, 12.0, 1.0, 0.5, WHITE, a * 0.45);
        hits.add(x, ry, w, rh, hit);
    }
}

/// The search box in the title row (Ctrl + F types in it too).
fn search_box(c: &mut Canvas, cx: &Ctx, query: &str, typing: bool, (bx, by, bw, bh): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    c.rrect(bx, by, bw, bh, bh / 2.0, WHITE, a * if typing { 0.16 } else { mix(0.07, 0.12, cx.hv(Hit::SetSearch)) });
    let mid = by + bh / 2.0;
    ic(c, IC_SEARCH, "", bx + 15.0, mid, 11.0, WHITE, a * 0.6);
    let clear = !query.is_empty();
    let room = bw - 30.0 - if clear { 26.0 } else { 10.0 };
    if query.is_empty() && !typing {
        c.text(tr("Search settings", "Tìm cài đặt"), bx + 29.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.45);
        c.text("Ctrl+F", bx + bw - 12.0, mid, 11.0, 1.0, 0.5, WHITE, a * 0.3);
    } else {
        // the end of what is typed, if it is long
        let mut shown: &str = query;
        while c.text_width(shown, 12.5) > room {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, bx + 29.0, mid, 12.5, 0.0, 0.5, WHITE, a);
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if typing && blink {
            c.rrect(bx + 30.0 + c.text_width(shown, 12.5), mid - 7.0, 1.4, 14.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(bx, by, bw, bh, Hit::SetSearch);
    if clear {
        let (cxp, r) = (bx + bw - 14.0, 9.0);
        let on = cx.hover == Some(Hit::SetSearchClear);
        c.circle(cxp, mid, r, WHITE, a * if on { 0.24 } else { 0.12 });
        c.text("×", cxp, mid - 0.5, 13.0, 0.5, 0.5, WHITE, a * 0.8);
        hits.add(cxp - r - 3.0, by, 2.0 * r + 6.0, bh, Hit::SetSearchClear);
    }
}

/// The sidebar, an open drop-down list and the preview card.
fn settings_rest(c: &mut Canvas, cx: &Ctx, page: u8, searching: bool, (ww, wh): (f32, f32), menu: Option<Menu>, a: f32, hits: &mut Hits) {
    let pages = page_list();
    // the app: a tiny island, its name and "Settings" under it
    let accent = crate::theme::BASE_ACCENT;
    c.rrect(22.0, 35.0, 26.0, 12.0, 6.0, BLACK, a);
    c.rrect(22.0, 35.0, 26.0, 12.0, 6.0, WHITE, a * 0.12);
    c.circle(41.0, 41.0, 2.6, accent, a);
    home::bold(c, "mig", 60.0, 33.0, 16.0, 0.0, 0.5, WHITE, a);
    c.text(tr("Settings", "Cài đặt"), 60.0, 51.0, 12.0, 0.0, 0.5, WHITE, a * 0.5);
    // minimize and close, in the window's top right corner like a title bar's (close folds the
    // window back into the island)
    for (i, (set, icon, fb, red)) in [(Setting::SettingsMin, '\u{E921}', "-", false), (Setting::SettingsBack, '\u{E8BB}', "x", true)].into_iter().enumerate() {
        let hit = Hit::Set(set);
        let hv = cx.hv(hit);
        let (bw, bh) = (46.0, 32.0);
        let bx = ww - bw * (2 - i) as f32 - 8.0;
        let by = 8.0;
        if hv > 0.0 {
            let col = if red { [232, 17, 35] } else { WHITE };
            c.rrect(bx, by, bw, bh, 6.0, col, a * hv * if red { 0.9 } else { 0.08 });
        }
        ic(c, icon, fb, bx + bw / 2.0, by + bh / 2.0, 10.0, WHITE, a * mix(0.7, 1.0, hv));
        hits.add(bx, by, bw, bh, hit);
    }
    lang_and_look(c, cx, a, hits);
    // under the cursor, then the light of the page shown sliding to it
    let row_y = |row: f32| NAV_Y + row * NAV_H;
    let (ix, iw, ih) = (8.0, SIDEBAR - 16.0, NAV_H - 4.0);
    for (row, &i) in ORDER.iter().enumerate() {
        let hv = cx.hv(Hit::Set(Setting::Page(i)));
        if (i != page || searching) && hv > 0.0 {
            c.rrect(ix, row_y(row as f32), iw, ih, 10.0, WHITE, a * 0.05 * hv);
        }
    }
    let at = ORDER.iter().position(|&o| o == page).filter(|_| !searching);
    let (pos, shown) = pill(mkey("sidebar", 0), at);
    if shown > 0.0 {
        let py = row_y(pos);
        c.rrect(ix, py, iw, ih, 10.0, WHITE, a * 0.09 * shown);
        // the accent mark on its left edge
        c.rrect(ix + 2.0, py + ih / 2.0 - 8.0, 3.0, 16.0, 1.5, accent, a * shown);
    }
    for (row, &i) in ORDER.iter().enumerate() {
        let (name, icon, col) = &pages[i as usize];
        let iy = row_y(row as f32);
        let hit = Hit::Set(Setting::Page(i));
        let k = chosen_k(pos, row, shown);
        let mid = iy + ih / 2.0;
        // the page's icon in its own color, then its name
        if !c.icon(*icon, ix + 22.0, mid, 15.0, *col, a) {
            c.circle(ix + 22.0, mid, 4.0, *col, a);
        }
        c.text(name, ix + 44.0, mid, 13.5, 0.0, 0.5, WHITE, a * mix(0.82, 1.0, k));
        hits.add(ix, iy, iw, ih, hit);
    }

    // an open drop-down list lies over everything; the preview of a hovered choice in the
    // sidebar, under the pages
    if let Some(m) = menu {
        draw_menu(c, cx, &m, (TOP - 10.0, wh - 10.0), a, hits);
    }
    let low = NAV_Y + pages.len() as f32 * NAV_H + 8.0;
    preview_card(c, cx, (12.0,low,SIDEBAR-24.0,wh-low-10.0), a);
}

/// The light / dark switch in the window's top bar, left of minimize (logical px).
pub fn dark_switch() -> (f32, f32, f32, f32) {
    (WIN_W - 158.0, 12.0, 46.0, 24.0)
}

/// The top bar's VI / EN pill and light / dark switch, as on the author's site: a white pill
/// slides (squashing on the way) to the language, and the switch's knob rolls from a moon on a
/// starry night to a sun in a blue sky with clouds.
fn lang_and_look(c: &mut Canvas, cx: &Ctx, a: f32, hits: &mut Hits) {
    // fixed colors (not WHITE / BLACK, which a light theme turns around)
    const PAPER: crate::draw::Rgb = [250, 250, 252];
    const INK: crate::draw::Rgb = [16, 17, 22];
    let light = crate::theme::palette().light;
    let fg = if light { INK } else { PAPER };
    let (sx, sy, sw, sh) = dark_switch();
    // VI / EN
    let vi = i18n::is_vi();
    let (lw, lx) = (64.0, sx - 8.0 - 64.0);
    let lang = Hit::Set(Setting::Lang(!vi));
    c.rrect(lx, sy, lw, sh, sh / 2.0, fg, a * mix(0.10, 0.18, cx.hv(lang)));
    let (pos, _) = pill(mkey("langpill", 0), Some(!vi as usize));
    let f = pos.clamp(0.0, 1.0);
    let squash = 4.0 * f * (1.0 - f);
    let (pw, ph) = (29.0 * (1.0 + 0.22 * squash), (sh - 4.0) * (1.0 - 0.16 * squash));
    let pcx = lx + 2.0 + 14.5 + pos * 31.0;
    c.rrect(pcx - pw / 2.0, sy + sh / 2.0 - ph / 2.0, pw, ph, ph / 2.0, fg, a);
    for (i, t) in ["VI", "EN"].into_iter().enumerate() {
        let on = 1.0 - (pos - i as f32).abs().min(1.0);
        let col = if on > 0.5 { if light { PAPER } else { INK } } else { fg };
        c.text(t, lx + 2.0 + 14.5 + i as f32 * 31.0, sy + sh / 2.0, 10.5, 0.5, 0.5, col, a * mix(0.6, 1.0, on));
    }
    hits.add(lx, sy - 4.0, lw, sh + 8.0, lang);
    // light / dark
    let hit = Hit::Set(Setting::DarkLight);
    let k = glide(mkey("darklight", 0), light as u8 as f32).clamp(0.0, 1.0);
    let mixc = |p: crate::draw::Rgb, q: crate::draw::Rgb| -> crate::draw::Rgb {
        [mix(p[0] as f32, q[0] as f32, k) as u8, mix(p[1] as f32, q[1] as f32, k) as u8, mix(p[2] as f32, q[2] as f32, k) as u8]
    };
    let r = sh / 2.0;
    c.rrect(sx - 1.0, sy - 1.0, sw + 2.0, sh + 2.0, r + 1.0, fg, a * mix(0.14, 0.24, cx.hv(hit)));
    c.rrect(sx, sy, sw, sh, r, mixc([22, 23, 28], [26, 128, 227]), a);
    // night: stars on the right
    for (dx, dy, rr) in [(0.62, 0.30, 0.9), (0.74, 0.62, 0.7), (0.86, 0.36, 0.9), (0.55, 0.70, 0.6)] {
        c.circle(sx + sw * dx, sy + sh * dy, rr, PAPER, a * (1.0 - k) * 0.9);
    }
    // day: white clouds drifting in from the left, at the bottom
    let drift = (1.0 - k) * -10.0;
    for (dx, rr) in [(8.0, 3.0), (12.5, 4.0), (17.5, 3.0)] {
        c.circle(sx + dx + drift, sy + sh - 5.0, rr, [235, 245, 255], a * k);
    }
    // the knob: a grey moon with craters, rolling over to a yellow sun
    let kr = r - 3.0;
    let kx = mix(sx + 3.0 + kr, sx + sw - 3.0 - kr, k);
    let ky = sy + r;
    c.circle(kx, ky, kr + 3.0, PAPER, a * 0.06);
    c.circle(kx, ky, kr, mixc([201, 202, 208], [255, 208, 33]), a);
    c.circle(kx - kr * 0.3, ky - kr * 0.25, kr * 0.28, [166, 168, 176], a * (1.0 - k));
    c.circle(kx + kr * 0.3, ky + kr * 0.3, kr * 0.16, [174, 176, 184], a * (1.0 - k));
    hits.add(sx - 4.0, sy - 4.0, sw + 8.0, sh + 8.0, hit);
}

/// The window's background over `(x, y, w, h)`: the theme's base lit by soft pools of light
/// (the accent from the top right, a deep blue from the bottom left) and a faint sheen at the
/// top. Always the same light at the same place, so a part can be redrawn alone.
/// The window's backdrop over this part of it: black, then one flat see-through tint (no glows or
/// gradients: those over the whole window cost ~20 ms a frame and made scrolling stutter).
fn backdrop(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), (ww, _): (f32, f32), a: f32) {
    let (col, al) = tint(a);
    match crate::theme::sides() {
        // the theme's colors running in from both sides of the whole window
        Some([l, r]) => c.hgrad_columns((x, y, w, h), 0.0, l, ww, r, al),
        None => c.rect(x, y, w, h, col, al),
    }
}

type GroundKey = (u32, u32, u32, (Rgb, u32), Option<[Rgb; 2]>, u32, u32);
thread_local!(static KEPT: std::cell::RefCell<Option<(GroundKey, std::rc::Rc<tiny_skia::Pixmap>)>> = const { std::cell::RefCell::new(None) });

/// The settings window closed: its background (a few MB) is not kept.
pub fn drop_ground() {
    KEPT.with(|k| *k.borrow_mut() = None);
}

/// The backdrop with the glass under it and the sidebar a shade darker, kept until one of them
/// changes (blending them over the whole window every frame made scrolling stutter).
fn ground(c: &Canvas, glass: Option<&crate::setwin::Glass>, (ww, wh): (f32, f32)) -> std::rc::Rc<tiny_skia::Pixmap> {
    let (col, al) = tint(1.0);
    let shade = 0.18 * crate::setwin::dim_k();
    let key: GroundKey = (c.pm.width(), c.pm.height(), c.scale.to_bits(), (col, al.to_bits()), crate::theme::sides(), shade.to_bits(), glass.map_or(0, |g| g.id));
    if let Some(pm) = KEPT.with(|k| k.borrow().as_ref().filter(|k| k.0 == key).map(|k| k.1.clone())) {
        return pm;
    }
    let mut g = Canvas::new(ww, wh, c.scale);
    backdrop(&mut g, (0.0, 0.0, ww, wh), (ww, wh), 1.0);
    g.rect(0.0, 0.0, SIDEBAR, wh, BLACK, shade);
    if let Some(glass) = glass {
        crate::setwin::lay_under(g.pm.data_mut(), glass.pm.data());
    }
    let pm = std::rc::Rc::new(g.pm);
    KEPT.with(|k| *k.borrow_mut() = Some((key, pm.clone())));
    pm
}

/// The backdrop's color and how much it covers.
fn tint(a: f32) -> (Rgb, f32) {
    let see = crate::setwin::bg_alpha();
    let p = crate::theme::palette();
    // a light theme writes in dark letters: its own pale background (milky, if see-through)
    if p.light {
        return (p.bg, if see >= 1.0 { 1.0 } else { see.max(0.82) });
    }
    // a colored theme (or background tone): the window wears it too
    if p.bg != crate::theme::BASE_BG || crate::theme::sides().is_some() {
        return (p.bg, see.min(1.0));
    }
    // the tint over black, worked out here; see-through it is a darkened glass
    let k = 0.45 * a * if see >= 1.0 { 1.0 } else { 0.6 };
    ([(44.0 * k) as u8, (44.0 * k) as u8, (58.0 * k) as u8], see.min(1.0))
}

// ---------------------------------------------------------------- alarm

fn alarm_option(c:&mut Canvas, cx:&Ctx, hits:&mut Hits, hit:Hit, label:&str, selected:bool,
                (x,y,w):(f32,f32,f32), a:f32) {
    let color=if selected {crate::TIMER_FOCUS}else{WHITE};
    c.rrect(x,y,w,26.,8.,color,a*if selected {0.18}else{0.07+cx.hv(hit)*0.08});
    c.text(label,x+w/2.,y+13.,12.,0.5,0.5,color,a*if selected {1.}else{0.75});
    hits.add(x,y,w,26.,hit);
}

fn alarm_status(cx:&Ctx,alarm:crate::remind::Alarm)->String {
    let (y,m,d,_)=cx.info.ymd;
    let clock=&cx.info.clock;
    let left=clock.get(..2).and_then(|s|s.parse::<u32>().ok())
        .zip(clock.get(3..5).and_then(|s|s.parse::<u32>().ok()))
        .and_then(|(h,min)|alarm.remaining((y,m,d),h*60+min,std::time::Instant::now()));
    let name=match alarm.repeat {
        0=>tr("Once","Một lần"),
        127=>tr("Daily","Mỗi ngày"),
        _=>tr("Selected days","Ngày đã chọn"),
    };
    if let Some(n)=left {
        let days=if n>=1440 {format!("{} {} ",n/1440,tr("d","ngày"))}else{String::new()};
        format!("{name}   ·   {} {days}{} {} {} {}",tr("In","Còn"),(n/60)%24,tr("h","giờ"),n%60,tr("min","phút"))
    } else {name.into()}
}

fn alarm_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let alarm = cx.alarms[cx.alarm_slot];
    let (on, at) = (alarm.on, alarm.at);
    caption(c, tr("Alarms", "Báo thức"), x, ry, a);
    ry += 16.0;
    alarm_slots(c, cx, x, ry + 14.0, w, 28.0, a, hits);
    ry += 35.0;
    let (r1, r2, r3) = (44.0, 52.0, 40.0);
    card(c, x, ry, w, &[r1, r2, r3], a);

    // on / off
    let mid = ry + r1 / 2.0;
    row_hover(c, x, ry, w, r1, cx.hv(Hit::AlarmToggle), a);
    let col = if on { crate::TIMER_FOCUS } else { WHITE };
    ic(c, crate::remind::IC_ALARM, "A", x + IN + 8.0, mid, 15.0, col, a * if on { 1.0 } else { 0.55 });
    c.text(&alarm_status(cx, alarm), x + IN + 26.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    toggle(c, cx, right, mid, on, Hit::AlarmToggle, a, hits);
    hits.add(x, ry, w - 60.0, r1, Hit::AlarmToggle);
    ry += r1;

    // the time, big, with - / +
    let mid = ry + r2 / 2.0;
    row_label(c, tr("Time", "Giờ"), x, mid - ROW_H / 2.0, a);
    let (bw, tw) = (30.0, 92.0);
    let x0 = right - (2.0 * bw + tw);
    for (up, bx) in [(false, x0 + bw / 2.0), (true, right - bw / 2.0)] {
        let hov = cx.hv(Hit::AlarmStep(up));
        let k = bump(cx, Hit::AlarmStep(up));
        c.circle(bx, mid, 14.0 * k, WHITE, a * mix(0.10, 0.22, hov));
        c.rrect(bx - 6.0 * k, mid - k, 12.0 * k, 2.0 * k, k, WHITE, a);
        if up {
            c.rrect(bx - k, mid - 6.0 * k, 2.0 * k, 12.0 * k, k, WHITE, a);
        }
        hits.add(bx - 16.0, mid - 16.0, 32.0, 32.0, Hit::AlarmStep(up));
    }
    let t = crate::remind::hhmm(at);
    home::bold(c, &t, x0 + bw + tw / 2.0, mid, 24.0, 0.5, 0.5, if on { WHITE } else { [150, 150, 150] }, a);
    ry += r2;

    // the name, and what the screen says when it rings: click to change, Enter to keep
    let mid = ry + r3 / 2.0;
    row_label(c, tr("Words when it rings", "Chữ khi reo"), x, mid - ROW_H / 2.0, a);
    let (name, typing) = &cx.alarm_name;
    let fw = 220.0;
    let fx = right - fw;
    let hov = cx.hv(Hit::AlarmLabel);
    c.rrect(fx, mid - 13.0, fw, 26.0, 8.0, WHITE, a * if *typing { 0.16 } else { mix(0.07, 0.12, hov) });
    let shown = if *typing { name.clone() } else { c.fit(name, 12.5, fw - 24.0) };
    c.text(&shown, fx + 10.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.95);
    if *typing {
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if blink {
            let cx_ = fx + 10.0 + c.text_width(&shown, 12.5) + 1.5;
            c.rrect(cx_, mid - 7.0, 1.4, 14.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(fx, mid - 15.0, fw, 30.0, Hit::AlarmLabel);
    ry += r3 + 6.0;
    let heads=i18n::weekday_heads();
    let left=x+104.;
    let space=w-104.;
    c.text(tr("Shown as","Kiểu chữ"),x+IN,ry+13.,12.5,0.,0.5,WHITE,a);
    for (i,t) in [tr("Running","Chữ chạy"),tr("Standing","Chữ hiện")].into_iter().enumerate() {
        let bw=(space+4.)/2.;
        alarm_option(c,cx,hits,Hit::AlarmStill(i==1),t,alarm.still==(i==1),(left+i as f32*bw,ry,bw-4.),a);
    }
    ry+=34.;
    c.text(tr("Repeat","Lặp lại"),x+IN,ry+13.,12.5,0.,0.5,WHITE,a);
    let day_w=(space-166.)/7.;
    for (i,t) in heads.iter().enumerate() {
        alarm_option(c,cx,hits,Hit::AlarmDay(i as u8),t,alarm.repeat&(1<<i)!=0,
            (left+i as f32*day_w,ry,day_w-4.),a);
    }
    alarm_option(c,cx,hits,Hit::AlarmDay(8),tr("Daily","Mỗi ngày"),alarm.repeat==127,(x+w-166.,ry,82.),a);
    alarm_option(c,cx,hits,Hit::AlarmDay(7),tr("Once","Một lần"),alarm.repeat==0,(x+w-80.,ry,80.),a);
    ry+=34.;
    c.text(tr("Snooze","Báo lại"),x+IN,ry+13.,12.5,0.,0.5,WHITE,a);
    for (i,n) in [5,10,15].into_iter().enumerate() {
        let bw=(space+4.)/3.;
        alarm_option(c,cx,hits,Hit::AlarmDelay(n),&format!("{n} {}",tr("min","phút")),alarm.delay==n,
            (left+i as f32*bw,ry,bw-4.),a);
    }
    ry+=34.;
    c.text(tr("Sound","Chuông"),x+IN,ry+13.,12.5,0.,0.5,WHITE,a);
    for (i,t) in [tr("Alarm 1","Báo thức 1"),tr("Alarm 4","Báo thức 4"),tr("Chimes","Chuông gió"),tr("Calendar","Lịch")].into_iter().enumerate() {
        let bw=(space+4.)/4.;
        alarm_option(c,cx,hits,Hit::AlarmTone(i),t,alarm.tone==i,(left+i as f32*bw,ry,bw-4.),a);
    }
    ry+=41.;

    // the break reminder
    caption(c, tr("Breaks", "Nghỉ ngơi"), x, ry, a);
    ry += 16.0;
    card(c, x, ry, w, &[44.0], a);
    let mid = ry + 22.0;
    ic(c, crate::remind::IC_EYE, "E", x + IN + 8.0, mid, 15.0, WHITE, a * 0.8);
    c.text(tr("Rest your eyes every", "Nhắc nghỉ sau mỗi"), x + IN + 26.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let seg_w = 52.0;
    let n = crate::remind::BREAKS.len() as f32;
    let x0 = right + 6.0 - seg_w * n;
    c.rrect(x0, mid - 11.0, seg_w * n, 22.0, 11.0, WHITE, a * 0.07);
    let (pos, shown) = pill(mkey("breaks", 1), crate::remind::BREAKS.iter().position(|m| *m == cx.break_every));
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        let hv = cx.hv(Hit::Break(*m));
        if cx.break_every != *m && hv > 0.0 {
            c.rrect(x0 + seg_w * i as f32 + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.12 * hv);
        }
    }
    if shown > 0.0 {
        c.rrect(x0 + seg_w * pos + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.92 * shown);
    }
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let k = chosen_k(pos, i, shown);
        let t = if *m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m} {}", tr("min", "phút")) };
        c.text(&t, sx + seg_w / 2.0, mid, 11.5, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
        hits.add(sx, mid - 14.0, seg_w, 28.0, Hit::Break(*m));
    }
    ry += 50.0;
    // drinking water and standing up, each every so many minutes
    card(c, x, ry, w, &[44.0, 44.0], a);
    for (k, (icon, label)) in [(crate::remind::IC_WATER, tr("Drink water every", "Nhắc uống nước sau mỗi")), (crate::remind::IC_STAND, tr("Stand up every", "Nhắc đứng dậy sau mỗi"))].into_iter().enumerate() {
        let mid = ry + 22.0 + k as f32 * 44.0;
        ic(c, icon, if k == 0 { "W" } else { "S" }, x + IN + 8.0, mid, 15.0, WHITE, a * 0.8);
        c.text(label, x + IN + 26.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
        let opts = crate::remind::NUDGES;
        let seg_w = 52.0;
        let x0 = right + 6.0 - seg_w * opts.len() as f32;
        c.rrect(x0, mid - 11.0, seg_w * opts.len() as f32, 22.0, 11.0, WHITE, a * 0.07);
        let now = cx.nudges[k];
        let (pos, shown) = pill(mkey("nudge", k), opts.iter().position(|m| *m == now));
        for (i, m) in opts.iter().enumerate() {
            let hv = cx.hv(Hit::Nudge(k as u8, *m));
            if now != *m && hv > 0.0 {
                c.rrect(x0 + seg_w * i as f32 + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.12 * hv);
            }
        }
        if shown > 0.0 {
            c.rrect(x0 + seg_w * pos + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.92 * shown);
        }
        for (i, m) in opts.iter().enumerate() {
            let sx = x0 + seg_w * i as f32;
            let kk = chosen_k(pos, i, shown);
            let t = if *m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m} {}", tr("min", "phút")) };
            c.text(&t, sx + seg_w / 2.0, mid, 11.5, 0.5, 0.5, mix_rgb(WHITE, BLACK, kk), a * mix(0.75, 1.0, kk));
            hits.add(sx, mid - 14.0, seg_w, 28.0, Hit::Nudge(k as u8, *m));
        }
    }
    ry += 94.0;
    let status=if let (Some((secs,focus)),true)=(cx.timer,cx.pomodoro>0) {
        format!("Pomodoro   ·   {}/4   ·   {}   {:02}:{:02}",cx.pomodoro,
            if focus {tr("Focus","Tập trung")} else {tr("Break","Nghỉ")},secs/60,secs%60)
    } else { tr("Pomodoro   ·   4 × 25 min   ·   5 min breaks","Pomodoro   ·   4 × 25 phút   ·   Nghỉ 5 phút").into() };
    c.text(&status,x+IN,ry+17.,12.5,0.,0.5,WHITE,a*0.9);
    if cx.timer.is_none() || cx.pomodoro>0 {
        let stop=cx.pomodoro>0;
        alarm_option(c,cx,hits,Hit::Pomodoro,if stop {tr("Stop","Dừng")}else{tr("Start","Bắt đầu")},true,(x+w-110.,ry+4.,110.),a);
    } else {
        c.text(tr("Timer running","Đang hẹn giờ"),right,ry+17.,12.,1.,0.5,WHITE,a*0.6);
    }
    ry += 36.0;
    // something to hear while working, or falling asleep
    c.text(tr("Background sound", "Tiếng nền"), x + IN, ry + 17.0, 12.5, 0.0, 0.5, WHITE, a * 0.9);
    let bw = (x + w - left + 4.0) / crate::noise::KINDS.len() as f32;
    for k in crate::noise::KINDS {
        alarm_option(c, cx, hits, Hit::Noise(k), crate::noise::name(k), crate::noise::now() == k, (left + k as f32 * bw, ry + 4.0, bw - 4.0), a);
    }
    ry += 50.0;

    // the timer on the Controls tab: how long a round is, and the break after it; and when the
    // computer shuts itself down
    caption(c, tr("Timer and shutdown", "Hẹn giờ và tắt máy"), x, ry, a);
    ry += 16.0;
    card(c, x, ry, w, &[ROW_H; 3], a);
    // minutes: − / + step through the usual lengths, a click on the number types any
    let (focus, rest) = (cx.timer_len.0 as u32, cx.timer_len.1 as u32);
    let (dec, inc) = steps(focus, &FOCUS_MIN);
    let text = format!("{focus} {}", tr("min", "phút"));
    num_row(c, cx, tr("Timer", "Hẹn giờ"), (x, ry, w), N_FOCUS, &text, dec.map(|m| Setting::TimerFocus(m as usize)), inc.map(|m| Setting::TimerFocus(m as usize)), a, hits);
    ry += ROW_H;
    let (dec, inc) = steps(rest, &BREAK_MIN);
    let text = if rest == 0 { tr("No break", "Không nghỉ").to_string() } else { format!("{rest} {}", tr("min", "phút")) };
    num_row(c, cx, tr("Break after", "Nghỉ sau đó"), (x, ry, w), N_BREAK, &text, dec.map(|m| Setting::TimerBreak(m as usize)), inc.map(|m| Setting::TimerBreak(m as usize)), a, hits);
    ry += ROW_H;
    // shut the computer down in so many minutes (0: not); − / + from the minutes left now
    let left = cx.shutdown_left.unwrap_or(0);
    let (dec, inc) = steps(left, &SHUTDOWN_MIN);
    let text = if left == 0 { tr("Off", "Tắt").to_string() } else { format!("{left} {}", tr("min", "phút")) };
    num_row(c, cx, tr("Shut down in", "Tắt máy sau"), (x, ry, w), N_SHUTDOWN, &text, dec.map(|m| Setting::ShutdownIn(m as usize)), inc.map(|m| Setting::ShutdownIn(m as usize)), a, hits);
    ry += ROW_H + GAP;

    // a Google / Outlook calendar by its private iCal link: the island tells 5 min before
    caption(c, tr("Google / Outlook calendar", "Lịch Google / Outlook"), x, ry, a);
    ry += 16.0;
    card(c, x, ry, w, &[ROW_H + 6.0, ROW_H], a);
    let mid = ry + (ROW_H + 6.0) / 2.0;
    ic(c, crate::widgets::IC_CAL, "C", x + IN + 8.0, mid, 15.0, WHITE, a * 0.8);
    c.text(tr("iCal link", "Link iCal"), x + IN + 26.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let link = crate::ical::url();
    // the link is a key to the calendar: only its site shows
    let shown = link.split("://").nth(1).and_then(|r| r.split('/').next()).map(|h| format!("{h}/…")).unwrap_or_default();
    let fx = x + w * 0.36;
    edit_text(c, cx, crate::ical::EDIT, &shown, tr("Paste the private iCal address…", "Dán địa chỉ iCal bí mật…"), (fx, mid, right - fx), 12.0, 0.9, a, hits);
    ry += ROW_H + 6.0;
    let state = match crate::ical::status() {
        _ if link.trim().is_empty() => tr("Google: Settings → your calendar → Secret address in iCal format", "Google: Cài đặt → lịch của bạn → Địa chỉ bí mật ở định dạng iCal").to_string(),
        (_, Some(e)) => format!("{} · {e}", tr("Could not read it", "Chưa đọc được")),
        (Some(n), None) => format!("{} {n} {} · {}", tr("Read:", "Đã đọc:"), tr("events today", "sự kiện hôm nay"), tr("tells you 5 min before", "báo trước 5 phút")),
        (None, None) => tr("Reading…", "Đang đọc…").to_string(),
    };
    let state = c.fit(&state, 11.5, w - 2.0 * IN);
    c.text(&state, x + IN, ry + ROW_H / 2.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);
    None
}

// ---------------------------------------------------------------- widgets

/// The Widget tab on or off, the gallery of widgets (pin to a side of the island, show in the
/// tab), and the widgets' own choices.
/// A gallery card at rest, drawn once and then copied (again every few seconds, for its numbers):
/// what its look depends on, the picture
/// (from 6 px outside the card) and its click areas (from the card's corner).
struct Still {
    key: (bool, bool, u8, bool, u32, u32, bool),
    pic: tiny_skia::Pixmap,
    made: std::time::Instant,
    hits: Vec<HitRect>,
}

/// (when the page was last drawn, card -> its still). Only a card being pointed at or moving is
/// drawn for real (its numbers live); the rest are copies, so the page of twenty-odd widgets
/// costs a few copies a frame.
/// How long a card at rest shows the same numbers.
const STILL_SECS: u64 = 10;

/// (+ when the page came up: its first seconds refresh every second, while the numbers come in)
type Stills = (Option<std::time::Instant>, std::collections::HashMap<usize, Still>, Option<std::time::Instant>);
thread_local! {
    static STILLS: std::cell::RefCell<Stills> = std::cell::RefCell::new((None, std::collections::HashMap::new(), None));
}

/// Where a gallery card's motion is this frame.
struct CardLook {
    /// pinned (springs past 1 a little), shown in the tab
    pg: f32,
    tk: f32,
    /// pointed at: the card, its eye, its icon / number chip
    hov: f32,
    ek: f32,
    mk: f32,
    /// a click's flash on the card, and the bumps of the eye and the chip
    flash: (f32, f32, f32),
    eye_s: f32,
    mode_s: f32,
}

/// One card of the gallery: its plate, the widget's picture, the side badge, name, eye and chip.
#[allow(clippy::too_many_arguments)]
fn gallery_card(c: &mut Canvas, cx: &Ctx, v: &WidgetView, id: usize, (bx, by, cw, ch, pv_h): (f32, f32, f32, f32, f32), k: &CardLook, (accent, on_acc): (Rgb, Rgb), left: bool, a: f32, hits: &mut Hits) {
    use crate::widgets as wd;
    let pinnable = wd::pinnable(id);
    let mode = if pinnable { v.pins[id] } else { wd::OFF };
    let pinned = mode != wd::OFF;
    let (pg, tk, hov) = (k.pg, k.tk, k.hov);
    let pk = pg.clamp(0.0, 1.0);
    let hit = Hit::Set(Setting::WGal(id));
    let (fl, ring, ra) = k.flash;
    if ra > 0.0 {
        c.rrect(bx - ring, by - ring, cw + 2.0 * ring, ch + 2.0 * ring, 15.0 + ring, accent, a * ra);
    }
    // a thin light edge (the accent, glowing, when pinned), then a soft top-lit face
    c.rrect(bx - 4.0, by - 4.0, cw + 8.0, ch + 8.0, 20.0, accent, a * 0.14 * pk);
    c.rrect(bx - 1.5, by - 1.5, cw + 3.0, ch + 3.0, 17.0, accent, a * pk);
    c.rrect(bx - 1.0, by - 1.0, cw + 2.0, ch + 2.0, 16.0, WHITE, a * mix(0.10, 0.22, hov) * (1.0 - pk));
    c.rrect(bx, by, cw, ch, 15.0, BLACK, a * 0.6);
    c.rrect(bx, by, cw, ch, 15.0, WHITE, a * (0.07 + 0.04 * hov + fl));
    c.rrect(bx, by, cw, ch, 15.0, accent, a * 0.10 * pk);
    hits.add(bx, by, cw, ch, hit);
    // the picture on its own dark plate: dimmed when the card is out of the tab
    let (px, py, pw) = (bx + 7.0, by + 7.0, cw - 14.0);
    c.rrect(px - 1.0, py - 1.0, pw + 2.0, pv_h + 2.0, 11.0, WHITE, a * 0.09);
    c.rrect(px, py, pw, pv_h, 10.0, BLACK, a * 0.85);
    let lit = tk.max(pk);
    card_preview(c, cx, v, id, (px, py, pw, pv_h), a * mix(0.45, 1.0, lit));
    // its side on the island: a badge that pops out
    if pg > 0.01 {
        let (kx, ky, s) = (bx + cw - 6.0, by + 6.0, pg.max(0.0));
        c.circle(kx, ky, 13.0 * s, accent, a * 0.18 * pk);
        c.circle(kx, ky, 10.0 * s, accent, a * pk);
        let t = if left { tr("L", "T") } else { tr("R", "P") };
        home::bold(c, t, kx, ky, 10.0 * s.max(0.3), 0.5, 0.5, on_acc, a * pk);
    }
    // the name, then (right) how it pins and whether it shows in the tab
    let ny = by + 7.0 + pv_h + 18.0;
    let mut right = bx + cw - 6.0;
    let eye = Hit::Set(Setting::WShow(id));
    if k.ek > 0.0 {
        c.circle(right - 11.0, ny, 11.0, WHITE, a * 0.12 * k.ek);
    }
    // the eye opens and shuts: one icon fades into the other, with a little bump
    let es = 12.0 * k.eye_s;
    ic(c, '\u{E7B3}', "o", right - 11.0, ny, es, WHITE, a * 0.85 * tk);
    ic(c, '\u{ED1A}', "-", right - 11.0, ny, es, WHITE, a * 0.35 * (1.0 - tk));
    hits.add(right - 23.0, ny - 12.0, 24.0, 24.0, eye);
    right -= 26.0;
    if pk > 0.01 {
        // icon or number on the island: a click switches (it grows in as the card is pinned)
        let s = k.mode_s;
        let (mw, mh) = (28.0 * pk * s, 18.0 * s);
        let mx = right - 14.0 * pk;
        c.rrect(mx - mw / 2.0, ny - mh / 2.0, mw, mh, mh / 2.0, accent, a * (0.22 + 0.15 * k.mk) * pk);
        if mode == wd::NUMBER {
            c.text("123", mx, ny, 9.5 * s, 0.5, 0.5, WHITE, a * pk);
        } else {
            c.circle(mx, ny, 3.5 * s, WHITE, a * pk);
        }
        if pinned {
            hits.add(right - 30.0, ny - 12.0, 32.0, 24.0, Hit::Set(Setting::WPinMode(id)));
        }
        right -= 32.0 * pk;
    }
    let name = c.fit(wd::card_name(id), 13.0, right - bx - 12.0);
    home::bold(c, &name, bx + 10.0, ny, 13.0, 0.0, 0.5, WHITE, a * mix(0.5, 1.0, lit));
    if !pinnable && hov > 0.0 {
        // these can only show in the tab: say so where the side would be
        c.text(tr("tab only", "chỉ ở tab"), bx + cw - 10.0, by + 14.0, 9.0, 1.0, 0.5, WHITE, a * 0.5 * hov);
    }
}

fn widgets_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::widgets as wd;
    let Some(v) = cx.widgets.as_ref() else { return None };
    // back on the page after a while: the cards show what is current
    STILLS.with(|p| {
        let mut p = p.borrow_mut();
        if p.0.is_none_or(|t| t.elapsed().as_secs_f32() > 1.5) {
            p.1.clear();
            p.2 = Some(std::time::Instant::now());
        }
        p.0 = Some(std::time::Instant::now());
    });
    let mut menu = None;

    // ---- the tab
    caption(c, tr("Widget tab", "Tab Widget"), x, ry, a);
    ry += 16.0;
    let rh = 48.0;
    card(c, x, ry, w, &[rh], a);
    let mid = ry + rh / 2.0;
    let shown = cx.hidden_pages & (1 << T_WIDGET) == 0;
    row_hover(c, x, ry, w, rh, cx.hv(Hit::Set(Setting::WTab)), a);
    c.text(tr("Show the Widget tab", "Hiện tab Widget"), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let sub = c.fit(tr("The widgets you pick, a page each, when the island opens", "Các widget bạn chọn, mở island là thấy"), 11.0, w - 90.0);
    c.text(&sub, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    switch(c, cx, x + w - IN, mid, shown, Setting::WTab, a, hits);
    hits.add(x, ry, w - 60.0, rh, Hit::Set(Setting::WTab));
    ry += rh + 22.0;

    caption(c,tr("Page order","Thứ tự trang"),x,ry,a);
    c.text(tr("Drag a button to change the order in the Widget tab.", "Kéo nút sang trái hoặc phải để đổi thứ tự trong tab Widget."),x+102.0,ry+5.0,11.5,0.0,0.5,WHITE,a*0.65);
    ry+=18.0;
    let labels=[tr("System","Máy"),tr("Clock","Giờ"),tr("Tools","Công cụ"),"AI",tr("Week","Tuần"),tr("Usage","Sử dụng"),tr("Sun","Mặt trời")];
    let step=(w+4.0)/labels.len() as f32;
    for (i,id) in crate::widgets::order().into_iter().enumerate() {
        button(c,cx,labels[id as usize],x+i as f32*step,ry,step-4.0,30.0,Hit::WidgetChip(id),false,a,hits);
    }
    ry+=46.0;
    // ---- the gallery
    let accent = crate::theme::BASE_ACCENT;
    // text on the accent: dark on a bright accent, light on a deep one
    let on_acc = {
        let m = crate::theme::map(accent);
        if 0.299 * m[0] as f32 + 0.587 * m[1] as f32 + 0.114 * m[2] as f32 > 150.0 { BLACK } else { [255, 255, 254] }
    };
    caption(c, tr("Choose widgets", "Chọn widget"), x, ry, a);
    ry += 18.0;
    // the side new pins go to: two pills, the lit one slides to the chosen side
    let (l, r) = (tr("Left", "Trái"), tr("Right", "Phải"));
    let (pw, ph) = (78.0, 28.0);
    let (pos, _) = pill(mkey("wside", 0), Some(cx.w_right as usize));
    for (i, right) in [false, true].into_iter().enumerate() {
        let sx = x + i as f32 * (pw + 8.0);
        let hit = Hit::Set(Setting::WSide(right));
        let (hv, off) = (cx.hv(hit), 1.0 - chosen_k(pos, i, 1.0));
        c.rrect(sx, ry, pw, ph, ph / 2.0, WHITE, a * mix(0.14, 0.24, hv) * off);
        c.rrect(sx + 1.0, ry + 1.0, pw - 2.0, ph - 2.0, ph / 2.0 - 1.0, BLACK, a * off);
        c.rrect(sx + 1.0, ry + 1.0, pw - 2.0, ph - 2.0, ph / 2.0 - 1.0, WHITE, a * mix(0.05, 0.10, hv) * off);
        if cx.w_right != right {
            hits.add(sx, ry - 4.0, pw, ph + 8.0, hit);
        }
    }
    {
        // the lit pill, swelling a touch as it is clicked
        let k = 1.0 + (bump(cx, Hit::Set(Setting::WSide(cx.w_right))) - 1.0) * 0.3;
        let (bw, bh) = (pw * k, ph * k);
        let (sx, sy) = (x + pos * (pw + 8.0) + (pw - bw) / 2.0, ry + (ph - bh) / 2.0);
        c.rrect(sx - 3.0, sy - 3.0, bw + 6.0, bh + 6.0, bh / 2.0 + 3.0, accent, a * 0.16);
        c.rrect(sx, sy, bw, bh, bh / 2.0, accent, a);
    }
    for (i, t) in [l, r].into_iter().enumerate() {
        let sx = x + i as f32 * (pw + 8.0);
        let k = chosen_k(pos, i, 1.0);
        let hv = cx.hv(Hit::Set(Setting::WSide(i == 1)));
        c.text(t, sx + pw / 2.0, ry + ph / 2.0, 12.5, 0.5, 0.5, WHITE, a * mix(0.75, 1.0, hv) * (1.0 - k));
        home::bold(c, t, sx + pw / 2.0, ry + ph / 2.0, 12.5, 0.5, 0.5, on_acc, a * k);
    }
    ry += ph + 12.0;
    let hint = format!(
        "{} {} · {}",
        tr("Click a card to pin it to the closed island, on the", "Bấm thẻ để ghim lên island thu gọn, bên"),
        if cx.w_right { r.to_lowercase() } else { l.to_lowercase() },
        tr("the eye: show it in the Widget tab", "con mắt: hiện trong tab Widget")
    );
    let hint = c.fit(&hint, 11.0, w - 8.0);
    c.text(&hint, x + 4.0, ry + 4.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    ry += 18.0;
    let (cols, gap) = (4usize, 10.0);
    let cw = (w - gap * (cols - 1) as f32) / cols as f32;
    let (pv_h, ch) = (64.0, 106.0);
    let lefts = wd::left();
    let colors = (accent, on_acc);
    let s = c.scale;
    for id in 0..wd::CARDS {
        let (col, row) = (id % cols, id / cols);
        let (bx, by) = (x + col as f32 * (cw + gap), ry + row as f32 * (ch + gap));
        let mode = if wd::pinnable(id) { v.pins[id] } else { wd::OFF };
        let (pinned, in_tab, left) = (mode != wd::OFF, v.hidden & (1 << id) == 0, lefts & (1 << id) != 0);
        let (hit, eye, chip) = (Hit::Set(Setting::WGal(id)), Hit::Set(Setting::WShow(id)), Hit::Set(Setting::WPinMode(id)));
        // pinning lights the card up (and pops its side badge) rather than switching at once
        let look = CardLook {
            pg: glide(mkey("wgal", id), pinned as u8 as f32),
            tk: glide(mkey("wtab", id), in_tab as u8 as f32).clamp(0.0, 1.0),
            hov: cx.hv(hit),
            ek: cx.hv(eye),
            mk: cx.hv(chip),
            flash: flash(cx, hit),
            eye_s: bump(cx, eye),
            mode_s: bump(cx, chip),
        };
        // off the window: only its click areas matter (none can be clicked)
        if (by + ch + 8.0) * s < 0.0 || (by - 8.0) * s > c.pm.height() as f32 {
            continue;
        }
        let at_rest = look.hov == 0.0
            && look.ek == 0.0
            && look.mk == 0.0
            && look.pg == pinned as u8 as f32
            && look.tk == in_tab as u8 as f32
            && look.flash == (0.0, 0.0, 0.0)
            && look.eye_s == 1.0
            && look.mode_s == 1.0
            && c.record.is_none();
        if !at_rest {
            gallery_card(c, cx, v, id, (bx, by, cw, ch, pv_h), &look, colors, left, a, hits);
            continue;
        }
        // at rest: its still (drawn now if there is none for this look and size)
        let key = (pinned, in_tab, mode, left, cw.to_bits(), s.to_bits(), v.stats.is_some());
        const M: f32 = 6.0;
        STILLS.with(|p| {
            let mut p = p.borrow_mut();
            let every = if p.2.is_some_and(|t| t.elapsed().as_secs() < 5) { 1 } else { STILL_SECS };
            if p.1.get(&id).is_none_or(|st| st.key != key || st.made.elapsed().as_secs() >= every) {
                let Some(small) = tiny_skia::Pixmap::new(((cw + 2.0 * M) * s).ceil() as u32, ((ch + 2.0 * M) * s).ceil() as u32) else { return };
                let big = std::mem::replace(&mut c.pm, small);
                let mut own = Hits(Vec::new());
                gallery_card(c, cx, v, id, (M, M, cw, ch, pv_h), &look, colors, left, 1.0, &mut own);
                let pic = std::mem::replace(&mut c.pm, big);
                let hits = own.0.into_iter().map(|r| HitRect { x: r.x - M, y: r.y - M, ..r }).collect();
                p.1.insert(id, Still { key, pic, made: std::time::Instant::now(), hits });
            }
            let Some(st) = p.1.get(&id) else { return };
            let paint = tiny_skia::PixmapPaint { opacity: a.clamp(0.0, 1.0), ..Default::default() };
            let (ox, oy) = (((bx - M) * s).round(), ((by - M) * s).round());
            c.pm.draw_pixmap(ox as i32, oy as i32, st.pic.as_ref(), &paint, tiny_skia::Transform::identity(), None);
            // (snapped to the pixel the picture went to)
            let (fx, fy) = (ox / s + M, oy / s + M);
            for r in &st.hits {
                hits.add(fx + r.x, fy + r.y, r.w, r.h, r.hit);
            }
        });
    }
    ry += wd::CARDS.div_ceil(cols) as f32 * (ch + gap) + 12.0;

    // ---- the widgets' own choices
    caption(c, tr("Options", "Tuỳ chọn"), x, ry, a);
    ry += 16.0;
    let custom = v.ping.0 == 3;
    let rows = 6 + custom as usize;
    card(c, x, ry, w, &vec![ROW_H + 6.0; rows], a);
    let rh = ROW_H + 6.0;
    let names: Vec<&str> = (0..wd::CITIES.len()).map(wd::city_name).collect();
    for (i, (city, _)) in v.cities.iter().enumerate() {
        let items: Vec<(&str, Setting)> = names.iter().enumerate().map(|(k, n)| (*n, Setting::WCity(i, k))).collect();
        let label = format!("{} {}", tr("World clock, city", "Giờ thế giới, thành phố"), i + 1);
        menu = menu.or(pick_row(c, cx, 53 + i as u8, &label, (x, ry + 3.0, w), &items, Setting::WCity(i, *city), "", a, hits));
        ry += rh;
    }
    // − / + through the usual goals, or a click on the number to type any
    let goals: Vec<u32> = wd::WATER_GOALS.iter().map(|&n| n as u32).collect();
    let (dec, inc) = super::steps(v.water_goal as u32, &goals);
    let text = format!("{} {}", v.water_goal, tr("glasses", "cốc"));
    super::num_row(c, cx, tr("Water a day", "Uống nước mỗi ngày"), (x, ry + 3.0, w), super::N_WATER, &text, dec.map(|n| Setting::WaterGoal(n as u8)), inc.map(|n| Setting::WaterGoal(n as u8)), a, hits);
    ry += rh;
    let targets = [tr("Modem / router", "Modem / router"), "1.1.1.1 (Cloudflare)", "8.8.8.8 (Google)", tr("Type an address…", "Tự nhập địa chỉ…")];
    let items: Vec<(&str, Setting)> = targets.iter().enumerate().take(crate::ai::PING_TARGETS.len()).map(|(i, s)| (*s, Setting::PingTarget(i))).collect();
    menu = menu.or(pick_row(c, cx, 51, tr("Ping to", "Ping tới"), (x, ry + 3.0, w), &items, Setting::PingTarget(v.ping.0), "", a, hits));
    ry += rh;
    if custom {
        // the address: a game server's IP or a name
        row_label(c, tr("Address", "Địa chỉ"), x, ry + 3.0, a);
        let fx = x + w * 0.42;
        edit_text(c, cx, 3, &v.ping.1, tr("e.g. 103.10.4.1 or a name", "vd. 103.10.4.1 hoặc tên miền"), (fx, ry + 3.0 + ROW_H / 2.0, x + w - IN - fx), 12.0, 0.9, a, hits);
        ry += rh;
    }
    let alerts: Vec<String> = crate::ai::PING_ALERTS.iter().map(|ms| if *ms == 0 { tr("Never", "Không báo").to_string() } else { format!("≥ {ms} ms") }).collect();
    let items: Vec<(&str, Setting)> = alerts.iter().enumerate().map(|(i, s)| (s.as_str(), Setting::PingAlert(i))).collect();
    let chosen = crate::ai::PING_ALERTS.iter().position(|ms| *ms == v.ping.2).unwrap_or(0);
    menu = menu.or(pick_row(c, cx, 52, tr("Warn on high ping", "Báo khi ping cao"), (x, ry + 3.0, w), &items, Setting::PingAlert(chosen), "", a, hits));
    menu
}

// ---------------------------------------------------------------- phone

/// The phone remote: on or off, over the internet, files from the phone.
fn phone_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    // the switches on the left, a short how-to beside them
    let full=w;
    let gw = (w * 0.38).clamp(170.0, 260.0);
    phone_guide(c, (x + w - gw, ry + 16.0, gw), a);
    let w = w - gw - 14.0;
    caption(c, tr("Remote", "Điều khiển"), x, ry, a);
    ry += 16.0;
    let rh = 48.0;
    card(c, x, ry, w, &[rh], a);
    let mid = ry + rh / 2.0;
    let on = cx.phone.is_some();
    row_hover(c, x, ry, w, rh, cx.hv(Hit::Phone), a);
    c.text(tr("Phone remote", "Điều khiển bằng điện thoại"), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let sub = match &cx.phone {
        Some(info) if info.lan.starts_with("127.") => tr("On · no Wi-Fi address, use Over the internet", "Đang bật · không thấy Wi-Fi, dùng Qua internet").to_string(),
        Some(info) => format!("{} · {}", tr("On", "Đang bật"), info.lan),
        None => tr("Music, volume, files and the clipboard from your phone", "Nhạc, âm lượng, file và clipboard từ điện thoại").to_string(),
    };
    let sub = c.fit(&sub, 11.0, w - 90.0);
    c.text(&sub, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    toggle(c, cx, x + w - IN, mid, on, Hit::Phone, a, hits);
    hits.add(x, ry, w - 60.0, rh, Hit::Phone);
    ry += rh + 22.0;
    caption(c, tr("Connection", "Kết nối"), x, ry, a);
    ry += 16.0;
    phone_prefs(c, cx, (x, ry, w), a, hits);
    ry += 2.0 * 44.0 + 16.0;
    ry+=48.0;
    let guide = tr("Allow ringing on the phone and keep the remote open. Tap Stop to silence it.",
                   "Chọn “Cho phép đổ chuông” trên điện thoại và giữ trang điều khiển mở.");
    c.text(guide,x,ry,11.5,0.0,0.5,WHITE,a*0.7);
    ry+=22.0;
    let devices = crate::remote::devices();
    caption(c,tr("Connected sessions","Phiên kết nối"),x,ry,a);
    ry+=18.0;
    for (i,label) in [tr("Ring phone","Tìm điện thoại"),tr("Disconnect all","Ngắt tất cả"),tr("Reset pairing key","Đổi mã ghép đôi")].iter().enumerate(){
        button(c,cx,label,x+i as f32*full/3.0,ry,full/3.0-6.0,30.0,Hit::Extra(6+i as u8),false,a,hits);
    }
    for (i,hint) in [
        tr("Ring for 8 seconds", "Đổ chuông trong 8 giây"),
        tr("Turn off phone control", "Tắt điều khiển từ điện thoại"),
        tr("All phones must rescan", "Mọi máy phải quét lại mã QR"),
    ].iter().enumerate() {
        c.text(hint,x+(i as f32+0.5)*full/3.0-3.0,ry+42.0,11.0,0.5,0.5,WHITE,a*0.65);
    }
    ry+=56.0;
    if devices.is_empty(){ c.text(tr("No connected phones","Chưa có điện thoại kết nối"),x,ry+12.0,12.0,0.0,0.5,WHITE,a*0.65); ry+=30.0; }
    for (id,name,armed) in devices {
        let ring=if armed{tr("Ring enabled","Đã cho phép chuông")}else{tr("Ring off","Chuông tắt")};
        c.text(&format!("{} #{} · {}",name,id+1,ring),x,ry+14.0,13.0,0.0,0.5,WHITE,a);
        button(c,cx,tr("Disconnect","Ngắt"),x+full-110.0,ry,104.0,28.0,Hit::Disconnect(id),false,a,hits);
        ry+=34.0;
    }
    ry+=14.0;
    caption(c,tr("Recent transfers","Tệp gửi và nhận gần đây"),x,ry,a);
    ry+=21.0;
    let hint=tr("↑ Sent   ↓ Received   ·   Last 10 file names until mig closes", "↑ Đã gửi   ↓ Đã nhận   ·   Giữ 10 tên tệp gần nhất đến khi thoát mig");
    c.text(hint,x,ry+4.0,11.5,0.0,0.5,WHITE,a*0.65);
    ry+=17.0;
    let history=crate::remote::history();
    if history.is_empty(){
        let empty=if crate::extras::private(){tr("Hidden in privacy mode","Đang ẩn trong chế độ riêng tư")}else{tr("No files this session","Chưa có tệp trong phiên này")};
        c.text(empty,x,ry+10.0,12.0,0.0,0.5,WHITE,a*0.65);
        ry+=26.0;
    }
    let collapsed=crate::reg::get_bool("HideTransfers",false);
    for name in history.into_iter().filter(|_|!collapsed) {
        let text=c.fit(&name,12.0,full-12.0);
        c.text(&text,x,ry+10.0,12.0,0.0,0.5,WHITE,a*0.85);
        ry+=24.0;
    }
    button(c,cx,if collapsed {tr("Show history","Hiện lịch sử")}else{tr("Hide history","Ẩn lịch sử")},x,ry,120.0,28.0,Hit::Extra(9),false,a,hits);
    None
}

/// The Phone page's how-to: numbered steps, each a line or two.
fn phone_guide(c: &mut Canvas, (x, y, w): (f32, f32, f32), a: f32) {
    let steps: [(&str, &str); 5] = [
        (tr("Switch on Phone remote here.", "Bật Điều khiển bằng điện thoại ở bên trái."), ""),
        (tr("For 4G, turn on Over the internet and wait for the green dot.", "Nếu dùng 4G, bật Qua internet và chờ chấm xanh."), ""),
        (tr("Open Phone on the island. Scan the QR code in the mig app.", "Mở tab Điện thoại trên island. Dùng app mig quét mã QR."), ""),
        (tr("On a weak network, keep the app open while it retries.", "Nếu mạng yếu, giữ app mở để tự kết nối lại."), ""),
        (tr("On the phone: Mouse, Music and Files tabs.", "Trên điện thoại có 3 tab: Chuột, Nhạc, File."), ""),
    ];
    let (pad, px, lh) = (14.0, 11.0, 15.0);
    let tw = w - pad * 2.0 - 24.0;
    let lines: Vec<Vec<String>> = steps.iter().map(|(s, _)| super::wrap(c, s, px, tw, 4)).collect();
    let body: f32 = lines.iter().map(|l| l.len() as f32 * lh + 10.0).sum();
    let h = pad + 22.0 + body + pad - 10.0;
    c.rrect(x, y, w, h, 14.0, WHITE, a * 0.06);
    let accent = crate::theme::BASE_ACCENT;
    ic(c, '\u{E897}', "?", x + pad + 7.0, y + pad + 7.0, 13.0, accent, a);
    home::bold(c, tr("How to use", "Cách dùng"), x + pad + 22.0, y + pad + 7.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let mut ty = y + pad + 22.0 + 4.0;
    for (i, l) in lines.iter().enumerate() {
        let cy = ty + lh / 2.0;
        c.circle(x + pad + 8.0, cy, 8.0, accent, a * 0.22);
        c.text(&(i + 1).to_string(), x + pad + 8.0, cy, 10.0, 0.5, 0.5, accent, a);
        for (k, line) in l.iter().enumerate() {
            c.text(line, x + pad + 24.0, cy + k as f32 * lh, px, 0.0, 0.5, WHITE, a * 0.7);
        }
        ty += l.len() as f32 * lh + 10.0;
    }
}
