//! A Python file that draws in letters (an eye, a flower that opens, words that write
//! themselves…), for the other one of the two. It is run here, with ordinary rights and no window,
//! and what it draws is taken down as letters that move (`Art`): the other side gets those, never
//! the program, and needs no Python.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use crate::i18n::tr;

/// The most a drawing weighs (the server takes no more: PIC in love/src/index.js), and has in it.
const MOST: usize = 900_000;
const MOST_CELLS: usize = 8_000_000;
/// The most of a screen that is taken down.
const COLS: usize = 200;
const ROWS: usize = 80;
/// Its pauses take no time (pyart.py): a minute of them is taken, or this long of work; and this
/// long of one that never pauses, or has not begun.
const LONGEST: u32 = 60_000;
const WORK: Duration = Duration::from_secs(30);
const RESTLESS: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------- running it

/// Python as python.org packs it to go with other programs (nothing is installed), and numpy, that
/// such drawings are reckoned with. pygame is not needed: pyart.py stands in for it.
const PACKS: [(&str, Option<&str>); 2] = [
    ("https://www.python.org/ftp/python/3.13.17/python-3.13.17-embed-amd64.zip", Some("9e35319bffedab8b36ad44d8f377cb4f1733bcec257a0b6d04d94f01486ddb38")),
    (
        "https://files.pythonhosted.org/packages/45/74/bb9161943fb65caf24e4bb04c788f5c7815e6cb78ac595e7f46781033c82/numpy-2.5.5-cp313-cp313-win_amd64.whl",
        Some("e0608d1585557b68dcb6a70a41654f7536567960afad79d91752d2863b242b68"),
    ),
];

fn own_dir() -> PathBuf {
    crate::reg::settings_path().with_file_name("python")
}

pub fn ready() -> bool {
    own_dir().join("python.exe").is_file()
}

/// Fetch them, once.
pub fn fetch(progress: &mut dyn FnMut(u8)) -> bool {
    crate::ocr::fetch_zips(&PACKS, &own_dir(), "python.exe", progress)
}

/// What `file` draws, ready to go over (`Art::read`), or why not.
pub fn run(file: &str) -> Result<Vec<u8>, Cow<'static, str>> {
    use std::os::windows::io::IntoRawHandle;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::{TerminateProcess, WaitForSingleObject};
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("mig-art-{}-{n}.bin", std::process::id()));
    let start = |exe: PathBuf| {
        if crate::admin::elevated() {
            return crate::shelf::start_as_user(&exe, &format!("{HELPER_ARG} \"{file}\" \"{}\" \"{}\"", out.display(), own_dir().display()));
        }
        let child = Command::new(exe).arg(HELPER_ARG).arg(file).arg(&out).arg(own_dir()).spawn().ok()?;
        Some(HANDLE(child.into_raw_handle()))
    };
    if let Some(p) = std::env::current_exe().ok().and_then(start) {
        unsafe {
            if WaitForSingleObject(p, 60_000).0 != 0 {
                let _ = TerminateProcess(p, 1);
            }
            let _ = CloseHandle(p);
        }
    }
    let said = std::fs::read(&out).unwrap_or_default();
    let _ = std::fs::remove_file(&out);
    let rest = String::from_utf8_lossy(said.get(1..).unwrap_or_default()).into_owned();
    Err(match said.first() {
        Some(0x78) => return Ok(said),
        Some(b'm') => format!("{} {rest}", tr("This file needs a Python library mig does not have:", "File này cần thư viện Python mà mig chưa có:")).into(),
        Some(b'e') => format!("{} {rest}", tr("The file stopped with an error:", "File bị lỗi:")).into(),
        Some(b'n') => tr("This file draws nothing in letters", "File này không vẽ ra chữ nào").into(),
        _ => tr("Could not run this file", "Không chạy được file này").into(),
    })
}

pub const HELPER_ARG: &str = "--pyart";

/// `mig.exe --pyart <file> <out> <own python>`: runs the file with this process's rights
/// (Explorer's: `start_as_user`) and leaves what it drew, or why not, in <out>.
pub fn helper_main(args: &[String]) -> Option<()> {
    let i = args.iter().position(|a| a == HELPER_ARG)?;
    let (file, out, own) = (args.get(i + 1)?, args.get(i + 2)?, args.get(i + 3)?);
    // (whatever the file started ends with this)
    crate::guard::end_with_me();
    let _ = std::fs::write(out, capture(&Path::new(own).join("python.exe"), file).unwrap_or_default());
    Some(())
}

/// What `file` drew, or a letter and why not. None: Python did not start.
fn capture(python: &Path, file: &str) -> Option<Vec<u8>> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new(python)
        .args(["-u", "-X", "utf8", "-c", include_str!("pyart.py"), file])
        .current_dir(Path::new(file).parent()?)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let (mut stdout, stderr) = (child.stdout.take()?, child.stderr.take()?);
    // (it waits where it prints faster than it is read)
    let (tx, rx) = sync_channel(16);
    let from = Instant::now();
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 65536];
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            if tx.send((from.elapsed().as_millis() as u32, buf[..n].to_vec())).is_err() {
                return;
            }
        }
    });
    let wrong = std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = stderr.take(1 << 20).read_to_end(&mut text);
        String::from_utf8_lossy(&text).into_owned()
    });
    let mut tape = Tape::new();
    let cut = loop {
        let most = if tape.base.is_some() { WORK } else { RESTLESS };
        match rx.recv_timeout(most.saturating_sub(from.elapsed())) {
            Ok((ms, bytes)) => tape.feed(ms, &bytes),
            Err(RecvTimeoutError::Timeout) => break true,
            Err(RecvTimeoutError::Disconnected) => break false,
        }
        if tape.full() || from.elapsed() > most {
            break true;
        }
    };
    if cut {
        let _ = child.kill();
    }
    let _ = child.wait();
    if let Some(art) = tape.finish(cut) {
        return Some(art);
    }
    if cut {
        return Some(b"n".to_vec());
    }
    let wrong = wrong.join().unwrap_or_default();
    let last = wrong.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default().trim();
    Some(match last.strip_prefix("ModuleNotFoundError: No module named ") {
        Some(name) => format!("m{}", name.trim_matches('\'')),
        None if last.is_empty() => "n".into(),
        None => format!("e{}", last.chars().take(120).collect::<String>()),
    }.into_bytes())
}

// ---------------------------------------------------------------- what it prints, as a screen

#[derive(Clone, Copy, PartialEq)]
struct Cell {
    ch: char,
    rgb: u32,
}
const PLAIN: u32 = 0xED_ED_F2;
const HEART: u32 = 0xFF_4D_6A;
const BLANK: Cell = Cell { ch: ' ', rgb: PLAIN };
/// The second half of a wide letter.
const REST: char = '\0';

const PALETTE: [u32; 16] = [
    0x30303A, 0xE0484E, 0x3FBF5F, 0xD8B040, 0x4B82F0, 0xC05AC8, 0x3FB8C8, 0xD8D8DE, //
    0x80808A, 0xFF6B70, 0x6BE58A, 0xFFE070, 0x78A8FF, 0xF088F0, 0x78E8F5, 0xFFFFFF,
];

fn color256(n: u32) -> u32 {
    let step = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
    match n {
        0..=15 => PALETTE[n as usize],
        16..=231 => step((n - 16) / 36) << 16 | step((n - 16) / 6 % 6) << 8 | step((n - 16) % 6),
        _ => (8 + 10 * (n.min(255) - 232)) * 0x01_01_01,
    }
}

fn wide(ch: char) -> bool {
    matches!(ch as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD)
}

/// A frame: the rows down to the last with something in it, each as long as it needs.
type Rows = Vec<Vec<Cell>>;

/// The screen it prints on, and what was seen there, when (ms).
struct Tape {
    rows: Rows,
    x: usize,
    y: usize,
    ink: Option<u32>,
    ground: Option<u32>,
    turned: bool,
    /// bytes of a letter not all here yet; an escape being read
    left: Vec<u8>,
    esc: Option<String>,
    frames: Vec<(u32, Rows)>,
    cells: usize,
    changed: bool,
    /// it began again: all there is to see has been seen
    again: bool,
    /// it shines (pyart.py says so)
    glow: bool,
    /// the time: by the clock since the first letter, or (it pauses) by its pauses, on from `base`
    now: u32,
    start: Option<u32>,
    base: Option<u32>,
}

impl Tape {
    fn new() -> Tape {
        Tape { rows: vec![vec![]; ROWS], x: 0, y: 0, ink: None, ground: None, turned: false, left: vec![], esc: None, frames: vec![], cells: 0, changed: false, again: false, glow: false, now: 0, start: None, base: None }
    }

    fn full(&self) -> bool {
        self.again || self.now >= LONGEST || self.cells > 9_000_000
    }

    fn feed(&mut self, ms: u32, bytes: &[u8]) {
        let ms = ms - *self.start.get_or_insert(ms);
        if self.base.is_none() {
            // (nothing came for a moment: what stood there was meant to be seen)
            if ms >= self.now + 15 {
                self.shoot();
            }
            self.now = ms;
        }
        self.left.extend_from_slice(bytes);
        let mut all = std::mem::take(&mut self.left);
        loop {
            let (good, bad) = match std::str::from_utf8(&all) {
                Ok(_) => (all.len(), None),
                Err(e) => (e.valid_up_to(), Some(e.error_len())),
            };
            for ch in String::from_utf8_lossy(&all[..good]).chars() {
                self.read(ch);
            }
            all.drain(..good);
            match bad {
                None => break,
                Some(None) => {
                    self.left = all;
                    break;
                }
                Some(Some(n)) => drop(all.drain(..n)),
            }
        }
    }

    /// What is on the screen now is a frame.
    fn shoot(&mut self) {
        if !std::mem::take(&mut self.changed) {
            return;
        }
        let mut rows: Rows = self.rows.iter().map(|r| r[..r.iter().rposition(|c| c.ch != ' ').map_or(0, |i| i + 1)].to_vec()).collect();
        rows.truncate(rows.iter().rposition(|r| !r.is_empty()).map_or(0, |i| i + 1));
        // (nothing yet; or cleared, and the next one is on its way)
        if rows.is_empty() && (self.frames.is_empty() || self.base.is_none()) {
            return;
        }
        if self.again || self.now >= 3000 && self.frames.first().is_some_and(|f| f.1 == rows) {
            self.again = true;
            return;
        }
        match self.frames.last_mut() {
            Some(last) if last.1 == rows => {}
            // (30 a second at most)
            Some(last) if self.now < last.0 + 30 => last.1 = rows,
            _ => {
                self.cells += rows.iter().map(|r| r.len() + 4).sum::<usize>();
                self.frames.push((self.now, rows));
            }
        }
    }

    /// It begins a new picture over the last one: a program that never pauses.
    fn turn(&mut self) {
        if self.base.is_none() && self.frames.last().is_none_or(|l| self.now >= l.0 + 25) {
            self.shoot();
        }
    }

    fn read(&mut self, ch: char) {
        if let Some(mut esc) = self.esc.take() {
            esc.push(ch);
            let done = match esc.as_bytes()[0] {
                b'[' => esc.len() > 1 && ('@'..='~').contains(&ch),
                b']' | b'_' | b'P' => ch == '\x07' || esc.ends_with("\x1b\\"),
                _ => true,
            };
            if done {
                self.escape(&esc);
            } else if esc.len() < 200 {
                self.esc = Some(esc);
            }
            return;
        }
        match ch {
            '\n' => (self.x, self.y) = (0, self.y + 1),
            '\r' => self.x = 0,
            '\t' => self.x = (self.x / 8 + 1) * 8,
            '\x08' => self.x = self.x.saturating_sub(1),
            '\x0c' => self.clear(),
            '\x1b' => self.esc = Some(String::new()),
            // (joiners and the like have no place of their own)
            '\0'..='\x1f' | '\x7f'..='\u{9f}' | '\u{300}'..='\u{36f}' | '\u{200b}'..='\u{200f}' | '\u{fe00}'..='\u{fe0f}' => {}
            _ => self.put(ch),
        }
    }

    fn put(&mut self, ch: char) {
        let n = if wide(ch) { 2 } else { 1 };
        if self.x + n > COLS {
            (self.x, self.y) = (0, self.y + 1);
        }
        if self.y >= ROWS {
            self.rows.drain(..self.y + 1 - ROWS);
            self.rows.resize(ROWS, vec![]);
            self.y = ROWS - 1;
        }
        let (mut ink, mut ground) = (self.ink, self.ground);
        if self.turned {
            (ink, ground) = (ground.or(Some(PALETTE[0])), ink.or(Some(PLAIN)));
        }
        // (a cell has one color: a painted space is a block)
        let cell = match ground {
            Some(rgb) if ch == ' ' => Cell { ch: '█', rgb },
            _ if ch == ' ' => BLANK,
            _ => Cell { ch, rgb: ink.unwrap_or(if matches!(ch, '❤' | '♥' | '❣' | '💓'..='💟') { HEART } else { PLAIN }) },
        };
        let row = &mut self.rows[self.y];
        if row.len() < self.x + n {
            row.resize(self.x + n, BLANK);
        }
        row[self.x] = cell;
        if n == 2 {
            row[self.x + 1] = Cell { ch: REST, ..cell };
        }
        self.x += n;
        self.changed = true;
    }

    fn clear(&mut self) {
        self.turn();
        self.rows.iter_mut().for_each(Vec::clear);
        (self.x, self.y, self.changed) = (0, 0, true);
    }

    fn escape(&mut self, esc: &str) {
        // a pause: what stands there now is seen until then
        if let Some(ms) = esc.strip_prefix('_').and_then(|e| e.strip_suffix("\x1b\\")?.parse::<u32>().ok()) {
            self.shoot();
            if !self.again {
                self.now = self.now.max(*self.base.get_or_insert(self.now) + ms.min(LONGEST));
            }
            return;
        }
        if esc == "_g\x1b\\" {
            self.glow = true;
        }
        // a window opens: what was printed until then was not in it
        if esc == "_w\x1b\\" {
            self.frames.clear();
            self.rows.iter_mut().for_each(Vec::clear);
            (self.x, self.y, self.cells, self.changed) = (0, 0, 0, false);
        }
        if esc == "c" {
            return self.clear();
        }
        let Some(body) = esc.strip_prefix('[') else { return };
        let (args, what) = body.split_at(body.len() - 1);
        let args: Vec<u32> = args.split([';', ':']).map(|n| n.parse().unwrap_or(0)).collect();
        let n = (args[0].max(1) as usize).min(COLS);
        match what {
            "H" | "f" => {
                self.turn();
                (self.y, self.x) = (n.min(ROWS) - 1, args.get(1).map_or(0, |x| (*x as usize).clamp(1, COLS) - 1));
            }
            "J" if args[0] == 0 => {
                let (x, y) = (self.x, self.y.min(ROWS));
                self.rows.iter_mut().skip(y).enumerate().for_each(|(i, r)| r.truncate(if i == 0 { x } else { 0 }));
                self.changed = true;
            }
            // (the cursor stays, but whoever clears it all begins at the top)
            "J" if args[0] > 1 => self.clear(),
            "K" => {
                let x = self.x;
                if let Some(r) = self.rows.get_mut(self.y) {
                    match args[0] {
                        0 => r.truncate(x),
                        1 => r.iter_mut().take(x + 1).for_each(|c| *c = BLANK),
                        _ => r.clear(),
                    }
                    self.changed = true;
                }
            }
            "A" | "F" => {
                self.turn();
                self.y = self.y.min(ROWS).saturating_sub(n);
                self.x = if what == "F" { 0 } else { self.x };
            }
            "B" => self.y = (self.y + n).min(ROWS - 1),
            "C" => self.x = (self.x + n).min(COLS - 1),
            "D" => self.x = self.x.saturating_sub(n),
            "G" => self.x = n - 1,
            "m" => self.paint(&args),
            _ => {}
        }
    }

    fn paint(&mut self, args: &[u32]) {
        let mut a = args.iter().copied();
        while let Some(n) = a.next() {
            let mut own = || match a.next() {
                Some(5) => a.next().map(color256),
                Some(2) => Some(a.by_ref().take(3).fold(0, |rgb, v| rgb << 8 | v.min(255))),
                _ => None,
            };
            match n {
                0 => (self.ink, self.ground, self.turned) = (None, None, false),
                7 => self.turned = true,
                27 => self.turned = false,
                30..=37 | 90..=97 => self.ink = Some(PALETTE[(n % 10 + if n >= 90 { 8 } else { 0 }) as usize]),
                38 => self.ink = own(),
                39 => self.ink = None,
                40..=47 | 100..=107 => self.ground = Some(PALETTE[(n % 10 + if n >= 100 { 8 } else { 0 }) as usize]),
                48 => self.ground = own(),
                49 => self.ground = None,
                _ => {}
            }
        }
    }

    /// All of it, small enough to go over: only the part of the screen that was used, then fewer
    /// colors, then fewer frames. `cut`: it would have gone on.
    fn finish(mut self, cut: bool) -> Option<Vec<u8>> {
        if !self.again {
            self.shoot();
        }
        let frames = self.frames;
        let end = self.now.max(frames.last()?.0) + if self.again { 1 } else if cut { 40 } else { 1500 };
        let rows = || frames.iter().flat_map(|f| f.1.iter());
        let left = rows().filter_map(|r| r.iter().position(|c| c.ch != ' ')).min()?;
        let top = frames.iter().filter_map(|f| f.1.iter().position(|r| !r.is_empty())).min()?;
        let w = rows().map(Vec::len).max()? - left;
        let h = frames.iter().map(|f| f.1.len()).max()? - top;
        [(0, 16), (0, 32), (46, 32), (62, 32), (96, 40), (190, 48), (390, 64), (u32::MAX, 64)].into_iter().find_map(|(gap, coarse)| {
            let mut next = 0;
            let some: Vec<_> = frames.iter().filter(|f| f.0 >= next && { next = f.0.saturating_add(gap); true }).collect();
            if some.len() * w * h > MOST_CELLS {
                return None;
            }
            // each frame's cells, one after the other; the letters there are, blank first
            let cells = || some.iter().flat_map(|f| (0..w * h).map(|i| f.1.get(top + i / w).and_then(|r| r.get(left + i % w)).copied().unwrap_or(BLANK)));
            let (mut letters, mut inks) = (HashMap::from([(' ', 0usize)]), HashMap::<u32, usize>::new());
            let ink = |rgb: u32| [16, 8, 0].iter().fold(0, |all, at| all << 8 | (((rgb >> at & 255) + coarse / 2) / coarse * coarse).min(255));
            for c in cells().filter(|c| c.ch != ' ') {
                let n = letters.len();
                letters.entry(c.ch).or_insert(n);
                *inks.entry(ink(c.rgb)).or_default() += 1;
            }
            // 255 colors: the most used, the others as the nearest of them
            let mut most: Vec<_> = inks.iter().map(|(rgb, n)| (*n, *rgb)).collect();
            most.sort_unstable_by(|a, b| b.cmp(a));
            let palette: Vec<u32> = most.iter().take(255).map(|m| m.1).collect();
            let far = |a: u32, b: u32| [0, 8, 16].iter().map(|at| (a >> at & 255).abs_diff(b >> at & 255).pow(2)).sum::<u32>();
            inks.iter_mut().for_each(|(rgb, i)| *i = (0..palette.len()).min_by_key(|i| far(palette[*i], *rgb)).unwrap_or(0));
            let mut table = vec![' '; letters.len()];
            letters.iter().for_each(|(ch, i)| table[*i] = *ch);
            // the sizes and whether it shines, the letters, the colors, when; then for each cell its letter (low byte,
            // high byte) and its color, all of one kind together: Art::read, and page.html
            let mut all: Vec<u8> = [w, h, end as usize, some.len(), table.len(), palette.len(), self.glow as usize].iter().flat_map(|n| (*n as u32).to_le_bytes()).collect();
            all.extend(table.iter().flat_map(|ch| (*ch as u32).to_le_bytes()));
            all.extend(palette.iter().flat_map(|rgb| rgb.to_le_bytes()));
            all.extend(some.iter().flat_map(|f| f.0.to_le_bytes()));
            all.extend(cells().map(|c| letters[&c.ch] as u8));
            all.extend(cells().map(|c| (letters[&c.ch] >> 8) as u8));
            all.extend(cells().map(|c| if c.ch == ' ' { 0 } else { inks[&ink(c.rgb)] as u8 }));
            Some(miniz_oxide::deflate::compress_to_vec_zlib(&all, 7)).filter(|z| z.len() <= MOST)
        })
    }
}

// ---------------------------------------------------------------- the letters, moving

pub struct Art {
    pub w: usize,
    pub h: usize,
    end: u32,
    glow: bool,
    letters: Vec<char>,
    colors: Vec<u32>,
    /// when each frame comes (ms)
    at: Vec<u32>,
    /// for each cell of each frame its letter's low byte; then the high ones; then its color
    cells: Vec<u8>,
    drawn: Mutex<Drawn>,
}

/// The frame drawn last, and each letter once, for cells that wide.
#[derive(Default)]
struct Drawn {
    cell: usize,
    at: usize,
    px: Vec<u8>,
    marks: HashMap<usize, Vec<u8>>,
}

impl Art {
    /// One that came over (or was made here): whoever sent it, it is only letters and colors.
    pub fn read(data: &[u8]) -> Option<Art> {
        let all = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, 3 * MOST_CELLS + (1 << 20)).ok()?;
        let (numbers, _) = all.as_chunks::<4>();
        let mut numbers = numbers.iter().map(|n| u32::from_le_bytes(*n));
        let mut size = |most: usize| numbers.next().map(|n| n as usize).filter(|n| (1..=most).contains(n));
        let (w, h, end) = (size(COLS)?, size(ROWS)?, size(2 * LONGEST as usize)? as u32);
        let (frames, letters, colors) = (size(MOST_CELLS / (w * h))?, size(1 << 16)?, size(255)?);
        let glow = size(1).is_some();
        let from = (7 + letters + colors + frames) * 4;
        if all.len() != from + 3 * w * h * frames {
            return None;
        }
        let letters: Vec<char> = numbers.by_ref().take(letters).map(char::from_u32).collect::<Option<_>>()?;
        let colors: Vec<u32> = numbers.by_ref().take(colors).collect();
        let at: Vec<u32> = numbers.take(frames).collect();
        let right = at.is_sorted_by(|a, b| a < b) && at[frames - 1] < end;
        right.then(|| Art { w, h, end, glow, letters, colors, at, cells: all[from..].to_vec(), drawn: Mutex::default() })
    }

    pub fn moves(&self) -> bool {
        self.at.len() > 1
    }

    /// The cells of a frame that have something in them: where, which letter, what color.
    fn frame(&self, i: usize) -> impl Iterator<Item = (usize, usize, u32)> {
        let (n, all) = (self.w * self.h, self.w * self.h * self.at.len());
        let part = |k: usize| self.cells[all * k + n * i..][..n].iter();
        part(0).zip(part(1)).zip(part(2)).enumerate().map(|(at, ((low, high), color))| {
            (at, *low as usize | (*high as usize) << 8, self.colors.get(*color as usize).copied().unwrap_or(PLAIN))
        }).filter(|c| self.letters.get(c.1).is_some_and(|ch| *ch != ' ' && !ch.is_control()))
    }

    /// As it is that long after it began (over and over), drawn for a place of `room` px: hands
    /// over the picture, RGBA.
    pub fn draw(&self, since: Duration, room: (f32, f32), show: impl FnOnce(&[u8], u32, u32)) {
        // (a cell is twice as high as it is wide; one around it all, half above and below)
        let (cols, rows) = (self.w + 2, self.h + 1);
        let cell = ((room.0 / cols as f32).min(room.1 / rows as f32 / 2.0).ceil() as usize).clamp(1, 14);
        let at = if crate::sys::reduce_motion() {
            self.at.len()
        } else {
            let ms = (since.as_millis() % self.end as u128) as u32;
            self.at.partition_point(|at| *at <= ms)
        }.max(1) - 1;
        let (w, h) = (cols * cell, rows * cell * 2);
        let mut d = self.drawn.lock().unwrap();
        if d.cell != cell {
            *d = Drawn { cell, at: usize::MAX, ..Drawn::default() };
        }
        if d.at != at {
            let Drawn { px, marks, .. } = &mut *d;
            px.clear();
            px.extend([0u8, 0, 0, 255].iter().cycle().take(w * h * 4));
            for (i, letter, rgb) in self.frame(at) {
                let mark = marks.entry(letter).or_insert_with(|| mark(self.letters[letter], cell));
                let (x, y) = ((i % self.w + 1) * cell, i / self.w * cell * 2 + cell);
                let mw = mark.len() / (cell * 2);
                let rgb = &rgb.to_be_bytes()[1..];
                for (j, ink) in mark.iter().enumerate().filter(|m| *m.1 > 0) {
                    let to = ((y + j / mw) * w + x + j % mw) * 4;
                    for (p, c) in px[to..to + 3].iter_mut().zip(rgb) {
                        *p = ((*p as u32 * (255 - *ink as u32) + *c as u32 * *ink as u32) / 255) as u8;
                    }
                }
            }
            // (as such drawings do it: a close light, then a wide one)
            for near in [(cell * 5).div_ceil(6), cell * 3].into_iter().filter(|_| self.glow) {
                shine(px, w, near);
            }
            d.at = at;
        }
        show(&d.px, w as u32, h as u32);
    }
}

/// Add its own light to a picture, blurred that many px wide.
fn shine(px: &mut [u8], w: usize, near: usize) {
    let h = px.len() / 4 / w;
    let (sw, sh) = (w.div_ceil(near), h.div_ceil(near));
    let mut small = vec![[0u32; 3]; sw * sh];
    for (i, p) in px.chunks_exact(4).enumerate() {
        let to = &mut small[i / w / near * sw + i % w / near];
        (0..3).for_each(|k| to[k] += p[k] as u32);
    }
    // between which two spots a px is, and how far along (of 256)
    let along = |i: usize, most: usize| {
        let at = ((2 * i + 1) * 128 / near).saturating_sub(128).min((most - 1) * 256);
        (at / 256, (at / 256 + 1).min(most - 1), (at % 256) as u32)
    };
    let across: Vec<_> = (0..w).map(|x| along(x, sw)).collect();
    let area = (near * near) as u32;
    for (y, row) in px.chunks_exact_mut(w * 4).enumerate() {
        let (y0, y1, ty) = along(y, sh);
        let line: Vec<[u32; 3]> = (0..sw).map(|x| std::array::from_fn(|k| (small[y0 * sw + x][k] * (256 - ty) + small[y1 * sw + x][k] * ty) / area)).collect();
        for (p, (x0, x1, tx)) in row.chunks_exact_mut(4).zip(&across) {
            for k in 0..3 {
                p[k] = p[k].saturating_add(((line[*x0][k] * (256 - tx) + line[*x1][k] * tx) >> 16).min(255) as u8);
            }
        }
    }
}

/// A letter in its cell (`cell` px wide, twice as high; a wide one takes two): how much ink where.
fn mark(ch: char, cell: usize) -> Vec<u8> {
    let (w, h) = (cell * if wide(ch) { 2 } else { 1 }, cell * 2);
    let n = ch as u32;
    // blocks and dots by hand, so they join up (page.html does it too)
    let by_hand = |ink: &dyn Fn(f32, f32) -> f32| (0..w * h).map(|i| (ink(((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32) * 255.0) as u8).collect();
    let yes = |b: bool| b as u8 as f32;
    match n {
        0x2580 => by_hand(&|_, y| yes(y < 0.5)),
        0x2581..=0x2588 => by_hand(&|_, y| yes(y > 1.0 - (n - 0x2580) as f32 / 8.0)),
        0x2589..=0x258F => by_hand(&|x, _| yes(x < (0x2590 - n) as f32 / 8.0)),
        0x2590 => by_hand(&|x, _| yes(x > 0.5)),
        0x2591..=0x2593 => by_hand(&|_, _| (n - 0x2590) as f32 / 4.0),
        0x2800..=0x28FF => by_hand(&|x, y| yes((n - 0x2800) >> [[0, 1, 2, 6], [3, 4, 5, 7]][(x * 2.0) as usize][(y * 4.0) as usize] & 1 == 1)),
        _ => {
            let mut c = crate::draw::Canvas::mono(w as f32, h as f32);
            let size = 100.0 * cell as f32 / c.text_width("M", 100.0);
            // (a hair off white: a light theme would turn it round)
            c.text(ch.encode_utf8(&mut [0; 4]), w as f32 / 2.0, h as f32 / 2.0, size, 0.5, 0.5, [254, 254, 255], 1.0);
            c.pm.data().chunks_exact(4).map(|p| p[3]).collect()
        }
    }
}

/// As large, as long and as colorful as a drawing gets.
#[cfg(test)]
pub fn large() -> Vec<u8> {
    let (mut t, mut n) = (Tape::new(), 7u32);
    for i in 0..120 {
        let all: String = (0..60 * 150).map(|k| { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); format!("{}\x1b[38;5;{}m{}", if k % 150 == 0 { "\n" } else { "" }, n >> 24, char::from(33 + (n >> 16 & 63) as u8)) }).collect();
        t.feed(0, format!("\x1b[2J{all}\x1b_{}\x1b\\", i * 50).as_bytes());
    }
    t.finish(false).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(rows: &Rows) -> String {
        rows.iter().map(|r| r.iter().map(|c| c.ch).collect::<String>()).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn a_screen_is_read_as_a_terminal_would() {
        let mut t = Tape::new();
        // (a letter cut in two by the pipe, and an escape)
        t.feed(0, b"ab\xe2\x9d");
        t.feed(1, b"\xa4\r\nxyz\rX\x1b[3");
        t.feed(2, b"1mR\x1b[0m\xffq");
        assert_eq!((text(&t.rows[..2].to_vec()).as_str(), t.rows[0][2].rgb, t.rows[1][1].rgb, t.rows[1][2].rgb), ("ab❤\nXRq", HEART, PALETTE[1], PLAIN));
        t.feed(3, "\x1b[2J\x1b[2;3H\x1b[48;2;1;2;3m \x1b[7m \x1b[0m💖|\x1b]0;title\x07\x1b[?25l".as_bytes());
        assert_eq!(text(&t.rows[..2].to_vec()), "\n  ██💖\0|");
        assert_eq!((t.rows[1][2].rgb, t.rows[1][4].rgb), (0x010203, HEART));
        // more lines than the screen has: the last ones stay; a line too long goes on below
        let mut t = Tape::new();
        t.feed(0, (0..200).map(|i| format!("{i}\r\n")).collect::<String>().as_bytes());
        assert_eq!((text(&t.rows[ROWS - 1..].to_vec()).as_str(), t.rows.len()), ("199", ROWS));
        t.feed(0, "z".repeat(COLS + 1).as_bytes());
        assert_eq!((t.rows[ROWS - 2].len(), t.rows[ROWS - 1].len()), (COLS, 1));
        // nonsense does no harm
        let mut n = 5u32;
        t.feed(0, &(0..200_000).map(|_| { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); if n >> 29 == 0 { 0x1b } else if n >> 29 == 1 { b'[' } else { (n >> 16) as u8 } }).collect::<Vec<_>>());
        for esc in ["\x1b[99999999999;4294967295H.", "\x1b[4294967295B.", "\x1b[65535C.", "\x1b[38;5m.", "\x1b[38;2;9m.", "\x1b[m.", "\x1b[999A.", "\x1b[38;5;4294967295m."] {
            t.feed(0, esc.as_bytes());
        }
    }

    #[test]
    fn frames_come_at_its_pauses_and_go_over() {
        // words that write themselves, a letter each 100 ms
        let mut t = Tape::new();
        for (i, ch) in "love".chars().enumerate() {
            t.feed(i as u32, format!("  {ch}\x1b_{}\x1b\\", (i + 1) * 100).as_bytes());
        }
        let data = t.finish(false).unwrap();
        let art = Art::read(&data).unwrap();
        assert_eq!((art.w, art.h, art.end), (10, 1, 1900));
        let seen = |art: &Art| (0..art.at.len()).map(|i| (art.at[i], art.frame(i).map(|c| art.letters[c.1]).collect::<String>())).collect::<Vec<_>>();
        assert_eq!(seen(&art), [(0, "l"), (100, "lo"), (200, "lov"), (300, "love")].map(|(ms, t)| (ms, t.to_string())));
        // one that goes round and round: once is enough, and it closes without a pause
        let mut t = Tape::new();
        for i in 0..80 {
            t.feed(i, format!("\x0c{}\x1b_{}\x1b\\", i % 35, (i + 1) * 100).as_bytes());
        }
        assert!(t.full());
        let art = Art::read(&t.finish(true).unwrap()).unwrap();
        assert_eq!((art.at.len(), art.end), (35, 3501));
        // one that never pauses: a frame each time it begins again at the top, none half drawn
        let mut t = Tape::new();
        for i in 0..10 {
            t.feed(i * 40, format!("\x1b[H{i}{i}\n{i}").as_bytes());
        }
        let art = Art::read(&t.finish(true).unwrap()).unwrap();
        assert_eq!(seen(&art), (0..10).map(|i| (i * 40, i.to_string().repeat(3))).collect::<Vec<_>>());
        // what is printed beside its window is not in the drawing
        let mut t = Tape::new();
        t.feed(0, b"by someone\n\x1b_50\x1b\\\x1b_w\x1b\\\x0c\n  x\x1b_g\x1b\\\x1b_100\x1b\\");
        let art = Art::read(&t.finish(true).unwrap()).unwrap();
        assert_eq!((seen(&art), art.w, art.h, art.glow), (vec![(50, "x".to_string())], 1, 1, true));
        // nothing printed, or only spaces
        assert!(Tape::new().finish(false).is_none());
        let mut t = Tape::new();
        t.feed(0, b"  \n \x1b_100\x1b\\\n");
        assert!(t.finish(false).is_none());
        let data = large();
        assert!((400_000..=MOST).contains(&data.len()) && Art::read(&data).unwrap().moves(), "{}", data.len());
    }

    #[test]
    #[ignore = "fetches Python and numpy (24 MB)"]
    fn fetched_and_run() {
        let mut far = vec![];
        assert!(!ready() && fetch(&mut |p| far.push(p)) && ready());
        assert!(far.is_sorted() && far.len() > 50, "{far:?}");
        let file = own_dir().with_file_name("a b.py");
        std::fs::write(&file, "import numpy as np\nprint('x' * int(np.arange(4).sum()))\n").unwrap();
        let art = Art::read(&capture(&own_dir().join("python.exe"), file.to_str().unwrap()).unwrap()).unwrap();
        assert_eq!((art.w, art.h, art.moves()), (6, 1, false));
    }

    #[test]
    fn only_letters_and_colors_are_taken_in() {
        let made = |head: &[u32], cells: &[u8]| miniz_oxide::deflate::compress_to_vec_zlib(&[head.iter().flat_map(|n| n.to_le_bytes()).collect(), cells.to_vec()].concat(), 6);
        // (w, h, end, frames, letters, colors, glow; the letters; the colors; when; the cells)
        let good = [2, 1, 9, 1, 2, 1, 0, 32, 97, 0xFF0000, 0];
        assert!(Art::read(&made(&good, &[1, 0, 0, 0, 0, 0])).is_some_and(|a| !a.moves() && a.frame(0).eq([(0, 1, 0xFF0000)])));
        // letters and colors that are not there: nothing, and plain
        assert!(Art::read(&made(&good, &[1, 9, 0, 1, 9, 0])).is_some_and(|a| a.frame(0).eq([(0, 1, PLAIN)])));
        for (at, bad) in [(0, 0), (0, 201), (0, 3), (1, 81), (1, u32::MAX), (2, 0), (2, 500_000), (3, 0), (3, u32::MAX), (4, 0), (4, u32::MAX), (5, 0), (5, 256), (7, 0xD800), (10, 9)] {
            let mut head = good;
            head[at] = bad;
            assert!(Art::read(&made(&head, &[1, 0, 0, 0, 0, 0])).is_none(), "{at} {bad}");
        }
        assert!(Art::read(&made(&good, &[1, 0, 0, 0, 0])).is_none() && Art::read(&made(&good[..5], &[])).is_none());
        assert!(Art::read(&[0x78, 1, 2, 3]).is_none() && Art::read(&[]).is_none());
        // drawn at any size, and a wide letter at the edge
        let art = Art::read(&made(&[3, 1, 9, 1, 3, 1, 1, 0x2588, 0x28FF, 0x1F496, 0xFF0000, 0], &[0, 1, 2, 0, 0, 0, 0, 0, 0])).unwrap();
        for room in [(700.0, 300.0), (3.0, 2.0), (0.0, 0.0)] {
            art.draw(Duration::from_secs(5), room, |px, w, h| {
                assert_eq!(px.len(), (w * h * 4) as usize);
                assert!(px.chunks_exact(4).any(|p| p[0] > 200 && p[1] < 60), "{room:?}");
            });
        }
    }
}
