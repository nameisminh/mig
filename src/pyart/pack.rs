//! The drawings mig comes with, packed to half of what zlib makes of them: each cell is foretold from
//! the cells beside it and the frames before (as the paq packers do), and only how far that was off
//! is kept. They go over as zlib all the same (Art::read, page.html).

use std::array::from_fn;

/// Ways to foretell a cell; the places each remembers in.
const WAYS: usize = 8;
const ROOM: u32 = 16;
/// Steps of the tables, for odds from -12 to 12 (natural log).
const STEPS: usize = 4096;

struct Coder<'a> {
    /// how likely a 1 was after what was seen (of 65536), and how often it was seen
    seen: Vec<[u16; 2]>,
    /// how far each way is trusted
    trust: Vec<[f32; WAYS]>,
    odds: Vec<f32>,
    chance: Vec<f32>,
    low: u32,
    high: u32,
    code: u32,
    from: std::slice::Iter<'a, u8>,
    /// packing: what comes out
    out: Option<Vec<u8>>,
}

impl<'a> Coder<'a> {
    fn new(data: &'a [u8], out: Option<Vec<u8>>) -> Self {
        // (by multiplying only: exp() may differ in its last digit from one Windows to another, and
        // all after it would come out wrong)
        let step = 1.005_876_6_f64; // e^(24 / 4096)
        let chance: Vec<f32> = std::iter::successors(Some(6.144_212e-6_f64), |e| Some(e * step)).take(STEPS).map(|e| (e / (1.0 + e)) as f32).collect();
        let odds = (0..STEPS).map(|p| chance.partition_point(|c| *c < (p as f32 + 0.5) / STEPS as f32) as f32 * 24.0 / STEPS as f32 - 12.0).collect();
        let mut from = data.iter();
        let code = (0..4).fold(0, |c, _| c << 8 | from.next().copied().unwrap_or(0) as u32);
        Coder { seen: vec![[1 << 15, 0]; WAYS << ROOM], trust: vec![[0.35; WAYS]; 1024], odds, chance, low: 0, high: u32::MAX, code, from, out }
    }

    /// One yes or no (`yes` is only looked at when packing). `ways`: what each way goes by; `node`:
    /// which question it is; `who`: whose trust.
    fn bit(&mut self, yes: bool, ways: &[u32; WAYS], node: u32, who: usize) -> bool {
        let at: [usize; WAYS] = from_fn(|k| k << ROOM | ((ways[k].wrapping_add(node.wrapping_mul(0x9E37_79B1))).wrapping_mul(0x2545_F491) >> (32 - ROOM)) as usize);
        let odds: [f32; WAYS] = from_fn(|k| self.odds[self.seen[at[k]][0] as usize >> 4]);
        let trust = &mut self.trust[who];
        let sum: f32 = odds.iter().zip(trust.iter()).map(|(o, t)| o * t).sum();
        let p = self.chance[((sum + 12.0) * (STEPS as f32 / 24.0)).clamp(0.0, STEPS as f32 - 1.0) as usize];
        let mid = self.low + ((self.high - self.low) as u64 * ((p * 65536.0) as u64).clamp(1, 65535) >> 16) as u32;
        let yes = if self.out.is_some() { yes } else { self.code <= mid };
        if yes { self.high = mid } else { self.low = mid + 1 }
        while (self.low ^ self.high) >> 24 == 0 {
            if let Some(out) = &mut self.out { out.push((self.high >> 24) as u8) }
            self.code = self.code << 8 | self.from.next().copied().unwrap_or(0) as u32;
            (self.low, self.high) = (self.low << 8, self.high << 8 | 255);
        }
        let off = (yes as u8 as f32 - p) * 0.004;
        trust.iter_mut().zip(&odds).for_each(|(t, o)| *t += off * o);
        for i in at {
            let [p, n] = &mut self.seen[i];
            let to = if yes { 65535.0 } else { 0.0 };
            *p = (*p as f32 + (to - *p as f32) / (*n as f32 + 1.6)) as u16;
            *n = (*n + 1).min(60);
        }
        yes
    }

    /// `n` yes or no's that make a number.
    fn number(&mut self, value: u32, n: u32, ways: &[u32; WAYS], first: u32) -> u32 {
        let got = (0..n).rev().fold(1, |m, b| m << 1 | self.bit(value >> b & 1 == 1, ways, first + m, (first + m) as usize) as u32);
        got - (1 << n)
    }
}

/// Every cell (its letter, and its color above that), in order; `cells`: when packing, what they are.
fn run(c: &mut Coder, (w, h, frames): (usize, usize, usize), cells: Option<&[u16]>) -> Vec<u16> {
    let (area, all) = (w * h, w * h * frames);
    let mut got: Vec<u16> = Vec::with_capacity(all);
    for i in 0..all {
        let (x, y) = (i % w, i % area / w);
        let is = cells.map_or(0, |c| c[i]);
        let near = |there: bool, back: usize| if there && back <= i { got[i - back] as u32 } else { 0 };
        let (left, up) = (near(x > 0, 1), near(y > 0, w));
        let (up_left, up_right) = (near(x > 0 && y > 0, w + 1), near(x + 1 < w && y > 0, w - 1));
        let (was, before) = (near(true, area), near(true, 2 * area));
        let (was_right, was_down) = (near(x + 1 < w, area - 1), near(y + 1 < h, area - w));
        let still = (left == near(x > 0, area + 1)) as u32 | ((up == near(y > 0, area + w)) as u32) << 1;
        let mix = |by: [u32; 4]| by.iter().fold(7u32, |z, v| (z ^ v).wrapping_mul(0x0100_0193).rotate_left(11));
        let mut ways = [[was, still, 0, 0], [left, up, 0, 0], [was, left, 1, 0], [was, was_right, was_down, 0], [was, before, 2, 0], [left, up, up_left, up_right], [(i % area) as u32, 3, 0, 0], [was, up, left, was_right]].map(mix);
        if i >= area && c.bit(is as u32 == was, &ways, 0, still as usize) {
            got.push(was as u16);
            continue;
        }
        let letter = c.number(is as u32 & 255, 6, &ways, 64);
        let mut color = 0;
        // (the first letter is the blank: no color)
        if letter > 0 {
            ways[1] = left >> 8;
            ways[4] = 0;
            ways.iter_mut().for_each(|v| *v = (*v ^ letter).wrapping_mul(0x0100_0193).rotate_left(11));
            color = c.number(is as u32 >> 8, 8, &ways, 256);
        }
        got.push((letter | color << 8) as u16);
    }
    got
}

/// The sizes of a drawing, and where its cells begin.
fn sizes(all: &[u8]) -> ((usize, usize, usize), usize) {
    let n = |i: usize| u32::from_le_bytes(all[i * 4..][..4].try_into().unwrap()) as usize;
    ((n(0), n(1), n(3)), (7 + n(3) + n(4) + n(5)) * 4)
}

/// One of mig's own, as it goes over.
pub fn open(data: &[u8]) -> Vec<u8> {
    let (size, from) = sizes(data);
    let cells = run(&mut Coder::new(&data[from..], None), size, None);
    let mut all = data[..from].to_vec();
    all.extend(cells.iter().map(|c| *c as u8));
    all.resize(all.len() + cells.len(), 0);
    all.extend(cells.iter().map(|c| (c >> 8) as u8));
    miniz_oxide::deflate::compress_to_vec_zlib(&all, 7)
}

/// ... and back (at most 64 letters).
#[cfg(test)]
pub fn pack(zlib: &[u8]) -> Vec<u8> {
    let all = miniz_oxide::inflate::decompress_to_vec_zlib(zlib).unwrap();
    let (size, from) = sizes(&all);
    let (n, cells) = (size.0 * size.1 * size.2, &all[from..]);
    assert!(cells[..n].iter().all(|l| *l < 64) && cells[n..2 * n].iter().all(|l| *l == 0));
    let cells: Vec<u16> = (0..n).map(|i| cells[i] as u16 | (cells[2 * n + i] as u16) << 8).collect();
    let mut c = Coder::new(&[], Some(all[..from].to_vec()));
    run(&mut c, size, Some(&cells));
    let mut out = c.out.unwrap();
    out.extend(c.high.to_be_bytes());
    out
}
