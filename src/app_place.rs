//! Where the island sits: its edge, monitor, drag offset, and full-screen apps.

use super::*;

impl App {
    /// Taskbar mode: bottom edge of the collapsed pill (centered in the taskbar).
    pub(super) fn pill_bottom(&self) -> f32 {
        (WIN_H - self.tb_h / 2.0 + PILL_H / 2.0).min(WIN_H - 2.0)
    }

    /// Taskbar mode: how far a floating card is raised above the pill's place.
    pub(super) fn float_lift(&self) -> f32 {
        // blended into the taskbar the panel grows straight out of it; otherwise it floats
        let gap = if self.tb_color.is_some() && !self.tb_card() { 0.0 } else { FLOAT_GAP };
        self.pill_bottom() - (WIN_H - self.tb_h - gap)
    }

    /// 0 = collapsed pill in the taskbar, 1 = card floating above it.
    pub(super) fn floating(&self) -> f32 {
        if self.taskbar { (self.lift.pos / self.float_lift()).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// Registry value holding the sideways position of the current mode.
    /// The preset sideways positions (left, center, right of the monitor), logical px.
    pub(super) fn align_offsets(&self) -> [f32; 3] {
        let q = (self.mon_rect.right - self.mon_rect.left) as f32 / self.canvas.scale / 4.0;
        [-q, 0.0, q]
    }

    /// Which preset the island sits at, if any (it may have been dragged elsewhere).
    pub(super) fn align_index(&self) -> Option<usize> {
        self.align_offsets().iter().position(|o| (o - self.offset_x).abs() < 2.0)
    }

    /// Move to a preset position, gliding there on the nudge spring.
    pub(super) fn align_to(&mut self, i: usize) {
        let Some(&to) = self.align_offsets().get(i) else { return };
        let from = self.offset_x;
        self.offset_x = to;
        self.save_offset();
        self.place();
        // place() may clamp: glide by the distance actually moved
        let moved = self.offset_x - from;
        self.nudge.snap(self.nudge.pos - moved);
        self.nudge_px = i32::MIN;
    }

    pub(super) fn offset_key(&self) -> &'static str {
        if self.taskbar { "TaskbarX" } else { "IslandX" }
    }

    pub(super) fn save_offset(&self) {
        if self.profiles.original.is_some(){return}
        reg::set_dword(reg::SETTINGS, self.offset_key(), self.offset_x.round() as i32 as u32);
    }

    /// Saved sideways position for the current mode; NaN = not set yet (place() picks a default).
    pub(super) fn load_offset(&self) -> f32 {
        reg::get_dword(reg::SETTINGS, self.offset_key()).map(|v| v as i32 as f32).unwrap_or(f32::NAN)
    }

    /// Switch between the island at the top edge and the island inside the taskbar.
    /// Starts the switch animation: the island shrinks to a dot and slides out through its
    /// edge; `finish_switch` then moves it to the other edge, where it slides back in.
    pub(super) fn switch_dock(&mut self, change: DockSwitch) {
        if change.taskbar() == self.taskbar || self.switch.is_some() {
            return;
        }
        self.switch = Some(change);
        self.open = false;
        self.act = None;
    }

    pub(super) fn finish_switch(&mut self, change: DockSwitch) {
        let on = change.taskbar();
        self.save_offset();
        self.taskbar = on;
        reg::set_bool("Taskbar", on);
        self.offset_x = self.load_offset();
        self.lift.snap(0.0);
        self.place();
        self.switch = None;
        self.tb_sampled = Instant::now() - Duration::from_secs(10);
        // start just outside the new edge and spring back in
        self.drop.snap(self.hide_dist());
        if matches!(change, DockSwitch::PullUp) && !sys::reduce_motion() {
            self.greeting = Some(greeting::Greeting::pull_up());
        }
    }

    /// Taskbars win the z-order when clicked, and so does a window pinned on top; put the island
    /// back on top of it.
    pub(super) fn raise_over_taskbar(&self) {
        if (self.taskbar || ontop::pinned(HWND(self.front as _))) && self.shown {
            unsafe {
                let _ = SetWindowPos(self.hwnd, Some(shelf::island_top()), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                // the settings panel stays over the island
                if let Some(h) = self.sw_hwnd {
                    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
        }
    }

    /// The screens changed: to the place the user gave it (a smaller screen for a moment, as a
    /// game brings one, had pushed it aside).
    pub(super) fn replace(&mut self) {
        if self.profiles.original.is_none() && self.moving.is_none() {
            self.offset_x = self.load_offset();
        }
        self.place();
    }

    /// Put the window on the chosen monitor (primary by default), at that monitor's DPI:
    /// along the top edge, or over the taskbar at the bottom in taskbar mode.
    pub(super) fn place(&mut self) {
        unsafe {
            let mon = monitors::pick();
            let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(mon, &mut mi);
            let (mut dx, mut dy) = (96u32, 96u32);
            let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
            let dpi = dx as f32 / 96.0;
            // the size setting scales everything; in the taskbar the pill must still fit inside it
            let tb_log = (mi.rcMonitor.bottom - mi.rcWork.bottom) as f32 / dpi;
            let tb_log = if tb_log >= 24.0 { tb_log } else { 48.0 };
            let ui = if self.taskbar { self.ui_scale.min(((tb_log - 6.0) / PILL_H).max(1.0)) } else { self.ui_scale };
            let scale = dpi * ui;
            if (scale - self.canvas.scale).abs() > 0.001 {
                let dc=self.dib_dc;
                let Some((bmp,bits))=self.canvas.resize_with(WIN_W,WIN_H,scale,|c|make_dib(dc,c)) else{return};
                self.rows = (0, usize::MAX);
                SelectObject(dc,bmp.into());
                let _=DeleteObject(self.dib_bmp.into());
                (self.dib_bmp,self.dib_bits)=(bmp,bits);
                self.fresh.set(true);
            }
            let (pw, ph) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
            let r = mi.rcMonitor;
            let mon_w = (r.right - r.left) as f32 / scale;
            // taskbar height = what the work area leaves at the bottom (48 when it auto-hides)
            let tb = (r.bottom - mi.rcWork.bottom) as f32 / scale;
            self.tb_h = if tb >= 24.0 { tb } else { 48.0 };
            if self.offset_x.is_nan() {
                // first time in taskbar mode: the empty stretch left of the centered icons
                self.offset_x = if self.taskbar { -mon_w / 4.0 } else { 0.0 };
            }
            // keep the open square on the monitor wherever the island was dragged
            let max_off = ((mon_w - MUSIC_WIDE.0) / 2.0 - 8.0).max(0.0);
            self.offset_x = self.offset_x.clamp(-max_off, max_off);
            let x = r.left + (r.right - r.left - pw) / 2 + (self.offset_x * scale).round() as i32;
            let y = if self.taskbar { r.bottom - ph } else { r.top };
            self.home = (x, y);
            self.mon_rect = r;
            if self.taskbar {
                taskbar::refresh(r);
            }
            // Only push() may move or size the HWND. Publishing the entire canvas
            // here could leave a stale 600x432 capture target on an identical redraw.
            self.pushed.set(None);
            let _ = SetWindowPos(self.hwnd, Some(shelf::island_top()), 0, 0, 0, 0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            self.last_key.clear(); // force a redraw
        }
    }

    /// Files dragged near the island land on the shelf, not only right on its shape: while the
    /// mouse button is held and has moved from somewhere outside, an invisible zone around the
    /// island takes the drop (see shelf::catch_zone). A press that begins in the zone (a click on
    /// a tab of the window under it) never raises it, so that window gets its click as always.
    pub(super) fn step_drop_catch(&mut self) {
        let held = sys::primary_down();
        let cur = sys::cursor_pos();
        if !held {
            self.press_from = None;
            shelf::catch_zone(None);
            return;
        }
        let (from, raised) = *self.press_from.get_or_insert((cur.unwrap_or_default(), false));
        let isl = self.island_screen();
        let m = self.mon_rect;
        let pad = (DROP_CATCH_PAD * self.canvas.scale).round() as i32;
        let zone = shelf::catch_rect((isl.left, isl.top, isl.right, isl.bottom), pad, (m.left, m.top, m.right, m.bottom));
        let inside = |p: (i32, i32)| p.0 >= zone.0 && p.0 < zone.2 && p.1 >= zone.1 && p.1 < zone.3;
        let moved = cur.is_some_and(|c| (c.0 - from.0).abs() + (c.1 - from.1).abs() > 8);
        // once up it stays for the rest of the drag, also when the island opens for the drop
        let up = self.shown && !self.click_through && (raised || (!inside(from) && moved));
        self.press_from = Some((from, up));
        shelf::catch_zone(up.then_some(zone));
    }

    /// "Dynamic over full screen": while a full-screen app hides the island, something happening
    /// (a notification, the volume, an alarm…) brings it up just for as long as that shows; then
    /// it hides again (that a recording is still running or paused, and the last minute before
    /// a shutdown, show even with this off). Run every frame, so an activity that just came is never dropped unseen.
    pub(super) fn settle_fullscreen(&mut self) {
        let pops = self.fs_cover && (matches!(self.act, Some((Act::RecLong { .. }, _)))
            || record::paused() && matches!(self.act, Some((Act::Rec { .. }, _)))
            || self.shutdown_ask
            || self.ringing
            || fs_dynamic() && (self.act.as_ref().is_some_and(|(a, _)| pops_over_fullscreen(a))));
        if pops != self.fs_popup {
            self.fs_popup = pops;
            self.dirty = true;
        }
        self.fs_hidden = self.fs_cover && !self.fs_popup;
        if self.fs_popup {
            // just a glance: no panel opens over the game
            self.open = false;
        }
    }

    /// Where the closed island sits, a little in from its edges (px): what covers this, covers it.
    /// (Not where it is now: the open panel hangs over a game that leaves the island alone.)
    fn seat(&self) -> RECT {
        let (s, r) = (self.canvas.scale, self.mon_rect);
        let mid = self.origin().0 + self.canvas.pm.width() as i32 / 2;
        let px = |v: f32| (v * s).round() as i32;
        let (top, bottom) = if self.taskbar { (r.bottom - px(self.tb_h), r.bottom) } else { (r.top, r.top + px(TOP + PILL_H)) };
        RECT { left: mid - px(PILL_LINE_MIN / 2.0), top: top + px(12.0), right: mid + px(PILL_LINE_MIN / 2.0), bottom: bottom - px(12.0) }
    }

    /// Hide while a full-screen app (game, video) is in front on the primary monitor.
    pub(super) fn check_fullscreen(&mut self) {
        // (at once when another window comes to the front: a clicked taskbar covers the island)
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        if self.fs_checked.elapsed() < Duration::from_millis(400) && front == self.fs_front {
            // (the taskbar comes over the island without coming to the front, too)
            if self.taskbar && self.shown && !self.capture_overlay && taskbar::covers(self.hwnd) {
                self.raise_over_taskbar();
            }
            return;
        }
        self.fs_front = front;
        self.fs_checked = Instant::now();
        // (Windows tells of a new resolution or screen, but that message is lost when it comes
        // while the island is busy: it stood off the screen then)
        if monitors::rect(monitors::current()).or_else(|| monitors::rect(monitors::pick())).is_some_and(|r| r != self.mon_rect) {
            self.replace();
        }
        let exe = foreground_exe().unwrap_or_default();
        let fullscreen = unsafe { foreground_is_fullscreen(self.hwnd) };
        self.capture_overlay = fullscreen && is_region_picker(&exe);
        // A picker covers the monitor. Do not re-raise mig over its overlay,
        // shrink the island or record the picker in the list of games.
        if self.capture_overlay { return; }
        // Alt + Tab, Task view: all stays as it is until a window is chosen
        if unsafe { is_switcher(&foreground_class()) && foreground_on_screen() } {
            self.raise_over_taskbar();
            return;
        }
        let was = self.fs_cover;
        // mig's own full-screen lyrics: out of its way, and it is no game
        if fullscreen && stage::is(front) {
            self.dirty |= !was || self.fs_line;
            (self.fs_cover, self.fs_game, self.fs_line) = (true, false, false);
            return;
        }
        self.raise_over_taskbar();
        if self.games_at.elapsed() > Duration::from_secs(60) {
            self.games = reg::game_exes();
            self.games_at = Instant::now();
        }
        self.fs_hidden = fullscreen;
        // full screen and not a browser / video player, or a known game even in a window (unless
        // "Show over windowed games" is on); a game left with the Win key stays the foreground
        // window though minimised: the desktop shows then. A game's window that leaves the
        // island's place free (over the taskbar, on another screen) is no reason to go
        let game_up = !fs_windowed() && !exe.is_empty() && is_known_game(&exe, &self.games) && unsafe { foreground_on_screen() && foreground_over(self.seat()) };
        self.fs_game = (self.fs_hidden && !is_video_app(&exe)) || game_up;
        let game = self.fs_game || (is_known_game(&exe, &self.games) && unsafe { foreground_on_screen() });
        if modes::seen(&exe, game, fullscreen && is_video_app(&exe)) {
            self.dirty = true;
        }
        self.fs_hidden |= self.fs_game;
        if self.fs_hidden && !exe.is_empty() {
            // remembered for the tray's "Show over full-screen apps"
            if self.fs_seen.first() != Some(&exe) {
                self.fs_seen.retain(|e| *e != exe);
                self.fs_seen.insert(0, exe.clone());
                self.fs_seen.truncate(FS_SEEN_MAX);
                reg::set_string("FsSeenApps", &self.fs_seen.join("\n"));
            }
            // an app the user chose to keep the island over
            if self.fs_show.contains(&exe) {
                (self.fs_hidden, self.fs_game) = (false, false);
            }
        }
        // "Thin line": a full-screen video (not a game) or a browser filling the screen (with the
        // island at the top, where it would sit over the tabs) shrinks it to a line instead
        let browsing = !self.taskbar && is_browser(&exe) && unsafe { foreground_maximized(self.hwnd) && foreground_on_screen() };
        let line = fs_line_on()
            && !exe.is_empty()
            && ((self.fs_hidden && (!self.fs_game || fs_line_game())) || browsing)
            && !fs_line_off().contains(&exe)
            && std::env::var_os("ISLAND_NO_FS").is_none();
        if line {
            self.fs_hidden = false;
            // a browser is listed in Settings to turn the line off for, like a full-screen app
            if self.fs_seen.first() != Some(&exe) {
                self.fs_seen.retain(|e| *e != exe);
                self.fs_seen.insert(0, exe.clone());
                self.fs_seen.truncate(FS_SEEN_MAX);
                reg::set_string("FsSeenApps", &self.fs_seen.join("\n"));
            }
        }
        if line != self.fs_line {
            self.fs_line = line;
            self.dirty = true;
        }
        // debug: ISLAND_NO_FS=1 stays up over full-screen apps (for screenshots)
        if std::env::var_os("ISLAND_NO_FS").is_some() {
            (self.fs_hidden, self.fs_game) = (false, false);
        }
        // debug: ISLAND_LINE=1 acts as if a browser filled the screen
        if std::env::var_os("ISLAND_LINE").is_some() {
            self.fs_line = true;
        }
        self.fs_cover = self.fs_hidden;
        if self.fs_cover && !was {
            guard::hide_log(&format!("{} {}", exe_label(&exe), if fullscreen { "full screen" } else { "game window" }));
        }
        // while the island shows in captures the open panel would read itself: wait until it closes
        if self.taskbar && self.tb_sampled.elapsed() > Duration::from_secs(2) && !(self.capture && self.open) {
            self.tb_sampled = Instant::now();
            self.sample_taskbar_color();
        }
    }
}
