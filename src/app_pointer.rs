//! The mouse on the island: press, drag, wheel, and what each click does.

use super::*;

impl App {
    pub(super) fn on_down(&mut self) {
        // Moving back to the taskbar can put the release outside our window.
        self.nap_swallow = false;
        if greeting::skip(&mut self.greeting, self.in_sw) {
            self.nap_swallow = true;
            self.was_down = true;
            self.dirty = true;
            self.appear = 0.;
            return;
        }
        // the settings are open over the island: a press on the island folds them back into it
        // (onto the tab they came from), and does nothing else
        if !self.in_sw && self.sw.as_ref().is_some_and(|sw| !sw.closing) {
            self.close_settings();
            return;
        }
        // a game has the mouse (the cursor hidden or held): a press on the thin line or the
        // little eyes is the game's, never an opening of the island
        if (self.line_thin || self.nap) && !cursor_free() {
            self.nap_swallow = true;
            return;
        }
        // a press can arrive without a move first (touch, pen, a jump of the pointer): take the
        // position from the cursor itself so it hits what is under it
        // (debug: env ISLAND_POSTED_MOUSE=1 takes it from the messages, for clicks a script sends)
        if !self.in_sw && std::env::var_os("ISLAND_POSTED_MOUSE").is_none() {
            if let Some(p) = self.local_cursor() {
                self.mouse = Some(p);
            }
        }
        let Some(m) = self.mouse else { return };
        if !self.in_sw && !self.open && self.act.is_none() && !self.nap && !eyes::off()
            && studio::POINT.get().is_some_and(|(x,y)| (m.0-x).abs()<13.0 && (m.1-y).abs()<9.0) {
            self.profiles.touch = Some(m.0);
            self.emote(Mood::Sleep, 360);
            self.nap_swallow = true;
            self.dirty=true;
            return;
        }
        // the little eyes ("Shrink when not in use"): a press brings the island back, and opens
        // nothing yet (a second click does)
        // (still small: it is only growing back for the cursor just now)
        let small = self.nap || self.nap_woke.is_some_and(|t| t.elapsed() < Duration::from_millis(600));
        if small && !self.in_sw && !self.open && self.act.is_none() {
            self.nap_seen = Some(Instant::now());
            self.nap_used = Instant::now();
            self.nap = false;
            self.nap_swallow = true;
            self.nap_woke = None;
            self.dirty = true;
            return;
        }
        // a pinned widget is only there to be pointed at: pressing it acts on the island itself
        let Some(r) = self.hits.at(m).filter(|r| !matches!(r.hit, Hit::Pin(_))) else {
            self.press = None;
            // pressing on the closed island may start dragging it sideways
            if !self.open && !self.in_sw {
                if let Some((cx, cy)) = sys::cursor_pos() {
                    self.moving = Some((cx, cy, self.offset_x, false));
                    unsafe { SetCapture(self.cap_hwnd()) };
                }
            }
            return;
        };
        self.press = Some((r.hit, m));
        if let Some(k) = self.w_edit.filter(|&k| matches!(k, panel::home::GREETING | panel::home::QR_EDIT) && r.hit != Hit::WEdit(k)) {
            let _ = k;
            self.ask_blur();
        }
        if let Hit::HomeSlot(i) = r.hit {
            self.home_layout.drag = Some((i as usize, m, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        self.press_at = Instant::now();
        // a click inside an island opened by hovering keeps it open after the cursor leaves
        if self.open {
            self.hover_opened = false;
        }
        if r.hit == Hit::PeekImage {
            // grabbed mid-glide: it stays where it shows
            if self.peek_anchor.take().is_some() {
                self.peek_zoom = self.peek_zoom_shown;
                self.peek_pan = self.peek_pan_shown;
            }
            self.peek_drag = Some((m, self.peek_pan, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        if matches!(r.hit, Hit::Tab(_) | Hit::TabChip(_) | Hit::WidgetChip(_) | Hit::CtrlChip(_) | Hit::WCard(..)) {
            self.chip_drag = Some((r.hit, m.0, false));
            unsafe { SetCapture(self.cap_hwnd()) };
        }
        if r.hit.is_slider() {
            self.dragging = Some(r.hit);
            unsafe {
                SetCapture(self.cap_hwnd());
            }
            if r.hit == Hit::Trim {
                self.trim_grab((m.0 - (r.x + 6.0)) / (r.w - 12.0));
            }
            self.slide(m);
        }
        self.dirty = true;
    }

    /// Slider value from the pointer position.
    pub(super) fn slide(&mut self, m: (f32, f32)) {
        let Some(hit) = self.dragging else { return };
        let Some(r) = self.hits.0.iter().find(|r| r.hit == hit).copied() else { return };
        // tall sliders (Controls tab) run from the bottom up
        let v = if r.h > r.w { 1.0 - (m.1 - (r.y + 6.0)) / (r.h - 12.0) } else { (m.0 - (r.x + 6.0)) / (r.w - 12.0) }.clamp(0.0, 1.0);
        match hit {
            Hit::Volume => {
                self.vol_drag = Some(v);
                audio::send(audio::Cmd::SetVolume(v));
            }
            Hit::AppVol(id) => {
                if let Some((level, muted)) = mixer::change(id, Some(v)) {
                    audio::send(audio::Cmd::SetApp(id, level, muted));
                }
            }
            Hit::Bright => controls::set_brightness(v),
            Hit::Seek => self.seek_drag = Some(v),
            Hit::Trim => self.trim_slide(v),
            Hit::MirrorFrost => camera_bg::set_frost(v, false),
            Hit::EyeTune(channel) => {
                eyes::tune(channel as usize, v);
                self.last_key.clear();
            }
            Hit::EyeShape(i) => {
                eyes::tune_shape(i as usize, v);
                self.last_key.clear();
            }
            Hit::ThemeTune(i) => {
                theme::save_custom_tune(i as usize, v);
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
            }
            Hit::RecVol(mic) => {
                if mic {
                    self.rec_prefs.mic_vol = v;
                } else {
                    self.rec_prefs.sys_vol = v;
                }
                record::set_volumes(&self.rec_prefs);
            }
            _ => {}
        }
        self.dirty = true;
    }

    /// Wheel over the closed island: volume; with Shift: previous / next track.
    /// Over the preview sheet: scroll it (three lines a notch).
    pub(super) fn on_wheel(&mut self, delta: i16) {
        if self.open && !self.in_sw && self.peek_src.is_none() && self.menu.is_none() && self.conv.is_none()
            && self.dragging.is_none() && matches!(self.hovered(), Some(Hit::Tab(_))) {
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() >= 120 {
                self.step_page(-self.wheel_acc.signum());
                self.wheel_acc = 0;
            }
            return;
        }
        if self.open && !self.in_sw && self.peek_src.is_none() && self.tab==panel::T_ASK && self.desk.page==2 {
            self.wheel_acc+=delta as i32;
            if self.wheel_acc.abs()>=120{
                let (_,total,first)=recent::page(&self.desk.filter,self.desk.offset,self.desk.day,self.desk.kind);
                self.desk.offset=if self.wheel_acc>0{first.saturating_sub(4)}else if first+4<total{first+4}else{first};
                self.wheel_acc=0;
                self.dirty=true;
            }
            return;
        }
        if self.open && self.peek_src.is_none() && self.tab == panel::T_CLIP {
            let up = delta > 0;
            let at_end = if up { self.clip_scroll == 0 } else { self.clip_scroll >= self.clip_max.get() };
            if !at_end {
                self.clip_scroll = if up { self.clip_scroll - 1 } else { self.clip_scroll + 1 };
                self.clip_glide = true;
                self.clip_wheel_at = Some(Instant::now());
                self.wheel_acc = 0;
                self.dirty = true;
                return;
            }
            // at the list's end: the wheel turns the page like on other pages, but not in the same
            // flick that scrolled to the end (that would jump past the list's last rows)
            if self.clip_wheel_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
                self.clip_wheel_at = Some(Instant::now());
                return;
            }
        }
        // the apps' volumes: a row a notch while there are more than fit
        if self.open && self.peek_src.is_none() && self.tab == panel::T_CONTROLS && mixer::shown() && self.dragging.is_none() {
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() >= 120 {
                self.dirty |= mixer::scroll(self.wheel_acc < 0);
                self.wheel_acc = 0;
            }
            return;
        }
        // the shelf's files glide half a row a notch
        if self.open && self.peek_src.is_none() && self.tab == panel::T_SHELF {
            let to = (self.shelf_scroll - delta as f32 / 120.0 * 52.0).clamp(0.0, self.shelf_max.get());
            if to != self.shelf_scroll {
                self.shelf_scroll = to;
                self.shelf_glide = true;
                self.clip_wheel_at = Some(Instant::now());
                self.wheel_acc = 0;
                self.dirty = true;
                return;
            }
            if self.clip_wheel_at.is_some_and(|t| t.elapsed() < Duration::from_millis(400)) {
                self.clip_wheel_at = Some(Instant::now());
                return;
            }
        }
        if self.open && self.peek_src.is_some() {
            if matches!(self.sheet.as_ref().map(|p| &p.body), Some(peek::Body::Image(_))) {
                let [bx, by, bw, bh, _, _] = self.peek_geom.get();
                if let Some(m) = self.mouse.filter(|m| m.0 >= bx && m.0 < bx + bw && m.1 >= by && m.1 < by + bh) {
                    self.peek_zoom_at(1.25f32.powf(delta as f32 / 120.0), m);
                    return;
                }
            }
            self.peek_scroll = (self.peek_scroll - delta as f32 / 120.0 * 51.0).clamp(0.0, self.peek_max.get());
            self.peek_glide = true;
            self.dirty = true;
            return;
        }
        if self.open {
            // wheel over a number: step it
            if let Some(Hit::WEdit(id)) = self.hovered() {
                if self.wheel_number(id, delta) {
                    return;
                }
            }
            // wheel over the open island: next / previous page, through every visible tab
            if self.in_sw || self.conv.is_some() || self.menu.is_some() || self.dragging.is_some() {
                return;
            }
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() < 120 {
                return;
            }
            let step = if self.wheel_acc > 0 { -1 } else { 1 };
            self.wheel_acc = 0;
            self.step_page(step);
            return;
        }
        if !self.cursor_over(2.0) {
            return;
        }
        if matches!(self.act, Some((Act::Trim { .. }, _))) {
            return self.trim_wheel(delta);
        }
        if sys::shift_down() {
            // touchpads send small steps: one track per full notch
            self.wheel_acc += delta as i32;
            if self.wheel_acc.abs() >= 120 {
                let _ = self.cmd.send(if self.wheel_acc > 0 { MediaCmd::Prev } else { MediaCmd::Next });
                self.wheel_acc = 0;
            }
            return;
        }
        // 2 % per notch; keep our own value while scrolling fast (the audio thread lags)
        let base = match self.wheel_vol {
            Some((v, t)) if t.elapsed() < Duration::from_millis(600) => v,
            _ => audio::state().level,
        };
        let v = (base + delta as f32 / 120.0 * 0.02).clamp(0.0, 1.0);
        self.wheel_vol = Some((v, Instant::now()));
        audio::send(audio::Cmd::SetVolume(v));
    }

    pub(super) fn on_move(&mut self, m: (f32, f32)) {
        if self.profiles.touch.is_some_and(|x| (m.0-x).abs()>6.) {
            self.profiles.touch=None;
            self.emote(Mood::Happy, 850);
            self.dirty=true;
        }
        self.mouse = Some(m);
        self.dirty = true;
        if let Some((cx0, cy0, off0, moved)) = self.moving {
            let Some((cx, cy)) = sys::cursor_pos() else { return };
            let dx = (cx - cx0) as f32 / self.canvas.scale;
            // pulling the island away from its edge (down from the top, up from the taskbar) opens it
            let pull = (cy - cy0) as f32 / self.canvas.scale * if self.taskbar { -1.0 } else { 1.0 };
            // pulling away from the edge: decided on release (a short pull opens the island, a
            // long one carries it to the other edge); meanwhile the pill says which it will be
            if !moved && (self.pull > 0.0 || (pull > 8.0 && pull > dx.abs())) {
                self.pull = pull.max(1.0);
                return;
            }
            if !self.drag_lock && (moved || dx.abs() > 6.0) {
                // snap back to the middle when close to it
                let off = off0 + dx;
                self.offset_x = if off.abs() < 16.0 { 0.0 } else { off };
                self.moving = Some((cx0, cy0, off0, true));
                self.slide_to_offset();
            }
            return;
        }
        if self.dragging.is_some() {
            self.slide(m);
            return;
        }
        if let Some((m0, p0, moved)) = self.peek_drag {
            let [_, _, _, _, dw0, dh0] = self.peek_geom.get();
            if !moved && (m.0 - m0.0).abs() + (m.1 - m0.1).abs() < 4.0 || dw0 <= 0.0 {
                return;
            }
            self.peek_drag = Some((m0, p0, true));
            self.peek_pan = (p0.0 - (m.0 - m0.0) / (dw0 * self.peek_zoom), p0.1 - (m.1 - m0.1) / (dh0 * self.peek_zoom));
            self.peek_clamp_pan();
            return;
        }
        if let Some((slot, start, moved)) = self.home_layout.drag {
            if moved || (m.0-start.0).hypot(m.1-start.1) > 5. {
                if let Some(Hit::HomeSlot(to)) = self.hovered() {
                    let to = to as usize;
                    self.home_layout.slots.swap(slot, to);
                    self.home_layout.edit = Some(to);
                    self.home_layout.drag = Some((to, start, true));
                }
            }
            return;
        }
        // Insert a page at the hovered slot. Settings chips swap whole groups or controls.
        if let Some((chip, x0, moved)) = self.chip_drag {
            // (cards lie in a grid: they are pulled up and down too)
            let dy = self.press.filter(|_| matches!(chip, Hit::WCard(..) | Hit::CtrlChip(_) | Hit::TabChip(_))).map_or(0.0, |(_, p)| m.1 - p.1);
            if !moved && (m.0 - x0).abs() < 6.0 && dy.abs() < 6.0 {
                return;
            }
            self.chip_drag = Some((chip, x0, true));
            let over = self.hits.0.iter().find_map(|r| {
                let same_row = std::mem::discriminant(&r.hit) == std::mem::discriminant(&chip);
                // (buttons being arranged lie in rows close together)
                let near = if panel::arranging() > 0 { r.h / 2.0 + 3.0 } else { 40.0 };
                (same_row && r.hit != chip && m.0 >= r.x && m.0 < r.x + r.w && (m.1 - (r.y + r.h / 2.0)).abs() < near).then_some(r.hit)
            });
            let swap = |order: &mut [u8], a: u8, b: u8| {
                if let (Some(i), Some(j)) = (order.iter().position(|x| *x == a), order.iter().position(|x| *x == b)) {
                    order.swap(i, j);
                }
            };
            match (chip, over) {
                (Hit::Tab(p), Some(Hit::Tab(o))) => panel::move_page(&mut self.page_order, p, o),
                (Hit::WidgetChip(p), Some(Hit::WidgetChip(o))) => widgets::move_widget(p,o),
                (Hit::WCard(g, p), Some(Hit::WCard(h, o))) if g == h => widgets::move_card(g as usize, p, o),
                (Hit::TabChip(p), Some(Hit::TabChip(o))) => panel::move_page(&mut self.page_order, p, o),
                (Hit::CtrlChip(g), Some(Hit::CtrlChip(o))) => swap(&mut self.ctrl_order, g, o),
                _ => {}
            }
            return;
        }
        // pressing on a shelf file and moving starts dragging it out of the island
        if let Some((Hit::Shelf(id), p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if let Some(item) = shelf::get(id) {
                    shelf::mark_used(id);
                    shelf::drag_out(&item.path);
                }
            }
        }
        // ... and on a recording's tray card: the video itself
        if let Some((Hit::ClipCard, p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if let Some((Act::Clip { path, .. }, _)) = &self.act {
                    let path = path.clone();
                    shelf::drag_out(&path);
                    self.act = None;
                    self.dirty = true;
                }
            }
        }
        // ... and on a clipboard row: it goes on the clipboard and is dragged out from there
        if let Some((Hit::Clip(i), p)) = self.press {
            if (m.0 - p.0).abs() + (m.1 - p.1).abs() > 6.0 && sys::left_down() {
                self.press = None;
                if self.copy_clip(i) {
                    shelf::drag_clipboard();
                }
            }
        }
    }

    /// A screen reader pressed something (reader::WM_READER): a click at its place.
    pub(super) fn reader_press(&mut self, id: i32, sw: bool) {
        self.dirty = true;
        if let Some(w) = self.sw.as_mut() {
            w.dirty = true;
        }
        if id == reader::OPEN {
            if self.open { self.open = false } else { self.island_action(keys::Action::Open) }
            return;
        }
        let Some(p) = self.sw_hwnd.filter(|_| sw).or((!sw).then_some(self.hwnd)).and_then(|h| reader::point(h, id)) else { return };
        let click = |a: &mut App| {
            a.mouse = Some(p);
            let Some(r) = a.hits.at(p) else { return };
            a.press = Some((r.hit, p));
            a.press_at = Instant::now();
            if matches!(r.hit, Hit::Tab(_) | Hit::TabChip(_) | Hit::WidgetChip(_) | Hit::CtrlChip(_) | Hit::WCard(..)) {
                a.chip_drag = Some((r.hit, p.0, false));
            }
            a.on_up();
            a.mouse = None;
        };
        if sw { self.with_sw(false, click) } else { click(self) }
    }

    pub(super) fn on_up(&mut self) {
        self.profiles.touch=None;
        if std::mem::take(&mut self.nap_swallow) {
            return; // the release of the press that woke the little eyes
        }
        if std::mem::take(&mut self.pulled) {
            return; // the release ending a pull-to-open: keep it open
        }
        if let Some((_, _, _, moved)) = self.moving.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            let pull = std::mem::take(&mut self.pull);
            if pull > 0.0 {
                self.dirty = true;
                if pull >= DOCK_PULL {
                    self.switch_dock(if self.taskbar { DockSwitch::PullUp } else { DockSwitch::Set(true) });
                } else if pull > 16.0 {
                    self.open = true;
                    self.act = None;
                }
                return; // a pull, not a click
            }
            if moved {
                self.save_offset();
                return; // a drag, not a click: don't open
            }
        }
        if let Some((_, _, moved)) = self.home_layout.drag.take() {
            unsafe { let _ = ReleaseCapture(); }
            if moved {
                self.home_layout.save();
                self.press = None;
                self.dirty = true;
                return;
            }
        }
        if let Some((chip, _, moved)) = self.chip_drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            match chip {
                Hit::Tab(_) if moved => save_page_order(&self.page_order),
                Hit::TabChip(_) if moved => save_page_order(&self.page_order),
                Hit::TabChip(p) => self.toggle_page(p),
                Hit::CtrlChip(_) if moved => keys::save_control_order(&self.ctrl_order),
                Hit::CtrlChip(g) => {
                    self.ctrl_hidden ^= 1 << g;
                    keys::save_control_hidden(self.ctrl_hidden);
                }
                _ => {}
            }
            if moved || !matches!(chip, Hit::Tab(_)) {
                self.press = None;
                self.dirty = true;
                return;
            }
        }
        if let Some((m0, _, moved)) = self.peek_drag.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            // a click on the image: zoom in there, or back to fitted
            if !moved {
                if self.peek_zoom > 1.01 {
                    self.peek_zoom = 1.0;
                    self.peek_anchor = None;
                    self.peek_pan = (0.5, 0.5);
                } else {
                    self.peek_zoom_at(2.5, m0);
                }
            }
            self.press = None;
            self.dirty = true;
            return;
        }
        if let Some(d) = self.dragging.take() {
            unsafe {
                let _ = ReleaseCapture();
            }
            if d == Hit::MirrorFrost {
                camera_bg::set_frost(camera_bg::frost(), true);
            }
            if matches!(d, Hit::EyeTune(_)) {
                eyes::save_custom();
            }
            if matches!(d, Hit::EyeShape(_)) {
                eyes::save_shape();
            }
            // the progress bar jumps when let go
            if let (Hit::Seek, Some(v)) = (d, self.seek_drag.take()) {
                let dur = self.info.lock().unwrap().media.as_ref().map_or(0.0, |m| m.duration);
                if dur > 0.0 {
                    let _ = self.cmd.send(MediaCmd::Seek(v as f64 * dur));
                }
            }
            if let Hit::RecVol(_) = d {
                record::save(&self.rec_prefs);
            }
            self.vol_drag = None;
            self.press = None;
            return;
        }
        let pressed = self.press.take().map(|p| p.0);
        let Some(m) = self.mouse else { return };
        self.dirty = true;
        // a real click (let go where it was pressed): it answers with a bump / flash
        if let Some(h) = self.hovered().filter(|h| pressed == Some(*h)) {
            self.pressed = Some((h, Instant::now()));
        }
        if !self.open && !self.in_sw {
            if !self.contains(m, 0.0) {
                return;
            }
            // a scanned QR code: only its buttons do anything (a link opens only when asked)
            if let Some((Act::Qr { text, ocr, .. }, _)) = &self.act {
                let (text, ocr) = (text.clone(), *ocr);
                if let Some(Hit::QrBtn(b)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    match b {
                        0 => controls::open_url(text.trim()),
                        1 => {
                            let ok = clip::write_text(self.hwnd, &text);
                            self.act = None;
                            self.show(Act::Info { icon: if ocr { IC_OCR } else { '\u{ED14}' }, label: if ocr { tr("Text from the picture", "Chữ trong ảnh") } else { tr("QR code", "Mã QR") }.into(), state: if ok { tr("Copied", "Đã copy") } else { tr("Not copied", "Chưa copy được") }.into(), on: ok });
                            return;
                        }
                        _ => {}
                    }
                    self.act = None;
                }
                return;
            }
            // the phone's question: only its two buttons do anything
            if let Some((Act::Offer { id, .. }, _)) = &self.act {
                let id = *id;
                if let Some(Hit::Offer(yes)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    remote::answer(id, yes);
                    self.act = None;
                }
                return;
            }
            // a click on the island while recording stops the recording (not in its first
            // moment: that is the record button's click coming twice; record::GRACE)
            if self.rec_at.is_some() {
                return;
            }
            if matches!(self.act, Some((Act::Rec { .. }, _))) {
                if self.hovered() == Some(Hit::RecPause) || pressed == Some(Hit::RecPause) {
                    if self.hovered() == pressed {
                        record::toggle_pause();
                        self.dirty = true;
                    }
                    return;
                }
                record::stop();
                return;
            }
            // "still recording": only its Stop stops, a click anywhere else goes on recording
            if matches!(self.act, Some((Act::RecLong { .. }, _))) {
                if self.hovered().filter(|h| pressed == Some(*h)) == Some(Hit::AlarmBtn(false)) {
                    record::stop();
                }
                self.act = None;
                return;
            }
            if matches!(self.act, Some((Act::Voice { .. }, _))) {
                voice::stop();
                return;
            }
            // the ringing alarm: Snooze rings again in a few minutes; anywhere else stops it
            if matches!(self.act, Some((Act::Alarm { .. }, _))) {
                if self.hovered().filter(|h| pressed == Some(*h)) == Some(Hit::AlarmBtn(true)) {
                    self.alarms[self.ringing_slot].snooze = Some(Instant::now() + Duration::from_secs(self.alarms[self.ringing_slot].delay as u64 * 60));
                    self.stop_alarm();
                    let at = format!("{} {}'", tr("Rings again in", "Báo lại sau"), self.alarms[self.ringing_slot].delay);
                    self.show(Act::Info { icon: remind::IC_ALARM, label: remind::alarm_label(self.ringing_slot).into(), state: at, on: true });
                    return;
                }
                self.stop_alarm();
                return;
            }
            // cutting a video, a disk almost full: only their buttons do anything
            if matches!(self.act, Some((Act::Trim { .. }, _))) {
                if let Some(Hit::CardBtn(b)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    self.trim_click(b == 1);
                }
                return;
            }
            if matches!(self.act, Some((Act::Disk { .. }, _))) {
                let b = match self.hovered() {
                    Some(Hit::CardBtn(b)) if pressed == Some(Hit::CardBtn(b)) => Some(b),
                    // let go on a button it was not pressed on
                    Some(_) => return,
                    None => None,
                };
                self.disk_click(b);
                return;
            }
            if let Some((Act::Device { eject: Some(letter), .. }, _)) = self.act {
                if let Some(Hit::CardBtn(_)) = self.hovered().filter(|h| pressed == Some(*h)) {
                    self.act = None;
                    drives::eject(letter);
                    return;
                }
            }
            // a recording's tray card: the button shows it in its folder, the rest plays it
            if let Some((Act::Clip { path, .. }, _)) = &self.act {
                let path = path.clone();
                match self.hovered().filter(|h| pressed == Some(*h)) {
                    Some(Hit::ClipFolder) => {
                        controls::show_in_folder(&path);
                    }
                    Some(Hit::ClipGif) => {
                        self.show(Act::Info { icon: IC_VIDEO, label: tr("Making a GIF", "Đang tạo GIF").into(), state: tr("the first 20 seconds", "20 giây đầu").into(), on: true });
                        convert::spawn_media(vec![path], convert::Opts { media: convert::GIF, ..convert::Opts::load() });
                        return;
                    }
                    Some(Hit::ClipTrim) => return self.open_trim(path),
                    Some(Hit::ClipCard) => controls::open_url(&path),
                    _ => return,
                }
                self.act = None;
                return;
            }
            // a finished download: show the file in its folder (copied or moved files: open the
            // folder they went to)
            if let Some((Act::Progress {name,done:false,kind:progress::DOWNLOAD,..},_))=&self.act{
                if transfer::status().is_some_and(|j|j.name==*name){
                    self.ask_text.clear();self.ask_answer.clear();self.on_hotkey();return
                }
            }
            if let Some((Act::Progress { path, .. }, _)) = &self.act {
                if let Some(p) = path.clone() {
                    if std::path::Path::new(&p).is_dir() {
                        controls::open_url(&p);
                    } else {
                        controls::show_in_folder(&p);
                    }
                }
                self.act = None;
                return;
            }
            // the shutdown is a minute away: a click calls it off
            if self.shutdown_ask && matches!(self.act, Some((Act::Info { .. }, _))) {
                self.act = None;
                self.shutdown_in(0);
                return;
            }
            // just updated: a click shows what is new, in the island
            if let (Some(from), Some((Act::Info { .. }, _))) = (self.updated_nudge.clone(), &self.act) {
                self.act = None;
                self.updated_nudge = None;
                self.show_whats_new(&from);
                return;
            }
            // a newer mig is out: a click installs it
            if self.update_nudge && matches!(self.act, Some((Act::Info { .. }, _))) {
                self.act = None;
                self.update_nudge = false;
                update::install(false);
                return;
            }
            // a shelf reminder: open the shelf on those files
            if let (Some(f), Some((Act::Info { .. }, _))) = (self.shelf_nudge, &self.act) {
                self.act = None;
                self.shelf_nudge = None;
                self.open = true;
                self.tab = panel::T_SHELF;
                self.shelf_filter = f;
                self.shelf_scroll = 0.0;
                self.shelf_shown = 0.0;
                self.dirty = true;
                return;
            }
            // a tip: open the settings page where it is turned on
            if let (Some(page), Some((Act::Info { .. }, _))) = (self.tip_page, &self.act) {
                self.act = None;
                self.tip_page = None;
                if page & tips::TAB != 0 {
                    // an island tab: open the island there
                    self.open = true;
                    self.tab = page & !tips::TAB;
                    self.dirty = true;
                } else {
                    self.open_settings(Some(page));
                }
                return;
            }
            // a reminder: done, later, or the list it is on
            if matches!(self.act, Some((Act::Remind { .. }, _))) {
                let b = match self.hovered() {
                    Some(Hit::CardBtn(b)) if pressed == Some(Hit::CardBtn(b)) => Some(b),
                    // let go on a button it was not pressed on
                    Some(_) => return,
                    None => None,
                };
                self.remind_click(b);
                return;
            }
            // a calendar event about to start: its meeting, or what else is on today
            if let Some((Act::Event { link, .. }, _)) = &self.act {
                if let (Some(link), Some(Hit::CardBtn(_))) = (link, self.hovered().filter(|h| pressed == Some(*h))) {
                    controls::open_url(link);
                    self.act = None;
                    self.dirty = true;
                    return;
                }
                self.act = None;
                self.open = true;
                self.tab = panel::T_TODAY;
                self.dirty = true;
                return;
            }
            // a notification: the bell button turns its app off, anywhere else opens the app
            if let Some((Act::Notif { app, aumid, title, body, .. }, _)) = &self.act {
                let (app, aumid) = (app.clone(), aumid.clone());
                if let (Some(Hit::CardBtn(_)), Some(code)) = (self.hovered().filter(|h| pressed == Some(*h)), otp::code(title, body)) {
                    let ok = clip::write_secret(self.hwnd, &code);
                    self.act = None;
                    self.show(Act::Info { icon: '\u{E8C8}', label: tr("Code copied", "Đã chép mã").into(), state: if ok { code } else { tr("Failed", "Lỗi").into() }, on: ok });
                    return;
                }
                if self.hovered().filter(|h| pressed == Some(*h)) == Some(Hit::NotifMute) {
                    if !self.notif_muted.contains(&app) {
                        studio::HISTORY.with_borrow_mut(|q| q.retain(|n| n.app != app));
                        self.notif_muted.push(app.clone());
                        reg::set_string("NotifMuted", &self.notif_muted.join("\n"));
                    }
                    self.act = None;
                    // muting the app a reply is being typed to drops the reply
                    if self.ask_focus { self.ask_blur(); }
                    let state = tr("Notifications off", "Đã tắt thông báo").to_string();
                    self.show(Act::Info { icon: '\u{E7ED}', label: app, state, on: false });
                    return;
                }
                // from the phone: answer it here (Enter sends it back to the phone)
                if let Some(id) = aumid.strip_prefix("phone:").and_then(|i| i.parse().ok()) {
                    // a second click on the card keeps what is typed
                    if self.reply.is_none() {
                        self.reply = Some((id, String::new()));
                        self.ask_focus_on();
                        self.sync_reply();
                    }
                    return;
                }
                if let Some((what, words)) = aumid.strip_prefix("love:").and_then(|t| t.split_once(':')) {
                    // words from the other computer: whole, on the page
                    panel::love_words(what.parse().unwrap_or(love::WORDS), words);
                    self.act = None;
                    self.open = true;
                    self.tab = panel::T_LOVE;
                    self.dirty = true;
                    return;
                }
                if !aumid.is_empty() && !aumid.starts_with("phone") {
                    controls::open_url(&format!("shell:AppsFolder\\{aumid}"));
                }
                self.act = None;
                return;
            }
            // the media buttons that come up when the cursor rests on the island
            if let Some(Hit::Media(c)) = self.hovered() {
                if pressed == Some(Hit::Media(c)) {
                    let _ = self.cmd.send(c);
                }
                return;
            }
            if self.view == View::Call && self.hovered() == Some(Hit::CallMute) {
                audio::send(audio::Cmd::ToggleMicMute);
                return;
            }
            // the settings are open (where the island's panel would be): a click on the island
            // brings them forward rather than opening the panel over them
            if !self.in_sw && self.sw.as_ref().is_some_and(|sw| !sw.closing) {
                self.open_settings(None);
                return;
            }
            self.island_action(keys::action(keys::CLICK));
            return;
        }
        let hit = self.hovered();
        // the city list: a click beside it closes it
        if self.w_edit == Some(weather::EDIT) && !matches!(hit, Some(Hit::Place(_) | Hit::WEdit(weather::EDIT))) {
            self.ask_blur();
        }
        // typing a number: a click anywhere else keeps what was typed
        if let Some(k) = self.w_edit.filter(|k| *k >= panel::N_VOL) {
            if hit != Some(Hit::WEdit(k)) {
                self.ask_blur();
            }
        }
        if hit.is_none() || hit != pressed {
            if self.in_sw {
                if self.hk_edit.is_some() { self.ask_blur(); }
                // a click beside an open drop-down list closes it
                self.menu = None;
            } else if hit.is_none() && pressed.is_none() {
                // click on empty space of the open island folds it back into the pill
                self.open = false;
            }
            return;
        }
        match hit.unwrap() {
            Hit::Tab(t) => {
                self.tab = t;
            }
            Hit::Group(g) => self.go_group(g),
            Hit::TabChip(_) | Hit::WidgetChip(_) | Hit::CtrlChip(_) => {}
            Hit::LyricShift(sooner) => {
                let key = self.lyrics_key.clone();
                let v = self.lyr_shifts.get(&key).copied().unwrap_or(0.0) + if sooner { 0.5 } else { -0.5 };
                if v.abs() < 0.01 {
                    self.lyr_shifts.remove(&key);
                } else {
                    self.lyr_shifts.insert(key, v.clamp(-10.0, 10.0));
                }
                // keep the newest hundred songs
                let all: Vec<String> = self.lyr_shifts.iter().take(100).map(|(k, v)| format!("{k}\t{v}")).collect();
                reg::set_string("LyricShift", &all.join("\n"));
            }
            Hit::LyricJump(j) => {
                let (old, cur, next) = self.lyr_times;
                if let Some(t) = match j {
                    -1 => old,
                    0 => cur,
                    _ => next,
                } {
                    let shift = self.lyr_shifts.get(&self.lyrics_key).copied().unwrap_or(0.0);
                    let _ = self.cmd.send(MediaCmd::Seek((t - shift).max(0.0)));
                }
            }
            Hit::Skip(ahead) => self.skip_five(ahead),
            Hit::Dock => self.switch_dock(DockSwitch::Set(!self.taskbar)),
            Hit::Hint(_) => {},
            Hit::Set(s) => self.apply_setting(s),
            Hit::ShelfSelect => {
                self.refresh_shelf_selection();
                self.shelf_selection = if self.shelf_selection.is_some() { None } else { Some(shelf::Selection::default()) };
            }
            Hit::ShelfToggle(id) => {
                if let Some(sel) = &mut self.shelf_selection {
                    if shelf::get(id).is_some_and(|it| !it.copying) { sel.toggle(id); }
                }
            }
            Hit::ShelfAll => {
                if let Some(sel) = &mut self.shelf_selection {
                    sel.toggle_all(&shelf::items(), self.shelf_filter, shelf::now());
                }
            }
            Hit::ShelfClear | Hit::ShelfDelete => {
                let list = shelf::items();
                let now = shelf::now();
                if hit == Some(Hit::ShelfClear) {
                    let mut sel = shelf::Selection::default();
                    sel.toggle_all(&list, shelf::FILTER_OLD, now);
                    self.shelf_selection = Some(sel);
                }
                if let Some(sel) = &mut self.shelf_selection {
                    sel.prepare(&list, self.shelf_filter, now);
                }
            }
            Hit::Undo => self.undo.restore(&mut self.clips),
            Hit::ShelfConfirm => {
                if let Some(sel) = self.shelf_selection.take().filter(|s| s.confirm) {
                    for id in &sel.ids {
                        if let Some(it)=shelf::get(*id){recent::file(&it.path,5)}
                    }
                    self.undo.shelf(sel.ids);
                    self.shelf_scroll = 0.0;
                    self.shelf_shown = 0.0;
                }
            }
            Hit::ShelfFolder(id) => {
                if let Some(it) = shelf::get(id).filter(|i| !i.copying) {
                    controls::show_in_folder(&it.path);
                    self.open = false;
                }
            }
            Hit::ShelfFilter(f) => {
                self.shelf_selection = None;
                self.shelf_filter = f;
                self.shelf_scroll = 0.0;
                self.shelf_shown = 0.0;
            }
            Hit::Timer => self.toggle_timer(),
            Hit::Awake => self.toggle_awake(),
            Hit::EjectUsb => {
                self.open = false;
                drives::eject_any();
            }
            Hit::WifiQr => wifi::read(),
            Hit::OnTop => self.toggle_on_top(),
            Hit::Join(i) => {
                if let Some(link) = ical::upcoming().get(i).and_then(|e| e.link.clone()) {
                    self.open = false;
                    controls::open_url(&link);
                }
            }
            Hit::OffTile => panel::OFF_OPEN.store(!panel::OFF_OPEN.load(Ordering::Relaxed), Ordering::Relaxed),
            Hit::OffKind(music) => panel::OFF_MUSIC.store(music, Ordering::Relaxed),
            Hit::OffIn(m) if panel::OFF_MUSIC.load(Ordering::Relaxed) => self.music_off_in(m as u32),
            Hit::OffIn(m) => self.shutdown_in(m as u32),
            Hit::OffClock(up) => {
                // to the next quarter of an hour that way, round the clock
                let at = panel::off_clock() as i32;
                let to = if up { (at / 15 + 1) * 15 } else { (at + 14) / 15 * 15 - 15 };
                reg::set_dword(reg::SETTINGS, "ShutdownClock", to.rem_euclid(24 * 60) as u32);
            }
            Hit::OffSet if panel::OFF_MUSIC.load(Ordering::Relaxed) => self.music_off_at(panel::off_clock()),
            Hit::OffSet => self.shutdown_at_clock(panel::off_clock()),
            Hit::Transfer(cancel)=>transfer::control(cancel),
            Hit::Found(i) => {
                let row = palette::rows(&self.ask_text).0.get(i).map(|r| r.what.clone());
                if let Some(what) = row { self.run_found(what) }
            }
            Hit::WCard(..) => {} // (only dragged)
            Hit::ClipKind(k) => {
                clip::set_kind(k);
                self.clip_scroll = 0;
            }
            Hit::Desk(page) => {
                self.ask_blur();
                self.desk.switch(page);
                if page==1{self.ask_focus_on()}
            }
            Hit::TextTool(25)=>{
                let text=self.desk.edit.selected().unwrap_or(&self.desk.edit.text);
                if !text.trim().is_empty() && !extras::private(){
                    actions::speak(text,workbench::LANGS[self.desk.pair.1].0);
                    self.desk.message=tr("Reading aloud…","Đang đọc…");
                }else{self.desk.message=tr("Empty or private","Văn bản trống hoặc riêng tư");}
            }
            Hit::TextTool(26)=>{
                if let Some(t)=clip::read_text(self.hwnd).filter(|t| !extras::private() && !t.contains('@') && t.len()<=ask::TRANSLATE_MAX && !t.trim().is_empty()){
                    self.desk.reset();self.desk.edit.set(t);self.desk.translate_auto();self.ask_focus_on();
                }else{self.desk.message=tr("Clipboard unavailable or too long","Không thể dịch nội dung đã chép");}
            }
            Hit::TextTool(0) => {self.desk.translate();self.ask_focus_on();}
            Hit::TextTool(op @ (21..=23|30..=39))=>{self.desk.languages(op);self.ask_focus_on();}
            Hit::TextTool(op) => {
                self.desk.reset();
                match op {
                    40=>{self.desk.day=(self.desk.day+1)%4;self.desk.offset=0;}
                    41=>{self.desk.kind=(self.desk.kind+1)%6;self.desk.offset=0;}
                    20=>{},
                    13=>self.desk.edit.undo(true),
                    14=>{self.desk.message=if clip::write_text(self.hwnd,&self.desk.edit.text){tr("Copied","Đã chép")}else{tr("Copy failed","Không chép được")};}
                    15=>self.desk.edit.set(String::new()),
                    16=>if let Some(t)=clip::read_text(self.hwnd){self.desk.edit.insert(&t.replace("\r\n","\n"),workbench::LIMIT)},
                    17=>self.desk.offset=recent::page(&self.desk.filter,self.desk.offset,self.desk.day,self.desk.kind).2.saturating_sub(4),
                    18=>self.desk.offset+=4,
                    19=>reg::set_bool("Recent48",!reg::get_bool("Recent48",true)),
                    _=>{
                        self.desk.tool(op);
                        if self.desk.message.is_empty(){recent::log(3,panel::text_tool_name(op));}
                    }
                }
                if op<=16 || op==24 || op==20 {self.ask_focus_on()}
            }
            Hit::PinRecent(id)=>{recent::toggle_pin(id);self.desk.offset=0;}
            Hit::Recent(id)=>if let Some(r)=recent::get(id){
                if r.kind==0 {
                    self.ask_text=r.name;self.ask_answer.clear();self.desk.switch(0);self.ask_focus_on();
                }else if r.copy{
                    self.desk.message=if recent::restore(id){tr("Restoring…","Đang khôi phục…")}else{tr("Try again","Thử lại sau")};
                }
            },
            Hit::AskField => self.ask_focus_on(),
            Hit::TrLang(src) => {
                self.tr_pick = if self.tr_pick == Some(src) { None } else { Some(src) };
            }
            Hit::TrPick(i) => {
                if self.tr_pick == Some(true) {
                    self.tr_sl = i;
                } else {
                    self.tr_tl = i.max(1);
                }
                self.tr_pick = None;
                self.tr_changed(true);
            }
            Hit::TrPickClose => self.tr_pick = None,
            Hit::TrPickNone => {}
            Hit::TrAt(i) => {
                let shift = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x10) } < 0;
                if self.tab==panel::T_ASK{self.desk.reset();self.desk.edit.go(i,shift)}else{self.tr_box.go(i, shift);}
                self.ask_focus_on();
            }
            Hit::TrSwap => {
                // the source becomes the target; a detected source (or, not yet known, the other
                // of Vietnamese and English) the new target... and the translation the new text
                let found = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == self.tr_from).map(|i| i + 1);
                let src = if self.tr_sl == 0 { found.unwrap_or(if self.tr_tl == 1 { 2 } else { 1 }) } else { self.tr_sl };
                (self.tr_sl, self.tr_tl) = (self.tr_tl, src);
                if !self.tr_out.is_empty() && self.tr_rx.is_none() {
                    let out = std::mem::take(&mut self.tr_out);
                    self.tr_box.set(out);
                }
                self.tr_changed(true);
            }
            Hit::TrCopy => {
                let ok = clip::write_text(self.hwnd, &self.tr_out);
                self.show(Act::Info { icon: IC_TRANSLATE, label: tr("Translate", "Dịch").into(), state: if ok { tr("Translation copied", "Đã chép bản dịch") } else { tr("Not copied", "Chưa chép được") }.into(), on: ok });
            }
            Hit::TrClear => {
                self.tr_box.set(String::new());
                self.tr_changed(true);
                self.ask_focus_on();
            }
            Hit::AskTry(i) => {
                if let Some(q) = panel::ask_examples().get(i) {
                    self.ask_text = q.to_string();
                    let kept = snippets::command(q).is_some() && !snippets::all().is_empty();
                    if *q=="/download" || kept {self.ask_text.push(' ');self.ask_answer.clear();}else{self.ask_submit();}
                    self.ask_focus_on();
                }
            }
            Hit::WPin(i) => {
                self.w_pins[i] = (self.w_pins[i] + 1) % 3;
                widgets::save_pins(&self.w_pins);
            }
            Hit::WEdit(k) => self.widget_edit(k),
            Hit::WAppSort(by_mem) => widgets::set_apps_by_memory(by_mem),
            Hit::WUsageDays(d) => usage::set_range(d),
            Hit::WUsageReport => {
                std::thread::spawn(usage::report);
            }
            Hit::WEndApp(key) => {
                // the app whose × it was (found by its name: the rows move as the use changes)
                if let Some(s) = widgets::stats() {
                    if let Some(app) = s.apps.iter().find(|a| widgets::app_key(&a.exe) == key) {
                        widgets::end_app(&app.exe);
                        let name = app.exe.trim_end_matches(".exe").to_string();
                        self.show(Act::Info { icon: '\u{E711}', label: name, state: tr("Closing…", "Đang tắt…").into(), on: false });
                    }
                }
            }
            Hit::StatsDays(d) => panel::set_stats_days(d as u32),
            Hit::StatsClear => panel::stats_clear_click(),
            Hit::AppLimit(key) => {
                if let Some((app, _)) = usage::summary(panel::stats_days()).apps.iter().find(|a| widgets::app_key(&a.0) == key) { usage::next_limit(app); }
            }
            Hit::Ai(i) => {
                if let Some(site) = panel::site(i as usize) {
                    controls::open_url(site.1);
                    // the page opens in the browser: the panel folds out of its way
                    self.open = false;
                }
            }
            Hit::WPage(next) => {
                self.ask_blur();
                self.menu = None;
                self.w_page = widgets::next_page(widgets::shown_page(self.w_page), next);
                self.pop_at = self.clock.at;
            }
            Hit::WSettings => {
                self.ask_blur();
                self.menu = None;
                self.open = false;
                self.open_settings(Some(panel::SP_WIDGETS));
            }
            Hit::WWatch(reset) => {
                if reset { widgets::watch_reset() } else { widgets::watch_toggle() }
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Hit::WWater(more) => {
                let ymd = self.info.lock().unwrap().ymd;
                widgets::water_add((ymd.0, ymd.1, ymd.2), more);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Hit::WCopyIp => {
                if let Some(ip) = widgets::local_ip() {
                    if clip::write_text(self.hwnd, &ip) {
                        self.show(Act::Info { icon: widgets::IC_IP, label: tr("Copied", "Đã copy").into(), state: ip, on: true });
                    }
                }
            }
            Hit::TodoField => {
                self.label_edit = false;
                self.ask_focus_on();
            }
            Hit::AlarmLabel => {
                self.alarm_text = remind::alarm_label(self.alarm_slot);
                self.label_edit = true;
                self.ask_focus_on();
            }
            Hit::TodoToggle(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.done = !t.done;
                    if t.done {
                        self.emote(Mood::Love, 2500);
                    }
                    remind::save_todos(&self.todos);
                }
            }
            Hit::TodoPin(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    t.pin = !t.pin;
                    // the note's place on the closed island shows it
                    if t.pin && self.w_pins[widgets::NOTE] == widgets::OFF {
                        self.w_pins[widgets::NOTE] = widgets::NUMBER;
                        widgets::save_pins(&self.w_pins);
                    }
                    remind::save_todos(&self.todos);
                    self.w_pinned_at = Instant::now() - Duration::from_secs(1);
                }
            }
            Hit::TodoRemind(i) => {
                if let Some(t) = self.todos.get_mut(i) {
                    // (one that comes back: a click turns it off)
                    let again = std::mem::take(&mut t.every) != say_when::Every::No;
                    t.at = if again { 0 } else { remind::next_remind(t.at, remind::unix_now()) };
                    remind::save_todos(&self.todos);
                }
            }
            Hit::TodoDel(i) => {
                if i < self.todos.len() {
                    self.todos.remove(i);
                    remind::save_todos(&self.todos);
                }
            }
            Hit::Calendar(date) => {
                if self.w_edit==Some(calendar::EDIT) { self.ask_blur(); }
                self.calendar_date=date;
                self.dirty=true;
            }
            Hit::CalendarPin(date) => {
                if self.w_edit==Some(calendar::EDIT) { self.ask_blur(); }
                calendar::pin(date);
                self.dirty=true;
            }
            Hit::CalendarRepeat(date) => {
                // (a name still being typed is kept first)
                if self.w_edit==Some(calendar::EDIT) { self.ask_blur(); }
                calendar::cycle(date);
                self.calendar_checked=None;
                self.dirty=true;
            }
            Hit::AlarmDay(day) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.repeat=match day { 7=>0, 8=>127, _=>alarm.repeat^(1<<day) };
                alarm.save_options(self.alarm_slot);
            }
            Hit::AlarmDelay(delay) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.delay=delay;
                alarm.save_options(self.alarm_slot);
            }
            Hit::AlarmStill(still) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.still=still;
                alarm.save_options(self.alarm_slot);
            }
            Hit::AlarmTone(tone) => {
                let alarm=&mut self.alarms[self.alarm_slot];
                alarm.tone=tone;
                alarm.save_options(self.alarm_slot);
            }
            Hit::LoveTouch(love::SONG) => {
                self.ask_blur();
                let song = love::now_playing(self.info.lock().unwrap().media.as_ref());
                if let Some(song) = song { panel::love_song(song); }
            }
            Hit::LoveMoods(open) => panel::love_moods(open),
            Hit::LoveMood(mood) => {
                panel::love_moods(false);
                // (the one that is on: off again)
                together::set_mood(if together::mood(false) == Some(mood) { 0 } else { mood });
            }
            Hit::LoveTouch(love::OWN) => {
                self.ask_blur();
                panel::love_touch(love::OWN);
                self.widget_edit(love::MESSAGE);
            }
            Hit::LoveLog(open) => {
                self.ask_blur();
                panel::love_log(open);
            }
            Hit::LoveSaid(at) => panel::love_said(at as usize),
            Hit::LoveUnit => panel::love_unit(),
            Hit::LoveTouch(what) => {
                // (words half written stay for later)
                if self.w_edit.is_some_and(|k| k == love::MESSAGE || love::is_bond(k)) { self.ask_blur(); }
                panel::love_touch(what);
                if what < love::WORDS {
                    let (y, m, d, _) = self.info.lock().unwrap().ymd;
                    love::touch(what, (y, m, d));
                    together::send(what, "");
                    self.emote(Mood::Love, 2500);
                }
            }
            Hit::LoveLine(take) => self.love_line(take),
            Hit::LoveLink(open) => {
                self.ask_blur();
                panel::love_link(open);
                if together::side() == together::WIPE { together::turn(together::FRONT); }
                if open { together::wake(); }
            }
            Hit::LoveInvite => {
                self.ask_blur();
                match together::to_copy() {
                    // (it is the way in: not into the clipboard's history)
                    Some(l) => if clip::write_secret(self.hwnd, &l) { panel::love_copied(); },
                    None => together::invite(),
                }
            }
            Hit::LoveJoin => {
                self.ask_blur();
                if together::typed(together::CODE).is_empty() { self.widget_edit(together::CODE); } else { together::join(); }
            }
            Hit::LoveSign(make) => {
                self.ask_blur();
                if make { together::sign(true); } else { together::enter(); }
            }
            Hit::LoveAside(side) => {
                self.ask_blur();
                // (deleting the count is asked for on the page itself)
                panel::love_link(true);
                together::turn(side);
            }
            Hit::LoveOut => if panel::love_sure(Hit::LoveOut) { together::sign_out(); },
            Hit::LoveWipe => together::sign_out_wholly(),
            Hit::LoveWipeDays => {
                self.ask_blur();
                together::enter();
            }
            Hit::LoveErase => if panel::love_sure(Hit::LoveErase) { together::erase(); },
            Hit::LoveLeave => if panel::love_sure(Hit::LoveLeave) { together::leave(); },
            Hit::LoveDays(open) => {
                self.ask_blur();
                // (from the widget: the page has it)
                self.tab = panel::T_LOVE;
                panel::love_days(open);
            }
            Hit::LoveDaysMore => panel::love_days_on(),
            Hit::LoveDayName(i) => {
                self.widget_edit(love::NEW_DAY);
                self.w_text = match love::names().get(i as usize) {
                    Some(name) => format!("{name} "),
                    // what the calendar has on the day picked
                    None => calendar::own(self.picked_day().0),
                };
            }
            Hit::LoveDayAdd => self.love_day_add(),
            Hit::LoveDayDel(i) => love::remove_day(i as usize),
            Hit::LoveOpen => self.tab = panel::T_LOVE,
            Hit::LoveShot(what) => {
                self.ask_blur();
                match what {
                    love_pic::CHOOSE => self.love_pick_rx = Some((None, pick_picture(self.cap_hwnd().0 as isize, tr("A picture to send", "Chọn ảnh để gửi")))),
                    love_pic::SEND => love_pic::send(),
                    love_pic::PICK => {
                        love_pic::pick();
                        panel::love_shot(true);
                    }
                    love_pic::DRAWN.. => love_pic::drawing((what - love_pic::DRAWN) as usize),
                    love_pic::SAVE => love_pic::save(),
                    _ => panel::love_shot(false),
                }
            }
            Hit::LovePic(second) => self.love_pick_rx = Some((Some(second), pick_picture(self.cap_hwnd().0 as isize, tr("A picture for the love page", "Chọn ảnh cho trang Ngày yêu")))),
            Hit::LovePin => {
                // (on the left at first; Settings → Widgets has the other side)
                let pin = &mut self.w_pins[widgets::LOVE];
                *pin = if *pin == widgets::OFF { widgets::set_left(widgets::LOVE, true); widgets::NUMBER } else { widgets::OFF };
                widgets::save_pins(&self.w_pins);
                self.w_pinned_at = Instant::now() - Duration::from_secs(1);
            }
            Hit::LoveMode(m) => {
                self.ask_blur();
                love::set_mode(m);
                self.love_checked = None;
                self.w_pinned_at = Instant::now() - Duration::from_secs(1);
            }
            Hit::LoveBond(i) => {
                // (one of the usual ones: the card stays, to see what the two call each other now)
                match love::BONDS.get(i as usize) {
                    Some(b) => { self.widget_edit(love::BOND); self.w_text.clear(); love::set_bond(b.1); }
                    None => self.ask_blur(),
                }
                panel::love_called();
                self.love_checked = None;
                self.w_pinned_at = Instant::now() - Duration::from_secs(1);
            }
            Hit::LoveCall => { self.widget_edit(love::BOND); love::next_call(); panel::love_called(); }
            Hit::LovePhoto => if let Some((w, h, px)) = panel::love_photo(self.picked_day().1) {
                let copied = clip::write_image(self.hwnd, w, h, &px);
                std::thread::spawn(move || events::emit(Event::LovePhoto(controls::save_png(w, h, &px).is_some(), copied)));
            },
            Hit::LoveFirst => {
                reg::set_bool("LoveFromOne", !love::from_one());
                together::changed(true);
            }
            Hit::Arrange(what) => self.arrange(what),
            Hit::ArrangeReset if panel::arranging() == panel::PAGES_SET => {
                self.tab_hidden = 0;
                reg::set_dword(reg::SETTINGS, "PageHidden", 0);
                self.page_order = panel::page_order(&panel::DEFAULT_ORDER, "");
                save_page_order(&self.page_order);
            }
            Hit::ArrangeReset => self.apply_setting(panel::Setting::ControlsReset),
            Hit::Noise(kind) => self.set_noise(kind),
            Hit::Pomodoro => {
                if self.pomodoro>0 {
                    self.pomodoro=0;
                    self.timer=None;
                } else if self.timer.is_none() {
                    self.pomodoro=1;
                    let len=Duration::from_secs(25*60);
                    self.timer=Some((Instant::now()+len,len,true));
                }
                self.dirty=true;
            }
            Hit::AlarmAdd => {
                if self.ask_focus { self.ask_blur(); }
                if let Some(slot)=remind::add_slot(&mut self.alarm_count) {
                    self.alarm_slot=slot;
                    reg::set_dword(reg::SETTINGS,"AlarmCount",self.alarm_count as u32);
                    self.dirty=true;
                }
            }
            Hit::AlarmDel => {
                // keep a name being typed with its own alarm before the others move up
                if self.ask_focus { self.ask_blur(); }
                let (slot, count) = (self.alarm_slot, self.alarm_count);
                if self.ringing && self.ringing_slot == slot { self.stop_alarm(); }
                // a snooze or a queued ring stays with its alarm
                self.alarms[slot..count].rotate_left(1);
                self.alarm_count = remind::remove_slot(slot, count);
                self.alarms[count - 1] = remind::Alarm::load(count - 1);
                if self.ringing_slot > slot { self.ringing_slot -= 1; }
                self.alarm_slot = slot.min(self.alarm_count - 1);
                self.dirty = true;
            }
            Hit::AlarmSlot(slot) => {
                if self.ask_focus { self.ask_blur(); }
                self.alarm_slot = slot;
                self.dirty = true;
            }
            Hit::AlarmToggle => {
                let alarm = &mut self.alarms[self.alarm_slot];
                alarm.set(self.alarm_slot, !alarm.on, alarm.at);
            }
            Hit::AlarmStep(up) => {
                let s = remind::ALARM_STEP;
                let alarm = &mut self.alarms[self.alarm_slot];
                let at = (alarm.at + if up { s } else { 1440 - s }) % 1440;
                alarm.set(self.alarm_slot, alarm.on, at);
            }
            Hit::Break(m) => {
                self.break_every = m;
                self.break_since = Instant::now();
                remind::save_break_every(m);
            }
            Hit::Nudge(k, m) => {
                let k = k as usize;
                self.nudges[k] = (m, Instant::now());
                remind::save_nudge_every(k, m);
            }
            Hit::UpdateCheck => update::retry(),
            Hit::Report => {
                use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
                let screen = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
                clip::write_text(self.hwnd, &guard::report(screen, self.canvas.scale, self.taskbar));
                controls::open_url("https://github.com/nameisminh/mig/issues/new");
                self.show(Act::Info { icon: '\u{EBE8}', label: tr("Report copied", "Đã chép báo lỗi").into(),
                    state: tr("Paste it on GitHub", "Dán vào trang GitHub").into(), on: true });
            }
            Hit::Disconnect(id) => remote::disconnect(id),
            Hit::Extra(id) => self.extra(id),
            Hit::UpdateManual => controls::open_url(update::RELEASES),
            Hit::Update => {
                self.open = false; // the island shows how the download goes
                update::install(false);
            }
            Hit::Media(c) => {
                let _ = self.cmd.send(c);
            }
            Hit::VolumeMute => audio::send(audio::Cmd::ToggleMute),
            Hit::Mixer => {
                // back from the devices to the apps, then to the buttons
                if mixer::picking() { mixer::pick(false) } else { mixer::show(!mixer::shown()) }
                self.pop_at = self.clock.at;
            }
            Hit::Outputs => {
                mixer::pick(true);
                self.pop_at = self.clock.at;
            }
            Hit::Output(id) => {
                if let Some(key) = mixer::choose(id) {
                    audio::send(audio::Cmd::UseDevice(key));
                }
            }
            Hit::AppMute(id) => {
                if let Some((level, muted)) = mixer::change(id, None) {
                    audio::send(audio::Cmd::SetApp(id, level, muted));
                }
            }
            Hit::MicMute | Hit::CallMute => audio::send(audio::Cmd::ToggleMicMute),
            Hit::Dark => {
                self.dark = !self.dark;
                let dark = self.dark;
                std::thread::spawn(move || controls::set_dark_mode(dark));
            }
            Hit::Radio(wifi) => quick::toggle(wifi),
            Hit::PowerMode(m) => quick::set_power_mode(m),
            Hit::Snip => {
                self.open = false;
                controls::open_url("ms-screenclip:");
            }
            Hit::Launch(i) => {
                let Some(&(en, vi, _, _, url)) = panel::LAUNCH.get(i as usize) else { return };
                recent::log(6,tr(en,vi));
                if !url.is_empty() {
                    self.open = false;
                    controls::open_url(url);
                } else if let Some(img) = self.clips.iter().take(1).find_map(|c| c.image.clone()) {
                    // the converter: the newest copied picture, else pick a file
                    self.conv = Some((ConvSrc::Clip(img), convert::Opts::load()));
                } else {
                    self.conv_rx = Some(pick_file(self.cap_hwnd().0 as isize,
                        tr("File to convert", "Chọn tệp để chuyển đổi"),
                        tr("Images, video, music", "Ảnh, video, nhạc"),
                        "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp;*.heic;*.tif;*.tiff;*.mp4;*.m4v;*.mov;*.mkv;*.avi;*.wmv;*.3gp;*.webm;*.mp3;*.m4a;*.wav;*.wma;*.aac;*.flac",
                    ));
                }
            }
            Hit::Shot => {
                self.open = false;
                self.shot_at = Some(Instant::now() + Duration::from_millis(350));
            }
            Hit::Record => self.toggle_recording(false),
            Hit::Voice => self.toggle_voice(),
            Hit::RecFolder => record::open_folder(),
            Hit::Ocr => self.pick_region(select::Purpose::Text),
            Hit::Tool(3) => self.home_layout.qr = !self.home_layout.qr,
            Hit::Tool(t) => {
                self.home_layout.qr = false;
                self.home_tool(t);
            }
            Hit::QrTool(scan) => {
                self.home_layout.qr = false;
                if scan { self.pick_region(select::Purpose::Qr) } else { self.home_tool(3) }
            }
            Hit::GreetingReplay => {
                if self.ask_focus { self.ask_blur(); }
                if !self.ringing && !matches!(self.act,Some((Act::Offer {..},_))) {
                    self.open=false;
                    self.hover_opened=false;
                    self.hover_since=None;
                    self.greeting=Some(greeting::Greeting::preview(sys::reduce_motion()));
                    self.dirty=true;
                }
            }
            Hit::HomeEdit => self.home_layout.edit = if self.home_layout.edit.is_some() { None } else { Some(0) },
            Hit::HomeSlot(i) => self.home_layout.edit = Some(i as usize),
            Hit::HomePick(i) => self.home_layout.pick(i),
            Hit::CamStart => {
                if self.open && self.tab == panel::T_MIRROR && !self.in_sw {
                    set_capture(self.hwnd, false);
                    self.mirror_private = true;
                    camera::start();
                }
            }
            Hit::CamStop => camera::stop(),
            Hit::CamShare => camera::toggle_share(),
            Hit::CamPrivacy => {
                self.open = false;
                controls::open_url("ms-settings:privacy-webcam");
            }
            Hit::MusicBig(big) => self.music.big = big,
            Hit::QrLog(i) => {
                // show a saved code again on its card (the panel makes way for it)
                if let Some(text) = saved::list().get(i).cloned() {
                    let link = text.trim().starts_with("https://") || text.trim().starts_with("http://");
                    let pic = saved::picture(&text).map(|(w, h, px)| (w, h, Arc::new(px)));
                    self.open = false;
                    self.show(Act::Qr { text, link, pic, ocr: false });
                }
            }
            Hit::QrLogDel(i) => saved::remove(i),
            Hit::ColorSwatch(i) => {
                if let Some(&rgb) = saved::colors().get(i) {
                    let hex = saved::hex(rgb);
                    let ok = clip::write_text(self.hwnd, &hex);
                    self.show(Act::Info { icon: '\u{E790}', label: hex, state: if ok { tr("copied", "đã copy") } else { tr("not copied", "chưa copy được") }.into(), on: ok });
                }
            }
            Hit::ColorDel(i) => saved::remove_color(i),
            Hit::HomeLeft(n) => {
                self.music.home_left = n.min(3);
                reg::set_dword(reg::SETTINGS, "HomeLeft", self.music.home_left as u32);
            }
            Hit::AppPin(i) => {
                if let Some(p) = pins::list().get(i) {
                    // it hops while it starts, like on a dock; the panel folds after (see tick)
                    controls::open_url(&p.path);
                    if sys::reduce_motion() {
                        self.open = false;
                    } else {
                        self.hop = Some((i, Instant::now()));
                    }
                    self.dirty = true;
                }
            }
            Hit::AppPinDel(i) => pins::remove(i),
            Hit::AppPinAdd => self.pin_rx = Some(pick_file(self.cap_hwnd().0 as isize, tr("App to pin", "Chọn app để ghim"), tr("Apps", "Ứng dụng"), "*.exe;*.lnk;*.url;*.bat;*.cmd")),
            Hit::LyricsHide(hide) => self.hide_lyrics(hide),
            Hit::Stage => self.toggle_stage(),
            Hit::RecVol(_) | Hit::ThemeTune(_) | Hit::EyeTune(_) | Hit::EyeShape(_) => {}
            Hit::ClipPin(i) => self.toggle_pin(i),
            Hit::ClipDelete(i) => {
                if i < self.clips.len() {
                    let item = self.clips.remove(i);
                    if item.pinned { clip::save_pins(&self.clips); }
                    self.undo.copies(vec![(i, item)]);
                    self.clip_scroll = self.clip_scroll.min(self.clips.len().saturating_sub(1));
                }
            }
            Hit::Clip(i) => {
                if self.copy_clip(i) {
                    self.show(Act::Info {
                        icon: '\u{E8C8}',
                        label: tr("Copied", "Đã copy").into(),
                        state: tr("Ready to paste", "Sẵn sàng dán").into(),
                        on: true,
                    });
                    self.open = false;
                }
            }
            Hit::ClipClear => {
                let items = self.clips.iter().enumerate().filter(|(_,c)| !c.pinned)
                    .map(|(i,c)| (i,c.clone())).collect();
                self.undo.copies(items);
                self.clips.retain(|c| c.pinned);
            }
            Hit::ClipSearch => self.ask_focus_on(),
            Hit::SetSearch => self.set_search_on(),
            Hit::SetSearchClear => {
                self.set_query.clear();
                self.set_search_on();
            }
            Hit::SetResult(p, y) => self.set_go(p, y as f32),
            // a kept notification: open its app
            Hit::Note(id) => {
                let aumid = studio::HISTORY.with_borrow(|q| q.iter().find(|n| n.id == id).map(|n| n.aumid.clone()));
                if let Some(aumid) = aumid.filter(|a| !a.is_empty()) {
                    controls::open_url(&format!("shell:AppsFolder\\{aumid}"));
                    self.open = false;
                }
            }
            Hit::CalendarLink => self.open_settings(Some(panel::SP_ALARM)),
            Hit::Place(i) => {
                let spot = match i {
                    0 => None,
                    // (gone from the list meanwhile: nothing to pick)
                    i => match weather::listed(&self.w_text).0.into_iter().nth(i as usize - 1) {
                        Some(s) => Some(s),
                        None => return,
                    },
                };
                weather::choose(spot);
                self.ask_blur();
            }
            Hit::TodoOpen => self.tab = panel::T_TODO,
            Hit::PeekTool(t) => self.peek_tool(t),
            Hit::ClipView(i) => {
                if let Some(it) = self.clips.get(i).cloned() {
                    self.sheet = Some(peek::clip(&it));
                    self.peek_rx = None;
                    self.peek_src = Some(PeekSrc::Clip(it));
                    self.peek_scroll = 0.0;
                }
            }
            Hit::ShelfView(id) => {
                shelf::mark_used(id);
                if let Some(it) = shelf::get(id) {
                    self.sheet = None;
                    self.peek_rx = Some(peek::file(it.path.clone(), it.name));
                    self.peek_src = Some(PeekSrc::File(it.path));
                    self.peek_scroll = 0.0;
                }
            }
            Hit::PeekClose | Hit::PeekX => self.close_peek(),
            Hit::PeekBack => {
                if let Some((p, scroll)) = self.peek_stack.pop() {
                    self.sheet = Some(p);
                    self.peek_rx = None;
                    self.peek_scroll = scroll;
                    self.peek_zoom = 1.0;
                    self.peek_anchor = None;
                }
            }
            Hit::PeekImage => {}
            Hit::PeekPicture(k) => {
                if let Some(rx) = self.sheet.as_ref().and_then(|p| peek::picture(p, k)) {
                    self.peek_push(rx);
                }
            }
            Hit::PeekPage(next) => {
                // (the page shown stays until the other is drawn)
                if let Some((p, path, (i, n))) = self.sheet.as_ref().filter(|_| self.peek_rx.is_none()).and_then(|p| Some((p, p.path.clone()?, p.page?))) {
                    let to = if next { (i + 1).min(n - 1) } else { i.saturating_sub(1) };
                    if to != i {
                        self.peek_rx = Some(peek::page(path, p.title.clone(), to));
                    }
                }
            }
            Hit::PeekEntry(k) => {
                let next = match self.sheet.as_ref().map(|p| &p.body) {
                    Some(peek::Body::Files { list, archive, .. }) => list.get(k).map(|e| (e.name.clone(), e.dir, e.path.clone(), archive.clone())),
                    _ => None,
                };
                match next {
                    // a folder on disk opens in Explorer
                    Some((_, true, Some(path), _)) => {
                        controls::open_url(&path);
                        self.close_peek();
                        self.open = false;
                    }
                    Some((name, false, Some(path), _)) => {
                        let leaf = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
                        self.peek_push(peek::file(path, leaf));
                    }
                    Some((name, false, None, Some(archive))) => self.peek_push(peek::entry(archive, name)),
                    _ => {}
                }
            }
            Hit::PeekLink => {
                if let Some((_, url)) = self.sheet.as_ref().and_then(|p| p.link.clone()) {
                    controls::open_url(&url);
                    self.close_peek();
                    self.open = false;
                }
            }
            // a file opened from a list (or a shelf file): open what the sheet shows
            Hit::PeekAct if !self.peek_stack.is_empty() || matches!(self.peek_src, Some(PeekSrc::File(_))) => {
                if let Some(path) = self.sheet.as_ref().and_then(|p| p.path.clone()) {
                    self.close_peek();
                    controls::open_url(&path);
                    self.open = false;
                }
            }
            Hit::PeekAct => match self.peek_src.take() {
                Some(PeekSrc::Clip(it)) => {
                    self.close_peek();
                    // the list may have moved since: find the same item again
                    if let Some(i) = self.clips.iter().position(|c| c.same(&it)) {
                        if self.copy_clip(i) {
                            self.show(Act::Info {
                                icon: '\u{E8C8}',
                                label: tr("Copied", "Đã copy").into(),
                                state: tr("Ready to paste", "Sẵn sàng dán").into(),
                                on: true,
                            });
                            self.open = false;
                        }
                    }
                }
                Some(PeekSrc::File(path)) => {
                    self.close_peek();
                    controls::open_url(&path);
                    self.open = false;
                }
                Some(PeekSrc::Notes) => self.peek_src = Some(PeekSrc::Notes),
                None => {}
            },
            Hit::Shelf(id) | Hit::ShelfOpen(id) => {
                // a click opens it in its app
                if let Some(it) = shelf::get(id).filter(|i| !i.copying) {
                    shelf::mark_used(id);
                    recent::log(7,&it.name);
                    controls::open_url(&it.path);
                    self.open = false;
                }
            }
            Hit::ShelfDel(id) => {
                let mut sel = shelf::Selection::default();
                sel.toggle(id);
                sel.prepare(&shelf::items(), self.shelf_filter, shelf::now());
                self.shelf_selection = sel.confirm.then_some(sel);
            }
            Hit::ShelfPhone(id) => {
                shelf::mark_used(id);
                // no phone yet: the same as sending from the tray (how to connect one, it waits)
                if !remote::push(id) {
                    if let Some(it) = shelf::get(id) {
                        self.send_to_phone(vec![it.path]);
                    }
                }
            }
            Hit::ShelfPick => self.shelf_pick_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to keep on the shelf", "Chọn file đưa vào Kệ file"))),
            Hit::ShelfToPhone => self.send_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to send to the phone", "Chọn file gửi sang điện thoại"))),
            Hit::ShelfConvert(id) => {
                shelf::mark_used(id);
                if let Some(it) = shelf::get(id) {
                    self.conv = Some((ConvSrc::Files(vec![it.path]), convert::Opts::load()));
                }
            }
            Hit::ClipConvert(i) => {
                if let Some(img) = self.clips.get(i).and_then(|c| c.image.clone()) {
                    self.conv = Some((ConvSrc::Clip(img), convert::Opts::load()));
                }
            }
            Hit::ConvGo => {
                if let Some((src, opts)) = self.conv.take() {
                    opts.save();
                    match src {
                        ConvSrc::Files(paths) if paths.iter().all(|p| convert::is_media(p)) => {
                            // video takes a while: say it started
                            self.show(Act::Info {
                                icon: '\u{E8B2}', // movie
                                label: format!("{} {}", tr("Converting to", "Đang đổi sang"), convert::MEDIA[opts.media.min(convert::MEDIA.len() - 1)]),
                                state: format!("{} {} · {}", paths.len(), tr("files", "tệp"), tr("it tells you when done", "xong sẽ báo")),
                                on: true,
                            });
                            convert::spawn_media(paths, opts);
                        }
                        ConvSrc::Files(paths) if paths.iter().all(|p| convert::is_pdf(p)) => {
                            // a long PDF read page by page takes a while too
                            self.show(Act::Info {
                                icon: '\u{E8A5}', // a PDF
                                label: format!("{} {}", tr("Converting to", "Đang đổi sang"), convert::PDF_TO[opts.pdf.min(convert::PDF_TO.len() - 1)]),
                                state: format!("{} {} · {}", paths.len(), tr("files", "tệp"), tr("it tells you when done", "xong sẽ báo")),
                                on: true,
                            });
                            convert::spawn_pdf(paths, opts);
                        }
                        ConvSrc::Files(paths) => convert::spawn(paths, opts),
                        ConvSrc::Clip(img) => match clip::dib_rgba(&img.dib) {
                            Some((w, h, px)) => convert::spawn_pixels(w, h, px, opts),
                            None => events::log("convert: clipboard image in an unknown layout"),
                        },
                    }
                    // the new files land on the shelf
                    self.tab = panel::T_SHELF;
                }
            }
            Hit::ConvTrim => {
                if let Some((ConvSrc::Files(paths), _)) = self.conv.take() {
                    if let Some(p) = paths.into_iter().next() { self.open_trim(p); }
                }
            }
            Hit::ConvCancel => self.conv = None,
            Hit::ConvBlock => {}
            Hit::RecPause | Hit::Offer(_) | Hit::QrBtn(_) | Hit::AlarmBtn(_) | Hit::NotifMute | Hit::ClipCard | Hit::ClipFolder | Hit::ClipGif | Hit::ClipTrim | Hit::CardBtn(_) | Hit::Trim | Hit::Pin(_) => {}
            Hit::Phone => {
                if remote::info().is_some() {
                    remote::stop();
                } else if !remote::start() {
                    self.show(Act::Info {
                        icon: '\u{E8EA}',
                        label: tr("Phone remote", "Remote điện thoại").into(),
                        state: tr("Couldn't open a port", "Không mở được cổng").into(),
                        on: false,
                    });
                    self.open = false;
                }
            }
            Hit::PhoneZoom => {
                self.phone_zoom = !self.phone_zoom;
                self.last_key.clear();
                self.dirty = true;
            }
            Hit::PhoneKey => remote::new_key(),
            Hit::PhoneRelay => self.toggle_relay(),
            Hit::Volume | Hit::AppVol(_) | Hit::Bright | Hit::Seek | Hit::MirrorFrost => {}
        }
    }
}
