//! Drawing one picture of the island and handing it to Windows.

use super::*;

impl App {
    pub(super) fn render(&mut self, info: &SysInfo) {
        studio::POINT.set(None);
        self.canvas.heard = reader::listening().then(Vec::new);
        // Debug: with ISLAND_LYRICS_DEMO a made-up song plays (to see the music card)
        let demo;
        let info = if std::env::var_os("ISLAND_LYRICS_DEMO").is_some() {
            let mut i = info.clone();
            i.media = Some(sys::Media {
                video_url: None,
                avatar: None,
                title: "Evening over the hills".into(),
                artist: "The Paper Lanterns".into(),
                playing: true,
                position: 82.0,
                duration: 213.0,
                sampled: self.start,
                cover: self.artwork.shown.clone(),
                source: String::new(),
                players: 1,
                shuffle: None,
                repeat: None,
            });
            demo = i;
            &demo
        } else {
            info
        };
        panel::motion_frame(panel::NS_ISLAND);
        // the converter lives in the open panel; folding the panel drops it
        if !self.open {
            self.conv = None;
            if self.peek_src.is_some() {
                self.sheet = None;
                self.peek_rx = None;
                self.peek_src = None;
            }
        }
        let (x, y, w, h) = self.shape();
        let a = smoothstep(0.0, 1.0, self.content_a);
        let slide = (1.0 - a) * 6.0;
        let t = self.start.elapsed().as_secs_f32();
        let view = self.view;
        let act = self.act_draw.clone();
        let hover = self.hovered();
        let lyric = if view == View::Square && self.tab == panel::T_HOME { self.lyric_lines(info) } else { None };
        if view == View::Pill {
            // keep the lyrics request flowing even while collapsed
            let _ = self.lyric_lines(info);
        }
        let mut hits = Hits(Vec::new());
        let k = self.floating();
        // Only the flared panel blends into the solid taskbar below it.
        let mut band: Vec<(f32, f32, Rgb)> = Vec::new();
        if !self.capture && k > 0.0 && self.tb_standing() && !self.tb_clear {
            let f = 14.0 * k;
            let mut bx = x - f;
            while bx < x + w + f {
                let u = if bx < x { bx - (x - f) } else if bx >= x + w { x + w + f - bx - 2.0 } else { f };
                let u = u.clamp(0.0, f);
                let hgt = if u >= f { 10.0 } else { (f - (f * f - (f - u) * (f - u)).max(0.0).sqrt()).min(10.0) };
                if let Some(cl) = self.tb_at(bx + 1.0) {
                    band.push((bx, hgt, cl));
                }
                bx += 2.0;
            }
            // smooth the colors along the edge (~18 px): what shows through a see-through
            // taskbar is busy, and column by column it would make fine stripes
            let raw: Vec<Rgb> = band.iter().map(|b| b.2).collect();
            for (i, b) in band.iter_mut().enumerate() {
                let (lo, hi) = (i.saturating_sub(4), (i + 5).min(raw.len()));
                let n = (hi - lo) as u32;
                b.2 = std::array::from_fn(|ch| (raw[lo..hi].iter().map(|c| c[ch] as u32).sum::<u32>() / n) as u8);
            }
        }
        let solid = if self.taskbar { (self.drop.pos / self.hide_dist()).clamp(0.0, 1.0) } else { 0.0 };
        let music_acc = if self.music.color == 1 { theme::map(theme::BASE_ACCENT) } else { self.artwork.accent };
        // the background picture (Settings → Music), and the effect drawn while a song plays
        let bd = (self.music.backdrop > 0).then(|| {
            let m = info.media.as_ref();
            // Keep the cached backdrop independent of intermediate crossfade frames.
            let key = m.map(|m| format!("{}|{}|{}", m.title, m.artist, self.artwork.revision)).unwrap_or_default();
            backdrop::get(self.music.backdrop, self.artwork.target.as_deref().map(Vec::as_slice), &key, self.artwork.target_color, &self.music.file)
        }).flatten();
        // frosted glass behind the open panel (not under a background picture, and not while mig
        // shows in captures: the picture would hold the island itself)
        let glass_k = if glass_on() && !self.capture && bd.is_none() && (self.open || !self.taskbar) { 1.0 } else { 0.0 };
        let glass = if glass_k > 0.0 {
            self.frost()
        } else {
            self.glass = None;
            None
        };
        let win_size = (self.canvas.pm.width() as f32 / self.canvas.scale, self.canvas.pm.height() as f32 / self.canvas.scale);
        let fx_frame = self.fx_on.then(|| {
            let (edge, dir) = self.liquid_edge((x, y, w, h));
            (edge, dir, self.liquid_rb(h), self.meter.level, self.meter.beat)
        });
        // Standing panels and rounded rectangles wind clockwise, hanging notches the other way.
        let wave = self.liquid_on.then(|| {
            let (edge, dir) = self.liquid_edge((x, y, w, h));
            let clockwise = self.taskbar || theme::skin() == theme::SKIN_FLOAT;
            self.liquid.around(x, edge, w, self.liquid_r(h), dir, clockwise, self.wave_amount)
        });
        let with_wave = |shape| match &wave {
            Some((outer, base)) => draw::join_wave(shape, outer, base),
            None => shape,
        };
        // only the rows the island can reach this frame (plus last frame's, to wipe them) are
        // cleared and copied out: the pill is ~50 px of a window ~430 px tall
        let ph = self.canvas.pm.height() as usize;
        let s = self.canvas.scale;
        let reach = if self.open || self.conv.is_some() { (0.0, WIN_H) } else if self.taskbar { (y - 40.0, WIN_H) } else { (0.0, y + h + 40.0) };
        let now = (((reach.0.max(0.0)) * s) as usize, ((reach.1 * s).ceil() as usize).min(ph));
        self.rows_now = (now.0.min(self.rows.0), now.1.max(self.rows.1).min(ph));
        self.rows = now;
        {
            let c = &mut self.canvas;
            c.clear_rows(self.rows_now.0, self.rows_now.1);
            let pill_r = (h / 2.0).min(SQUARE_RADIUS);
            // a light or see-through taskbar blends only the closed island; its panel stays a dark floating card
            let blend = if self.taskbar && !(self.tb_light && !self.tb_clear && k > 0.0) { self.tb_color } else { None };
            // a theme other than Classic colors the panel that grows out of the taskbar too
            // (the closed island still blends in)
            let themed = blend.is_some() && k > 0.0 && theme::theme() != 0;
            let blend = if themed { Some(theme::palette().bg) } else { blend };
            // blending into the taskbar: keep its colors, only the accent follows the theme
            // a background picture: white text on it whatever the theme
            theme::set_neutral((blend.is_some() && !themed) || bd.is_some());
            // the island's outline, for the background picture and the effects' rims
            let mut body: Option<tiny_skia::Path> = None;
            let mut bd_done = false;
            if let Some(col) = blend {
                // taskbar mode on a dark taskbar: the closed island is see-through (alpha just
                // above 0 so it still takes clicks), so the live taskbar shows behind its content;
                // the panel grows out of the taskbar and meets it in the taskbar's own colors
                let jy = WIN_H - self.tb_h; // the taskbar's top edge
                let r = pill_r + (extras::radius(CARD_RADIUS).min(h / 2.0) - pill_r) * k;
                const CLEAR: f32 = 1.5 / 255.0;
                // see-through taskbar: the wallpaper shows through it, so the panel is dark like the card
                let col = if self.tb_clear && k > 0.0 { CARD_BG } else { col };
                if k > 0.0 && y < jy - r {
                    let f = 14.0 * k;
                    // End at the taskbar edge. Even a nearly invisible hit strip below it
                    // becomes part of the HWND rectangle selected by region capture tools.
                    let shape = with_wave(if self.capture {
                        // Outward feet widen a rectangular selection on both sides.
                        draw::rrect_path(x, y, w, jy - y, r.min((jy - y) * 0.5))
                    } else {
                        draw::standing_path(x, y, w, jy, jy, r, f, true)
                    });
                    if bd.is_none() && glass.is_none() && !themed {
                        paint_classic_panel(c, shape.clone(), col, y, jy);
                    } else {
                        c.fill(shape.clone(), col, 1.0);
                    }
                    // a theme: its colors run in from both sides (under the seam into the taskbar)
                    if let (true, None, None, Some([l, r])) = (themed, &glass, &bd, theme::sides()) {
                        c.fill_hgrad(shape.clone(), x, l, x + w, r, k);
                    }
                    if let Some(g) = &glass {
                        paint_glass(c, shape.as_ref(), g, win_size, glass_k, y);
                    }
                    if let Some(pm) = &bd {
                        if let Some(sh) = &shape {
                            paint_backdrop(c, &mut self.bd_sprite, sh, pm, (x, y, w, jy - y), 1, wave.is_some());
                        }
                    }
                    body = shape;
                    bd_done = true;
                    // the last few px take the color of the taskbar right below, column by column
                    // (not over a see-through taskbar: what lies behind it, a light window, would show
                    // as a light band at the panel's feet)
                    if !band.is_empty() {
                        c.taskbar_band(&band, 2.0, jy);
                    }
                } else if k > 0.0 {
                    body = with_wave(draw::rrect_path(x, y, w, h, r));
                    c.fill(body.clone(), col, 1.0);
                    // the last frames of closing into the taskbar: no picture (it would flash over
                    // the taskbar for a moment, then the see-through island shows)
                    bd_done = true;
                    let mid = y + h / 2.0;
                    c.rect(x, mid, w, (jy - mid).max(0.0), col, 1.0);
                } else {
                    // The taskbar itself supplies the background. Only the wave has a rim.
                    c.rrect(x, y, w, h, pill_r, BLACK, solid.max(CLEAR));
                }
            } else if k > 0.0 {
                // taskbar mode: a card lifted off the taskbar (no shadow band or rim: they read as a border)
                let r = pill_r + (extras::radius(CARD_RADIUS).min(h / 2.0) - pill_r) * k;
                body = with_wave(draw::rrect_path(x, y, w, h, r));
                c.fill(body.clone(), CARD_BG, 1.0);
            } else if !self.taskbar {
                // top edge: a notch hanging from the screen edge, its sides curving into it;
                // the bottom corners grow rounder as it opens
                let r = liquid_corner(h);
                match theme::skin() {
                    theme::SKIN_FLOAT => {
                        body = with_wave(draw::rrect_path(x, y, w, h, (h / 2.0).min(extras::radius(30.0))));
                        c.fill(body.clone(), BLACK, 1.0);
                    }
                    theme::SKIN_TAB => {
                        body = with_wave(draw::hanging_path(x, y, w, y + h, r.min(8.0), 0.0));
                        c.fill(body.clone(), BLACK, 1.0);
                    }
                    skin => {
                        body = with_wave(draw::hanging_path(x, y, w, y + h, r, 10.0));
                        c.fill(body.clone(), BLACK, 1.0);
                        if skin == theme::SKIN_GLOW {
                            // a rim in the accent color, fading in from the screen edge, with a soft halo
                            for (width, alpha) in [(7.0, 0.07), (3.5, 0.16), (1.3, 0.85)] {
                                let rim = draw::hanging_path(x + 0.5, y, w - 1.0, y + h - 0.5, r, 10.0);
                                c.stroke_vgrad(rim, width, y + 2.0, GREEN, 0.0, y + h, GREEN, alpha);
                            }
                        }
                    }
                }
            } else {
                // Keep the same transparent hit area before the first taskbar sample.
                c.rrect(x, y, w, h, pill_r, BLACK, solid.max(1.5 / 255.0));
            }
            if let (Some(g), false) = (&glass, bd_done) {
                paint_glass(c, body.as_ref(), g, win_size, glass_k, y);
            }
            // the theme's colors running in from both sides over the open panel (not over the
            // glass or a background picture, which bring their own); the pill stays one color
            if let (None, None, Some(b), Some([l, r]), None) = (&glass, &bd, &body, theme::sides(), blend) {
                let kk = ((h - 60.0) / 120.0).clamp(0.0, 1.0);
                if kk > 0.0 {
                    c.fill_hgrad(Some(b.clone()), x, l, x + w, r, kk);
                }
            }
            // the background picture over the island's own color (the standing panel has it already)
            if let (Some(pm), false) = (&bd, bd_done) {
                if let Some(b) = &body {
                    paint_backdrop(c, &mut self.bd_sprite, b, pm, (x, y, w, h), theme::skin() + 2 * self.taskbar as usize + 10, wave.is_some());
                }
            }
            // the open panel's own light, coming up as it opens, and a hairline round its foot
            let lit = ((h - 70.0) / 150.0).clamp(0.0, 1.0);
            if let (true, true, None, Some(b)) = (self.open, lit > 0.0 && !theme::palette().light, &bd, &body) {
                let tint = panel::page_color(self.tab);
                let pm = sheen(tint);
                let rim = glass.is_none() && wave.is_none() && theme::skin() != theme::SKIN_GLOW;
                let still = lit == 1.0 && glass.is_none() && wave.is_none() && self.lay_to == (x, y, w, h);
                if still {
                    paint_sheen(c, &mut self.bd_sprite, b, &pm, (x, y, w, h), rim, tint);
                } else {
                    c.fill_pixmap(Some(b.clone()), &pm, (x, y, w, h), lit * if glass.is_some() { 0.7 } else { 1.0 });
                }
                if rim && !still {
                    c.stroke_vgrad(Some(b.clone()), 1.2, y, WHITE, 0.05 * lit, y + h, WHITE, 0.22 * lit);
                }
            }
            // the music effect (Settings → Music)
            if let Some((edge, dir, rb, level, beat)) = fx_frame {
                let outline = body.clone().or_else(|| draw::rrect_path(x, y, w, h, pill_r));
                let f = fx::Frame { body: outline.as_ref(), rect: (x, y, w, h), r: rb, edge, dir, color: music_acc, t, level, beat, a: 1.0 };
                fx::draw(c, self.music.fx, &f);
            }
            // Draw the rim last so translucent effects cannot wash out its color.
            if let Some((outer, _)) = &wave {
                c.wave_rim(outer, music_acc, self.wave_amount);
            }
            // taskbar mode: an activity counts down to when it goes away, like a toast
            if let (true, true, View::Act(_), Some((act, until))) = (self.taskbar, k == 0.0, view, &self.act) {
                let left = until.saturating_duration_since(Instant::now()).as_secs_f32();
                let frac = (left / act.duration().as_secs_f32()).clamp(0.0, 1.0);
                let (bx, bw, by) = (x + pill_r, w - 2.0 * pill_r, y + h - 3.5);
                c.rrect(bx, by, bw, 1.5, 0.75, WHITE, 0.10 * a);
                c.rrect(bx, by, bw * frac, 1.5, 0.75, WHITE, 0.40 * a);
            }
        }
        // the content sits where the shape is going and shows only inside the shape as it is now
        let shape_now = (x, y, w, h);
        if view == self.lay_view && self.lay_to.2 > 0.0 {
            self.lay_was = self.lay_to;
        }
        // going: it stays where it was and the shape folds over it as it fades
        let (x, y, w, h) = if view == self.lay_view && self.lay_to.2 > 0.0 {
            self.lay_to
        } else if self.lay_was.2 > 0.0 {
            self.lay_was
        } else {
            shape_now
        };
        let cut = ((x, y, w, h) != shape_now).then(|| {
            let outer = (x.min(shape_now.0), y.min(shape_now.1), (x + w).max(shape_now.0 + shape_now.2), (y + h).max(shape_now.1 + shape_now.3));
            self.canvas.save_outside((shape_now.0, shape_now.1, shape_now.0 + shape_now.2, shape_now.1 + shape_now.3), outer)
        });
        if a > 0.01 {
            match view {
                View::Pill => {
                    // beside a lyric the eyes show only if Settings → Music asks for them
                    let lyric_calm = self.tb_line.is_some() && self.music.extras & 4 == 0;
                    let eyes = (!eyes::off() && !lyric_calm).then(|| self.eyes());
                    let timer = self.timer_left();
                    // the old lyric line rolls away while the new one comes in (only when the pill shows a lyric)
                    let lp = self.lyric_p();
                    let roll = (self.tb_line.as_deref() == Some(self.lyr_at.1.as_str()) && !self.lyr_old.is_empty() && self.lyr_old != "\u{266a}")
                        .then(|| (self.lyr_old.as_str(), lp))
                        .filter(|r| r.1 < 1.0);
                    let side = self.pill_side.as_ref().map(|(s, ic)| (s.as_str(), *ic));
                    let kara = if self.tb_line.as_deref() == Some(self.lyr_at.1.as_str()) { self.lyr_k } else { 1.0 };
                    let opts = PillOpts { eyes, ctrl: self.ctrl_on, hover, line: self.tb_line.as_deref(), roll, kara, side, accent: self.liquid_on.then_some(music_acc), timer, shutdown: self.shutdown_left(), minimal: self.minimal, pins: &self.w_pinned, pins_left: self.w_left };
                    if self.nap && !self.line_thin && h < eyes::nap_size().1 + 8.0 {
                        // the little island: its eyes, and two paws holding on over its lower edge
                        let k = ((eyes::nap_size().1 + 8.0 - h) / 8.0).clamp(0.0, 1.0);
                        let e = self.eyes();
                        eyes::draw_nap(&mut self.canvas, e, (x, y, w, h), a * k);
                    } else if h < 16.0 {
                        // the thin line: a bright bar in it, so it shows over a dark page too
                        let k = ((16.0 - h) / 8.0).clamp(0.0, 1.0);
                        let bw = (w - 10.0).max(10.0);
                        let by = if self.taskbar { y + 1.5 } else { y + h - 4.0 };
                        self.canvas.rrect(x + (w - bw) / 2.0, by, bw, 2.5, 1.25, WHITE, a * 0.85 * k);
                    } else if self.pull > 16.0 {
                        draw_pull_hint(&mut self.canvas, (x, y, w, h), a, self.pull, self.taskbar);
                    } else {
                        draw_pill(&mut self.canvas, info, (x, y, w, h), a, t, &opts, &mut hits)
                    }
                }
                View::Call | View::Square => {
                    let accent = music_acc;
                    let tools = self.peek_tools();
                    let ctx = panel_ctx!(self, info, &tools, hover, lyric, accent, &self.hover_fx, self.tab);
                    if view == View::Call {
                        let secs = self.mic_since.map(|s| s.elapsed().as_secs()).unwrap_or(0);
                        let w2 = w - DOT_W * info.cam as u8 as f32;
                        let eyes = (!eyes::off()).then(|| self.eyes());
                        panel::draw_call(&mut self.canvas, &ctx, secs, eyes, (x, y, w2, h), a, &mut hits);
                        draw_dots(&mut self.canvas, &SysInfo { mic: false, ..info.clone() }, x + w - 16.0, y + h / 2.0, a);
                    } else {
                        panel::draw(&mut self.canvas, &ctx, (x, y + slide, w, h), a, &mut hits);
                        if self.undo.pending() && self.sheet.is_none() {
                            let (mx,my) = (x+w/2., y+slide+h-30.);
                            self.canvas.rrect(mx-88.,my-16.,176.,32.,16.,[42,43,51],a);
                            self.canvas.text(tr("Removed","Đã xoá"),mx-74.,my,11.,0.,0.5,WHITE,a);
                            self.canvas.rrect(mx-3.,my-12.,86.,24.,12.,[179,211,255],a);
                            self.canvas.text(tr("Undo","Hoàn tác"),mx+40.,my,12.,0.5,0.5,BLACK,a);
                            hits.add(mx-88.,my-16.,176.,32.,Hit::Undo);
                        }
                    }
                }
                View::Act(_) => {
                    if let Some(act) = &act {
                        let r = (x, y + slide * 0.5, w, h);
                        draw_act(&mut self.canvas, act, r, a);
                        if let Act::Alarm { .. } | Act::RecLong { .. } = act {
                            let rec = matches!(act, Act::RecLong { .. });
                            let hov = self.hovered();
                            for (snooze, (bx, by, bw, bh)) in alarm_buttons(r) {
                                let lit = hov == Some(Hit::AlarmBtn(snooze));
                                let (fill, al) = if snooze { (WHITE, if lit { 0.26 } else { 0.16 }) } else { (if rec { RED } else { TIMER_FOCUS }, if lit { 1.0 } else { 0.9 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = if rec && snooze { tr("Keep going", "Quay tiếp").to_string() } else if rec { tr("Stop", "Dừng").to_string() } else if snooze { format!("{} {}'", tr("Snooze", "Báo lại"), self.alarms[self.ringing_slot].delay) } else { tr("Stop", "Tắt").to_string() };
                                self.canvas.text(&label, bx + bw / 2.0, by + bh / 2.0, 13.0, 0.5, 0.5, if snooze || rec { WHITE } else { BLACK }, a);
                                hits.add(bx, by, bw, bh, Hit::AlarmBtn(snooze));
                            }
                        }
                        if let Act::Rec { .. } = act {
                            let (bx, by, br) = rec_pause_btn(r);
                            let lit = self.hovered() == Some(Hit::RecPause);
                            self.canvas.circle(bx, by, br, WHITE, a * if lit { 0.28 } else { 0.16 });
                            self.canvas.icon(if record::paused() { '\u{E768}' } else { '\u{E769}' }, bx, by, 10.5, WHITE, a);
                            hits.add(bx - br - 4.0, y, br + 28.0, h, Hit::RecPause);
                        }
                        if let Act::Clip { .. } = act {
                            // the whole card opens the video (or drags it out); the button shows it in its folder
                            hits.add(x, r.1, w, h, Hit::ClipCard);
                            let (bx, by, br) = clip_folder_btn(r);
                            let lit = self.hovered() == Some(Hit::ClipFolder);
                            self.canvas.circle(bx, by, br, WHITE, a * if lit { 0.24 } else { 0.12 });
                            if !self.canvas.icon('\u{E838}', bx, by, br * 0.9, WHITE, a * if lit { 1.0 } else { 0.8 }) {
                                self.canvas.circle(bx, by, 4.0, WHITE, a * 0.8);
                            }
                            hits.add(bx - br - 3.0, by - br - 3.0, 2.0 * br + 6.0, 2.0 * br + 6.0, Hit::ClipFolder);
                            // and one that makes a GIF of it
                            let (gx, gy, gw, gh) = clip_gif_btn(r);
                            let lit = self.hovered() == Some(Hit::ClipGif);
                            self.canvas.rrect(gx, gy, gw, gh, gh / 2.0, WHITE, a * if lit { 0.24 } else { 0.12 });
                            self.canvas.text("GIF", gx + gw / 2.0, gy + gh / 2.0, 11.5, 0.5, 0.5, WHITE, a * if lit { 1.0 } else { 0.8 });
                            hits.add(gx - 2.0, gy - 3.0, gw + 4.0, gh + 6.0, Hit::ClipGif);
                            // and one that cuts it shorter
                            let (tx, ty, tw, th) = clip_trim_btn(r);
                            let lit = self.hovered() == Some(Hit::ClipTrim);
                            self.canvas.circle(tx + tw / 2.0, ty + th / 2.0, tw / 2.0, WHITE, a * if lit { 0.24 } else { 0.12 });
                            if !self.canvas.icon(IC_CUT, tx + tw / 2.0, ty + th / 2.0, 13.5, WHITE, a * if lit { 1.0 } else { 0.8 }) {
                                self.canvas.circle(tx + tw / 2.0, ty + th / 2.0, 4.0, WHITE, a * 0.8);
                            }
                            hits.add(tx - 2.0, ty - 3.0, tw + 4.0, th + 6.0, Hit::ClipTrim);
                        }
                        let hov = self.hovered();
                        let pill = |c: &mut Canvas, hits: &mut Hits, (bx, by, bw, bh): (f32, f32, f32, f32), label: &str, col: Option<Rgb>, dim: f32, hit: Hit| {
                            let lit = hov == Some(hit) && dim >= 1.0;
                            c.rrect(bx, by, bw, bh, bh / 2.0, col.unwrap_or(WHITE), a * dim * if col.is_some() { if lit { 1.0 } else { 0.88 } } else if lit { 0.26 } else { 0.16 });
                            c.text(label, bx + bw / 2.0, by + bh / 2.0, 12.0, 0.5, 0.5, if col == Some(TIMER_FOCUS) { BLACK } else { WHITE }, a * dim.max(0.5));
                            hits.add(bx, by, bw, bh, hit);
                        };
                        if let Act::Device { eject: Some(_), .. } = act {
                            pill(&mut self.canvas, &mut hits, eject_btn(r), tr("Eject", "Rút"), None, 1.0, Hit::CardBtn(0));
                        }
                        if let Act::Remind { .. } = act {
                            for (id, at) in remind_buttons(r) {
                                let (label, col) = if id == REMIND_DONE { (tr("Done", "Xong").into(), Some(TIMER_FOCUS)) } else { (format!("{REMIND_AGAIN} {}", tr("min more", "phút nữa")), None) };
                                pill(&mut self.canvas, &mut hits, at, &label, col, 1.0, Hit::CardBtn(id));
                            }
                        }
                        if let Act::Event { link: Some(_), .. } = act {
                            pill(&mut self.canvas, &mut hits, join_btn(r), tr("Join", "Vào họp"), Some(TIMER_FOCUS), 1.0, Hit::CardBtn(0));
                        }
                        if let Act::Disk { low, sure } = act {
                            for (id, at, label) in disk_buttons(r, low, *sure) {
                                let col = match id {
                                    DISK_DELETE => Some(RED),
                                    DISK_BIN => Some(TIMER_FOCUS),
                                    _ => None,
                                };
                                pill(&mut self.canvas, &mut hits, at, label, col, 1.0, Hit::CardBtn(id));
                            }
                        }
                        if let Act::Trim { len, ends, .. } = act {
                            let l = trim_layout(r);
                            // Save wakes up once something is cut off
                            let some = *len > 0.0 && ends.1 - ends.0 < len - 0.05;
                            for (save, at) in l.buttons {
                                let (label, col) = if save { (tr("Save", "Lưu"), Some(TIMER_FOCUS)) } else { (tr("Cancel", "Huỷ"), None) };
                                pill(&mut self.canvas, &mut hits, at, label, col, if save && !some { 0.35 } else { 1.0 }, Hit::CardBtn(save as u8));
                            }
                            // (the ends can be caught a little outside the strip; `slide` takes 6 px off each side)
                            let (bx, by, bw, bh) = l.strip;
                            hits.add(bx - 6.0, by - 8.0, bw + 12.0, bh + 14.0, Hit::Trim);
                        }
                        if let Act::Notif { title, body, .. } = act {
                            if let Some(code) = otp::code(title, body) {
                                pill(&mut self.canvas, &mut hits, code_btn(r), &format!("{} {code}", tr("Copy", "Chép")), Some(TIMER_FOCUS), 1.0, Hit::CardBtn(0));
                            }
                            // the bell with a slash: no more from this app (the rest of the card opens it)
                            let (bx, by, br) = notif_mute_btn(r);
                            let lit = self.hovered() == Some(Hit::NotifMute);
                            self.canvas.circle(bx, by, br, WHITE, a * if lit { 0.22 } else { 0.10 });
                            if !self.canvas.icon('\u{E7ED}', bx, by, br * 0.95, WHITE, a * if lit { 1.0 } else { 0.7 }) {
                                self.canvas.text("×", bx, by, br * 1.2, 0.5, 0.5, WHITE, a * 0.8);
                            }
                            hits.add(bx - br - 3.0, by - br - 3.0, 2.0 * br + 6.0, 2.0 * br + 6.0, Hit::NotifMute);
                        }
                        if let Act::Qr { link, ocr, .. } = act {
                            let hov = self.hovered();
                            for (b, (bx, by, bw, bh)) in qr_buttons(r, *link) {
                                let lit = hov == Some(Hit::QrBtn(b));
                                let (fill, al) = if b == 0 { (GREEN, if lit { 1.0 } else { 0.85 }) } else { (WHITE, if lit { 0.26 } else { 0.16 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = [tr("Open", "Mở"), if *ocr { tr("Get text", "Lấy chữ") } else { tr("Copy", "Copy") }, tr("Close", "Đóng")][b as usize];
                                self.canvas.text(label, bx + bw / 2.0, by + bh / 2.0, 12.5, 0.5, 0.5, if b == 0 { BLACK } else { WHITE }, a);
                                hits.add(bx, by, bw, bh, Hit::QrBtn(b));
                            }
                        }
                        if let Act::Offer { .. } = act {
                            let hov = self.hovered();
                            for (yes, (bx, by, bw, bh)) in offer_buttons(r) {
                                let lit = hov == Some(Hit::Offer(yes));
                                let (fill, al) = if yes { (GREEN, if lit { 1.0 } else { 0.85 }) } else { (WHITE, if lit { 0.26 } else { 0.16 }) };
                                self.canvas.rrect(bx, by, bw, bh, bh / 2.0, fill, a * al);
                                let label = if yes { tr("Accept", "Nhận") } else { tr("Decline", "Từ chối") };
                                self.canvas.text(label, bx + bw / 2.0, by + bh / 2.0, 12.5, 0.5, 0.5, if yes { BLACK } else { WHITE }, a);
                                hits.add(bx, by, bw, bh, Hit::Offer(yes));
                            }
                        }
                    }
                }
            }
        }
        if let Some(cut) = cut {
            self.canvas.restore_outside(cut);
        }
        let (x, y, w, h) = shape_now;
        if self.taskbar && self.tb_light && self.tb_color.is_some() && k == 0.0 {
            // light taskbar: the white text and icons turn dark
            self.canvas.invert_grays(x - 4.0, y - 4.0, w + 8.0, h + 8.0);
        }
        // hit rects only count once the content is (almost) in place
        self.hits = if a > 0.6 { hits } else { Hits(Vec::new()) };
        if let Some(said) = self.canvas.heard.take() {
            // a card that came up is read out (not one that only counts, like the volume)
            let news = a > 0.6 && !self.open && self.act.as_ref().is_some_and(|x| !matches!(x.0, Act::Volume { .. } | Act::Rec { .. } | Act::Voice { .. } | Act::Progress { done: false, .. } | Act::Trim { .. } | Act::Drop { .. }));
            reader::publish(0, self.hwnd, said, &self.hits.0, shape_now, self.canvas.scale, self.crop.get(), Some(self.open), news);
        }
    }

    /// Copy the RGBA (premultiplied) canvas into the DIB as BGRA and push it to the layered window.
    pub(super) fn present(&self) {
        let pm = &self.canvas.pm;
        let (w, h) = (pm.width() as i32, pm.height() as i32);
        let src = pm.data();
        // the DIB section is page-aligned: whole pixels
        let dst = unsafe { std::slice::from_raw_parts_mut(self.dib_bits as *mut u32, src.len() / 4) };
        // convert to BGRA and find the box around everything drawn (alpha > 0)
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, -1, -1);
        let (r0, r1) = self.rows_now;
        let (r0, r1) = (r0.min(h as usize), r1.min(h as usize));
        let row = w as usize;
        let (mut top, mut end) = self.changed.get();
        for y in r0..r1 {
            let mut diff = 0u32;
            // a branch-free swap the compiler turns into SIMD, then the drawn span of the row
            // found from both ends (most rows are mostly clear)
            let s = &src[y * row * 4..(y + 1) * row * 4];
            let d = &mut dst[y * row..(y + 1) * row];
            for (d, s) in d.iter_mut().zip(s.chunks_exact(4)) {
                let v = u32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                let new = (v & 0xFF00_FF00) | ((v >> 16) & 0xFF) | ((v & 0xFF) << 16);
                diff |= *d ^ new;
                *d = new;
            }
            if diff != 0 {
                top = top.min(y as i32);
                end = end.max(y as i32 + 1);
            }
            let alpha = |p: &u32| p >> 24 != 0;
            let span = d.iter().position(alpha).map(|f| (f, d.iter().rposition(alpha).unwrap_or(f)));
            if let Some((first, last)) = span {
                x0 = x0.min(first as i32);
                x1 = x1.max(last as i32);
                y0 = y0.min(y as i32);
                y1 = y as i32;
            }
        }
        // nothing drawn (hidden): keep a 1 px clear window rather than none
        let (x0, y0, cw, ch) = if x1 < 0 { (0, 0, 1, 1) } else { (x0, y0, x1 - x0 + 1, y1 - y0 + 1) };
        self.crop.set((x0, y0));
        self.crop_size.set((cw, ch));
        reader::moved(self.hwnd, (x0, y0));
        // the same pixels as on screen (a redraw that changed nothing visible): push() skips
        // the copy to the screen unless the window moved or faded
        self.changed.set((top, end));
        self.fresh.set(self.fresh.get() || top < end);
        self.push();
    }

    /// Put the last drawn picture on screen at the current fade and slide (no redraw: cheap
    /// enough for every frame of the appear / peek fades).
    pub(super) fn push(&self) {
        let (x0, y0) = self.crop.get();
        let (cw, ch) = self.crop_size.get();
        let (ox, oy) = self.origin();
        // ease out when coming in, in when going: quick to notice, soft to land
        let a = self.appear.clamp(0.0, 1.0);
        let e = 1.0 - (1.0 - a).powi(3);
        // slide toward the edge it lives on: down into the taskbar, up into the screen's top
        let slide = ((1.0 - e) * APPEAR_SLIDE * self.canvas.scale).round() as i32;
        let oy = if self.taskbar { oy + slide } else { oy - slide };
        let peek = 255.0 + (40.0 - 255.0) * self.peek_k;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (peek * e).round().clamp(0.0, 255.0) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let put = (ox + x0, oy + y0, x0, y0, cw, ch, blend.SourceConstantAlpha);
        if !self.fresh.get() && self.pushed.get() == Some(put) {
            return;
        }
        unsafe {
            let screen = GetDC(None);
            // the same place and size: only the rows that changed are copied
            let (top, end) = self.changed.get();
            let rows = RECT { left: 0, top: (top - y0).max(0), right: cw, bottom: (end - y0).min(ch) };
            let part = self.pushed.get() == Some(put) && rows.top < rows.bottom;
            let (at, size, from) = (POINT { x: ox + x0, y: oy + y0 }, SIZE { cx: cw, cy: ch }, POINT { x: x0, y: y0 });
            let updated = UpdateLayeredWindowIndirect(self.hwnd, &UPDATELAYEREDWINDOWINFO {
                cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
                hdcDst: screen,
                pptDst: &at,
                psize: &size,
                hdcSrc: self.dib_dc,
                pptSrc: &from,
                pblend: &blend,
                dwFlags: ULW_ALPHA,
                prcDirty: if part { &rows } else { std::ptr::null() },
                ..Default::default()
            }).ok();
            ReleaseDC(None, screen);
            self.fresh.set(updated.is_err());
            if updated.is_ok() {
                self.pushed.set(Some(put));
                self.changed.set((i32::MAX, 0));
            }
        }
    }
}
