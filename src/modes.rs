//! What the user is doing, told from the app in front: playing a game, working, watching a film.
//! In each the island can calm down by itself (no wave, effects or spinning disc) and keep
//! notifications to its history. Off until switched on (Settings → General).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use crate::i18n::tr;
use crate::reg;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Normal,
    Game,
    Work,
    Film,
}
pub const MODES: [Mode; 3] = [Mode::Game, Mode::Work, Mode::Film];

const ON: &str = "SmartModes";
/// a bit per mode of MODES
const CALM: &str = "SmartCalm";
const QUIET: &str = "SmartQuiet";
/// Another app must stay in front this long before a mode is left, or work begins: a glance
/// elsewhere changes nothing.
const SETTLE: Duration = Duration::from_secs(3);

static NOW: AtomicU8 = AtomicU8::new(0);
static CALM_NOW: AtomicBool = AtomicBool::new(false);
static QUIET_NOW: AtomicBool = AtomicBool::new(false);
static NEXT: Mutex<Option<(Mode, Instant)>> = Mutex::new(None);

pub fn on() -> bool {
    reg::get_bool(ON, false)
}

pub fn now() -> Mode {
    [Mode::Normal, Mode::Game, Mode::Work, Mode::Film][NOW.load(Ordering::Relaxed) as usize & 3]
}

pub fn name(m: Mode) -> &'static str {
    match m {
        Mode::Normal => tr("Normal", "Bình thường"),
        Mode::Game => tr("Gaming", "Chơi game"),
        Mode::Work => tr("Working", "Làm việc"),
        Mode::Film => tr("Watching", "Xem phim"),
    }
}

/// No wave, effects or spinning disc now.
pub fn calm() -> bool {
    CALM_NOW.load(Ordering::Relaxed)
}
/// Notifications go to the history without a card now.
pub fn quiet() -> bool {
    QUIET_NOW.load(Ordering::Relaxed)
}

fn bits(quiet: bool) -> u32 {
    // a game and a film: calm and quiet; work: calm, but a message may matter
    reg::get_dword(reg::SETTINGS, if quiet { QUIET } else { CALM }).unwrap_or(if quiet { 0b101 } else { 0b111 })
}
pub fn has(i: usize, quiet: bool) -> bool {
    bits(quiet) & (1 << i) != 0
}

pub fn toggle(i: usize, quiet: bool) {
    reg::set_dword(reg::SETTINGS, if quiet { QUIET } else { CALM }, bits(quiet) ^ (1 << i));
    apply();
}
pub fn toggle_on() {
    reg::set_bool(ON, !on());
    apply();
}

fn apply() {
    let i = MODES.iter().position(|m| on() && *m == now());
    CALM_NOW.store(i.is_some_and(|i| has(i, false)), Ordering::Relaxed);
    QUIET_NOW.store(i.is_some_and(|i| has(i, true)), Ordering::Relaxed);
}

/// The app in front (its path, lower case) and what is known of it, a few times a second. True
/// when the mode changed.
pub fn seen(exe: &str, game: bool, film: bool) -> bool {
    // mig itself, or nothing in front (between two windows): as before
    if exe.is_empty() || exe.ends_with("\\mig.exe") {
        return false;
    }
    let to = tell(exe, game, film);
    let mut next = NEXT.lock().unwrap();
    if to == now() {
        *next = None;
        return false;
    }
    let since = match *next {
        Some((m, at)) if m == to => at,
        _ => next.insert((to, Instant::now())).1,
    };
    if !matches!(to, Mode::Game | Mode::Film) && since.elapsed() < SETTLE {
        return false;
    }
    *next = None;
    NOW.store(to as u8, Ordering::Relaxed);
    apply();
    true
}

fn tell(exe: &str, game: bool, film: bool) -> Mode {
    const WORK: [&str; 44] = [
        "winword", "excel", "powerpnt", "outlook", "onenote", "msaccess", "mspub", "visio", "winproj", "wps", "et", "wpp", "soffice", "swriter", "scalc",
        "code", "cursor", "devenv", "idea64", "pycharm64", "webstorm64", "clion64", "rider64", "rustrover64", "phpstorm64", "goland64", "studio64", "sublime_text", "notepad++",
        "notion", "obsidian", "figma", "photoshop", "illustrator", "indesign", "afterfx", "adobe premiere pro", "acrobat", "foxitpdfreader", "acad", "blender", "teams", "ms-teams", "slack",
    ];
    let file = exe.rsplit(['\\', '/']).next().unwrap_or("");
    let file = file.strip_suffix(".exe").unwrap_or(file);
    if game {
        Mode::Game
    } else if film {
        Mode::Film
    } else if WORK.contains(&file) {
        Mode::Work
    } else {
        Mode::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_mode() {
        assert_eq!(tell(r"c:\office\winword.exe", false, false), Mode::Work);
        assert_eq!(tell(r"c:\poe\pathofexile.exe", true, false), Mode::Game);
        assert_eq!(tell(r"c:\chrome.exe", false, true), Mode::Film);
        assert_eq!(tell(r"c:\chrome.exe", false, false), Mode::Normal);
    }

    #[test]
    fn a_glance_elsewhere_changes_nothing() {
        // a film at once; leaving it takes a while
        assert!(seen(r"c:\vlc.exe", false, true));
        assert_eq!(now(), Mode::Film);
        assert!(!seen(r"c:\explorer.exe", false, false));
        assert!(!seen("", false, false) && !seen(r"c:\x\mig.exe", false, false));
        assert_eq!(now(), Mode::Film);
        // back to it: the wait starts over
        assert!(!seen(r"c:\vlc.exe", false, true));
        assert!(NEXT.lock().unwrap().is_none());
        *NEXT.lock().unwrap() = Some((Mode::Normal, Instant::now() - SETTLE));
        assert!(seen(r"c:\explorer.exe", false, false));
        assert_eq!(now(), Mode::Normal);
    }
}
