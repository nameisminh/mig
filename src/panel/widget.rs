//! The Widget tab's pages: the computer and time, the small tools, AI use and the network.

use super::tiles::{dial, gauge, glass, sweep, tile};
use super::*;

/// What the Widget tab shows.
pub struct WidgetView {
    pub stats: Option<crate::widgets::Stats>,
    /// the Screen time page: the days it adds up (1, 7, 30) and what it found (only on that page)
    pub usage_days: u32,
    pub usage: Option<crate::usage::Summary>,
    /// the countdown: name, date, days left
    pub count: (String, String, i64),
    /// the world clock: city, and its time (hour, minute, days ahead)
    pub cities: [(usize, Option<(u16, u16, i32)>); crate::widgets::CLOCKS],
    pub note: String,
    /// connected Bluetooth devices with a battery: (name, percent)
    pub devices: Vec<(String, u8)>,
    pub pins: [u8; crate::widgets::CARDS],
    /// being typed: the note (0), the countdown's name (1) or date (2), and the text so far
    /// which page: 0 the computer and time, 1 the small tools
    pub page: u8,
    /// page 2: glasses of water today, the stopwatch (time, running), the fixed drives (letter,
    /// free, total), Windows' uptime, the day's and the year's progress, the local address
    pub water: u8,
    pub watch: (std::time::Duration, bool),
    pub drives: Vec<(char, u64, u64)>,
    pub uptime: std::time::Duration,
    pub progress: (f32, f32),
    pub ip: Option<String>,
    /// page 3: Claude Code and Codex use, the ping (ai.rs); the lunar date, and days to the next
    /// full moon and new month (lunar.rs)
    pub ai: Option<crate::ai::Usage>,
    pub lunar: Option<((i64, i64, i64, bool), i64, i64)>,
    /// the cards hidden from the tab (bit per card, widgets::CARDS), the water goal, the ping's
    /// target (index, typed address) and warning level (ms)
    pub hidden: u32,
    pub water_goal: u8,
    pub ping: (usize, String, u32),
    /// page 4: the week's number, the moon (phase, lit part), the battery (percent, charging)
    pub week: u32,
    pub moon: (f32, f32),
    pub battery: Option<(u8, bool)>,
}

impl WidgetView {
    fn shows(&self, card: usize) -> bool {
        self.hidden & (1 << card) == 0
    }
}

// ---------------------------------------------------------------- widgets

/// The small chip in a widget's corner: how it shows on the closed island. A click moves it on
/// (off → icon → number).
pub(super) fn pin_chip(c: &mut Canvas, cx: &Ctx, item: usize, mode: u8, right: f32, mid: f32, a: f32, hits: &mut Hits) {
    use crate::widgets::{ICON, NUMBER};
    let hit = Hit::WPin(item);
    let hov = cx.hv(hit);
    let col = crate::widgets::card_color(item);
    let (w, h) = (if mode == NUMBER { 30.0 } else { 20.0 }, 18.0);
    let x0 = right - w;
    let on = mode != crate::widgets::OFF;
    c.rrect(x0, mid - h / 2.0, w, h, h / 2.0, if on { col } else { WHITE }, a * if on { 0.22 + 0.1 * hov } else { 0.06 + 0.1 * hov });
    match mode {
        ICON => {
            c.circle(x0 + w / 2.0, mid, 3.5, col, a);
        }
        NUMBER => c.text("123", x0 + w / 2.0, mid, 9.5, 0.5, 0.5, col, a),
        _ => {
            if !c.icon('\u{E718}', x0 + w / 2.0, mid, 10.0, WHITE, a * (0.4 + 0.4 * hov)) {
                c.circle(x0 + w / 2.0, mid, 2.5, WHITE, a * 0.4);
            }
        }
    }
    hits.add(x0 - 4.0, mid - h / 2.0 - 4.0, w + 8.0, h + 8.0, hit);
}

/// A field that can be typed into: the text (with a caret while typing), lit under the cursor.
pub(super) fn edit_text(c: &mut Canvas, cx: &Ctx, which: u8, text: &str, placeholder: &str, (x, mid, w): (f32, f32, f32), px: f32, a_text: f32, a: f32, hits: &mut Hits) {
    let typing = cx.typing.as_ref().filter(|e| e.0 == which).map(|e| e.1.as_str());
    let hit = Hit::WEdit(which);
    let hov = cx.hv(hit);
    let shown = typing.unwrap_or(text);
    let empty = shown.is_empty();
    let dots = (which == crate::together::PASS && !crate::together::password_shown()).then(|| "•".repeat(shown.chars().count()));
    let shown = dots.as_deref().unwrap_or(shown);
    // nothing typed yet: the placeholder, dim (a number field shows its value there)
    let s = if empty { c.fit(placeholder, px, w) } else { c.fit(shown, px, w - 4.0) };
    if typing.is_some() || hov > 0.0 {
        c.rrect(x - 5.0, mid - px * 0.8, w + 8.0, px * 1.6, 6.0, WHITE, a * if typing.is_some() { 0.12 } else { 0.06 * hov });
    }
    c.text(&s, x, mid, px, 0.0, 0.5, WHITE, a * if empty { 0.4 } else { a_text });
    if typing.is_some() {
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if blink {
            let tw = if empty { 0.0 } else { c.text_width(&s, px) };
            c.rrect(x + tw + 1.5, mid - px * 0.55, 1.4, px * 1.1, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(x - 5.0, mid - px, w + 8.0, px * 2.0, hit);
}

pub(super) fn widget_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let Some(v) = cx.widgets.as_ref() else { return };
    let gap = 8.0;

    // ---- the header: the page's name (or what a pin chip does), the gear, < • • > to turn pages
    let mid = y + 9.0;
    let right = x + w;
    let title = if matches!(cx.hover, Some(Hit::WPin(_))) {
        tr("Pin: off → icon → number on the closed island", "Ghim: tắt → biểu tượng → số trên island thu gọn")
    } else {
        let (en, vi) = wd::PAGE_NAMES[(v.page as usize).min(wd::PAGE_NAMES.len() - 1)];
        tr(en, vi)
    };
    c.text(title, x + 2.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.55);
    let y = y + 26.0;
    // the page switcher: one pill, < on its left end, > on its right, a dot per page between
    // (the page shown is a longer bar); as wide as the pages need, so nothing overlaps
    let shown = wd::pages_on();
    let (dot, bar, gap_d, end) = (5.0, 14.0, 4.0, 24.0);
    let dots_w = shown.len().saturating_sub(1) as f32 * (dot + gap_d) + bar;
    let pill_w = end + dots_w + end;
    let px0 = right - pill_w;
    c.rrect(px0, mid - 11.0, pill_w, 22.0, 11.0, WHITE, a * 0.07);
    for (next, bx) in [(false, px0 + 12.0), (true, right - 12.0)] {
        let hit = Hit::WPage(next);
        let can = wd::next_page(v.page, next) != v.page;
        let hv = if can { cx.hv(hit) } else { 0.0 };
        if hv > 0.0 {
            c.circle(bx, mid, 9.0, WHITE, a * 0.14 * hv);
        }
        ic(c, if next { '\u{E76C}' } else { '\u{E76B}' }, if next { ">" } else { "<" }, bx, mid, 8.5, WHITE, a * if can { 0.85 } else { 0.22 });
        if can {
            hits.add(bx - 13.0, mid - 13.0, 26.0, 26.0, hit);
        }
    }
    let mut dx = px0 + end;
    let (pos, lit) = pill(mkey("wpages", 0), shown.iter().position(|p| *p == v.page));
    for i in 0..shown.len() {
        // the bar flows from one dot into the next
        let k = chosen_k(pos, i, lit);
        let dw = mix(dot, bar, k);
        c.rrect(dx, mid - dot / 2.0, dw, dot, dot / 2.0, mix_rgb(WHITE, GREEN, k), a * mix(0.3, 1.0, k));
        dx += dw + gap_d;
    }
    // the gear: the widget settings, in the settings window, left of the switcher
    let gx = px0 - 8.0 - 11.0;
    let hit = Hit::WSettings;
    c.circle(gx, mid, 11.0, WHITE, a * (0.07 + 0.12 * cx.hv(hit)));
    ic(c, '\u{E713}', "*", gx, mid, 9.5, WHITE, a * 0.85);
    hits.add(gx - 13.0, mid - 13.0, 26.0, 26.0, hit);
    if v.page == wd::SUN_PAGE {
        super::sun::sun_tab(c, cx, (x, y, w, h - 26.0), a);
        return;
    }
    if v.page == wd::LOVE_PAGE {
        super::love_ui::love_card(c, cx, v.pins[wd::LOVE], (x, y, w, h - 26.0), a, hits);
        return;
    }
    if v.page == wd::USAGE_PAGE {
        widget_usage(c, cx, v, (x, y, w, h - 26.0), a, hits);
        return;
    }
    if v.page == wd::PERF_PAGE {
        widget_perf(c, cx, v, (x, y, w), a, hits);
        return;
    }
    if v.page == wd::TOOLS_PAGE {
        widget_tools(c, cx, v, (x, y, w, h - 26.0), a, hits);
        return;
    }
    if v.page == wd::AI_PAGE {
        widget_ai(c, cx, v, (x, y, w), a, hits);
        return;
    }
    if v.page == wd::TODAY_PAGE {
        widget_today(c, cx, v, (x, y, w, h - 26.0), a, hits);
        return;
    }
    if !page_shows(v, wd::TIME_PAGE as usize) {
        empty_state(c, '\u{ECA5}', tr("No widgets here", "Chưa có widget nào"), tr("Pick them in Settings → Widgets", "Chọn trong Cài đặt → Widget"), (x + w / 2.0, y + 120.0, w), a);
        return;
    }
    // the cards fill the page: the upper row a little taller when there are two
    let (sc, sk, sn, sb) = (v.shows(wd::COUNT), v.shows(wd::CLOCK), v.shows(wd::NOTE), v.shows(wd::BT));
    let room = h - 26.0;
    let two = (sc || sk) && (sn || sb);
    let rh = if two { ((room - gap) * 0.55).round() } else { (room * 0.6).round() };
    let nh = if two { room - gap - rh } else { rh };
    let hw = if sc && sk { (w - gap) / 2.0 } else { w };
    let mut menu = None;

    // ---- the countdown: the days left, large
    if sc {
        let (k, dy) = pop(cx, 0);
        let (a, ry) = (a * k, y + dy);
        let col = COLORS[wd::COUNT];
        tile(c, (x, ry, hw, rh), col, a);
        widget_head(c, wd::IC_CAL, tr("Countdown", "Đếm ngược"), col, (x, ry), a);
        pin_chip(c, cx, wd::COUNT, v.pins[wd::COUNT], x + hw - 9.0, ry + 17.0, a, hits);
        let (name, date, left) = &v.count;
        edit_text(c, cx, 1, name, tr("Name it", "Đặt tên"), (x + 16.0, ry + 44.0, hw - 32.0), 14.0, 0.95, a, hits);
        let words = wd::days_text(*left, false);
        let mid = ry + 44.0 + (rh - 66.0) / 2.0;
        let fg = if *left >= 0 { WHITE } else { [170, 170, 170] };
        match words.split_once(' ').filter(|p| p.0.parse::<i64>().is_ok()) {
            Some((n, unit)) => {
                super::home::bold(c, n, x + 15.0, mid, 44.0, 0.0, 0.5, fg, a);
                let ux = x + 24.0 + c.text_width(n, 44.0);
                c.text(&c.fit(unit, 14.0, x + hw - 12.0 - ux), ux, mid + 10.0, 14.0, 0.0, 0.5, fg, a * 0.7);
            }
            None => super::home::bold(c, &c.fit(&words, 28.0, hw - 32.0), x + 16.0, mid, 28.0, 0.0, 0.5, fg, a),
        }
        edit_text(c, cx, 2, date, "dd/mm/yyyy", (x + 16.0, ry + rh - 18.0, hw - 32.0), 11.5, 0.6, a, hits);
    }

    // ---- the world clock: the first city on a face (where there is room), all three in a list
    if sk {
        let (k, dy) = pop(cx, 1);
        let (a, ry) = (a * k, y + dy);
        let cx0 = if sc { x + hw + gap } else { x };
        let col = COLORS[wd::CLOCK];
        tile(c, (cx0, ry, hw, rh), col, a);
        widget_head(c, wd::IC_GLOBE, tr("World clock", "Giờ thế giới"), col, (cx0, ry), a);
        pin_chip(c, cx, wd::CLOCK, v.pins[wd::CLOCK], cx0 + hw - 9.0, ry + 17.0, a, hits);
        let face = v.cities[0].1.filter(|_| hw > 200.0);
        let lx = if let Some((hh, mm, _)) = face {
            let r = ((rh - 48.0) / 2.0).min(42.0);
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() % 60_000);
            // (at rest the hand steps once a second; the hands swing in as the page opens)
            let s = if second_glides() { ms as f32 / 1000.0 } else { (ms / 1000) as f32 };
            let g = sweep(cx, 1);
            dial(c, (cx0 + 16.0 + r, ry + 32.0 + (rh - 32.0 - 10.0) / 2.0, r), (hh as f32 * g, mm as f32 * g, s * g), a);
            cx0 + 2.0 * r + 24.0
        } else {
            cx0 + 6.0
        };
        let lw = cx0 + hw - 6.0 - lx;
        let step = (rh - 42.0) / 3.0;
        let names: Vec<&str> = (0..wd::CITIES.len()).map(wd::city_name).collect();
        for (i, (city, t)) in v.cities.iter().enumerate() {
            let my = ry + 34.0 + (i as f32 + 0.5) * step;
            let id = 40 + i as u8;
            let hit = Hit::Set(Setting::Menu(id));
            let open = cx.menu == Some(id);
            let hov = if open { 1.0 } else { cx.hv(hit) };
            if hov > 0.0 {
                c.rrect(lx, my - 12.0, lw, 24.0, 8.0, WHITE, a * 0.08 * hov);
            }
            let right = lx + lw - 8.0;
            let mut used = 0.0;
            if let Some((h, m, d)) = t {
                let time = format!("{h:02}:{m:02}");
                used = c.text_width(&time, 14.0);
                c.text(&time, right, my, 14.0, 1.0, 0.5, WHITE, a);
                if *d != 0 {
                    c.text(if *d > 0 { "+1" } else { "-1" }, right - used - 3.0, my - 5.0, 8.5, 1.0, 0.5, col, a * 0.9);
                    used += 14.0;
                }
            }
            let label = c.fit(wd::city_name(*city), 12.0, lw - used - 22.0);
            c.text(&label, lx + 8.0, my, 12.0, 0.0, 0.5, WHITE, a * 0.75);
            hits.add(lx, my - 12.0, lw, 24.0, hit);
            if open {
                let items: Vec<(String, Setting, bool)> = names.iter().enumerate().map(|(k, n)| (n.to_string(), Setting::WCity(i, k), true)).collect();
                menu = Some(Menu { right: cx0 + hw - 6.0, top: my + 13.0, row_top: my - 13.0, items, chosen: Setting::WCity(i, *city) });
            }
        }
    }

    // ---- the note, over as many lines as fit
    let ny = if sc || sk { y + rh + gap } else { y };
    let nw = if sn && sb { ((w - gap) * 0.56).round() } else { w };
    if sn {
        let (k, dy) = pop(cx, 2);
        let (a, ny) = (a * k, ny + dy);
        let col = COLORS[wd::NOTE];
        tile(c, (x, ny, nw, nh), col, a);
        widget_head(c, wd::IC_NOTE, tr("Note", "Ghi chú"), col, (x, ny), a);
        pin_chip(c, cx, wd::NOTE, v.pins[wd::NOTE], x + nw - 9.0, ny + 17.0, a, hits);
        if v.note.is_empty() || cx.typing.as_ref().is_some_and(|t| t.0 == 0) {
            edit_text(c, cx, 0, &v.note, tr("Click to write a note", "Bấm để ghi điều cần nhớ"), (x + 16.0, ny + 48.0, nw - 32.0), 14.0, 0.9, a, hits);
        } else {
            let hit = Hit::WEdit(0);
            c.rrect(x + 8.0, ny + 32.0, nw - 16.0, nh - 40.0, 10.0, WHITE, a * 0.06 * cx.hv(hit));
            let lines = ((nh - 46.0) / 20.0).floor().max(1.0) as usize;
            for (i, l) in super::ask_ui::wrap(c, &v.note, 14.0, nw - 32.0, lines).iter().enumerate() {
                c.text(l, x + 16.0, ny + 48.0 + i as f32 * 20.0, 14.0, 0.0, 0.5, WHITE, a * 0.92);
            }
            hits.add(x + 8.0, ny + 32.0, nw - 16.0, nh - 40.0, hit);
        }
    }

    // ---- the Bluetooth devices' batteries, a ring each
    if sb {
        let (k, dy) = pop(cx, 3);
        let (a, ny) = (a * k, ny + dy);
        let (dx, dw) = if sn { (x + nw + gap, w - nw - gap) } else { (x, w) };
        let col = COLORS[wd::BT];
        tile(c, (dx, ny, dw, nh), col, a);
        widget_head(c, wd::IC_BT, tr("Devices", "Thiết bị"), col, (dx, ny), a);
        pin_chip(c, cx, wd::BT, v.pins[wd::BT], dx + dw - 9.0, ny + 17.0, a, hits);
        if v.devices.is_empty() {
            let t = c.fit(tr("No Bluetooth battery", "Chưa có pin Bluetooth"), 12.0, dw - 32.0);
            c.text(&t, dx + 16.0, ny + 48.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
        }
        let n = v.devices.len().min((dw / 62.0) as usize).max(1);
        let cell = dw / n as f32;
        let r = ((nh - 66.0) / 2.0).clamp(12.0, 20.0);
        for (i, (name, level)) in v.devices.iter().take(n).enumerate() {
            let (mx, my) = (dx + cell * (i as f32 + 0.5), ny + 32.0 + r);
            let lit = if *level <= 20 { RED } else { crate::GREEN };
            gauge(c, mkey("bt ring", name), (mx, my, r, 3.5), *level as f32 / 100.0, sweep(cx, 3 + i), lit, a);
            ic(c, wd::device_icon(name), "B", mx, my, r * 0.8, WHITE, a * 0.95);
            let t = c.fit(&format!("{level}% {name}"), 10.5, cell - 8.0);
            c.text(&t, mx, ny + nh - 15.0, 10.5, 0.5, 0.5, if *level <= 20 { RED } else { WHITE }, a * 0.8);
        }
    }

    if let Some(m) = menu {
        draw_menu(c, cx, &m, (y - 40.0, y + 340.0), a, hits);
    }
}

/// The second hand glides (the page is drawn ~30 times a second); saving power, it steps.
fn second_glides() -> bool {
    !(crate::sys::reduce_motion() || crate::extras::eco() || crate::sys::power_saving())
}

/// Some card of page `p` shows.
fn page_shows(v: &WidgetView, p: usize) -> bool {
    crate::widgets::PAGES[p].iter().any(|c| v.shows(*c))
}

/// A widget card's head: icon and name in its color (pin chip drawn by the caller).
pub(super) fn widget_head(c: &mut Canvas, icon: char, name: &str, col: Rgb, (x, y): (f32, f32), a: f32) {
    let col = super::tiles::ink(col);
    ic(c, icon, "*", x + 20.0, y + 17.0, 12.5, col, a);
    c.text(name, x + 33.0, y + 17.0, 11.5, 0.0, 0.5, col, a);
}

/// A thin bar of `n` segments, lit up to `k` (0..1).
fn seg_bar(c: &mut Canvas, (x, y, w): (f32, f32, f32), k: f32, n: usize, col: Rgb, a: f32) {
    let sw = w / n as f32;
    let lit = (k.clamp(0.0, 1.0) * n as f32).round() as usize;
    for i in 0..n {
        let on = i < lit;
        let al = if on { 0.45 + 0.55 * (i + 1) as f32 / lit.max(1) as f32 } else { 0.12 };
        c.rrect(x + i as f32 * sw + 0.8, y, sw - 1.6, 5.0, 2.5, if on { col } else { WHITE }, a * al);
    }
}

/// A round button with an icon.
fn round_btn(c: &mut Canvas, cx: &Ctx, (bx, by, r): (f32, f32, f32), icon: char, fb: &str, fill: Rgb, fill_a: f32, hit: Hit, a: f32, hits: &mut Hits) {
    c.circle(bx, by, r, fill, a * (fill_a + 0.1 * cx.hv(hit)));
    ic(c, icon, fb, bx, by, r * 0.85, WHITE, a);
    hits.add(bx - r - 3.0, by - r - 3.0, 2.0 * r + 6.0, 2.0 * r + 6.0, hit);
}

/// A card that can be dragged to another's place: it lights up under the cursor.
fn held_card(c: &mut Canvas, cx: &Ctx, hit: Hit, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let hv = cx.hv(hit);
    if hv > 0.0 {
        c.rrect(x, y, w, h, 13.0, WHITE, a * 0.045 * hv);
    }
    hits.add(x, y, w, h, hit);
}

/// Page 2: stopwatch, water, drives, battery and uptime, day / year progress, local address.
fn widget_tools(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    if w > 400.0 {
        return tools_tall(c, cx, v, (x, y, w, h), a, hits);
    }
    let (cw, ch) = ((w - gap) / 2.0, ((h - 2.0 * gap) / 3.0).min(88.0));
    let cell = |col: usize, row: usize| (x + col as f32 * (cw + gap), y + row as f32 * (ch + gap));
    let plate = |c: &mut Canvas, (px, py): (f32, f32), col: Rgb| tile(c, (px, py, cw, ch), col, a);

    // the tools that are on fill the grid in order
    let mut k = 0;
    for tool in wd::card_order(1) {
        if !v.shows(wd::TOOL_CARDS[tool]) {
            continue;
        }
        let p = cell(k % 2, k / 2);
        k += 1;
        held_card(c, cx, Hit::WCard(1, tool as u8), (p.0, p.1, cw, ch), a, hits);
        match tool {
            0 => {
                // the stopwatch: the time, start / pause and reset
                let col = COLORS[wd::WATCH];
                plate(c, p, col);
                widget_head(c, wd::IC_WATCH, tr("Stopwatch", "Bấm giờ"), col, p, a);
                pin_chip(c, cx, wd::WATCH, v.pins[wd::WATCH], p.0 + cw - 9.0, p.1 + 17.0, a, hits);
                let (d, running) = v.watch;
                c.text(&wd::watch_text(d), p.0 + 12.0, p.1 + 52.0, 22.0, 0.0, 0.5, if running || d.is_zero() { WHITE } else { [190, 190, 190] }, a);
                let by = p.1 + ch - 20.0;
                round_btn(c, cx, (p.0 + cw - 22.0, by, 12.0), if running { '\u{E769}' } else { '\u{E768}' }, if running { "||" } else { ">" }, col, 0.35, Hit::WWatch(false), a, hits);
                if !d.is_zero() {
                    round_btn(c, cx, (p.0 + cw - 52.0, by, 12.0), '\u{E72C}', "0", WHITE, 0.10, Hit::WWatch(true), a, hits);
                }
            }
            1 => {
                // water: glasses today, a drop per glass, - and +
                let col = COLORS[wd::WATER];
                plate(c, p, col);
                widget_head(c, wd::IC_WATER, tr("Water", "Uống nước"), col, p, a);
                pin_chip(c, cx, wd::WATER, v.pins[wd::WATER], p.0 + cw - 9.0, p.1 + 17.0, a, hits);
                let goal = wd::water_goal();
                c.text(&format!("{}/{goal}", v.water), p.0 + 12.0, p.1 + 44.0, 20.0, 0.0, 0.5, if v.water >= goal { GREEN } else { WHITE }, a);
                c.text(tr("glasses", "cốc"), p.0 + 14.0 + c.text_width(&format!("{}/{goal}", v.water), 20.0), p.1 + 47.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
                for i in 0..goal {
                    let on = i < v.water;
                    c.circle(p.0 + 16.0 + i as f32 * 10.0, p.1 + ch - 16.0, 3.4, if on { col } else { WHITE }, a * if on { 1.0 } else { 0.14 });
                }
                round_btn(c, cx, (p.0 + cw - 20.0, p.1 + 46.0, 11.0), '\u{E710}', "+", col, 0.35, Hit::WWater(true), a, hits);
                if v.water > 0 {
                    round_btn(c, cx, (p.0 + cw - 48.0, p.1 + 46.0, 11.0), '\u{E738}', "-", WHITE, 0.10, Hit::WWater(false), a, hits);
                }
            }
            2 => {
                // the drives: free space on each fixed disk
                let col = [150, 160, 255];
                plate(c, p, col);
                widget_head(c, wd::IC_DISK, tr("Drives", "Ổ đĩa"), col, p, a);
                for (i, (letter, free, total)) in v.drives.iter().take(2).enumerate() {
                    let ry = p.1 + 38.0 + i as f32 * 25.0;
                    c.text(&format!("{letter}:"), p.0 + 12.0, ry, 11.5, 0.0, 0.5, WHITE, a * 0.85);
                    let t = format!("{} {}", size_text(*free), tr("free", "trống"));
                    c.text(&t, p.0 + cw - 12.0, ry, 10.5, 1.0, 0.5, WHITE, a * 0.55);
                    let used = 1.0 - *free as f32 / *total as f32;
                    seg_bar(c, (p.0 + 12.0, ry + 8.0, cw - 24.0), used, 10, if used > 0.9 { RED } else { col }, a);
                }
            }
            3 => {
                // the battery (laptops) and how long Windows has been on
                let col = GREEN;
                plate(c, p, col);
                widget_head(c, wd::IC_POWER, tr("Power", "Nguồn"), col, p, a);
                let bat = match &cx.info.battery {
                    Some(b) => format!("{}% · {}", b.percent, if b.charging { tr("charging", "đang sạc") } else { tr("on battery", "dùng pin") }),
                    None => tr("Plugged in", "Cắm điện").to_string(),
                };
                c.text(&c.fit(&bat, 14.0, cw - 24.0), p.0 + 12.0, p.1 + 42.0, 14.0, 0.0, 0.5, WHITE, a);
                c.text(tr("On for", "Đã bật"), p.0 + 12.0, p.1 + 62.0, 10.5, 0.0, 0.5, WHITE, a * 0.5);
                c.text(&wd::span_text(v.uptime), p.0 + 12.0, p.1 + 75.0, 11.5, 0.0, 0.5, WHITE, a * 0.85);
            }
            4 => {
                // how far through the day and the year
                let col = [255, 150, 90];
                plate(c, p, col);
                widget_head(c, wd::IC_PROGRESS, tr("Progress", "Tiến độ"), col, p, a);
                let year = cx.info.ymd.0;
                for (i, (name, k)) in [(tr("Today", "Hôm nay").to_string(), v.progress.0), (format!("{} {year}", tr("Year", "Năm")), v.progress.1)].iter().enumerate() {
                    let ry = p.1 + 38.0 + i as f32 * 25.0;
                    c.text(name, p.0 + 12.0, ry, 11.0, 0.0, 0.5, WHITE, a * 0.75);
                    c.text(&format!("{:.0}%", k * 100.0), p.0 + cw - 12.0, ry, 11.0, 1.0, 0.5, WHITE, a * 0.9);
                    seg_bar(c, (p.0 + 12.0, ry + 8.0, cw - 24.0), *k, 12, col, a);
                }
            }
            _ => {
                // this computer's address on the local network: a click copies it
                let col = [120, 200, 255];
                plate(c, p, col);
                widget_head(c, wd::IC_IP, tr("Local address", "Địa chỉ IP"), col, p, a);
                let hov = cx.hv(Hit::WCopyIp);
                if hov > 0.0 {
                    c.rrect(p.0, p.1, cw, ch, 14.0, WHITE, a * 0.05 * hov);
                }
                let ip = v.ip.clone().unwrap_or_else(|| tr("Offline", "Không có mạng").to_string());
                let px = if c.text_width(&ip, 17.0) > cw - 24.0 { 13.0 } else { 17.0 };
                c.text(&ip, p.0 + 12.0, p.1 + 47.0, px, 0.0, 0.5, WHITE, a);
                if v.ip.is_some() {
                    c.text(tr("Click to copy", "Bấm để copy"), p.0 + 12.0, p.1 + 70.0, 10.5, 0.0, 0.5, WHITE, a * 0.45);
                    // (its head moves the card)
                    hits.add(p.0, p.1 + 28.0, cw, ch - 28.0, Hit::WCopyIp);
                }
            }
        }
    }
    if k == 0 {
        c.text(tr("All tools are off: turn them on with the gear", "Đã ẩn hết tiện ích: bật lại ở nút bánh răng"), x + w / 2.0, y + 40.0, 12.0, 0.5, 0.5, WHITE, a * 0.45);
    }
}

/// Page 2 in the wide panel: three cards a row, each with its picture in the middle.
fn tools_tall(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd};
    let gap = 8.0;
    let shown: Vec<usize> = wd::card_order(1).into_iter().filter(|t| v.shows(wd::TOOL_CARDS[*t])).collect();
    if shown.is_empty() {
        c.text(tr("All tools are off: turn them on with the gear", "Đã ẩn hết tiện ích: bật lại ở nút bánh răng"), x + w / 2.0, y + 40.0, 12.0, 0.5, 0.5, WHITE, a * 0.45);
        return;
    }
    let cols = shown.len().min(3);
    let (cw, ch) = ((w - gap * (cols - 1) as f32) / cols as f32, (h - gap) / 2.0);
    let page_a = a;
    for (i, &tool) in shown.iter().enumerate() {
        let (k, dy) = pop(cx, i);
        let a = page_a * k;
        let (px, py) = (x + (i % 3) as f32 * (cw + gap), y + (i / 3) as f32 * (ch + gap) + dy);
        let id = wd::TOOL_CARDS[tool];
        let col = wd::card_color(id);
        tile(c, (px, py, cw, ch), col, a);
        held_card(c, cx, Hit::WCard(1, tool as u8), (px, py, cw, ch), a, hits);
        widget_head(c, wd::card_icon(id), wd::card_name(id), col, (px, py), a);
        if id < wd::ITEMS {
            pin_chip(c, cx, id, v.pins[id], px + cw - 9.0, py + 17.0, a, hits);
        }
        let (mx, r) = (px + cw / 2.0, ((ch - 60.0) / 2.0).clamp(20.0, 33.0));
        let my = py + 32.0 + r;
        let (foot, grow) = (py + ch - 15.0, sweep(cx, i));
        let under = |c: &mut Canvas, s: &str, al: f32| {
            let t = c.fit(s, 11.0, cw - 20.0);
            c.text(&t, mx, foot, 11.0, 0.5, 0.5, WHITE, a * al);
        };
        match id {
            wd::WATCH => {
                // the ring goes round once a minute
                let (d, running) = v.watch;
                c.ring(mx, my, r, 4.5, WHITE, a * 0.10, 1.0);
                let turn = d.as_secs_f32() % 60.0 / 60.0 * grow;
                if turn > 0.002 {
                    c.ring(mx, my, r, 4.5, col, a, turn);
                }
                let t = wd::watch_text(d);
                super::home::bold(c, &t, mx, my, if t.len() > 5 { 12.5 } else { 16.0 }, 0.5, 0.5, if running || d.is_zero() { WHITE } else { [190, 190, 190] }, a);
                round_btn(c, cx, (px + cw - 22.0, foot - 3.0, 13.0), if running { '\u{E769}' } else { '\u{E768}' }, if running { "||" } else { ">" }, col, 0.35, Hit::WWatch(false), a, hits);
                if !d.is_zero() {
                    round_btn(c, cx, (px + 22.0, foot - 3.0, 13.0), '\u{E72C}', "0", WHITE, 0.10, Hit::WWatch(true), a, hits);
                }
            }
            wd::WATER => {
                // a glass filling up inside the ring
                let goal = v.water_goal.max(1);
                let k = v.water as f32 / goal as f32;
                gauge(c, mkey("water", 0), (mx, my, r, 4.0), k, grow, col, a);
                let level = glide(mkey("water", 1), k.min(1.0)).clamp(0.0, 1.0) * grow;
                glass(c, (mx, my, r - 5.0), level, if second_glides() { cx.pop_t } else { 0.0 }, col, a);
                super::home::bold(c, &format!("{}/{goal}", v.water), mx, my, 16.0, 0.5, 0.5, WHITE, a);
                let t = if v.water >= goal { tr("Done today", "Đủ rồi") } else { tr("glasses", "cốc") };
                c.text(t, mx, foot, 11.0, 0.5, 0.5, if v.water >= goal { GREEN } else { WHITE }, a * 0.75);
                round_btn(c, cx, (px + cw - 22.0, foot - 3.0, 13.0), '\u{E710}', "+", col, 0.35, Hit::WWater(true), a, hits);
                if v.water > 0 {
                    round_btn(c, cx, (px + 22.0, foot - 3.0, 13.0), '\u{E738}', "-", WHITE, 0.10, Hit::WWater(false), a, hits);
                }
            }
            wd::DRIVES => {
                let n = v.drives.len().clamp(1, 2);
                let cell = cw / n as f32;
                let r = r.min(cell / 2.0 - 10.0);
                for (i, (letter, free, total)) in v.drives.iter().take(2).enumerate() {
                    let mx = px + cell * (i as f32 + 0.5);
                    let used = 1.0 - *free as f32 / (*total).max(1) as f32;
                    gauge(c, mkey("drive", letter), (mx, my, r, 4.5), used, grow, if used > 0.9 { RED } else { col }, a);
                    super::home::bold(c, &format!("{letter}:"), mx, my, 15.0, 0.5, 0.5, WHITE, a);
                    let t = c.fit(&size_text(*free), 10.5, cell - 6.0);
                    c.text(&t, mx, foot - 7.0, 10.5, 0.5, 0.5, WHITE, a * 0.9);
                    c.text(tr("free", "trống"), mx, foot + 5.0, 9.5, 0.5, 0.5, WHITE, a * 0.5);
                }
            }
            wd::POWER => {
                let (k, icon, lit) = match &cx.info.battery {
                    Some(b) => (b.percent as f32 / 100.0, wd::battery_icon(b.percent, b.charging), if b.percent <= 20 && !b.charging { RED } else { col }),
                    None => (1.0, wd::IC_POWER, col),
                };
                gauge(c, mkey("power", 0), (mx, my, r, 4.5), k, grow, lit, a);
                match &cx.info.battery {
                    Some(b) => {
                        ic(c, icon, "%", mx, my - 9.0, 14.0, WHITE, a * 0.9);
                        super::home::bold(c, &format!("{}%", b.percent), mx, my + 9.0, 14.0, 0.5, 0.5, WHITE, a);
                    }
                    None => ic(c, icon, "~", mx, my, 22.0, WHITE, a * 0.95),
                }
                under(c, &format!("{} {}", tr("On for", "Đã bật"), wd::span_text(v.uptime)), 0.75);
            }
            wd::PROGRESS => {
                // the day around the year
                gauge(c, mkey("day", 0), (mx, my, r, 4.5), v.progress.0, grow, col, a);
                gauge(c, mkey("year", 0), (mx, my, r - 7.5, 4.5), v.progress.1, grow, [255, 206, 120], a);
                super::home::bold(c, &format!("{:.0}%", v.progress.0 * 100.0), mx, my, 13.5, 0.5, 0.5, WHITE, a);
                under(c, &format!("{} · {} {:.0}%", tr("Day", "Ngày"), tr("year", "năm"), v.progress.1 * 100.0), 0.75);
            }
            _ => {
                let hov = cx.hv(Hit::WCopyIp);
                c.circle(mx, my, r, col, a * mix(0.14, 0.24, hov));
                ic(c, if hov > 0.5 { '\u{E8C8}' } else { wd::IC_IP }, "@", mx, my, 24.0, col, a);
                match &v.ip {
                    Some(ip) => {
                        let t = if hov > 0.5 { tr("Click to copy", "Bấm để copy") } else { ip.as_str() };
                        let t = c.fit(t, 13.0, cw - 16.0);
                        c.text(&t, mx, foot, 13.0, 0.5, 0.5, WHITE, a * 0.95);
                        // (its head moves the card)
                        hits.add(px, py + 28.0, cw, ch - 28.0, Hit::WCopyIp);
                    }
                    None => under(c, tr("Offline", "Không có mạng"), 0.6),
                }
            }
        }
    }
}

/// Page 3: Claude Code's tokens (the 5-hour window and the week), Codex's limits, the ping, and
/// the lunar date.
fn widget_ai(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::ai::{clock_text, tokens_text, until_text, unix_now};
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32, col: Rgb| tile(c, (px, py, pw, ph), col, a);
    let u = v.ai.clone().unwrap_or_default();
    let now = unix_now();
    let off = crate::ai::local_offset();
    let dim = |c: &mut Canvas, s: &str, px_: f32, py_: f32, maxw: f32, ha: f32| {
        let t = c.fit(s, 10.5, maxw);
        c.text(&t, px_, py_, 10.5, ha, 0.5, WHITE, a * 0.5);
    };

    // ---- Claude Code: the 5-hour window on the left, the last 7 days on the right
    let ch = 106.0;
    let show_cl = v.shows(wd::CLAUDE);
    if show_cl {
    let col = COLORS[wd::CLAUDE];
    plate(c, x, y, w, ch, col);
    widget_head(c, wd::IC_AI, "Claude Code", col, (x, y), a);
    pin_chip(c, cx, wd::CLAUDE, v.pins[wd::CLAUDE], x + w - 9.0, y + 17.0, a, hits);
    let cl = &u.claude;
    if v.ai.is_none() {
        dim(c, tr("Reading…", "Đang đọc…"), x + 12.0, y + 56.0, w - 24.0, 0.0);
    } else if !cl.found {
        dim(c, tr("Claude Code isn't on this computer", "Chưa thấy Claude Code trên máy này"), x + 12.0, y + 56.0, w - 24.0, 0.0);
    } else {
        let lw = (w * 0.46).round();
        dim(c, tr("This 5-hour window", "Phiên 5 giờ hiện tại"), x + 12.0, y + 38.0, lw - 20.0, 0.0);
        match cl.block_end {
            Some(end) => {
                let big = tokens_text(cl.block);
                c.text(&big, x + 12.0, y + 60.0, 22.0, 0.0, 0.5, WHITE, a);
                c.text("token", x + 16.0 + c.text_width(&big, 22.0), y + 63.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
                let t = format!("{} {} · {} {}", tr("resets", "đặt lại"), clock_text(end, off), tr("in", "còn"), until_text(end - now));
                dim(c, &t, x + 12.0, y + 80.0, lw - 20.0, 0.0);
                let k = (now - cl.block_start) as f32 / (end - cl.block_start).max(1) as f32 * sweep(cx, 0);
                seg_bar(c, (x + 12.0, y + 91.0, lw - 24.0), k, 12, col, a);
            }
            None => {
                c.text("–", x + 12.0, y + 60.0, 22.0, 0.0, 0.5, WHITE, a * 0.6);
                dim(c, tr("No window open: starts with your next message", "Chưa mở phiên: bắt đầu từ tin nhắn tới"), x + 12.0, y + 80.0, lw - 20.0, 0.0);
            }
        }
        // the week: a column a day, today the brightest
        let (rx, rw) = (x + lw + 6.0, w - lw - 18.0);
        let head = format!("{} {} · {} {}", tr("Today", "Hôm nay"), tokens_text(cl.today), cl.replies, tr("replies", "lượt"));
        let t = c.fit(&head, 10.5, rw - 30.0);
        c.text(&t, rx + rw, y + 38.0, 10.5, 1.0, 0.5, WHITE, a * 0.7);
        let max = cl.days.iter().copied().max().unwrap_or(0).max(1) as f32;
        let cw = rw / 7.0;
        let (top, base) = (y + 48.0, y + 84.0);
        let wday = cx.info.ymd.3 as i64;
        const VI: [&str; 7] = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
        const EN: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
        for (i, n) in cl.days.iter().enumerate() {
            let bx = rx + i as f32 * cw;
            let today = i == 6;
            let bh = if *n == 0 { 3.0 } else { (3.0 + (base - top - 3.0) * *n as f32 / max * sweep(cx, i)).min(base - top) };
            c.rrect(bx + cw * 0.22, base - bh, cw * 0.56, bh, 3.0, if *n == 0 { WHITE } else { col }, a * if *n == 0 { 0.12 } else if today { 1.0 } else { 0.45 });
            let d = (wday - (6 - i as i64)).rem_euclid(7) as usize;
            let name = tr(EN[d], VI[d]);
            c.text(name, bx + cw / 2.0, y + 95.0, 9.0, 0.5, 0.5, WHITE, a * if today { 0.85 } else { 0.4 });
        }
    }

    }

    // ---- Codex's limits, and the ping
    let ry = if show_cl { y + ch + gap } else { y };
    let cd = &u.codex;
    let show_codex = (cd.found || cd.five.is_some() || cd.week.is_some()) && v.shows(wd::CODEX);
    let show_ping = v.shows(wd::PING);
    let (hw, rh) = (if show_ping { (w - gap) / 2.0 } else { w }, 86.0);
    if show_codex {
        let col = COLORS[wd::CODEX];
        plate(c, x, ry, hw, rh, col);
        widget_head(c, wd::IC_CODE, "Codex", col, (x, ry), a);
        pin_chip(c, cx, wd::CODEX, v.pins[wd::CODEX], x + hw - 9.0, ry + 17.0, a, hits);
        if cd.five.is_none() && cd.week.is_none() {
            let t = tr("Use Codex once to see its limits", "Dùng Codex một lần để thấy giới hạn");
            dim(c, t, x + 12.0, ry + 48.0, hw - 24.0, 0.0);
        }
        for (i, (name, win)) in [(tr("5 hours", "5 giờ"), cd.five), (tr("Week", "Tuần"), cd.week)].iter().enumerate() {
            let Some(win) = win else { continue };
            let my = ry + 38.0 + i as f32 * 25.0;
            c.text(name, x + 12.0, my, 11.0, 0.0, 0.5, WHITE, a * 0.75);
            let left = if win.resets > now { format!(" · {}", until_text(win.resets - now)) } else { String::new() };
            c.text(&format!("{:.0}%{left}", win.used), x + hw - 12.0, my, 10.5, 1.0, 0.5, WHITE, a * 0.9);
            let k = win.used / 100.0;
            seg_bar(c, (x + 12.0, my + 8.0, hw - 24.0), k * sweep(cx, 1 + i), 12, if k >= 0.9 { RED } else { col }, a);
        }
    }

    // the ping takes the whole row when Codex is not on this computer
    if show_ping {
    let (px0, pw) = if show_codex { (x + hw + gap, hw) } else { (x, w) };
    let col = COLORS[wd::PING];
    plate(c, px0, ry, pw, rh, col);
    widget_head(c, wd::IC_PING, "Ping", col, (px0, ry), a);
    pin_chip(c, cx, wd::PING, v.pins[wd::PING], px0 + pw - 9.0, ry + 17.0, a, hits);
    let (big, bcol) = match u.ping {
        Some(0) => ("< 1 ms".to_string(), wd::ping_col(0)),
        Some(ms) => (format!("{ms} ms"), wd::ping_col(ms)),
        None if v.ai.is_some() => (tr("Offline", "Mất mạng").to_string(), RED),
        None => ("…".to_string(), WHITE),
    };
    c.text(&big, px0 + 12.0, ry + 46.0, 20.0, 0.0, 0.5, bcol, a);
    dim(c, &format!("{} {}", tr("to", "tới"), if u.ping_to.is_empty() { "…" } else { u.ping_to.as_str() }), px0 + 12.0, ry + 70.0, pw * 0.45, 0.0);
    // the last pings as columns (a lost one in red)
    let n = if show_codex { 12usize } else { 20 };
    let (gx, gw) = (px0 + pw * 0.5, pw * 0.5 - 12.0);
    let bw = gw / n as f32;
    let hist = &u.ping_hist;
    for i in 0..n {
        let Some(&ms) = hist.len().checked_sub(n - i).and_then(|j| hist.get(j)) else { continue };
        let bh = if ms == 0 { 18.0 } else { (3.0 + ms as f32 / 6.0).min(22.0) };
        let c_ = if ms == 0 { RED } else { wd::ping_col(ms) };
        c.rrect(gx + i as f32 * bw + 0.8, ry + rh - 12.0 - bh, bw - 1.6, bh, (bw - 1.6) / 2.0, c_, a * 0.8);
    }

    }

    // ---- the lunar date
    let ly = if show_codex || show_ping { ry + rh + gap } else { ry };
    let lh = 54.0;
    if !v.shows(wd::LUNAR) {
        return;
    }
    let col = [255, 205, 110];
    plate(c, x, ly, w, lh, col);
    widget_head(c, wd::IC_MOON, tr("Lunar calendar", "Âm lịch"), col, (x, ly), a);
    pin_chip(c, cx, wd::LUNAR, v.pins[wd::LUNAR], x + w - 9.0, ly + 17.0, a, hits);
    if let Some(((d, m, yy, leap), full, new)) = v.lunar {
        let leap = if leap { tr(" (leap)", " nhuận") } else { "" };
        let main = format!("{d}/{m}{leap} · {} {}", tr("year", "năm"), crate::lunar::year_name(yy));
        c.text(&main, x + 12.0, ly + 38.0, 15.0, 0.0, 0.5, WHITE, a);
        let when = |n: i64| if n == 0 { tr("today", "hôm nay").to_string() } else { format!("{} {n} {}", tr("in", "còn"), tr("d", "ngày")) };
        let side = format!("{} {} · {} {}", tr("Full moon", "Rằm"), when(full), tr("New month", "Mùng 1"), when(new));
        let room = w - 24.0 - c.text_width(&main, 15.0) - 16.0;
        if room > 60.0 {
            dim(c, &side, x + w - 12.0, ly + 38.0, room, 1.0);
        }
    }
}

/// Page 4, today: the week (with what is left to do), the moon, the battery.
fn widget_today(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w, page_h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32, col: Rgb| tile(c, (px, py, pw, ph), col, a);
    let mut y = y;
    let (yy, mm, dd, wday) = cx.info.ymd;

    // ---- the week: Monday to Sunday, today lit
    if v.shows(wd::WEEK) {
        let h = 112.0;
        let col = COLORS[wd::WEEK];
        plate(c, x, y, w, h, col);
        widget_head(c, wd::IC_WEEK, &format!("{} {}", tr("Week", "Tuần"), v.week), col, (x, y), a);
        pin_chip(c, cx, wd::WEEK, v.pins[wd::WEEK], x + w - 9.0, y + 17.0, a, hits);
        const VI: [&str; 7] = ["T2", "T3", "T4", "T5", "T6", "T7", "CN"];
        const EN: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
        let today = wd::days_from_civil(yy as i32, mm as u32, dd as u32);
        let monday0 = (wday as i64 + 6) % 7; // 0 = Monday
        let cw = (w - 24.0) / 7.0;
        for i in 0..7i64 {
            let day = today - monday0 + i;
            let (_, _, d) = civil(day);
            let bx = x + 12.0 + i as f32 * cw + cw / 2.0;
            let is_today = i == monday0;
            let weekend = i >= 5;
            c.text(tr(EN[i as usize], VI[i as usize]), bx, y + 40.0, 10.0, 0.5, 0.5, if weekend { col } else { WHITE }, a * if is_today { 0.9 } else { 0.45 });
            if is_today {
                c.circle(bx, y + 62.0, 13.0, col, a * 0.9);
            }
            c.text(&d.to_string(), bx, y + 62.0, 14.0, 0.5, 0.5, if is_today { BLACK } else { WHITE }, a * if is_today { 1.0 } else if day < today { 0.4 } else { 0.85 });
        }
        // what is left to do (Reminders tab)
        let left = cx.todos.iter().filter(|t| !t.done).count();
        let line = match (left, cx.todos.is_empty()) {
            (0, true) => tr("Nothing planned · add to-dos in Reminders", "Chưa có việc · thêm ở Nhắc việc").to_string(),
            (0, false) => tr("All done today", "Xong hết việc hôm nay").to_string(),
            (n, _) => format!("{n} {}", tr("to-dos left", "việc chưa xong")),
        };
        c.circle(x + 16.0, y + h - 18.0, 3.0, if left == 0 { GREEN } else { col }, a);
        let t = c.fit(&line, 11.0, w - 40.0);
        c.text(&t, x + 25.0, y + h - 18.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
        y += h + gap;
    }

    // ---- the moon and the battery, side by side (or one of them, the whole row)
    let (sm, sb) = (v.shows(wd::MOON), v.shows(wd::BATTERY));
    let hw = if sm && sb { (w - gap) / 2.0 } else { w };
    // (what is left of the page)
    let h = (page_h - if v.shows(wd::WEEK) { 112.0 + gap } else { 0.0 }).clamp(108.0, 160.0);
    let r = ((h - 62.0) / 2.0).clamp(22.0, 36.0).min(hw * 0.165);
    let mid = y + 32.0 + (h - 40.0) / 2.0;
    if sm {
        let col = COLORS[wd::MOON];
        plate(c, x, y, hw, h, col);
        widget_head(c, wd::IC_MOON, tr("Moon", "Mặt trăng"), col, (x, y), a);
        pin_chip(c, cx, wd::MOON, v.pins[wd::MOON], x + hw - 9.0, y + 17.0, a, hits);
        let (ph, lit) = v.moon;
        wd::draw_moon(c, x + 16.0 + r, mid, r * (0.8 + 0.2 * sweep(cx, 1)), ph, a);
        let tx = x + 2.0 * r + 28.0;
        let tw = x + hw - 10.0 - tx;
        let name = c.fit(wd::moon_name(ph), 14.0, tw);
        c.text(&name, tx, mid - 19.0, 14.0, 0.0, 0.5, WHITE, a);
        c.text(&format!("{} {:.0}%", tr("lit", "sáng"), lit * 100.0), tx, mid + 1.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        // days to the next full moon
        let to_full = ((0.5 - ph).rem_euclid(1.0) * 29.53).round() as i64;
        let t = if to_full == 0 || to_full >= 29 { tr("Full tonight", "Rằm đêm nay").to_string() } else { format!("{} {to_full} {}", tr("Full in", "Tròn sau"), tr("d", "ngày")) };
        // (no room for the whole line: just how long)
        let t = if c.text_width(&t, 10.5) > tw && to_full > 0 { format!("{to_full} {}", tr("days", "ngày nữa")) } else { t };
        let t = c.fit(&t, 10.5, tw);
        c.text(&t, tx, mid + 20.0, 10.5, 0.0, 0.5, col, a * 0.8);
    }
    if sb {
        let bx = if sm { x + hw + gap } else { x };
        let col = COLORS[wd::BATTERY];
        plate(c, bx, y, hw, h, col);
        widget_head(c, wd::IC_BATT, tr("Battery", "Pin"), col, (bx, y), a);
        pin_chip(c, cx, wd::BATTERY, v.pins[wd::BATTERY], bx + hw - 9.0, y + 17.0, a, hits);
        match v.battery {
            Some((p, charging)) => {
                let k = p as f32 / 100.0;
                let rc = if p <= 20 && !charging { RED } else { col };
                let (rx, tx) = (bx + 18.0 + r, bx + 2.0 * r + 32.0);
                gauge(c, mkey("battery", 0), (rx, mid, r, 5.5), k, sweep(cx, 2), rc, a);
                ic(c, wd::battery_icon(p, charging), "%", rx, mid, r * 0.65, WHITE, a * 0.9);
                super::home::bold(c, &format!("{p}%"), tx, mid - 9.0, 24.0, 0.0, 0.5, WHITE, a);
                let st = if charging { tr("Charging", "Đang sạc") } else { tr("On battery", "Đang dùng pin") };
                c.text(st, tx, mid + 15.0, 11.0, 0.0, 0.5, if charging { col } else { WHITE }, a * if charging { 0.9 } else { 0.55 });
            }
            None => {
                let t = c.fit(tr("This computer has no battery", "Máy này không có pin"), 11.0, hw - 32.0);
                ic(c, wd::IC_POWER, "~", bx + hw / 2.0, mid - 10.0, 30.0, WHITE, a * 0.22);
                c.text(&t, bx + hw / 2.0, mid + 20.0, 11.0, 0.5, 0.5, WHITE, a * 0.45);
            }
        }
    }
}

/// A day number (days since 1970-01-01) as (year, month, day).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + (m <= 2) as i64, m, d)
}

/// A small picture of a widget for the settings window's gallery: its icon and name, and what it
/// shows now.
pub(super) fn card_preview(c: &mut Canvas, cx: &Ctx, v: &WidgetView, id: usize, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    use crate::widgets::{self as wd};
    let col = wd::card_color(id);
    ic(c, wd::card_icon(id), "*", x + 14.0, y + 13.0, 10.5, col, a);
    let name = c.fit(&wd::card_name(id).to_uppercase(), 8.5, w - 30.0);
    c.text(&name, x + 24.0, y + 13.0, 8.5, 0.0, 0.5, col, a * 0.9);
    let s = v.stats.clone().unwrap_or_default();
    let pct = |k: f32| format!("{:.0}%", k * 100.0);
    let (big, small): (String, String) = match id {
        wd::CPU => (pct(s.cpu), String::new()),
        wd::RAM => (pct(s.ram), format!("{:.1}/{:.0} GB", s.ram_used as f64 / 1e9, s.ram_total as f64 / 1e9)),
        wd::GPU => (s.gpu.map_or("–".into(), pct), String::new()),
        wd::NET => (format!("↓{}", wd::speed(s.down)), format!("↑{}", wd::speed(s.up))),
        wd::COUNT => (wd::days_text(v.count.2, true), v.count.0.clone()),
        wd::CLOCK => match v.cities[0].1 {
            Some((hh, mi, _)) => (format!("{hh:02}:{mi:02}"), wd::city_name(v.cities[0].0).to_string()),
            None => ("–".into(), String::new()),
        },
        wd::NOTE => (String::new(), if v.note.is_empty() { tr("A quick note", "Ghi nhanh").to_string() } else { v.note.lines().next().unwrap_or_default().to_string() }),
        wd::BT => match v.devices.first() {
            Some((n, p)) => (format!("{p}%"), n.clone()),
            None => ("–".into(), tr("Headphones, mouse…", "Tai nghe, chuột…").to_string()),
        },
        wd::WATCH => (wd::watch_text(v.watch.0), String::new()),
        wd::WATER => (format!("{}/{}", v.water, v.water_goal), tr("glasses today", "cốc hôm nay").to_string()),
        wd::CLAUDE => ("token".into(), tr("5-hour window", "phiên 5 giờ").to_string()),
        wd::CODEX => ("%".into(), tr("limits", "giới hạn").to_string()),
        wd::PING => ("ms".into(), v.ping.1.clone()),
        wd::WEEK => (format!("{} {}", tr("Week", "Tuần"), v.week), wd::day_short(cx.info.ymd)),
        wd::MOON => (format!("{:.0}%", v.moon.1 * 100.0), wd::moon_name(v.moon.0).to_string()),
        wd::BATTERY => match v.battery {
            Some((p, ch)) => (format!("{p}%"), if ch { tr("Charging", "Đang sạc") } else { tr("On battery", "Dùng pin") }.to_string()),
            None => ("–".into(), tr("No battery", "Không có pin").to_string()),
        },
        wd::DRIVES => ("C:".into(), tr("free space", "dung lượng trống").to_string()),
        wd::POWER => (wd::span_text(v.uptime), tr("since start", "từ lúc bật").to_string()),
        wd::PROGRESS => (format!("{:.0}%", v.progress.0 * 100.0), tr("of today", "của hôm nay").to_string()),
        wd::IP => ("192.168…".into(), tr("on this network", "trong mạng này").to_string()),
        wd::LOVE => match crate::love::pins((cx.info.ymd.0, cx.info.ymd.1, cx.info.ymd.2)).into_iter().next() {
            Some((kind, n, _)) => (n, format!("{} {}", tr("days", "ngày"), kind.word())),
            None => ("–".into(), tr("since which day?", "từ ngày nào?").to_string()),
        },
        _ => (tr("Lunar", "Âm lịch").to_string(), String::new()),
    };
    // a picture beside the value for the cards that have one
    let mut tx = x + 10.0;
    let my = y + h * 0.56;
    match id {
        wd::MOON => {
            wd::draw_moon(c, x + 22.0, my, 11.0, v.moon.0, a);
            tx += 26.0;
        }
        wd::CPU | wd::RAM | wd::GPU | wd::WATER | wd::BATTERY => {
            let k = match id {
                wd::CPU => s.cpu,
                wd::RAM => s.ram,
                wd::GPU => s.gpu.unwrap_or(0.0),
                wd::WATER => v.water as f32 / v.water_goal.max(1) as f32,
                _ => v.battery.map_or(0.0, |b| b.0 as f32 / 100.0),
            };
            c.ring(x + 21.0, my, 10.0, 3.0, col, a * 0.22, 1.0);
            c.ring(x + 21.0, my, 10.0, 3.0, col, a, k.clamp(0.02, 1.0));
            tx += 26.0;
        }
        wd::WEEK => {
            // the week as dots, today lit
            let monday0 = (cx.info.ymd.3 as usize + 6) % 7;
            for i in 0..7 {
                c.circle(x + w - 14.0 - (6 - i) as f32 * 7.0, y + h - 11.0, 2.2, if i == monday0 { col } else { WHITE }, a * if i == monday0 { 1.0 } else { 0.25 });
            }
        }
        _ => {}
    }
    if !big.is_empty() {
        let px = if c.text_width(&big, 16.0) > x + w - 8.0 - tx { 12.5 } else { 16.0 };
        let b = c.fit(&big, px, x + w - 8.0 - tx);
        c.text(&b, tx, my - if small.is_empty() { 0.0 } else { 5.0 }, px, 0.0, 0.5, WHITE, a);
    }
    if !small.is_empty() {
        let t = c.fit(&small, 9.0, x + w - 8.0 - tx);
        c.text(&t, tx, if big.is_empty() { my } else { my + 11.0 }, 9.0, 0.0, 0.5, WHITE, a * 0.5);
    }
}

/// The Performance page, like Task Manager: a tile each for CPU, RAM, GPU, the disks and the
/// network (the number on the right, the last readings as a line under it), then the apps
/// running, the busiest first (by CPU or by memory), each with an × that ends it.
/// How many readings (seconds) a small chart is wide.
const CHART: usize = 24;

/// A small chart of readings (oldest first, 0 ..= `max`): a soft curve over a fading fill, moving
/// left as time goes. `gone`: how much of the last reading has come in (0..1).
fn flow_chart(c: &mut Canvas, hist: &[f32], gone: f32, max: f32, (x, y, w, h): (f32, f32, f32, f32), col: Rgb, a: f32) {
    if hist.len() < 2 {
        return;
    }
    let step = w / (CHART - 1) as f32;
    let head = (hist.len() - 2) as f32 + gone;
    let from = (head - (CHART - 1) as f32).max(0.0);
    let n = ((head - from) * step / 1.5).ceil().max(1.0) as usize;
    let pts: Vec<(f32, f32)> = (0..=n).map(|i| {
        let u = from + (head - from) * i as f32 / n as f32;
        (x + w - (head - u) * step, y + h - (curve(hist, u) / max).clamp(0.0, 1.0) * h)
    }).collect();
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(pts[0].0, y + h + 1.0);
    pts.iter().for_each(|p| pb.line_to(p.0, p.1));
    pb.line_to(x + w, y + h + 1.0);
    pb.close();
    c.fill_vgrad(pb.finish(), y, col, a * 0.34, y + h + 1.0, col, a * 0.03);
    c.polyline(&pts, 1.7, col, a);
    // where it is now
    let now = pts[n];
    c.circle(now.0, now.1, 4.5, col, a * 0.25);
    c.circle(now.0, now.1, 2.2, col, a);
}

/// The readings as a smooth curve, at `u` (in readings). It goes through every one and never
/// past them: no dips or peaks that were not there.
fn curve(v: &[f32], u: f32) -> f32 {
    let last = v.len() - 1;
    let i = (u.max(0.0) as usize).min(last.saturating_sub(1));
    let t = (u - i as f32).clamp(0.0, 1.0);
    let rise = |i: usize| v[(i + 1).min(last)] - v[i.min(last)];
    let slope = |i: usize| {
        if i == 0 || i >= last {
            return 0.0;
        }
        let (l, r) = (rise(i - 1), rise(i));
        if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
    };
    let (a, b) = (v[i], v[(i + 1).min(last)]);
    let (t2, t3) = (t * t, t * t * t);
    a * (2.0 * t3 - 3.0 * t2 + 1.0) + slope(i) * (t3 - 2.0 * t2 + t) + b * (3.0 * t2 - 2.0 * t3) + slope(i + 1) * (t3 - t2)
}

#[test]
fn chart_goes_through_the_readings_and_not_past_them() {
    let v = [0.1, 0.9, 0.9, 0.2, 0.5, 0.6, 0.0];
    for (i, x) in v.iter().enumerate() {
        assert!((curve(&v, i as f32) - x).abs() < 1e-6);
    }
    for n in 0..600 {
        let u = n as f32 / 100.0;
        let (a, b) = (v[u as usize], v[u as usize + 1]);
        let y = curve(&v, u);
        assert!(y >= a.min(b) - 1e-5 && y <= a.max(b) + 1e-5, "{y} at {u}");
    }
}

fn widget_perf(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let s = v.stats.clone().unwrap_or_default();
    let gap = 8.0;
    let disk_col: Rgb = [255, 200, 60];
    let gpu = s.gpu.map_or("–".into(), |g| format!("{:.0}%", g * 100.0));
    // (what, label, value, history, its top (0: as high as it goes), color)
    let all: [(Option<usize>, &str, String, &Vec<f32>, f32, Rgb); 5] = [
        (Some(wd::CPU), "CPU", format!("{:.0}%", s.cpu * 100.0), &s.cpu_hist, 1.0, COLORS[wd::CPU]),
        (Some(wd::RAM), "RAM", format!("{:.0}%", s.ram * 100.0), &s.ram_hist, 1.0, COLORS[wd::RAM]),
        (Some(wd::GPU), "GPU", gpu, &s.gpu_hist, 1.0, COLORS[wd::GPU]),
        (None, tr("Disk", "Ổ đĩa"), rate(s.disk), &s.disk_hist, 0.0, disk_col),
        (Some(wd::NET), tr("Net", "Mạng"), rate(s.down + s.up), &s.net_hist, 0.0, COLORS[wd::NET]),
    ];
    // the disk follows the CPU card (it has none of its own)
    let tiles: Vec<_> = wd::card_order(0).into_iter().map(|i| (i, &all[i])).filter(|(_, t)| t.0.map_or(v.shows(wd::CPU), |i| v.shows(i))).collect();
    let n = tiles.len().max(1) as f32;
    let tw = (w - (n - 1.0) * gap) / n;
    let th = 58.0;
    // how far into the next reading: the chart shows the last one coming in, so it never waits
    let still = crate::sys::reduce_motion() || crate::extras::eco() || crate::sys::power_saving();
    let gone = s.at.filter(|_| !still).map_or(1.0, |t| (t.elapsed().as_secs_f32() / s.every).min(1.0));
    for (at, (k, (item, label, val, hist, top, col))) in tiles.into_iter().enumerate() {
        let tx = x + at as f32 * (tw + gap);
        tile(c, (tx, y, tw, th), *col, a);
        held_card(c, cx, Hit::WCard(0, k as u8), (tx, y, tw, th), a, hits);
        c.text(label, tx + 9.0, y + 13.0, 10.0, 0.0, 0.5, WHITE, a * 0.6);
        let vpx = if c.text_width(val, 12.0) > tw - 40.0 { 10.0 } else { 12.0 };
        super::home::bold(c, val, tx + tw - 9.0, y + 13.0, vpx, 1.0, 0.5, WHITE, a);
        if let Some(i) = item {
            // (the pin chip, small, only under the cursor: the tile is narrow)
            if matches!(cx.hover, Some(Hit::WPin(p)) if p as usize == *i) || v.pins[*i] != wd::OFF {
                pin_chip(c, cx, *i, v.pins[*i], tx + tw - 7.0, y + th - 8.0, a, hits);
            }
        }
        // the last readings, flowing in from the right
        let max = if *top > 0.0 { *top } else {
            let to = (hist.iter().rev().take(CHART).copied().fold(1024.0, f32::max) * 1.15).ln();
            if still { to.exp() } else { follow(mkey("chart top", k), to, 0.25, false).exp() }
        };
        flow_chart(c, hist, gone, max, (tx + 8.0, y + 26.0, tw - 16.0, th - 33.0), *col, a);
    }
    let y = y + th + 14.0;

    // ---- the apps: a header with the sort switch, then a row each
    c.text(tr("Apps", "Ứng dụng"), x + 2.0, y + 8.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
    let by_mem = wd::apps_by_memory();
    let mut rx = x + w;
    for (mem, label) in [(true, tr("Memory", "Bộ nhớ")), (false, "CPU")] {
        let bw = c.text_width(label, 10.5) + 18.0;
        rx -= bw;
        let on = mem == by_mem;
        let hit = Hit::WAppSort(mem);
        c.rrect(rx, y - 1.0, bw, 18.0, 9.0, if on { [60, 200, 220] } else { WHITE }, a * if on { 0.85 } else { mix(0.06, 0.14, cx.hv(hit)) });
        c.text(label, rx + bw / 2.0, y + 8.0, 10.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.7 });
        hits.add(rx, y - 1.0, bw, 18.0, hit);
        rx -= 6.0;
    }
    let mut apps = s.apps.clone();
    if by_mem {
        apps.sort_by(|a, b| b.mem.cmp(&a.mem));
    }
    let row = 22.0;
    let ly = y + 24.0;
    if apps.is_empty() {
        c.text(tr("Reading…", "Đang đọc…"), x + 2.0, ly + 8.0, 11.0, 0.0, 0.5, WHITE, a * 0.35);
    }
    for (i, app) in apps.iter().take(WIDGET_APPS).enumerate() {
        let ry = ly + i as f32 * row;
        let hit = Hit::WEndApp(wd::app_key(&app.exe));
        let hv = cx.hv(hit);
        let name = app.exe.trim_end_matches(".exe");
        // its own icon and name ("Path of Exile"), read in the background; meanwhile (or for a
        // program with none) a dot in a color from its name; then its CPU and memory, the ×
        let (pic, shown) = super::hub::running_app(&app.exe);
        match pic {
            Some(p) => c.image_wh(&p.2, p.0, p.1, x, ry + 1.0, 16.0, 16.0, 0.0, a),
            None => {
                let hue = name.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
                let dot = [[90, 170, 255], [190, 130, 255], [255, 150, 90], [80, 215, 160], [255, 200, 60], [255, 110, 140]][hue as usize % 6];
                c.rrect(x + 2.0, ry + 3.0, 12.0, 12.0, 3.5, dot, a * 0.9);
            }
        }
        let mut nm = shown.unwrap_or_else(|| name.to_string());
        if let Some(f) = nm.get_mut(0..1) {
            f.make_ascii_uppercase();
        }
        let nm = c.fit(&nm, 11.5, w - 200.0);
        c.text(&nm, x + 22.0, ry + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.9);
        c.text(&format!("{:.1}%", app.cpu * 100.0), x + w - 112.0, ry + 9.0, 11.0, 1.0, 0.5, WHITE, a * if by_mem { 0.5 } else { 0.85 });
        c.text(&super::size_text(app.mem), x + w - 34.0, ry + 9.0, 11.0, 1.0, 0.5, WHITE, a * if by_mem { 0.85 } else { 0.5 });
        let (qx, qy) = (x + w - 10.0, ry + 9.0);
        c.circle(qx, qy, 8.0, if hv > 0.0 { RED } else { WHITE }, a * mix(0.08, 0.85, hv));
        ic(c, IC_X, "x", qx, qy, 7.0, WHITE, a * mix(0.6, 1.0, hv));
        hits.add(qx - 10.0, qy - 10.0, 20.0, 20.0, hit);
        if hv > 0.0 {
            let t = tr("End this app", "Tắt app này");
            c.text(t, qx - 14.0, qy, 10.0, 1.0, 0.5, [255, 140, 130], a * hv);
        }
    }
}

/// How many apps the Performance page lists.
pub const WIDGET_APPS: usize = 6;

/// Bytes a second as "3.0 MB/s", "512 KB/s".
fn rate(b: f64) -> String {
    if b >= 1e9 {
        format!("{:.1} GB/s", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB/s", b / 1e6)
    } else {
        format!("{:.0} KB/s", b / 1e3)
    }
}

/// The Screen time page: how long the computer was on and in use, and the apps used most,
/// over today, 7 or 30 days (usage.rs counts them); for more days, a bar a day.
fn widget_usage(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::usage::hm;
    let s = v.usage.clone().unwrap_or_default();
    let days = v.usage_days.max(1);
    let accent: Rgb = [90, 200, 160];
    let bottom = y + h;
    // ---- the range, and the summary file
    let mut sx = x;
    for (d, label) in [(1u32, tr("Today", "Hôm nay")), (7, tr("7 days", "7 ngày")), (30, tr("30 days", "30 ngày"))] {
        let bw = c.text_width(label, 11.0) + 22.0;
        let on = d == days;
        let hit = Hit::WUsageDays(d);
        c.rrect(sx, y, bw, 22.0, 11.0, WHITE, a * if on { 0.92 } else { mix(0.07, 0.15, cx.hv(hit)) });
        c.text(label, sx + bw / 2.0, y + 11.0, 11.0, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.75 });
        hits.add(sx, y - 3.0, bw, 28.0, hit);
        sx += bw + 6.0;
    }
    let label = tr("Summary file", "Xuất file tổng kết");
    let bw = c.text_width(label, 11.0) + 34.0;
    let hit = Hit::WUsageReport;
    c.rrect(x + w - bw, y, bw, 22.0, 11.0, WHITE, a * mix(0.07, 0.16, cx.hv(hit)));
    ic(c, '\u{E8A5}', "F", x + w - bw + 14.0, y + 11.0, 10.0, WHITE, a * 0.8);
    c.text(label, x + w - bw + 25.0, y + 11.0, 11.0, 0.0, 0.5, WHITE, a * 0.8);
    hits.add(x + w - bw, y - 3.0, bw, 28.0, hit);
    let mut y = y + 32.0;

    // ---- the numbers
    let avg = if days > 1 { s.active / days as u64 } else { s.apps.len() as u64 };
    let tiles = [
        ('\u{E7F4}', tr("Computer on", "Máy bật"), hm(s.on), [120, 170, 255]),
        ('\u{E916}', tr("In use", "Đang dùng"), hm(s.active), accent),
        if days > 1 {
            ('\u{E9D9}', tr("A day", "Mỗi ngày"), hm(avg), [255, 190, 90])
        } else {
            ('\u{ECAA}', tr("Apps used", "App đã mở"), avg.to_string(), [255, 190, 90])
        },
    ];
    let gap = 8.0;
    let tw = (w - 2.0 * gap) / 3.0;
    for (i, (icon, name, val, col)) in tiles.iter().enumerate() {
        let tx = x + i as f32 * (tw + gap);
        tile(c, (tx, y, tw, 54.0), *col, a);
        ic(c, *icon, "o", tx + 16.0, y + 15.0, 11.0, *col, a);
        c.text(name, tx + 28.0, y + 15.0, 10.5, 0.0, 0.5, WHITE, a * 0.6);
        super::home::bold(c, val, tx + 10.0, y + 37.0, 17.0, 0.0, 0.5, WHITE, a);
    }
    y += 54.0 + 12.0;

    // ---- a bar a day (7 or 30 days), today's the brightest
    if days > 1 && !s.per_day.is_empty() {
        let ch = 62.0;
        let n = s.per_day.len();
        let max = s.per_day.iter().map(|d| d.1).max().unwrap_or(0).max(3600) as f32;
        let bw = w / n as f32;
        for (i, (date, t)) in s.per_day.iter().enumerate() {
            let bh = (*t as f32 / max * (ch - 14.0)).max(2.0);
            let bx = x + i as f32 * bw;
            let last = i + 1 == n;
            c.rrect(bx + bw * 0.15, y + ch - 14.0 - bh, bw * 0.7, bh, (bw * 0.35).min(4.0), accent, a * if last { 1.0 } else if *t > 0 { 0.55 } else { 0.15 });
            // the date under some of them
            if n <= 7 || i % 5 == 0 || last {
                let d = date.get(3..).unwrap_or(date).trim_start_matches('0');
                c.text(d, bx + bw / 2.0, y + ch - 4.0, 9.0, 0.5, 0.5, WHITE, a * if last { 0.8 } else { 0.4 });
            }
        }
        y += ch + 10.0;
    }

    // ---- the apps used most, a bar each
    c.text(tr("Apps", "Ứng dụng"), x + 2.0, y + 6.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
    y += 18.0;
    let row = 24.0;
    let fit = ((bottom - y) / row).floor().max(1.0) as usize;
    if s.apps.is_empty() {
        c.text(tr("Counting… (an app shows after it is used for a bit)", "Đang đếm… (app hiện ra sau khi dùng một lúc)"), x + 2.0, y + 10.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    }
    let top = s.apps.first().map_or(1, |p| p.1).max(1) as f32;
    for (i, (app, t)) in s.apps.iter().take(fit).enumerate() {
        let ry = y + i as f32 * row;
        let name = c.fit(app, 11.5, w * 0.36);
        c.text(&name, x + 2.0, ry + 10.0, 11.5, 0.0, 0.5, WHITE, a * 0.9);
        let (bx, bw) = (x + w * 0.4, w * 0.6 - 64.0);
        c.rrect(bx, ry + 7.0, bw, 6.0, 3.0, WHITE, a * 0.07);
        c.rrect(bx, ry + 7.0, (bw * *t as f32 / top).max(6.0), 6.0, 3.0, accent, a * (0.95 - i as f32 * 0.06).max(0.4));
        c.text(&hm(*t), x + w, ry + 10.0, 11.0, 1.0, 0.5, WHITE, a * 0.75);
    }
}
