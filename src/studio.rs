use crate::{App, eyes, fx, reg, theme};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    time::Instant,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Pin(usize),
    Mode(u32),
    Save(u8),
    Recall(u8),
    Vinyl,
    Slide,
    Share(bool),
    History,
    Clear,
    Profile(bool),
    /// the modes (modes.rs): on or off; calm, quiet in one of them
    Modes,
    ModeCalm(u8),
    ModeQuiet(u8),
    /// sys::SAVER
    Saver(u8),
}
/// A notification kept for the Today page and Settings (only while mig runs).
pub struct Note {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
    pub icon: Option<std::sync::Arc<Vec<u8>>>,
    /// opens its app; empty: nothing to open (it came from the phone)
    pub aumid: String,
    /// when it came (Unix s)
    pub at: i64,
}

/// Keep a notification: the newest first, 30 at most.
pub fn remember(app: &str, title: &str, body: &str, icon: Option<std::sync::Arc<Vec<u8>>>, aumid: &str) {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
    let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    HISTORY.with_borrow_mut(|q| {
        q.push_front(Note { id, app: app.into(), title: title.into(), body: body.chars().take(512).collect(), icon, aumid: aumid.into(), at: crate::ai::unix_now() });
        q.truncate(30);
    });
}

#[test]
fn keeps_the_last_thirty_notifications() {
    for i in 0..32 {
        remember("App", &i.to_string(), &"x".repeat(600), None, "");
    }
    HISTORY.with_borrow(|q| {
        assert_eq!((q.len(), q[0].title.as_str(), q[29].title.as_str()), (30, "31", "2"));
        assert_eq!(q[0].body.len(), 512);
        assert!(q[0].id > q[1].id);
    });
}

thread_local! {
 pub static POINT: Cell<Option<(f32,f32)>> = Cell::new(None);
 pub static ANGLE: Cell<f32> = Cell::new(0.);
 pub static CLOCK: Cell<f32> = Cell::new(0.);
 pub static ACC: Cell<[u8;3]> = Cell::new(crate::ACCENT);
 pub static HISTORY: RefCell<VecDeque<Note>> = RefCell::new(VecDeque::new());
 pub static EXPAND: Cell<bool> = Cell::new(false);
 pub static APP: RefCell<String> = RefCell::new(String::new());
}
pub fn get(k: &str) -> u32 {
    reg::get_dword(reg::SETTINGS, k).unwrap_or(0)
}
const SIDES: [(&str, &str); 2] = [("EyeLeft", "ShapeLeft"), ("EyeRight", "ShapeRight")];
pub fn side(i: usize, style: usize, rgb: [u8; 3]) -> (usize, [u8; 3], [u8; 4]) {
    let (k, s) = SIDES[i];
    let [id, r, g, b] = get(k).to_be_bytes();
    let (style, mut rgb, shape) = if (1..=eyes::STYLES as u8).contains(&id) {
        ((id - 1) as usize, [r, g, b], get(s).to_be_bytes())
    } else {
        (style, rgb, eyes::shape())
    };
    match get("EyeMode") {
        1 => {
            let to = theme::hsv(0.92, 0.62, 1.0);
            let t = if i == 0 { 0.15 } else { 0.8 };
            rgb = std::array::from_fn(|j| (rgb[j] as f32 * (1. - t) + to[j] as f32 * t) as u8);
        }
        2 => rgb = theme::hsv(CLOCK.get() / 12. + i as f32 * 0.12, 0.68, 1.),
        3 => rgb = ACC.get(),
        _ => {}
    }
    (style, rgb, shape)
}
const EYES: &[(&str, u32)] = &[
    ("EyeKind", 0),
    ("EyeColor", 0),
    ("EyeShape", u32::from_be_bytes([55, 70, 40, 50])),
    ("EyeCustomRGB", 0xA88AFF),
    ("EyeBounce", 1),
    ("EyeBlinkSpeed", 1),
    ("EyeBlinkOften", 1),
    ("EyeFollow", 1),
    ("EyeMode", 0),
    ("EyeLeft", 0),
    ("ShapeLeft", 0),
    ("EyeRight", 0),
    ("ShapeRight", 0),
];
const LOOK: &[(&str, u32)] = &[
    ("Theme", 0),
    ("AccentColor", 0),
    ("BgTone", 0),
    ("CustomHueL", 620),
    ("CustomHueR", 880),
    ("CustomShade", 250),
    ("Skin", 0),
    ("MusicFx", 0),
    ("FxColor", 0),
    ("LiquidLevel", 2),
    ("Vinyl", 0),
    ("Slide", 1),
];
fn encode(full: bool) -> String {
    let mut out = String::from("mig-look-v1\n");
    for &(key, d) in EYES.iter().chain(if full { LOOK } else { &[] }) {
        out.push_str(&format!(
            "{key}={}\n",
            reg::get_dword(reg::SETTINGS, key).unwrap_or(d)
        ));
    }
    out
}
fn decode(s: &str, full: bool) -> Option<Vec<(&'static str, u32)>> {
    let mut lines = s.lines();
    if lines.next()? != "mig-look-v1" {
        return None;
    }
    let mut out = vec![];
    for &(key, _) in EYES.iter().chain(if full { LOOK } else { &[] }) {
        let (k, v) = lines.next()?.split_once('=')?;
        if k != key {
            return None;
        }
        let n = v.parse::<u32>().ok()?;
        let valid = match k {
            "EyeKind" => n < eyes::STYLES as u32,
            "EyeColor" => n <= eyes::CUSTOM as u32,
            "EyeMode" | "EyeBlinkOften" => n <= 3,
            "EyeBlinkSpeed" | "EyeFollow" => n <= 2,
            "AccentColor" => n < theme::ACCENTS.len() as u32,
            "BgTone" => n < theme::TONES.len() as u32,
            "CustomHueL" | "CustomHueR" | "CustomShade" => n <= 1000,
            "Theme" => n < theme::THEME_COUNT as u32,
            "Skin" => n < theme::SKINS as u32,
            "MusicFx" => n < fx::COUNT as u32,
            "LiquidLevel" => n < crate::wave::LEVELS as u32,
            "EyeLeft" | "EyeRight" => n >> 24 <= eyes::STYLES as u32,
            "EyeShape" | "ShapeLeft" | "ShapeRight" | "EyeCustomRGB" => true,
            _ => n <= 1,
        };
        if !valid {
            return None;
        }
        out.push((key, n));
    }
    lines.next().is_none().then_some(out)
}
pub fn file(path: &std::path::Path, save: bool) -> std::io::Result<usize> {
    if save {
        std::fs::write(path, encode(true))?;
        return Ok(0);
    }
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(path)?
        .take(4097)
        .read_to_string(&mut s)?;
    let pairs = decode(&s, true).ok_or(std::io::ErrorKind::InvalidData)?;
    reg::set_numbers(&pairs);
    Ok(pairs.len())
}
#[derive(Default)]
pub struct Profiles {
    checked: Option<Instant>,
    pub original: Option<(usize, f32, usize)>,
    baseline: Option<(usize, f32, usize)>,
    pub touch: Option<f32>,
}
pub fn profile_key(app: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    app.hash(&mut hash);
    format!("LookApp{:x}", hash.finish())
}
impl App {
    pub fn check_profile(&mut self) {
        if self
            .profiles
            .checked
            .is_some_and(|t| t.elapsed().as_millis() < 500)
            || self.moving.is_some() || self.home_layout.edit.is_some()
        {
            return;
        }
        self.profiles.checked = Some(Instant::now());
        // Opening settings via the system tray must keep the last real app selected.
        let mut class = [0u16; 128];
        let n = unsafe { crate::GetClassNameW(crate::GetForegroundWindow(), &mut class) } as usize;
        if matches!(
            String::from_utf16_lossy(&class[..n]).as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "NotifyIconOverflowWindow"
                | "TopLevelWindowForOverflowXamlIsland"
                | "#32768"
        ) {
            return;
        }
        let Some(exe) = crate::foreground_exe() else {
            return;
        };
        if exe.ends_with("\\mig.exe") || APP.with_borrow(|x| *x == exe) {
            return;
        }
        APP.with_borrow_mut(|x| *x = exe.clone());
        let current = reg::get_string(&profile_key(&exe)).unwrap_or_default();
        let mut next = self.profiles.original.take();
        self.profiles.baseline = next.or(Some((theme::theme(), self.offset_x, self.music.fx)));
        let parts: Vec<_> = current
            .split(',')
            .filter_map(|x| x.parse::<i32>().ok())
            .collect();
        if let [t, x, f] = parts[..] {
            self.profiles.original =
                Some(next.unwrap_or((theme::theme(), self.offset_x, self.music.fx)));
            next = Some((t as usize, x as f32, (f as usize).min(fx::COUNT - 1)));
        }
        let key = format!("{}Tiles", profile_key(&exe));
        let key = if self.profiles.original.is_some() && reg::get_string(&key).is_some_and(|s| !s.is_empty()) {
            key
        } else { "HomeSlots".into() };
        if self.home_layout.key != key {
            self.home_layout = crate::panel::home::Layout::load(key);
            self.dirty = true;
        }
        if let Some((t, x, f)) = next {
            theme::set_theme(t);
            self.offset_x = x;
            self.music.fx = f;
            self.place();
            self.dirty = true;
        }
    }
    pub fn studio(&mut self, action: Action) {
        use Action::*;
        match action {
            Pin(i) if i < 2 => {
                let [r, g, b] = eyes::rgb(eyes::color());
                let (k, s) = SIDES[i];
                reg::set_numbers(&[
                    (k, u32::from_be_bytes([eyes::style() as u8 + 1, r, g, b])),
                    (s, u32::from_be_bytes(eyes::shape())),
                ]);
            }
            Pin(_) => reg::set_numbers(&[("EyeLeft", 0), ("EyeRight", 0)]),
            Mode(n) => reg::set_dword(reg::SETTINGS, "EyeMode", n),
            Save(i) => reg::set_string(&format!("EyeSlot{i}"), &encode(false)),
            Recall(i) => {
                if let Some(v) =
                    reg::get_string(&format!("EyeSlot{i}")).and_then(|s| decode(&s, false))
                {
                    reg::set_numbers(&v);
                    eyes::load();
                    self.blink_at = Instant::now() + eyes::blink_gap(7);
                }
            }
            Modes => crate::modes::toggle_on(),
            ModeCalm(i) => crate::modes::toggle(i as usize, false),
            ModeQuiet(i) => crate::modes::toggle(i as usize, true),
            Saver(n) => reg::set_dword(reg::SETTINGS, crate::sys::SAVER, n as u32),
            Vinyl => reg::set_bool("Vinyl", !reg::get_bool("Vinyl", false)),
            Slide => reg::set_bool("Slide", !reg::get_bool("Slide", true)),
            Share(save) => crate::settings_file(self.cap_hwnd().0 as isize, save, true),
            History => EXPAND.set(!EXPAND.get()),
            Clear => HISTORY.with_borrow_mut(|q| q.clear()),
            Profile(on) => APP.with_borrow(|exe| {
                if !exe.is_empty() {
                    let val = if on {
                        format!(
                            "{},{},{}",
                            theme::theme(),
                            self.offset_x.round() as i32,
                            self.music.fx
                        )
                    } else {
                        String::new()
                    };
                    reg::set_string(&profile_key(exe), &val);
                    let key = format!("{}Tiles", profile_key(exe));
                    if on {
                        self.home_layout.key = key;
                        self.home_layout.save();
                    } else {
                        reg::set_string(&key, "");
                        self.home_layout = crate::panel::home::Layout::load("HomeSlots".into());
                    }
                    if on {
                        self.profiles.original = self.profiles.baseline;
                        if let Some((t, x, f)) = self.profiles.original {
                            reg::set_numbers(&[
                                ("Theme", t as u32),
                                (self.offset_key(), x.round() as i32 as u32),
                                ("MusicFx", f as u32),
                            ]);
                        }
                    }
                    if !on {
                        if let Some((t, x, f)) = self.profiles.original.take() {
                            theme::set_theme(t);
                            self.offset_x = x;
                            self.music.fx = f;
                            self.place();
                        }
                    }
                }
            }),
        }
        self.last_key.clear();
        self.dirty = true;
    }
}
#[test]
fn appearance_only() {
    let s = encode(true);
    assert!(decode(&s, true).is_some());
    assert!(decode(&(s.clone() + "Run=1\n"), true).is_none());
    assert!(decode(&s.replace("EyeKind=", "EyeKind=999"), true).is_none());
    assert!(decode(&encode(false), false).is_some());
}
