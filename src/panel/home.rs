//! The home tab: the music card (or the wide mini player with lyrics) and what sits around it.

use super::*;


pub fn weather_icon(wt: &weather::Weather) -> char {
    match wt.code {
        0 | 1 if !wt.day => IC_MOON,
        0 | 1 => IC_SUN,
        _ => IC_CLOUD,
    }
}

pub(super) fn home_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let info = cx.info;
    // music on: the island opened wide, a player on the left and the lyrics on the right
    if w > 420.0 && cx.music.home_wide && !(cx.music.big && info.media.is_some()) {
        return home_wide(c, cx, (x, y, w, h), a, hits);
    }
    if w > 420.0 {
        if let Some(m) = &info.media {
            return music_wide(c, cx, m, (x, y, w, h), a, hits);
        }
    }
    // one header: the clock on the left; weather, battery and the mic / camera dots on the right
    c.text(&info.clock, x, y - 3.0, 30.0, 0.0, 0.0, WHITE, a);
    let head = y + 15.0;
    let mut right = x + w;
    if let Some(b) = info.battery {
        let col = if b.charging { GREEN } else { WHITE };
        let txt = format!("{}%", b.percent);
        c.text(&txt, right, head, 13.0, 1.0, 0.5, col, a * 0.8);
        right -= c.text_width(&txt, 13.0) + 14.0;
    }
    if let Some(wt) = &cx.weather {
        let t = format!("{:.0}°", wt.temp);
        c.text(&t, right, head, 13.0, 1.0, 0.5, WHITE, a * 0.8);
        right -= c.text_width(&t, 13.0) + 12.0;
        ic(c, weather_icon(wt), "", right, head, 14.0, WHITE, a * 0.8);
        right -= 22.0;
    }
    crate::draw_dots(c, info, right, head, a);
    let (yy, mm, dd, dow) = info.ymd;
    let date = i18n::date_line(yy, mm, dd, dow);
    let line = y + 43.0;
    c.text(&date, x, line, 12.5, 0.0, 0.5, WHITE, a * 0.55);

    // Bluetooth battery: the weakest device on the date line, "+N" for the others
    if let Some((name, pct)) = cx.bt.first() {
        let col = if *pct < crate::bt::LOW { RED } else { WHITE };
        let more = if cx.bt.len() > 1 { format!("  +{}", cx.bt.len() - 1) } else { String::new() };
        let tail = format!("{pct}%{more}");
        let room = w - c.text_width(&date, 12.5) - c.text_width(&tail, 12.0) - 40.0;
        let name = c.fit(name, 12.0, room.max(30.0));
        let tw = c.text_width(&tail, 12.0);
        c.text(&tail, x + w, line, 12.0, 1.0, 0.5, col, a * 0.8);
        let nx = x + w - tw - 6.0;
        c.text(&name, nx, line, 12.0, 1.0, 0.5, WHITE, a * 0.55);
        ic(c, IC_HEADSET, "", nx - c.text_width(&name, 12.0) - 10.0, line, 12.0, WHITE, a * 0.55);
    }

    // the music, in a card
    let top = y + 58.0;
    let bottom = (y + h).max(top + 170.0);
    c.rrect(x - 4.0, top, w + 8.0, bottom - top, 16.0, WHITE, a * 0.06);
    let Some(m) = &info.media else {
        let mid = (top + bottom) / 2.0;
        if cx.music_hidden {
            // the song is hidden: say so, with a button to bring it back
            ic(c, IC_HIDE, "-", x + w / 2.0, mid - 26.0, 18.0, WHITE, a * 0.45);
            c.text(tr("The song is hidden", "Đang ẩn bài hát"), x + w / 2.0, mid, 13.0, 0.5, 0.5, WHITE, a * 0.5);
            let t = tr("Show it", "Hiện bài hát");
            let bw = c.text_width(t, 11.0) + 26.0;
            button_small(c, cx, t, x + w / 2.0 - bw / 2.0, mid + 16.0, bw, Hit::MusicHide(false), a, hits);
        } else {
            c.text(tr("Nothing playing", "Không có nhạc đang phát"), x + w / 2.0, mid, 13.0, 0.5, 0.5, WHITE, a * 0.4);
        }
        return;
    };
    let (x, w) = (x + 8.0, w - 16.0);
    // album art beside the title, when the player provides it
    let tx = if let Some(px) = &m.cover {
        c.image(px, crate::sys::COVER_PX, x, top + 12.0, 44.0, 44.0, 10.0, a);
        x + 56.0
    } else {
        x
    };
    let title = c.fit(&m.title, 15.0, x + w - tx);
    // the player (Spotify, YouTube Music…) on the right of the artist line
    let pw = player_row(c, cx, m, x + w, top + 45.0, a, hits);
    let artist = c.fit(&m.artist, 12.5, x + w - tx - pw - 8.0);
    c.text(&title, tx, top + 26.0, 15.0, 0.0, 0.5, WHITE, a);
    c.text(&artist, tx, top + 45.0, 12.5, 0.0, 0.5, WHITE, a * 0.55);
    let cy = bottom - 26.0;
    let by = cy - 50.0;
    if let Some(l) = &cx.lyric {
        // lines roll up like a music app's lyrics: the sung line leaves upward, the next one
        // rises into its place (growing, turning green), and a new next line comes up from below.
        // A lone "♪" (a break in the song) is left out.
        let clean = |s: &str| if s.trim() == "♪" { String::new() } else { s.to_string() };
        let (old, cur, next) = (clean(&l.old), clean(&l.cur), clean(&l.next));
        let p = l.p;
        let (ltop, low) = (top + 72.0, top + 92.0);
        if p < 1.0 && !old.is_empty() {
            let old = c.fit(&old, 14.0, w);
            c.text(&old, x, ltop - 12.0 * p, 14.0, 0.0, 0.0, GREEN, a * 0.95 * (1.0 - p) * (1.0 - p));
        }
        let size = 12.0 + 2.0 * p;
        let cur = c.fit(&cur, 14.0, w); // cut at its final size, so the "…" stays put while it grows
        // karaoke: the sung part green, the rest still white
        let al = a * mix(0.4, 0.95, p);
        c.text_sweep(&cur, x, low + (ltop - low) * p, size, 0.0, 0.0, (WHITE, al * 0.6), (mix_rgb(WHITE, GREEN, p), al), l.k);
        if low + 14.0 + 14.0 < by {
            let next = c.fit(&next, 12.0, w);
            c.text(&next, x, low + 14.0 * (1.0 - p), 12.0, 0.0, 0.0, WHITE, a * 0.4 * p);
        }
    }
    if m.duration > 0.0 {
        // while dragging, show where it will jump to
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 7.0 } else { 4.0 };
        let ty = by + 2.5 - th / 2.0;
        c.rrect(x, ty, w, th, th / 2.0, WHITE, a * 0.18);
        c.rrect(x, ty, (w * frac).max(th), th, th / 2.0, WHITE, a * 0.9);
        if active {
            c.circle(x + w * frac, by + 2.5, 6.5, WHITE, a);
        }
        hits.add(x - 6.0, by - 10.0, w + 12.0, 25.0, Hit::Seek);
        // where the song is: click it and type a time (m:ss) to jump there
        num_field(c, cx, N_SEEK, &crate::mmss(pos), (x, by + 15.5), 0.0, 11.0, 0.45, a, hits);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x + w, by + 10.0, 11.0, 1.0, 0.0, WHITE, a * 0.45);
    }
    // volume right in the music card: speaker to mute, slider to set
    let muted = cx.audio.muted;
    let (vx, vw) = (x + w - 80.0, 52.0);
    slider(c, cx, vx, cy, vw, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    let sx = x + w - 10.0;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 15.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 14.0, if muted { RED } else { WHITE }, a * 0.8);
    hits.add(sx - 16.0, cy - 16.0, 32.0, 32.0, Hit::VolumeMute);
    // ⏪ 10 s · ⏮ · ⏯ · ⏭ · 10 s ⏩
    let mid = x + (w - 88.0) / 2.0;
    let gap = 40.0;
    for (ahead, bx) in [(false, mid - 2.0 * gap), (true, mid + 2.0 * gap)] {
        let hit = Hit::Skip(ahead);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 17.0, WHITE, a * 0.15 * cx.hv(hit));
        }
        skip_icon(c, bx, cy - 3.0, ahead, a * 0.7);
        c.text("10", bx, cy + 10.0, 9.0, 0.5, 0.5, WHITE, a * 0.5);
        hits.add(bx - 19.0, cy - 21.0, 38.0, 42.0, hit);
    }
    for (cmd, bx) in [(MediaCmd::Prev, mid - gap), (MediaCmd::Toggle, mid), (MediaCmd::Next, mid + gap)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 19.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.9 * super::bump(cx, Hit::Media(cmd)));
        hits.add(bx - 20.0, cy - 21.0, 40.0, 42.0, Hit::Media(cmd));
    }
}

/// The player on the music card, right-aligned to `right` on the line `cy`: shuffle and repeat
/// (when the player lets them change), then a chip with the player's name and color — Spotify,
/// YouTube Music, on the web or the app — which switches to the next player when several are
/// open. Returns how wide it is.
fn player_row(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, right: f32, cy: f32, a: f32, hits: &mut Hits) -> f32 {
    if m.source.is_empty() {
        return 0.0;
    }
    let low = m.source.to_ascii_lowercase();
    let brand: Rgb = if low.starts_with("spotify") {
        [30, 215, 96]
    } else if low.starts_with("youtube") {
        [255, 68, 68]
    } else {
        [160, 160, 170]
    };
    let many = m.players > 1;
    let name = c.fit(&m.source, 10.5, 130.0);
    let cw = c.text_width(&name, 10.5) + if many { 34.0 } else { 20.0 };
    let x0 = right - cw;
    let hit = Hit::Media(MediaCmd::Switch);
    let hv = if many { cx.hv(hit) } else { 0.0 };
    c.rrect(x0, cy - 9.0, cw, 18.0, 9.0, WHITE, a * mix(0.08, 0.16, hv));
    c.circle(x0 + 9.0, cy, 3.0, brand, a);
    c.text(&name, x0 + 16.0, cy, 10.5, 0.0, 0.5, WHITE, a * 0.75);
    if many {
        ic(c, '\u{E8AB}', "\u{21C4}", right - 10.0, cy, 9.5, WHITE, a * 0.6);
        hits.add(x0 - 2.0, cy - 12.0, cw + 4.0, 24.0, hit);
    }
    let mut bx = x0 - 14.0;
    for (cmd, on) in [(MediaCmd::Repeat, m.repeat.map(|r| r > 0)), (MediaCmd::Shuffle, m.shuffle)] {
        let Some(on) = on else { continue };
        let hit = Hit::Media(cmd);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 11.0, WHITE, a * 0.14 * cx.hv(hit));
        }
        let code = match cmd {
            MediaCmd::Repeat if m.repeat == Some(1) => '\u{E8ED}', // this song
            MediaCmd::Repeat => '\u{E8EE}',
            _ => '\u{E8B1}',
        };
        ic(c, code, if cmd == MediaCmd::Repeat { "R" } else { "S" }, bx, cy, 12.0, if on { brand } else { WHITE }, a * if on { 1.0 } else { 0.45 });
        hits.add(bx - 12.0, cy - 12.0, 24.0, 24.0, hit);
        bx -= 26.0;
    }
    right - (bx + 12.0)
}

/// The wide music panel, like a desktop music app's mini player. Left: the cover with the title
/// and artist, a line with the playing bars, the time and the weather, the progress bar, and the
/// buttons around a big white play button. Right: the lyrics, the line just sung dim on top, the
/// sung line big and bright, the next one dim below; a new line rolls up into place.
fn music_wide(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let lw = 206.0; // the left column
    let cs = 54.0;
    let y = y - 6.0;
    if let Some(px) = &m.cover {
        c.image(px, crate::sys::COVER_PX, x, y, cs, cs, 9.0, a);
    } else {
        c.rrect(x, y, cs, cs, 9.0, acc, a * 0.25);
        ic(c, '\u{EC4F}', "", x + cs / 2.0, y + cs / 2.0, 20.0, acc, a);
    }
    if cx.music.home_wide {
        // opened from the wide Home page: the cover takes you back to it
        let hit = Hit::MusicBig(false);
        let hv = cx.hv(hit);
        if hv > 0.0 {
            c.rrect(x, y, cs, cs, 9.0, BLACK, a * 0.55 * hv);
            ic(c, '\u{E73F}', "<", x + cs / 2.0, y + cs / 2.0, 16.0, WHITE, a * hv);
        }
        hits.add(x, y, cs, cs, hit);
    }
    // on the right of the left column: the playing bars, the time, the weather (stacked)
    let rx = x + lw;
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 1000.0);
    let level = if m.playing { 0.35 + 0.65 * audio::peak().min(1.0) } else { 0.0 };
    for k in 0..4 {
        let amp = ((t * 6.0 + k as f32 * 1.3).sin() * 0.5 + 0.5) * level;
        let bh = 3.0 + 8.0 * amp;
        c.rrect(rx - 20.0 + k as f32 * 5.0, y + 6.0 - bh / 2.0, 3.0, bh, 1.5, acc, a);
    }
    bold(c, &cx.info.clock, rx, y + 26.0, 13.5, 1.0, 0.5, WHITE, a);
    let mut side_w = c.text_width(&cx.info.clock, 13.5);
    if let Some(wt) = &cx.weather {
        // a click on the weather opens the Weather page
        let tt = format!("{:.0}°", wt.temp);
        let tw = c.text_width(&tt, 12.5);
        let hit = Hit::Tab(T_WEATHER);
        if cx.hv(hit) > 0.0 {
            c.rrect(rx - tw - 22.0, y + 37.0, tw + 26.0, 18.0, 9.0, WHITE, a * 0.1 * cx.hv(hit));
        }
        bold(c, &tt, rx, y + 46.0, 12.5, 1.0, 0.5, WHITE, a);
        ic(c, weather_icon(wt), "", rx - tw - 10.0, y + 46.0, 12.5, [255, 205, 110], a);
        hits.add(rx - tw - 24.0, y + 35.0, tw + 30.0, 22.0, hit);
        side_w = side_w.max(tw + 20.0);
    }
    // the title, the artist
    let tx = x + cs + 12.0;
    let room = rx - side_w - 10.0 - tx;
    let title = c.fit(&m.title, 14.0, room);
    let artist = c.fit(&m.artist, 12.0, room);
    bold(c, &title, tx, y + 15.0, 14.0, 0.0, 0.5, WHITE, a);
    c.text(&artist, tx, y + 33.0, 12.0, 0.0, 0.5, WHITE, a * 0.55);
    crate::draw_dots(c, cx.info, tx + c.text_width(&artist, 12.0) + 14.0, y + 33.0, a);

    // the progress bar between the time played and the time left
    let by = y + 72.0;
    if m.duration > 0.0 {
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let (l0, l1) = (x + 32.0, rx - 38.0);
        let bw = l1 - l0;
        let th = if active { 6.0 } else { 4.0 };
        c.rrect(l0, by - th / 2.0, bw, th, th / 2.0, WHITE, a * 0.16);
        c.rrect(l0, by - th / 2.0, (bw * frac).max(th), th, th / 2.0, acc, a);
        c.circle(l0 + bw * frac, by, if active { 6.5 } else { 4.5 }, WHITE, a);
        hits.add(l0 - 6.0, by - 12.0, bw + 12.0, 24.0, Hit::Seek);
        c.text(&crate::mmss(pos), x, by, 11.0, 0.0, 0.5, WHITE, a * 0.5);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), rx, by, 11.0, 1.0, 0.5, WHITE, a * 0.5);
    }

    // ⏪ 10 s · ⏮ · (⏯) · ⏭ · 10 s ⏩
    let cy = by + 36.0;
    let mid = x + lw / 2.0;
    for (ahead, bx) in [(false, x + 10.0), (true, rx - 10.0)] {
        let hit = Hit::Skip(ahead);
        if cx.hv(hit) > 0.0 {
            c.circle(bx, cy, 16.0, WHITE, a * 0.15 * cx.hv(hit));
        }
        skip_icon(c, bx, cy - 3.0, ahead, a * 0.55);
        c.text("10", bx, cy + 10.0, 9.0, 0.5, 0.5, WHITE, a * 0.4);
        hits.add(bx - 18.0, cy - 20.0, 36.0, 40.0, hit);
    }
    for (cmd, bx) in [(MediaCmd::Prev, mid - 44.0), (MediaCmd::Next, mid + 44.0)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 19.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.9 * super::bump(cx, Hit::Media(cmd)));
        hits.add(bx - 20.0, cy - 21.0, 40.0, 42.0, Hit::Media(cmd));
    }
    // the big white play / pause button, swelling a little under the cursor
    // ... and bumping when clicked
    let k = super::bump(cx, Hit::Media(MediaCmd::Toggle));
    let r = (18.0 + 1.5 * cx.hv(Hit::Media(MediaCmd::Toggle))) * k;
    c.circle(mid, cy, r, WHITE, a);
    if m.playing {
        c.rrect(mid - 6.0 * k, cy - 7.0 * k, 4.0 * k, 14.0 * k, 1.5, BLACK, a);
        c.rrect(mid + 2.0 * k, cy - 7.0 * k, 4.0 * k, 14.0 * k, 1.5, BLACK, a);
    } else {
        c.poly(&[(mid - 4.5 * k, cy - 8.0 * k), (mid - 4.5 * k, cy + 8.0 * k), (mid + 8.0 * k, cy)], BLACK, a);
    }
    hits.add(mid - 22.0, cy - 22.0, 44.0, 44.0, Hit::Media(MediaCmd::Toggle));

    // the lyrics on the right
    let lx = rx + 22.0;
    let lwid = x + w - lx;
    let bottom = y + h - 20.0;
    // the player (Spotify, YouTube Music…) in the top corner, the lyrics a little lower for it
    let pw = player_row(c, cx, m, x + w - 8.0, y + 2.0, a, hits);
    if cx.music.home_wide {
        // the tools and pinned apps wait behind this corner button
        let bx = x + w - 8.0 - pw - if pw > 0.0 { 18.0 } else { 10.0 };
        let hit = Hit::MusicBig(false);
        let hv = cx.hv(hit);
        c.circle(bx, y + 2.0, 11.0, WHITE, a * mix(0.08, 0.2, hv));
        ic(c, IC_WIDGETS, "#", bx, y + 2.0, 11.0, WHITE, a * mix(0.6, 1.0, hv));
        hits.add(bx - 12.0, y - 10.0, 24.0, 24.0, hit);
    }
    let y = if pw > 0.0 || cx.music.home_wide { y + 14.0 } else { y };
    match &cx.lyric {
        Some(l) => lyric_column(c, cx, l, (lx, y, lwid, bottom - y), a, hits),
        None => {
            c.text(tr("No lyrics for this song", "Bài này chưa có lời"), lx + lwid / 2.0, (y + bottom) / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.35);
        }
    }
    // the volume, and the lyrics' source in the corner
    let vy = cy;
    let muted = cx.audio.muted;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(lx + 7.0, vy, 13.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", lx + 7.0, vy, 12.0, if muted { RED } else { WHITE }, a * 0.6);
    hits.add(lx - 7.0, vy - 14.0, 28.0, 28.0, Hit::VolumeMute);
    slider(c, cx, lx + 26.0, vy, 64.0, if muted { 0.0 } else { cx.volume }, Hit::Volume, a, hits);
    // hide the song from the island (the corner button), the lyrics' source beside it
    let hx = x + w - 8.0;
    let hit = Hit::MusicHide(true);
    if cx.hv(hit) > 0.0 {
        c.circle(hx, vy, 13.0, WHITE, a * 0.12 * cx.hv(hit));
        c.text(tr("Hide the song", "Ẩn bài hát"), hx - 18.0, vy, 10.5, 1.0, 0.5, WHITE, a * 0.7 * cx.hv(hit));
    } else if let Some(l) = cx.lyric.as_ref().filter(|l| l.jump) {
        // the lyrics too early or late for this recording: − 0.5 s + (sooner)
        let (px_, mx_) = (hx - 28.0, hx - 86.0);
        for (bx, sooner) in [(mx_, false), (px_, true)] {
            let hit = Hit::LyricShift(sooner);
            c.circle(bx, vy, 9.0, WHITE, a * mix(0.06, 0.18, cx.hv(hit)));
            c.text(if sooner { "+" } else { "\u{2212}" }, bx, vy - 0.5, 12.0, 0.5, 0.5, WHITE, a * 0.7);
            hits.add(bx - 11.0, vy - 12.0, 22.0, 24.0, hit);
        }
        let t = if l.shift.abs() < 0.01 { tr("Sync", "Khớp lời").to_string() } else { format!("{:+.1}s", l.shift) };
        c.text(&t, (px_ + mx_) / 2.0, vy, 10.0, 0.5, 0.5, WHITE, a * if l.shift.abs() < 0.01 { 0.35 } else { 0.75 });
    } else {
        c.text("LRCLIB", hx - 18.0, vy, 9.5, 1.0, 0.5, WHITE, a * 0.3);
    }
    ic(c, IC_HIDE, "-", hx, vy, 12.5, WHITE, a * 0.6);
    hits.add(hx - 14.0, vy - 14.0, 28.0, 28.0, hit);
}

/// Text a little heavier: drawn twice, a hair apart.
pub(super) fn bold(c: &mut Canvas, s: &str, x: f32, y: f32, px: f32, ha: f32, va: f32, col: Rgb, a: f32) {
    c.text(s, x, y, px, ha, va, col, a);
    c.text(s, x + 0.45, y, px, ha, va, col, a * 0.8);
}

/// The lyrics in the wide panel: the line just sung (dim, small) on top, the sung line (big,
/// bright, up to two lines), the next one (dim) below. While a new line comes in (`l.p` 0..1) the
/// old one shrinks up into the top slot and the new one grows up out of the next slot.
fn lyric_column(c: &mut Canvas, cx: &Ctx, l: &LyricView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    const BIG: f32 = 15.0;
    const SMALL: f32 = 12.0;
    let clean = |s: &str| if s.trim() == "\u{266a}" { String::new() } else { s.to_string() };
    let (old, cur, next) = (clean(&l.old), clean(&l.cur), clean(&l.next));
    let p = l.p.clamp(0.0, 1.0);
    let lh = |s: f32| s * 1.32;
    let top = y + 2.0;
    let cur_top = top + lh(SMALL) + 6.0;
    let old_lines = wrap(c, &old, BIG, w, 2);
    let cur_lines = wrap(c, &cur, BIG, w, 2);
    // where the sung line starts: below the old line while it was still the sung one
    let from = cur_top + old_lines.len().max(1) as f32 * lh(BIG) + 10.0;
    let next_top = cur_top + cur_lines.len().max(1) as f32 * lh(BIG) + 10.0;
    // a click on a line jumps there (once the roll has settled, so the lines sit still)
    if p >= 1.0 && l.jump {
        for (jump, top_, bot_, has) in [
            (-1i8, top - 3.0, top + lh(SMALL) + 3.0, !old.is_empty()),
            (0, cur_top - 3.0, next_top - 6.0, !cur.is_empty()),
            (1, next_top + 2.0, (next_top + lh(SMALL) + 6.0).min(y + h), !next.is_empty()),
        ] {
            if !has {
                continue;
            }
            let hit = Hit::LyricJump(jump);
            if cx.hv(hit) > 0.0 {
                c.rrect(x - 8.0, top_, w + 10.0, bot_ - top_, 8.0, WHITE, a * 0.07 * cx.hv(hit));
            }
            hits.add(x - 8.0, top_, w + 10.0, bot_ - top_, hit);
        }
    }
    // the old line: from the big slot up into the small one
    if !old.is_empty() {
        let s = BIG + (SMALL - BIG) * p;
        let oy = cur_top + (top - cur_top) * p;
        let shown = if p >= 1.0 { vec![c.fit(&old, SMALL, w)] } else { old_lines.clone() };
        for (i, ln) in shown.iter().enumerate() {
            c.text(ln, x, oy + i as f32 * lh(s), s, 0.0, 0.0, WHITE, a * (1.0 - 0.65 * p) * if i > 0 { 1.0 - p } else { 1.0 });
        }
    }
    // the sung line: from the next slot up, growing and brightening
    let s = SMALL + (BIG - SMALL) * p;
    let cy = from + (cur_top - from) * p;
    // karaoke: the sung part bright, swept across the wrapped lines by their widths
    let widths: Vec<f32> = cur_lines.iter().map(|ln| c.text_width(ln, s).max(1.0)).collect();
    let mut left = l.k * widths.iter().sum::<f32>();
    for (i, ln) in cur_lines.iter().enumerate() {
        let ly = cy + i as f32 * lh(s);
        let k = (left / widths[i]).clamp(0.0, 1.0);
        left -= widths[i];
        if ly + lh(s) <= y + h + 4.0 {
            let al = a * (0.35 + 0.65 * p);
            let (lo, hi) = ((WHITE, al * 0.4), (WHITE, al));
            c.text_sweep(ln, x, ly, s, 0.0, 0.0, lo, hi, k);
            c.text_sweep(ln, x + 0.45, ly, s, 0.0, 0.0, (lo.0, lo.1 * 0.8), (hi.0, hi.1 * 0.8), k);
        }
    }
    // the next line fades in under it, if there is room
    if !next.is_empty() && p > 0.0 {
        for (i, ln) in wrap(c, &next, SMALL, w, 2).iter().enumerate() {
            let ly = next_top + i as f32 * lh(SMALL) + 8.0 * (1.0 - p);
            if ly + lh(SMALL) <= y + h {
                c.text(ln, x, ly, SMALL, 0.0, 0.0, WHITE, a * 0.35 * p);
            }
        }
    }
}

/// Two small triangles pointing back (rewind) or ahead (fast forward).
fn skip_icon(c: &mut Canvas, x: f32, y: f32, ahead: bool, a: f32) {
    let d = if ahead { 1.0 } else { -1.0 };
    for off in [-4.5, 4.5] {
        let bx = x + off;
        c.poly(&[(bx - 4.5 * d, y - 5.0), (bx - 4.5 * d, y + 5.0), (bx + 4.5 * d, y)], WHITE, a);
    }
}


/// The tool tiles of the wide Home page: (icon, fallback, English, Vietnamese).
pub const TOOLS: [(char, &str, &str, &str); 8] = [
    ('\u{E7A8}', "[]", "Region", "Chụp vùng"),
    ('\u{E740}', "F", "Full screen", "Cả màn hình"),
    ('\u{E8D2}', "T", "Text from screen", "Chữ từ màn hình"),
    ('\u{ED14}', "Q", "QR code", "Mã QR"),
    ('\u{E790}', "C", "Color picker", "Lấy màu"),
    ('\u{E8E9}', "A", "Plain text", "Chữ trơn"),
    (IC_RECORD, "R", "Record screen", "Quay màn hình"),
    ('\u{E756}', ">", "Ask", "Hỏi nhanh"),
];

/// What the left of the wide Home page can show (Settings: the chips above it).
const LEFT: [(&str, &str); 3] = [("Music", "Nhạc"), ("Recent copies", "Vừa copy"), ("Sound", "Âm lượng")];

/// The wide Home page: on the left the music (or the latest copies, or the sound), a choice of
/// which above it; on the right eight tool tiles; along the bottom the pinned apps and a "+".
pub(super) fn home_wide(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let lw = 252.0;
    let (rx, rw) = (x + lw + 12.0, w - lw - 12.0);
    let top_h = 184.0;

    // ---- the left: chips choosing what shows, then a card with it
    let mut chx = x;
    for (i, (en, vi)) in LEFT.iter().enumerate() {
        let name = tr(en, vi);
        let on = cx.music.home_left == i as u8;
        let hit = Hit::HomeLeft(i as u8);
        let cw = c.text_width(name, 11.0) + 20.0;
        c.rrect(chx, y, cw, 22.0, 11.0, WHITE, a * if on { 0.92 } else { mix(0.07, 0.15, cx.hv(hit)) });
        c.text(name, chx + cw / 2.0, y + 11.0, 11.0, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.7 });
        hits.add(chx, y - 4.0, cw, 30.0, hit);
        chx += cw + 6.0;
    }
    let (cy0, ch) = (y + 30.0, top_h - 30.0);
    c.rrect(x, cy0, lw, ch, 16.0, WHITE, a * 0.06);
    match cx.music.home_left {
        1 => left_clips(c, cx, (x, cy0, lw, ch), a, hits),
        2 => left_sound(c, cx, (x, cy0, lw, ch), a, hits),
        _ => match &cx.info.media {
            Some(m) if !cx.music_hidden => left_player(c, cx, m, (x, cy0, lw, ch), a, hits),
            _ => left_clock(c, cx, (x, cy0, lw, ch), a),
        },
    }

    // ---- the right: 2 × 4 tool tiles
    let (tw, th, gap) = ((rw - 8.0) / 2.0, 40.0, 8.0);
    for (i, (code, fb, en, vi)) in TOOLS.iter().enumerate() {
        let (col, row) = (i % 2, i / 2);
        let (pa, dy) = super::pop(cx, i);
        let a = a * pa;
        let (tx, ty) = (rx + col as f32 * (tw + gap), y + dy + row as f32 * (th + gap));
        let hit = Hit::Tool(i as u8);
        let hv = cx.hv(hit);
        c.rrect(tx, ty, tw, th, 12.0, WHITE, a * mix(0.07, 0.14, hv));
        let (fl, _, _) = super::flash(cx, hit);
        if fl > 0.0 {
            c.rrect(tx, ty, tw, th, 12.0, WHITE, a * fl);
        }
        // the icon in a small tinted square (it bumps when clicked)
        let k = super::bump(cx, hit);
        let q = 26.0 * k;
        c.rrect(tx + 20.0 - q / 2.0, ty + 20.0 - q / 2.0, q, q, 8.0 * k, acc, a * mix(0.22, 0.34, hv));
        ic(c, *code, fb, tx + 20.0, ty + 20.0, 13.0 * k, WHITE, a * 0.95);
        let name = tr(en, vi);
        let room = tw - 44.0;
        if c.text_width(name, 11.0) <= room {
            c.text(name, tx + 40.0, ty + th / 2.0, 11.0, 0.0, 0.5, WHITE, a * 0.9);
        } else {
            // two short lines
            let l = wrap(c, name, 10.5, room, 2);
            for (k, ln) in l.iter().enumerate() {
                c.text(ln, tx + 40.0, ty + th / 2.0 + (k as f32 - (l.len() as f32 - 1.0) / 2.0) * 12.0, 10.5, 0.0, 0.5, WHITE, a * 0.9);
            }
        }
        hits.add(tx, ty, tw, th, hit);
    }

    // ---- the bottom: the pinned apps, then "+"
    let by = y + top_h + 12.0;
    let bh = 52.0;
    c.rrect(x, by, w, bh, 16.0, WHITE, a * 0.06);
    let step = 50.0;
    let mut px = x + 10.0;
    let mid = by + bh / 2.0;
    // like a dock: the icons near the pointer grow (most under it, less a step or two away),
    // fading in and out with the row's hover
    let row_hv = (0..cx.pins.len()).map(|i| cx.hv(Hit::AppPin(i)).max(cx.hv(Hit::AppPinDel(i)))).fold(0.0, f32::max);
    let near = cx.mouse.filter(|m| m.1 >= by - 6.0 && m.1 <= by + bh + 6.0).map(|m| m.0);
    for (i, p) in cx.pins.iter().enumerate() {
        let hit = Hit::AppPin(i);
        let hv = cx.hv(hit).max(cx.hv(Hit::AppPinDel(i)));
        let (pa, dy) = super::pop(cx, TOOLS.len() + i);
        let a = a * pa;
        let grow = near.map_or(0.0, |mx| {
            let d = (1.0 - ((mx - (px + 20.0)).abs() / (step * 2.2)).min(1.0)).max(0.0);
            d * d * (3.0 - 2.0 * d)
        }) * row_hv;
        // opened: a hop up, a smaller one, then still (like a dock's bounce)
        let hop = cx.hop.filter(|h| h.0 == i).map_or(0.0, |(_, t)| {
            let t = t / crate::HOP_SECS;
            if t < 0.55 {
                -(std::f32::consts::PI * t / 0.55).sin() * 13.0
            } else if t < 1.0 {
                -(std::f32::consts::PI * (t - 0.55) / 0.45).sin() * 5.0
            } else {
                0.0
            }
        });
        if hv > 0.0 {
            c.rrect(px - 2.0, mid - 22.0 + dy, 44.0, 44.0, 12.0, WHITE, a * 0.12 * hv);
        }
        // it grows up from its foot
        let s = 32.0 * (1.0 + 0.3 * grow);
        let foot = mid + 16.0 + dy + hop;
        match &p.icon {
            Some(icon) => c.image_wh(&icon.2, icon.0, icon.1, px + 20.0 - s / 2.0, foot - s, s, s, 0.0, a),
            None => {
                c.rrect(px + 20.0 - s / 2.0, foot - s, s, s, 9.0 * s / 32.0, acc, a * 0.3);
                let first: String = p.name.chars().take(1).collect();
                c.text(&first, px + 20.0, foot - s / 2.0, 14.0 * s / 32.0, 0.5, 0.5, WHITE, a * 0.9);
            }
        }
        hits.add(px - 4.0, by, 48.0, bh, hit);
        if hv > 0.0 {
            // the app's name above, a small × in the corner to take it off
            let nw = c.text_width(&p.name, 10.0) + 12.0;
            c.rrect(px + 20.0 - nw / 2.0, by - 20.0, nw, 17.0, 8.5, BLACK, a * 0.85 * hv);
            c.text(&p.name, px + 20.0, by - 11.5, 10.0, 0.5, 0.5, WHITE, a * hv);
            let (dx, dy) = (px + 38.0, mid - 18.0);
            let dh = cx.hv(Hit::AppPinDel(i));
            c.circle(dx, dy, 7.5, if dh > 0.0 { RED } else { [90, 90, 96] }, a * hv);
            ic(c, IC_X, "x", dx, dy, 7.0, WHITE, a * hv);
            hits.add(dx - 9.0, dy - 9.0, 18.0, 18.0, Hit::AppPinDel(i));
        }
        px += step;
    }
    if cx.pins.len() < crate::pins::MAX {
        let hit = Hit::AppPinAdd;
        let hv = cx.hv(hit);
        c.rrect(px + 4.0, mid - 16.0, 32.0, 32.0, 10.0, WHITE, a * mix(0.08, 0.18, hv));
        c.text("+", px + 20.0, mid - 1.0, 18.0, 0.5, 0.5, WHITE, a * 0.8);
        hits.add(px - 4.0, by, 48.0, bh, hit);
        if cx.pins.is_empty() {
            c.text(tr("Pin your apps here", "Ghim app hay dùng vào đây"), px + 50.0, mid, 11.5, 0.0, 0.5, WHITE, a * 0.45);
        }
    }
    // the date on the right end of the row
    let (yy, mm, dd, dow) = cx.info.ymd;
    if yy != 0 && px + 60.0 < x + w - 120.0 {
        c.text(&cx.info.clock, x + w - 14.0, mid - 8.0, 15.0, 1.0, 0.5, WHITE, a * 0.9);
        let d = i18n::date_line(yy, mm, dd, dow);
        let d = c.fit(&d, 10.5, x + w - 14.0 - px - 60.0);
        c.text(&d, x + w - 14.0, mid + 10.0, 10.5, 1.0, 0.5, WHITE, a * 0.5);
    }
}

/// The music on the left of the wide Home page: the cover, the title, the sung line, the progress, the buttons.
fn left_player(c: &mut Canvas, cx: &Ctx, m: &crate::sys::Media, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let acc = cx.accent;
    let (x0, w0) = (x + 12.0, w - 24.0);
    let cs = 44.0;
    match &m.cover {
        Some(px) => c.image(px, crate::sys::COVER_PX, x0, y + 12.0, cs, cs, 9.0, a),
        None => {
            c.rrect(x0, y + 12.0, cs, cs, 9.0, acc, a * 0.25);
            ic(c, '\u{EC4F}', "", x0 + cs / 2.0, y + 12.0 + cs / 2.0, 18.0, acc, a);
        }
    }
    let hit = Hit::MusicBig(true);
    let hv = cx.hv(hit);
    if hv > 0.0 {
        c.rrect(x0, y + 12.0, cs, cs, 9.0, BLACK, a * 0.5 * hv);
        ic(c, '\u{E740}', "+", x0 + cs / 2.0, y + 12.0 + cs / 2.0, 15.0, WHITE, a * hv);
    }
    hits.add(x0 - 4.0, y + 8.0, w0 + 8.0, cs + 8.0, hit);
    let tx = x0 + cs + 10.0;
    let room = x0 + w0 - tx;
    let title = c.fit(&m.title, 13.5, room);
    bold(c, &title, tx, y + 26.0, 13.5, 0.0, 0.5, WHITE, a);
    let artist = c.fit(&m.artist, 11.5, room);
    c.text(&artist, tx, y + 44.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);
    // the sung line, swept like karaoke
    if let Some(l) = cx.lyric.as_ref().filter(|l| !l.cur.trim().is_empty() && l.cur.trim() != "\u{266a}") {
        let line = c.fit(&l.cur, 12.0, w0);
        c.text_sweep(&line, x0, y + 72.0, 12.0, 0.0, 0.5, (WHITE, a * 0.45), (WHITE, a), l.k);
    }
    let by = y + h - 56.0;
    if m.duration > 0.0 {
        let pos = cx.seek.map_or(m.position_now(), |v| v as f64 * m.duration);
        let frac = (pos / m.duration).clamp(0.0, 1.0) as f32;
        let active = cx.seek.is_some() || cx.hover == Some(Hit::Seek);
        let th = if active { 6.0 } else { 4.0 };
        let (l0, bw) = (x0 + 34.0, w0 - 72.0);
        c.rrect(l0, by - th / 2.0, bw, th, th / 2.0, WHITE, a * 0.16);
        c.rrect(l0, by - th / 2.0, (bw * frac).max(th), th, th / 2.0, acc, a);
        if active {
            c.circle(l0 + bw * frac, by, 6.0, WHITE, a);
        }
        hits.add(l0 - 6.0, by - 12.0, bw + 12.0, 24.0, Hit::Seek);
        c.text(&crate::mmss(pos), x0, by, 10.5, 0.0, 0.5, WHITE, a * 0.5);
        c.text(&format!("-{}", crate::mmss(m.duration - pos)), x0 + w0, by, 10.5, 1.0, 0.5, WHITE, a * 0.5);
    }
    let cy = y + h - 24.0;
    let mid = x + w / 2.0;
    for (cmd, bx) in [(MediaCmd::Prev, mid - 46.0), (MediaCmd::Next, mid + 46.0)] {
        if cx.hv(Hit::Media(cmd)) > 0.0 {
            c.circle(bx, cy, 17.0, WHITE, a * 0.15 * cx.hv(Hit::Media(cmd)));
        }
        crate::icon(c, cmd, m.playing, bx, cy, a, 0.85 * super::bump(cx, Hit::Media(cmd)));
        hits.add(bx - 18.0, cy - 18.0, 36.0, 36.0, Hit::Media(cmd));
    }
    let k = super::bump(cx, Hit::Media(MediaCmd::Toggle));
    let r = (16.0 + 1.5 * cx.hv(Hit::Media(MediaCmd::Toggle))) * k;
    c.circle(mid, cy, r, WHITE, a);
    if m.playing {
        c.rrect(mid - 5.5 * k, cy - 6.5 * k, 3.5 * k, 13.0 * k, 1.5, BLACK, a);
        c.rrect(mid + 2.0 * k, cy - 6.5 * k, 3.5 * k, 13.0 * k, 1.5, BLACK, a);
    } else {
        c.poly(&[(mid - 4.0 * k, cy - 7.5 * k), (mid - 4.0 * k, cy + 7.5 * k), (mid + 7.5 * k, cy)], BLACK, a);
    }
    hits.add(mid - 20.0, cy - 20.0, 40.0, 40.0, Hit::Media(MediaCmd::Toggle));
    // mute on the right end of the buttons
    let sx = x0 + w0 - 6.0;
    let muted = cx.audio.muted;
    if cx.hv(Hit::VolumeMute) > 0.0 {
        c.circle(sx, cy, 13.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
    }
    ic(c, if muted { IC_MUTE } else { IC_VOL }, "V", sx, cy, 12.0, if muted { RED } else { WHITE }, a * 0.6);
    hits.add(sx - 14.0, cy - 14.0, 28.0, 28.0, Hit::VolumeMute);
}

/// Nothing playing: a big clock, the date and the weather.
fn left_clock(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let info = cx.info;
    bold(c, &info.clock, x + 16.0, y + 38.0, 34.0, 0.0, 0.5, WHITE, a);
    let (yy, mm, dd, dow) = info.ymd;
    if yy != 0 {
        let d = i18n::date_line(yy, mm, dd, dow);
        let d = c.fit(&d, 12.0, w - 32.0);
        c.text(&d, x + 16.0, y + 70.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
    }
    if let Some(wt) = &cx.weather {
        ic(c, weather_icon(wt), "", x + 26.0, y + h - 32.0, 18.0, [255, 205, 110], a);
        c.text(&format!("{:.0}°", wt.temp), x + 44.0, y + h - 32.0, 16.0, 0.0, 0.5, WHITE, a);
        let desc = c.fit(&format!("{} · {}", i18n::weather_text(wt.code), wt.city), 11.0, w - 110.0);
        c.text(&desc, x + 88.0, y + h - 32.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
    }
    if cx.music_hidden {
        c.text(tr("The song is hidden", "Đang ẩn bài hát"), x + w - 14.0, y + 22.0, 10.5, 1.0, 0.5, WHITE, a * 0.4);
    } else {
        c.text(tr("Nothing playing", "Không có nhạc"), x + w - 14.0, y + 22.0, 10.5, 1.0, 0.5, WHITE, a * 0.4);
    }
}

/// The newest four copies: a click copies one again.
fn left_clips(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.clips.is_empty() {
        c.text(tr("Nothing copied yet", "Chưa copy gì"), x + w / 2.0, y + h / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.4);
        return;
    }
    let rh = (h - 12.0) / 4.0;
    for (i, it) in cx.clips.iter().take(4).enumerate() {
        let ry = y + 6.0 + i as f32 * rh;
        let hit = Hit::Clip(i);
        let hv = cx.hv(hit);
        if hv > 0.0 {
            c.rrect(x + 6.0, ry, w - 12.0, rh, 10.0, WHITE, a * 0.08 * hv);
        }
        let mid = ry + rh / 2.0;
        let tx = match &it.image {
            Some(img) => {
                c.image(&img.thumb, crate::clip::THUMB, x + 14.0, mid - 13.0, 26.0, 26.0, 6.0, a);
                x + 48.0
            }
            None => {
                let (code, col) = if it.files { (IC_FILE, [255, 200, 80]) } else { (IC_PASTE, [120, 170, 255]) };
                ic(c, code, "", x + 27.0, mid, 13.0, col, a * 0.85);
                x + 48.0
            }
        };
        let label = match &it.image {
            Some(img) => format!("{} {}×{}", tr("Image", "Ảnh"), img.w, img.h),
            None => it.text.split_whitespace().collect::<Vec<_>>().join(" "),
        };
        let label = c.fit(&label, 11.5, x + w - 14.0 - tx);
        c.text(&label, tx, mid, 11.5, 0.0, 0.5, WHITE, a * 0.85);
        hits.add(x + 6.0, ry, w - 12.0, rh, hit);
    }
}

/// The sound: the volume and the screen brightness as two wide sliders, mute beside the volume.
fn left_sound(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let muted = cx.audio.muted;
    let rows = [(y + h * 0.32, true), (y + h * 0.72, false)];
    for (ry, vol) in rows {
        let (code, label, v, hit) = if vol {
            (if muted { IC_MUTE } else { IC_VOL }, tr("Volume", "Âm lượng"), Some(if muted { 0.0 } else { cx.volume }), Hit::Volume)
        } else {
            (IC_SUN, tr("Brightness", "Độ sáng"), cx.bright, Hit::Bright)
        };
        c.text(label, x + 16.0, ry - 20.0, 11.0, 0.0, 0.5, WHITE, a * 0.55);
        let ix = x + 24.0;
        if vol {
            if cx.hv(Hit::VolumeMute) > 0.0 {
                c.circle(ix, ry, 14.0, WHITE, a * 0.12 * cx.hv(Hit::VolumeMute));
            }
            hits.add(ix - 15.0, ry - 15.0, 30.0, 30.0, Hit::VolumeMute);
        }
        ic(c, code, "", ix, ry, 14.0, if vol && muted { RED } else { WHITE }, a * 0.8);
        match v {
            Some(v) => {
                slider(c, cx, x + 46.0, ry, w - 100.0, v, hit, a, hits);
                num_field(c, cx, if vol { N_VOL } else { N_BRIGHT }, &pct(v), (x + w - 16.0, ry), 1.0, 11.5, 0.7, a, hits);
            }
            None => {
                c.text(tr("Not on this screen", "Màn này không chỉnh được"), x + 46.0, ry, 11.0, 0.0, 0.5, WHITE, a * 0.4);
            }
        }
    }
}
