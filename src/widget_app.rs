//! The Widget tab's side of the app: what its pages show, typing into its fields, and the
//! items pinned to the closed island.

use super::*;

impl App {
    /// What the Widget tab shows now.
    pub(super) fn widget_view(&self, info: &SysInfo) -> panel::WidgetView {
        let today = (info.ymd.0, info.ymd.1, info.ymd.2);
        let (name, date) = widgets::countdown(today);
        let left = if today.0 > 0 { widgets::days_left(today, date) } else { 0 };
        let page = widgets::shown_page(self.w_page);
        let ping = ai::ping_target();
        panel::WidgetView {
            stats: widgets::stats(),
            usage_days: usage::range(),
            usage: (page == widgets::USAGE_PAGE).then(|| usage::summary(usage::range())),
            count: (name, widgets::date_text(date), left),
            cities: std::array::from_fn(|i| (self.w_cities[i], widgets::city_time(self.w_cities[i]))),
            note: self.w_note.clone(),
            devices: bt::devices(),
            pins: self.w_pins,
            page,
            water: widgets::water(today),
            watch: widgets::watch(),
            drives: if page == widgets::TOOLS_PAGE { widgets::drives() } else { Vec::new() },
            uptime: widgets::uptime(),
            progress: widgets::progress(today, info.clock.get(0..2).and_then(|s| s.parse().ok()).unwrap_or(0), info.clock.get(3..5).and_then(|s| s.parse().ok()).unwrap_or(0)),
            ip: if page == widgets::TOOLS_PAGE { widgets::local_ip() } else { None },
            ai: if page == widgets::AI_PAGE { ai::usage() } else { None },
            lunar: if page == widgets::AI_PAGE { lunar::today(today) } else { None },
            hidden: widgets::hidden(),
            water_goal: widgets::water_goal(),
            ping: (ping.0, ping.1, ai::ping_alert()),
            week: if today.0 > 0 { widgets::iso_week(today) } else { 0 },
            moon: if today.0 > 0 { widgets::moon(today, info.clock.get(0..2).and_then(|s| s.parse().ok()).unwrap_or(12.0)) } else { (0.0, 0.0) },
            battery: info.battery.as_ref().map(|b| (b.percent, b.charging)),
        }
    }

    /// Start typing into a widget's field, starting from what it holds.
    pub(super) fn widget_edit(&mut self, which: u8) {
        let info = self.info.lock().unwrap().clone();
        let today = (info.ymd.0, info.ymd.1, info.ymd.2);
        let (name, date) = widgets::countdown(today);
        if self.w_edit == Some(which) {
            return; // already typing here
        }
        // another field: what was typed there is kept
        self.widget_save();
        self.w_text = match which {
            // a number starts empty: its value shows dimmed until the first digit
            n if n >= panel::N_VOL => String::new(),
            calendar::EDIT => calendar::entry(*self.calendar_date.get_or_insert(today)).1,
            k if love::is_field(k) => love::text(k),
            0 => self.w_note.clone(),
            1 => name,
            3 => ai::ping_target().1,
            weather::EDIT => String::new(),
            crate::ical::EDIT => crate::ical::url(),
            panel::home::GREETING => reg::get_string("GreetingText").unwrap_or_default(),
            panel::home::QR_EDIT => String::new(),
            _ => widgets::date_text(date),
        };
        self.label_edit = false;
        self.w_edit = Some(which);
        self.ask_focus_on();
    }

    /// A number typed into a number field (panel::N_*): set it, kept within what it can be.
    /// Nothing typed (or not a number): nothing changes.
    pub(super) fn apply_number(&mut self, which: u8, typed: &str) {
        use panel::Setting;
        let t = typed.trim().replace(',', ".");
        if which == panel::N_ALARM {
            // a time typed for the alarm also turns it on
            let Some(at) = parse_clock(&t) else {
                if !t.is_empty() {
                    self.show(Act::Info { icon: remind::IC_ALARM, label: tr("Alarm", "Báo thức").into(), state: tr("Type a time like 7:30", "Nhập giờ dạng 7:30").into(), on: false });
                }
                return;
            };
            self.alarms[self.alarm_slot].set(self.alarm_slot, true, at);
            self.dirty = true;
            return;
        }
        if which == panel::N_SEEK {
            // where to jump in the song: m:ss, h:mm:ss, or seconds
            let Some(secs) = parse_time(&t) else { return };
            let dur = self.info.lock().unwrap().media.as_ref().map_or(0.0, |m| m.duration);
            if dur > 0.0 {
                let _ = self.cmd.send(MediaCmd::Seek(secs.min(dur - 1.0).max(0.0)));
            }
            return;
        }
        let Ok(n) = t.parse::<f32>() else { return };
        let part = (n / 100.0).clamp(0.0, 1.0);
        let whole = n.round().max(0.0) as usize;
        match which {
            panel::N_VOL => audio::send(audio::Cmd::SetVolume(part)),
            panel::N_BRIGHT => controls::set_brightness(part),
            panel::N_MIC | panel::N_SYS => {
                if which == panel::N_MIC {
                    self.rec_prefs.mic_vol = part;
                } else {
                    self.rec_prefs.sys_vol = part;
                }
                record::set_volumes(&self.rec_prefs);
            }
            panel::N_FROST => camera_bg::set_frost(part, true),
            panel::N_SIZE => self.apply_setting(Setting::Size(whole.clamp(panel::SIZE_MIN as usize, panel::SIZE_MAX as usize))),
            panel::N_FOCUS => self.apply_setting(Setting::TimerFocus(whole)),
            panel::N_BREAK => self.apply_setting(Setting::TimerBreak(whole)),
            panel::N_WATER => self.apply_setting(Setting::WaterGoal(whole.clamp(1, widgets::WATER_MAX as usize) as u8)),
            panel::N_SHUTDOWN => self.apply_setting(Setting::ShutdownIn(whole)),
            panel::N_SETSIZE => self.apply_setting(Setting::SetSize(whole.clamp(setwin::SIZE_MIN as usize, setwin::SIZE_MAX as usize) as u8)),
            panel::N_GLASS => self.apply_setting(Setting::SetGlass(whole.clamp(setwin::GLASS_MIN as usize, setwin::GLASS_MAX as usize) as u8)),
            _ => {}
        }
        self.dirty = true;
    }

    /// The wheel over number field `id`: one step up or down, as its − / + would (a row with
    /// them), or a few from what it shows (5 %, 5 seconds, 5 minutes of the alarm). False when it
    /// is not a number field that can step, so the wheel does what it does elsewhere.
    pub(super) fn wheel_number(&mut self, id: u8, delta: i16) -> bool {
        if id < panel::N_VOL || self.w_edit == Some(id) {
            return false;
        }
        let row = panel::row_step(id, true).is_some();
        let Some(shown) = panel::shown_number(id) else { return false };
        // touchpads send small steps: one step per full notch
        self.wheel_acc += delta as i32;
        if self.wheel_acc.abs() < 120 {
            return true;
        }
        let up = self.wheel_acc > 0;
        self.wheel_acc = 0;
        if row {
            let set = panel::row_step(id, up).flatten();
            // at the end of its range the step is None: nothing to do, but the wheel stays here
            if let Some(s) = set {
                self.apply_setting(s);
                self.dirty = true;
            }
            return true;
        }
        let sign = if up { 1.0 } else { -1.0 };
        let typed = match id {
            panel::N_ALARM => {
                let Some(at) = parse_clock(&shown) else { return false };
                let at = (at as i32 + sign as i32 * 5).rem_euclid(1440) as u32;
                format!("{}:{:02}", at / 60, at % 60)
            }
            panel::N_SEEK => {
                let Some(s) = parse_time(&shown) else { return false };
                format!("{}", (s + sign * 5.0).max(0.0))
            }
            _ => {
                let n: String = shown.chars().filter(|c| c.is_ascii_digit()).collect();
                let Ok(n) = n.parse::<f64>() else { return false };
                format!("{}", ((n / 5.0).round() * 5.0 + sign * 5.0).clamp(0.0, 100.0))
            }
        };
        self.apply_number(id, &typed);
        true
    }

    /// The day picked in the calendar (none: today), and today.
    pub(super) fn picked_day(&self) -> (calendar::Date, calendar::Date) {
        let (y, m, d, _) = self.info.lock().unwrap().ymd;
        (self.calendar_date.unwrap_or((y, m, d)), (y, m, d))
    }

    /// The words on show go to the other one, or are copied, or their song is opened; or away.
    pub(super) fn love_line(&mut self, take: bool) {
        if self.w_edit == Some(love::MESSAGE) { self.ask_blur(); }
        let Some((what, text, send)) = panel::love_line(take).filter(|_| take) else { return };
        self.dirty = true;
        match love::song(&text) {
            _ if send && what == love::SONG => together::send_song(text),
            _ if send => together::send(love::wire(what), &text),
            Some((_, url)) => controls::open_url(&url),
            None => { clip::write_text(self.hwnd, &text); }
        }
    }

    /// The couple's day typed goes on its list: on the date typed with it, else on the one picked.
    /// Then the next one, or the same one to be put right.
    pub(super) fn love_day_add(&mut self) {
        // (a whole line, "First kiss 20/3/2023", is put in by leaving the field)
        self.ask_blur();
        let (picked, today) = self.picked_day();
        if let Err(why) = love::add_picked(picked, today) {
            self.show(Act::Info { icon: love::IC_HEART, label: tr("Day count", "Đếm ngày").into(), state: why.into(), on: false });
        }
        (self.love_checked, self.dirty) = (None, true);
        self.widget_edit(love::NEW_DAY);
    }

    /// Typing in a widget ended: keep what was typed (a date only when it is a real one).
    pub(super) fn widget_save(&mut self) {
        let Some(which) = self.w_edit.take() else { return };
        let t = std::mem::take(&mut self.w_text);
        match which {
            n if n >= panel::N_VOL => self.apply_number(n, &t),
            0 => {
                self.w_note = t.trim().to_string();
                widgets::save_note(&self.w_note);
            }
            1 if !t.trim().is_empty() => reg::set_string("CountName", t.trim()),
            calendar::EDIT => if let Some(date)=self.calendar_date {
                let name:String=t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(64).collect();
                calendar::rename(date,&name);
                self.calendar_checked=None;
            },
            k if love::is_field(k) => {
                if let Err(why) = love::save(k, &t) {
                    self.show(Act::Info { icon: love::IC_HEART, label: tr("Day count", "Đếm ngày").into(), state: why.into(), on: false });
                }
                if love::is_bond(k) { panel::love_called(); }
                self.love_checked = None;
            }
            3 => reg::set_string("PingHost", t.trim()),
            crate::ical::EDIT => reg::set_string(crate::ical::KEY, t.trim()),
            panel::home::GREETING => reg::set_string("GreetingText", &t.trim().chars().take(32).collect::<String>()),
            // the QR field makes its code on Enter only (on_char), not when left
            panel::home::QR_EDIT => {}
            2 => match widgets::parse_date(&t) {
                Some(d) => reg::set_string("CountDate", &widgets::date_text(d)),
                None => self.show(Act::Info { icon: widgets::IC_CAL, label: tr("Countdown", "Đếm ngược").into(), state: tr("Use dd/mm/yyyy", "Nhập dạng dd/mm/yyyy").into(), on: false }),
            },
            _ => {}
        }
    }

    /// The pinned items for the closed island, and the load readings they need.
    pub(super) fn step_widgets(&mut self, info: &SysInfo) {
        let p = &self.w_pins;
        let load = [widgets::CPU, widgets::RAM, widgets::GPU, widgets::NET].iter().any(|i| p[*i] != widgets::OFF);
        // the settings window's gallery shows the load too
        let gallery = self.sw.is_some() && self.settings_page == panel::SP_WIDGETS;
        let tab = (self.open && self.tab == panel::T_WIDGET) || gallery;
        // each page reads only what it shows: the load on page 1, the AI use and the ping on page 3
        let page = if tab { widgets::shown_page(self.w_page) } else { 0 };
        let load_page = tab && (page == widgets::PERF_PAGE || gallery);
        let home = self.open && self.tab == panel::T_HOME && self.home_layout.slots.iter().any(|id| matches!(id, 8 | 9));
        if load || load_page || home {
            widgets::want(load_page || p[widgets::GPU] != widgets::OFF);
            // the apps list: only while the Performance page itself shows
            if tab && page == widgets::PERF_PAGE {
                widgets::want_apps();
            }
        }
        // the AI use: page 3, or Claude Code / Codex pinned; the ping alone: pinned, or warning when high
        let ai_page = tab && page == widgets::AI_PAGE;
        let use_pinned = [widgets::CLAUDE, widgets::CODEX].iter().any(|i| p[*i] != widgets::OFF);
        if ai_page || use_pinned || p[widgets::PING] != widgets::OFF || ai::ping_alert() > 0 {
            ai::want(ai_page || use_pinned);
        }
        // worked out twice a second at most: a frame only draws what is already there
        if self.w_pinned_at.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.w_pinned_at = Instant::now();
        let (pinned, left) = if p.iter().any(|m| *m != widgets::OFF) {
            let hour = info.clock.get(0..2).and_then(|s| s.parse::<f32>().ok()).unwrap_or(12.0);
            let bat = info.battery.as_ref().map(|b| (b.percent, b.charging));
            // a pinned to-do takes the note's place
            let note = self.todos.iter().find(|t| t.pin && !t.done).map_or(self.w_note.clone(), |t| t.text.clone());
            widgets::pins(p, info.ymd, hour, bat, &self.w_cities, &note)
        } else {
            (Vec::new(), 0)
        };

        if pinned != self.w_pinned || left != self.w_left {
            self.w_pinned = pinned;
            self.w_left = left;
            self.dirty = true;
        }
    }
}

/// A time of day typed for the alarm, in minutes after midnight: 7:30, 7.30, 0730, 730, or
/// just the hour (7, 19). None when it isn't a real time.
fn parse_clock(t: &str) -> Option<u32> {
    let t = t.trim();
    let (h, m) = match t.split_once([':', '.']) {
        Some((h, m)) => (h.parse::<u32>().ok()?, if m.is_empty() { 0 } else { m.parse::<u32>().ok()? }),
        None if !t.is_empty() && t.len() <= 2 => (t.parse().ok()?, 0),
        None if t.len() <= 4 => {
            let v: u32 = t.parse().ok()?;
            (v / 100, v % 100)
        }
        None => return None,
    };
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A time typed as m:ss, h:mm:ss or plain seconds, in seconds.
fn parse_time(t: &str) -> Option<f64> {
    let t = t.trim();
    if t.is_empty() {
        return None;
    }
    let mut secs = 0.0;
    for part in t.split(':') {
        let v: f64 = if part.is_empty() { 0.0 } else { part.parse().ok()? };
        secs = secs * 60.0 + v;
    }
    Some(secs)
}

#[cfg(test)]
mod tests {
    #[test]
    fn typed_alarm_times() {
        use super::parse_clock;
        assert_eq!(parse_clock("7:30"), Some(450));
        assert_eq!(parse_clock("7.30"), Some(450));
        assert_eq!(parse_clock("0730"), Some(450));
        assert_eq!(parse_clock("730"), Some(450));
        assert_eq!(parse_clock("19"), Some(19 * 60));
        assert_eq!(parse_clock("6:"), Some(360));
        assert_eq!(parse_clock("24:00"), None);
        assert_eq!(parse_clock("7:61"), None);
        assert_eq!(parse_clock(""), None);
    }

    #[test]
    fn typed_times() {
        assert_eq!(super::parse_time("1:30"), Some(90.0));
        assert_eq!(super::parse_time("1:02:03"), Some(3723.0));
        assert_eq!(super::parse_time("45"), Some(45.0));
        assert_eq!(super::parse_time(""), None);
        assert_eq!(super::parse_time("a:1"), None);
    }

    #[test]
    fn preset_steps_around_any_number() {
        let p = [1, 5, 10, 25, 60];
        assert_eq!(crate::panel::steps(25, &p), (Some(10), Some(60)));
        assert_eq!(crate::panel::steps(37, &p), (Some(25), Some(60)), "a typed number steps to its neighbours");
        assert_eq!(crate::panel::steps(1, &p), (None, Some(5)));
        assert_eq!(crate::panel::steps(90, &p), (Some(60), None));
    }
}
