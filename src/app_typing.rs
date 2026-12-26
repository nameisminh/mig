//! Typing into mig's fields, its hotkeys, and what the search box runs.

use super::*;

/// An emoji is typed in two halves (UTF-16): None after the first one.
pub(super) fn whole_char(unit: u32) -> Option<u32> {
    static FIRST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let first = FIRST.swap(if (0xD800..0xDC00).contains(&unit) { unit } else { 0 }, std::sync::atomic::Ordering::Relaxed);
    match unit {
        0xD800..0xDC00 => None,
        0xDC00..0xE000 => (first != 0).then(|| 0x10000 + ((first - 0xD800) << 10) + (unit - 0xDC00)),
        _ => Some(unit),
    }
}

#[test]
fn emoji_typed_in_two_halves() {
    let typed: String = "a😘b".encode_utf16().filter_map(|u| whole_char(u as u32)).filter_map(char::from_u32).collect();
    assert_eq!(typed, "a😘b");
    assert_eq!((whole_char(0xDE18), whole_char(0xD83D), whole_char(0x61), whole_char(0xDE18)), (None, None, Some(0x61), None));
}

impl App {
    /// Ask box: start typing (the island takes keyboard focus for as long as it is open).
    pub(super) fn ask_focus_on(&mut self) {
        if self.tab==panel::T_ASK && !self.in_sw && self.desk.page==0{actions::index();}
        self.ask_focus = true;
        // the settings window is a normal window: it takes the keys itself
        if self.in_sw {
            self.sw_typing = true;
            unsafe {
                let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.cap_hwnd()));
            }
            return;
        }
        unsafe {
            let _ = SetForegroundWindow(self.hwnd);
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(self.hwnd));
        }
    }

    /// The settings window's search box: start typing in it (a click, Ctrl + F).
    pub(super) fn set_search_on(&mut self) {
        self.menu = None;
        self.set_find = true;
        self.ask_focus_on();
    }

    /// Go to a setting the search found: its page, scrolled to it, glowing a moment.
    pub(super) fn set_go(&mut self, page: u8, y: f32) {
        self.apply_setting(panel::Setting::Page(page));
        self.ask_blur();
        self.set_jump = Some(y);
        self.set_flash = Some((page, y, Instant::now()));
    }

    /// Stop typing and give the island back its never-takes-focus style.
    pub(super) fn ask_blur(&mut self) {
        if !self.ask_focus {
            return;
        }
        self.ask_focus = false;
        self.sw_typing = false;
        self.set_find = false;
        // a reply left unsent (Esc, a click elsewhere): its card goes
        if let Some((id, _)) = self.reply.take() {
            // the phone stops waiting for it
            remote::reply(id, String::new());
            if let Some((Act::Notif { .. }, u)) = self.act.as_mut() {
                *u = Instant::now();
            }
        }
        // waiting for a new hotkey ends with the focus: the hotkeys work again
        if self.hk_edit.take().is_some() {
            for s in 0..keys::HOTKEYS {
                let hk = keys::hotkey(s);
                if !keys::register(self.hwnd, s, hk) {
                    events::log(&format!("hotkey: {} is taken by another app", keys::name(hk)));
                }
            }
        }
        // typing in a widget ends with the focus too: keep what was typed
        self.widget_save();
        // renaming the alarm ends with the focus: keep what was typed (empty keeps the old name)
        if std::mem::take(&mut self.label_edit) && !self.alarm_text.trim().is_empty() {
            remind::save_alarm_label(self.alarm_slot, &self.alarm_text);
        }
        self.dirty = true;
    }

    /// A typed character for the Ask box.
    pub(super) fn on_char(&mut self, ch: u32) {
        if !self.ask_focus || self.hk_edit.is_some() {
            return;
        }
        // the translator's field: a real one (Enter starts a new line, a paste keeps its lines,
        // Ctrl+A / C / X / V / Z / Y)
        if self.tr_typing() {
            let local=self.tab==panel::T_ASK;
            let max = if local {workbench::LIMIT}else{ask::TRANSLATE_CHARS};
            let b = if self.tab==panel::T_ASK { &mut self.desk.edit }else{ &mut self.tr_box };
            let before = b.text.clone();
            match ch {
                0x01 => b.select_all(),
                0x03 => {
                    if let Some(s) = b.selected().map(str::to_string) {
                        clip::write_text(self.hwnd, &s);
                    }
                }
                0x18 => {
                    if let Some(s) = b.cut() {
                        clip::write_text(self.hwnd, &s);
                    }
                }
                0x16 => {
                    if let Some(s) = clip::read_text(self.hwnd) {
                        b.insert(&s.replace("\r\n", "\n").replace('\r', "\n"), max);
                    }
                }
                0x1A => b.undo(true),
                0x19 => b.undo(false),
                0x0D => b.insert("\n", max),
                0x08 => b.erase(false),
                0x1B => {
                    self.tr_pick = None;
                    self.ask_blur();
                }
                c if c >= 0x20 && c != 0x7F => {
                    if let Some(c) = char::from_u32(c) {
                        b.insert(c.encode_utf8(&mut [0; 4]), max);
                    }
                }
                _ => {}
            }
            if local {self.desk.reset();} else if self.tr_box.text != before {
                self.tr_changed(ch == 0x16);
            }
            self.dirty = true;
            return;
        }
        if self.tab==panel::T_ASK && self.desk.page==0 && !self.sw_typing && self.reply.is_none() && ch!=0x0D {self.ask_answer.clear();}
        match ch {
            0x08 => {
                self.field().pop();
            }
            0x0D if self.reply.is_some() => {
                let (id, text) = self.reply.take().unwrap_or_default();
                // an empty one still lets the phone stop waiting (it sends nothing)
                let sent = remote::reply(id, text.trim().to_string()) && !text.trim().is_empty();
                self.ask_blur();
                let state = if sent { tr("Reply sent", "Đã gửi trả lời") } else { tr("Not sent", "Chưa gửi được") };
                self.show(Act::Info { icon: '\u{E8BD}', label: tr("Phone", "Điện thoại").into(), state: state.into(), on: sent });
            }
            0x0D => {
                if self.set_find {
                    // Enter: the first result
                    match self.set_first.get().filter(|_| !self.set_query.trim().is_empty()) {
                        Some((p, y)) => self.set_go(p, y),
                        None => self.ask_blur(),
                    }
                } else if self.w_edit == Some(weather::EDIT) {
                    // Enter: the first city found (still searching: wait for it)
                    if !self.w_text.trim().is_empty() {
                        if let Some(s) = weather::listed(&self.w_text).0.into_iter().next() {
                            weather::choose(Some(s));
                            self.ask_blur();
                        }
                    }
                } else if let Some(k) = self.w_edit.filter(|k| together::is_field(*k)) {
                    self.ask_blur();
                    match k {
                        together::USER => self.widget_edit(if together::side() == together::ACCOUNT { together::REC } else { together::PASS }),
                        together::REC => self.widget_edit(together::PASS),
                        together::PASS => together::enter(),
                        _ => together::join(),
                    }
                } else if self.w_edit == Some(love::MESSAGE) {
                    self.love_line(true);
                } else if self.w_edit == Some(love::NEW_DAY) {
                    self.love_day_add();
                } else if self.w_edit == Some(panel::home::QR_EDIT) {
                    // only Enter makes the code (leaving the field drops it)
                    let t = std::mem::take(&mut self.w_text);
                    self.ask_blur();
                    if !t.trim().is_empty() {
                        self.qr_sheet(t.trim());
                    }
                } else if self.label_edit || self.tab == panel::T_CLIP || (self.tab==panel::T_ASK && self.desk.page==2) || self.w_edit.is_some() {
                    self.ask_blur(); // saves the alarm's new name
                } else if self.tab == panel::T_TODO {
                    self.todo_submit()
                } else {
                    self.ask_submit()
                }
            }
            0x09 => match self.w_edit {
                Some(love::BOND | love::CALL_YOU) => self.widget_edit(love::CALL_ME),
                Some(love::CALL_ME) => self.widget_edit(love::CALL_YOU),
                Some(together::USER) => self.widget_edit(if together::side() == together::ACCOUNT { together::REC } else { together::PASS }),
                Some(together::REC) => self.widget_edit(together::PASS),
                Some(together::PASS) if together::user().is_none() => self.widget_edit(together::USER),
                _ => {}
            },
            0x1B => {
                // Esc while renaming the alarm or typing in a widget: keep the old text
                self.w_edit = None;
                self.label_edit = false;
                self.field().clear();
                self.ask_answer.clear();
                self.ask_blur();
            }
            0x16 => {
                // Ctrl+V
                if let Some(s) = clip::read_text(self.hwnd) {
                    let line = s.lines().next().unwrap_or_default().to_string();
                    if self.tab==panel::T_ASK && !self.sw_typing && self.reply.is_none(){
                        let f=self.field();let command=f.starts_with("/download ") || line.starts_with("/download ");
                        let left=(if command{2060usize}else{512}).saturating_sub(f.chars().count());
                        if command && line.chars().count()>left{self.ask_answer=tr("Link too long","Liên kết quá dài").into();}
                        else{f.extend(line.chars().take(left));}
                    }else{self.field().push_str(&line);}
                }
            }
            c if c >= 0x20 => {
                if let Some(c) = char::from_u32(c) {
                    // a number field takes digits (and . , : for decimals and m:ss), a few at most
                    let number = self.w_edit.is_some_and(|k| k >= panel::N_VOL);
                    if number && !(c.is_ascii_digit() || matches!(c, '.' | ',' | ':')) {
                        return;
                    }
                    let most = if number { 8 } else { 200 };
                    let f = self.field();
                    if f.chars().count() < most {
                        f.push(c);
                    }
                }
            }
            _ => {}
        }
        self.sync_reply();
        self.dirty = true;
    }

    /// Replying to a phone notification: the card shows what is typed, and stays while typing.
    pub(super) fn sync_reply(&mut self) {
        if let (Some((id, text)), Some((Act::Notif { body, aumid, .. }, until))) = (&self.reply, &mut self.act) {
            if *aumid == format!("phone:{id}") {
                *body = format!("› {text}|");
                *until = Instant::now() + Duration::from_secs(60);
                self.dirty = true;
            }
        }
    }

    pub(super) fn ask_submit(&mut self) {
        if self.ask_text.trim().starts_with('>') {
            match palette::enter(&self.ask_text, false) {
                Some(what) => self.run_found(what),
                None => self.ask_answer = tr("No matching app", "Chưa tìm thấy ứng dụng").into(),
            }
            return;
        }
        // a row chosen with the arrows, or an app of that name
        if let Some(what) = palette::enter(&self.ask_text, true) {
            return self.run_found(what);
        }
        if let Some(rest) = snippets::command(&self.ask_text) {
            let (answer, done) = snippets::run(rest, || clip::read_text(self.hwnd));
            if done {
                self.ask_text.clear();
            }
            self.ask_answer = answer;
            return;
        }
        if let Some(url)=self.ask_text.trim().strip_prefix("/download "){
            match transfer::start(url.trim()){
                Ok(())=>{self.ask_answer.clear();self.ask_text.clear();}
                Err(msg)=>self.ask_answer=msg.into()
            }
            return
        }
        let q=self.ask_text.trim().to_lowercase();
        let tool=match q.as_str(){
            "/text"|"/chữ"=>Some((panel::T_ASK,1)),
            "/history"|"/lịch sử"=>Some((panel::T_ASK,2)),
            "/shelf"|"/kệ"=>Some((panel::T_SHELF,0)),
            "/translate"|"/dịch"=>Some((panel::T_TRANSLATE,0)),
            "/clip"=>Some((panel::T_CLIP,0)),
            _=>None
        };
        if let Some((tab,page))=tool{
            self.ask_blur();self.ask_text.clear();self.ask_answer.clear();self.tab=tab;self.desk.switch(page);
            if tab==panel::T_ASK || tab==panel::T_TRANSLATE{self.ask_focus_on();}
            return
        }
        if q.starts_with('/'){
            self.ask_answer="/text · /history · /shelf · /translate · /clip · /mẫu · /download https://…".into();return
        }
        recent::log(0,&self.ask_text);
        let info = self.info.lock().unwrap().clone();
        match ask::reply(&self.ask_text, &info.clock, info.ymd) {
            ask::Reply::Text(t) => self.ask_answer = t,
            ask::Reply::Secret(p) => {
                let copied = clip::write_secret(self.hwnd, &p);
                self.ask_answer = if copied { format!("{p}  ·  {}", tr("copied", "đã chép")) } else { p };
            }
            ask::Reply::Pending(wait) => self.ask_answer = wait.into(),
            ask::Reply::Web => {
                // (one of mig's own actions or pages, by its name)
                if let Some(what) = palette::enter(&self.ask_text, false) {
                    return self.run_found(what);
                }
                // ("nhac …" without its accents may be music, for the web)
                if !self.ask_text.trim().to_lowercase().starts_with("nhac") && say_when::asked(&self.ask_text).is_some() {
                    self.ask_answer = say_when::usage();
                    return;
                }
                ask::search_web(&self.ask_text);
                self.ask_answer = tr("Opened a web search", "Đã mở tìm kiếm trên trình duyệt").into();
            }
        }
    }

    /// A tab-bar button: its group opens on the page last shown there.
    pub(super) fn go_group(&mut self, g: u8) {
        self.tab = match panel::G_PAGES.get(g as usize) {
            Some(pages) => {
                let p = self.last_page[g as usize];
                if pages.contains(&p) { p } else { pages[0] }
            }
            None => {
                // the gear: settings grow out of the island (and fold back into this tab)
                self.open_settings(None);
                return;
            }
        };
        self.menu = None;
    }

    pub(super) fn on_hotkey(&mut self) {
        if self.fs_hidden {
            return;
        }
        self.dirty = true;
        if self.open && self.tab == panel::T_ASK && self.ask_focus {
            self.ask_blur();
            self.open = false;
            return;
        }
        self.user_hidden = false;
        self.open = true;
        self.tab = panel::T_ASK;
        self.desk.switch(0);
        self.act = None;
        self.ask_focus_on();
    }

    /// The assigned hotkey or the Copy text button: drag around some text on screen to copy it.
    pub(super) fn pick_text(&mut self) {
        self.pick_region(select::Purpose::Text);
    }

    /// The next (1) or previous (-1) page through every visible tab, round and round.
    pub(super) fn step_page(&mut self, step: i32) {
        // the Widget tab has pages of its own: through them first, on to the next tab at the end
        if self.tab == panel::T_WIDGET {
            let now = widgets::shown_page(self.w_page);
            let next = widgets::next_page(now, step > 0);
            if next != now {
                self.ask_blur();
                self.w_page = next;
                self.pop_at = self.clock.at;
                self.dirty = true;
                return;
            }
        }
        let pages = panel::page_list(&self.page_order, self.tab_hidden);
        if pages.is_empty() {
            return;
        }
        let i = pages.iter().position(|&p| p == self.tab).unwrap_or(0) as i32;
        let p = pages[(i + step).rem_euclid(pages.len() as i32) as usize];
        let g = panel::group_of(p);
        self.tab = p;
        if p == panel::T_WIDGET {
            // come in at the end the wheel comes from
            let on = widgets::pages_on();
            self.w_page = if step > 0 { on[0] } else { on[on.len() - 1] };
        }
        self.last_page[g as usize] = p;
        self.dirty = true;
    }

    pub(super) fn toggle_page(&mut self, page: u8) {
        self.tab_hidden ^= 1 << page;
        reg::set_dword(reg::SETTINGS, "PageHidden", self.tab_hidden as u32);
        // (while arranging, the page they are arranged on stays until that is done)
        if self.tab == page && self.tab_hidden & (1 << page) != 0 && panel::arranging() == 0 {
            self.tab = panel::page_list(&self.page_order, self.tab_hidden).first().copied().unwrap_or(panel::T_HOME);
        }
        self.dirty = true;
    }

    /// Arrange the Controls page's buttons, the pages, or (0) no more.
    pub(super) fn arrange(&mut self, what: u8) {
        panel::arrange(what);
        if what == 0 && self.tab_hidden & (1 << self.tab) != 0 {
            self.tab = panel::page_list(&self.page_order, self.tab_hidden).first().copied().unwrap_or(panel::T_HOME);
        }
        self.dirty = true;
    }

    /// What a hotkey does (the search runs them by name too).
    pub(super) fn run_shortcut(&mut self, shortcut: keys::Shortcut) {
        use keys::Shortcut::*;
        match shortcut {
            ScreenRecording => self.toggle_recording(true),
            PauseRecording => {
                record::toggle_pause();
                self.dirty = true;
            }
            VoiceNote => self.toggle_voice(),
            KeepAwake => self.toggle_awake(),
            EjectUsb => drives::eject_any(),
            WifiQr => wifi::read(),
            OnTop => self.toggle_on_top(),
            Noise => self.set_noise((noise::now() + 1) % noise::KINDS.len() as u8),
            Annotate => self.start_snap(snap::Mode::Shot),
            PickColor => self.start_snap(snap::Mode::Color),
            Stage => self.toggle_stage(),
            VolumeUp | VolumeDown => {
                let delta = if shortcut == VolumeUp { 0.05 } else { -0.05 };
                audio::send(audio::Cmd::SetVolume((audio::state().level + delta).clamp(0., 1.)));
            }
            Ahead5 | Back5 => self.skip_five(shortcut == Ahead5),
            Shuffle => { let _ = self.cmd.send(MediaCmd::Shuffle); }
            Repeat => { let _ = self.cmd.send(MediaCmd::Repeat); }
            SwitchPlayer => { let _ = self.cmd.send(MediaCmd::Switch); }
            Lyrics => self.hide_lyrics(!self.lyrics_hidden),
            Settings => self.open_settings(None),
            action @ (Music | Files | Clipboard | Controls) => {
                self.tab = match action {
                    Files => panel::T_SHELF,
                    Clipboard => panel::T_CLIP,
                    Controls => panel::T_CONTROLS,
                    _ => panel::T_HOME,
                };
                self.island_action(keys::Action::Open);
            }
            keys::Shortcut::Island(action) => self.island_action(action),
            keys::Shortcut::Speaker => audio::send(audio::Cmd::ToggleMute),
            keys::Shortcut::Previous => { let _ = self.cmd.send(MediaCmd::Prev); }
        }
    }

    /// The lyrics over a whole screen.
    pub(super) fn toggle_stage(&mut self) {
        self.open = false;
        stage::toggle(stage::Links { info: self.info.clone(), cmd: self.cmd.clone(), lyrics: self.lyrics.clone(), ask: self.lyrics_tx.clone() });
    }

    /// Run what the search found.
    pub(super) fn run_found(&mut self, what: palette::Do) {
        use palette::Do;
        self.ask_blur();
        self.ask_text.clear();
        self.ask_answer.clear();
        match what {
            Do::App(i) => {
                self.open = false;
                actions::launch(i);
            }
            Do::Snippet(name) => {
                self.open = false;
                let ok = snippets::text(&name).is_some_and(|t| clip::write_text(self.hwnd, &t));
                self.show(Act::Info { icon: '\u{E77F}', label: name, state: if ok { tr("Copied, paste it", "Đã copy, dán để dùng") } else { tr("Not copied", "Chưa copy được") }.into(), on: ok });
            }
            Do::Eject(letter) => {
                self.open = false;
                drives::eject(letter);
            }
            Do::Remind(line) => {
                self.open = false;
                self.set_reminder(&line);
            }
            Do::File(path) => {
                recent::log(7, path.rsplit('\\').next().unwrap_or(&path));
                self.open = false;
                controls::open_url(&path);
            }
            Do::Page(p) => {
                self.tab = p;
                self.last_page[panel::group_of(p) as usize] = p;
            }
            Do::Setting(i) => {
                if let Some(&(en, vi, page, _)) = panel::SETTINGS_INDEX.get(i) {
                    recent::log(4, tr(en, vi));
                    self.open_settings(Some(page));
                }
            }
            Do::Action(slot) => {
                // (what shows on the island itself needs the panel out of the way)
                self.open = false;
                self.run_shortcut(keys::SHORTCUTS[slot]);
            }
        }
        self.dirty = true;
    }

    pub(super) fn island_action(&mut self, act: keys::Action) {
        use keys::Action;
        self.greeting = None;
        self.dirty = true;
        match act {
            Action::Open => {
                self.open = true;
                self.act = None;
            }
            Action::PlayPause => {
                let _ = self.cmd.send(MediaCmd::Toggle);
            }
            Action::NextTrack => {
                let _ = self.cmd.send(MediaCmd::Next);
            }
            Action::Ask => self.on_hotkey(),
            Action::CopyText => self.pick_text(),
            Action::Translate => self.pick_region(select::Purpose::Translate),
            Action::ScanQr => self.pick_region(select::Purpose::Qr),
            Action::Screenshot => self.shot_at = Some(Instant::now() + Duration::from_millis(120)),
            Action::MicMute => audio::send(audio::Cmd::ToggleMicMute),
            Action::Nothing => {}
        }
    }

    /// A middle or right click (`keys::MIDDLE` / `keys::RIGHT`) let go on the closed island.
    pub(super) fn on_other_click(&mut self, gesture: usize) {
        if let Some(p) = self.local_cursor() {
            self.mouse = Some(p);
        }
        let Some(m) = self.mouse else { return };
        if self.open || !self.contains(m, 0.0) {
            return;
        }
        self.island_action(keys::action(gesture));
    }

    /// Settings: wait for the next key press to become hotkey `slot` (a second tap cancels).
    pub(super) fn edit_hotkey(&mut self, slot: usize) {
        if let Some(was) = self.hk_edit {
            self.ask_blur(); // ends the wait, the old keys stay
            if was == slot {
                return;
            }
        }
        // let the current keys through to us while waiting
        for s in 0..keys::HOTKEYS {
            keys::unregister(self.hwnd, s);
        }
        self.hk_edit = Some(slot);
        self.hk_fail = None;
        self.ask_focus_on();
    }

    /// A key pressed while the island has the keyboard. True if it was taken (a new hotkey).
    pub(super) fn on_key(&mut self, vk: u32) -> bool {
        // the translator's field: arrows (shift selects), Home / End (Ctrl: the whole text), Delete
        if self.hk_edit.is_none() && self.ask_focus && self.tr_typing() {
            use windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
            let (shift, ctrl) = unsafe { (GetKeyState(0x10) < 0, GetKeyState(0x11) < 0) };
            if self.tab==panel::T_ASK && matches!(vk,0x23..=0x28|0x2E){self.desk.reset();}
            let b = if self.tab==panel::T_ASK { &mut self.desk.edit }else{ &mut self.tr_box };
            match vk {
                0x25 | 0x27 => b.step(vk == 0x27, shift),
                0x26 | 0x28 => b.line_step(vk == 0x28, shift),
                0x24 | 0x23 if ctrl => b.go(if vk == 0x23 { usize::MAX } else { 0 }, shift),
                0x24 | 0x23 => b.line_edge(vk == 0x23, shift),
                0x2E => {
                    let before = b.text.len();
                    b.erase(true);
                    if self.tab==panel::T_ASK {self.desk.reset()} else if self.tr_box.text.len() != before {
                        self.tr_changed(false);
                    }
                }
                _ => return false,
            }
            self.dirty = true;
            return true;
        }
        // the search: up and down through what it found
        if self.hk_edit.is_none() && self.ask_focus && !self.sw_typing && self.reply.is_none() && self.w_edit.is_none() && self.tab == panel::T_ASK && self.desk.page == 0 && matches!(vk, 0x26 | 0x28) {
            self.ask_answer.clear();
            self.dirty |= palette::step(&self.ask_text, vk == 0x28);
            return true;
        }
        let Some(slot) = self.hk_edit else { return false };
        use windows::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_DELETE, VK_ESCAPE};
        self.dirty = true;
        if vk == VK_ESCAPE.0 as u32 {
            self.ask_blur();
        } else if vk == VK_BACK.0 as u32 || vk == VK_DELETE.0 as u32 {
            keys::save_hotkey(slot, keys::Hotkey::OFF);
            self.ask_blur();
        } else if let Some(hk) = keys::from_press(vk) {
            let other = (0..keys::HOTKEYS).any(|s| s != slot && keys::hotkey(s) == hk);
            // try it now: another app may already hold it
            if !other && keys::register(self.hwnd, slot, hk) {
                keys::save_hotkey(slot, hk);
            } else {
                self.hk_fail = Some((slot, Instant::now()));
            }
            self.ask_blur();
        }
        true
    }

    pub(super) fn field(&mut self) -> &mut String {
        if self.reply.is_some() {
            return &mut self.reply.as_mut().unwrap().1;
        }
        if self.set_find && self.sw_typing {
            &mut self.set_query
        } else if self.w_edit.is_some_and(|k| k >= panel::N_VOL || k == panel::home::GREETING || k == panel::home::QR_EDIT || k == calendar::EDIT || k == weather::EDIT || love::is_field(k)) || (self.w_edit.is_some() && (self.tab == panel::T_WIDGET || self.sw_typing)) {
            &mut self.w_text
        } else if self.label_edit {
            &mut self.alarm_text
        } else if self.tab==panel::T_ASK && self.desk.page==2 {
            self.desk.offset=0;
            &mut self.desk.filter
        } else if self.tab == panel::T_CLIP {
            self.clip_scroll = 0;
            &mut self.clip_query
        } else if self.tab == panel::T_TODO {
            &mut self.todo_text
        } else {
            &mut self.ask_text
        }
    }

    /// Typing goes into the translator now.
    pub(super) fn tr_typing(&self) -> bool {
        (self.tab == panel::T_TRANSLATE || (self.tab==panel::T_ASK && self.desk.page==1)) && self.reply.is_none() && !(self.set_find && self.sw_typing) && self.w_edit.is_none() && !self.label_edit
    }

    /// The translator's text changed: translate it once typing pauses (nothing left: nothing shown).
    pub(super) fn tr_changed(&mut self, now: bool) {
        self.tr_rx = None;
        if self.tr_box.text.trim().is_empty() {
            self.tr_out.clear();
            self.tr_from.clear();
            self.tr_due = None;
        } else {
            let wait = if now { 0 } else { 300 };
            self.tr_due = Some(Instant::now() + Duration::from_millis(wait));
            // wake the frame loop when the pause is over (it may be resting)
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait + 20));
                events::emit(Event::Redraw);
            });
        }
        self.dirty = true;
    }

    /// Translate the translator's text now, on a thread of its own.
    pub(super) fn tr_start(&mut self) {
        self.tr_due = None;
        let (text, sl, tl) = (self.tr_box.text.clone(), panel::TR_LANGS[self.tr_sl].0, panel::TR_LANGS[self.tr_tl].0);
        let (tx, rx) = std::sync::mpsc::channel();
        self.tr_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(ask::translate_between(&text, sl, tl));
            events::emit(Event::Redraw);
        });
    }

    pub(super) fn todo_submit(&mut self) {
        let t = self.todo_text.trim().to_string();
        if !t.is_empty() && self.todos.len() < remind::MAX_TODOS {
            self.todos.push(remind::Todo { text: t, done: false, pin: false, at: 0, every: Default::default() });
            remind::save_todos(&self.todos);
        }
        self.todo_text.clear();
    }

    /// A reminder typed as a sentence: onto the to-do list, with its time.
    pub(super) fn set_reminder(&mut self, line: &str) {
        let Some((text, at, every)) = say_when::typed(line) else { return };
        // a full list: what is done makes room
        if self.todos.len() >= remind::MAX_TODOS {
            self.todos.retain(|t| !t.done);
        }
        let room = self.todos.len() < remind::MAX_TODOS;
        let state = if room {
            self.todos.push(remind::Todo { text: text.clone(), done: false, pin: false, at: at as u64, every });
            remind::save_todos(&self.todos);
            say_when::say_every(at, every)
        } else {
            tr("The to-do list is full", "Danh sách việc đã đầy").into()
        };
        self.show(Act::Info { icon: say_when::IC_BELL, label: text, state, on: room });
        if let Some((Act::Info { .. }, until)) = self.act.as_mut() {
            *until = Instant::now() + Duration::from_secs(4);
        }
    }

    /// Caps Lock and keyboard-language changes (cheap enough to poll every tick).
    pub(super) fn poll_keys(&mut self) {
        let caps = unsafe { GetKeyState(VK_CAPITAL.0 as i32) } & 1 != 0;
        if self.caps.is_some_and(|c| c != caps) {
            self.show(Act::Key {
                badge: if caps { "A".into() } else { "a".into() },
                label: "Caps Lock".into(),
                state: if caps { tr("On", "Bật") } else { tr("Off", "Tắt") }.into(),
                on: caps,
            });
        }
        self.caps = Some(caps);

        let fg = unsafe { GetForegroundWindow() };
        if fg.0 as isize != self.front && ontop::is_app(fg) {
            self.front = fg.0 as isize;
        }
        let lang = unsafe {
            let tid = GetWindowThreadProcessId(fg, None);
            (GetKeyboardLayout(tid).0 as usize & 0xffff) as u16
        };
        if lang != 0 && self.lang != Some(lang) {
            if self.lang.is_some() {
                let (badge, label) = lang_name(lang);
                self.show(Act::Key { badge, label, state: tr("Keyboard", "Bàn phím").into(), on: true });
            }
            self.lang = Some(lang);
        }
    }

    pub(super) fn on_mingkey(&mut self, vietnamese: bool) {
        self.show(Act::Key {
            badge: if vietnamese { "V".into() } else { "E".into() },
            label: "MingKey".into(),
            state: if vietnamese { "Tiếng Việt".into() } else { "English".into() },
            on: vietnamese,
        });
    }
}
