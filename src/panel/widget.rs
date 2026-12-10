//! The Widget tab's pages: the computer and time, the small tools, AI use and the network.

use super::*;

/// What the Widget tab shows.
pub struct WidgetView {
    pub stats: Option<crate::widgets::Stats>,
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
fn pin_chip(c: &mut Canvas, cx: &Ctx, item: usize, mode: u8, right: f32, mid: f32, a: f32, hits: &mut Hits) {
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

pub(super) fn widget_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let Some(v) = cx.widgets.as_ref() else { return };
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32| c.rrect(px, py, pw, ph, 14.0, WHITE, a * 0.06);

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
    // the gear: the widget settings, in the settings window
    let gx = right - 94.0;
    let hit = Hit::WSettings;
    c.circle(gx, mid, 11.0, WHITE, a * (0.08 + 0.12 * cx.hv(hit)));
    ic(c, '\u{E713}', "*", gx, mid, 10.0, WHITE, a * 0.9);
    hits.add(gx - 14.0, mid - 14.0, 28.0, 28.0, hit);
    let y = y + 26.0;
    let shown = wd::pages_on();
    for (next, bx) in [(false, right - 66.0), (true, right - 11.0)] {
        let hit = Hit::WPage(next);
        let can = wd::next_page(v.page, next) != v.page;
        c.circle(bx, mid, 11.0, WHITE, a * if can { 0.08 + 0.12 * cx.hv(hit) } else { 0.03 });
        ic(c, if next { '\u{E76C}' } else { '\u{E76B}' }, if next { ">" } else { "<" }, bx, mid, 9.5, WHITE, a * if can { 0.9 } else { 0.25 });
        if can {
            hits.add(bx - 14.0, mid - 14.0, 28.0, 28.0, hit);
        }
    }
    // a dot per page that is on, between the arrows
    let dots_x = right - 38.5 - (shown.len() as f32 - 1.0) * 4.5;
    for (i, p) in shown.iter().enumerate() {
        let on = *p == v.page;
        c.circle(dots_x + i as f32 * 9.0, mid, if on { 3.0 } else { 2.3 }, WHITE, a * if on { 0.9 } else { 0.3 });
    }
    if v.page == 1 {
        widget_tools(c, cx, v, (x, y, w), a, hits);
        return;
    }
    if v.page == 2 {
        widget_ai(c, cx, v, (x, y, w), a, hits);
        return;
    }
    if v.page == 3 {
        widget_today(c, cx, v, (x, y, w), a, hits);
        return;
    }
    if !page_shows(v, 0) {
        empty_state(c, '\u{ECA5}', tr("No widgets here", "Chưa có widget nào"), tr("Pick them in Settings → Widgets", "Chọn trong Cài đặt → Widget"), (x + w / 2.0, y + 120.0, w), a);
        return;
    }
    let y0 = y;
    let mut y = y;

    // ---- the computer: a tile for each load card that shows
    let th = 84.0;
    let s = v.stats.clone().unwrap_or_default();
    let all: [(usize, &str, String, String, Option<f32>); 4] = [
        (wd::CPU, "CPU", format!("{:.0}%", s.cpu * 100.0), String::new(), None),
        (wd::RAM, "RAM", format!("{:.0}%", s.ram * 100.0), format!("{:.1}/{:.0} GB", s.ram_used as f64 / 1e9, s.ram_total as f64 / 1e9), Some(s.ram)),
        (wd::GPU, "GPU", s.gpu.map_or("–".into(), |g| format!("{:.0}%", g * 100.0)), String::new(), s.gpu.or(Some(0.0))),
        (wd::NET, tr("Network", "Mạng"), format!("↓{}", wd::speed(s.down)), format!("↑{}", wd::speed(s.up)), None),
    ];
    let tiles: Vec<_> = all.iter().filter(|t| v.shows(t.0)).collect();
    let tw = (w - (tiles.len().max(1) - 1) as f32 * gap) / tiles.len().max(1) as f32;
    for (k, (item, label, big, small, bar)) in tiles.iter().enumerate() {
        let tx = x + k as f32 * (tw + gap);
        let col = COLORS[*item];
        plate(c, tx, y, tw, th);
        c.text(label, tx + 10.0, y + 15.0, 11.0, 0.0, 0.5, col, a);
        pin_chip(c, cx, *item, v.pins[*item], tx + tw - 7.0, y + 15.0, a, hits);
        let big_px = if c.text_width(big, 19.0) > tw - 16.0 { 15.0 } else { 19.0 };
        c.text(big, tx + 10.0, y + 42.0, big_px, 0.0, 0.5, WHITE, a);
        let by = y + th - 18.0;
        if *item == wd::CPU {
            // the last readings as little columns, the newest on the right and brightest
            let n = 12usize;
            let hist = &s.cpu_hist;
            let cw = (tw - 20.0) / n as f32;
            for i in 0..n {
                let v = hist.len().checked_sub(n - i).and_then(|j| hist.get(j)).copied();
                let bx = tx + 10.0 + i as f32 * cw;
                let bh = v.map_or(2.5, |v| (2.5 + 18.0 * v).min(20.5));
                let k = 0.35 + 0.65 * i as f32 / (n - 1) as f32;
                c.rrect(bx + 0.8, by + 9.0 - bh, cw - 1.6, bh, (cw - 1.6) / 2.0, if v.is_some() { col } else { WHITE }, a * if v.is_some() { k } else { 0.1 });
            }
        } else if let Some(k) = bar {
            if !small.is_empty() {
                c.text(small, tx + 10.0, by - 6.0, 9.5, 0.0, 0.5, WHITE, a * 0.5);
            }
            // a segmented meter: the lit part brightens toward its end
            let n = 8usize;
            let sw = (tw - 20.0) / n as f32;
            let lit = (k.clamp(0.0, 1.0) * n as f32).round() as usize;
            for i in 0..n {
                let on = i < lit;
                let al = if on { 0.45 + 0.55 * (i + 1) as f32 / lit.max(1) as f32 } else { 0.12 };
                c.rrect(tx + 10.0 + i as f32 * sw + 0.8, by + 3.0, sw - 1.6, 6.0, 3.0, if on { col } else { WHITE }, a * al);
            }
        } else {
            c.text(small, tx + 10.0, by + 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
        }
    }

    if !tiles.is_empty() {
        y += th + gap;
    }

    // ---- the countdown and the world clock, side by side (or one of them, the whole row)
    let ry = y;
    let rh = 100.0;
    let (sc, sk) = (v.shows(wd::COUNT), v.shows(wd::CLOCK));
    let hw = if sc && sk { (w - gap) / 2.0 } else { w };
    let mut menu = None;
    if sc {
    plate(c, x, ry, hw, rh);
    let col = COLORS[wd::COUNT];
    ic(c, wd::IC_CAL, "#", x + 17.0, ry + 15.0, 12.0, col, a);
    c.text(tr("Countdown", "Đếm ngược"), x + 30.0, ry + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::COUNT, v.pins[wd::COUNT], x + hw - 7.0, ry + 15.0, a, hits);
    let (name, date, left) = &v.count;
    edit_text(c, cx, 1, name, tr("Name it", "Đặt tên"), (x + 12.0, ry + 40.0, hw - 24.0), 13.0, 0.95, a, hits);
    let big = wd::days_text(*left, false);
    let big_px = if c.text_width(&big, 22.0) > hw - 24.0 { 16.0 } else { 22.0 };
    c.text(&big, x + 12.0, ry + 62.0, big_px, 0.0, 0.5, if *left >= 0 { WHITE } else { [170, 170, 170] }, a);
    edit_text(c, cx, 2, date, "dd/mm/yyyy", (x + 12.0, ry + 85.0, hw - 24.0), 11.0, 0.55, a, hits);
    }

    if sk {
    let cx0 = if sc { x + hw + gap } else { x };
    plate(c, cx0, ry, hw, rh);
    let col = COLORS[wd::CLOCK];
    ic(c, wd::IC_GLOBE, "@", cx0 + 17.0, ry + 15.0, 12.0, col, a);
    c.text(tr("World clock", "Giờ thế giới"), cx0 + 30.0, ry + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::CLOCK, v.pins[wd::CLOCK], cx0 + hw - 7.0, ry + 15.0, a, hits);
    let names: Vec<&str> = (0..wd::CITIES.len()).map(wd::city_name).collect();
    for (i, (city, t)) in v.cities.iter().enumerate() {
        let my = ry + 38.0 + i as f32 * 22.0;
        let id = 40 + i as u8;
        let hit = Hit::Set(Setting::Menu(id));
        let open = cx.menu == Some(id);
        let hov = if open { 1.0 } else { cx.hv(hit) };
        if hov > 0.0 {
            c.rrect(cx0 + 6.0, my - 11.0, hw - 12.0, 22.0, 7.0, WHITE, a * 0.07 * hov);
        }
        let label = c.fit(wd::city_name(*city), 11.5, hw - 80.0);
        c.text(&label, cx0 + 12.0, my, 11.5, 0.0, 0.5, WHITE, a * 0.75);
        if let Some((h, m, d)) = t {
            c.text(&format!("{h:02}:{m:02}"), cx0 + hw - 12.0, my, 13.5, 1.0, 0.5, WHITE, a);
            if *d != 0 {
                let tag = if *d > 0 { "+1" } else { "-1" };
                let tw = c.text_width(&format!("{h:02}:{m:02}"), 13.5);
                c.text(tag, cx0 + hw - 14.0 - tw - 3.0, my - 4.0, 8.5, 1.0, 0.5, col, a * 0.9);
            }
        }
        hits.add(cx0 + 6.0, my - 11.0, hw - 12.0, 22.0, hit);
        if open {
            let items: Vec<(String, Setting, bool)> = names.iter().enumerate().map(|(k, n)| (n.to_string(), Setting::WCity(i, k), true)).collect();
            menu = Some(Menu { right: cx0 + hw - 6.0, top: my + 13.0, row_top: my - 13.0, items, chosen: Setting::WCity(i, *city) });
        }
    }
    }
    if sc || sk {
        y += rh + gap;
    }

    // ---- the note, and the Bluetooth devices' batteries beside it
    let ny = y;
    let nh = 58.0;
    let (sn, sb) = (v.shows(wd::NOTE), v.shows(wd::BT));
    let nw = if sn && sb { ((w - gap) * 0.56).round() } else { w };
    if sn {
    plate(c, x, ny, nw, nh);
    let col = COLORS[wd::NOTE];
    ic(c, wd::IC_NOTE, "N", x + 17.0, ny + 15.0, 12.0, col, a);
    c.text(tr("Note", "Ghi chú"), x + 30.0, ny + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::NOTE, v.pins[wd::NOTE], x + nw - 7.0, ny + 15.0, a, hits);
    edit_text(c, cx, 0, &v.note, tr("Click to write a note", "Bấm để ghi điều cần nhớ"), (x + 12.0, ny + 39.0, nw - 24.0), 13.0, 0.9, a, hits);
    }

    if sb {
    let (dx, dw) = if sn { (x + nw + gap, w - nw - gap) } else { (x, w) };
    plate(c, dx, ny, dw, nh);
    let col = COLORS[wd::BT];
    ic(c, wd::IC_BT, "B", dx + 17.0, ny + 15.0, 12.0, col, a);
    c.text(tr("Devices", "Thiết bị"), dx + 30.0, ny + 15.0, 11.0, 0.0, 0.5, col, a);
    pin_chip(c, cx, wd::BT, v.pins[wd::BT], dx + dw - 7.0, ny + 15.0, a, hits);
    if v.devices.is_empty() {
        let t = c.fit(tr("No Bluetooth battery", "Chưa có pin Bluetooth"), 11.0, dw - 24.0);
        c.text(&t, dx + 12.0, ny + 39.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    }
    for (i, (name, level)) in v.devices.iter().take(2).enumerate() {
        let my = ny + 33.0 + i as f32 * 17.0;
        ic(c, wd::device_icon(name), "B", dx + 19.0, my, 12.0, WHITE, a * 0.9);
        let pct = format!("{level}%");
        let pw = c.text_width(&pct, 12.0);
        let n = c.fit(name, 11.0, dw - 44.0 - pw - 8.0);
        c.text(&n, dx + 32.0, my, 11.0, 0.0, 0.5, WHITE, a * 0.7);
        c.text(&pct, dx + dw - 12.0, my, 12.0, 1.0, 0.5, if *level <= 20 { RED } else { WHITE }, a);
    }
    }

    if let Some(m) = menu {
        draw_menu(c, cx, &m, (y0 - 40.0, y0 + 340.0), a, hits);
    }
}

/// Some card of page `p` shows.
fn page_shows(v: &WidgetView, p: usize) -> bool {
    crate::widgets::PAGES[p].iter().any(|c| v.shows(*c))
}

/// A widget card's head: icon and name in its color (pin chip drawn by the caller).
fn widget_head(c: &mut Canvas, icon: char, name: &str, col: Rgb, (x, y): (f32, f32), a: f32) {
    ic(c, icon, "*", x + 17.0, y + 15.0, 12.0, col, a);
    c.text(name, x + 30.0, y + 15.0, 11.0, 0.0, 0.5, col, a);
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

/// Page 2: stopwatch, water, drives, battery and uptime, day / year progress, local address.
fn widget_tools(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let (cw, ch) = ((w - gap) / 2.0, 86.0);
    let cell = |col: usize, row: usize| (x + col as f32 * (cw + gap), y + row as f32 * (ch + gap));
    let plate = |c: &mut Canvas, (px, py): (f32, f32)| c.rrect(px, py, cw, ch, 14.0, WHITE, a * 0.06);

    // the tools that are on fill the grid in order
    let mut k = 0;
    for (tool, card) in wd::TOOL_CARDS.iter().enumerate() {
        if !v.shows(*card) {
            continue;
        }
        let p = cell(k % 2, k / 2);
        k += 1;
        match tool {
            0 => {
                // the stopwatch: the time, start / pause and reset
                plate(c, p);
                let col = COLORS[wd::WATCH];
                widget_head(c, wd::IC_WATCH, tr("Stopwatch", "Bấm giờ"), col, p, a);
                pin_chip(c, cx, wd::WATCH, v.pins[wd::WATCH], p.0 + cw - 7.0, p.1 + 15.0, a, hits);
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
                plate(c, p);
                let col = COLORS[wd::WATER];
                widget_head(c, wd::IC_WATER, tr("Water", "Uống nước"), col, p, a);
                pin_chip(c, cx, wd::WATER, v.pins[wd::WATER], p.0 + cw - 7.0, p.1 + 15.0, a, hits);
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
                plate(c, p);
                let col = [150, 160, 255];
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
                plate(c, p);
                let col = GREEN;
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
                plate(c, p);
                let col = [255, 150, 90];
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
                plate(c, p);
                let col = [120, 200, 255];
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
                    hits.add(p.0, p.1, cw, ch, Hit::WCopyIp);
                }
            }
        }
    }
    if k == 0 {
        c.text(tr("All tools are off: turn them on with the gear", "Đã ẩn hết tiện ích: bật lại ở nút bánh răng"), x + w / 2.0, y + 40.0, 12.0, 0.5, 0.5, WHITE, a * 0.45);
    }
}

/// Page 3: Claude Code's tokens (the 5-hour window and the week), Codex's limits, the ping, and
/// the lunar date.
fn widget_ai(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::ai::{clock_text, tokens_text, until_text, unix_now};
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32| c.rrect(px, py, pw, ph, 14.0, WHITE, a * 0.06);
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
    plate(c, x, y, w, ch);
    let col = COLORS[wd::CLAUDE];
    widget_head(c, wd::IC_AI, "Claude Code", col, (x, y), a);
    pin_chip(c, cx, wd::CLAUDE, v.pins[wd::CLAUDE], x + w - 7.0, y + 15.0, a, hits);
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
                let k = (now - cl.block_start) as f32 / (end - cl.block_start).max(1) as f32;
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
            let bh = if *n == 0 { 3.0 } else { (3.0 + (base - top - 3.0) * *n as f32 / max).min(base - top) };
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
        plate(c, x, ry, hw, rh);
        let col = COLORS[wd::CODEX];
        widget_head(c, wd::IC_CODE, "Codex", col, (x, ry), a);
        pin_chip(c, cx, wd::CODEX, v.pins[wd::CODEX], x + hw - 7.0, ry + 15.0, a, hits);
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
            seg_bar(c, (x + 12.0, my + 8.0, hw - 24.0), k, 12, if k >= 0.9 { RED } else { col }, a);
        }
    }

    // the ping takes the whole row when Codex is not on this computer
    if show_ping {
    let (px0, pw) = if show_codex { (x + hw + gap, hw) } else { (x, w) };
    plate(c, px0, ry, pw, rh);
    let col = COLORS[wd::PING];
    widget_head(c, wd::IC_PING, "Ping", col, (px0, ry), a);
    pin_chip(c, cx, wd::PING, v.pins[wd::PING], px0 + pw - 7.0, ry + 15.0, a, hits);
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
    plate(c, x, ly, w, lh);
    let col = [255, 205, 110];
    widget_head(c, wd::IC_MOON, tr("Lunar calendar", "Âm lịch"), col, (x, ly), a);
    pin_chip(c, cx, wd::LUNAR, v.pins[wd::LUNAR], x + w - 7.0, ly + 15.0, a, hits);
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
fn widget_today(c: &mut Canvas, cx: &Ctx, v: &WidgetView, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::widgets::{self as wd, COLORS};
    let gap = 8.0;
    let plate = |c: &mut Canvas, px: f32, py: f32, pw: f32, ph: f32| c.rrect(px, py, pw, ph, 14.0, WHITE, a * 0.06);
    let mut y = y;
    let (yy, mm, dd, wday) = cx.info.ymd;

    // ---- the week: Monday to Sunday, today lit
    if v.shows(wd::WEEK) {
        let h = 112.0;
        plate(c, x, y, w, h);
        let col = COLORS[wd::WEEK];
        widget_head(c, wd::IC_WEEK, &format!("{} {}", tr("Week", "Tuần"), v.week), col, (x, y), a);
        pin_chip(c, cx, wd::WEEK, v.pins[wd::WEEK], x + w - 7.0, y + 15.0, a, hits);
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
    let h = 108.0;
    if sm {
        plate(c, x, y, hw, h);
        let col = COLORS[wd::MOON];
        widget_head(c, wd::IC_MOON, tr("Moon", "Mặt trăng"), col, (x, y), a);
        pin_chip(c, cx, wd::MOON, v.pins[wd::MOON], x + hw - 7.0, y + 15.0, a, hits);
        let (ph, lit) = v.moon;
        wd::draw_moon(c, x + 36.0, y + 66.0, 22.0, ph, a);
        let tx = x + 70.0;
        let name = c.fit(wd::moon_name(ph), 13.0, hw - 82.0);
        c.text(&name, tx, y + 56.0, 13.0, 0.0, 0.5, WHITE, a);
        c.text(&format!("{} {:.0}%", tr("lit", "sáng"), lit * 100.0), tx, y + 76.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        // days to the next full moon
        let to_full = ((0.5 - ph).rem_euclid(1.0) * 29.53).round() as i64;
        let t = if to_full == 0 || to_full >= 29 { tr("Full tonight", "Rằm đêm nay").to_string() } else { format!("{} {to_full} {}", tr("Full in", "Tròn sau"), tr("d", "ngày")) };
        let t = c.fit(&t, 10.5, hw - 82.0);
        c.text(&t, tx, y + 94.0, 10.5, 0.0, 0.5, col, a * 0.8);
    }
    if sb {
        let bx = if sm { x + hw + gap } else { x };
        plate(c, bx, y, hw, h);
        let col = COLORS[wd::BATTERY];
        widget_head(c, wd::IC_BATT, tr("Battery", "Pin"), col, (bx, y), a);
        pin_chip(c, cx, wd::BATTERY, v.pins[wd::BATTERY], bx + hw - 7.0, y + 15.0, a, hits);
        match v.battery {
            Some((p, charging)) => {
                let k = p as f32 / 100.0;
                let rc = if p <= 20 && !charging { RED } else { col };
                let (rx, ry) = (bx + 38.0, y + 66.0);
                c.ring(rx, ry, 22.0, 4.5, rc, a * 0.2, 1.0);
                c.ring(rx, ry, 22.0, 4.5, rc, a, k.clamp(0.02, 1.0));
                ic(c, wd::battery_icon(p, charging), "%", rx, ry, 14.0, WHITE, a * 0.9);
                c.text(&format!("{p}%"), bx + 72.0, y + 58.0, 20.0, 0.0, 0.5, WHITE, a);
                let st = if charging { tr("Charging", "Đang sạc") } else { tr("On battery", "Đang dùng pin") };
                c.text(st, bx + 72.0, y + 82.0, 11.0, 0.0, 0.5, if charging { col } else { WHITE }, a * if charging { 0.9 } else { 0.55 });
            }
            None => {
                let t = c.fit(tr("This computer has no battery", "Máy này không có pin"), 11.0, hw - 24.0);
                c.text(&t, bx + 12.0, y + 60.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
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
