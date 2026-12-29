//! One step of the island: read input, move springs, decide what to draw next.

use super::*;

impl App {
    /// Tell the ones outside the island what plays: screen time, Discord.
    fn step_playing(&mut self, info: &SysInfo) {
        // screen time: what plays behind counts as that app's time in the background
        usage::set_playing(info.media.as_ref().filter(|m| m.playing).map(|m| m.source.as_str()));
        // Discord: the song playing (not paused, not hidden by the user) on your profile
        discord::show(info.media.as_ref().filter(|m| m.playing && !m.title.is_empty()).map(|m| discord::Song {
            video_url: m.video_url.clone(),
            avatar: m.avatar.clone(),
            title: m.title.clone(),
            artist: m.artist.clone(),
            source: m.source.clone(),
            position: m.position_now(),
            duration: m.duration,
            at: Instant::now(),
        }));
        let sung = if discord::lyrics_on() && info.media.as_ref().is_some_and(|m| m.playing) { self.lyric_ahead(info) } else { None };
        discord::line(sung);
    }

    /// Advance + redraw. Tells the frame loop how fast it needs to run.
    pub(super) fn tick(&mut self) -> Motion {
        // the QR tile's Scan | Make closes with the panel
        if !self.open {
            self.home_layout.qr = false;
            mixer::show(false);
        }
        if !self.open || self.tab != panel::T_CONTROLS {
            panel::OFF_OPEN.store(false, Ordering::Relaxed);
            if panel::arranging() > 0 { self.arrange(0); }
        }
        if !self.open || self.tab != panel::T_LOVE {
            panel::love_days(false);
        }
        palette::set_open(self.open && self.tab == panel::T_ASK && self.desk.page == 0);
        mixer::set_live(self.open && self.tab == panel::T_CONTROLS && mixer::shown());
        if let Some(failed) = self.undo.expire() {
            self.dirty = true;
            if failed > 0 {
                self.show(Act::Info { icon: '\u{E7BA}', label: tr("Could not delete", "Không xoá được").into(),
                    state: format!("{failed} file"), on: false });
            }
        }
        if !self.open || self.tab != panel::T_MIRROR || self.user_hidden || self.quitting
            || self.fs_hidden || self.sw.is_some() || self.sheet.is_some() {
            camera::stop();
        }
        self.check_profile();
        // dt: the eyes, the liquid edge (they kept moving on a timer); adt: springs and fades
        let (dt, adt) = self.clock.next(self.waited);
        let adt=adt*extras::speed();

        while let Ok(e) = self.events.try_recv() {
            self.on_event(e);
        }
        self.poll_keys();
        self.check_fullscreen();
        // (before it is settled whether a full-screen app hides the island: a recording can start,
        // and say how long it has run, an alarm ring and a shutdown ask, over a game too)
        self.step_shutdown();
        self.step_music_off();
        if !self.user_hidden {
            self.step_alarms();
            // (told after the full-screen app, unless the island may come up over it)
            if !self.fs_cover || fs_dynamic() {
                self.step_timer();
                self.step_todos();
                self.step_love();
            }
        }
        self.step_recording();
        self.settle_fullscreen();
        self.step_drop_catch();
        // Debug: env ISLAND_CLOSE=<ms> (with ISLAND_SNAP) closes the panel once, that long after start
        if events::debug("ISLAND_SNAP").is_some() {
            static DONE: AtomicBool = AtomicBool::new(false);
            thread_local!(static AT: Option<Instant> = std::env::var("ISLAND_CLOSE").ok().and_then(|v| v.parse().ok()).map(|ms| Instant::now() + Duration::from_millis(ms)));
            if AT.with(|t| t.is_some_and(|t| Instant::now() >= t)) && !DONE.swap(true, Ordering::Relaxed) {
                self.open = false;
            }
        }
        // Debug: env ISLAND_CLIP_SCROLL=<from>,<to> (rows) glides the Clipboard list 4 s in, to see it with ISLAND_SNAP
        if self.start.elapsed() > Duration::from_secs(4) {
            static GLIDED: AtomicBool = AtomicBool::new(false);
            if let Some((from, to)) = events::debug("ISLAND_CLIP_SCROLL").and_then(|v| v.split_once(',').and_then(|(f, t)| Some((f.parse::<f32>().ok()?, t.parse::<usize>().ok()?)))) {
                if !GLIDED.swap(true, Ordering::Relaxed) {
                    // an empty history (a test run): rows to scroll through
                    if self.clips.is_empty() {
                        self.clips = (1..=14).map(|i| clip::Item::text(format!("Clip row {i}"))).collect();
                    }
                    self.clip_shown = from;
                    self.clip_scroll = to;
                    self.clip_glide = true;
                }
            }
        }
        if let Some((_, mode)) = self.snap_at.filter(|(t, _)| Instant::now() >= *t) {
            self.snap_at = None;
            snap::open(monitor_under_cursor().unwrap_or(self.mon_rect), mode);
        }
        if self.shot_at.is_some_and(|t| Instant::now() >= t) {
            self.shot_at = None;
            self.take_shot();
        }
        self.step_drag(adt);
        let appearing = self.step_appear(adt);
        if self.quitting && self.appear <= 0.0 {
            unsafe {
                let _ = DestroyWindow(self.hwnd);
            }
            return Motion::Still;
        }
        self.update_peek();
        let peek_to = if self.peek { 1.0 } else { 0.0 };
        let peeking = self.peek_k != peek_to;
        if peeking {
            let step = adt / PEEK_FADE;
            self.peek_k = if peek_to > self.peek_k { (self.peek_k + step).min(1.0) } else { (self.peek_k - step).max(0.0) };
        }
        // debug: ISLAND_CRASH=1 panics 3 s in, to try the crash log and the restart
        if events::debug("ISLAND_CRASH").is_some() && self.start.elapsed() > Duration::from_secs(3) {
            panic!("ISLAND_CRASH test");
        }
        // debug: ISLAND_FLIP=1 flips "Restart after a crash" 3 s in, as the settings switch does
        // (the new mig starts without the variable, so it happens once)
        if events::debug("ISLAND_FLIP").is_some() && std::env::var_os("ISLAND_FLIP").is_some() && self.start.elapsed() > Duration::from_secs(3) {
            unsafe { std::env::remove_var("ISLAND_FLIP") };
            self.apply_setting(panel::Setting::AutoRestart);
        }
        self.step_hold();
        // popped up over a full-screen game: clicks go on to the game, except on what waits for one
        let answer = matches!(self.act, Some((Act::Alarm { .. } | Act::Offer { .. } | Act::Qr { .. } | Act::RecLong { .. } | Act::Trim { .. } | Act::Disk { .. }, _)));
        self.set_click_through(self.peek || (self.fs_popup && !answer));
        self.step_extras();
        // (hidden too: the time to keep the computer awake runs out under a full-screen film)
        self.step_tools();
        if !self.shown {
            // (a game over the island: the song goes on, on Discord too)
            let info = self.info.lock().unwrap().clone();
            self.step_playing(&info);
            self.greeting = None;
            spectrum::want(false);
            self.charts = false;
            self.open = false;
            self.act = None;
            return Motion::Still;
        }
        // a recording's tray card (or its "still recording" card) waits while the cursor is on it
        let over = self.mouse.is_some_and(|m| self.contains(m, 0.0));
        if let Some((Act::Clip { .. } | Act::RecLong { .. } | Act::Disk { .. } | Act::Device { eject: Some(_), .. }, until)) = &mut self.act {
            if over {
                *until = (*until).max(Instant::now() + Duration::from_secs(2));
            }
        }
        if self.act.as_ref().is_some_and(|(_, until)| Instant::now() >= *until) {
            self.act = None;
            self.dirty = true;
        }
        // Ask box: typing ends when the panel closes or leaves the tab; collect a late answer
        // (waiting for a new hotkey on the settings page holds the keyboard too)
        if !self.open || self.tab != panel::T_HOME {
            self.home_layout.edit = None;
            if matches!(self.w_edit, Some(panel::home::GREETING | panel::home::QR_EDIT)) { self.ask_blur(); }
        }
        if matches!(self.w_edit, Some(calendar::EDIT | weather::EDIT)) && self.tab!=panel::T_WEATHER { self.ask_blur(); }
        if self.w_edit.is_some_and(love::is_field) && !matches!(self.tab, panel::T_LOVE | panel::T_WIDGET) { self.ask_blur(); }
        if self.w_edit == Some(weather::EDIT) { weather::search(&self.w_text); }
        let typing_tab = matches!(self.tab, panel::T_ASK | panel::T_TRANSLATE | panel::T_TODO | panel::T_CLIP | panel::T_WIDGET)
            || matches!(self.w_edit, Some(panel::home::GREETING | panel::home::QR_EDIT))
            || (self.tab == panel::T_WEATHER && matches!(self.w_edit, Some(calendar::EDIT | weather::EDIT)))
            || (self.tab == panel::T_LOVE && self.w_edit.is_some_and(love::is_field))
            || (self.tab == panel::T_SETTINGS && self.hk_edit.is_some())
            // a number field (volume, size, the timer...) can be on any page
            || self.w_edit.is_some_and(|k| k >= panel::N_VOL);
        if self.ask_focus && !self.sw_typing && (!self.open || !typing_tab) {
            self.ask_blur();
        }
        if self.desk.poll(){self.dirty=true;}
        // the translator: typing paused, or its translation came
        if self.tr_due.is_some_and(|t| Instant::now() >= t) {
            self.tr_start();
        }
        if let Some(r) = self.tr_rx.as_ref().map(|rx| rx.try_recv()) {
            match r {
                Ok(Some((out, from, to))) => {
                    self.tr_out = out;
                    self.tr_from = from;
                    if let Some(i) = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == to) {
                        self.tr_tl = i + 1;
                    }
                    self.tr_rx = None;
                }
                Ok(None) => {
                    self.tr_out = tr("Could not translate: check the connection", "Không dịch được: kiểm tra kết nối mạng").into();
                    self.tr_from.clear();
                    self.tr_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.tr_rx = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            self.dirty = true;
        }
        if let Some((r, copy)) = ask::take_result() {
            // a translation also goes on the clipboard, ready to paste
            if copy {
                clip::write_text(self.hwnd, &r);
            }
            self.ask_answer = r;
            self.dirty = true;
        }

        // Click outside the open square closes it (polled globally: those clicks never reach us).
        let down = sys::left_down();
        if down && !self.was_down && self.open && self.dragging.is_none() && !self.cursor_over(2.0) {
            self.open = false;
        }
        self.was_down = down;

        // a shelf file read for the preview sheet
        if let Some(p) = self.peek_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.peek_rx = None;
            self.sheet = Some(p);
            self.peek_zoom = 1.0;
            self.peek_anchor = None;
            self.peek_pan = (0.5, 0.5);
            self.dirty = true;
        }
        if let Some(files) = self.send_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.send_rx = None;
            self.send_to_phone(files);
        }
        // files picked with the shelf's "Add files": on the shelf, as if dropped there
        if let Some(files) = self.shelf_pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.shelf_pick_rx = None;
            for f in files.into_iter().rev() {
                shelf::add(f);
            }
            self.user_hidden = false;
            self.open = true;
            self.tab = panel::T_SHELF;
            self.shelf_filter = shelf::FILTER_ALL;
            self.shelf_scroll = 0.0;
            self.dirty = true;
        }
        if let Some(path) = self.pin_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pin_rx = None;
            pins::add(path);
            self.open = true;
            self.dirty = true;
        }
        if let Some(path) = self.conv_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.conv_rx = None;
            self.open_converter(vec![path]);
            self.open = true;
            self.dirty = true;
        }
        if let Some((second, path)) = self.love_pick_rx.as_ref().and_then(|(second, rx)| Some((*second, rx.try_recv().ok()?))) {
            self.love_pick_rx = None;
            if second.is_none() {
                love_pic::choose(path);
                panel::love_shot(true);
            } else if let Err(e) = love::keep_picture(second == Some(true), &path) {
                events::log(&format!("love picture: {e}"));
                self.show(Act::Info { icon: love::IC_HEART, label: tr("Day count", "Đếm ngày").into(), state: tr("Could not read that picture", "Không đọc được ảnh này").into(), on: false });
            }
            // (choosing the picture took the island's place: back to the page)
            self.open = true;
            self.dirty = true;
        }
        if let Some(path) = self.mirror_pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.mirror_pick_rx = None;
            camera_bg::set_file(&path);
            camera_bg::set_mode(camera_bg::PICTURE);
            self.dirty = true;
        }
        // the background picture picked in the file dialog: kept among the user's pictures
        if let Some(path) = self.pick_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.pick_rx = None;
            self.music.file = backdrop::keep_own(&path);
            self.music.files = backdrop::own_files();
            self.music.backdrop = backdrop::OWN;
            reg::set_string("BackdropFile", &self.music.file);
            reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::OWN as u32);
            self.dirty = true;
        }
        let mut info = self.info.lock().unwrap().clone();
        // Debug: the lyrics demo plays a make-believe song (purple cover) whatever really plays
        if events::debug("ISLAND_LYRICS_DEMO").is_some() {
            let cover: Vec<u8> = (0..sys::COVER_PX * sys::COVER_PX)
                .flat_map(|i| {
                    let t = (i % sys::COVER_PX) as f32 / sys::COVER_PX as f32;
                    [(120.0 + 90.0 * t) as u8, 60, (230.0 - 60.0 * t) as u8, 255]
                })
                .collect();
            info.media = Some(sys::Media {
                video_url: None,
                avatar: None,
                title: "Demo".into(),
                artist: "mig".into(),
                playing: true,
                position: 0.0,
                duration: 0.0,
                sampled: Instant::now(),
                cover: Some(std::sync::Arc::new(cover)),
                source: "Spotify".into(),
                players: 2,
                shuffle: Some(true),
                repeat: Some(2),
            });
        }
        match (info.mic, self.mic_since) {
            (true, None) => self.mic_since = Some(Instant::now()),
            (false, Some(_)) => self.mic_since = None,
            _ => {}
        }
        let playing_now = info.media.as_ref().is_some_and(|m| m.playing);
        // the current lyric line rides in the pill (taskbar: the title when there is none)
        self.tb_line = if playing_now && !self.ctrl_on {
            let lyric = self.lyric_lines(&info).map(|l| l.cur).filter(|l| l != "\u{266a}");
            let m = info.media.as_ref().unwrap();
            if self.taskbar {
                Some(lyric.unwrap_or_else(|| if m.artist.is_empty() { m.title.clone() } else { format!("{} \u{2014} {}", m.title, m.artist) }))
            } else {
                lyric
            }
        } else {
            None
        };
        // the pill fits each line; with the buttons up it keeps the width it had
        // like a music app's mini player: the time and the temperature ride beside the lyric
        // only what Settings → Music asks for (by default the lyric alone)
        let ex = self.music.extras;
        self.pill_side = self.tb_line.as_ref().and_then(|_| {
            let wt = if ex & 2 != 0 { self.weather.lock().unwrap().clone() } else { None };
            let time = if ex & 1 != 0 { info.clock.clone() } else { String::new() };
            match wt {
                Some(w) => Some((format!("{}  {}°", time, w.temp.round() as i32), Some(panel::weather_icon(&w)))),
                None => (!time.is_empty()).then_some((time, None)),
            }
        });
        if let Some(l) = &self.tb_line {
            let eyes_w = if eyes::off() || ex & 4 == 0 { 0.0 } else { 30.0 };
            let side_w = self.pill_side.as_ref().map_or(0.0, |(s, ic)| self.canvas.text_width(s, 12.5) + if ic.is_some() { 17.0 } else { 0.0 } + 18.0);
            self.line_w = Some((42.0 + self.canvas.text_width(l, 13.0) + 50.0 + eyes_w + side_w).clamp(PILL_LINE_MIN, PILL_LINE_MAX + eyes_w + side_w));
        } else if !self.ctrl_on || !playing_now {
            self.line_w = None;
        }
        if self.hover_mode {
            self.step_hover_open(down);
        } else {
            self.hover_since = None;
            self.hover_opened = false;
            self.tab_hover = None;
        }
        self.step_reminders(&info);
        self.step_widgets(&info);
        self.step_playing(&info);
        // the ringing alarm also runs across the screen, over full-screen games and videos too
        let ring = match &self.act {
            Some((Act::Alarm { label, time }, _)) if self.ringing => Some((time.clone(), label.clone())),
            _ => None,
        };
        banner::sync(ring.as_ref().map(|(t, l)| (t.as_str(), l.as_str(), self.alarms[self.ringing_slot].still)));
        let dots = info.mic as u8 + info.cam as u8;
        // the thin line: up while the cursor is on it (and a moment after), an activity shows or
        // the panel is open; else a line at the edge
        if self.fs_line {
            if self.mouse.is_some_and(|m| self.contains(m, 6.0)) && cursor_free() {
                self.line_seen = Some(Instant::now());
            }
            let awake = self.line_seen.is_some_and(|t| t.elapsed() < Duration::from_millis(LINE_STAY_MS));
            if awake {
                // keep the frames coming, to fold back once it is left
                self.dirty = true;
            }
            self.line_thin = !awake && !self.open && self.act.is_none() && self.switch.is_none() && self.sw.is_none();
        } else {
            self.line_thin = false;
        }
        // "Shrink when not in use": at the top edge, left alone a while, a little pair of eyes;
        // the cursor on it (or a click) brings the island back, for a while after it leaves
        let over = self.mouse.is_some_and(|m| self.contains(m, 6.0)) && cursor_free();
        if over {
            self.nap_seen = Some(Instant::now());
        }
        let in_use = over
            || self.open
            // music playing: the island shows it, it does not shrink away
            || (info.media.as_ref().is_some_and(|m| m.playing) && events::debug("ISLAND_NAP_SNAP").is_none())
            || self.act.is_some()
            || self.switch.is_some()
            || self.sw.is_some()
            || self.moving.is_some()
            || self.dragging.is_some()
            || self.pull > 0.0
            || self.mic_since.is_some()
            || self.timer_left().is_some()
            || self.nap_seen.is_some_and(|t| t.elapsed() < NAP_STAY);
        if in_use || !nap_on() || self.taskbar || self.line_thin {
            self.nap_used = Instant::now();
        }
        let nap = self.nap_used.elapsed() >= NAP_IDLE;
        if self.nap && !nap {
            self.nap_woke = Some(Instant::now());
        }
        if nap != self.nap {
            self.nap = nap;
            self.dirty = true;
        }
        let (target_view, target) = if self.line_thin {
            (View::Pill, (LINE_W, LINE_H))
        } else if self.nap {
            (View::Pill, eyes::nap_size())
        } else if self.switch.is_some() {
            // switching edges: shrink to a dot on the way out
            (View::Pill, (PILL_H, PILL_H))
        } else if self.open {
            let home = self.tab == panel::T_HOME;
            let big = self.music.big || !self.music.home_wide;
            // every tab the same size: wide like Home, or compact like Controls (Home's compact
            // card with music playing keeps its own wide, short shape)
            // (the same height on every tab: switching tabs never resizes the panel up and down)
            (View::Square, if self.music.home_wide || (self.tab==panel::T_ASK && self.desk.page!=0) { HOME_WIDE } else if home && info.media.is_some() && big { (MUSIC_WIDE.0, SQUARE.1) } else { SQUARE })
        } else if let Some((a, _)) = &self.act {
            self.act_draw = Some(a.clone());
            if let (Some((start,at)),Some(Act::Progress{pct:Some(p),..}))=(self.progress_from,&mut self.act_draw){
                let k=(at.elapsed().as_secs_f32()/0.32).min(1.);
                *p=start+(*p-start)*(1.-(1.-k).powi(3));
            }
            // taskbar mode: activities stretch sideways inside the taskbar, pill-high
            let (w, h) = a.size();
            (View::Act(a.kind()), if self.taskbar && !lifts(a.kind()) { (w, PILL_H) } else { (w, h) })
        } else if self.mic_since.is_some() {
            (View::Call, (PILL_CALL_W + DOT_W * info.cam as u8 as f32, PILL_H))
        } else {
            // paused music counts as idle: the eyes come back, the bars only show while playing
            let playing = info.media.as_ref().is_some_and(|m| m.playing);
            // the wide taskbar music pill keeps its width when the buttons come up, so it never
            // shrinks out from under the cursor (which would drop the hover and grow it back, in a loop)
            let base = if playing {
                self.line_w.unwrap_or(PILL_MUSIC_W)
            } else if self.minimal && self.timer.is_none() && self.shutdown_at.is_none() && !eyes::off() {
                PILL_MIN_W
            } else {
                PILL_IDLE_W
            };
            let base = if self.ctrl_on { base.max(PILL_CTRL_W) } else { base };
            let pins_w = widgets::pins_width(&self.canvas, &self.w_pinned);
            (View::Pill, (base + DOT_W * dots as f32 + pins_w, PILL_H))
        };

        // taskbar mode: the open panel floats above the taskbar
        let up = match target_view { View::Square => true, View::Act(k) => lifts(k), _ => false };
        let lift_to = if self.taskbar && up { self.float_lift() } else { 0.0 };
        let drop_to = if self.switch.is_some() { self.hide_dist() } else { 0.0 };
        // taskbar mode: a wide activity or the panel slides along the taskbar into free space
        let nudge_to = match target_view {
            View::Act(_) | View::Square | View::Pill if self.taskbar && self.moving.is_none() => {
                let s = self.canvas.scale;
                let c = self.home.0 + self.canvas.pm.width() as i32 / 2;
                let half = ((target.0 / 2.0 + 6.0) * s) as i32;
                taskbar::clear_center(c, half, self.mon_rect).map_or(0.0, |nc| (nc - c) as f32 / s)
            }
            _ => 0.0,
        };

        // Fixed small sub-steps: identical motion no matter how uneven the frame times are.
        const SUB: f32 = 1.0 / 480.0;
        // the shape changes like a notch's transition (switching edges keeps its own motion)
        let notch = self.switch.is_none();
        if notch {
            self.w.aim(target.0);
            self.h.aim(target.1);
            self.lift.aim(lift_to);
        }
        if sys::reduce_motion() && notch {
            self.w.snap(target.0);
            self.h.snap(target.1);
            self.lift.snap(lift_to);
        }
        let mut left = adt;
        while left > 0.0 {
            let s = left.min(SUB);
            if notch {
                self.w.step_shape(target.0, s);
                self.h.step_shape(target.1, s);
                self.lift.step_shape(lift_to, s);
            } else {
                self.w.step(target.0, s);
                self.h.step(target.1, s);
                self.lift.step(lift_to, s);
            }
            self.nudge.step(nudge_to, s);
            // wait for the dot to shrink a little before it starts sliding out
            if self.switch.is_none() || self.w.pos < target.0 + 40.0 {
                self.drop.step(drop_to, s);
            }
            left -= s;
        }
        if let Some(change) = self.switch {
            if self.drop.pos >= drop_to - 1.0 {
                self.finish_switch(change);
            }
        }
        let drop_to = if self.switch.is_some() { self.hide_dist() } else { 0.0 };
        let settled = self.w.settled(target.0)
            && self.h.settled(target.1)
            && self.lift.settled(lift_to)
            && self.drop.settled(drop_to)
            && self.nudge.settled(nudge_to)
            && self.switch.is_none();
        if settled {
            self.w.snap(target.0);
            self.h.snap(target.1);
            self.lift.snap(lift_to);
            self.drop.snap(drop_to);
            self.nudge.snap(nudge_to);
        }
        let px = (self.nudge.pos * self.canvas.scale).round() as i32;
        if px != self.nudge_px {
            // the window moves with the next present()
            self.nudge_px = px;
            self.dirty = true;
        }

        // Content: old content fades out fast, the new one fades in once the shape is close.
        if sys::reduce_motion() {
            // no fades either: the new content at once
            self.view = target_view;
            self.content_a = 1.0;
        }
        if self.view != target_view {
            self.content_a = (self.content_a - adt * 12.0).max(0.0);
            if self.content_a == 0.0 {
                self.view = target_view;
                if target_view == View::Square {
                    self.pop_at = self.clock.at;
                }
            }
        } else {
            // laid out where the shape is going, it can show while the shape still grows
            // (a notch fades its page in over ~0.3 s, starting early in the motion)
            self.content_a = (self.content_a + adt * 4.0).min(1.0);
        }
        self.lay_view = target_view;
        self.lay_to = if self.switch.is_some() { self.shape() } else { self.shape_for(target.0, target.1, lift_to) };
        let fading = self.view != target_view || self.content_a < 1.0;
        // a tab change: the highlight slides over and the new page eases in
        if self.tab != self.tab_shown {
            self.tab_from = if self.open && self.view == View::Square { self.tab_shown } else { self.tab };
            self.tab_shown = self.tab;
            self.tab_at = self.clock.at;
            if let Some(p) = self.last_page.get_mut(panel::group_of(self.tab) as usize) {
                *p = self.tab;
            }
        }
        // a pinned app hopped: the panel folds once it has landed
        if let Some((_, at)) = self.hop {
            if self.clock.at.saturating_duration_since(at).as_secs_f32() >= HOP_SECS || !self.open {
                self.hop = None;
                self.open = false;
            }
            self.dirty = true;
        }
        let since = self.clock.at.saturating_duration_since(self.pop_at.max(self.tab_at)).as_secs_f32();
        let pressing = self.pressed.is_some_and(|(_, at)| self.clock.at.saturating_duration_since(at).as_secs_f32() * extras::speed() < panel::PRESS_SECS);
        let tab_moving = (self.open && self.tab==panel::T_ASK && !sys::reduce_motion() && self.desk.changed.is_some_and(|t|t.elapsed().as_secs_f32()*extras::speed()<0.32)) || self.tab_progress() < 1.0 || (self.view == View::Square && since * extras::speed() < panel::POP_SECS) || pressing || panel::motion_busy(panel::NS_ISLAND);
        if tab_moving {
            self.dirty = true;
        }
        // hover highlights fade in and out instead of switching at once
        let fx_moving = self.step_hover_fx(adt);
        // the preview sheet glides to where the wheel sent it
        let peek_moving = if self.peek_glide {
            self.peek_glide = vsync::glide(&mut self.peek_shown, self.peek_scroll, adt, 0.06);
            self.dirty = true;
            self.peek_glide
        } else {
            if self.peek_shown != self.peek_scroll {
                self.peek_shown = self.peek_scroll;
                self.dirty = true;
            }
            false
        };
        if fx_moving {
            self.dirty = true;
        }
        let zoom_moving = self.step_peek_zoom(adt);
        // the Clipboard list glides a row per notch
        let to = self.clip_scroll.min(self.clip_max.get()) as f32;
        let clip_moving = if self.clip_glide {
            self.clip_glide = vsync::glide_to(&mut self.clip_shown, to, adt, 0.06, 0.01);
            self.dirty = true;
            self.clip_glide
        } else {
            if self.clip_shown != to {
                self.clip_shown = to;
                self.dirty = true;
            }
            false
        };
        if !self.open || self.tab != panel::T_PHONE {
            self.phone_zoom = false;
        }
        if !self.open || self.tab != panel::T_SHELF {
            self.shelf_selection = None;
        }
        let to = self.shelf_scroll.min(self.shelf_max.get());
        let shelf_moving = if self.shelf_glide {
            self.shelf_glide = vsync::glide_to(&mut self.shelf_shown, to, adt, 0.06, 0.3);
            self.dirty = true;
            self.shelf_glide
        } else {
            if self.shelf_shown != to {
                self.shelf_shown = to;
                self.dirty = true;
            }
            false
        };
        let animating = !settled || fading || tab_moving || fx_moving || peek_moving || zoom_moving || clip_moving || shelf_moving;

        let playing = info.media.as_ref().is_some_and(|m| m.playing);
        // idle eyes: follow the cursor and blink (30 fps while they move)
        // only while they show: beside a lyric (unless Settings → Music asks for them) or under the
        // media buttons they are not drawn, so they need no frames
        let lyric_calm = self.tb_line.is_some() && self.music.extras & 4 == 0;
        let hidden = self.view == View::Pill && (lyric_calm || self.ctrl_on || self.line_thin);
        let eyes_on = matches!(self.view, View::Pill | View::Call) && !eyes::off() && !hidden;
        let eyes_moving = eyes_on && self.step_eyes(dt, &info);
        let liquid = self.step_liquid(dt, &info, eyes_on);
        let cover = info.media.as_ref().and_then(|m| m.cover.clone());
        let art_moving = self.artwork.step(cover, dt, sys::reduce_motion() || !self.shown);
        if let Some(m) = &mut info.media {
            m.cover = self.artwork.shown.clone();
        }
        studio::ACC.set(self.artwork.accent);
        let animate = self.shown && !sys::reduce_motion();
        // (only where the disc is drawn: it had every other page redrawn on each refresh)
        let disc = self.view != View::Square || self.tab == panel::T_HOME;
        let less = modes::calm() || sys::power_saving();
        let spin = animate && disc && !less && playing_now && self.artwork.shown.is_some() && reg::get_bool("Vinyl",false);
        if spin {studio::ANGLE.set((studio::ANGLE.get()+dt*0.94)%std::f32::consts::TAU);}
        let rainbow = animate && !less && eyes_on && studio::get("EyeMode")==2;
        if rainbow {studio::CLOCK.set((studio::CLOCK.get()+dt)%12.);}
        let liquid_moving = liquid > 0 || art_moving || spin || rainbow;
        // taskbar mode: activity cards show a running countdown bar
        let bars_moving = (playing && self.view == View::Pill)
            || (self.taskbar && matches!(self.view, View::Act(_)) && self.act.is_some())
            // the ringing alarm shakes; a download of unknown size runs a light along its bar
            || matches!(self.act,Some((Act::Alarm{..},_)))
            || (!sys::reduce_motion() && (matches!(self.act,Some((Act::Progress{pct:None,..},_))) || self.progress_from.is_some_and(|(_,at)|at.elapsed().as_millis()<340)));
        // a lyric line rolling in: full frame rate, like the other animations
        let lyric_rolling = playing && self.lyr_at.0 != usize::MAX && self.clock.at.saturating_duration_since(self.lyr_at.2).as_secs_f32() < LYRIC_ROLL + 0.05;

        if let Some(motion) = self.draw_greeting() {
            return motion;
        }
        // Only redraw when something visible changed. The open panel and the small live views
        // (call timer) also refresh a few times a second for clocks / lyrics / levels.
        let live = matches!(self.view, View::Square | View::Call);
        // the Performance page's charts flow a few px a second: ~30 frames a second is plenty
        // (so do the world clock's second hand, the water and the stopwatch's ring; and letters that move)
        self.charts = self.open && self.view == View::Square && (self.tab == panel::T_LOVE && panel::love_plays()
            || self.tab == panel::T_WIDGET && widgets::moves(widgets::shown_page(self.w_page), info.ymd) && !(sys::reduce_motion() || extras::eco() || sys::power_saving()));
        let periodic = live && self.last_render.elapsed() >= Duration::from_millis(if self.charts { 30 } else { 250 });
        // debug: ISLAND_TOUR=1 opens the panel on each tab in turn (2 s each), drawing every frame,
        // and (with ISLAND_PROF) logs what each tab costs
        if let Some(tour) = events::debug("ISLAND_TOUR") {
            const TOUR: [u8; 10] = [panel::T_HOME, panel::T_WEATHER, panel::T_CONTROLS, panel::T_LAUNCH, panel::T_CLIP, panel::T_SHELF, panel::T_PHONE, panel::T_ASK, panel::T_TODO, panel::T_WIDGET];
            let step = (self.clock.at.duration_since(self.start).as_secs_f32() / 2.0) as usize;
            // ISLAND_TOUR=settings: the settings window instead, opened on each page and closed again
            if tour == "settings" {
                match (step % 2 == 0, self.sw.is_some()) {
                    (true, false) => self.open_settings(Some((step / 2 % 11) as u8)),
                    (false, true) if self.sw.as_ref().is_some_and(|s| !s.closing) => self.close_settings(),
                    _ => {}
                }
                return Motion::Still;
            }
            let step = if tour == "loop" { step % TOUR.len() } else { step };
            if step < TOUR.len() {
                self.open = true;
                self.tab = TOUR[step];
                self.dirty = true;
            }
        }
        // what is moving is drawn anyway: writing down all that shows, to see what changed, would cost
        // a third as much as the drawing
        let moves = bars_moving || lyric_rolling || liquid_moving || self.dirty;
        let key = if moves {
            String::new()
        } else {
            let eyes_key = if eyes_on {
                let e = self.eyes();
                // a waving hand or beating hearts change every frame
                let t = if e.mood.moving() { e.t } else { 0.0 };
                // a look of 1 moves the pupils 2.5 px: redraw for steps of ~1/16 px, not finer
                format!("{},{},{:.3},{:?},{},{t:.3}", (e.look.0 * 40.0).round(), (e.look.1 * 40.0).round(), e.blink, e.mood, e.charging)
            } else {
                String::new()
            };
            format!(
                "{}|{:.2}|{:.2}|{:.2}|{:.2}|{:?}|{:.3}|{}|{:?}|{:?}|{:?}|{:?}|{}{}|{}",
                format!("{eyes_key}|{}|{:?}|{:?}|{}|{:?}", self.ctrl_on, self.tb_line, (self.timer_left(), self.shutdown_left()), info.media.as_ref().is_some_and(|m| m.cover.is_some()), (&self.w_pinned, self.w_left)),
                self.w.pos,
                self.h.pos,
                self.lift.pos,
                self.drop.pos,
                self.view,
                self.content_a,
                info.clock,
                info.media.as_ref().map(|m| (&m.title, &m.artist, m.playing, m.shuffle, m.repeat)),
                info.battery.map(|b| (b.percent, b.charging)),
                self.hovered(),
                self.act_draw,
                info.mic,
                info.cam,
                i18n::is_vi(),
            )
        };
        if moves || periodic || key != self.last_key {
            remote::now_playing(info.media.as_ref().map(|m| (m.title.as_str(), m.artist.as_str(), m.playing, m.source.as_str(), m.players)));
            let t0 = Instant::now();
            self.render(&info);
            let t1 = Instant::now();
            self.present();
            // Only restore the capture preference once the last live image has been replaced.
            if self.mirror_private && matches!(camera::view(), camera::View::Off) {
                self.mirror_private = false;
                set_capture(self.hwnd, self.capture);
            }
            prof(t1 - t0, t1.elapsed(), if self.open { self.tab as i32 } else { -1 });
            snap(&self.canvas);
            self.last_key = key;
            self.dirty = false;
            self.last_render = Instant::now();
        } else if appearing || peeking {
            // only the fade or slide changed: the same picture, moved and faded
            self.push();
        }

        // the ringing alarm (its card and the banner across the screen) moves at the full frame rate too
        if animating || appearing || peeking || self.ringing || banner::busy() || self.drag.is_some() {
            Motion::Shape
        } else if lyric_rolling || liquid == 2 {
            Motion::Soft
        } else if bars_moving || liquid_moving || eyes_moving || voice::since().is_some() || self.charts && self.tab == panel::T_LOVE {
            // the eyes, the bars, the rippling edge, a voice note's level: every refresh of this screen (and
            // letters that move, so none of their 30 frames a second comes late)
            Motion::Bars
        } else {
            Motion::Still
        }
    }
}
