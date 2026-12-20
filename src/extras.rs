use super::*;

const KEYS: [&str; 6] = [
    "SharingPrivacy",
    "TimedTheme",
    "SpecialGreeting",
    "IdleEco",
    "PhoneLowAlert",
    "HideDuringSharing",
];
pub fn on(id: u8) -> bool {
    reg::get_bool(KEYS[id as usize], matches!(id, 4 | 5))
}
pub fn private() -> bool {
    on(0)
}
static SHARING: AtomicBool = AtomicBool::new(false);
pub fn hide_notifications() -> bool {
    private() || (on(5) && (SHARING.load(Ordering::Relaxed) || record::since().is_some()))
}
fn sharing_title(s: &str) -> bool {
    let title = s.to_lowercase();
    [
        "you are sharing your screen",
        "you're sharing your screen",
        "is sharing your screen",
        "you're presenting",
        "bạn đang chia sẻ màn hình",
        "đang chia sẻ màn hình của bạn",
        "bạn đang trình bày",
    ]
    .iter()
    .any(|p| title.contains(p))
}
pub fn watch_sharing() {
    std::thread::spawn(|| {
        use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, SHQueryUserNotificationState};
        loop {
            let active = on(5)
                && (record::since().is_some()
                    || unsafe { SHQueryUserNotificationState() }
                        .is_ok_and(|s| s == QUNS_PRESENTATION_MODE)
                    || sys::window_titles().iter().any(|s| sharing_title(s)));
            if SHARING.swap(active, Ordering::Relaxed) != active {
                events::emit(Event::Sharing)
            }
            std::thread::sleep(Duration::from_secs(if active { 1 } else { 2 }));
        }
    });
}
static SPEED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
static RADIUS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn load_motion() {
    for (key, cell, default) in [("MotionSpeed", &SPEED, 1), ("PanelCorners", &RADIUS, 0)] {
        cell.store(
            reg::get_dword(reg::SETTINGS, key).unwrap_or(default).min(2) as usize,
            Ordering::Relaxed,
        );
    }
}
pub fn speed() -> f32 {
    [0.75, 1., 1.35][SPEED.load(Ordering::Relaxed)]
}
pub fn radius(base: f32) -> f32 {
    [base, 12., 34.][RADIUS.load(Ordering::Relaxed)]
}
pub fn eco() -> bool {
    on(3)
}

#[derive(Default)]
pub struct State {
    last: Option<Instant>,
    low: bool,
    idle: Option<Instant>,
    trimmed: bool,
}

fn occasion((y, m, d): calendar::Date, note: &str) -> Option<&'static str> {
    let note = note.to_lowercase();
    if note.contains("sinh nhật") || note.contains("birthday") {
        return Some(tr("happy birthday", "mừng sinh nhật"));
    }
    match (m, d) {
        (12, 24 | 25) => Some(tr("merry christmas", "giáng sinh vui vẻ")),
        (1, 1) => Some(tr("happy new year", "chúc mừng năm mới")),
        _ if matches!(
            lunar::to_lunar(d.into(), m.into(), y.into()),
            (1..=3, 1, _, false)
        ) =>
        {
            Some(tr("happy lunar new year", "chúc mừng năm mới"))
        }
        _ => None,
    }
}
pub fn greeting() -> Option<&'static str> {
    if !on(2) {
        return None;
    }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let date = (t.wYear, t.wMonth, t.wDay);
    occasion(date, &calendar::note(date))
}

fn timed(hour: u16) -> usize {
    if (7..19).contains(&hour) { 5 } else { 0 }
}
impl App {
    pub(super) fn hide_sensitive(&mut self) {
        if self.reply.is_some() {
            self.ask_blur();
        }
        if matches!(self.act, Some((Act::Notif { .. }, _))) {
            self.act = None;
        }
        if matches!(self.act_draw, Some(Act::Notif { .. })) {
            self.act_draw = None;
        }
        self.dirty = true;
    }
    pub(super) fn extra(&mut self, id: u8) {
        match id {
            10 | 11 => {
                let (key, cell) = if id == 10 {
                    ("PanelCorners", &RADIUS)
                } else {
                    ("MotionSpeed", &SPEED)
                };
                let value = (cell.load(Ordering::Relaxed) + 1) % 3;
                cell.store(value, Ordering::Relaxed);
                reg::set_dword(reg::SETTINGS, key, value as u32);
            }
            12 => {
                reg::set_bool(KEYS[5], !on(5));
                if hide_notifications() {
                    self.hide_sensitive();
                }
            }
            0..=4 => {
                let value = !on(id);
                reg::set_bool(KEYS[id as usize], value);
                if id == 0 {
                    set_capture(self.hwnd, self.capture && !self.mirror_private);
                    if value {
                        self.hide_sensitive();
                        remote::clear_clip();
                    }
                }
                if id == 1 && !value && self.profiles.original.is_none() {
                    theme::load()
                }
                self.extras.last = None;
            }
            5 => {
                let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
                let path = reg::settings_path().with_file_name(format!(
                    "mig-{:04}{:02}{:02}-{:02}{:02}{:02}-{}.txt",
                    t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
                ));
                let report = format!(
                    "mig {}\nDPI {:.0}%\nTaskbar {}\nAuto update {}\nReduced motion {}\nPower saving {}\nPrivacy {}\n",
                    env!("CARGO_PKG_VERSION"),
                    self.canvas.scale * 100.,
                    self.taskbar,
                    update::auto_on(),
                    sys::reduce_motion(),
                    sys::power_saving(),
                    private()
                );
                use std::io::Write;
                if std::fs::File::create_new(&path)
                    .and_then(|mut f| f.write_all(report.as_bytes()))
                    .is_ok()
                {
                    controls::open_url(&path.to_string_lossy());
                } else {
                    self.show(Act::Info {
                        icon: '!',
                        label: "mig".into(),
                        state: tr("Save failed", "Không lưu được").into(),
                        on: false,
                    });
                }
            }
            6 => remote::ring(),
            7 => remote::stop(),
            8 => remote::new_key(),
            9 => reg::set_bool("HideTransfers", !reg::get_bool("HideTransfers", false)),
            // the tab bar's colors (Settings → Look)
            _ if crate::panel::tab_color_click(id) => {}
            _ => return,
        }
        self.last_key.clear();
        self.dirty = true;
    }
    pub(super) fn step_extras(&mut self) {
        if self.open || self.sw.is_some() {
            self.extras.idle = None;
            self.extras.trimmed = false;
        }
        if self
            .extras
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_secs(3))
        {
            return;
        }
        self.extras.last = Some(Instant::now());
        if eco()
            && !self.open
            && self.sw.is_none()
            && !self.extras.trimmed
            && self
                .extras
                .idle
                .get_or_insert_with(Instant::now)
                .elapsed()
                .as_secs()
                >= 60
        {
            self.canvas.trim_idle();
            self.extras.trimmed = true;
        }
        if on(1) && self.profiles.original.is_none() {
            let i =
                timed(unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }.wHour);
            if theme::theme() != i {
                theme::set_theme(i);
                self.last_key.clear();
                self.dirty = true;
                if let Some(sw) = self.sw.as_mut() {
                    sw.dirty = true;
                }
            }
        }
        match remote::battery() {
            Some(n @ 0..=20) if on(4) && !self.extras.low && !private() => {
                self.extras.low = true;
                self.show(Act::Info {
                    icon: '\u{E850}',
                    label: tr("Phone battery low", "Pin điện thoại yếu").into(),
                    state: format!("{n}%"),
                    on: false,
                });
            }
            None | Some(25..) => self.extras.low = false,
            _ => {}
        }
    }
}

#[test]
fn schedule_and_occasions() {
    assert_eq!([6, 7, 18, 19].map(timed), [0, 5, 5, 0]);
    assert!(occasion((2026, 2, 17), "").is_some());
    assert!(occasion((2026, 12, 24), "").is_some());
    assert!(occasion((2026, 6, 10), "Sinh nhật").is_some());
    assert!(occasion((2026, 6, 10), "").is_none());
}

#[test]
fn share_indicators() {
    assert!(sharing_title("Zoom • You are sharing your screen"));
    assert!(sharing_title("Bạn đang trình bày"));
    assert!(!sharing_title("Zoom Meeting"));
}
