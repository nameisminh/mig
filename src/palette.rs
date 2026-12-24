//! What the search box lists as one types: apps, mig's own actions and pages, settings and files
//! by name. ↑ ↓ choose, Enter runs. File names come from the user's own folders, read on a thread
//! when the search opens and dropped when it closes; they never leave the computer.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::i18n::tr;
use crate::panel::{SETTINGS_INDEX, find_settings, fold, settings_page_name};

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// one of actions::find's
    App(usize),
    /// a slot of keys::SHORTCUTS
    Action(usize),
    Page(u8),
    /// a line of SETTINGS_INDEX
    Setting(usize),
    File(String),
    /// a kept text, by name (snippets)
    Snippet(String),
    /// take this USB drive out
    Eject(char),
    /// the reminder this line asks for (say_when)
    Remind(String),
}

#[derive(Clone, Debug)]
pub struct Row {
    pub what: Do,
    pub title: String,
    /// what it is, or where
    pub note: String,
    /// Enter runs it without choosing it first: the name begins with what is typed
    sure: bool,
}

/// The most rows listed.
pub const ROWS: usize = 7;
const MAX_FILES: usize = 30_000;
/// Folders below each of the user's own, at most.
const DEPTH: usize = 5;

struct File {
    /// the name, folded, to search in
    name: String,
    path: String,
}

static FILES: Mutex<Option<Arc<Vec<File>>>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);
static OPEN: AtomicBool = AtomicBool::new(false);
/// goes up when there is more to search in
static GEN: AtomicU32 = AtomicU32::new(0);

struct State {
    q: String,
    generation: u32,
    rows: Arc<Vec<Row>>,
    chosen: Option<usize>,
}
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// The search is on screen or not (asked every tick).
pub fn set_open(on: bool) {
    if OPEN.swap(on, Ordering::Relaxed) == on {
        return;
    }
    if on {
        // (read ahead: they are listed by name)
        crate::drives::usb();
    }
    if !on {
        *FILES.lock().unwrap() = None;
        *STATE.lock().unwrap() = None;
    }
}

/// Read the file names, once per opening.
fn read_files() {
    if FILES.lock().unwrap().is_some() || !OPEN.load(Ordering::Relaxed) || READING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        let found = walk(roots(), MAX_FILES, || OPEN.load(Ordering::Relaxed));
        if OPEN.load(Ordering::Relaxed) {
            *FILES.lock().unwrap() = Some(Arc::new(found));
            GEN.fetch_add(1, Ordering::Relaxed);
        }
        READING.store(false, Ordering::Release);
        crate::events::emit(crate::events::Event::Redraw);
    });
}

fn roots() -> Vec<PathBuf> {
    use windows::Win32::UI::Shell::*;
    [FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Pictures, FOLDERID_Videos, FOLDERID_Music]
        .iter()
        .filter_map(|id| unsafe {
            let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
            s.map(PathBuf::from)
        })
        .collect()
}

/// The files below `roots`, the nearest first. Programs and scripts are left out: a slip of the
/// finger must not run one.
fn walk(roots: Vec<PathBuf>, most: usize, go_on: impl Fn() -> bool) -> Vec<File> {
    use std::os::windows::fs::MetadataExt;
    const RUNS: [&str; 23] = ["url", "pif", "cpl", "msc", "vbe", "wsh", "jar", "py", "pyw", "exe", "msi", "bat", "cmd", "com", "scr", "ps1", "vbs", "js", "jse", "wsf", "hta", "reg", "lnk"];
    let mut out = Vec::new();
    let mut todo: VecDeque<(PathBuf, usize)> = roots.into_iter().map(|r| (r, 0)).collect();
    while let Some((dir, depth)) = todo.pop_front() {
        if !go_on() {
            break;
        }
        let Ok(list) = std::fs::read_dir(&dir) else { continue };
        for e in list.flatten() {
            let (Ok(meta), Ok(kind)) = (e.metadata(), e.file_type()) else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            // hidden, system, or a link elsewhere (it could lead round in a circle)
            if meta.file_attributes() & (0x2 | 0x4) != 0 || kind.is_symlink() || name.starts_with('.') {
                continue;
            }
            if meta.is_dir() {
                if depth < DEPTH && !matches!(name.as_str(), "node_modules" | "target" | "__pycache__") {
                    todo.push_back((e.path(), depth + 1));
                }
                continue;
            }
            let ext = name.rsplit_once('.').map_or(String::new(), |(_, x)| x.to_ascii_lowercase());
            if RUNS.contains(&ext.as_str()) {
                continue;
            }
            out.push(File { name: fold(&name), path: e.path().to_string_lossy().into_owned() });
            if out.len() >= most {
                return out;
            }
        }
    }
    out
}

/// The files whose name has every word, those that begin with the text first, then the shortest.
fn files(q: &str, all: &[File], n: usize) -> Vec<Row> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut hits: Vec<&File> = all.iter().filter(|f| words.iter().all(|w| f.name.contains(w))).collect();
    hits.sort_by_key(|f| (!f.name.starts_with(q), f.name.len()));
    hits.into_iter()
        .take(n)
        .map(|f| {
            let (dir, name) = f.path.rsplit_once('\\').unwrap_or(("", &f.path));
            Row { what: Do::File(f.path.clone()), title: name.into(), note: dir.rsplit('\\').next().unwrap_or(dir).into(), sure: false }
        })
        .collect()
}

/// The kept texts whose name begins with `q` (or not: has every word of it).
fn snippets(q: &str, begins: bool) -> Vec<Row> {
    crate::snippets::all()
        .into_iter()
        .filter(|(name, _)| {
            let f = fold(name);
            if f.starts_with(q) { begins } else { !begins && q.split_whitespace().all(|w| f.contains(w)) }
        })
        .map(|(name, text)| {
            let note = text.split_whitespace().take(12).collect::<Vec<_>>().join(" ");
            Row { what: Do::Snippet(name.clone()), title: name, note, sure: begins && !q.is_empty() }
        })
        .collect()
}

fn search(typed: &str) -> Vec<Row> {
    // "nhắc 20p lấy đồ": what it will remind of and when, for Enter to set
    if let Some((text, at, every)) = crate::say_when::typed(typed) {
        return vec![Row { what: Do::Remind(typed.into()), title: text, note: crate::say_when::say_every(at, every), sure: true }];
    }
    // "/mẫu", with nothing to keep yet: the ones there are
    if let Some(rest) = crate::snippets::command(typed) {
        let mut out = if rest.contains('=') { Vec::new() } else { snippets(&fold(rest), true) };
        out.truncate(ROWS);
        return out;
    }
    let only_apps = typed.trim_start().starts_with('>');
    let typed = typed.trim().trim_start_matches('>').trim();
    let q = fold(typed);
    if q.chars().count() < 2 || typed.starts_with('/') {
        return Vec::new();
    }
    let mut out = if only_apps { Vec::new() } else { snippets(&q, true) };
    out.truncate(3);
    out.extend(crate::actions::find(typed)
        .into_iter()
        .map(|(i, name)| Row { what: Do::App(i), title: name.into(), note: tr("App", "Ứng dụng").into(), sure: only_apps || fold(name).starts_with(&q) }));
    if only_apps {
        return out;
    }
    out.extend(snippets(&q, false).into_iter().take(2));
    // (a single USB drive: "Eject USB safely" below does it)
    let usb = crate::drives::usb();
    if usb.len() > 1 {
        out.extend(usb.into_iter().filter_map(|(l, name)| {
            let title = format!("{} {name}", tr("Eject", "Rút"));
            let f = fold(&title);
            q.split_whitespace().all(|w| f.contains(w) || w == "usb").then(|| Row { what: Do::Eject(l), title, note: "USB".into(), sure: false })
        }));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    let fits = |name: &str| words.iter().all(|w| name.contains(w));
    let mine = (0..crate::keys::HOTKEYS)
        .map(|i| (Do::Action(i), crate::keys::shortcut_name(i), tr("mig action", "Hành động")))
        .chain(crate::panel::page_names().into_iter().map(|(p, n)| (Do::Page(p), n, tr("mig page", "Trang"))));
    let mut mine: Vec<Row> = mine
        .filter_map(|(what, name, note)| {
            let f = fold(name);
            fits(&f).then(|| Row { what, title: name.into(), note: note.into(), sure: f.starts_with(&q) })
        })
        .collect();
    mine.sort_by_key(|r| (!r.sure, r.title.len()));
    // (a page and the shortcut that opens it have one name: once is enough)
    mine.dedup_by(|b, a| a.title == b.title);
    mine.truncate(3);
    out.extend(mine);
    let vi = crate::i18n::is_vi();
    out.extend(find_settings(typed, 2).into_iter().map(|i| {
        let (en, vn, page, _) = SETTINGS_INDEX[i];
        Row { what: Do::Setting(i), title: if vi { vn } else { en }.into(), note: format!("{} · {}", tr("Settings", "Cài đặt"), settings_page_name(page)), sure: false }
    }));
    if let Some(all) = FILES.lock().unwrap().clone() {
        // files fill what is left, and get two rows at least
        out.truncate(ROWS - files(&q, &all, 2).len());
        let left = ROWS - out.len();
        out.extend(files(&q, &all, left));
    }
    out.truncate(ROWS);
    out
}

/// What fits `q`, and which row is chosen.
pub fn rows(q: &str) -> (Arc<Vec<Row>>, Option<usize>) {
    if !q.trim().is_empty() {
        read_files();
    }
    let generation = GEN.load(Ordering::Relaxed) + crate::actions::ready() as u32;
    let mut g = STATE.lock().unwrap();
    match g.as_ref() {
        Some(s) if s.q == q && s.generation == generation => {}
        old => {
            // more came to search in: what was chosen stays chosen
            let rows = search(q);
            let chosen = old.filter(|s| s.q == q).and_then(|s| {
                let was = &s.rows.get(s.chosen?)?.what;
                rows.iter().position(|r| r.what == *was)
            });
            *g = Some(State { q: q.into(), generation, rows: Arc::new(rows), chosen });
        }
    }
    g.as_ref().map_or_else(Default::default, |s| (s.rows.clone(), s.chosen))
}

/// ↑ or ↓: from the box into the list and back out of it. False: nothing to choose.
pub fn step(q: &str, down: bool) -> bool {
    let (rows, chosen) = rows(q);
    if rows.is_empty() {
        return false;
    }
    let to = match (chosen, down) {
        (None, true) => Some(0),
        (None, false) => Some(rows.len() - 1),
        (Some(i), true) => (i + 1 < rows.len()).then_some(i + 1),
        (Some(i), false) => i.checked_sub(1),
    };
    if let Some(s) = STATE.lock().unwrap().as_mut() {
        s.chosen = to;
    }
    true
}

/// What Enter runs: the chosen row, or the first when its name begins with what is typed.
/// `asked`: the text was a question answered here, so only an app (or a kept text with exactly
/// that name) goes first.
pub fn enter(q: &str, asked: bool) -> Option<Do> {
    let (rows, chosen) = rows(q);
    match chosen {
        Some(i) => rows.get(i).map(|r| r.what.clone()),
        None => rows.first().filter(|r| r.sure && (!asked || matches!(r.what, Do::App(_) | Do::Remind(_)) || (matches!(r.what, Do::Snippet(_)) && fold(&r.title) == fold(q.trim())))).map(|r| r.what.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_by_name() {
        let f = |p: &str| File { name: fold(p.rsplit('\\').next().unwrap()), path: p.into() };
        let all = [f(r"C:\a\Báo cáo quý 3.docx"), f(r"C:\a\b\bao cao.pdf"), f(r"C:\a\old bao cao.txt"), f(r"C:\a\cat.jpg")];
        let names = |q: &str| files(&fold(q), &all, 5).into_iter().map(|r| (r.title, r.note)).collect::<Vec<_>>();
        assert_eq!(names("báo cáo"), [("bao cao.pdf".into(), "b".into()), ("Báo cáo quý 3.docx".into(), "a".into()), ("old bao cao.txt".into(), "a".into())]);
        // the words in any order
        assert_eq!(names("3 bao").len(), 1);
        assert!(names("dog").is_empty());
    }

    #[test]
    fn walks_the_folders_and_leaves_programs_out() {
        let root = std::env::temp_dir().join(format!("mig-palette-{}", std::process::id()));
        let deep = root.join("one").join("node_modules");
        std::fs::create_dir_all(&deep).unwrap();
        for p in [root.join("a.txt"), root.join("run.EXE"), root.join(".hidden"), root.join("one").join("b.pdf"), deep.join("c.txt")] {
            std::fs::write(p, "x").unwrap();
        }
        let mut names: Vec<String> = walk(vec![root.clone(), root.join("missing")], 100, || true).into_iter().map(|f| f.name).collect();
        names.sort();
        let one = walk(vec![root.clone()], 1, || true).len();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(names, ["a.txt", "b.pdf"]);
        assert_eq!(one, 1);
    }

    #[test]
    fn enter_runs_what_is_chosen_or_begins_with_the_text() {
        // "screenshot" is one of mig's own actions
        let name = crate::keys::shortcut_name(crate::keys::HK_COLOR);
        assert_eq!(enter(name, false), Some(Do::Action(crate::keys::HK_COLOR)));
        assert_eq!(enter(name, true), None);
        assert_eq!(enter("/clip", false), None);
        assert_eq!(enter("no such thing at all", false), None);
        assert!(step(name, true));
        assert_eq!(enter(name, true), Some(Do::Action(crate::keys::HK_COLOR)));
        assert!(step(name, false) && enter(name, true).is_none());
    }

    #[test]
    #[ignore = "reads the real folders"]
    fn cost() {
        let t = std::time::Instant::now();
        let all = walk(roots(), MAX_FILES, || true);
        println!("{} files in {:?}", all.len(), t.elapsed());
        let t = std::time::Instant::now();
        let n = files("a", &all, 5).len();
        println!("{n} found in {:?}", t.elapsed());
    }
}
