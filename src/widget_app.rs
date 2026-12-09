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
            count: (name, widgets::date_text(date), left),
            cities: std::array::from_fn(|i| (self.w_cities[i], widgets::city_time(self.w_cities[i]))),
            note: self.w_note.clone(),
            devices: bt::devices(),
            pins: self.w_pins,
            edit: self.w_edit.map(|k| (k, self.w_text.clone())),
            page,
            water: widgets::water(today),
            watch: widgets::watch(),
            drives: if page == 1 { widgets::drives() } else { Vec::new() },
            uptime: widgets::uptime(),
            progress: widgets::progress(today, info.clock.get(0..2).and_then(|s| s.parse().ok()).unwrap_or(0), info.clock.get(3..5).and_then(|s| s.parse().ok()).unwrap_or(0)),
            ip: if page == 1 { widgets::local_ip() } else { None },
            ai: if page == 2 { ai::usage() } else { None },
            lunar: if page == 2 { lunar::today(today) } else { None },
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
        self.w_text = match which {
            0 => self.w_note.clone(),
            1 => name,
            3 => ai::ping_target().1,
            _ => widgets::date_text(date),
        };
        self.label_edit = false;
        self.w_edit = Some(which);
        self.ask_focus_on();
    }

    /// Typing in a widget ended: keep what was typed (a date only when it is a real one).
    pub(super) fn widget_save(&mut self) {
        let Some(which) = self.w_edit.take() else { return };
        let t = std::mem::take(&mut self.w_text);
        match which {
            0 => {
                self.w_note = t.trim().to_string();
                widgets::save_note(&self.w_note);
            }
            1 if !t.trim().is_empty() => reg::set_string("CountName", t.trim()),
            3 => reg::set_string("PingHost", t.trim()),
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
        let page = widgets::shown_page(self.w_page);
        let load_page = tab && (page == 0 || gallery);
        if load || load_page {
            widgets::want(load_page || p[widgets::GPU] != widgets::OFF);
        }
        // the AI use: page 3, or Claude Code / Codex pinned; the ping alone: pinned, or warning when high
        let ai_page = tab && page == 2;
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
            widgets::pins(p, info.ymd, hour, bat, &self.w_cities, &self.w_note)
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
