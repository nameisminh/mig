//! A picture for the other one of the two, or from them: made small enough to go over, looked at
//! on the love page, saved. Or what a Python file draws in letters (pyart.rs). together.rs
//! carries it.

use std::borrow::Cow;
use std::time::Instant;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::convert::{self, Com};
use crate::events::{self, Event};
use crate::i18n::tr;
use crate::pyart::{self, Art};
use crate::{remote, together};

/// What a click on the picture's sheet does (Hit::LoveShot).
pub const CHOOSE: u8 = 0;
pub const SEND: u8 = 1;
pub const RUN: u8 = 2;
pub const SAVE: u8 = 3;
pub const AWAY: u8 = 4;

/// The most a picture weighs.
const MOST: usize = 200_000;

/// As it goes over, and small for the sheet (RGBA, no transparency); or letters that move.
pub struct Pic {
    data: Vec<u8>,
    pub art: Option<Art>,
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

impl Pic {
    fn new(w: u32, h: u32, rgba: &[u8], data: Vec<u8>) -> Pic {
        // (the sheet is not larger than this on any screen; made smaller well, once)
        let k = (1100.0 / w as f64).min(560.0 / h as f64).min(1.0);
        let (sw, sh) = (((w as f64 * k) as u32).max(1), ((h as f64 * k) as u32).max(1));
        let mut px = convert::shrink(w, h, rgba, sw, sh);
        px.chunks_exact_mut(4).for_each(|p| p[3] = 255);
        Pic { data, art: None, w: sw, h: sh, px }
    }

    /// One that came over.
    fn read(data: Vec<u8>) -> Option<Pic> {
        // (nothing but a JPEG, or packed letters, is opened)
        if data.first() == Some(&0x78) {
            return Art::read(&data).map(|art| Pic { data, art: Some(art), w: 0, h: 0, px: vec![] });
        }
        let _com = Com::new();
        let (w, h, px) = data.starts_with(&[0xFF, 0xD8, 0xFF]).then(|| convert::decode(&data, 3).ok()).flatten()?;
        Some(Pic::new(w, h, &px, data))
    }
}

/// What the sheet shows.
#[derive(Clone)]
pub struct View {
    /// its number at the server; None: chosen here
    pub n: Option<u64>,
    /// a Python file chosen here, and whether it (or Python, first: how far, percent) is on its way
    pub py: Option<String>,
    pub busy: bool,
    pub got: Option<u8>,
    /// None: on its way
    pub pic: Option<Arc<Pic>>,
    /// here since then
    pub since: Instant,
    /// sent, or saved
    pub done: bool,
    pub why: Cow<'static, str>,
}

impl Default for View {
    fn default() -> View {
        View { n: None, py: None, busy: false, got: None, pic: None, since: Instant::now(), done: false, why: "".into() }
    }
}

static VIEW: Mutex<Option<View>> = Mutex::new(None);
/// Goes up when another one is looked at: what was being made for the last one is dropped.
static TURN: AtomicU32 = AtomicU32::new(0);
/// The last few that came over: they open at once.
static KEPT: Mutex<Vec<(u64, Arc<Pic>)>> = Mutex::new(Vec::new());

pub fn view() -> Option<View> {
    VIEW.lock().unwrap().clone()
}

fn show(v: Option<View>) -> u32 {
    *VIEW.lock().unwrap() = v;
    TURN.fetch_add(1, Ordering::Relaxed) + 1
}

fn change(turn: u32, f: impl FnOnce(&mut View)) {
    if let Some(v) = VIEW.lock().unwrap().as_mut().filter(|_| TURN.load(Ordering::Relaxed) == turn) {
        f(v);
    }
    events::emit(Event::Redraw);
}

pub fn away() {
    show(None);
}

/// All of it goes (parted, signed out).
pub fn forget() {
    away();
    KEPT.lock().unwrap().clear();
}

// ---------------------------------------------------------------- one to send

pub fn choose(path: String) {
    if path.to_ascii_lowercase().ends_with(".py") {
        // (it is a program: not before it is said once more)
        show(Some(View { py: Some(path), ..View::default() }));
        return;
    }
    let turn = show(Some(View::default()));
    std::thread::spawn(move || {
        let _com = Com::new();
        // (at most 1280 px a side)
        match convert::load_rgba(&path) {
            Ok((w, h, mut px)) => {
                // (what is seen through is white, as in the JPEG)
                for p in px.chunks_exact_mut(4) {
                    let a = p[3] as u32;
                    p[..3].iter_mut().for_each(|v| *v = ((*v as u32 * a + 255 * (255 - a)) / 255) as u8);
                    p[3] = 255;
                }
                let pic = convert::jpg_under(w, h, px.clone(), MOST).map(|jpg| Arc::new(Pic::new(w, h, &px, jpg)));
                change(turn, |v| match pic {
                    Some(p) => v.pic = Some(p),
                    None => v.why = tr("Could not make it small enough", "Không thu nhỏ được ảnh này").into(),
                });
            }
            Err(e) => {
                events::log(&format!("love picture: {e}"));
                change(turn, |v| v.why = tr("Could not read that picture", "Không đọc được ảnh này").into());
            }
        }
    });
}

/// Run the Python file chosen (with Python fetched for it, the first time).
pub fn run() {
    let Some(was) = view().filter(|v| !v.busy) else { return };
    let Some(path) = was.py else { return };
    let turn = show(Some(View { py: Some(path.clone()), busy: true, ..View::default() }));
    std::thread::spawn(move || {
        let made = if pyart::ready() || pyart::fetch(&mut |p| change(turn, |v| v.got = Some(p))) {
            change(turn, |v| (v.got, v.since) = (None, Instant::now()));
            pyart::run(&path).map(Pic::read)
        } else {
            Err(tr("Could not fetch Python. Check the connection and try again.", "Chưa tải được Python. Kiểm tra mạng rồi bấm lại nhé.").into())
        };
        change(turn, |v| {
            (v.busy, v.got, v.since) = (false, None, Instant::now());
            match made {
                Ok(p) => v.pic = p.map(Arc::new),
                Err(why) => v.why = why,
            }
        });
    });
}

pub fn send() {
    let mut view = VIEW.lock().unwrap();
    let Some(v) = view.as_mut().filter(|v| v.n.is_none() && !v.done) else { return };
    let Some(pic) = &v.pic else { return };
    match together::send_pic(pic.data.clone()) {
        Ok(()) => (v.done, v.why) = (true, "".into()),
        Err(why) => v.why = why.into(),
    }
}

// ---------------------------------------------------------------- one that came

/// Look at a picture from the list, by its number at the server.
pub fn see(n: u64) {
    let pic = KEPT.lock().unwrap().iter().find(|k| k.0 == n).map(|k| k.1.clone());
    let ask = pic.is_none();
    show(Some(View { n: Some(n), pic, ..View::default() }));
    if ask && !together::fetch(n) {
        arrived(n, None, tr("No connection. Try again in a moment.", "Đang mất mạng. Lát nữa mở lại nhé."));
    }
}

/// The server's answer.
pub fn arrived(n: u64, data: Option<Vec<u8>>, why: &'static str) {
    let pic = data.and_then(Pic::read).map(Arc::new);
    if let Some(p) = &pic {
        let mut kept = KEPT.lock().unwrap();
        kept.retain(|k| k.0 != n);
        kept.push((n, p.clone()));
        let over = kept.len().saturating_sub(4);
        kept.drain(..over);
    }
    if let Some(v) = VIEW.lock().unwrap().as_mut().filter(|v| v.n == Some(n) && v.pic.is_none()) {
        v.why = if pic.is_some() { "" } else { why }.into();
        (v.pic, v.since) = (pic, Instant::now());
    }
    events::emit(Event::Redraw);
}

/// Into Downloads\mig, where what the phone sends goes too.
pub fn save() {
    let mut view = VIEW.lock().unwrap();
    let Some(v) = view.as_mut().filter(|v| !v.done) else { return };
    let Some(pic) = v.pic.as_ref().filter(|p| p.art.is_none()) else { return };
    match remote::downloads().ok_or_else(String::new).and_then(|dir| convert::write_unique(dir.as_ref(), tr("Love days", "Ngày yêu"), "jpg", &pic.data)) {
        Ok(_) => (v.done, v.why) = (true, tr("Saved in Downloads\\mig", "Đã lưu vào Downloads\\mig").into()),
        Err(e) => {
            events::log(&format!("love picture: {e}"));
            v.why = tr("Could not save it", "Chưa lưu được").into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_enough_to_go_and_opened_again() {
        let _com = Com::new();
        // (noise: the worst there is to make small)
        let mut n = 7u32;
        let px: Vec<u8> = (0..1280 * 960).flat_map(|_| { n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); let b = n.to_be_bytes(); [b[0], b[1], b[2], 255] }).collect();
        let jpg = convert::jpg_under(1280, 960, px, MOST).unwrap();
        assert!(jpg.len() <= MOST, "{}", jpg.len());
        let pic = Pic::read(jpg).unwrap();
        assert!(pic.w <= 1100 && pic.h <= 560 && pic.px.len() == (pic.w * pic.h * 4) as usize);
        for bad in [vec![], b"GIF89a".to_vec(), vec![0xFF, 0xD8, 0xFF, 0]] {
            assert!(Pic::read(bad).is_none());
        }
    }
}
