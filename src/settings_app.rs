//! The settings window's side of the app: opening and closing it, drawing it, and its mouse and
//! keys. Its clicks go through the island's own handlers (on_down / on_move / on_up) with the
//! window's hits and pointer swapped in, so every setting works the same in both.

use super::*;

impl App {
    /// The window mouse capture goes to: the settings window while its input is handled.
    pub(super) fn cap_hwnd(&self) -> HWND {
        if self.in_sw { self.sw_hwnd.unwrap_or(self.hwnd) } else { self.hwnd }
    }

    /// Open the settings window on `page` (or where it was), or bring it forward.
    pub(super) fn open_settings(&mut self, page: Option<u8>) {
        if let Some(p) = page {
            self.settings_page = p.min(panel::SETTINGS_PAGES - 1);
        }
        self.menu = None;
        // a newer mig may be out since the last look (it is asked every 6 hours otherwise)
        crate::update::check_soon();
        // from inside the window itself (a search result): it is lent to the click's handler
        // just now, not gone; the page is all there is to change (with_sw starts it at its top)
        if self.in_sw && self.sw.is_none() {
            return;
        }
        // the panel grows out of the island: the island's own panel folds away meanwhile, and
        // comes back on the same tab when the settings close
        if self.sw.as_ref().is_none_or(|sw| sw.closing) {
            self.sw_back = self.open.then_some(self.tab);
        }
        self.open = false;
        self.dirty = true;
        if let Some(sw) = self.sw.as_mut() {
            if page.is_some() {
                sw.scroll = 0.0;
            }
            // folding away: open again from where it is
            sw.closing = false;
            sw.dirty = true;
            let h = sw.hwnd;
            unsafe {
                if IsIconic(h).as_bool(){let _=ShowWindow(h,SW_RESTORE);}else if !IsWindowVisible(h).as_bool(){let _=ShowWindow(h,SW_SHOW);}
                let _ = SetForegroundWindow(h);
            }
            return;
        }
        let title = format!("mig · {}", tr("Settings", "Cài đặt"));
        let Some(mut sw) = setwin::create(Some(sw_proc), &title, self.island_screen()) else { return };
        if let Some(s) = std::env::var("ISLAND_SW_SCROLL").ok().and_then(|v| v.parse().ok()) {
            sw.scroll = s;
        }
        // debug: ISLAND_SW_FIND=<text> opens with that typed in the search box
        if let Ok(q) = std::env::var("ISLAND_SW_FIND") {
            self.set_query = q;
        }
        let h = sw.hwnd;
        set_capture(h, true);
        self.sw_hwnd = Some(h);
        self.sw = Some(sw);
        self.sw_draw();
        unsafe {
            let _ = ShowWindow(h, SW_SHOW);
            let _ = SetForegroundWindow(h);
        }
    }

    /// Close the settings panel: it folds back into the island, then goes (what was being typed
    /// is kept).
    pub(super) fn close_settings(&mut self) {
        if self.sw_typing {
            self.ask_blur();
        }
        self.menu = None;
        if let Some(sw) = self.sw.as_mut() {
            sw.closing = true;
            sw.dirty = true;
        } else if self.in_sw {
            // its own close button: the window is lent to the click's handler just now, it
            // folds once given back (with_sw)
            self.sw_fold = true;
        }
        // opened from a tab of the island: the island opens back on it while the settings fold
        // into it, one motion rather than one after the other
        if let Some(tab) = self.sw_back.take() {
            self.open = true;
            self.tab = tab;
            self.dirty = true;
            // the click that folded the settings may still be held: it is not a click beside the
            // island (which would close it again)
            self.was_down = true;
        }
    }

    /// The panel has folded into the island: it goes.
    fn drop_settings(&mut self) {
        self.sw_hwnd = None;
        // dropping it destroys the window and frees its canvas
        self.sw = None;
        panel::drop_ground();
        // opened from a tab of the island: back to it
        if let Some(tab) = self.sw_back.take() {
            self.open = true;
            self.tab = tab;
            self.menu = None;
            self.dirty = true;
        }
    }

    /// Run an input handler of the island for the settings window: its hits and pointer stand in
    /// for the island's meanwhile. `moved`: only the pointer moved (the island needn't redraw).
    pub(super) fn with_sw(&mut self, moved: bool, f: impl FnOnce(&mut App)) {
        let Some(mut sw) = self.sw.take() else { return };
        std::mem::swap(&mut self.hits, &mut sw.hits);
        let mouse = std::mem::replace(&mut self.mouse, sw.mouse);
        let dirty = self.dirty;
        let page = self.settings_page;
        let picking = self.menu == Some(210);
        self.in_sw = true;
        let private = extras::private();
        f(self);
        if private != extras::private() { set_capture(sw.hwnd, true); }
        self.in_sw = false;
        // a switch of language or light / dark: keep the frame from before to play the change over
        if let Some(t) = self.sw_trans.take() {
            sw.trans = Some((sw.canvas.pm.clone(), Instant::now(), t));
        }
        // a new page starts at its top
        if self.settings_page != page || picking != (self.menu == Some(210)) {
            sw.scroll = 0.0;
        }
        sw.mouse = std::mem::replace(&mut self.mouse, mouse);
        std::mem::swap(&mut self.hits, &mut sw.hits);
        if moved {
            self.dirty = dirty;
        }
        sw.dirty = true;
        if std::mem::take(&mut self.sw_fold) {
            sw.closing = true;
        }
        if self.sw.is_none() {
            self.sw = Some(sw);
        }
    }

    /// Draw the settings window and put it on screen.
    pub(super) fn sw_draw(&mut self) {
        let Some(mut sw) = self.sw.take() else { return };
        let info = self.info.lock().unwrap().clone();
        let hover = sw.mouse.and_then(|m| sw.hits.at(m)).map(|r| r.hit);
        let mut hits = Hits(Vec::new());
        setwin::set_dim_now(sw.dim);
        sw.canvas.heard = reader::listening().then(Vec::new);
        let t0 = Instant::now();
        sw.grow_glass();
        let tg = Instant::now();
        {
            // the window always wears the theme: the island may have left its colors switched
            // off (white letters over a background picture or the taskbar), which on a light
            // theme put white words on the pale window
            let was = crate::theme::neutral();
            crate::theme::set_neutral(false);
            let ctx = panel_ctx!(self, &info, &[], hover, None, GREEN, &sw.fx, panel::T_SETTINGS);
            sw.height = panel::settings_window(&mut sw.canvas, &ctx, sw.glass_big.as_ref(), sw.shown, (panel::SW_W, panel::SW_H), &mut hits);
            crate::theme::set_neutral(was);
        }
        // a new language or light / dark still coming over the old frame
        if let Some((old, at, t)) = sw.trans.as_ref() {
            let p = at.elapsed().as_secs_f32() / t.secs();
            if p >= 1.0 || crate::sys::reduce_motion() {
                sw.trans = None;
            } else {
                setwin::draw_trans(&mut sw.canvas, old, *t, setwin::ease(p), crate::theme::palette().accent);
            }
        }
        // a search result was picked: once its page is drawn (and its height known), glide to it
        if let Some(y) = self.set_jump.take() {
            let room = (sw.height - (panel::SW_H - panel::SW_TOP)).max(0.0);
            sw.scroll = (y - panel::SW_TOP - 120.0).clamp(0.0, room);
            sw.glide = true;
        }
        let jumped = sw.glide;
        sw.hits = hits;
        if let Some(said) = sw.canvas.heard.take() {
            reader::publish(1, sw.hwnd, said, &sw.hits.0, (0.0, 0.0, panel::SW_W, panel::SW_H), sw.canvas.scale, (0, 0), None, false);
        }
        let ts = Instant::now();
        // cut to the panel's outline: the island's shape while it grows out of it
        sw.shape(sw.open_k);
        let t1 = Instant::now();
        sw.present();
        // debug: ISLAND_SW_PROF=<file> logs each frame: when it began, then glass, drawing, corners and presenting time (ms)
        if let Ok(p) = std::env::var("ISLAND_SW_PROF") {
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
                let _ = writeln!(f, "{} {:.2} {:.2} {:.2} {:.2} {:.2}", self.settings_page, t0.duration_since(self.start).as_secs_f64() * 1e3, (tg - t0).as_secs_f64() * 1e3, (ts - tg).as_secs_f64() * 1e3, (t1 - ts).as_secs_f64() * 1e3, t1.elapsed().as_secs_f64() * 1e3);
            }
        }
        // debug: ISLAND_SW_SNAP=<file.png> saves each frame of the window (for screenshots
        // without the screen); ISLAND_SW_SCROLL=<px> scrolls the page first
        // ({n} in the name: every frame numbered)
        if let Ok(path) = std::env::var("ISLAND_SW_SNAP") {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let _ = sw.canvas.pm.save_png(path.replace("{n}", &format!("{n:04}")));
        }
        // a jump just set the page gliding: keep drawing
        sw.dirty = jumped || sw.trans.is_some();
        sw.drawn_at = Instant::now();
        self.sw = Some(sw);
        // debug: ISLAND_SW_ENTER=1 (with ISLAND_SW_FIND) presses Enter in the search once it shows
        if std::env::var_os("ISLAND_SW_ENTER").is_some() && !self.set_query.is_empty() {
            if let Some((p, y)) = self.set_first.get() {
                self.set_go(p, y);
            }
        }
    }

    /// The settings window's frame: hover highlights fade, and it redraws when something
    /// changed (live values, like the gallery's CPU, once a second). True while it animates.
    pub(super) fn sw_tick(&mut self) -> bool {
        // folding away: into the island as it is now (it may be opening meanwhile)
        let island = self.island_screen();
        let Some(sw) = self.sw.as_mut() else { return false };
        if sw.closing {
            sw.anchor = island;
        }
        // the first step after a rest is one refresh, not the whole rest
        let raw = sw.ticked.elapsed().as_secs_f32();
        // (then whole refreshes: a frame woken a little late would land off its place, a fine shiver)
        let p = crate::vsync::period();
        let dt = if sw.moving { ((raw / p).round().max(1.0) * p).min(0.05) } else { raw.min(p) };
        sw.ticked = Instant::now();
        // minimized: nothing to see, nothing to draw
        if unsafe { IsIconic(sw.hwnd).as_bool() } {
            return false;
        }
        let target = sw.mouse.and_then(|m| sw.hits.at(m)).map(|r| r.hit);
        let mut moving = step_fx(&mut sw.fx, target, dt);
        // growing out of the island, or folding back into it
        // with the island's own motion (SHAPE_K): off at once, settled by ~0.45 s
        let to = if sw.closing { 0.0 } else { 1.0 };
        if sw.open_to != to {
            sw.open_to = to;
            sw.open_v = SHAPE_KICK * (to - sw.open_k);
        }
        // Windows' animations off: open or gone at once
        if sys::reduce_motion() {
            (sw.open_k, sw.open_v) = (to, 0.0);
            if sw.closing {
                self.drop_settings();
                return false;
            }
        }
        if sw.open_k != to || sw.open_v != 0.0 {
            let mut left = dt;
            while left > 0.0 {
                let s = left.min(1.0 / 480.0);
                sw.open_v += (SHAPE_K * (to - sw.open_k) - SHAPE_C * sw.open_v) * s;
                sw.open_k += sw.open_v * s;
                left -= s;
            }
            if (to - sw.open_k).abs() < 0.002 && sw.open_v.abs() < 0.02 {
                (sw.open_k, sw.open_v) = (to, 0.0);
            }
            sw.dirty = true;
            moving = true;
            // folded into the island (the spring would swing a little past it): gone
            if sw.closing && sw.open_k <= 0.002 {
                self.drop_settings();
                return false;
            }
        }
        // (the panel no longer dims when the cursor leaves it: it stays as it is)
        let dim_to = 0.0;
        if sw.dim != dim_to {
            sw.dim = if sys::reduce_motion() { dim_to } else { sw.dim + (dim_to - sw.dim) * (1.0 - (-dt / 0.09).exp()) };
            if (sw.dim - dim_to).abs() < 0.01 {
                sw.dim = dim_to;
            }
            sw.dirty = true;
            moving = true;
        }
        // another size chosen: the panel is placed (and drawn) at it
        if sw.sized != setwin::size() {
            sw.set_blur(false);
            sw.place();
        }
        // the glass behind: only while it stands open (not growing or folding); dimmed it stays,
        // only its tint thins
        let glass = setwin::bg() == setwin::BG_GLASS && sw.open_k >= 0.999 && sw.open_v.abs() < 0.05 && !sw.closing;
        if glass != sw.blurred {
            sw.set_blur(glass);
            sw.dirty = true;
        } else if sw.refresh_glass() {
            sw.dirty = true;
        }
        if sw.glide {
            sw.glide = crate::vsync::glide(&mut sw.shown, sw.scroll, dt, 0.06);
            sw.dirty = true;
            moving |= sw.glide;
        } else if sw.shown != sw.scroll {
            sw.shown = sw.scroll;
            sw.dirty = true;
        }
        // a setting found by the search glows, then fades
        if let Some((_, _, at)) = self.set_flash {
            if at.elapsed().as_secs_f32() < crate::SET_FLASH {
                moving = true;
                sw.dirty = true;
            } else {
                self.set_flash = None;
                sw.dirty = true;
            }
        }
        // a switch sliding, a choice's pill on its way, a page coming in, a click's bump
        let pressing = self.pressed.is_some_and(|(_, at)| at.elapsed().as_secs_f32() < panel::PRESS_SECS);
        if panel::motion_busy(panel::NS_SETTINGS) || pressing {
            moving = true;
            sw.dirty = true;
        }
        sw.moving = moving;
        let stale = sw.drawn_at.elapsed() > Duration::from_secs(1);
        if moving || sw.dirty || stale {
            self.sw_draw();
        }
        moving
    }

    /// The wheel over the settings window scrolls its page.
    /// `ctrl`: Ctrl was held as the wheel turned (the message's own MK_CONTROL).
    pub(super) fn sw_wheel(&mut self, delta: i16, ctrl: bool) {
        // Ctrl + wheel: the panel grows or shrinks a size
        if ctrl {
            // 10 % a notch, on the tens
            let now = setwin::size() as i32;
            let s = if delta > 0 { (now / 10 + 1) * 10 } else { (now + 9) / 10 * 10 - 10 };
            setwin::set_size(s.clamp(setwin::SIZE_MIN as i32, setwin::SIZE_MAX as i32) as u8);
            return;
        }
        // over a number: step it, the page stays
        let over = self.sw.as_ref().and_then(|sw| sw.mouse.and_then(|m| sw.hits.at(m)).map(|r| r.hit));
        if let Some(panel::Hit::WEdit(id)) = over {
            if self.wheel_number(id, delta) {
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
                return;
            }
        }
        let Some(sw) = self.sw.as_mut() else { return };
        let room = (sw.height - (panel::SW_H - panel::SW_TOP)).max(0.0);
        sw.scroll = (sw.scroll - delta as f32 / 120.0 * 60.0).clamp(0.0, room);
        sw.glide = true;
        sw.dirty = true;
        if self.menu != Some(210) { self.menu = None; }
    }
}

/// The settings window's messages.
pub(super) extern "system" fn sw_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = |a: &App| {
        let s = a.sw.as_ref().map_or(1.0, |w| w.canvas.scale);
        (((lp.0 & 0xffff) as i16 as f32) / s, (((lp.0 >> 16) & 0xffff) as i16 as f32) / s)
    };
    match msg {
        WM_GETOBJECT => {
            if let Some(r) = reader::on_ask(hwnd, wp, lp) {
                return r;
            }
        }
        WM_DESTROY => reader::closed(hwnd),
        reader::WM_READER => {
            with_app(|a| a.reader_press(wp.0 as i32, true));
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            with_app(|a| {
                let m = at(a);
                if let Some(sw) = a.sw.as_mut() {
                    sw.entered = true;
                    if !sw.tracking {
                        let mut tme = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        unsafe { TrackMouseEvent(&mut tme).ok() };
                        sw.tracking = true;
                    }
                }
                a.with_sw(true, |a| a.on_move(m));
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            with_app(|a| {
                if let Some(sw) = a.sw.as_mut() {
                    sw.tracking = false;
                    if a.dragging.is_none() && a.chip_drag.is_none() {
                        sw.mouse = None;
                        sw.dirty = true;
                    }
                }
            });
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            with_app(|a| {
                let m = at(a);
                a.with_sw(false, |a| {
                    a.mouse = Some(m);
                    a.on_down();
                });
            });
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            with_app(|a| a.with_sw(false, |a| a.on_up()));
            return LRESULT(0);
        }
        WM_CAPTURECHANGED => with_app(|a| {
            if matches!(a.dragging, Some(crate::panel::Hit::EyeTune(_))) {
                crate::eyes::save_custom();
            }
            if matches!(a.dragging, Some(crate::panel::Hit::EyeShape(_))) {
                crate::eyes::save_shape();
            }
            a.dragging = None;
            a.vol_drag = None;
        }),
        WM_MOUSEWHEEL => {
            with_app(|a| a.sw_wheel((wp.0 >> 16) as u16 as i16, wp.0 & 0x8 != 0));
            return LRESULT(0);
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let mut taken = false;
            // The key capture gets first refusal, including Ctrl+F and F10.
            with_app(|a| {
                if a.hk_edit.is_some() {
                    taken = a.on_key(wp.0 as u32);
                    if let Some(sw) = a.sw.as_mut() { sw.dirty = true; }
                }
            });
            if taken { return LRESULT(0); }
            // Ctrl + F: the search box
            let ctrl = unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) } < 0;
            if wp.0 as u32 == 0x46 && ctrl {
                with_app(|a| {
                    a.with_sw(false, |a| a.set_search_on());
                    if let Some(sw) = a.sw.as_mut() {
                        sw.dirty = true;
                    }
                });
                return LRESULT(0);
            }
            with_app(|a| {
                // Esc closes the window when nothing is being typed
                if wp.0 as u32 == 0x1B && !a.ask_focus && a.menu.is_none() {
                    a.close_settings();
                    taken = true;
                    return;
                }
                if wp.0 as u32 == 0x1B && a.menu.is_some() {
                    a.menu = None;
                    taken = true;
                } else {
                    taken = a.on_key(wp.0 as u32);
                }
                if let Some(sw) = a.sw.as_mut() {
                    sw.dirty = true;
                }
            });
            if taken {
                return LRESULT(0);
            }
        }
        WM_CHAR => {
            with_app(|a| {
                if let Some(ch) = crate::app_typing::whole_char(wp.0 as u32) { a.on_char(ch); }
                if let Some(sw) = a.sw.as_mut() {
                    sw.dirty = true;
                }
            });
            return LRESULT(0);
        }
        WM_KILLFOCUS => with_app(|a| {
            if a.sw_typing {
                a.ask_blur();
            }
            if let Some(sw) = a.sw.as_mut() {
                sw.dirty = true;
            }
        }),
        WM_ERASEBKGND => return LRESULT(1),
        // the title strip (where no control is) drags the window, like a title bar
        WM_NCHITTEST => {
            let mut drag = false;
            with_app(|a| {
                let Some(sw) = a.sw.as_ref() else { return };
                let mut r = RECT::default();
                unsafe {
                    let _ = GetWindowRect(hwnd, &mut r);
                }
                let s = sw.canvas.scale;
                let (sx, sy) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
                let p = ((sx - r.left) as f32 / s, (sy - r.top) as f32 / s);
                drag = sw.open_k >= 0.999 && !sw.closing && panel::sw_drag_zone(p.0, p.1) && sw.hits.at(p).is_none();
            });
            if drag {
                return LRESULT(HTCAPTION as isize);
            }
            return LRESULT(HTCLIENT as isize);
        }
        // dragged: it stays where it was put (and opens there next time)
        WM_WINDOWPOSCHANGED => {
            let wp_ = unsafe { &*(lp.0 as *const WINDOWPOS) };
            if wp_.flags.0 & SWP_NOMOVE.0 == 0 {
                let (x, y) = (wp_.x, wp_.y);
                with_app(|a| {
                    if let Some(sw) = a.sw.as_mut() {
                        // (a minimized window is parked far away: not a place to keep)
                        if x > -10000 && y > -10000 && !unsafe { IsIconic(hwnd).as_bool() } {
                            sw.moved_to(x, y);
                        }
                        sw.dirty = true;
                    }
                });
            }
            return LRESULT(0);
        }
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            with_app(|a| {
                if let Some(sw) = a.sw.as_mut() {
                    sw.place();
                }
            });
            return LRESULT(0);
        }
        // a click on another app no longer folds it: it stays on top, dimmed, while the app
        // behind is used (Esc or a click on the island folds it)
        WM_CLOSE => {
            with_app(|a| a.close_settings());
            return LRESULT(0);
        }
        _ => {}
    }
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}
