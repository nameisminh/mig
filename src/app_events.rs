//! News from the rest of mig (events.rs), reminders, and the cards they show.

use super::*;

impl App {
    /// The daily alarm, the break reminder and the update notice.
    pub(super) fn step_reminders(&mut self, info: &SysInfo) {
        // a to-do's own reminder: a short message, once (not the alarm)
        let now = remind::unix_now();
        if let Some(t) = self.todos.iter_mut().find(|t| t.at != 0 && t.at <= now) {
            t.at = 0;
            let text = t.text.clone();
            remind::save_todos(&self.todos);
            if !self.todos.iter().any(|t| t.text == text && t.done) {
                self.show(Act::Info { icon: '\u{EA8F}', label: text, state: tr("Reminder", "Nhắc việc").into(), on: true });
            }
        }
        let (y, m, d, _) = info.ymd;
        let hm = |r: std::ops::Range<usize>| info.clock.get(r).and_then(|s| s.parse::<u32>().ok());
        let now_min = hm(0..2).zip(hm(3..5)).map(|(h, m)| h * 60 + m);
        if let Some(slot) = remind::next_alarm(&mut self.alarms[..self.alarm_count], (y, m, d), now_min, Instant::now(), self.ringing) {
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
        let today=(y,m,d);
        if y>0 && self.calendar_checked!=Some(today) && self.act.is_none() && !self.ringing
            && self.greeting.is_none() && !self.open && self.shown && !self.fs_line && self.start.elapsed()>Duration::from_secs(6) {
            let mut done=true;
            for (date,key,when) in [(today,"CalendarShown",tr("Today","Hôm nay")),
                (calendar::tomorrow(today),"CalendarAhead",tr("Tomorrow","Ngày mai"))] {
                let title=calendar::title(date);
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
                self.show(Act::Device { usb: false, name, state: tr("Audio output", "Đầu ra âm thanh").into(), on: true })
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
                self.show(Act::Device { usb: false, name, state, on: percent >= bt::LOW })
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
                studio::HISTORY.with_borrow_mut(|q| {
                    q.push_front((format!("{app} · {title}"),body.chars().take(512).collect()));
                    q.truncate(30);
                });
                if modes::quiet() { return; }
                self.show(Act::Notif { app, title, body, icon, aumid, count });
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
            Event::Converted { done, failed, format } => {
                for p in &done {
                    shelf::keep(p.clone());
                }
                let state = match (done.len(), failed) {
                    (n, 0) if n == 1 => std::path::Path::new(&done[0]).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    (n, 0) => format!("{n} {}", tr("files", "tệp")),
                    (0, _) => tr("Could not convert it", "Không chuyển được").into(),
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
                // "phone:<id>": a click answers it from here; "phone": nothing to open on the PC
                if modes::quiet() {
                    if reply { remote::reply(id, String::new()); }
                    studio::HISTORY.with_borrow_mut(|q| {
                        q.push_front((format!("{app} · {title}"), body.chars().take(512).collect()));
                        q.truncate(30);
                    });
                    return;
                }
                let aumid = if reply { format!("phone:{id}") } else { "phone".into() };
                self.show(Act::Notif { app, title, body, icon: None, aumid, count: 1 });
                if reply {
                    if let Some((_, u)) = self.act.as_mut() {
                        *u = Instant::now() + Duration::from_secs(10);
                    }
                }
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
            Event::LongShot(tall) => self.show(Act::Info {
                icon: '\u{E722}',
                label: tr("Whole page", "Chụp cuộn").into(),
                state: match tall {
                    Some(h) => format!("{h} px · {}", tr("saved + copied", "đã lưu + copy")),
                    None => tr("This area can't be scrolled down", "Vùng này không cuộn xuống được").into(),
                },
                on: tall.is_some(),
            }),
            Event::CalendarSoon { title, start } => {
                let mins = ((start - ai::unix_now()) as f32 / 60.0).ceil().max(0.0) as i64;
                let when = if mins == 0 { tr("Now", "Bây giờ").to_string() } else { format!("{} {mins} {}", tr("In", "Sau"), tr("min", "phút")) };
                self.show(Act::Info { icon: widgets::IC_CAL, label: if title.is_empty() { tr("Event", "Sự kiện").into() } else { title }, state: format!("{when} · {}", ical::hhmm(start)), on: true });
                // longer than a passing note: it is meant to be seen
                if let Some((Act::Info { .. }, until)) = &mut self.act { *until = Instant::now() + Duration::from_secs(10); }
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
                if self.act.as_ref().is_some_and(|a| matches!(a.0, Act::Rec { .. })) {
                    self.act = None;
                }
                let Some(path) = path else {
                    self.show(Act::Info { icon: IC_VIDEO, label: tr("Screen recording", "Quay màn hình").into(), state: tr("Failed", "Lỗi").into(), on: false });
                    return;
                };
                // the video waits in a tray card (and on the shelf, for later)
                shelf::add(path.clone());
                let p = std::path::Path::new(&path);
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let size = std::fs::metadata(p).map_or(0, |m| m.len());
                let info = format!("{} · {}", panel::size_text(size), tr("drag it out to send", "kéo ra để gửi"));
                self.open = false;
                self.show(Act::Clip { path: path.clone(), name, info, thumb: None });
                // a frame of it: Windows may need a moment to read the new file
                std::thread::spawn(move || {
                    for wait in [150u64, 600, 1500] {
                        std::thread::sleep(Duration::from_millis(wait));
                        if let Some(px) = peek::video_frame(&path, CLIP_PX.0, CLIP_PX.1) {
                            events::emit(Event::ClipThumb(path, px));
                            return;
                        }
                    }
                });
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
                        *thumb = Some(Arc::new(px));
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
        let mut name = format!("{} {letter}:", tr("Drive", "Ổ"));
        if arrived {
            let mut label = [0u16; 64];
            let root = HSTRING::from(format!("{letter}:\\"));
            if unsafe { GetVolumeInformationW(&root, Some(&mut label), None, None, None, None) }.is_ok() {
                let l = String::from_utf16_lossy(&label);
                let l = l.trim_end_matches('\0');
                if !l.is_empty() {
                    name = format!("{l} ({letter}:)");
                }
            }
        }
        self.show(Act::Device {
            usb: true,
            name,
            state: if arrived { tr("Plugged in", "Đã cắm") } else { tr("Removed", "Đã rút") }.into(),
            on: arrived,
        });
    }
}
