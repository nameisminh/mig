//! The closed island's own drawings: the pill and the cards that pop out of it.

use super::*;

pub(super) fn draw_dots(c: &mut Canvas, info: &SysInfo, right: f32, cy: f32, a: f32) {
    let mut x = right;
    for (on, col) in [(info.cam, CAM_GREEN), (info.mic, MIC_ORANGE)] {
        if on {
            c.circle(x, cy, 3.5, col, a);
            x -= 12.0;
        }
    }
}

/// What the collapsed island shows besides the clock and music bars.
pub(super) struct PillOpts<'a> {
    /// idle eyes (None: turned off, or music playing)
    pub(super) eyes: Option<Eyes>,
    /// cursor resting on it with media around: show ⏮ ⏯ ⏭
    pub(super) ctrl: bool,
    pub(super) hover: Option<Hit>,
    /// taskbar mode while playing: the lyric line (or title) to show with the cover
    pub(super) line: Option<&'a str>,
    /// the lyric line before it, still rolling away, and how far the roll has gone (0..1)
    pub(super) roll: Option<(&'a str, f32)>,
    /// karaoke: how much of the line is sung (1.0 when it is a title, not a lyric)
    pub(super) kara: f32,
    /// beside the lyric: the time and temperature, and the weather icon
    pub(super) side: Option<(&'a str, Option<char>)>,
    /// the album art's color, for the bars (while the liquid edge shows)
    pub(super) accent: Option<Rgb>,
    /// Pomodoro: seconds left and whether it is a focus (not a break) round
    pub(super) timer: Option<(u64, bool)>,
    /// seconds until the shutdown mig set (shown, in red, when no Pomodoro runs)
    pub(super) shutdown: Option<u64>,
    /// the Widget tab's pinned items: the first `pins_left` at the left end, the rest at the right
    pub(super) pins: &'a [widgets::Pinned],
    pub(super) pins_left: usize,
    /// minimal notch: the idle eyes alone, no clock
    pub(super) minimal: bool,
}

pub const TIMER_FOCUS: Rgb = [255, 159, 10];

pub(super) fn draw_pill(c: &mut Canvas, info: &SysInfo, (x, y, w, h): (f32, f32, f32, f32), a: f32, t: f32, o: &PillOpts, hits: &mut Hits) {
    let cy = y + h / 2.0;
    let dots = (info.mic as u8 + info.cam as u8) as f32;
    draw_dots(c, info, x + w - 16.0, cy, a);
    // the pinned widgets: some at the left end, the rest at the right end before the mic /
    // camera dots; what the island shows goes between them
    let (lp, rp) = o.pins.split_at(o.pins_left.min(o.pins.len()));
    let right = x + w - dots * DOT_W - widgets::pins_width(c, rp); // content area ends here
    widgets::draw_pins(c, rp, lp.len(), right, (y, h), a, hits);
    let x = if lp.is_empty() {
        x
    } else {
        widgets::draw_pins(c, lp, 0, x + 14.0, (y, h), a, hits);
        x + widgets::pins_width(c, lp)
    };
    // the cursor on a pinned item: its name and value in full where the clock or lyric was
    if let Some(Hit::Pin(i)) = o.hover {
        if let Some((_, tip)) = o.pins.get(i) {
            let t = c.fit(tip, 12.5, right - x - 28.0);
            c.text(&t, (x + right) / 2.0, cy, 12.5, 0.5, 0.5, WHITE, a);
            return;
        }
    }
    // the clock, or the Pomodoro countdown while one runs, or the time left before the shutdown
    let (clock, clock_col) = match (o.timer, o.shutdown) {
        (Some((left, focus)), _) => (mmss(left as f64), if focus { TIMER_FOCUS } else { GREEN }),
        (None, Some(left)) => (mmss(left as f64), RED),
        (None, None) => (info.clock.clone(), WHITE),
    };
    let bars = |c: &mut Canvas, bx0: f32| {
        for k in 0..4 {
            let amp = (t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5;
            let bh = 4.0 + 10.0 * amp;
            c.rrect(bx0 + k as f32 * 5.5, cy - bh / 2.0, 3.0, bh, 1.5, o.accent.unwrap_or(GREEN), a);
        }
    };
    if o.ctrl {
        // hover: media buttons right on the island
        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // the wide taskbar pill keeps its cover on the left, so nothing jumps under the cursor
        if right - x > 250.0 {
            if let Some(px) = info.media.as_ref().and_then(|m| m.cover.as_ref()) {
                c.cover(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
            }
        }
        let mid = (x + right) / 2.0;
        for (cmd, bx) in [(MediaCmd::Prev, mid - 42.0), (MediaCmd::Toggle, mid), (MediaCmd::Next, mid + 42.0)] {
            if o.hover == Some(Hit::Media(cmd)) {
                c.circle(bx, cy, 14.0, WHITE, a * 0.16);
            }
            icon(c, cmd, playing, bx, cy, a, 0.72);
            hits.add(bx - 20.0, y, 40.0, h, Hit::Media(cmd));
        }
        return;
    }
    match info.media.as_ref().filter(|m| m.playing) {
        Some(m) if o.line.is_some() => {
            // taskbar: cover, the current lyric line, bars
            let tx = if let Some(px) = &m.cover {
                c.cover(px, sys::COVER_PX, x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, a);
                x + 42.0
            } else {
                c.rrect(x + 9.0, cy - 12.0, 24.0, 24.0, 6.0, GREEN, a * 0.18);
                if !c.icon('\u{EC4F}', x + 21.0, cy, 12.0, GREEN, a) {
                    c.circle(x + 21.0, cy, 3.0, GREEN, a);
                }
                x + 42.0
            };
            // the eyes sit between the lyric and the bars, the time and temperature before them
            let eyes_w = if o.eyes.is_some() { 30.0 } else { 0.0 };
            let mut room = right - 44.0 - tx - eyes_w;
            if let Some(e) = o.eyes {
                {studio::POINT.set(Some((right - 58.0,cy))); eyes::draw(c, e, right - 58.0, cy, a)};
            }
            if let Some((s, ic)) = o.side {
                // "21:12  9°": the time, then the weather icon and the temperature
                let mut sx = right - 44.0 - eyes_w - 4.0;
                let (time, temp) = s.split_once("  ").unwrap_or((s, ""));
                if !temp.is_empty() {
                    c.text(temp, sx, cy, 12.5, 1.0, 0.5, WHITE, a * 0.9);
                    sx -= c.text_width(temp, 12.5) + 3.0;
                    if let Some(ic) = ic {
                        c.icon(ic, sx - 7.0, cy, 12.0, [255, 205, 110], a);
                        sx -= 14.0;
                    }
                    sx -= 8.0;
                }
                c.text(time, sx, cy, 12.5, 1.0, 0.5, WHITE, a * 0.9);
                let tw = c.text_width(time, 12.5);
                room -= (right - 44.0 - eyes_w - 4.0) - (sx - tw) + 10.0;
            }
            let line = c.fit(o.line.unwrap_or_default(), 13.0, room);
            match o.roll {
                // the old line drifts up and out, the new one rises from below
                Some((old, p)) => {
                    let old = c.fit(old, 13.0, room);
                    c.text(&old, tx, cy - 10.0 * p, 13.0, 0.0, 0.5, WHITE, a * (1.0 - p) * (1.0 - p));
                    c.text_sweep(&line, tx, cy + 10.0 * (1.0 - p), 13.0, 0.0, 0.5, (WHITE, a * p * 0.42), (WHITE, a * p), o.kara);
                }
                // karaoke: the sung part bright, the rest dim
                None => c.text_sweep(&line, tx, cy, 13.0, 0.0, 0.5, (WHITE, a * 0.42), (WHITE, a), o.kara),
            }
            bars(c, right - 36.0);
        }
        Some(_) => {
            // music: the eyes, the clock beside them, the bars on the right
            match o.eyes {
                Some(e) => {
                    {studio::POINT.set(Some((x + 30.0,cy))); eyes::draw(c, e, x + 30.0, cy, a)};
                    c.text(&clock, x + 52.0, cy, 14.0, 0.0, 0.5, clock_col, a);
                }
                None => c.text(&clock, x + 20.0, cy, 14.0, 0.0, 0.5, clock_col, a),
            }
            bars(c, right - 38.0);
        }
        None => match o.eyes {
            // idle: the eyes on the left, the clock beside them
            Some(e) if o.minimal && o.timer.is_none() && o.shutdown.is_none() => {studio::POINT.set(Some(((x + right) / 2.0,cy))); eyes::draw(c, e, (x + right) / 2.0, cy, a)},
            Some(e) => {
                {studio::POINT.set(Some((x + 30.0,cy))); eyes::draw(c, e, x + 30.0, cy, a)};
                c.text(&clock, (x + 48.0 + right - 8.0) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a);
            }
            None => c.text(&clock, (x + right) / 2.0, cy, 14.0, 0.5, 0.5, clock_col, a),
        },
    }
}

/// The phone question's Decline and Accept buttons, at the right end of the island.
/// While the closed island is pulled away from its edge: what letting go will do, and a bar
/// filling up toward moving it to the other edge.
pub(super) fn draw_pull_hint(c: &mut Canvas, (x, y, w, h): (f32, f32, f32, f32), a: f32, pull: f32, taskbar: bool) {
    let cy = y + h / 2.0;
    let k = (pull / DOCK_PULL).min(1.0);
    let dock = k >= 1.0;
    let text = match (dock, taskbar) {
        (false, _) => tr("Let go to open", "Thả để mở"),
        (true, false) => tr("Let go: move to the taskbar", "Thả để xuống thanh tác vụ"),
        (true, true) => tr("Let go: move to the top", "Thả để lên mép trên"),
    };
    // an arrow pointing where it goes, the text beside it
    let col = if dock { GREEN } else { WHITE };
    let arrow = if taskbar { '\u{E74A}' } else { '\u{E74B}' }; // up / down
    let shown = c.fit(text, 12.5, w - 64.0);
    let tw = c.text_width(&shown, 12.5);
    let x0 = x + (w - tw - 22.0) / 2.0;
    if !c.icon(arrow, x0 + 7.0, cy - 2.0, 13.0, col, a) {
        c.circle(x0 + 7.0, cy - 2.0, 3.0, col, a);
    }
    c.text(&shown, x0 + 22.0, cy - 2.0, 12.5, 0.0, 0.5, col, a);
    // the bar along the bottom fills up to the point where it moves
    let (bx, bw, by) = (x + 24.0, w - 48.0, y + h - 6.0);
    c.rrect(bx, by, bw, 2.5, 1.25, WHITE, a * 0.15);
    c.rrect(bx, by, (bw * k).max(2.5), 2.5, 1.25, col, a * 0.9);
}

/// The recording's pause button at the right end of its pill: center and radius.
pub(super) fn rec_pause_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    (x + w - 24.0, y + h / 2.0, 12.0)
}

/// The ringing alarm's Snooze and Stop buttons (a long recording's Keep going and Stop), at the right end of the island.
pub(super) fn alarm_buttons((x, y, w, h): (f32, f32, f32, f32)) -> [(bool, (f32, f32, f32, f32)); 2] {
    let bh = 34.0;
    let by = y + (h - bh) / 2.0;
    let (stop_w, snooze_w) = (64.0, 92.0);
    let stop_x = x + w - 16.0 - stop_w;
    [(true, (stop_x - 8.0 - snooze_w, by, snooze_w, bh)), (false, (stop_x, by, stop_w, bh))]
}

/// A small copy of a top-down BGRA screen grab, at most `max` px a side, as opaque RGBA (nearest).
pub(super) fn thumb(w: u32, h: u32, bgra: &[u8], max: u32) -> (u32, u32, Vec<u8>) {
    let k = (w.max(h) as f32 / max as f32).max(1.0);
    let (pw, ph) = (((w as f32 / k) as u32).max(1), ((h as f32 / k) as u32).max(1));
    let mut out = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        for x in 0..pw {
            let i = (((y as f32 * k) as u32).min(h - 1) * w + ((x as f32 * k) as u32).min(w - 1)) as usize * 4;
            out.extend_from_slice(&[bgra[i + 2], bgra[i + 1], bgra[i], 255]);
        }
    }
    (pw, ph, out)
}

/// A QR card's buttons, right to left: Close, Copy, then Open for a web link (0 Open, 1 Copy, 2 Close).
pub(super) fn qr_buttons((x, y, w, h): (f32, f32, f32, f32), link: bool) -> Vec<(u8, (f32, f32, f32, f32))> {
    let (bh, bw) = (28.0, 54.0);
    let by = y + (h - bh) / 2.0;
    let ids: &[u8] = if link { &[0, 1, 2] } else { &[1, 2] };
    let n = ids.len() as f32;
    ids.iter().enumerate().map(|(i, &b)| (b, (x + w - 10.0 - (n - i as f32) * (bw + 6.0) + 6.0, by, bw, bh))).collect()
}

pub(super) fn offer_buttons((x, y, w, h): (f32, f32, f32, f32)) -> [(bool, (f32, f32, f32, f32)); 2] {
    let bh = 28.0;
    let by = y + (h - bh) / 2.0;
    let yes_w = 58.0;
    let no_w = 68.0;
    let yes_x = x + w - 10.0 - yes_w;
    [(false, (yes_x - 6.0 - no_w, by, no_w, bh)), (true, (yes_x, by, yes_w, bh))]
}

/// The drop targets: a title line (an arrow bobbing toward the tiles, how many files), then a
/// tile per target. The tiles pop in one after another; the one under the pointer swells,
/// fills with its color and lifts its icon; the rest breathe softly at their edges.
pub(super) fn draw_drop(c: &mut Canvas, n: usize, first: &str, zones: &[(u8, f32)], t: f32, rect: (f32, f32, f32, f32), a: f32) {
    let (x, y, w, _) = rect;
    // ease out with a little overshoot: things land with a bounce
    let back = |p: f32| {
        let p = p.clamp(0.0, 1.0) - 1.0;
        1.0 + p * p * (2.7 * p + 1.7)
    };
    // the title
    let bob = (t * 5.0).sin() * 2.0;
    c.icon('\u{E896}', x + 26.0, y + 19.0 + bob, 13.0, WHITE, a * 0.9);
    let what = if n == 1 { first.to_string() } else { format!("{n} {}", tr("files", "tệp")) };
    let title = tr("Drop to…", "Thả vào…");
    c.text(title, x + 40.0, y + 19.0, 13.0, 0.0, 0.5, WHITE, a);
    let tx = x + 40.0 + c.text_width(title, 13.0) + 8.0;
    let what = c.fit(&what, 12.0, x + w - 18.0 - tx);
    c.text(&what, x + w - 18.0, y + 19.0, 12.0, 1.0, 0.5, WHITE, a * 0.55);
    for (i, (&(zone, g), (bx, by, bw, bh))) in zones.iter().zip(drop_tiles(rect, zones.len())).enumerate() {
        // popping in, one after another
        let pop = back((t - 0.05 - i as f32 * 0.06) / 0.32);
        if pop <= 0.0 {
            continue;
        }
        let (icon, label, col): (char, &str, Rgb) = match zone {
            DROP_PHONE => ('\u{E8EA}', tr("Send to phone", "Gửi điện thoại"), [10, 132, 255]),
            DROP_ZIP => ('\u{E7B8}', tr("Make ZIP","Nén ZIP"), [70,204,148]),
            DROP_CONVERT => ('\u{E8AB}', tr("Convert", "Đổi định dạng"), [175, 82, 222]),
            _ => ('\u{E8B7}', tr("Keep on shelf", "Cất vào Kệ file"), [255, 159, 10]),
        };
        // the tile swells a little when lit, and grows from its middle as it pops in
        let grow = 3.0 * g;
        let sk = 0.6 + 0.4 * pop;
        let (cw, ch) = ((bw + 2.0 * grow) * sk, (bh + 2.0 * grow) * sk);
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        let (rx, ry) = (cx - cw / 2.0, cy - ch / 2.0);
        let ta = a * pop.min(1.0);
        c.rrect(rx, ry, cw, ch, 16.0, WHITE, ta * (0.06 * (1.0 - g)));
        c.rrect(rx, ry, cw, ch, 16.0, col, ta * (0.10 + 0.55 * g));
        // the edge: breathing while waiting, solid in the tile's color when lit
        let breathe = 0.16 + 0.10 * (t * 3.2 + i as f32 * 0.9).sin();
        if let Some(p) = draw::rrect_path(rx + 0.75, ry + 0.75, cw - 1.5, ch - 1.5, 15.5) {
            c.stroke(&p, 1.5, WHITE, ta * breathe * (1.0 - g));
            c.stroke(&p, 1.5, col, ta * g);
        }
        // the icon lifts and grows, then the label
        let iy = cy - 9.0 - 4.0 * g + (t * 4.0 + i as f32).sin() * 1.2 * g;
        if !c.icon(icon, cx, iy, 20.0 + 6.0 * g, WHITE, ta) {
            c.circle(cx, iy, 6.0, WHITE, ta);
        }
        let label = c.fit(label, 12.0, cw - 12.0);
        c.text(&label, cx, cy + 18.0, 12.0, 0.5, 0.5, WHITE, ta * (0.75 + 0.25 * g));
    }
}

pub(super) fn draw_act(c: &mut Canvas, act: &Act, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let cy = y + h / 2.0;
    let right = x + w - 20.0;
    match act {
        Act::Volume { level, muted } => {
            speaker(c, x + 26.0, cy, *muted, a);
            let (bx, bw) = (x + 50.0, w - 50.0 - 62.0);
            c.rrect(bx, cy - 3.0, bw, 6.0, 3.0, WHITE, a * 0.2);
            let fill = if *muted { 0.0 } else { *level };
            if fill > 0.0 {
                c.rrect(bx, cy - 3.0, (bw * fill).max(6.0), 6.0, 3.0, WHITE, a);
            }
            let txt = if *muted { tr("Muted", "Tắt").to_string() } else { format!("{}", (level * 100.0).round() as u32) };
            c.text(&txt, right, cy, 13.0, 1.0, 0.5, WHITE, a * 0.8);
        }
        Act::Device { usb, name, state, on, eject } => {
            // (room for its button, drawn by the caller)
            let (w, right) = if eject.is_some() { (w - 62.0, right - 62.0) } else { (w, right) };
            if *usb {
                usb_icon(c, x + 26.0, cy, a);
            } else {
                headphones(c, x + 26.0, cy, a);
            }
            let sw = c.text_width(state, 12.0);
            let name = c.fit(name, 13.0, w - 48.0 - sw - 34.0);
            c.text(&name, x + 48.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Power { charging, percent } => {
            battery(c, x + 30.0, cy, *percent as f32 / 100.0, *charging, a);
            let label = if *charging { tr("Charging", "Đang sạc") } else { tr("Unplugged", "Đã rút sạc") };
            c.text(label, x + 54.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            let col = if *charging { GREEN } else { WHITE };
            c.text(&format!("{percent}%"), right, cy, 14.0, 1.0, 0.5, col, a);
        }
        Act::Key { badge, label, state, on } => {
            let bw = c.text_width(badge, 13.0).max(12.0) + 12.0;
            c.rrect(x + 16.0, cy - 11.0, bw, 22.0, 6.0, if *on { GREEN } else { WHITE }, a * if *on { 0.9 } else { 0.2 });
            c.text(badge, x + 16.0 + bw / 2.0, cy, 13.0, 0.5, 0.5, if *on { BLACK } else { WHITE }, a);
            c.text(label, x + 24.0 + bw, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Alarm { label, time } => {
            // hard to miss: a big pulsing clock, the time large, the name under it; Snooze and
            // Stop are drawn (and hit) by the caller on the right
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 3_600_000) as f32 / 1000.0);
            let p = 0.5 + 0.5 * (t * 5.0).sin();
            let wave = (t * 1.2).fract();
            let (ix, r) = (x + 40.0, 21.0);
            c.circle(ix, cy, r + 7.0 * wave, TIMER_FOCUS, a * 0.35 * (1.0 - wave));
            c.circle(ix, cy, r, TIMER_FOCUS, a * (0.22 + 0.18 * p));
            // the clock shakes a little, like a ringing bell
            let shake = (t * 38.0).sin() * 1.6;
            if !c.icon(remind::IC_ALARM, ix + shake, cy, 21.0, TIMER_FOCUS, a) {
                c.circle(ix, cy, 6.0, TIMER_FOCUS, a);
            }
            let room = alarm_buttons((x, y, w, h))[0].1.0 - 12.0 - (x + 74.0);
            c.text(time, x + 74.0, cy - 9.0, 24.0, 0.0, 0.5, WHITE, a);
            let name = c.fit(label, 12.5, room);
            c.text(&name, x + 74.0, cy + 16.0, 12.5, 0.0, 0.5, WHITE, a * 0.65);
        }
        Act::Disk { low, sure } => {
            let col = if *sure { RED } else { TIMER_FOCUS };
            c.circle(x + 36.0, cy, 19.0, col, a * 0.22);
            if !c.icon(if *sure { IC_BIN } else { IC_DISK }, x + 36.0, cy, 18.0, col, a) {
                c.circle(x + 36.0, cy, 6.0, col, a);
            }
            let room = disk_buttons((x, y, w, h), low, *sure)[0].1.0 - 12.0 - (x + 66.0);
            let (head, sub) = if *sure {
                (format!("{} {}?", tr("Delete", "Xoá hẳn"), panel::size_text(low.bin)), format!("{} {}:, {}", tr("The Recycle Bin of", "Thùng rác ổ"), low.letter, tr("for good", "không lấy lại được")))
            } else {
                let free = format!("{} {}", tr("Left:", "Còn"), panel::size_text(low.free));
                let sub = if low.bin >= 10_000_000 { format!("{free} · {} {}", tr("bin:", "thùng rác"), panel::size_text(low.bin)) } else { format!("{free} / {}", panel::size_text(low.total)) };
                (format!("{} {}: {}", tr("Drive", "Ổ"), low.letter, tr("is almost full", "sắp đầy")), sub)
            };
            let head = c.fit(&head, 14.0, room);
            c.text(&head, x + 66.0, cy - 10.0, 14.0, 0.0, 0.5, WHITE, a);
            let sub = c.fit(&sub, 11.5, room);
            c.text(&sub, x + 66.0, cy + 11.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
        }
        Act::Trim { len, ends: (from, to), last, strip, shot, .. } => {
            let l = trim_layout((x, y, w, h));
            // the picture at the end being moved
            let (sx, sy, sw, sh) = l.shot;
            c.rrect(sx, sy, sw, sh, 10.0, WHITE, a * 0.10);
            match shot {
                Some(px) => c.image_wh(&px.0, CLIP_PX.0, CLIP_PX.1, sx, sy, sw, sh, 10.0, a),
                None => {
                    let _ = c.icon(IC_VIDEO, sx + sw / 2.0, sy + sh / 2.0, 18.0, WHITE, a * 0.45);
                }
            }
            let (tx, room) = (sx + sw + 12.0, l.buttons[0].1.0 - 10.0 - (sx + sw + 12.0));
            c.text(tr("Cut the video", "Cắt video"), tx, sy + 11.0, 13.5, 0.0, 0.5, WHITE, a);
            let (t, hint) = if *len > 0.0 {
                (format!("{} – {}  ({})", trim::clock(*from), trim::clock(*to), trim::clock(to - from)), tr("Drag the ends; wheel: 0.1 s", "Kéo hai đầu, lăn chuột: 0,1 giây"))
            } else {
                (tr("Reading…", "Đang đọc…").to_string(), "")
            };
            let t = c.fit(&t, 12.0, room);
            c.text(&t, tx, sy + 31.0, 12.0, 0.0, 0.5, WHITE, a * 0.9);
            let hint = c.fit(hint, 10.5, room);
            c.text(&hint, tx, sy + 49.0, 10.5, 0.0, 0.5, WHITE, a * 0.5);
            // the strip, what is cut off dimmed, a handle at each end
            let (bx, by, bw, bh) = l.strip;
            c.rrect(bx, by, bw, bh, 7.0, WHITE, a * 0.10);
            let pw = bw / strip.len() as f32;
            for (i, p) in strip.iter().enumerate() {
                if let Some(p) = p {
                    c.image_wh(&p.0, trim::STRIP_PX.0, trim::STRIP_PX.1, bx + i as f32 * pw, by, pw, bh, 0.0, a);
                }
            }
            if *len > 0.0 {
                let (x0, x1) = (bx + bw * from / len, bx + bw * to / len);
                for (l, r) in [(bx, x0), (x1, bx + bw)] {
                    if r - l > 0.5 {
                        c.rrect(l, by, r - l, bh, 0.0, BLACK, a * 0.65);
                    }
                }
                c.rrect(x0, by - 2.0, x1 - x0, 2.0, 0.0, TIMER_FOCUS, a);
                c.rrect(x0, by + bh, x1 - x0, 2.0, 0.0, TIMER_FOCUS, a);
                for (hx, on) in [(x0 - 9.0, !last), (x1, *last)] {
                    c.rrect(hx, by - 2.0, 9.0, bh + 4.0, 3.5, TIMER_FOCUS, a);
                    c.rrect(hx + 3.7, by + bh / 2.0 - 6.0, 1.6, 12.0, 0.8, BLACK, a * if on { 0.8 } else { 0.4 });
                }
            }
        }
        Act::Clip { title, name, info, thumb, .. } => {
            // the video's frame on the left with a play mark, what it is, the folder button on the right
            let (tw, th) = CLIP_BOX;
            let (tx, ty) = (x + 12.0, cy - th / 2.0);
            match thumb {
                Some(px) => c.image_wh(&px.0, CLIP_PX.0, CLIP_PX.1, tx, ty, tw, th, 10.0, a),
                None => {
                    c.rrect(tx, ty, tw, th, 10.0, WHITE, a * 0.10);
                    let _ = c.icon(IC_VIDEO, tx + tw / 2.0, cy, 20.0, WHITE, a * 0.45);
                }
            }
            if thumb.is_some() {
                c.circle(tx + tw / 2.0, cy, 14.0, BLACK, a * 0.45);
                if !c.icon('\u{E768}', tx + tw / 2.0 + 1.0, cy, 13.0, WHITE, a) {
                    c.circle(tx + tw / 2.0, cy, 4.0, WHITE, a);
                }
            }
            let (gx, ..) = clip_trim_btn((x, y, w, h));
            let lx = tx + tw + 14.0;
            let room = gx - 12.0 - lx;
            c.circle(lx + 5.0, cy - 13.0, 4.0, GREEN, a);
            c.text(title, lx + 15.0, cy - 13.0, 14.0, 0.0, 0.5, WHITE, a);
            let shown = c.fit(name, 12.0, room);
            c.text(&shown, lx, cy + 6.0, 12.0, 0.0, 0.5, WHITE, a * 0.75);
            let info = c.fit(info, 11.5, room);
            c.text(&info, lx, cy + 23.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
        }
        Act::Voice { secs } => {
            // a red mic, "Voice note", bars that follow the voice, the time; a click stops it
            c.circle(x + 26.0, cy, 13.0, RED, a * 0.25);
            if !c.icon('\u{E720}', x + 26.0, cy, 13.0, RED, a) {
                c.circle(x + 26.0, cy, 5.0, RED, a);
            }
            c.text(tr("Recording voice", "Đang ghi âm"), x + 48.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            let lv = voice::level();
            let bx = right - 52.0 - 5.0 * 5.0;
            for i in 0..5 {
                let wob = [0.55, 0.85, 1.0, 0.75, 0.5][i];
                let bh = 3.0 + 14.0 * (lv * wob).min(1.0);
                c.rrect(bx + i as f32 * 5.0, cy - bh / 2.0, 3.0, bh, 1.5, RED, a * 0.9);
            }
            c.text(&format!("{}:{:02}", secs / 60, secs % 60), right, cy, 13.0, 1.0, 0.5, RED, a);
        }
        Act::Rec { secs } => {
            // red dot, "Recording", the time; a click stops it (its pause button is drawn, and hit,
            // by the caller)
            let col = if record::paused() { TIMER_FOCUS } else { RED };
            c.circle(x + 26.0, cy, 9.0, col, a * 0.3);
            c.circle(x + 26.0, cy, 5.5, col, a);
            c.text(record::label(), x + 44.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            let (bx, _, br) = rec_pause_btn((x, y, w, h));
            c.text(&format!("{}:{:02}", secs / 60, secs % 60), bx - br - 10.0, cy, 13.0, 1.0, 0.5, col, a);
        }
        Act::RecLong { mins } => {
            // how long the video is by now, large; Keep going and Stop are drawn (and hit) by the caller
            let tall = h >= 50.0;
            let r = if tall { 21.0 } else { 14.0 };
            c.circle(x + 40.0, cy, r, RED, a * 0.2);
            c.circle(x + 40.0, cy, r * 0.43, RED, a);
            let room = alarm_buttons((x, y, w, h))[0].1.0 - 12.0 - (x + 74.0);
            let long = if *mins < 60 { format!("{mins} {}", tr("min", "phút")) } else { widgets::span_text(Duration::from_secs(*mins as u64 * 60)) };
            let (up, down, px) = if tall { (16.0, 9.0, 24.0) } else { (11.0, 4.0, 14.0) };
            c.text(&c.fit(tr("You have been recording for", "Video bạn quay đã được"), 12.5, room), x + 74.0, cy - up, 12.5, 0.0, 0.5, WHITE, a * 0.65);
            c.text(&c.fit(&long, px, room), x + 74.0, cy + down, px, 0.0, 0.5, WHITE, a);
        }
        Act::Progress { kind, name, pct, detail, done, .. } => {
            // an arrow down (download) or two sheets (copy), green with a check when done
            let (ix, col) = (x + 26.0, if *done { GREEN } else { BLUE });
            c.circle(ix, cy, 14.0, col, a * 0.22);
            let glyph = if *done {
                '\u{E73E}'
            } else {
                match *kind {
                    progress::DOWNLOAD => '\u{E896}',
                    progress::MOVE => '\u{E8DE}',
                    progress::DELETE => '\u{E74D}',
                    progress::COPY => '\u{E8C8}',
                    _ => '\u{E8B7}',
                }
            };
            if !c.icon(glyph, ix, cy, 14.0, col, a) {
                c.circle(ix, cy, 4.0, col, a);
            }
            let compact=h<40.;
            let tx=x+47.;
            let name=c.fit(name,13.,(right-tx-49.).max(8.));
            let stats=c.fit(detail,if compact{10.}else{11.5},(right-tx-42.).max(8.));
            c.text(&name,tx,cy-if compact{7.}else{9.},13.,0.,0.5,WHITE,a);
            c.text(&stats,tx,cy+if compact{5.}else{7.},if compact{10.}else{11.5},0.,0.5,WHITE,a*0.70);
            let label=pct.map(|p|format!("{:.0}%",(100.*p).min(if *done{100.}else{99.}))).unwrap_or_else(||"…".into());
            c.text(&label,right,cy-1.,13.,1.,0.5,WHITE,a*0.88);
            let (bx,bw,by)=(x+18.,(w-36.).max(1.),y+h-4.);
            let col=if *done{GREEN}else{[65,217,198]};
            c.rrect(bx, by, bw, 3.0, 1.5, WHITE, a * 0.15);
            match pct {
                Some(p) => c.rrect(bx, by, (bw * p.clamp(0.0, 1.0)).max(3.0), 3.0, 1.5, col, a),
                None => {
                    static ORIGIN:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
                    let t=if sys::reduce_motion(){0.7}else{ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f32()};
                    let seg = bw * 0.28;
                    let s = (t * 0.7).fract() * (bw + seg) - seg;
                    let (l, r) = (s.max(0.0), (s + seg).min(bw));
                    if r > l {
                        c.rrect(bx + l, by, r - l, 3.0, 1.5, col, a);
                    }
                }
            }
        }
        Act::Offer { name, count, size, .. } => {
            // phone icon, what it wants to send; the buttons are drawn (and hit) by the caller
            c.circle(x + 26.0, cy, 15.0, BLUE, a * 0.25);
            if !c.icon('\u{E8EA}', x + 26.0, cy, 15.0, BLUE, a) {
                c.circle(x + 26.0, cy, 5.0, BLUE, a);
            }
            let room = offer_buttons((x, y, w, h))[0].1.0 - 10.0 - (x + 50.0);
            let more = if *count > 1 { format!(" +{}", count - 1) } else { String::new() };
            let mw = c.text_width(&more, 13.0);
            let shown = c.fit(name, 13.0, room - mw);
            c.text(&format!("{shown}{more}"), x + 50.0, cy - 8.0, 13.0, 0.0, 0.5, WHITE, a);
            let sub = format!("{} · {}", tr("From your phone", "Từ điện thoại"), panel::size_text(*size));
            let sub = c.fit(&sub, 11.0, room);
            c.text(&sub, x + 50.0, cy + 9.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        }
        Act::Qr { text, link, pic, ocr } => {
            // the area that was read (fit in a square), what it says; the buttons are drawn (and hit) by the caller
            let s = (h - 12.0).min(52.0);
            c.rrect(x + 10.0, cy - s / 2.0, s, s, 8.0, WHITE, a * 0.10);
            match pic {
                Some((pw, ph, px)) => {
                    let k = s / (*pw).max(*ph) as f32;
                    let (dw, dh) = (*pw as f32 * k, *ph as f32 * k);
                    c.image_wh(px, *pw, *ph, x + 10.0 + (s - dw) / 2.0, cy - dh / 2.0, dw, dh, 6.0, a);
                }
                None => { let _ = c.icon('\u{ED14}', x + 10.0 + s / 2.0, cy, s * 0.4, WHITE, a * 0.6); }
            }
            let tx = x + 20.0 + s;
            let room = qr_buttons((x, y, w, h), *link)[0].1.0 - 10.0 - tx;
            let head = if *ocr { tr("Text in the copied picture", "Chữ trong ảnh vừa copy") } else if *link { tr("Link in the QR code", "Link trong mã QR") } else { tr("QR code", "Mã QR") };
            c.text(&c.fit(head, 11.0, room), tx, cy - 8.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
            let first = text.trim().lines().next().unwrap_or_default();
            c.text(&c.fit(first, 13.0, room), tx, cy + 8.0, 13.0, 0.0, 0.5, WHITE, a);
        }
        Act::Drop { n, first, zones, t } => draw_drop(c, *n, first, zones, *t, (x, y, w, h), a),
        Act::Info { icon, label, state, on } => {
            if !c.icon(*icon, x + 28.0, cy, 17.0, WHITE, a) {
                c.circle(x + 28.0, cy, 5.0, WHITE, a);
            }
            let sw = c.text_width(state, 12.0);
            let label = c.fit(label, 13.0, w - 54.0 - sw - 30.0);
            c.text(&label, x + 54.0, cy, 13.0, 0.0, 0.5, WHITE, a);
            c.text(state, right, cy, 12.0, 1.0, 0.5, if *on { GREEN } else { WHITE }, a * if *on { 1.0 } else { 0.55 });
        }
        Act::Event { title, time, when, link } => {
            // a page off a calendar, what it is and how long until it, its time large on the right
            let tall = h >= 50.0;
            let s = if tall { 44.0 } else { 24.0 };
            let ix = x + if tall { 18.0 } else { 12.0 };
            let top = cy - s / 2.0;
            c.rrect(ix, top, s, s, s * 0.26, TIMER_FOCUS, a * 0.2);
            if !c.icon(widgets::IC_CAL, ix + s / 2.0, cy, s * 0.5, TIMER_FOCUS, a) {
                c.circle(ix + s / 2.0, cy, s * 0.14, TIMER_FOCUS, a);
            }
            let (tx, px) = (ix + s + if tall { 14.0 } else { 8.0 }, if tall { 25.0 } else { 14.0 });
            // (with a meeting to join, its button is at the right end, the time beside the rest)
            let (mut end, mut when) = (right - c.text_width(time, px) - 14.0, when.clone());
            if link.is_some() {
                end = join_btn((x, y, w, h)).0 - 12.0;
                when = if tall { format!("{when} · {time}") } else { time.clone() };
            } else {
                c.text(time, right, cy, px, 1.0, 0.5, WHITE, a);
            }
            let when = &when;
            if tall {
                c.text(&c.fit(title, 15.0, end - tx), tx, cy - 10.0, 15.0, 0.0, 0.5, WHITE, a);
                c.text(when, tx, cy + 12.0, 12.5, 0.0, 0.5, TIMER_FOCUS, a);
            } else {
                let end = end - c.text_width(when, 12.0) - 10.0;
                c.text(when, end + 10.0, cy, 12.0, 0.0, 0.5, TIMER_FOCUS, a);
                c.text(&c.fit(title, 13.0, end - tx), tx, cy, 13.0, 0.0, 0.5, WHITE, a);
            }
        }
        Act::Remind { text, when } => {
            // the bell, what it is (two lines when long), and its time under it
            let (s, ix) = (44.0, x + 18.0);
            c.rrect(ix, cy - s / 2.0, s, s, s * 0.26, TIMER_FOCUS, a * 0.2);
            if !c.icon(say_when::IC_BELL, ix + s / 2.0, cy, s * 0.5, TIMER_FOCUS, a) {
                c.circle(ix + s / 2.0, cy, s * 0.14, TIMER_FOCUS, a);
            }
            let tx = ix + s + 14.0;
            let room = remind_buttons((x, y, w, h))[0].1.0 - 12.0 - tx;
            let lines = panel::wrap(c, text, 14.0, room, 2);
            let top = cy - if lines.len() > 1 { 20.0 } else { 10.0 };
            for (i, l) in lines.iter().enumerate() {
                c.text(&c.fit(l, 14.0, room), tx, top + i as f32 * 17.0, 14.0, 0.0, 0.5, WHITE, a);
            }
            let when = c.fit(when, 11.5, room);
            c.text(&when, tx, if lines.len() > 1 { cy + 19.0 } else { cy + 12.0 }, 11.5, 0.0, 0.5, TIMER_FOCUS, a);
        }
        Act::Notif { app, title, body, icon, count, .. } if h < 50.0 => {
            // one line (taskbar mode): app badge, title, then as much of the body as fits
            let ax = x + 22.0;
            app_badge(c, app, icon.as_deref(), ax, cy, 11.0, 12.0, a);
            count_dot(c, *count, ax + 9.0, cy - 8.0, a);
            let tx = x + 42.0;
            // the mute button sits at the end, before it the one that copies a code
            let end = if otp::code(title, body).is_some() { code_btn((x, y, w, h)).0 - 8.0 } else { x + w - 40.0 };
            let title = c.fit(if title.is_empty() { app } else { title }, 13.0, (end - tx) * 0.55);
            c.text(&title, tx, cy, 13.0, 0.0, 0.5, WHITE, a);
            let bx = tx + c.text_width(&title, 13.0) + 8.0;
            let body = c.fit(body, 12.0, end - bx);
            c.text(&body, bx, cy, 12.0, 0.0, 0.5, WHITE, a * 0.6);
        }
        Act::Notif { app, title, body, icon, count, .. } => {
            let (ax, acy) = (x + 34.0, cy);
            app_badge(c, app, icon.as_deref(), ax, acy, 18.0, 17.0, a);
            count_dot(c, *count, ax + 15.0, acy - 14.0, a);
            let tx = x + 62.0;
            let tw = if otp::code(title, body).is_some() { code_btn((x, y, w, h)).0 - 10.0 } else { x + w - 48.0 } - tx;
            let app_txt = c.fit(app, 11.0, tw);
            let title = c.fit(title, 14.0, tw);
            let body = c.fit(body, 12.0, tw);
            c.text(&app_txt, tx, y + 13.0, 11.0, 0.0, 0.0, WHITE, a * 0.5);
            c.text(&title, tx, y + 28.0, 14.0, 0.0, 0.0, WHITE, a);
            c.text(&body, tx, y + 48.0, 12.0, 0.0, 0.0, WHITE, a * 0.7);
        }
    }
}

pub(super) fn app_color(app: &str) -> Rgb {
    const PALETTE: [Rgb; 6] = [[88, 101, 242], [0, 132, 255], [52, 199, 89], [255, 149, 0], [255, 55, 95], [175, 82, 222]];
    let h = app.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    PALETTE[h as usize % PALETTE.len()]
}

pub(super) fn speaker(c: &mut Canvas, x: f32, y: f32, muted: bool, a: f32) {
    c.rrect(x - 9.0, y - 4.0, 5.0, 8.0, 1.0, WHITE, a);
    c.poly(&[(x - 5.0, y - 4.0), (x + 2.0, y - 9.0), (x + 2.0, y + 9.0), (x - 5.0, y + 4.0)], WHITE, a);
    if muted {
        c.poly(&[(x + 4.0, y - 9.0), (x + 6.5, y - 9.0), (x - 6.0, y + 9.5), (x - 8.5, y + 9.5)], RED, a);
    } else {
        c.rrect(x + 5.0, y - 3.0, 2.0, 6.0, 1.0, WHITE, a * 0.8);
        c.rrect(x + 9.0, y - 6.0, 2.0, 12.0, 1.0, WHITE, a * 0.6);
    }
}

pub(super) fn headphones(c: &mut Canvas, x: f32, y: f32, a: f32) {
    let (cy, ro, ri) = (y + 1.0, 9.5, 7.5);
    let mut pts = Vec::new();
    for i in 0..=12 {
        let th = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        pts.push((x + ro * th.cos(), cy + ro * th.sin()));
    }
    for i in (0..=12).rev() {
        let th = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
        pts.push((x + ri * th.cos(), cy + ri * th.sin()));
    }
    c.poly(&pts, WHITE, a);
    c.rrect(x - 10.0, cy - 1.0, 5.0, 9.0, 2.0, WHITE, a);
    c.rrect(x + 5.0, cy - 1.0, 5.0, 9.0, 2.0, WHITE, a);
}

pub(super) fn usb_icon(c: &mut Canvas, x: f32, y: f32, a: f32) {
    c.rrect(x - 4.5, y - 10.0, 9.0, 7.0, 1.0, WHITE, a * 0.7);
    c.rrect(x - 7.0, y - 3.0, 14.0, 13.0, 3.0, WHITE, a);
}

pub(super) fn battery(c: &mut Canvas, x: f32, y: f32, frac: f32, charging: bool, a: f32) {
    c.rrect(x - 14.0, y - 7.0, 26.0, 14.0, 4.0, WHITE, a * 0.35);
    c.rrect(x + 13.0, y - 2.5, 2.0, 5.0, 1.0, WHITE, a * 0.35);
    let col = if charging { GREEN } else { WHITE };
    c.rrect(x - 12.0, y - 5.0, (22.0 * frac.clamp(0.0, 1.0)).max(3.0), 10.0, 2.5, col, a);
}

pub(super) fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn icon(c: &mut Canvas, cmd: MediaCmd, playing: bool, x: f32, y: f32, a: f32, k: f32) {
    let p = |dx: f32, dy: f32| (x + dx * k, y + dy * k);
    match cmd {
        MediaCmd::Toggle if playing => {
            c.rrect(x - 7.0 * k, y - 9.0 * k, 5.0 * k, 18.0 * k, 1.5 * k, WHITE, a);
            c.rrect(x + 2.0 * k, y - 9.0 * k, 5.0 * k, 18.0 * k, 1.5 * k, WHITE, a);
        }
        MediaCmd::Toggle => c.poly(&[p(-6.0, -10.0), p(-6.0, 10.0), p(10.0, 0.0)], WHITE, a),
        MediaCmd::Next => {
            c.poly(&[p(-8.0, -8.0), p(-8.0, 8.0), p(4.0, 0.0)], WHITE, a);
            c.rrect(x + 4.0 * k, y - 8.0 * k, 3.0 * k, 16.0 * k, k, WHITE, a);
        }
        MediaCmd::Prev => {
            c.poly(&[p(8.0, -8.0), p(8.0, 8.0), p(-4.0, 0.0)], WHITE, a);
            c.rrect(x - 7.0 * k, y - 8.0 * k, 3.0 * k, 16.0 * k, k, WHITE, a);
        }
        _ => {}
    }
}

/// A notification's app: its own logo when Windows has one, else its initial on a colored dot.
pub(super) fn app_badge(c: &mut Canvas, app: &str, icon: Option<&Vec<u8>>, x: f32, y: f32, r: f32, px: f32, a: f32) {
    match icon {
        Some(img) => c.image(img, notify::ICON_PX, x - r, y - r, 2.0 * r, 2.0 * r, r * 0.3, a),
        None if app == crate::love::app() => {
            c.circle(x, y, r, crate::love::COLOR, a * 0.25);
            c.icon(crate::love::IC_HEART, x, y, r * 1.05, crate::love::COLOR, a);
        }
        None => {
            c.circle(x, y, r, app_color(app), a);
            let initial: String = app.chars().next().map(|ch| ch.to_uppercase().collect()).unwrap_or_default();
            c.text(&initial, x, y, px, 0.5, 0.5, WHITE, a);
        }
    }
}

/// How many notifications a card stands for, on a small dot at the badge's corner (2 and up).
pub(super) fn count_dot(c: &mut Canvas, count: u32, x: f32, y: f32, a: f32) {
    if count < 2 {
        return;
    }
    let t = if count > 99 { "99+".to_string() } else { count.to_string() };
    let w = (c.text_width(&t, 10.0) + 8.0).max(16.0);
    c.rrect(x - w / 2.0 - 1.5, y - 9.5, w + 3.0, 19.0, 9.5, BLACK, a);
    c.rrect(x - w / 2.0, y - 8.0, w, 16.0, 8.0, RED, a);
    c.text(&t, x, y, 10.0, 0.5, 0.5, WHITE, a);
}

/// The "show in folder" button on a recording's tray card: center and radius.
pub(super) fn clip_folder_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    (x + w - 32.0, y + h / 2.0, 16.0)
}

/// The "make a GIF" button beside it: its rect.
pub(super) fn clip_gif_btn(r: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (bx, by, br) = clip_folder_btn(r);
    (bx - br - 8.0 - 42.0, by - br, 42.0, 2.0 * br)
}

/// ... and the one that cuts it shorter: its rect.
pub(super) fn clip_trim_btn(r: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (gx, gy, _, gh) = clip_gif_btn(r);
    (gx - 8.0 - gh, gy, gh, gh)
}

/// The "mute this app" button on a notification card: center and radius.
/// The button that copies a notification's one-time code.
pub(super) fn code_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    if h < 50.0 { (x + w - 40.0 - 108.0, y + (h - 24.0) / 2.0, 108.0, 24.0) } else { (x + w - 50.0 - 116.0, y + (h - 32.0) / 2.0, 116.0, 32.0) }
}

pub(super) fn notif_mute_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32) {
    if h < 50.0 { (x + w - 22.0, y + h / 2.0, 11.0) } else { (x + w - 28.0, y + h / 2.0, 13.0) }
}
