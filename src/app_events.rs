//! News from the rest of mig (events.rs), reminders, and the cards they show.

use super::*;

impl App {
    /// The alarms: rung over a full-screen app too.
    pub(super) fn step_alarms(&mut self) {
        let (day, clock) = {
            let i = self.info.lock().unwrap();
            ((i.ymd.0, i.ymd.1, i.ymd.2), i.clock.clone())
        };
        let hm = |r: std::ops::Range<usize>| clock.get(r).and_then(|s| s.parse::<u32>().ok());
        let now_min = hm(0..2).zip(hm(3..5)).map(|(h, m)| h * 60 + m);
        if let Some(slot) = remind::next_alarm(&mut self.alarms[..self.alarm_count], day, now_min, Instant::now(), self.ringing) {
            self.ringing_slot = slot;
            self.open = false;
            self.show(Act::Alarm { label: remind::alarm_label(slot).into(), time: remind::hhmm(self.alarms[slot].at) });
            if !self.alarms[slot].on { reg::set_bool(&remind::key("AlarmOn",slot),false); }
            remind::ring(true, self.alarms[slot].tone);
            self.ringing = true;
        }
        if self.ringing && !matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.stop_alarm();
        } else if self.ringing {
            remind::ring_tick(self.alarms[self.ringing_slot].tone);
        }
    }

    /// A to-do's own reminder: a card, once and without a sound (not the alarm). It stays until
    /// someone is there to see it.
    pub(super) fn step_todos(&mut self) {
        let showing = matches!(self.act, Some((Act::Remind { .. }, _)));
        if let Some((_, until)) = self.act.as_mut().filter(|_| showing && sys::idle_secs() > 10) {
            *until = (*until).max(Instant::now() + Duration::from_secs(10));
        }
        let now = remind::unix_now();
        // (one after the other)
        let room = !showing && self.greeting.is_none();
        let head = tr("Reminder", "Nhắc việc");
        let up = |app: &mut App, text: &str, when: String| {
            app.show(Act::Remind { text: text.into(), when });
            // (an alarm or a question kept its place: again on the next step)
            matches!(app.act, Some((Act::Remind { .. }, _)))
        };
        if let Some(i) = self.todo_later.iter().position(|l| l.1 <= now).filter(|_| room) {
            let text = self.todo_later[i].0.clone();
            if up(self, &text, format!("{head} · {}", tr("again", "nhắc lại"))) {
                self.todo_later.remove(i);
            }
            return;
        }
        let Some(i) = self.todos.iter().position(|t| t.at != 0 && t.at <= now) else { return };
        let t = self.todos[i].clone();
        let again = t.every != say_when::Every::No;
        // one that comes back, long missed (the computer was off): the next one will do
        if if again { now - t.at < 3 * 3600 } else { !t.done } {
            let every = if again { format!(" · {}", t.every.name()) } else { String::new() };
            if !room || !up(self, &t.text, format!("{head} · {}{every}", ical::hhmm(t.at as i64))) {
                return;
            }
        }
        if again {
            self.todos[i].done = false;
            self.todos[i].at = t.every.after(t.at as i64, now as i64) as u64;
        } else {
            self.todos[i].at = 0;
        }
        remind::save_todos(&self.todos);
    }

    /// A click on a reminder's card: done, in ten minutes again, or (beside them) the list.
    pub(super) fn remind_click(&mut self, button: Option<u8>) {
        let Some((Act::Remind { text, .. }, _)) = self.act.take() else { return };
        self.dirty = true;
        let todo = self.todos.iter_mut().find(|t| t.text == text);
        match (button, todo) {
            (Some(REMIND_DONE), Some(t)) => t.done = true,
            (Some(REMIND_LATER), Some(t)) if t.every == say_when::Every::No => t.at = remind::unix_now() + REMIND_AGAIN * 60,
            // (its own time stays; put off only until mig closes)
            (Some(REMIND_LATER), _) => self.todo_later.push((text, remind::unix_now() + REMIND_AGAIN * 60)),
            (Some(_), _) => {}
            (None, _) => {
                self.open = true;
                self.tab = panel::T_TODO;
            }
        }
        remind::save_todos(&self.todos);
    }

    /// The calendar's days, the break reminder and the update notice.
    pub(super) fn step_reminders(&mut self, info: &SysInfo) {
        let (y, m, d, _) = info.ymd;
        let today=(y,m,d);
        if y>0 && self.calendar_checked!=Some(today) && self.act.is_none() && !self.ringing
            && self.greeting.is_none() && !self.open && self.shown && !self.fs_line && self.start.elapsed()>Duration::from_secs(6) {
            let mut done=true;
            for (date,key,when) in [(today,"CalendarShown",tr("Today","Hôm nay")),
                (calendar::tomorrow(today),"CalendarAhead",tr("Tomorrow","Ngày mai")),
                (calendar::ahead(today,3),"CalendarAhead3",tr("In 3 days","3 ngày nữa"))] {
                // (days ahead only the user's own: there may be a present to buy; the couple's
                // days have cards of their own, below)
                let own=calendar::own(date);
                let title=if key=="CalendarAhead3" {own}else{calendar::with_holiday(own,date)};
                let stamp=format!("{}:{title}",calendar::key(date));
                if !title.is_empty() && reg::get_string(key).as_deref()!=Some(stamp.as_str()) {
                    self.show(Act::Info { icon:widgets::IC_CAL, label:title, state:when.into(), on:true });
                    reg::set_string(key,&stamp);
                    done=false;
                    break;
                }
            }
            if done { self.calendar_checked=Some(today); }
        }
        // a day for the couple to celebrate: today, tomorrow, in a week (said once)
        if y > 0 && self.love_checked != Some(today) && self.calendar_checked == Some(today) && self.act.is_none() && !self.ringing && !self.open && self.shown && !self.fs_line {
            // (one after the other, each once a day: "2026-12-24 TAB what TAB what")
            let day = format!("{y}-{m}-{d}");
            let said = reg::get_string("LoveSaid").filter(|s| s.split('\t').next() == Some(day.as_str())).unwrap_or(day);
            let kind = love::kind();
            match love::news(today).into_iter().find(|n| !said.split('\t').any(|s| s == n.0)) {
                Some((what, _, left)) => {
                    reg::set_string("LoveSaid", &format!("{said}\t{what}"));
                    self.show(Act::Info { icon: kind.icon(), label: what, state: love::left_text(left), on: true });
                    if let Some((Act::Info { .. }, until)) = self.act.as_mut() { *until = Instant::now() + Duration::from_secs(8); }
                    if kind == love::Kind::Love { self.emote(Mood::Love, 11_000); }
                }
                None => self.love_checked = Some(today),
            }
        }
        if self.break_every > 0 {
            if sys::idle_secs() > 300 {
                // away from the computer counts as a break
                self.break_since = Instant::now();
            } else if self.break_since.elapsed() >= Duration::from_secs(self.break_every as u64 * 60) {
                self.break_since = Instant::now();
                if self.act.is_none() && !self.open {
                    self.show(Act::Info { icon: remind::IC_EYE, label: remind::break_label().into(), state: remind::break_state().into(), on: true });
                }
            }
        }
        // water and standing up: like the break reminder (time away from the computer counts),
        // shown only when nothing else is (a later tick shows a missed one)
        for k in [remind::WATER, remind::STAND] {
            let (every, since) = self.nudges[k];
            if every == 0 {
                continue;
            }
            if sys::idle_secs() > 300 {
                self.nudges[k].1 = Instant::now();
            } else if since.elapsed() >= Duration::from_secs(every as u64 * 60) && self.act.is_none() && !self.open {
                self.nudges[k].1 = Instant::now();
                let (label, state) = remind::nudge_text(k);
                self.show(Act::Info { icon: if k == remind::WATER { remind::IC_WATER } else { remind::IC_STAND }, label: label.into(), state: state.into(), on: true });
            }
        }
        if let Some(v) = update::take_announcement() {
            let state = format!("v{v} · {}", tr("click to update", "bấm để cập nhật"));
            self.show(Act::Info { icon: remind::IC_UPDATE, label: remind::update_label().into(), state, on: true });
            self.update_nudge = true;
            // long enough to read it and reach for it
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(9);
            }
        }
        // first run: the tour, a card at a time while the island is quiet (opening it pauses the tour)
        if let Some(i) = self.tour.filter(|_| self.greeting.is_none() && self.start.elapsed() > Duration::from_secs(4) && self.act.is_none() && !self.open) {
            let (icon, (en, vi), (en2, vi2)) = tips::TOUR[i];
            self.show(Act::Info { icon, label: tr(en, vi).into(), state: tr(en2, vi2).into(), on: true });
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(6);
            }
            self.tour = (i + 1 < tips::TOUR.len()).then_some(i + 1);
        }
        // just updated: say so once the island has settled
        if self.updated_from.is_some() && self.greeting.is_none() && self.start.elapsed() > Duration::from_secs(3) && self.act.is_none() && !self.open {
            let from = self.updated_from.take().unwrap_or_default();
            let state = format!("v{} · {}", env!("CARGO_PKG_VERSION"), tr("see what's new", "xem có gì mới"));
            self.show(Act::Info { icon: remind::IC_UPDATE, label: tr("mig updated", "Đã cập nhật mig").into(), state, on: true });
            self.updated_nudge = Some(from);
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(9);
            }
        }
        self.step_auto_update();
        self.debug_card();
        // files on the shelf not opened yet, or kept long unused: at most once a day each
        if Instant::now() >= self.shelf_after && self.act.is_none() && !self.open && sys::idle_secs() < 60 {
            self.shelf_after = Instant::now() + Duration::from_secs(if std::env::var_os("ISLAND_SHELF_NUDGE").is_some() { 3600 } else { 600 });
            if let Some((label, state, filter)) = shelf::nudge() {
                self.show(Act::Info { icon: '\u{E8B7}', label, state: state.into(), on: true });
                self.shelf_nudge = Some(filter);
                // long enough to read it and reach for it
                let until = Instant::now() + Duration::from_secs(9);
                if let Some((_, u)) = self.act.as_mut() {
                    *u = until;
                }
                self.happy_from = until;
                self.happy_until = until + Duration::from_millis(1500);
            }
        }
        // now and then, a feature that is still off: only when the island is quiet and you're here
        if Instant::now() >= self.tip_after && self.act.is_none() && !self.open && sys::idle_secs() < 60 {
            self.tip_after = Instant::now() + Duration::from_secs(600);
            let on = [
                self.break_every > 0,
                self.w_pins.iter().any(|&p| p != widgets::OFF),
                self.alarms.iter().any(|a| a.on),
                reg::autostart(),
                guard::enabled(),
                camera_bg::mode() != 0,
                reg::get_bool("RemoteOn", false),
                reg::get_bool("ShutdownUsed", false),
            ];
            let now = ai::unix_now();
            if let Some(i) = tips::next(&on, now) {
                tips::shown(i, now);
                self.show(Act::Info { icon: tips::TIPS[i].0, label: tips::title(i).into(), state: tips::call(i).into(), on: true });
                self.tip_page = Some(tips::TIPS[i].3);
                // long enough to read it and reach for it
                let until = Instant::now() + Duration::from_secs(7);
                if let Some((_, u)) = self.act.as_mut() {
                    *u = until;
                }
                self.happy_from = until;
                self.happy_until = until + Duration::from_millis(1500);
            }
        }
    }

    pub(super) fn stop_alarm(&mut self) {
        remind::ring(false, 0);
        self.ringing = false;
        if matches!(self.act, Some((Act::Alarm { .. }, _))) {
            self.act = None;
        }
        self.dirty = true;
    }

    pub(super) fn show(&mut self, act: Act) {
        // a ringing alarm stays until it is dismissed
        if matches!(self.act, Some((Act::Alarm { .. }, _))) && !matches!(act, Act::Alarm { .. }) {
            return;
        }
        // ... and a question from the phone waits for its answer (a volume change can't hide it)
        if matches!(self.act, Some((Act::Offer { .. }, _))) && !matches!(act, Act::Alarm { .. } | Act::Offer { .. }) {
            return;
        }
        // ... and so does a video being cut (not over the last minute before a shutdown)
        if matches!(self.act, Some((Act::Trim { .. }, _))) && !matches!(act, Act::Alarm { .. } | Act::Offer { .. } | Act::Trim { .. }) && self.shutdown_left().is_none_or(|s| s > 60) {
            return;
        }
        // ... and a reminder, for its moment (not over the last minute before a shutdown)
        if matches!(self.act, Some((Act::Remind { .. }, _))) && !matches!(act, Act::Alarm { .. } | Act::Offer { .. } | Act::Trim { .. } | Act::Remind { .. }) && self.shutdown_left().is_none_or(|s| s > 60) {
            return;
        }
        // ... and so does a reply being typed to a phone notification (only an alarm goes first)
        if self.reply.is_some() && !matches!(act, Act::Alarm { .. }) {
            return;
        }
        let until = Instant::now() + act.duration();
        self.progress_from = match (&self.act,&act){
            (Some((Act::Progress{name:old,pct:Some(p),..},_)),Act::Progress{name,pct:Some(q),..})
                if name==old && p<q && !sys::reduce_motion()=>Some((*p,Instant::now())),
            _=>None
        };
        self.act = Some((act, until));
        self.tip_page = None;
        self.shelf_nudge = None;
        self.update_nudge = false;
        self.updated_nudge = None;
        self.shutdown_ask = false;
        // the idle eyes smile for a moment once the activity is done (a wink when it went well)
        let kind = if matches!(self.act, Some((Act::Info { on: true, .. }, _))) { Mood::Wink } else { Mood::Happy };
        self.happy_kind = kind;
        self.happy_from = until;
        self.happy_until = until + Duration::from_millis(1500);
        if self.taskbar {
            taskbar::refresh(self.mon_rect); // pinned apps come and go
        }
    }

    pub(super) fn refresh_shelf_selection(&mut self) {
        let list = shelf::items();
        let at = shelf::now();
        if !list.iter().any(|it| shelf::passes(it, self.shelf_filter, at)) {
            self.shelf_filter = shelf::FILTER_ALL;
            self.shelf_selection = None;
        }
        if let Some(sel) = &mut self.shelf_selection {
            let before = sel.ids.len();
            let available: std::collections::BTreeSet<_> = list.iter()
                .filter(|it| !it.copying && shelf::passes(it,self.shelf_filter,at)).map(|i| i.id).collect();
            sel.ids.retain(|id| available.contains(id));
            if before != sel.ids.len() { sel.confirm = false; }
        }
    }

    /// What the other computer's love page sent: on the page if that is open, else a card, once
    /// someone is there to see it.
    pub(super) fn step_love(&mut self) {
        let page = self.open && self.tab == panel::T_LOVE && love::mode() != 1;
        if self.love_in.is_empty() || self.open && !page || modes::quiet() || self.act.is_some() || self.ringing || !self.shown || self.fs_line || self.fs_hidden || self.greeting.is_some() || sys::idle_secs() > 60 {
            return;
        }
        let (what, text, n) = self.love_in.remove(0);
        let who = together::mate();
        self.dirty = true;
        self.emote(Mood::Love, 5000);
        let did = love::got_text(what, n);
        if page || what < love::WORDS { panel::love_got(what, &text, &format!("{who} {did}")); }
        if what < love::WORDS {
            self.show(Act::Info { icon: love::IC_HEART, label: who, state: did, on: true });
            if let Some((Act::Info { .. }, until)) = self.act.as_mut() { *until = Instant::now() + Duration::from_secs(if page { 4 } else { 6 }); }
        } else if !page {
            let app = love::app().to_string();
            if !self.notif_muted.contains(&app) {
                let song = love::song(&text).map(|s| s.0);
                let title = love::sent_text(&who, what, song.is_some());
                let aumid = format!("love:{what}:{text}");
                let body = if what == love::PIC { tr("Click to see it", "Bấm để xem").into() } else { song.unwrap_or(text) };
                self.show_notif(Act::Notif { app, title, body, icon: None, aumid, count: 1 }, 12);
            }
        }
    }

    /// The two computers: joined, parted, or something came over.
    fn love_news(&mut self, news: together::News) {
        use together::News;
        self.dirty = true;
        // (the day may have changed: the closed island, the days to celebrate)
        self.love_checked = None;
        self.w_pinned_at = Instant::now() - Duration::from_secs(1);
        let (state, on) = match news {
            News::Changed => return,
            News::Got { what, text } => {
                // (three kisses in a row are one card)
                let same = self.love_in.last_mut().filter(|l| l.0 == what && what < love::WORDS);
                if let Some(l) = same { l.2 += 1 } else if self.love_in.len() < 30 { self.love_in.push((what, text, 1)) }
                return;
            }
            News::Joined => {
                // (no longer only the days single)
                if love::mode() == 1 { love::set_mode(0); }
                (tr("is joined with you", "đã nối với bạn"), true)
            }
            News::Left => (tr("not joined any more", "đã ngắt kết nối"), false),

        };
        self.show(Act::Info { icon: love::IC_HEART, label: together::mate(), state: state.into(), on });
        if on { self.emote(Mood::Love, 5000); }
    }

    /// A notification's card; with a one-time code in it, long enough to reach its button.
    fn show_notif(&mut self, act: Act, secs: u64) {
        let Act::Notif { title, body, .. } = &act else { return };
        let secs = if otp::code(title, body).is_some() { secs.max(12) } else { secs };
        self.show(act);
        if let Some((Act::Notif { .. }, until)) = self.act.as_mut().filter(|_| secs > 0) {
            *until = Instant::now() + Duration::from_secs(secs);
        }
    }

    pub(super) fn on_event(&mut self, e: Event) {
        self.dirty = true;
        match e {
            // the open panel has its own volume slider
            Event::Volume { .. } if self.open => {}
            Event::Volume { level, muted } => self.show(Act::Volume { level, muted }),
            Event::MicChanged(muted) => {
                let state = match muted {
                    Some(true) => tr("Muted", "Đã tắt"),
                    Some(false) => tr("On", "Đã bật"),
                    None => tr("Unavailable", "Không khả dụng"),
                };
                self.show(Act::Info {
                    icon: if muted == Some(false) { '\u{E720}' } else { '\u{EC54}' },
                    label: tr("Microphone", "Mic").into(),
                    state: state.into(),
                    on: muted == Some(false),
                });
            }
            Event::AudioDevice(name) => {
                // a Bluetooth headset: its battery, once Windows has read it
                let out = name.clone();
                std::thread::spawn(move || {
                    for wait in [3, 5] {
                        std::thread::sleep(Duration::from_secs(wait));
                        if let Some((name, percent)) = bt::level_for(&out) {
                            events::emit(Event::BtLevel { name, percent });
                            return;
                        }
                    }
                });
                self.show(Act::Device { usb: false, name, state: tr("Audio output", "Đầu ra âm thanh").into(), on: true, eject: None })
            }
            Event::ResetConfirmed => {
                let msg = if reg::reset_defaults().is_err() {
                    tr("Could not save the backup or reset settings.", "Không thể sao lưu hoặc đặt lại cài đặt.")
                } else if guard::restart(Some(0)) {
                    self.quit();
                    return;
                } else {
                    reg::resume_writes();
                    tr("Settings reset. Please reopen mig.", "Đã đặt lại cài đặt. Hãy mở lại mig.")
                };
                std::thread::spawn(move || unsafe {
                    use windows::Win32::UI::WindowsAndMessaging::*;
                    let _ = MessageBoxW(None, &windows::core::HSTRING::from(msg), windows::core::w!("mig"), MB_OK | MB_ICONWARNING);
                });
            }
            Event::SettingsFile(save, r) => {
                let ok = r.is_ok();
                let state = match (&r, save) {
                    (Ok(_), true) => tr("Saved to a file", "Đã lưu ra file").to_string(),
                    (Ok(n), false) => format!("{n} {}", tr("read, starting over", "mục, đang mở lại")),
                    (Err(_), _) => tr("Could not use the file", "Không dùng được file").to_string(),
                };
                self.open = false;
                self.show(Act::Info { icon: '\u{E713}', label: tr("Settings", "Cài đặt").into(), state, on: ok });
                // every part reads its settings at start: start over with the imported ones
                if ok && !save && guard::restart(self.sw_hwnd.is_some().then_some(self.settings_page)) {
                    self.quit();
                }
            }
            Event::AlarmStop => self.stop_alarm(),
            Event::BtLevel { name, percent } => {
                let state = format!("{} {percent}%", tr("Battery", "Pin"));
                self.show(Act::Device { usb: false, name, state, on: percent >= bt::LOW, eject: None })
            }
            Event::Power { charging, percent } => self.show(Act::Power { charging, percent }),
            Event::LocalAction(label,ok)=>{
                let state=if ok{tr("Done","Hoàn tất")}else{tr("Failed","Thất bại")};
                if self.open && self.tab==panel::T_ASK && self.desk.page==1{self.desk.message=state;self.dirty=true;}
                else if self.open && self.tab==panel::T_ASK && self.desk.page==0{self.ask_answer=format!("{label} · {state}");self.dirty=true;}
                else{self.show(Act::Info{icon:if ok{'✓'}else{'!'},label:label.into(),state:state.into(),on:ok});}
            }
            Event::Sharing=>{
                if extras::hide_notifications(){self.hide_sensitive();}
            }
            Event::RecentResult(ok)=>{
                self.desk.message=if ok{tr("Restored to Shelf","Đã khôi phục vào Kệ")}else{tr("Restore failed","Khôi phục thất bại")};
                self.dirty=true;
            }
            Event::Progress { kind, name, pct, detail, done, path } => {
                self.dirty=true;
                if done && kind==progress::DOWNLOAD {
                    if let Some(p)=path.as_deref(){recent::file(p,2)}
                    if self.open && self.tab==panel::T_ASK && self.desk.page==0 && self.ask_text.is_empty(){
                        self.ask_answer=format!("{} · {name}",tr("Saved in Downloads","Đã lưu trong Downloads"));
                    }
                }
                // a running download doesn't push a notification (or anything else) off the island
                let busy = matches!(&self.act, Some((a, until)) if !matches!(a, Act::Progress { .. }) && *until > Instant::now());
                if self.open || (busy && !done) {
                    return;
                }
                self.show(Act::Progress { kind, name, pct, detail, done, path });
            }
            Event::Notification { app, title, body, icon, aumid } => {
                if extras::hide_notifications() { return; }
                if !self.notif_on.load(Ordering::Relaxed) || self.notif_muted.iter().any(|a| *a == app) {
                    return;
                }
                // more from the same sender while it still shows: one card that counts them
                let count = match &self.act {
                    Some((Act::Notif { app: a, title: t, count, .. }, until)) if *a == app && (*t == title || self.notif_private) && *until > Instant::now() => count + 1,
                    _ => 1,
                };
                let (title, body) = if self.notif_private {
                    (app.clone(), tr("New notification", "Thông báo mới").to_string())
                } else {
                    (title, body)
                };
                studio::remember(&app, &title, &body, icon.clone(), &aumid);
                self.dirty = true;
                if modes::quiet() { return; }
                self.show_notif(Act::Notif { app, title, body, icon, aumid, count }, 0);
            }
            Event::Phone(on) => {
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E8EA}',
                        label: tr("Phone remote", "Remote điện thoại").into(),
                        state: if on { tr("Connected", "Đã kết nối") } else { tr("Disconnected", "Đã ngắt") }.into(),
                        on,
                    });
                }
            }
            Event::ShelfChanged => {
                self.refresh_shelf_selection();
            }
            Event::Received(name) => {
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E896}', // download
                        label: tr("Received from phone", "Đã nhận từ điện thoại").into(),
                        state: name,
                        on: true,
                    });
                }
            }
            Event::Offer { id, name, count, size } => {
                // an older question still up can't be answered any more
                if let Some((Act::Offer { id: old, .. }, _)) = &self.act {
                    remote::answer(*old, false);
                    self.act = None;
                }
                self.open = false;
                self.show(Act::Offer { id, name, count, size });
            }
            Event::OfferClosed(id) => {
                if matches!(self.act, Some((Act::Offer { id: i, .. }, _)) if i == id) {
                    self.act = None;
                }
            }
            Event::Converted { done, failed, format, why } => {
                for p in &done {
                    shelf::keep(p.clone());
                }
                let state = match (done.len(), failed) {
                    (n, 0) if n == 1 => std::path::Path::new(&done[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    (n, 0) => format!("{n} {}", tr("files", "tệp")),
                    (0, _) => why.unwrap_or(tr("Could not convert it", "Không chuyển được")).into(),
                    (n, f) => format!("{n} ✓ · {f} {}", tr("failed", "lỗi")),
                };
                self.show(Act::Info {
                    icon: '\u{E91B}', // photo
                    label: format!("{} → {format}", tr("Converted", "Đã đổi")),
                    state,
                    on: !done.is_empty(),
                });
            }
            Event::PhoneNotif { id, app, title, body, reply } => {
                if extras::hide_notifications() { return; }
                if !self.notif_on.load(Ordering::Relaxed) || self.notif_muted.iter().any(|a| *a == app) || self.reply.is_some() {
                    // not shown: the phone need not wait for an answer
                    if reply { remote::reply(id, String::new()); }
                    return;
                }
                let (title, body) = if self.notif_private { (app.clone(), tr("New notification", "Thông báo mới").to_string()) } else { (title, body) };
                studio::remember(&app, &title, &body, None, "");
                self.dirty = true;
                if modes::quiet() {
                    if reply { remote::reply(id, String::new()); }
                    return;
                }
                // "phone:<id>": a click answers it from here; "phone": nothing to open on the PC
                let aumid = if reply { format!("phone:{id}") } else { "phone".into() };
                self.show_notif(Act::Notif { app, title, body, icon: None, aumid, count: 1 }, if reply { 10 } else { 0 });
            }
            Event::PhoneText(text) => {
                let ok = clip::write_text(self.hwnd, &text);
                let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").trim().to_string();
                if !self.open {
                    self.show(Act::Info {
                        icon: '\u{E8C8}', // copy
                        label: tr("Copied from phone", "Đã chép từ điện thoại").into(),
                        state: if ok { first } else { tr("Failed", "Lỗi").into() },
                        on: ok,
                    });
                }
            }
            Event::Screenshot(ok) => self.show(Act::Info {
                icon: '\u{E722}',
                label: tr("Screenshot", "Ảnh chụp màn hình").into(),
                state: if ok { tr("Saved + copied", "Đã lưu + copy") } else { tr("Failed", "Lỗi") }.into(),
                on: ok,
            }),
            Event::LovePhoto(saved, copied) => self.show(Act::Info {
                icon: love::IC_HEART,
                label: tr("Picture of the count", "Ảnh kỷ niệm").into(),
                state: match (saved, copied) {
                    (true, true) => tr("Saved + copied", "Đã lưu + copy"),
                    (true, false) => tr("Saved in Screenshots", "Đã lưu ở Ảnh chụp màn hình"),
                    (false, true) => tr("Copied, not saved", "Đã copy, chưa lưu được"),
                    _ => tr("Failed", "Lỗi"),
                }.into(),
                on: saved || copied,
            }),
            Event::LongShot(tall) => self.show(Act::Info {
                icon: '\u{E722}',
                label: tr("Whole page", "Chụp cuộn").into(),
                state: match tall {
                    Some(h) => format!("{h} px · {}", tr("saved + copied", "đã lưu + copy")),
                    None => tr("This area can't be scrolled down", "Vùng này không cuộn xuống được").into(),
                },
                on: tall.is_some(),
            }),
            Event::CalendarSoon { title, start, link } => {
                let mins = ((start - ai::unix_now()) as f32 / 60.0).ceil().max(0.0) as i64;
                let when = if mins == 0 { tr("Now", "Bây giờ").to_string() } else { format!("{} {mins} {}", tr("In", "Sau"), tr("min", "phút")) };
                let join = link.is_some() && mins == 0;
                self.show(Act::Event { title: if title.is_empty() { tr("Event", "Sự kiện").into() } else { title }, time: ical::hhmm(start), when, link });
                // the meeting has begun: time enough to reach for its button
                if let (true, Some((Act::Event { .. }, until))) = (join, self.act.as_mut()) {
                    *until = Instant::now() + Duration::from_secs(45);
                }
            }
            Event::Love(news) => self.love_news(news),
            Event::AppLimit { app, used, limit } => {
                let state = if used < limit as u64 * 60 + 60 { tr("time's up for today", "hết giờ hôm nay") } else { tr("over your limit", "quá giới hạn rồi") };
                self.show(Act::Info { icon: '\u{E916}', label: app, state: format!("{} · {state}", usage::hm(used)), on: false });
                if let Some((Act::Info { .. }, until)) = self.act.as_mut() {
                    *until = Instant::now() + Duration::from_secs(8);
                }
            }
            Event::BtLow { name, percent } => self.show(Act::Info {
                icon: '\u{E851}', // battery almost empty
                label: name,
                state: format!("{} · {percent}%", tr("Low battery", "Pin yếu")),
                on: false,
            }),
            Event::Redraw => {
                if self.open {self.dirty=true;}
                // (the settings window too: an update check, say, came back)
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
            }
            Event::ColorPicked(col) => {
                let (label, state, ok) = match col {
                    Some([r, g, b]) => {
                        let hex = format!("#{r:02X}{g:02X}{b:02X}");
                        saved::add_color([r, g, b]);
                        let ok = clip::write_text(self.hwnd, &hex);
                        (hex, format!("rgb({r}, {g}, {b}) · {} · {}", snap::tailwind([r, g, b]), if ok { tr("copied", "đã copy") } else { tr("not copied", "chưa copy được") }), ok)
                    }
                    None => (tr("Color picker", "Lấy màu").into(), tr("Could not read the color", "Không đọc được màu").into(), false),
                };
                self.show(Act::Info { icon: '', label, state, on: ok });
            }
            Event::RegionPicked(purpose, area) => match (purpose, area) {
                (select::Purpose::Record, Some(a)) => self.rec_at = Some((Instant::now() + Duration::from_millis(120), Some(a))),
                // the area is in the monitor's pixels; the screen grab wants the desktop's
                (select::Purpose::Text | select::Purpose::Translate, Some((x, y, w, h))) => {
                    let (l, t) = (self.pick_mon.left + x, self.pick_mon.top + y);
                    let tr_ = purpose == select::Purpose::Translate;
                    if tr_ {
                        self.show(Act::Info { icon: IC_TRANSLATE, label: tr("Translate", "Dịch").into(), state: tr("Reading and translating…", "Đang đọc và dịch…").into(), on: true });
                    }
                    ocr::start(RECT { left: l, top: t, right: l + w, bottom: t + h }, tr_);
                }
                (select::Purpose::Qr, Some((x, y, w, h))) => {
                    let (l, t) = (self.pick_mon.left + x, self.pick_mon.top + y);
                    std::thread::spawn(move || {
                        // let the picker's overlay leave the screen first
                        std::thread::sleep(Duration::from_millis(150));
                        let found = controls::capture_area(l, t, w, h).and_then(|(w, h, px)| ocr::scan_qr(w, h, &px).map(|t| { let (pw, ph, pic) = thumb(w, h, &px, 112); (t, pw, ph, pic) }));
                        events::emit(Event::QrFound(found));
                    });
                }
                _ => {}
            },
            // offered only while the island is free: a screenshot's own card, the panel open... win
            Event::ImageText(text, pic) => {
                // still the newest copy (a later one makes it stale)
                let newest = self.clips.iter().find(|c| !c.pinned).and_then(|c| c.image.as_ref()).is_some_and(|i| i.thumb == *pic.2) || std::env::var_os("ISLAND_IMGTEXT").is_some();
                if newest && self.act.is_none() && !self.open {
                    self.show(Act::Qr { text, link: false, pic: Some(pic), ocr: true });
                }
            }
            Event::Sharpened(done) => {
                let ok = done.is_some_and(|(w, h, px)| clip::write_image(self.hwnd, w, h, &px));
                let state = if ok { tr("Copied, ready to paste", "Đã copy, dán để dùng") } else { tr("Could not sharpen", "Không làm nét được") };
                self.show(Act::Info { icon: '\u{E91B}', label: tr("Sharpen", "Làm nét").into(), state: state.into(), on: ok });
            }
            Event::PhoneWatching => self.show(Act::Info { icon: '\u{E8EA}', label: tr("Phone", "Điện thoại").into(), state: tr("Watching your screen", "Đang xem màn hình").into(), on: true }),
            Event::QrFound(found) => match found {
                Some((text, pw, ph, pic)) => {
                    let t = text.trim();
                    let link = t.starts_with("https://") || t.starts_with("http://");
                    saved::add(&text);
                    self.show(Act::Qr { text: text.clone(), link, pic: Some((pw, ph, Arc::new(pic))), ocr: false });
                }
                None => self.show(Act::Info { icon: '\u{ED14}', label: tr("QR code", "Mã QR").into(), state: tr("No QR code found there", "Không thấy mã QR ở đó").into(), on: false }),
            },
            Event::TextFound(text) => {
                let state = match &text {
                    Some(t) if !t.is_empty() && clip::write_text(self.hwnd, t) => {
                        let first = t.lines().next().unwrap_or_default();
                        let more = t.lines().count() - 1;
                        if more > 0 { format!("{first} (+{more} {})", tr("lines", "dòng")) } else { first.to_string() }
                    }
                    Some(t) if t.is_empty() => tr("No text found", "Không thấy chữ nào").into(),
                    _ => tr("Could not read the text", "Không đọc được chữ").into(),
                };
                self.show(Act::Info {
                    icon: '\u{E8C8}',
                    label: tr("Copy text", "Copy chữ").into(),
                    on: text.as_ref().is_some_and(|t| !t.is_empty()),
                    state,
                });
            }
            Event::Translated(r) => {
                // the panel opens on the translator with the text read and its translation (which
                // also goes on the clipboard, ready to paste)
                let (label, state, on) = match r {
                    Ok((src, t, from, to)) => {
                        clip::write_text(self.hwnd, &t);
                        self.tr_box.set(src.chars().take(ask::TRANSLATE_CHARS).collect());
                        self.tr_out = t;
                        self.tr_from = from;
                        self.tr_sl = 0;
                        if let Some(i) = panel::TR_LANGS.iter().skip(1).position(|l| l.0 == to) {
                            self.tr_tl = i + 1;
                        }
                        (self.tr_due, self.tr_rx) = (None, None);
                        self.user_hidden = false;
                        self.open = true;
                        self.tab = panel::T_TRANSLATE;
                        self.act = None;
                        self.dirty = true;
                        return;
                    }
                    Err(why) => (tr("Translate", "Dịch").into(), match why {
                        "empty" => tr("No text found", "Không thấy chữ nào"),
                        "net" => tr("Could not translate (offline?)", "Không dịch được (mất mạng?)"),
                        _ => tr("Could not read the text", "Không đọc được chữ"),
                    }.into(), false),
                };
                self.show(Act::Info { icon: IC_TRANSLATE, label, state, on });
            }
            Event::UpdateReady { path, locked, auto, version } => {
                let allowed = if auto { self.auto_update_window() } else {
                    record::since().is_none() && voice::since().is_none() && self.rec_at.is_none() && !select::active()
                };
                if update::finish(path, locked, auto, version, allowed) {
                    self.quit();
                } else if !allowed && !auto {
                    self.show(Act::Info { icon: remind::IC_UPDATE, label: remind::update_label().into(),
                        state: tr("Stop recording first", "Dừng ghi trước khi cập nhật").into(), on: false });
                }
            }
            Event::Updating(p) => {
                if let Some(sw) = self.sw.as_mut() { sw.dirty = true; }
                let label = tr("Updating mig", "Đang cập nhật mig");
                match p {
                    Some(p) => self.show(Act::Info { icon: remind::IC_UPDATE, label: label.into(), state: format!("{p}%"), on: true }),
                    None => self.show(Act::Info {
                        icon: remind::IC_UPDATE,
                        label: label.into(),
                        state: update::problem().unwrap_or(tr("Update failed", "Cập nhật thất bại")).into(),
                        on: false,
                    }),
                }
            }
            Event::VoiceSaved(saved) => {
                if matches!(self.act, Some((Act::Voice { .. }, _))) {
                    self.act = None;
                }
                let label = tr("Voice note", "Ghi âm").to_string();
                match saved {
                    // too short to be meant (a double click): nothing to keep
                    Some((path, secs)) if secs == 0 => {
                        let _ = std::fs::remove_file(&path);
                    }
                    Some((path, secs)) => {
                        // on the clipboard as a file: paste it into a chat to send it; and on the shelf
                        let copied = clip::write_item(self.hwnd, &clip::Item::files(std::slice::from_ref(&path)));
                        shelf::add(path);
                        let len = format!("{}:{:02}", secs / 60, secs % 60);
                        let state = if copied { format!("{len} · {}", tr("copied, paste to send", "đã copy, dán để gửi")) } else { len };
                        self.show(Act::Info { icon: '\u{E720}', label, state, on: true });
                    }
                    None => self.show(Act::Info { icon: '\u{E720}', label, state: tr("No microphone", "Không thấy mic").into(), on: false }),
                }
            }
            Event::Recorded(path) => {
                if self.act.as_ref().is_some_and(|a| matches!(a.0, Act::Rec { .. } | Act::RecLong { .. })) {
                    self.act = None;
                }
                let Some(path) = path else {
                    self.show(Act::Info { icon: IC_VIDEO, label: tr("Screen recording", "Quay màn hình").into(), state: tr("Failed", "Lỗi").into(), on: false });
                    return;
                };
                // the video waits in a tray card (and on the shelf, for later)
                self.video_card(path, tr("Recording saved", "Đã quay xong"));
            }
            Event::Trimmed(Some(path)) => self.video_card(path, tr("Video cut", "Đã cắt xong")),
            Event::Trimmed(None) => self.show(Act::Info { icon: IC_CUT, label: tr("Cut the video", "Cắt video").into(), state: tr("Failed", "Lỗi").into(), on: false }),
            Event::TrimLen(path, secs) => self.trim_len(&path, secs),
            Event::TrimFrame(path, slot, px) => self.trim_frame(&path, slot, px),
            Event::Ejected(name, ok) => self.ejected(name, ok),
            Event::UsbMany => self.pick_usb(),
            Event::WifiCode(r) => self.wifi_code(r),
            Event::BinEmptied(gone) => {
                let state = if gone > 0 { format!("{} {}", tr("Freed", "Đã dọn"), panel::size_text(gone)) } else { tr("Nothing was emptied", "Chưa dọn được").into() };
                self.show(Act::Info { icon: IC_BIN, label: tr("Recycle Bin", "Thùng rác").into(), state, on: gone > 0 });
            }
            Event::PhoneMedia(k) => {
                // the media session the island shows, or the media key when there is none
                let has = self.info.lock().unwrap().media.is_some();
                let cmd = match k.as_str() {
                    "next" => MediaCmd::Next,
                    "prev" => MediaCmd::Prev,
                    "player" => MediaCmd::Switch,
                    _ => MediaCmd::Toggle,
                };
                if k == "player" {
                    let _ = self.cmd.send(cmd); // nothing to switch to without a player
                } else if !has || self.cmd.send(cmd).is_err() {
                    input::key(match k.as_str() {
                        "next" => 0xB0,
                        "prev" => 0xB1,
                        _ => 0xB3,
                    });
                }
            }
            Event::PingHigh(ms) => {
                let state = if ms == 0 { tr("No answer", "Không phản hồi").to_string() } else { format!("{ms} ms") };
                self.show(Act::Info { icon: widgets::IC_PING, label: tr("High ping", "Ping cao").into(), state, on: false });
            }
            Event::ClipThumb(path, px) => {
                if let Some((Act::Clip { path: p, thumb, .. }, _)) = &mut self.act {
                    if *p == path {
                        *thumb = Some(Px(Arc::new(px)));
                        self.dirty = true;
                    }
                }
            }
        }
    }

    pub(super) fn on_device_change(&mut self, wp: WPARAM, lp: LPARAM) {
        let arrived = wp.0 == DBT_DEVICEARRIVAL;
        if !(arrived || wp.0 == DBT_DEVICEREMOVECOMPLETE) || lp.0 == 0 {
            return;
        }
        let v = unsafe { &*(lp.0 as *const DevBroadcastVolume) };
        if v.devicetype != DBT_DEVTYP_VOLUME {
            return;
        }
        let Some(bit) = (0..26).find(|b| v.unitmask & (1 << b) != 0) else { return };
        let letter = (b'A' + bit as u8) as char;
        // (gone: its label is not to be read any more)
        let name = if arrived { drives::name(letter) } else { format!("{} {letter}:", tr("Drive", "Ổ")) };
        drives::changed();
        self.show(Act::Device {
            usb: true,
            name,
            state: if arrived { tr("Plugged in", "Đã cắm") } else { tr("Removed", "Đã rút") }.into(),
            on: arrived,
            eject: (arrived && drives::is_usb(letter)).then_some(letter),
        });
    }
}
