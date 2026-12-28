//! What each setting does when it is clicked, and the tray menu.

use super::*;

impl App {
    /// One setting changed, from the settings page or the tray menu.
    pub(super) fn apply_setting(&mut self, s: panel::Setting) {
        use panel::Setting;
        if self.hk_edit.is_some() && !matches!(s, Setting::Hotkey(_)) {
            self.ask_blur();
        }
        // a choice made, a page changed, a click beside the list: the drop-down list closes
        if !matches!(s, Setting::Menu(_)) {
            self.menu = None;
        }
        match s {
            Setting::Studio(action) => self.studio(action),
            Setting::Menu(id) => self.menu = if self.menu == Some(id) { None } else { Some(id) },
            Setting::MenuClose => {}
            Setting::EyeMood(v) => {
                for which in 0..3 {
                    if which == 1 && !eyes::blinking() {
                        continue;
                    }
                    eyes::set_speed(which, v);
                }
                self.blink_at = Instant::now() + eyes::blink_gap(7);
                self.last_key.clear();
            }
            Setting::DarkLight => {
                // remember the theme being left, then go to the last one of the other kind
                let light = theme::palette().light;
                let (keep, go, fallback) = if light { ("ThemeLight", "ThemeDark", 0) } else { ("ThemeDark", "ThemeLight", 5) };
                reg::set_dword(reg::SETTINGS, keep, theme::theme() as u32);
                let next = reg::get_dword(reg::SETTINGS, go).map_or(fallback, |v| v as usize);
                if self.in_sw {
                    let (x, y, w, h) = panel::sw_dark_switch();
                    self.sw_trans = Some(setwin::Trans::Circle { x: x + w / 2.0, y: y + h / 2.0 });
                }
                self.apply_setting(Setting::Theme(next));
            }
            Setting::Lang(vi) => {
                // the settings window plays the change: a line sweeping across, like the site's
                if self.in_sw && vi != i18n::is_vi() {
                    self.sw_trans = Some(setwin::Trans::Sweep { back: vi });
                }
                i18n::set_vi(vi);
                reg::set_dword(reg::SETTINGS, "Language", vi as u32);
                reg::register_convert_menu(tr("Convert with mig", "Đổi định dạng với mig"));
                self.last_key.clear();
            }
            Setting::Dock(on) => self.switch_dock(DockSwitch::Set(on)),
            Setting::Notif => {
                let on = !self.notif_on.load(Ordering::Relaxed);
                studio::HISTORY.with_borrow_mut(|q| q.clear());
                self.notif_on.store(on, Ordering::Relaxed);
                reg::set_bool("ShowNotifications", on);
            }
            Setting::NotifMode(i) => {
                studio::HISTORY.with_borrow_mut(|q| q.clear());
                self.notif_on.store(i != 2, Ordering::Relaxed);
                reg::set_bool("ShowNotifications", i != 2);
                self.notif_private = i == 1;
                reg::set_bool("NotifPrivate", i == 1);
            }
            Setting::SettingsFolder => controls::show_in_folder(&reg::settings_path().to_string_lossy()),
            Setting::SettingsReset => {
                let owner = self.cap_hwnd().0 as isize;
                std::thread::spawn(move || {
                    use windows::Win32::UI::WindowsAndMessaging::*;
                    let msg = tr(
                        "Restore mig defaults and remove your shortcuts?\n\nChanged preferences will be backed up next to settings.ini. Notes, tasks, alarms, phone pairing and Windows integration are kept. mig will restart.",
                        "Khôi phục cài đặt mặc định và xóa phím tắt đã gán?\n\nmig sẽ sao lưu các tùy chỉnh cạnh settings.ini rồi mở lại. Ghi chú, việc cần làm, báo thức, ghép nối điện thoại và tích hợp Windows được giữ lại."
                    );
                    let answer = unsafe { MessageBoxW(Some(HWND(owner as _)), &windows::core::HSTRING::from(msg),
                        windows::core::w!("mig"), MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) };
                    if answer == IDYES { events::emit(Event::ResetConfirmed); }
                });
            }
            Setting::SettingsExport => settings_file(self.cap_hwnd().0 as isize, true, false),
            Setting::SettingsBack => {
                if self.sw_back.is_none() {
                    self.sw_back = Some(if self.tab == panel::T_SETTINGS { panel::T_HOME } else { self.tab });
                }
                self.close_settings();
            }
            Setting::SettingsImport => settings_file(self.cap_hwnd().0 as isize, false, false),
            Setting::SettingsMin => {
                if let Some(h) = self.sw_hwnd {
                    // after this click is done with (the button is let go of first)
                    unsafe {
                        let _ = PostMessageW(Some(h), WM_SYSCOMMAND, WPARAM(SC_MINIMIZE as usize), LPARAM(0));
                    }
                }
            }
            Setting::NotifUnmute => {
                self.notif_muted.clear();
                reg::set_string("NotifMuted", "");
            }
            Setting::Autostart => reg::set_autostart(!reg::autostart()),
            Setting::Capture => {
                self.capture = !self.capture;
                reg::set_bool("ShowInCapture", self.capture);
                set_capture(self.hwnd, self.capture && !self.mirror_private);
            }
            Setting::EyeStyle(i) => {
                eyes::set_style(i);
                self.last_key.clear();
            }
            Setting::EyeBlink(which, speed) => {
                eyes::set_speed(which, speed);
                self.blink_at = Instant::now() + Duration::from_millis(300);
                self.last_key.clear();
            }
            Setting::EyeBounce => {
                eyes::set_bounce(!eyes::bounce());
                self.last_key.clear();
            }
            Setting::EyeColor(i) => {
                eyes::set_color(i);
                self.last_key.clear();
            }
            Setting::Size(i) => {
                let pct = (i as u32).clamp(panel::SIZE_MIN, panel::SIZE_MAX);
                self.ui_scale = pct as f32 / 100.0;
                reg::set_dword(reg::SETTINGS, "UiScale", pct);
                self.place();
            }
            Setting::Minimal => {
                self.minimal = !self.minimal;
                reg::set_bool("Minimal", self.minimal);
            }
            Setting::Liquid(i) => {
                self.liquid_pref = i.min(wave::LEVELS - 1);
                reg::set_dword(reg::SETTINGS, "LiquidLevel", self.liquid_pref as u32);
            }
            Setting::LyricExtra(bit) => {
                self.music.extras ^= bit & 7;
                reg::set_dword(reg::SETTINGS, "LyricExtras", self.music.extras as u32);
            }
            Setting::HomeWide => {
                self.music.home_wide = !self.music.home_wide;
                reg::set_bool("HomeWide", self.music.home_wide);
            }
            Setting::PanelWide(on) => {
                self.music.home_wide = on;
                reg::set_bool("HomeWide", on);
                self.menu = None;
            }
            Setting::Discord => discord::set_on(!discord::on()),
            Setting::DiscordSrc(i) => discord::toggle_source(i as usize),
            Setting::DiscordBadge => discord::toggle_badge(),
            Setting::DiscordLyrics => discord::toggle_lyrics(),
            Setting::MusicOnly => {
                self.music.only = !self.music.only;
                sys::MUSIC_ONLY.store(self.music.only, Ordering::Relaxed);
                reg::set_bool("MusicOnly", self.music.only);
            }
            Setting::MusicFx(i) => {
                self.music.fx = i.min(fx::COUNT - 1);
                if self.profiles.original.is_none(){reg::set_dword(reg::SETTINGS, "MusicFx", self.music.fx as u32);}
            }
            Setting::FxColor(i) => {
                self.music.color = i.min(1);
                reg::set_dword(reg::SETTINGS, "FxColor", self.music.color as u32);
            }
            Setting::Backdrop(i) => {
                let i = i.min(backdrop::COUNT - 1);
                if i == backdrop::OWN && self.music.file.is_empty() {
                    // no picture yet: pick one first (it is chosen once a file comes back)
                    self.pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Background picture", "Ảnh nền cho island")));
                } else {
                    self.music.backdrop = i;
                    reg::set_dword(reg::SETTINGS, "Backdrop", i as u32);
                }
            }
            Setting::BackdropPick => self.pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Background picture", "Ảnh nền cho island"))),
            Setting::BackdropOwn(j) => {
                if let Some(file) = self.music.files.get(j).cloned() {
                    self.music.file = file;
                    self.music.backdrop = backdrop::OWN;
                    reg::set_string("BackdropFile", &self.music.file);
                    reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::OWN as u32);
                }
            }
            Setting::BackdropDel(j) => {
                let gone = self.music.files.get(j).cloned();
                self.music.files = backdrop::drop_own(j);
                // the one on the island now: the next kept picture, else the plain background
                if self.music.backdrop == backdrop::OWN && gone.as_deref() == Some(self.music.file.as_str()) {
                    match self.music.files.first().cloned() {
                        Some(f) => self.music.file = f,
                        None => {
                            self.music.file.clear();
                            self.music.backdrop = backdrop::NONE;
                            reg::set_dword(reg::SETTINGS, "Backdrop", backdrop::NONE as u32);
                        }
                    }
                    reg::set_string("BackdropFile", &self.music.file);
                }
            }
            Setting::MirrorBg(i) => {
                if i == camera_bg::PICTURE && camera_bg::file().is_empty() {
                    // no picture yet: pick one first (the mode is set once a file comes back)
                    self.mirror_pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Mirror background", "Ảnh nền cho gương")));
                } else {
                    camera_bg::set_mode(i);
                }
            }
            Setting::MirrorPick => self.mirror_pick_rx = Some(pick_picture(self.cap_hwnd().0 as isize, tr("Mirror background", "Ảnh nền cho gương"))),
            Setting::MirrorForget => {
                camera_bg::set_file("");
                // (blurred, not plain: in a call the room must not show all at once)
                camera_bg::set_mode(camera_bg::BLUR);
            }
            Setting::DragLock => {
                self.drag_lock = !self.drag_lock;
                reg::set_bool("DragLock", self.drag_lock);
            }
            Setting::Align(i) => self.align_to(i),
            Setting::Theme(i) => {
                if self.profiles.original.is_none() && extras::on(1) {reg::set_bool("TimedTheme", false);}
                if self.profiles.original.is_some(){theme::set_theme(i)}else{theme::save_theme(i)}
                self.last_key.clear();
            }
            Setting::Accent(i) => {
                theme::save_accent(i);
                self.last_key.clear();
            }
            Setting::Tone(i) => {
                theme::save_tone(i);
                self.last_key.clear();
            }
            Setting::Skin(i) => {
                theme::save_skin(i);
                self.last_key.clear();
            }
            Setting::Page(p) => {
                self.settings_page = p;
                // a page picked in the sidebar ends a search
                self.set_query.clear();
            }
            Setting::RecRegion(on) => {
                self.rec_prefs.region = on;
                record::save(&self.rec_prefs);
            }
            Setting::WShow(i) => {
                widgets::toggle_shown(i);
                self.w_page = widgets::shown_page(self.w_page);
            }
            Setting::WGal(i) if !widgets::pinnable(i) => {
                widgets::toggle_shown(i);
                self.w_page = widgets::shown_page(self.w_page);
            }
            Setting::WGal(i) => {
                // pinned on the chosen side already: off; else pinned there (as a number at first)
                let left = !self.w_right;
                let here = self.w_pins[i] != widgets::OFF && (widgets::left() & (1 << i) != 0) == left;
                if here {
                    self.w_pins[i] = widgets::OFF;
                } else {
                    if self.w_pins[i] == widgets::OFF {
                        self.w_pins[i] = widgets::NUMBER;
                    }
                    widgets::set_left(i, left);
                }
                widgets::save_pins(&self.w_pins);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::WSide(right) => self.w_right = right,
            Setting::WPinMode(i) => {
                self.w_pins[i] = if self.w_pins[i] == widgets::NUMBER { widgets::ICON } else { widgets::NUMBER };
                widgets::save_pins(&self.w_pins);
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::WTab => self.toggle_page(panel::T_WIDGET),
            Setting::WaterGoal(n) => {
                reg::set_string("WaterGoal", &n.clamp(1, widgets::WATER_MAX).to_string());
                self.w_pinned_at -= Duration::from_secs(1);
            }
            Setting::PingTarget(i) => reg::set_string("PingTarget", &i.to_string()),
            Setting::PingAlert(i) => reg::set_string("PingAlert", &ai::PING_ALERTS[i.min(ai::PING_ALERTS.len() - 1)].to_string()),
            Setting::WCity(slot, i) => {
                self.w_cities[slot.min(widgets::CLOCKS - 1)] = i.min(widgets::CITIES.len() - 1);
                widgets::save_cities(&self.w_cities);
            }
            Setting::TimerFocus(m) => {
                self.timer_len.0 = m.clamp(1, panel::TIMER_MAX);
                reg::set_string("TimerFocus", &self.timer_len.0.to_string());
            }
            Setting::TimerBreak(m) => {
                self.timer_len.1 = m.min(panel::TIMER_MAX);
                reg::set_string("TimerBreak", &self.timer_len.1.to_string());
            }
            Setting::ShutdownIn(m) => self.shutdown_in(m.min(24 * 60) as u32),
            Setting::RecFps(i) => {
                self.rec_prefs.fps = i;
                record::save(&self.rec_prefs);
            }
            Setting::RecWarn(m) => {
                self.rec_prefs.warn = m;
                record::save(&self.rec_prefs);
            }
            Setting::RecSys => {
                self.rec_prefs.sys = !self.rec_prefs.sys;
                record::save(&self.rec_prefs);
            }
            Setting::RecMic => {
                self.rec_prefs.mic = !self.rec_prefs.mic;
                record::save(&self.rec_prefs);
            }
            Setting::HoverMode(on) => {
                self.hover_mode = on;
                reg::set_bool("HoverMode", on);
            }
            Setting::SetSize(s) => setwin::set_size(s),
            Setting::SetBg(b) => {
                reg::set_bool("ShellGlass",b==2);
                setwin::set_bg(b.min(setwin::BG_GLASS));
                set_glass(b!=0);
                self.glass=None;
                self.dirty=true;
            }
            Setting::SetGlass(g) => { setwin::set_glass(g); self.dirty = true; }
            Setting::ConvFormat(i) | Setting::ConvSize(i) | Setting::ConvQuality(i) | Setting::ConvMedia(i) | Setting::ConvPdf(i) | Setting::ConvFit(i) | Setting::ConvImgFit(i) => {
                if let Some((_, o)) = self.conv.as_mut() {
                    match s {
                        Setting::ConvFormat(_) => o.format = i,
                        Setting::ConvSize(_) => o.size = i,
                        Setting::ConvMedia(_) => o.media = i,
                        Setting::ConvPdf(_) => o.pdf = i,
                        Setting::ConvFit(_) => o.fit = i,
                        Setting::ConvImgFit(_) => o.img_fit = i,
                        _ => (o.quality, o.img_fit) = (i, 0),
                    }
                }
            }
            Setting::Hotkey(slot) => self.edit_hotkey(slot),
            Setting::HotkeyRemove(slot) => {
                keys::unregister(self.hwnd, slot);
                keys::save_hotkey(slot, keys::Hotkey::OFF);
                self.hk_fail = None;
            }
            Setting::AutoRestart => {
                // the watcher exists from the start or not at all: start mig over the new way
                reg::set_bool("AutoRestart", !guard::enabled());
                if guard::restart(self.sw_hwnd.is_some().then_some(self.settings_page)) {
                    self.quit();
                }
            }
            Setting::Tips => tips::set(!tips::enabled()),
            Setting::AutoUpdate => update::set_auto(!update::auto_on()),
            Setting::DiskWarn => reg::set_bool("DiskWarn", !drives::warn_on()),
            Setting::RainWarn => reg::set_bool("RainWarn", !weather::rain_on()),
            Setting::ShelfRemind => shelf::set_remind(!shelf::remind_on()),
            Setting::FsWindowed | Setting::FsDynamic => {
                let windowed = matches!(s, Setting::FsWindowed);
                let on = if windowed { !fs_windowed() } else { !fs_dynamic() };
                if windowed { set_fs_windowed(on) } else { set_fs_dynamic(on) }
                // checked again at once: shown or hidden the new way
            }
            Setting::OcrGet => ocr::get_vietnamese(),
            Setting::Nap => reg::set_bool("Nap", !nap_on()),
            Setting::FsLineGame => {
                reg::set_bool("FsLineGame", !fs_line_game());
            }
            Setting::FsLine => {
                reg::set_bool("FsLine", !fs_line_on());
            }
            Setting::FsLineApp(i) => {
                if let Some((_, exe, _)) = fs_line_apps().get(i) {
                    fs_line_toggle(exe);
                }
            }
            Setting::VCam => {
                if camera::sharing() { camera::toggle_share(); }
                vcam::toggle();
            }
            Setting::RunAsAdmin => {
                // on: Windows asks (UAC), the elevated mig takes over; off: back to a normal app
                let restart = if admin::wanted() { admin::turn_off() } else { admin::turn_on() };
                if restart {
                    self.quit();
                } else if admin::wanted() != admin::elevated() {
                    self.show(Act::Info {
                        icon: '\u{E7EF}',
                        label: tr("Run as administrator", "Chạy bằng quyền admin").into(),
                        state: tr("Windows didn't allow it", "Windows không cho phép").into(),
                        on: false,
                    });
                }
            }
            Setting::GestureSet(g, i) => keys::set_action(g, i),
            Setting::PhoneAsk => remote::set_ask_first(!remote::ask_first()),
            Setting::ShowPowerMode => reg::set_bool("ShowPowerMode", !reg::get_bool("ShowPowerMode", true)),
            Setting::ControlsReset => {
                reg::set_bool("ShowPowerMode", true);
                self.ctrl_order = std::array::from_fn(|i| i as u8);
                self.ctrl_hidden = 0;
                keys::save_control_order(&self.ctrl_order);
                keys::save_control_hidden(0);
            }
        }
        self.dirty = true;
    }

    pub(super) fn tray_menu(&mut self) {
        use panel::Setting;
        let notif = self.notif_on.load(Ordering::Relaxed);
        let mons = monitors::list();
        let st = tray::MenuState { hidden: self.user_hidden, notif, autostart: reg::autostart(),
            taskbar: self.taskbar,
            capture: self.capture,
            monitors: monitors::menu_items(&mons),
            eye_style: eyes::style(),
            eye_color: eyes::color(),
            fs_apps: fs_menu_apps(&self.fs_show, &self.fs_seen).iter().map(|e| (exe_label(e), self.fs_show.contains(e))).collect(),
            fs_windowed: fs_windowed(),
            fs_dynamic: fs_dynamic(),
            glass: glass_on(),
            discord: discord::on(),
        };
        let fs_apps = fs_menu_apps(&self.fs_show, &self.fs_seen);
        match tray::menu(self.hwnd, &st) {
            cmd if (tray::CMD_FS_APP..tray::CMD_FS_APP + fs_apps.len()).contains(&cmd) => {
                let exe = &fs_apps[cmd - tray::CMD_FS_APP];
                if self.fs_show.contains(exe) {
                    self.fs_show.retain(|e| e != exe);
                } else {
                    self.fs_show.push(exe.clone());
                }
                reg::set_string("FsShowApps", &self.fs_show.join("\n"));
                // seen again at the next check: hidden or shown at once
            }
            tray::CMD_TOGGLE => self.user_hidden = !self.user_hidden,
            // always a way in, even when no click on the island opens it any more
            tray::CMD_SETTINGS => {
                self.open_settings(None);
            }
            tray::CMD_SEND => self.send_rx = Some(pick_files(self.cap_hwnd().0 as isize, tr("Files to send to the phone", "Chọn file gửi sang điện thoại"))),
            tray::CMD_NOTIF => self.apply_setting(Setting::Notif),
            tray::CMD_LANG_EN => self.apply_setting(Setting::Lang(false)),
            tray::CMD_LANG_VI => self.apply_setting(Setting::Lang(true)),
            tray::CMD_AUTOSTART => self.apply_setting(Setting::Autostart),
            tray::CMD_TASKBAR => self.apply_setting(Setting::Dock(!self.taskbar)),
            tray::CMD_CAPTURE => self.apply_setting(Setting::Capture),
            tray::CMD_FS_WINDOWED => self.apply_setting(Setting::FsWindowed),
            tray::CMD_FS_DYNAMIC => self.apply_setting(Setting::FsDynamic),
            tray::CMD_DISCORD => discord::set_on(!discord::on()),
            tray::CMD_GLASS => {
                set_glass(!glass_on());
                setwin::set_bg(if glass_on() { setwin::BG_GLASS } else { 0 });
                self.glass = None;
                self.dirty = true;
            }
            cmd if (tray::CMD_EYE_STYLE..tray::CMD_EYE_STYLE + eyes::STYLES).contains(&cmd) => {
                self.apply_setting(Setting::EyeStyle(cmd - tray::CMD_EYE_STYLE))
            }
            cmd if (tray::CMD_EYE_COLOR..=tray::CMD_EYE_COLOR + eyes::CUSTOM).contains(&cmd) => {
                self.apply_setting(Setting::EyeColor(cmd - tray::CMD_EYE_COLOR))
            }
            tray::CMD_QUIT => self.quit(),
            cmd if cmd >= tray::CMD_MON && cmd < tray::CMD_MON + mons.len() => {
                let m = &mons[cmd - tray::CMD_MON];
                // the primary is saved as 0 so the island follows it if the primary changes
                monitors::choose(if m.primary { 0 } else { m.num });
                self.open = false;
                self.place();
            }
            _ => {}
        }
        self.dirty = true;
    }
}
