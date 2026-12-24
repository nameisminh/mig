//! Small helpers of the island: keeping the computer awake, taking out a USB drive, the Wi-Fi's
//! QR code, a disk almost full, and cutting a video.

use super::*;

/// The computer kept awake: for so many minutes (0: until turned off), until when, and when the
/// button was last clicked.
#[derive(Clone, Copy)]
pub(super) struct Awake {
    mins: u32,
    until: Option<Instant>,
    clicked: Instant,
}

/// What a click on "Keep awake" goes on to, from `now` (minutes; None: off). Clicks one after
/// another go through the choices; a single one later turns it off.
fn next_awake(now: Option<u32>, again: bool) -> Option<u32> {
    match (now, again) {
        (None, _) => Some(30),
        (Some(30), true) => Some(60),
        (Some(60), true) => Some(120),
        (Some(120), true) => Some(0),
        _ => None,
    }
}

#[test]
fn keep_awake_goes_round() {
    let mut at = None;
    let seen: Vec<_> = (0..5).map(|_| { at = next_awake(at, true); at }).collect();
    assert_eq!(seen, [Some(30), Some(60), Some(120), Some(0), None]);
    assert_eq!(next_awake(Some(60), false), None);
    assert_eq!(next_awake(None, false), Some(30));
}

#[test]
fn a_double_click_never_empties_the_bin() {
    let low = drives::Low { letter: 'X', free: 1, total: 100, bin: 20_000_000 };
    let r = (0.0, 0.0, 460.0, 76.0);
    let find = |sure, id| disk_buttons(r, &low, sure).into_iter().find(|b| b.0 == id).unwrap().1;
    let (ask, delete) = (find(false, DISK_BIN), find(true, DISK_DELETE));
    assert!(ask.0 + ask.2 <= delete.0);
}

/// "30 min", "2 h", "Until turned off".
pub(super) fn awake_text(mins: u32) -> String {
    match mins {
        0 => tr("Until turned off", "Đến khi tắt").into(),
        m if m % 60 == 0 => format!("{} {}", m / 60, tr("h", "giờ")),
        m => format!("{m} {}", tr("min", "phút")),
    }
}

/// The buttons on the "disk almost full" card: what a click does (DISK_*), its place, its label.
pub(super) fn disk_buttons((x, y, w, h): (f32, f32, f32, f32), low: &drives::Low, sure: bool) -> Vec<(u8, (f32, f32, f32, f32), &'static str)> {
    let list: &[(u8, &str, f32)] = if sure {
        // (Keep lies where "Empty bin" was: a double click there must not delete)
        &[(DISK_KEEP, tr("Keep", "Thôi"), 72.0), (DISK_DELETE, tr("Delete", "Xoá hẳn"), 84.0)]
    } else if low.bin >= 10_000_000 {
        &[(DISK_BIN, tr("Empty bin", "Đổ rác"), 84.0), (DISK_MORE, tr("More…", "Dọn thêm"), 84.0)]
    } else {
        &[(DISK_MORE, tr("Clean up", "Dọn dẹp"), 84.0)]
    };
    let bh = 34.0;
    let mut bx = x + w - 16.0 - list.iter().map(|b| b.2).sum::<f32>() - 8.0 * (list.len() - 1) as f32;
    list.iter()
        .map(|&(id, label, bw)| {
            let r = (bx, y + (h - bh) / 2.0, bw, bh);
            bx += bw + 8.0;
            (id, r, label)
        })
        .collect()
}
/// empty the bin (asks first), Windows' own clean-up page, yes delete, no
pub(super) const DISK_BIN: u8 = 0;
pub(super) const DISK_MORE: u8 = 1;
pub(super) const DISK_DELETE: u8 = 2;
pub(super) const DISK_KEEP: u8 = 3;

/// The "Eject" button on the card of a USB drive just plugged in.
pub(super) fn eject_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    (x + w - 12.0 - 58.0, y + h / 2.0 - 13.0, 58.0, 26.0)
}

/// A reminder's buttons, and how many minutes "later" is.
pub(super) const REMIND_LATER: u8 = 0;
pub(super) const REMIND_DONE: u8 = 1;
pub(super) const REMIND_AGAIN: u64 = 10;

pub(super) fn remind_buttons((x, y, w, h): (f32, f32, f32, f32)) -> [(u8, (f32, f32, f32, f32)); 2] {
    let (bw, bh) = (98.0, 27.0);
    let (bx, top) = (x + w - 16.0 - bw, y + (h - 2.0 * bh - 6.0) / 2.0);
    [(REMIND_DONE, (bx, top, bw, bh)), (REMIND_LATER, (bx, top + bh + 6.0, bw, bh))]
}

/// The "Join" button on the card of an event with a meeting link.
pub(super) fn join_btn((x, y, w, h): (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let (bw, bh, pad) = if h >= 50.0 { (82.0, 34.0, 16.0) } else { (66.0, 24.0, 10.0) };
    (x + w - pad - bw, y + (h - bh) / 2.0, bw, bh)
}

/// The cutting card: the picture, the strip, Save and Cancel.
pub(super) struct TrimLayout {
    pub(super) shot: (f32, f32, f32, f32),
    pub(super) strip: (f32, f32, f32, f32),
    pub(super) buttons: [(bool, (f32, f32, f32, f32)); 2],
}

pub(super) fn trim_layout((x, y, w, _h): (f32, f32, f32, f32)) -> TrimLayout {
    let (sx, by, bh) = (x + w - 14.0 - 62.0, y + 27.0, 30.0);
    TrimLayout {
        shot: (x + 14.0, y + 12.0, CLIP_BOX.0, CLIP_BOX.1),
        strip: (x + 24.0, y + 84.0, w - 48.0, 36.0),
        buttons: [(false, (sx - 8.0 - 56.0, by, 56.0, bh)), (true, (sx, by, 62.0, bh))],
    }
}

impl App {
    /// The Keep awake button or hotkey.
    /// Rain, the sea… (0: silence).
    pub(super) fn set_noise(&mut self, kind: u8) {
        noise::set(kind);
        self.dirty = true;
        if !self.open {
            self.show(Act::Info { icon: IC_NOISE, label: tr("Background sound", "Tiếng nền").into(), state: noise::name(kind).into(), on: kind > 0 });
        }
    }

    pub(super) fn toggle_awake(&mut self) {
        let now = self.awake;
        let again = now.is_some_and(|a| a.clicked.elapsed() < Duration::from_secs(5));
        self.awake = next_awake(now.map(|a| a.mins), again).map(|mins| Awake {
            mins,
            until: (mins > 0).then(|| Instant::now() + Duration::from_secs(mins as u64 * 60)),
            clicked: Instant::now(),
        });
        self.hold_awake();
        self.dirty = true;
        if !self.open {
            let state = self.awake.map_or_else(|| tr("Off", "Đã tắt").to_string(), |a| awake_text(a.mins));
            self.show(Act::Info { icon: IC_AWAKE, label: tr("Keep awake", "Giữ máy không ngủ").into(), state, on: self.awake.is_some() });
        }
    }

    /// Ask Windows not to fall asleep (the screen may still go off), or let it again. It holds
    /// for this thread, which lives as long as mig.
    fn hold_awake(&self) {
        use windows::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        unsafe { SetThreadExecutionState(if self.awake.is_some() { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
    }

    /// Minutes the computer is still kept awake (0: until turned off); None: not kept.
    pub(super) fn awake_left(&self) -> Option<u32> {
        self.awake.map(|a| a.until.map_or(0, |t| (t.saturating_duration_since(Instant::now()).as_secs().div_ceil(60) as u32).max(1)))
    }

    /// (the self-check: as if the time chosen were over at `t`)
    pub(super) fn awake_until(&mut self, t: Instant) {
        if let Some(a) = &mut self.awake {
            a.until = Some(t);
        }
    }

    /// Pin the window last worked in above the others, or let it go.
    pub(super) fn toggle_on_top(&mut self) {
        let h = HWND(self.front as _);
        let (label, state, on) = match ontop::look(h) {
            None => (tr("Pin on top", "Ghim cửa sổ").to_string(), tr("Open a window first", "Chưa mở cửa sổ nào"), false),
            Some((title, _)) => match ontop::toggle(h) {
                Some(true) => (title, tr("Always on top", "Luôn ở trên cùng"), true),
                Some(false) => (title, tr("No longer on top", "Đã bỏ ghim"), true),
                None => (title, tr("Windows refused", "Windows không cho phép"), false),
            },
        };
        // (the pinned window came up over the island too)
        self.raise_over_taskbar();
        self.dirty = true;
        // the button itself shows it
        if !self.open || !on {
            self.open = false;
            self.show(Act::Info { icon: '\u{E718}', label, state: state.into(), on });
        }
    }

    pub(super) fn step_tools(&mut self) {
        if self.awake.and_then(|a| a.until).is_some_and(|t| Instant::now() >= t) {
            self.awake = None;
            self.hold_awake();
            self.dirty = true;
            self.show(Act::Info { icon: IC_AWAKE, label: tr("Keep awake", "Giữ máy không ngủ").into(), state: tr("Time's up", "Hết giờ").into(), on: false });
        }
        // the disks: every half hour, told while nothing else is going on
        if Instant::now() >= self.disk_after {
            self.disk_after = Instant::now() + Duration::from_secs(30 * 60);
            if drives::warn_on() {
                drives::look();
            }
        }
        if self.shown && self.act.is_none() && !self.open && drives::warn_on() && sys::idle_secs() < 60 {
            if let Some(low) = drives::take_low() {
                self.show(Act::Disk { low, sure: false });
                if matches!(self.act, Some((Act::Disk { .. }, _))) {
                    drives::mark(low.letter, ai::unix_now());
                }
            }
        }
        // rain on its way: once, not again for the same rain
        if self.shown && self.act.is_none() && !self.open && self.rain_after <= Instant::now() && sys::idle_secs() < 60 && weather::rain_on() {
            self.rain_after = Instant::now() + Duration::from_secs(60);
            let ahead = self.weather.lock().unwrap().as_ref().and_then(|w| w.rain_ahead(ai::unix_now()));
            if let Some((at, secs, chance)) = ahead.filter(|a| a.1 <= 90 * 60) {
                self.rain_after = Instant::now() + Duration::from_secs(6 * 3600);
                let when = if secs == 0 { tr("any moment", "lúc nào cũng có thể").to_string() } else { format!("{} {}", tr("around", "khoảng"), remind::hhmm(at)) };
                self.show(Act::Info { icon: IC_RAIN, label: tr("Rain soon", "Sắp mưa").into(), state: format!("{when} · {chance}%"), on: false });
                if let Some((Act::Info { .. }, until)) = self.act.as_mut() {
                    *until = Instant::now() + Duration::from_secs(6);
                }
            }
        }
        // the cutting card is gone, whatever took its place: let go of the video
        let trimming = matches!(self.act, Some((Act::Trim { .. }, _)));
        if self.trimming && !trimming {
            trim::close();
        }
        self.trimming = trimming;
    }

    /// A button on the "disk almost full" card (None: a click beside them).
    pub(super) fn disk_click(&mut self, b: Option<u8>) {
        let Some((Act::Disk { low, sure }, until)) = &mut self.act else { return };
        let letter = low.letter;
        match b {
            Some(DISK_BIN) => {
                // nothing is deleted before a second, plain yes
                *sure = true;
                *until = Instant::now() + Duration::from_secs(20);
                self.dirty = true;
                return;
            }
            Some(DISK_DELETE) if *sure => {
                self.act = None;
                self.show(Act::Info { icon: IC_BIN, label: tr("Recycle Bin", "Thùng rác").into(), state: tr("Emptying…", "Đang dọn…").into(), on: true });
                drives::empty_bin(letter);
                return;
            }
            Some(DISK_MORE) => controls::open_url("ms-settings:storagesense"),
            _ => {}
        }
        self.act = None;
    }

    // ------------------------------------------------------------ cutting a video

    pub(super) fn open_trim(&mut self, path: String) {
        self.open = false;
        self.act = None;
        self.show(Act::Trim { path: path.clone(), len: 0.0, ends: (0.0, 0.0), last: false, strip: vec![None; trim::STRIP], shot: None });
        if matches!(self.act, Some((Act::Trim { .. }, _))) {
            self.trimming = true;
            trim::open(path);
        }
    }

    pub(super) fn trim_len(&mut self, path: &str, secs: f32) {
        let Some((Act::Trim { path: p, len, ends, .. }, _)) = &mut self.act else { return };
        if p != path {
            return;
        }
        if secs <= 0.0 {
            self.act = None;
            self.show(Act::Info { icon: IC_CUT, label: tr("Cut the video", "Cắt video").into(), state: tr("Can't read it", "Không đọc được").into(), on: false });
            return;
        }
        (*len, *ends) = (secs, (0.0, secs));
        trim::want(0.0);
        self.dirty = true;
    }

    pub(super) fn trim_frame(&mut self, path: &str, slot: Option<usize>, px: Vec<u8>) {
        let Some((Act::Trim { path: p, strip, shot, .. }, _)) = &mut self.act else { return };
        if p == path {
            let at = match slot {
                Some(i) => strip.get_mut(i),
                None => Some(shot),
            };
            if let Some(at) = at {
                *at = Some(Px(Arc::new(px)));
            }
            self.dirty = true;
        }
    }

    /// The strip was pressed at `v` (0..1): the nearer end is taken hold of.
    pub(super) fn trim_grab(&mut self, v: f32) {
        if let Some((Act::Trim { len, ends, last, .. }, _)) = &mut self.act {
            let t = v * *len;
            // (both in one place: the side pressed on tells)
            *last = (t - ends.1).abs() < (t - ends.0).abs() || t > ends.1;
        }
    }

    /// The end held (or moved last) goes to `t` seconds.
    fn trim_to(&mut self, t: f32) {
        if let Some((Act::Trim { len, ends, last, .. }, until)) = &mut self.act {
            if *len <= 0.0 {
                return;
            }
            let to = trim::moved(*ends, *last, t, *len);
            if to != *ends {
                *ends = to;
                trim::want(if *last { to.1 } else { to.0 });
            }
            *until = Instant::now() + Duration::from_secs(TRIM_SECS);
            self.dirty = true;
        }
    }

    pub(super) fn trim_slide(&mut self, v: f32) {
        if let Some((Act::Trim { len, .. }, _)) = &self.act {
            self.trim_to(v * len);
        }
    }

    /// The wheel moves the end moved last by a tenth of a second (Shift: a whole one).
    pub(super) fn trim_wheel(&mut self, delta: i16) {
        if let Some((Act::Trim { ends, last, .. }, _)) = &self.act {
            let now = if *last { ends.1 } else { ends.0 };
            self.trim_to(now + delta as f32 / 120.0 * if sys::shift_down() { 1.0 } else { 0.1 });
        }
    }

    pub(super) fn trim_click(&mut self, save: bool) {
        let Some((Act::Trim { path, len, ends, .. }, _)) = &self.act else { return };
        let (path, len, (from, to)) = (path.clone(), *len, *ends);
        // nothing cut off yet: nothing to save
        if save && (len <= 0.0 || to - from >= len - 0.05) {
            return;
        }
        self.act = None;
        self.dirty = true;
        if save {
            self.show(Act::Info { icon: IC_CUT, label: tr("Cutting the video", "Đang cắt video").into(), state: tr("it tells you when done", "xong sẽ báo").into(), on: true });
            trim::save(path, from, to);
        }
    }

    /// A video just made: its tray card, and on the shelf for later.
    pub(super) fn video_card(&mut self, path: String, title: &'static str) {
        shelf::add(path.clone());
        let p = std::path::Path::new(&path);
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let size = std::fs::metadata(p).map_or(0, |m| m.len());
        let info = format!("{} · {}", panel::size_text(size), tr("drag it out to send", "kéo ra để gửi"));
        self.open = false;
        self.show(Act::Clip { path: path.clone(), title, name, info, thumb: None });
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

    // ------------------------------------------------------------ what the threads found

    pub(super) fn ejected(&mut self, name: String, ok: bool) {
        let (label, state) = if name.is_empty() {
            (tr("USB drive", "Ổ USB").into(), tr("None plugged in", "Chưa cắm ổ nào"))
        } else if ok {
            (name, tr("Safe to unplug", "Rút được rồi"))
        } else {
            (name, tr("In use, close its files", "Đang bận, đóng file trước"))
        };
        self.show(Act::Info { icon: IC_USB, label, state: state.into(), on: ok });
        if let (false, Some((Act::Info { .. }, until))) = (ok, self.act.as_mut()) {
            *until = Instant::now() + Duration::from_secs(5);
        }
        self.dirty = true;
    }

    /// Several USB drives: the search lists them to choose from.
    pub(super) fn pick_usb(&mut self) {
        self.open = true;
        self.act = None;
        self.tab = panel::T_ASK;
        self.desk.switch(0);
        self.ask_answer.clear();
        self.ask_text = tr("eject", "rút").into();
        self.ask_focus_on();
        self.dirty = true;
    }

    pub(super) fn wifi_code(&mut self, r: Result<wifi::Net, &'static str>) {
        match r {
            Ok(n) => {
                self.act = None;
                self.open = true;
                self.close_peek();
                self.qr_sheet(&n.name);
                self.peek_qr = Some(remote::qr(&n.code));
                self.peek_fixed = Some(n.name);
            }
            Err(why) => {
                self.open = false;
                self.show(Act::Info { icon: IC_QR, label: tr("Wi-Fi QR code", "Mã QR Wi-Fi").into(), state: why.into(), on: false });
                if let Some((Act::Info { .. }, until)) = self.act.as_mut() {
                    *until = Instant::now() + Duration::from_secs(5);
                }
            }
        }
        self.dirty = true;
    }

    /// Debug: env ISLAND_CARD=usb|usbbusy|disk|bin|full|trim=<video> (with made-up values) shows that card once.
    pub(super) fn debug_card(&mut self) {
        thread_local!(static CARD: std::cell::Cell<Option<String>> = std::cell::Cell::new(std::env::var("ISLAND_CARD").ok()));
        if self.start.elapsed() < Duration::from_millis(1500) {
            return;
        }
        let Some(card) = CARD.with(|c| c.take()) else { return };
        // ('X': its buttons, clicked in a test, must find no real drive)
        let low = drives::Low { letter: 'X', free: 8_200_000_000, total: 255_000_000_000, bin: if card == "full" { 0 } else { 3_100_000_000 } };
        match card.as_str() {
            "usb" => self.show(Act::Device { usb: true, name: "KINGSTON (E:)".into(), state: tr("Plugged in", "Đã cắm").into(), on: true, eject: Some('?') }),
            c if c.starts_with("trim=") => return self.open_trim(c[5..].into()),
            "usbbusy" => self.ejected("KINGSTON (E:)".into(), false),
            _ => self.show(Act::Disk { low, sure: card == "bin" }),
        }
        if let Some((_, until)) = self.act.as_mut() {
            *until = Instant::now() + Duration::from_secs(60);
        }
    }
}
