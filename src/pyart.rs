//! Drawings in letters that move (a butterfly, a flower that opens…), for the other one of the two:
//! the ones mig comes with, and what comes over. Only letters and colors: no program goes over, and
//! none is run. How they are made from Python files: pyart/make.rs.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

#[cfg(test)]
mod make;
mod pack;
#[cfg(test)]
pub use make::large;

/// One mig comes with.
pub struct Drawing {
    pub en: &'static str,
    pub vi: &'static str,
    pub sign: &'static str,
    /// pack.rs
    data: &'static [u8],
}

impl Drawing {
    /// As it goes over (it takes a moment).
    pub fn open(&self) -> Vec<u8> {
        pack::open(self.data)
    }
}

macro_rules! drawing {
    ($en:literal, $vi:literal, $sign:literal, $file:literal) => {
        Drawing { en: $en, vi: $vi, sign: $sign, data: include_bytes!(concat!("../assets/art/", $file, ".bin")) }
    };
}
/// (whose they are: assets/art/LICENSE.txt)
pub const DRAWINGS: [Drawing; 5] = [
    drawing!("Butterfly", "Con bướm", "\u{1F98B}", "butterfly"),
    drawing!("Flower", "Hoa nở", "\u{1F338}", "bloom3d"),
    drawing!("Rose", "Hoa hồng", "\u{1F339}", "rosa"),
    drawing!("Tree", "Cây", "\u{1F333}", "tree"),
    drawing!("Eye", "Con mắt", "\u{1F441}", "eye"),
];

/// The most a drawing weighs (the server takes no more: PIC in love/src/index.js), and has in it.
#[cfg(test)]
const MOST: usize = 900_000;
const MOST_CELLS: usize = 8_000_000;
/// The most columns and rows, and the longest (ms).
const COLS: usize = 200;
const ROWS: usize = 80;
const LONGEST: u32 = 60_000;
const PLAIN: u32 = 0xED_ED_F2;

fn wide(ch: char) -> bool {
    matches!(ch as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0x1F300..=0x1FAFF | 0x20000..=0x3FFFD)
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
