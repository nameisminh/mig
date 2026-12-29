//! Makes a drawing from a Python file, for mig to come with (assets/art). Not in mig itself: only
//! in its tests (makes_the_drawings). The file is run, and what it draws is taken down as a terminal
//! would show it.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Instant;

use super::*;

const WORK: Duration = Duration::from_secs(30);
const RESTLESS: Duration = Duration::from_secs(10);

/// What `file` drew, or a letter and why not. None: Python did not start.
fn capture(python: &Path, file: &str) -> Option<Vec<u8>> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new(python)
        .args(["-u", "-X", "utf8", "-c", include_str!("make.py"), file])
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
    /// it shines (make.py says so)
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

/// As large, as long and as colorful as a drawing gets.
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

    /// The drawings mig comes with (assets/art), from the programs: PYTHON=<python.exe, with numpy>
    /// PY_FILES="<a.py>;<b.py>" cargo test --bin mig makes_the_drawings -- --ignored
    #[test]
    #[ignore = "runs Python files"]
    fn makes_the_drawings() {
        let python = std::env::var("PYTHON").unwrap();
        for file in std::env::var("PY_FILES").unwrap().split(';') {
            let made = capture(Path::new(&python), file).unwrap();
            assert!(Art::read(&made).is_some(), "{file}: {}", String::from_utf8_lossy(&made));
            let name = Path::new(file).with_extension("bin");
            std::fs::write(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/art").join(name.file_name().unwrap()), pack::pack(&made)).unwrap();
        }
    }

    #[test]
    fn the_drawings_mig_comes_with() {
        // (at once, and one packed again: slow in a test build)
        std::thread::scope(|s| {
            for d in &DRAWINGS {
                s.spawn(|| {
                    let whole = d.open();
                    assert!(whole.len() <= MOST && Art::read(&whole).is_some_and(|a| a.moves()), "{}", d.en);
                    assert!(d.en != "Flower" || pack::pack(&whole) == d.data, "{}", d.en);
                });
            }
        });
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
