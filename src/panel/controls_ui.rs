//! The Controls tab: sliders, tiles, the per-app mixer and the output devices.

use super::*;

pub(super) fn slider(c: &mut Canvas, cx: &Ctx, x: f32, y: f32, w: f32, v: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let v = level(mkey("slider", hit), v.clamp(0.0, 1.0));
    if BUTTONS.with(|b| b.get()) {
        // the settings window: a thin track, the part up to the knob in the accent, a round knob
        let accent = crate::theme::BASE_ACCENT;
        let v = v.clamp(0.0, 1.0);
        c.rrect(x, y - 2.0, w, 4.0, 2.0, WHITE, a * 0.22);
        c.rrect(x, y - 2.0, (w * v).max(4.0), 4.0, 2.0, accent, a);
        let kx = x + w * v;
        c.circle(kx, y, 10.0, [40, 40, 46], a);
        c.circle(kx, y, 10.0, WHITE, a * 0.10);
        c.circle(kx, y, mix(5.0, 6.5, hov), accent, a);
        hits.add(x - 6.0, y - 14.0, w + 12.0, 28.0, hit);
        return;
    }
    let th = mix(5.0, 7.0, hov);
    c.rrect(x, y - th / 2.0, w, th, th / 2.0, WHITE, a * mix(0.15, 0.2, hov));
    if v > 0.0 {
        c.rrect(x, y - th / 2.0, (w * v).max(th), th, th / 2.0, WHITE, a * 0.9);
    }
    // the knob comes out under the cursor
    if hov > 0.0 {
        c.circle(x + (w * v).clamp(6.0, w - 6.0), y, 7.0 * hov, WHITE, a);
    }
    hits.add(x - 6.0, y - 14.0, w + 12.0, 28.0, hit);
}

pub(super) fn pct(v: f32) -> String {
    format!("{}%", (v * 100.0).round() as u32)
}

/// Number fields: a click on the value starts typing a number (Hit::WEdit with this id), Enter
/// keeps it (main.rs widget_save). Below 100 are the Widget tab's text fields.
pub const N_VOL: u8 = 100;
pub const N_BRIGHT: u8 = 101;
/// recording: the mic's and the computer sound's volume
pub const N_MIC: u8 = 102;
pub const N_SYS: u8 = 103;
pub const N_FROST: u8 = 104;
pub const N_SIZE: u8 = 105;
/// the timer's minutes, of a round and of the break
pub const N_FOCUS: u8 = 106;
pub const N_BREAK: u8 = 107;
pub const N_WATER: u8 = 108;
/// where the song is (m:ss)
pub const N_SEEK: u8 = 109;
/// the alarm's time (hh:mm)
pub const N_ALARM: u8 = 110;
/// minutes until the computer shuts down
pub const N_SHUTDOWN: u8 = 111;
/// the settings panel's size, %
pub const N_SETSIZE: u8 = 112;
/// the frosted glass's strength, %
pub const N_GLASS: u8 = 113;
/// The − / + steps of the shutdown timer, minutes (0: off).
pub const SHUTDOWN_MIN: [u32; 8] = [0, 15, 30, 45, 60, 90, 120, 180];

thread_local! {
    /// What each number field showed when last drawn: the wheel steps from there.
    static SHOWN_NUMBERS: std::cell::RefCell<std::collections::HashMap<u8, String>> = Default::default();
    /// The − / + of each number row when last drawn: the wheel does the same.
    static ROW_STEPS: std::cell::RefCell<std::collections::HashMap<u8, (Option<Setting>, Option<Setting>)>> = Default::default();
    /// The − / + last clicked (row, which, the click): it bumps though it now sets the next step.
    static STEP_HIT: std::cell::Cell<Option<(u8, bool, Hit)>> = const { std::cell::Cell::new(None) };
}

/// The text number field `id` showed when last drawn.
pub fn shown_number(id: u8) -> Option<String> {
    SHOWN_NUMBERS.with(|m| m.borrow().get(&id).cloned())
}

/// What the − (`up` false) or + button beside number field `id` does, if it is a row with them.
pub fn row_step(id: u8, up: bool) -> Option<Option<Setting>> {
    ROW_STEPS.with(|m| m.borrow().get(&id).map(|s| if up { s.1 } else { s.0 }))
}

/// A value that can be clicked and typed over: `text` with its anchor at `ax` (0 left .. 1 right
/// edge of the text), vertically centered on `mid`. While typing, the typed digits and a caret.
pub(crate) fn num_field(c: &mut Canvas, cx: &Ctx, id: u8, text: &str, (ax, mid): (f32, f32), align: f32, px: f32, a_text: f32, a: f32, hits: &mut Hits) {
    SHOWN_NUMBERS.with(|m| {
        m.borrow_mut().insert(id, text.to_string());
    });
    let typed = cx.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.as_str());
    // edit_text fits the text into w - 4: leave that room so the value is never cut to "23:…"
    let w = (c.text_width(text, px) + 6.0).max(typed.map_or(0.0, |t| (c.text_width(t, px) + 8.0).max(34.0)));
    widget::edit_text(c, cx, id, text, text, (ax - w * align, mid, w), px, a_text, a, hits);
}

/// A row with a number: its label, then − value +. The buttons step to `dec` / `inc` (None: at the
/// end, shown dim); the value can be clicked and typed (field `id`).
pub(super) fn num_row(c: &mut Canvas, cx: &Ctx, label: &str, (x, ry, w): (f32, f32, f32), id: u8, text: &str, dec: Option<Setting>, inc: Option<Setting>, a: f32, hits: &mut Hits) {
    if let Some(set)=dec.or(inc) {
        hits.add(x,ry,w-132.,ROW_H,Hit::Hint(set));
    }
    let before = ROW_STEPS.with(|m| m.borrow_mut().insert(id, (dec, inc))).unwrap_or((None, None));
    row_label(c, label, x, ry, a);
    let right = x + w - IN + 6.0;
    let mid = ry + ROW_H / 2.0;
    let (plus_x, minus_x) = (right - 11.0, right - 11.0 - 76.0);
    for (bx, up, set) in [(minus_x, false, dec), (plus_x, true, inc)] {
        let lit = set.map_or(0.0, |s| cx.hv(Hit::Set(s)));
        // a click steps the value, so the button now sets the next step: the one clicked was
        // what it set before
        let was = if up { before.1 } else { before.0 };
        if let (Some(w), Some((ph, _))) = (was, cx.pressed) {
            if ph == Hit::Set(w) {
                STEP_HIT.with(|s| s.set(Some((id, up, ph))));
            }
        }
        let k = match (STEP_HIT.with(|s| s.get()), cx.pressed) {
            (Some((i, u, h)), Some((ph, _))) if i == id && u == up && h == ph => bump(cx, ph),
            _ => set.map_or(1.0, |s| bump(cx, Hit::Set(s))),
        };
        c.circle(bx, mid, 11.0 * k, WHITE, a * if set.is_some() { mix(0.10, 0.20, lit) } else { 0.04 });
        c.text(if up { "+" } else { "\u{2212}" }, bx, mid - 0.5, 14.0 * k, 0.5, 0.5, WHITE, a * if set.is_some() { 0.9 } else { 0.3 });
        if let Some(s) = set {
            hits.add(bx - 14.0, ry, 28.0, ROW_H, Hit::Set(s));
        }
    }
    num_field(c, cx, id, text, ((minus_x + plus_x) / 2.0, mid), 0.5, 12.5, 0.9, a, hits);
}

/// The steps of a − / + row: the nearest preset below and above `now`.
pub fn steps(now: u32, presets: &[u32]) -> (Option<u32>, Option<u32>) {
    (presets.iter().rev().find(|&&p| p < now).copied(), presets.iter().find(|&&p| p > now).copied())
}

/// One tile of the Controls tab: what it does, its icon, name, a state line, lit, its color.
pub(super) struct Tile {
    hit: Hit,
    icon: char,
    fb: &'static str,
    name: String,
    sub: Option<String>,
    on: bool,
    col: Rgb,
    dim: bool,
}

pub(super) fn on_off(on: bool) -> String {
    if on { tr("On", "Bật") } else { tr("Off", "Tắt") }.into()
}

pub(super) fn controls_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if arranging() > 0 {
        return arrange::sheet(c, cx, (x, y, w, h), a, hits);
    }
    // at the foot, clear of the power modes
    arrange::way_in(c, cx, x + w, y + h - 22.0, a, hits);
    let muted = cx.audio.muted;
    let mic_muted = cx.audio.mic_muted;
    let clock = |s: u64| format!("{}:{:02}", s / 60, s % 60);
    let (wifi, bt) = cx.radios;
    let radio = |v: Option<bool>| v.map_or_else(|| tr("None", "Không có").to_string(), on_off);
    let usb = crate::drives::usb();
    // by keys::CONTROLS id; volume and brightness (0, 1) are the two sliders
    let tiles: [Option<Tile>; crate::keys::CONTROLS] = [
        None,
        None,
        Some(Tile {
            hit: Hit::MicMute,
            icon: if mic_muted == Some(true) { IC_MIC_OFF } else { IC_MIC },
            fb: "M",
            name: "Mic".into(),
            sub: Some(match mic_muted {
                None => tr("None", "Không có").into(),
                Some(true) => tr("Muted", "Đang tắt").into(),
                Some(false) => tr("On", "Đang bật").into(),
            }),
            on: mic_muted == Some(true),
            col: RED,
            dim: mic_muted.is_none(),
        }),
        Some(Tile { hit: Hit::Dark, icon: IC_MOON, fb: "D", name: tr("Dark mode", "Chế độ tối").into(), sub: Some(on_off(cx.dark)), on: cx.dark, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Shot, icon: IC_CAMERA, fb: "S", name: tr("Screenshot", "Chụp").into(), sub: None, on: false, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Record, icon: IC_RECORD, fb: "R", name: tr("Record", "Quay").into(), sub: cx.rec.0.map(clock), on: cx.rec.0.is_some(), col: RED, dim: false }),
        Some(Tile {
            hit: Hit::Dock,
            icon: IC_TASKBAR,
            fb: "T",
            name: if cx.taskbar { tr("Top edge", "Mép trên") } else { "Taskbar" }.into(),
            sub: None,
            on: false,
            col: GREEN,
            dim: false,
        }),
        Some(Tile {
            hit: Hit::Timer,
            icon: IC_TIMER,
            fb: "P",
            name: tr("Timer", "Hẹn giờ").into(),
            sub: cx.timer.map(|(s, _)| crate::mmss(s as f64)),
            on: cx.timer.is_some(),
            col: if cx.timer.is_some_and(|t| !t.1) { GREEN } else { [255, 159, 10] },
            dim: false,
        }),
        Some(Tile { hit: Hit::Ocr, icon: IC_OCR, fb: "A", name: tr("Copy text", "Copy chữ").into(), sub: None, on: false, col: GREEN, dim: false }),
        Some(Tile { hit: Hit::Voice, icon: IC_MIC, fb: "W", name: tr("Voice note", "Ghi âm").into(), sub: cx.voice.map(clock), on: cx.voice.is_some(), col: RED, dim: false }),
        Some(Tile { hit: Hit::Radio(true), icon: IC_WIFI, fb: "W", name: "Wi-Fi".into(), sub: Some(radio(wifi)), on: wifi == Some(true), col: [10, 132, 255], dim: wifi.is_none() }),
        Some(Tile { hit: Hit::Radio(false), icon: IC_BT, fb: "B", name: "Bluetooth".into(), sub: Some(radio(bt)), on: bt == Some(true), col: [10, 132, 255], dim: bt.is_none() }),
        Some(Tile { hit: Hit::Mixer, icon: IC_EQ, fb: "E", name: tr("Sound", "Âm thanh").into(), sub: Some(tr("Apps, output", "Từng app, loa").into()), on: false, col: GREEN, dim: false }),
        Some(Tile {
            hit: Hit::OffTile,
            icon: IC_POWER,
            fb: "O",
            name: tr("Shut down", "Tắt máy").into(),
            sub: Some(match (cx.shutdown_left, cx.music_left) {
                (Some(m), _) => left_text(m),
                (None, Some(m)) => format!("{} {}", tr("Music", "Nhạc"), left_text(m)),
                (None, None) => tr("Set a time", "Hẹn giờ").into(),
            }),
            on: cx.shutdown_left.is_some() || cx.music_left.is_some(),
            col: RED,
            dim: false,
        }),
        Some(Tile {
            hit: Hit::Awake,
            icon: crate::IC_AWAKE,
            fb: "K",
            name: tr("No sleep", "Không ngủ").into(),
            sub: Some(match cx.awake {
                None => on_off(false),
                Some(0) => tr("Until turned off", "Đến khi tắt").into(),
                Some(m) => left_text(m),
            }),
            on: cx.awake.is_some(),
            col: [255, 159, 10],
            dim: false,
        }),
        Some(Tile {
            hit: Hit::EjectUsb,
            icon: crate::IC_USB,
            fb: "U",
            name: tr("Eject USB", "Rút USB").into(),
            sub: Some(match usb.as_slice() {
                [] => tr("None", "Không có").into(),
                [one] => one.1.clone(),
                more => format!("{} {}", more.len(), tr("drives", "ổ")),
            }),
            on: false,
            col: GREEN,
            dim: usb.is_empty(),
        }),
        Some(Tile {
            hit: Hit::OnTop,
            icon: IC_PIN,
            fb: "G",
            name: tr("On top", "Ghim app").into(),
            sub: Some(cx.front.as_ref().map_or_else(|| tr("None", "Không có").into(), |f| f.0.clone())),
            on: cx.front.as_ref().is_some_and(|f| f.1),
            col: [94, 92, 230],
            dim: cx.front.is_none(),
        }),
    ];
    let (order, hidden, _) = cx.ctrls;
    let shown: Vec<u8> = order.iter().copied().filter(|id| hidden & (1 << id) == 0).collect();
    if shown.is_empty() {
        let t = tr("Every button is hidden: bring them back below", "Mọi nút đang ẩn: bật lại ở nút bên dưới");
        c.text(t, x + w / 2.0, y + 60.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
        return;
    }
    // the power mode along the bottom, when Windows offers it
    let pm_h = 30.0;
    let body = if cx.power.is_some() { h - pm_h - 22.0 } else { h - 4.0 }.min(206.0);

    // like a phone's control center: tall sliders on the left, tiles on the right
    let sliders: Vec<u8> = shown.iter().copied().filter(|id| *id < 2).collect();
    let (sw, sg) = (54.0, 8.0);
    let mut lx = x;
    for id in &sliders {
        let (pa, dy) = pop(cx, sliders.iter().position(|s| s == id).unwrap_or(0));
        let (y, a) = (y + dy, a * pa);
        if *id == 0 {
            let v = if muted { 0.0 } else { cx.volume };
            let label = if muted { tr("Mute", "Tắt").to_string() } else { pct(cx.volume) };
            tall_slider(c, cx, (lx, y, sw, body), Some(v), if muted { IC_MUTE } else { IC_VOL }, "V", &label, Hit::Volume, N_VOL, a, hits);
            // the speaker at the bottom mutes
            hits.add(lx, y + body - 34.0, sw, 34.0, Hit::VolumeMute);
        } else {
            tall_slider(c, cx, (lx, y, sw, body), cx.bright, IC_SUN, "B", &cx.bright.map(pct).unwrap_or_else(|| "–".into()), Hit::Bright, N_BRIGHT, a, hits);
        }
        lx += sw + sg;
    }
    let tx0 = if sliders.is_empty() { x } else { lx + 2.0 };
    let tw_all = x + w - tx0;
    if crate::mixer::shown() {
        mixer_list(c, cx, (tx0, y, tw_all, body), a, hits);
        return power_row(c, cx, (x, y + body + 22.0, w, pm_h), a, hits);
    }
    if OFF_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
        off_page(c, cx, (tx0, y, tw_all, body), a, hits);
        return power_row(c, cx, (x, y + body + 22.0, w, pm_h), a, hits);
    }
    let rest: Vec<&Tile> = shown.iter().filter_map(|id| tiles[*id as usize].as_ref()).collect();
    let cols = if tw_all > 250.0 { 3 } else { 2 };
    let rows = rest.len().div_ceil(cols).max(1);
    let tg = 6.0;
    let th = ((body - tg * (rows as f32 - 1.0)) / rows as f32).min(54.0);
    let tw = (tw_all - tg * (cols as f32 - 1.0)) / cols as f32;
    for (i, t) in rest.iter().enumerate() {
        let (pa, dy) = pop(cx, sliders.len() + i);
        let a = a * pa;
        let (bx, by) = (tx0 + (i % cols) as f32 * (tw + tg), y + dy + (i / cols) as f32 * (th + tg));
        let hov = cx.hv(t.hit);
        let tint = t.col;
        // lit: tinted glass and a filled circle; off: plain glass
        if t.on {
            c.rrect(bx, by, tw, th, 13.0, tint, a * 0.30);
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * 0.05 * hov);
        } else {
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * mix(0.07, 0.13, hov));
        }
        // just clicked: a flash over it and a ring spreading off its edge, the icon bumps
        let (fl, ring, ra) = flash(cx, t.hit);
        if ra > 0.0 {
            if let Some(p) = draw::rrect_path(bx - ring / 2.0, by - ring / 2.0, tw + ring, th + ring, 13.0 + ring / 2.0) {
                c.stroke(&p, ring, WHITE, a * ra);
            }
        }
        if fl > 0.0 {
            c.rrect(bx, by, tw, th, 13.0, WHITE, a * fl);
        }
        let r = (th * 0.30).clamp(9.0, 14.0);
        let (icx, icy) = (bx + 8.0 + r, by + th / 2.0);
        let r0 = r;
        let r = r * bump(cx, t.hit);
        c.circle(icx, icy, r, if t.on { tint } else { WHITE }, a * if t.on { 1.0 } else { 0.10 });
        let dim = if t.dim { 0.4 } else { 1.0 };
        if t.hit == Hit::Dock {
            dock_icon(c, icx, icy, !cx.taskbar, a);
        } else {
            let fg = if t.on { [255, 255, 254] } else if matches!(t.hit, Hit::Record | Hit::Voice) { RED } else { WHITE };
            ic(c, t.icon, t.fb, icx, icy, r * 1.05, fg, a * dim);
        }
        let r = r0;
        let (nx, room) = (icx + r + 7.0, bx + tw - (icx + r + 7.0) - 6.0);
        let name = c.fit(&t.name, 11.5, room);
        match t.sub.as_ref().filter(|_| th >= 36.0) {
            Some(sub) => {
                home::bold(c, &name, nx, icy - 7.0, 11.5, 0.0, 0.5, WHITE, a * dim);
                let sub = c.fit(sub, 10.0, room);
                c.text(&sub, nx, icy + 8.0, 10.0, 0.0, 0.5, WHITE, a * 0.6 * dim);
            }
            None => home::bold(c, &name, nx, icy, 11.5, 0.0, 0.5, WHITE, a * dim),
        }
        hits.add(bx, by, tw, th, t.hit);
        // the Wi-Fi's own QR code, on the end of its button
        if t.hit == Hit::Radio(true) && t.on {
            let (qx, r) = (bx + tw - 15.0, 11.0);
            c.circle(qx, icy, r, WHITE, a * mix(0.10, 0.28, cx.hv(Hit::WifiQr)));
            ic(c, crate::IC_QR, "Q", qx, icy, 11.0, WHITE, a * 0.9);
            hits.add(qx - 15.0, by, 30.0, th, Hit::WifiQr);
        }
    }

    power_row(c, cx, (x, y + body + 22.0, w, pm_h), a, hits);
}

/// The timed shutdown takes the buttons' place (its tile opens it, leaving the tab closes it).
pub static OFF_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// ... and there, only the music is to stop, not the computer.
pub static OFF_MUSIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The clock time offered for it, minutes from midnight.
pub fn off_clock() -> u32 {
    crate::reg::get_dword(crate::reg::SETTINGS, "ShutdownClock").unwrap_or(23 * 60) % (24 * 60)
}

/// "in 45 min", "in 1 h 05": the wait before the shutdown.
fn left_text(min: u32) -> String {
    let t = if min < 60 { format!("{min} {}", tr("min", "phút")) } else { format!("{} {} {:02}", min / 60, tr("h", "giờ"), min % 60) };
    format!("{} {t}", tr("in", "còn"))
}

/// Shut the computer down (or stop the music) after a while or at a clock time, or call that off.
fn off_page(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let music = OFF_MUSIC.load(std::sync::atomic::Ordering::Relaxed);
    let back = Hit::OffTile;
    c.rrect(x, y, 26.0, 26.0, 9.0, WHITE, a * mix(0.0, 0.08, cx.hv(back)));
    ic(c, IC_BACK, "<", x + 13.0, y + 13.0, 11.0, WHITE, a * 0.85);
    hits.add(x, y, 28.0, 26.0, back);
    // which of the two
    let (kx, kw) = (x + 30.0, (w - 30.0) / 2.0);
    c.rrect(kx, y, kw * 2.0, 26.0, 13.0, WHITE, a * 0.07);
    let (pos, lit) = pill(mkey("off", 0), Some(music as usize));
    c.rrect(kx + kw * pos + 2.0, y + 2.0, kw - 4.0, 22.0, 11.0, WHITE, a * 0.2 * lit);
    for (i, t) in [tr("Shut down", "Tắt máy"), tr("Stop music", "Dừng nhạc")].into_iter().enumerate() {
        let hit = Hit::OffKind(i == 1);
        home::bold(c, t, kx + kw * (i as f32 + 0.5), y + 13.0, 12.0, 0.5, 0.5, WHITE, a * if music == (i == 1) { 1.0 } else { mix(0.55, 0.85, cx.hv(hit)) });
        hits.add(kx + kw * i as f32, y, kw, 26.0, hit);
    }
    let button = |c: &mut Canvas, hits: &mut Hits, (bx, by, bw): (f32, f32, f32), t: &str, col: Option<Rgb>, hit: Hit| {
        c.rrect(bx, by, bw, 30.0, 10.0, col.unwrap_or(WHITE), a * if col.is_some() { mix(0.85, 1.0, cx.hv(hit)) } else { mix(0.08, 0.16, cx.hv(hit)) });
        home::bold(c, t, bx + bw / 2.0, by + 15.0, 11.5, 0.5, 0.5, WHITE, a);
        hits.add(bx, by, bw, 30.0, hit);
    };
    // after so long
    let choices = [(15, "15'"), (30, "30'"), (45, "45'"), (60, tr("1 h", "1 giờ")), (120, tr("2 h", "2 giờ")), (180, tr("3 h", "3 giờ"))];
    c.text(tr("After", "Sau"), x + 4.0, y + 40.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
    let bw = (w - 6.0 * 5.0) / 6.0;
    for (i, (m, t)) in choices.into_iter().enumerate() {
        button(c, hits, (x + i as f32 * (bw + 6.0), y + 50.0, bw), t, None, Hit::OffIn(m));
    }
    // or at a time
    c.text(tr("Or at", "Hoặc lúc"), x + 4.0, y + 96.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
    let (by, at) = (y + 106.0, off_clock());
    // (the compact panel has half the room)
    let (sw, tw, px) = if w > 230.0 { (34.0, 82.0, 19.0) } else { (26.0, 54.0, 16.0) };
    button(c, hits, (x, by, sw), "−", None, Hit::OffClock(false));
    c.text(&format!("{:02}:{:02}", at / 60, at % 60), x + sw + tw / 2.0, by + 15.0, px, 0.5, 0.5, WHITE, a);
    button(c, hits, (x + sw + tw, by, sw), "+", None, Hit::OffClock(true));
    let sx = sw * 2.0 + tw + 8.0;
    button(c, hits, (x + sx, by, w - sx), tr("Set", "Đặt"), Some([10, 132, 255]), Hit::OffSet);
    // what is set, and calling it off
    let by = y + h.min(190.0) - 32.0;
    match if music { cx.music_left } else { cx.shutdown_left } {
        Some(m) => {
            // (what it is for is lit above)
            let left = left_text(m);
            let left = left.chars().next().into_iter().flat_map(char::to_uppercase).chain(left.chars().skip(1)).collect::<String>();
            c.text(&c.fit(&left, 12.5, w - 76.0), x + 4.0, by + 15.0, 12.5, 0.0, 0.5, WHITE, a);
            button(c, hits, (x + w - 70.0, by, 70.0), tr("Call off", "Huỷ"), Some(RED), Hit::OffIn(0));
        }
        None => {
            let t = if music { tr("Pauses the music or video playing", "Tạm dừng nhạc, video đang phát") } else { tr("All apps get closed: save first", "App sẽ bị đóng, nhớ lưu trước") };
            let t = c.fit(t, 11.0, w - 8.0);
            c.text(&t, x + 4.0, by + 15.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
        }
    }
}

/// Each app that plays sound: its icon (a click mutes it), its name, a slider, how loud.
pub(super) fn mixer_list(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    // back to the buttons
    let back = Hit::Mixer;
    c.rrect(x, y, w, 26.0, 9.0, WHITE, a * mix(0.0, 0.08, cx.hv(back)));
    ic(c, IC_BACK, "<", x + 13.0, y + 13.0, 11.0, WHITE, a * 0.85);
    home::bold(c, if crate::mixer::picking() { tr("Play sound on", "Phát tiếng ra") } else { tr("Volume per app", "Âm lượng từng app") }, x + 27.0, y + 13.0, 12.5, 0.0, 0.5, WHITE, a);
    hits.add(x, y, w, 26.0, back);
    let devices = crate::mixer::devices();
    if crate::mixer::picking() {
        return output_list(c, cx, &devices, (x, y + 30.0, w, h - 30.0), a, hits);
    }
    let Some(apps) = crate::mixer::apps() else { return };
    // where it all comes out (a click lists the others)
    let mut above = 30.0;
    if let Some(d) = devices.iter().find(|d| d.on) {
        let (hit, py) = (Hit::Outputs, y + above);
        c.rrect(x, py, w, 28.0, 9.0, WHITE, a * mix(0.07, 0.13, cx.hv(hit)));
        ic(c, output_icon(&d.name), "V", x + 15.0, py + 14.0, 12.5, GREEN, a);
        let name = c.fit(&d.name, 11.5, w - 52.0);
        c.text(&name, x + 29.0, py + 14.0, 11.5, 0.0, 0.5, WHITE, a * 0.9);
        ic(c, IC_NEXT, ">", x + w - 12.0, py + 14.0, 9.0, WHITE, a * 0.6);
        hits.add(x, py, w, 28.0, hit);
        above += 32.0;
    }
    let (top, room) = (y + above, h - above);
    if apps.is_empty() {
        c.text(tr("No app is playing sound", "Chưa có app nào phát tiếng"), x + w / 2.0, top + room / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.55);
        return;
    }
    let fit = ((room / 34.0) as usize).max(1);
    let rh = room / fit as f32;
    let first = crate::mixer::first(apps.len(), fit);
    let bar = if apps.len() > fit { 10.0 } else { 0.0 };
    for (i, app) in apps.iter().skip(first).take(fit).enumerate() {
        let (pa, dy) = pop(cx, i);
        let a = a * pa;
        let mid = top + dy + rh * (i as f32 + 0.5);
        let (mute, vol) = (Hit::AppMute(app.id), Hit::AppVol(app.id));
        let quiet = app.muted || app.level <= 0.0;
        let k = if quiet { 0.4 } else { 1.0 };
        if cx.hv(mute) > 0.0 {
            c.rrect(x, mid - 15.0, 30.0, 30.0, 9.0, WHITE, a * 0.12 * cx.hv(mute));
        }
        let name = if app.name.is_empty() {
            c.rrect(x + 4.0, mid - 11.0, 22.0, 22.0, 6.0, [70, 99, 124], a * k);
            ic(c, IC_VOL, "V", x + 15.0, mid, 13.0, WHITE, a * k);
            tr("Windows sounds", "Âm thanh Windows")
        } else {
            hub::usage_badge(c, &app.name, x + 4.0, mid, a * k);
            &app.name
        };
        if app.muted {
            c.circle(x + 25.0, mid + 9.0, 7.5, RED, a);
            ic(c, IC_MUTE, "x", x + 25.0, mid + 9.0, 8.5, [255, 255, 254], a);
        }
        hits.add(x, mid - rh / 2.0, 32.0, rh, mute);
        let (lx, right) = (x + 38.0, x + w - bar - 2.0);
        let label = if app.muted { tr("Muted", "Tắt").to_string() } else { pct(app.level) };
        let shown = c.fit(name, 11.5, right - lx - 42.0);
        c.text(&shown, lx, mid - 7.0, 11.5, 0.0, 0.5, WHITE, a * if app.active || quiet { 0.95 } else { 0.7 });
        // a dot by the ones heard now
        if app.active && !quiet {
            c.circle(lx + c.text_width(&shown, 11.5) + 7.0, mid - 6.5, 2.2, GREEN, a);
        }
        c.text(&label, right, mid - 7.0, 11.0, 1.0, 0.5, WHITE, a * 0.7);
        let at = hits.0.len();
        slider(c, cx, lx, mid + 8.0, right - lx, if app.muted { 0.0 } else { app.level }, vol, a, hits);
        // within its own row, so the next row's slider is not caught
        if let Some(r) = hits.0.get_mut(at) {
            (r.y, r.h) = (mid - 4.0, rh / 2.0 + 4.0);
        }
    }
    scrollbar(c, (x + w - 2.0, top + 4.0, room - 8.0), first, fit, apps.len(), a);
}

/// A headset, or a speaker.
pub(super) fn output_icon(name: &str) -> char {
    let n = name.to_lowercase();
    if ["headphone", "headset", "earphone", "buds", "airpods", "tai nghe"].iter().any(|k| n.contains(k)) { IC_HEADSET } else { IC_VOL }
}

/// The devices sound can come out of; a click switches to one.
pub(super) fn output_list(c: &mut Canvas, cx: &Ctx, devices: &[crate::mixer::Device], (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let rh = 36.0;
    let fit = ((h / rh) as usize).max(1);
    let first = crate::mixer::first(devices.len(), fit);
    let bar = if devices.len() > fit { 10.0 } else { 0.0 };
    for (i, d) in devices.iter().skip(first).take(fit).enumerate() {
        let (pa, dy) = pop(cx, i);
        let (a, ry) = (a * pa, y + dy + i as f32 * rh);
        let hit = Hit::Output(d.id);
        c.rrect(x, ry, w - bar, rh - 4.0, 10.0, if d.on { GREEN } else { WHITE }, a * if d.on { 0.22 } else { mix(0.06, 0.13, cx.hv(hit)) });
        ic(c, output_icon(&d.name), "V", x + 17.0, ry + rh / 2.0 - 2.0, 13.5, if d.on { GREEN } else { WHITE }, a * 0.9);
        // "Headphones (WH-1000XM4)": what it is, then which one, smaller
        let (kind, which) = d.name.split_once(" (").map_or((d.name.as_str(), ""), |(k, w)| (k, w.strip_suffix(')').unwrap_or(w)));
        let (room, mid) = (w - bar - 58.0, ry + rh / 2.0 - 2.0);
        let kind = c.fit(kind, 11.5, room);
        c.text(&kind, x + 33.0, if which.is_empty() { mid } else { mid - 6.5 }, 11.5, 0.0, 0.5, WHITE, a * 0.95);
        if !which.is_empty() {
            let which = c.fit(which, 9.5, room);
            c.text(&which, x + 33.0, mid + 7.5, 9.5, 0.0, 0.5, WHITE, a * 0.6);
        }
        if d.on {
            ic(c, '\u{E73E}', "v", x + w - bar - 14.0, mid, 11.0, GREEN, a);
        }
        hits.add(x, ry, w - bar, rh - 4.0, hit);
    }
    scrollbar(c, (x + w - 2.0, y + 2.0, h - 8.0), first, fit, devices.len(), a);
}

/// The power mode: three choices, the one in use on a light pill.
pub(super) fn power_row(c: &mut Canvas, cx: &Ctx, (x, py, w, pm_h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if let Some(mode) = cx.power {
        c.text(tr("Windows power mode", "Chế độ nguồn Windows"), x + w / 2., py - 11., 10.5, 0.5, 0.5, WHITE, a * 0.7);
        c.rrect(x, py, w, pm_h, pm_h / 2.0, WHITE, a * 0.06);
        let names = [tr("Battery saver", "Tiết kiệm"), tr("Balanced", "Cân bằng"), tr("Performance", "Hiệu năng")];
        let seg = w / 3.0;
        let (pos, shown) = pill(mkey("power", 0), Some(mode as usize));
        c.rrect(x + seg * pos + 3.0, py + 3.0, seg - 6.0, pm_h - 6.0, (pm_h - 6.0) / 2.0, WHITE, a * 0.9 * shown);
        for (i, n) in names.iter().enumerate() {
            let sx = x + seg * i as f32;
            let k = chosen_k(pos, i, shown);
            let hit = Hit::PowerMode(i as u8);
            let on = mode == i as u8;
            if !on {
                let hv = cx.hv(hit);
                if hv > 0.0 {
                    c.rrect(sx + 3.0, py + 3.0, seg - 6.0, pm_h - 6.0, (pm_h - 6.0) / 2.0, WHITE, a * 0.10 * hv);
                }
                hits.add(sx, py, seg, pm_h, hit);
            }
            c.text(n, sx + seg / 2.0, py + pm_h / 2.0, 11.5, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
        }
    }
}

/// A tall slider: fills from the bottom, the value at the top, the icon at the bottom.
/// `v` None: not available.
#[allow(clippy::too_many_arguments)]
pub(super) fn tall_slider(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), v: Option<f32>, icon: char, fb: &str, label: &str, hit: Hit, num: u8, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let r = 16.0;
    c.rrect(x, y, w, h, r, WHITE, a * mix(0.09, 0.13, hov));
    let Some(v) = v else {
        ic(c, icon, fb, x + w / 2.0, y + h - 18.0, 17.0, WHITE, a * 0.35);
        c.text(label, x + w / 2.0, y + 16.0, 12.0, 0.5, 0.5, WHITE, a * 0.35);
        return;
    };
    let v = level(mkey("tall", hit), v.clamp(0.0, 1.0));
    let fh = (h * v.clamp(0.0, 1.0)).max(if v > 0.0 { 2.0 * r } else { 0.0 });
    if fh > 0.0 {
        let fy = y + h - fh;
        let soft = mix(0.90, 0.96, hov);
        c.fill_vgrad(draw::rrect_path(x, fy, w, fh, r.min(fh / 2.0)), fy, WHITE, a * soft, y + h, WHITE, a * (soft - 0.12));
    }
    let top = y + h - fh;
    let lc = if top < y + 26.0 { BLACK } else { WHITE };
    let typing = cx.typing.as_ref().is_some_and(|t| t.0 == num);
    if !typing {
        home::bold(c, label, x + w / 2.0, y + 16.0, 12.0, 0.5, 0.5, lc, a);
    }
    let icol = if fh > 30.0 { BLACK } else { WHITE };
    ic(c, icon, fb, x + w / 2.0, y + h - 18.0, 17.0, icol, a);
    // the drag maps along the whole bar (main.rs reads the rect less 6 px each end)
    hits.add(x, y - 6.0, w, h + 12.0, hit);
    // the percent on top can be clicked and typed (on a dark chip while typing, readable on the fill)
    if typing {
        c.rrect(x + 4.0, y + 5.0, w - 8.0, 22.0, 11.0, BLACK, a * 0.75);
        num_field(c, cx, num, label, (x + w / 2.0, y + 16.0), 0.5, 12.0, 0.9, a, hits);
    } else {
        hits.add(x, y, w, 30.0, Hit::WEdit(num));
    }
}
