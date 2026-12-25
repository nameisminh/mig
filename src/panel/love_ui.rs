//! The page that counts days together, days single, or both: who, how long, what comes next, the
//! couple's own days, and things to do with a click (a kiss, a hug, sweet words). Its widget too.

use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::Instant;

use super::*;
use crate::calendar::Date;
use crate::love::{self, Kind};
use crate::together::{self, Status};

type Area = (f32, f32, f32, f32);

/// What lies over the page: nothing, the couple's days (being added to or removed), or joining
/// the two; and which part of a long list of days shows.
static SHEET: AtomicU8 = AtomicU8::new(0);
const DAYS: u8 = 1;
const LINK: u8 = 2;
static DAYS_PART: AtomicUsize = AtomicUsize::new(0);
/// "Part" or "Sign out" was clicked once: again, soon, does it.
static SURE: Mutex<Option<(Hit, Instant)>> = Mutex::new(None);
/// When the invitation was copied: its button says so for a moment.
static COPIED: Mutex<Option<Instant>> = Mutex::new(None);
/// What was just done (love::KISS…) and when: it plays for a moment.
static PLAY: Mutex<Option<(u8, Instant)>> = Mutex::new(None);
const PLAY_SECS: f32 = 1.9;
/// ... and who did it, when that was the other one: "Lan sent you a kiss".
static WHO: Mutex<Option<(String, Instant)>> = Mutex::new(None);

/// Sweet words or an idea (love::WORDS, love::IDEA), on show for a while.
#[derive(Clone)]
struct Line {
    what: u8,
    /// which of the lines mig knows; None: the other one sent it
    at: Option<usize>,
    text: String,
    /// copied, or sent to the other computer
    done: bool,
    since: Instant,
}
static LINE: Mutex<Option<Line>> = Mutex::new(None);
const LINE_SECS: u64 = 40;

pub fn love_days(open: bool) {
    SHEET.store(if open { DAYS } else { 0 }, Ordering::Relaxed);
    DAYS_PART.store(0, Ordering::Relaxed);
}

pub fn love_link(open: bool) {
    SHEET.store(if open { LINK } else { 0 }, Ordering::Relaxed);
    *SURE.lock().unwrap() = None;
}

pub fn love_copied() {
    *COPIED.lock().unwrap() = Some(Instant::now());
}

/// A click on "Part", "Sign out" or "Delete": true the second time (a double click is one).
pub fn love_sure(hit: Hit) -> bool {
    let mut sure = SURE.lock().unwrap();
    let since = sure.filter(|(h, _)| *h == hit).map(|(_, t)| t.elapsed().as_millis());
    if since.is_some_and(|ms| ms < 500) {
        return false;
    }
    let yes = since.is_some_and(|ms| ms < 5000);
    *sure = if yes { None } else { Some((hit, Instant::now())) };
    yes
}

pub fn love_days_on() {
    DAYS_PART.fetch_add(1, Ordering::Relaxed);
}

/// A click on one of the page's buttons (love::HEART…).
pub fn love_touch(what: u8) {
    if what < love::WORDS {
        *PLAY.lock().unwrap() = Some((what, Instant::now()));
        return;
    }
    let mut line = LINE.lock().unwrap();
    let (at, text) = love::line(what == love::IDEA, line.as_ref().filter(|l| l.what == what).and_then(|l| l.at));
    *line = Some(Line { what, at: Some(at), text: text.into(), done: false, since: Instant::now() });
}

/// Something came from the other computer: on the page, not behind the sheet that joined them.
pub fn love_got(what: u8, text: &str, who: &str) {
    let _ = SHEET.compare_exchange(LINK, 0, Ordering::Relaxed, Ordering::Relaxed);
    if what >= love::WORDS {
        return love_words(text);
    }
    love_touch(what);
    *WHO.lock().unwrap() = Some((who.into(), Instant::now()));
}

/// Words from the other computer.
pub fn love_words(text: &str) {
    *LINE.lock().unwrap() = Some(Line { what: love::WORDS, at: None, text: text.into(), done: false, since: Instant::now() });
}

/// The words on show are taken along (true) or put away: what they are, the words, and whether
/// they go to the other computer (else to the clipboard).
pub fn love_line(take: bool) -> Option<(u8, String, bool)> {
    let mut line = LINE.lock().unwrap();
    let l = line.as_mut()?;
    l.done = true;
    let out = (l.what, l.text.clone(), sends(l));
    if !take {
        *line = None;
    }
    Some(out)
}

fn sends(l: &Line) -> bool {
    l.at.is_some() && together::joined()
}

/// What plays now, and how far it is (0..1).
fn playing() -> Option<(u8, f32)> {
    let (what, at) = (*PLAY.lock().unwrap())?;
    let t = at.elapsed().as_secs_f32() / PLAY_SECS;
    if t >= 1.0 || crate::sys::reduce_motion() {
        return None;
    }
    motion_keep();
    Some((what, t))
}

pub(super) fn love_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let (year, month, day, _) = cx.info.ymd;
    if year == 0 {
        return;
    }
    let today = (year, month, day);
    let wide = w >= 420.0;
    let mode = love::mode();
    match SHEET.load(Ordering::Relaxed) {
        DAYS if mode != 1 => return days_sheet(c, cx, today, (x, y, w, h), a, hits),
        LINK => return link_sheet(c, cx, (x, y, w, h), a, hits),
        _ => {}
    }
    // ---- what is counted, and the way to join another computer
    let kw = ((w - 68.0) / 3.0).min(130.0);
    let x0 = x + (w - kw * 3.0) / 2.0;
    let (hit, bx, status) = (Hit::LoveLink(true), x + w - 14.0, together::status());
    if mode != 1 || status != Status::Out {
        c.circle(bx, y + 13.0, 13.0, WHITE, a * mix(0.07, 0.18, cx.hv(hit)));
        ic(c, '\u{E71B}', "&", bx, y + 13.0, 12.0, WHITE, a * 0.85);
        if !matches!(status, Status::Out | Status::Alone) {
            c.circle(bx + 9.0, y + 4.0, 3.5, if status == Status::Online { GREEN } else { [150, 150, 158] }, a);
        }
        hits.add(bx - 15.0, y - 2.0, 30.0, 30.0, hit);
    }
    c.rrect(x0, y, kw * 3.0, 26.0, 13.0, WHITE, a * 0.07);
    let (pos, lit) = pill(mkey("love", 0), Some(mode as usize));
    c.rrect(x0 + kw * pos + 2.0, y + 2.0, kw - 4.0, 22.0, 11.0, WHITE, a * 0.2 * lit);
    for (i, t) in [tr("In love", "Đang yêu"), tr("Single", "Độc thân"), tr("Both", "Cả hai")].into_iter().enumerate() {
        let hit = Hit::LoveMode(i as u8);
        home::bold(c, t, x0 + kw * (i as f32 + 0.5), y + 13.0, 12.0, 0.5, 0.5, WHITE, a * if mode as usize == i { 1.0 } else { mix(0.55, 0.85, cx.hv(hit)) });
        hits.add(x0 + kw * i as f32, y - 2.0, kw, 30.0, hit);
    }
    let (y, h) = (y + 36.0, h - 36.0);
    let gap = 20.0;
    let play = playing();
    if mode == 2 {
        // ---- both: a card each, what comes next under them
        let cw = (w - 10.0) / 2.0;
        let ch = if wide { 150.0 } else { 132.0 };
        for (i, kind) in [Kind::Love, Kind::Single].into_iter().enumerate() {
            let cx0 = x + i as f32 * (cw + 10.0);
            // (the one that ended is a memory, dimmer)
            let on = kind.now(today).is_none_or(|n| n.1.is_none());
            c.rrect(cx0, y, cw, ch, 16.0, kind.color(), a * if on { 0.13 } else { 0.06 });
            let k = if on { a } else { a * 0.6 };
            ic(c, kind.icon(), "\u{2665}", cx0 + cw / 2.0, y + 18.0, 15.0, kind.color(), k);
            counter(c, cx, kind, today, (cx0 + cw / 2.0, y + 32.0, cw - 16.0), if wide { 36.0 } else { 26.0 }, k, hits);
            if kind == Kind::Love && on && kind.since().is_some() {
                hits.add(cx0 + cw / 2.0 - 18.0, y + 4.0, 36.0, 28.0, Hit::LoveTouch(love::HEART));
                if wide {
                    touches(c, cx, today, (cx0 + 14.0, y + ch - 33.0, cw - 28.0, 26.0), a, hits);
                }
            }
        }
        let (ly, lh) = (y + ch + 10.0, h - ch - 10.0);
        if wide {
            list(c, cx, today, (x, ly, w * 0.52, lh), a, hits);
            choices(c, cx, (x + w * 0.52 + gap, ly + 18.0, w * 0.48 - gap), a, hits);
        } else {
            // (its two switches are with the days: there is no room here)
            list(c, cx, today, (x, ly, w, lh), a, hits);
        }
        hearts(c, play, (x + cw / 2.0, y + 18.0), None, a);
        said(c, cx, (x, y, cw, ch), a, hits);
        return;
    }
    // ---- one: who on the left, what comes next on the right
    let kind = if mode == 1 { Kind::Single } else { Kind::Love };
    let lw = if wide { (w * 0.52).floor() } else { w };
    let r = if wide { 32.0 } else { 23.0 };
    let (mid, cy) = (x + lw / 2.0, y + r + 3.0);
    let apart = couple(c, cx, kind, (mid, cy, lw), r, play, a, hits);
    let bottom = counter(c, cx, kind, today, (mid, cy + r + 30.0, lw - 16.0), if wide { 48.0 } else { 32.0 }, a, hits);
    let play_it = kind == Kind::Love && kind.since().is_some();
    if wide {
        let nx = x + lw + gap;
        c.rect(x + lw + gap / 2.0, y + 4.0, 1.0, h - 8.0, WHITE, a * 0.09);
        list(c, cx, today, (nx, y, w - lw - gap, h - 76.0), a, hits);
        choices(c, cx, (nx, y + h - 68.0, w - lw - gap), a, hits);
        if play_it {
            touches(c, cx, today, (x + 2.0, y + h - 46.0, lw - 8.0, 42.0), a, hits);
        }
    } else if play_it {
        touches(c, cx, today, (x, y + h - 42.0, w, 40.0), a, hits);
        list(c, cx, today, (x, bottom + 4.0, w, y + h - 46.0 - bottom - 4.0), a, hits);
    } else {
        list(c, cx, today, (x, bottom + 6.0, w, y + h - 74.0 - bottom - 6.0), a, hits);
        choices(c, cx, (x, y + h - 68.0, w), a, hits);
    }
    hearts(c, play, (mid, cy), (kind == Kind::Love).then_some((mid - apart, mid + apart)), a);
    said(c, cx, (x, cy + r + 24.0, lw - if wide { 4.0 } else { 0.0 }, bottom - cy - r - 20.0), a, hits);
}

/// The two of them with a heart between (or the one): pictures, names. They come together for a
/// kiss or a hug. How far each is from the middle.
fn couple(c: &mut Canvas, cx: &Ctx, kind: Kind, (mid, cy, room): (f32, f32, f32), r: f32, play: Option<(u8, f32)>, a: f32, hits: &mut Hits) -> f32 {
    if kind == Kind::Single {
        face(c, cx, false, (mid, cy, r), 0.0, a, hits);
        name_field(c, cx, love::NAME_A, tr("Your name", "Tên bạn"), (mid, cy + r + 14.0, room * 0.6), a, hits);
        return 0.0;
    }
    let apart = (room * 0.31).min(3.0 * r);
    // there quickly, a while together, and back
    let ease = |k: f32| { let k = k.clamp(0.0, 1.0); k * k * (3.0 - 2.0 * k) };
    let met = |t: f32| ease(t / 0.22) - ease((t - 0.68) / 0.32);
    let (near, up) = match play {
        Some((love::KISS, t)) => (met(t) * (apart - r - 2.0), met(t)),
        Some((love::HUG, t)) => (met(t) * (apart - r * 0.72), met(t)),
        _ => (0.0, 0.0),
    };
    for second in [false, true] {
        let side = if second { 1.0 } else { -1.0 };
        let px = mid + side * apart;
        face(c, cx, second, (px, cy, r), -side * near, a, hits);
        let (id, hint) = if second { (love::NAME_B, tr("Their name", "Tên người ấy")) } else { (love::NAME_A, tr("Your name", "Tên bạn")) };
        name_field(c, cx, id, hint, (px, cy + r + 14.0, (apart * 1.7).min(room / 2.0 - 10.0)), a, hits);
    }
    let heart = Hit::LoveTouch(love::HEART);
    ic(c, love::IC_HEART, "\u{2665}", mid, cy - up * r * 0.75, (r * 0.8) * (bump(cx, heart) + 0.08 * cx.hv(heart) - 0.25 * up), love::COLOR, a);
    hits.add(mid - 20.0, cy - 20.0, 40.0, 40.0, heart);
    apart
}

/// Hearts for what was just done: they rise from the heart, or fly from one face to the other.
fn hearts(c: &mut Canvas, play: Option<(u8, f32)>, (mx, my): (f32, f32), faces: Option<(f32, f32)>, a: f32) {
    let who = WHO.lock().unwrap().clone().filter(|w| w.1.elapsed().as_secs() < 4);
    if let Some((who, _)) = who {
        let who = c.fit(&who, 12.0, 220.0);
        // (between the two names; with no faces, over the heart: the count is under it)
        let (w, y) = (c.text_width(&who, 12.0) + 24.0, my + if faces.is_some() { 38.0 } else { 0.0 });
        c.rrect(mx - w / 2.0, y - 12.0, w, 24.0, 12.0, love::COLOR, a);
        c.text(&who, mx, y, 12.0, 0.5, 0.5, BLACK, a);
    }
    let Some((what, t)) = play else { return };
    let n = if what == love::HEART { 16 } else { 11 };
    for i in 0..n {
        // (spread evenly but not in a row: the golden ratio)
        let spot = (i as f32 * 0.618).fract();
        let late = i as f32 * 0.4 / n as f32;
        let u = (t - late) / 0.6;
        if !(0.0..1.0).contains(&u) {
            continue;
        }
        let (px, py) = match faces.filter(|_| what == love::MISS) {
            Some((from, to)) => (mix(from, to, u), my - (std::f32::consts::PI * u).sin() * (18.0 + 26.0 * spot)),
            None => (mx + (spot - 0.5) * 110.0 * (0.35 + 0.65 * u) + (u * 7.0 + i as f32).sin() * 4.0, my - 8.0 - u * (45.0 + 30.0 * spot)),
        };
        // (three sizes: each is drawn once and kept)
        let px_size = [9.0, 12.0, 16.0][i % 3];
        let col = if i % 4 == 1 { [255, 160, 185] } else { love::COLOR };
        ic(c, love::IC_HEART, "\u{2665}", px, py, px_size, col, a * (u * 6.0).min(1.0) * (1.0 - u * u));
    }
}

/// The buttons for the two of them; with room, their names under them.
fn touches(c: &mut Canvas, cx: &Ctx, today: Date, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let all = [
        (love::KISS, "\u{1F48B}", tr("Kiss", "Hôn")),
        (love::HUG, "\u{1F917}", tr("Hug", "Ôm")),
        (love::MISS, "\u{1F4AD}", tr("Miss you", "Nhớ")),
        (love::WORDS, "\u{1F48C}", tr("Say it", "Lời yêu")),
        (love::IDEA, "\u{1F3B2}", tr("Date idea", "Hẹn hò")),
    ];
    let (now, _) = love::touches(today);
    let gap = 5.0;
    let bw = (w - gap * (all.len() - 1) as f32) / all.len() as f32;
    let named = h >= 36.0;
    for (i, (what, sign, name)) in all.into_iter().enumerate() {
        let hit = Hit::LoveTouch(what);
        let bx = x + i as f32 * (bw + gap);
        let k = bump(cx, hit);
        c.rrect(bx, y, bw, h, 11.0f32.min(h / 2.0), love::COLOR, a * mix(0.13, 0.28, cx.hv(hit)));
        c.text(sign, bx + bw / 2.0, y + if named { h * 0.36 } else { h / 2.0 }, 18.0 * k, 0.5, 0.5, WHITE, a * 0.95);
        if named {
            c.text(&c.fit(name, 9.5, bw - 2.0), bx + bw / 2.0, y + h - 9.0, 9.5, 0.5, 0.5, WHITE, a * 0.75);
        } else {
            c.say(name, bx + 4.0, y + h / 2.0, bw - 8.0);
        }
        // how many today
        if let Some(n) = now.get(i).filter(|n| **n > 0) {
            c.text(&n.to_string(), bx + bw - 4.0, y + 8.0, 8.5, 1.0, 0.5, love::COLOR, a);
        }
        hits.add(bx, y, bw, h, hit);
    }
}

/// The words to send, or the idea, in a bubble over the count.
fn said(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let Some(l) = LINE.lock().unwrap().clone().filter(|l| l.since.elapsed().as_secs() < LINE_SECS) else { return };
    let h = h.max(106.0);
    c.rrect(x, y, w, h, 16.0, BLACK, a);
    c.rrect(x, y, w, h, 16.0, love::COLOR, a * 0.24);
    hits.add(x, y, w, h, Hit::LoveLine(false));
    let lines = ask_ui::wrap(c, &l.text, 13.0, w - 28.0, 3);
    let top = y + (h - 34.0) / 2.0 - (lines.len() as f32 - 1.0) * 9.0;
    for (i, t) in lines.iter().enumerate() {
        c.text(t, x + w / 2.0, top + i as f32 * 18.0, 13.0, 0.5, 0.5, WHITE, a);
    }
    let take = match (sends(&l), l.done) {
        (true, false) => tr("Send", "Gửi"),
        (true, true) => tr("Sent", "Đã gửi"),
        (false, false) => tr("Copy", "Chép"),
        (false, true) => tr("Copied", "Đã chép"),
    };
    let bw = (w - 34.0) / 2.0;
    let (other, hit) = if l.at.is_some() { (tr("Another", "Câu khác"), Hit::LoveTouch(l.what)) } else { (tr("Close", "Đóng"), Hit::LoveLine(false)) };
    button(c, cx, take, x + 14.0, y + h - 34.0, bw, 26.0, Hit::LoveLine(true), true, a, hits);
    button(c, cx, other, x + 20.0 + bw, y + h - 34.0, bw, 26.0, hit, false, a, hits);
}

/// A sheet's head: its name, and the way back. Where the space for more ends.
fn sheet_head(c: &mut Canvas, cx: &Ctx, name: &str, back: Hit, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> f32 {
    home::bold(c, name, x + 2.0, y + 13.0, 14.0, 0.0, 0.5, WHITE, a);
    let done = tr("Done", "Xong");
    let dw = c.text_width(done, 12.0) + 26.0;
    c.rrect(x + w - dw, y, dw, 26.0, 13.0, cx.accent, a * mix(0.85, 1.0, cx.hv(back)));
    home::bold(c, done, x + w - dw / 2.0, y + 13.0, 12.0, 0.5, 0.5, BLACK, a);
    hits.add(x + w - dw, y - 2.0, dw, 30.0, back);
    x + w - dw - 8.0
}

/// Joining the other one: an account first (the same on every device of one's own), then an
/// invitation made here, or theirs pasted.
fn link_sheet(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    sheet_head(c, cx, tr("Join with your love", "Nối với người ấy"), Hit::LoveLink(false), (x, y, w), a, hits);
    let wide = w >= 420.0;
    let words = |c: &mut Canvas, t: &str, (x, y, w): (f32, f32, f32), k: f32| {
        let lines = ask_ui::wrap(c, t, 12.0, w, 3);
        lines.iter().enumerate().for_each(|(i, l)| c.text(l, x, y + i as f32 * 17.0, 12.0, 0.0, 0.5, WHITE, a * k));
        y + lines.len() as f32 * 17.0
    };
    // a field on a row of its own, with a button at its end
    let field = |c: &mut Canvas, which: u8, hint: &str, (x, y, w): (f32, f32, f32), hits: &mut Hits| {
        c.rrect(x, y, w, 36.0, 11.0, WHITE, a * 0.09);
        widget::edit_text(c, cx, which, &together::typed(which), hint, (x + 13.0, y + 18.0, w - 24.0), 13.0, 1.0, a, hits);
    };
    let mid = x + w / 2.0;
    let status = together::status();
    let sure = |hit: Hit| SURE.lock().unwrap().is_some_and(|(h, t)| h == hit && t.elapsed().as_secs() < 5);
    let copy = if COPIED.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 3) { tr("Copied", "Đã chép") } else { tr("Copy the link", "Chép link") };
    let part = if sure(Hit::LoveLeave) { tr("Click again to part", "Bấm lần nữa để ngắt") } else if status == Status::Waiting { tr("Cancel", "Huỷ") } else { tr("Part the two", "Ngắt kết nối") };
    // what went wrong, or that something is under way
    let (busy, why) = together::said();
    let told = |c: &mut Canvas, at: f32, y: f32| {
        let (t, color) = if sure(Hit::LoveErase) {
            (tr("The account is gone for good, and you two are parted. Click again to delete it.", "Tài khoản mất hẳn, không lấy lại được, và ngắt với người ấy. Bấm lần nữa để xoá."), [255, 179, 196])
        } else if busy {
            (tr("One moment…", "Đợi chút…"), WHITE)
        } else {
            (why.as_str(), [255, 179, 196])
        };
        ask_ui::wrap(c, t, 12.0, x + w - at - 6.0, 2).iter().enumerate().for_each(|(i, l)| c.text(l, at, y + i as f32 * 17.0, 12.0, 0.0, 0.5, color, a));
    };
    let foot = y + h - 11.0;
    let user = together::user();
    // a small button at the foot; where what stands before it ends
    let turn = |c: &mut Canvas, label: &str, hit: Hit, right: f32, hits: &mut Hits| {
        let bw = c.text_width(label, 11.0) + 22.0;
        button(c, cx, label, right - bw, foot - 11.0, bw, 22.0, hit, false, a, hits);
        right - bw - 8.0
    };
    let who = user.as_ref().map(|u| format!("{} {u}", tr("Account:", "Tài khoản:")));
    let foot_words = |c: &mut Canvas, right: f32| match &who {
        Some(t) => c.text(&c.fit(t, 11.0, right - x - 4.0), x + 2.0, foot, 11.0, 0.0, 0.5, WHITE, a * 0.6),
        None => c.text(&c.fit(tr("Your password never leaves this computer.", "Mật khẩu không rời máy này."), 10.5, right - x - 4.0), x + 2.0, foot, 10.5, 0.0, 0.5, WHITE, a * 0.45),
    };
    // a code in large digits, with a button to copy it
    let code_card = |c: &mut Canvas, code: &str, ty: f32, bw: f32, hits: &mut Hits| {
        let px = if wide { 17.0 } else { 14.0 };
        c.rrect(x, ty, w, 46.0, 14.0, love::COLOR, a * 0.16);
        home::bold(c, &c.fit(code, px, w - bw - 34.0), x + 14.0, ty + 23.0, px, 0.0, 0.5, WHITE, a);
        let copied = COPIED.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 3);
        button(c, cx, if copied { tr("Copied", "Đã chép") } else { tr("Copy", "Chép mã") }, x + w - bw - 8.0, ty + 8.0, bw, 30.0, Hit::LoveInvite, true, a, hits);
    };
    // ---- the other one forgot theirs: the code they left here
    if together::side() == together::HELP && together::joined() {
        let right = turn(c, tr("Back", "Quay lại"), Hit::LoveAside(together::FRONT), x + w, hits);
        let t = tr("Did your love forget the password? They open Love days, press “Forgot the password?” and type this name, this code and a new password. It works once. Give it to no one else.", "Người ấy quên mật khẩu? Bảo người ấy bấm “Quên mật khẩu?”, nhập tên và mã dưới đây cùng mật khẩu mới. Mã dùng một lần, chỉ đưa cho đúng người ấy.");
        let ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 4.0;
        match together::help() {
            Some((user, code)) => {
                c.text(&c.fit(&format!("{} {user}", tr("Account name:", "Tên đăng nhập:")), 13.0, w - 8.0), x + 2.0, ty + 6.0, 13.0, 0.0, 0.5, WHITE, a);
                code_card(c, &code, ty + 22.0, 104.0, hits);
            }
            None => drop(words(c, tr("No code yet: one of their devices has to open Love days once.", "Chưa có mã: máy của người ấy cần mở Ngày yêu một lần đã."), (x + 2.0, ty + 6.0, w - 8.0), 0.6)),
        }
        foot_words(c, right);
        return;
    }
    // ---- the other side: a new password with the recovery code; signed in, the account itself
    if together::side() == together::ACCOUNT {
        let new = tr("New password", "Mật khẩu mới");
        let mut right = turn(c, tr("Back", "Quay lại"), Hit::LoveAside(together::FRONT), x + w, hits);
        if user.is_none() {
            let t = tr("Still signed in on a device? Set a new password there, under Account. If not, use your recovery code, or your love's help: they press “Forgot theirs?” and give you a code.", "Còn máy nào đang đăng nhập thì đổi mật khẩu trong mục Tài khoản ở đó. Nếu không, dùng mã khôi phục, hoặc nhờ người ấy bấm “Người ấy quên mật khẩu?” để lấy mã cho bạn.");
            let mut ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 4.0;
            let fw = if wide { (w - 10.0) / 2.0 } else { w };
            let set = tr("Set the password", "Đặt mật khẩu");
            for (i, (which, hint)) in [(together::USER, tr("Account name", "Tên đăng nhập")), (together::REC, tr("Code (20 digits)", "Mã (20 số)")), (together::PASS, new)].into_iter().enumerate() {
                let right = wide && i == 1;
                field(c, which, hint, (if right { x + fw + 10.0 } else { x }, ty, fw), hits);
                ty += if wide && i == 0 { 0.0 } else { 42.0 };
            }
            let (bx, by) = if wide { (x + fw + 10.0, ty - 39.0) } else { (x, ty + 2.0) };
            button(c, cx, set, bx, by, 130.0, 30.0, Hit::LoveSign(false), true, a, hits);
            // (the narrow one has no room under it)
            if wide { told(c, x + 2.0, by + 50.0) } else { told(c, bx + 140.0, by + 7.0) }
        } else {
            let t = tr("Forgot the password? This code sets a new one. Keep it somewhere else, and give it to no one.", "Quên mật khẩu thì dùng mã này để đặt lại. Lưu nó ở chỗ khác, và đừng đưa cho ai.");
            let mut ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 4.0;
            let bw = 104.0;
            code_card(c, &together::recovery().unwrap_or_default(), ty, bw, hits);
            ty += 56.0;
            field(c, together::PASS, new, (x, ty, w - bw - 16.0), hits);
            button(c, cx, tr("Change it", "Đổi mật khẩu"), x + w - bw - 8.0, ty + 3.0, bw, 30.0, Hit::LoveSign(false), false, a, hits);
            told(c, x + 2.0, ty + 54.0);
            let out = if sure(Hit::LoveOut) { tr("Got the code? Click again", "Đã lưu mã chưa? Bấm lần nữa") } else { tr("Sign out", "Đăng xuất") };
            right = turn(c, out, Hit::LoveOut, right, hits);
            // (no room beside that question on the narrow one)
            if !sure(Hit::LoveOut) {
                let erase = if sure(Hit::LoveErase) { tr("Click again", "Bấm lần nữa") } else { tr("Delete", "Xoá tài khoản") };
                right = turn(c, erase, Hit::LoveErase, right, hits);
            }
        }
        foot_words(c, right);
        return;
    }
    match status {
        Status::Out => {
            let t = tr("An account of your own, the same on all your phones and computers. A kiss clicked here shows over there.", "Tài khoản riêng của bạn, dùng chung cho mọi điện thoại và máy tính của bạn. Bấm hôn, ôm ở đây thì bên kia hiện lên.");
            let mut ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 4.0;
            let fw = if wide { (w - 10.0) / 2.0 } else { w };
            field(c, together::USER, tr("Account name", "Tên đăng nhập"), (x, ty, fw), hits);
            if wide { field(c, together::PASS, tr("Password", "Mật khẩu"), (x + fw + 10.0, ty, fw), hits) } else {
                ty += 42.0;
                field(c, together::PASS, tr("Password", "Mật khẩu"), (x, ty, fw), hits);
            }
            ty += 46.0;
            let bw = ((w - 8.0) / 2.0).min(130.0);
            button(c, cx, tr("Sign in", "Đăng nhập"), x, ty, bw, 30.0, Hit::LoveSign(false), true, a, hits);
            button(c, cx, tr("Make an account", "Tạo tài khoản"), x + bw + 8.0, ty, bw, 30.0, Hit::LoveSign(true), false, a, hits);
            told(c, x + 2.0, ty + 48.0);
        }
        Status::Alone => {
            let t = tr("Send your love an invitation, or paste the one you got.", "Gửi link mời cho người ấy, hoặc dán link bạn nhận được.");
            let mut ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 8.0;
            c.rrect(x, ty, w, 58.0, 14.0, WHITE, a * 0.06);
            let bw = 120.0;
            c.text(&c.fit(tr("Invite your love", "Mời người ấy"), 12.0, w - bw - 40.0), x + 14.0, ty + 29.0, 12.0, 0.0, 0.5, WHITE, a * 0.8);
            button(c, cx, tr("Make a link", "Tạo link mời"), x + w - bw - 14.0, ty + 14.0, bw, 30.0, Hit::LoveInvite, true, a, hits);
            ty += 66.0;
            let bw = 84.0;
            field(c, together::CODE, tr("Got a link? Paste it here", "Có link mời? Dán vào đây"), (x, ty, w - bw - 8.0), hits);
            button(c, cx, tr("Join", "Kết nối"), x + w - bw, ty + 3.0, bw, 30.0, Hit::LoveJoin, false, a, hits);
            told(c, x + 2.0, ty + 54.0);
        }
        Status::Waiting => match together::link() {
            Some(link) => {
                let (bits, n) = crate::remote::qr(&link);
                // (as many whole pixels a square as fit, and no wider than that)
                let (room, squares) = (if wide { 196.0 } else { 140.0 }, (n + 8) as f32);
                let side = (room * c.scale / squares).floor().max(1.0) * squares / c.scale;
                let (qx, qy) = if wide { (x, y + 42.0) } else { (mid - side / 2.0, y + 36.0) };
                phone_ui::pairing_code(c, &bits, n, qx, qy, side, a);
                c.say(tr("The invitation as a QR code", "Link mời dạng mã QR"), qx, qy + side / 2.0, side);
                // beside the code, or under it
                let (tx, tw) = if wide { (qx + side + 20.0, w - side - 20.0) } else { (x, w) };
                let mut ty = if wide { qy + 10.0 } else { qy + side + 14.0 };
                let steps = [
                    (tr("Phone", "Điện thoại"), tr("scan the code in the mig app, or open the link.", "quét mã trong app mig, hoặc mở link.")),
                    (tr("Computer with mig", "Máy tính có mig"), tr("this same page, sign in, paste the link.", "mở đúng trang này, đăng nhập rồi dán link.")),
                ];
                for (who, how) in steps {
                    if wide {
                        home::bold(c, who, tx, ty, 13.0, 0.0, 0.5, WHITE, a);
                        ty = words(c, how, (tx, ty + 18.0, tw), 0.75) + 9.0;
                    } else {
                        c.text(&c.fit(&format!("{who}: {how}"), 11.5, tw), mid, ty, 11.5, 0.5, 0.5, WHITE, a * 0.8);
                        ty += 17.0;
                    }
                }
                let bw = ((tw - 8.0) / 2.0).min(120.0);
                let bx = if wide { tx } else { mid - bw - 4.0 };
                button(c, cx, copy, bx, ty, bw, 30.0, Hit::LoveInvite, true, a, hits);
                button(c, cx, part, bx + bw + 8.0, ty, bw, 30.0, Hit::LoveLeave, false, a, hits);
                if wide {
                    let t = if busy || why.is_empty() { tr("Waiting for them… The link works once.", "Đang chờ người ấy… Link dùng một lần.") } else { &why };
                    c.text(&c.fit(t, 12.0, tw), tx, ty + 46.0, 12.0, 0.0, 0.5, WHITE, a * 0.6);
                }
            }
            None => {
                let ty = words(c, tr("Connecting…", "Đang kết nối…"), (x + 2.0, y + 50.0, w - 8.0), 0.7) + 8.0;
                button(c, cx, part, x, ty, 110.0, 30.0, Hit::LoveLeave, false, a, hits);
                told(c, x + 2.0, ty + 48.0);
            }
        },
        _ => {
            let on = status == Status::Online;
            let ty = y + 44.0;
            c.rrect(x, ty, w, 58.0, 14.0, love::COLOR, a * if on { 0.2 } else { 0.1 });
            ic(c, love::IC_HEART, "\u{2665}", x + 24.0, ty + 29.0, 18.0, love::COLOR, a);
            home::bold(c, &c.fit(&together::mate(), 14.0, w - 90.0), x + 46.0, ty + 20.0, 14.0, 0.0, 0.5, WHITE, a);
            let how = if on { tr("joined with you", "đang nối với bạn") } else { tr("no connection: what you send waits", "mất mạng, bạn gửi gì sẽ chờ") };
            c.text(&c.fit(how, 11.5, w - 80.0), x + 46.0, ty + 39.0, 11.5, 0.0, 0.5, WHITE, a * 0.7);
            c.circle(x + w - 20.0, ty + 29.0, 5.0, if on { GREEN } else { [150, 150, 158] }, a);
            let t = tr("Kisses, hugs, hearts and sweet words go over, and so do the day and the days to remember. Pictures stay here.", "Hôn, ôm, thả tim, lời yêu sẽ hiện ở bên kia. Ngày yêu và các ngày quan trọng giống nhau ở hai bên. Ảnh thì không gửi.");
            let ty = words(c, t, (x + 2.0, ty + 76.0, w - 8.0), 0.7) + 4.0;
            let help = tr("Forgot theirs?", "Người ấy quên mật khẩu?");
            let hw = c.text_width(help, 12.0) + 36.0;
            button(c, cx, help, x, ty, hw, 30.0, Hit::LoveAside(together::HELP), false, a, hits);
            let bw = c.text_width(part, 12.0) + 36.0;
            button(c, cx, part, x + hw + 8.0, ty, bw, 30.0, Hit::LoveLeave, false, a, hits);
            told(c, x + 2.0, ty + 48.0);
        }
    }
    let label = if user.is_some() { tr("Account", "Tài khoản") } else { tr("Forgot the password?", "Quên mật khẩu?") };
    let right = turn(c, label, Hit::LoveAside(together::ACCOUNT), x + w, hits);
    foot_words(c, right);
}

/// The couple's own days: type one, take one away; the others that come are there to see.
fn days_sheet(c: &mut Canvas, cx: &Ctx, today: Date, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let wide = w >= 420.0;
    let own = love::days();
    let mut rows: Vec<(Option<usize>, love::Party)> = own.iter().enumerate().map(|(i, d)| (Some(i), d.party(today))).collect();
    if let Some(since) = Kind::Love.since() {
        rows.extend(love::coming(Kind::Love, since, today, love::from_one()).into_iter().map(|p| (None, p)));
    }
    rows.sort_by_key(|r| r.1.2);
    // ---- the head: done, and the next part of a long list
    let right = sheet_head(c, cx, tr("Days to remember", "Ngày quan trọng"), Hit::LoveDays(false), (x, y, w), a, hits);
    // ---- a new one, typed as a line
    let fy = y + 36.0;
    let add = tr("Add", "Thêm");
    let aw = c.text_width(add, 12.0) + 28.0;
    c.rrect(x, fy, w - aw - 8.0, 32.0, 11.0, WHITE, a * 0.09);
    let hint = tr("First kiss 20/3/2023", "Nụ hôn đầu 20/3/2023");
    widget::edit_text(c, cx, love::NEW_DAY, &love::text(love::NEW_DAY), hint, (x + 13.0, fy + 16.0, w - aw - 34.0), 13.0, 1.0, a, hits);
    button(c, cx, add, x + w - aw, fy, aw, 32.0, Hit::LoveDayAdd, false, a, hits);
    let mut top = fy + 42.0;
    if own.len() < 3 {
        let mut bx = x;
        for (i, name) in love::names().into_iter().enumerate() {
            let hit = Hit::LoveDayName(i as u8);
            let bw = c.text_width(name, 11.0) + 20.0;
            if bx + bw > x + w {
                break;
            }
            c.rrect(bx, top, bw, 22.0, 11.0, love::COLOR, a * mix(0.14, 0.3, cx.hv(hit)));
            c.text(name, bx + bw / 2.0, top + 11.0, 11.0, 0.5, 0.5, WHITE, a * 0.9);
            hits.add(bx, top - 2.0, bw, 26.0, hit);
            bx += bw + 6.0;
        }
        top += 32.0;
    }
    // ---- all that come, the nearest first
    let bottom = if wide { y + h } else { choices(c, cx, (x, y + h - 68.0, w), a, hits); y + h - 72.0 };
    let (row, cols, gap) = (40.0, if wide { 2 } else { 1 }, 8.0);
    let tw = (w - gap * (cols as f32 - 1.0)) / cols as f32;
    let fit = ((bottom - top) / row).floor().max(1.0) as usize * cols;
    let parts = rows.len().div_ceil(fit).max(1);
    let part = DAYS_PART.load(Ordering::Relaxed) % parts;
    if parts > 1 {
        let t = format!("{}/{parts}", part + 1);
        let (bw, hit) = (c.text_width(&t, 11.0) + 34.0, Hit::LoveDaysMore);
        let bx = right - bw;
        c.rrect(bx, y, bw, 26.0, 13.0, WHITE, a * mix(0.07, 0.16, cx.hv(hit)));
        c.text(&t, bx + 12.0, y + 13.0, 11.0, 0.0, 0.5, WHITE, a * 0.8);
        ic(c, '\u{E76C}', ">", bx + bw - 13.0, y + 13.0, 8.5, WHITE, a * 0.8);
        hits.add(bx, y - 2.0, bw, 30.0, hit);
    }
    for (i, (which, party)) in rows.iter().skip(part * fit).take(fit).enumerate() {
        let (bx, by) = (x + (i % cols) as f32 * (tw + gap), top + (i / cols) as f32 * row);
        let del = which.map(|w| Hit::LoveDayDel(w as u8));
        day_row(c, Kind::Love, party, (bx, by, tw - if del.is_some() { 26.0 } else { 0.0 }, row - 6.0), true, a);
        if let Some(hit) = del {
            let (mx, my) = (bx + tw - 11.0, by + (row - 6.0) / 2.0);
            c.circle(mx, my, 10.0, WHITE, a * mix(0.05, 0.2, cx.hv(hit)));
            ic(c, '\u{E711}', "x", mx, my, 8.0, WHITE, a * mix(0.5, 1.0, cx.hv(hit)));
            hits.add(mx - 13.0, my - 15.0, 26.0, 30.0, hit);
        }
    }
}

/// The widget: who, how long, what comes next. A click on it opens the page.
pub(super) fn love_card(c: &mut Canvas, cx: &Ctx, pin: u8, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let (year, month, day, _) = cx.info.ymd;
    if year == 0 {
        return;
    }
    let today = (year, month, day);
    let (wide, gap) = (w >= 420.0, 8.0);
    let th = if wide { 158.0 } else { 136.0 };
    let play = playing();
    let kinds = love::kinds();
    let tw = (w - gap * (kinds.len() - 1) as f32) / kinds.len() as f32;
    for (i, kind) in kinds.iter().enumerate() {
        let bx = x + i as f32 * (tw + gap);
        let on = kind.now(today).is_none_or(|n| n.1.is_none());
        tiles::tile(c, (bx, y, tw, th), kind.color(), if on { a } else { a * 0.6 });
        hits.add(bx, y, tw, th, Hit::LoveOpen);
        widget::widget_head(c, kind.icon(), if *kind == Kind::Love { tr("Love days", "Ngày yêu") } else { tr("Single days", "Ngày độc thân") }, kind.color(), (bx, y), a);
        if kinds.len() == 1 {
            // the faces on the left, the count on the right
            let r = if wide { 30.0 } else { 19.0 };
            let half = tw * if wide { 0.5 } else { 0.46 };
            let cy = y + 34.0 + r + if wide { 8.0 } else { 6.0 };
            let mid = bx + half / 2.0 + 4.0;
            let apart = couple(c, cx, *kind, (mid, cy, half), r, play, a, hits);
            counter(c, cx, *kind, today, (bx + half + (tw - half) / 2.0, y + 32.0, tw - half - 10.0), if wide { 44.0 } else { 28.0 }, a, hits);
            hearts(c, play, (mid, cy), (*kind == Kind::Love).then_some((mid - apart, mid + apart)), a);
        } else {
            counter(c, cx, *kind, today, (bx + tw / 2.0, y + 34.0, tw - 16.0), if wide { 36.0 } else { 26.0 }, if on { a } else { a * 0.6 }, hits);
        }
        if wide && on && *kind == Kind::Love && kind.since().is_some() {
            let (tx, room) = if kinds.len() == 1 { (bx + tw / 2.0 + 4.0, tw / 2.0 - 18.0) } else { (bx + 14.0, tw - 28.0) };
            touches(c, cx, today, (tx, y + th - 38.0, room, 28.0), a, hits);
            said(c, cx, (tx - 6.0, y + 30.0, room + 12.0, th - 38.0), a, hits);
            if kinds.len() == 2 {
                hearts(c, play, (bx + tw / 2.0, y + 40.0), None, a);
            }
        }
    }
    widget::pin_chip(c, cx, crate::widgets::LOVE, pin, x + w - 9.0, y + 17.0, a, hits);
    let ly = y + th + gap;
    list(c, cx, today, (x + 2.0, ly, w - 4.0, h - th - gap), a, hits);
}

/// How long: the number, in years and months, since when (a click types the day). Its bottom.
fn counter(c: &mut Canvas, cx: &Ctx, kind: Kind, today: Date, (mid, y, room): (f32, f32, f32), big: f32, a: f32, hits: &mut Hits) -> f32 {
    let hint = tr("dd/mm/yyyy", "ngày/tháng/năm");
    let Some(since) = kind.since() else {
        // not begun: only the day is asked for
        let ask = if kind == Kind::Love { tr("Together since which day?", "Yêu nhau từ ngày nào?") } else { tr("Single since which day?", "Độc thân từ ngày nào?") };
        c.text(&c.fit(ask, 13.0, room), mid, y + 14.0, 13.0, 0.5, 0.5, WHITE, a * 0.9);
        let fw = 142.0f32.min(room);
        c.rrect(mid - fw / 2.0, y + 30.0, fw, 30.0, 10.0, WHITE, a * 0.10);
        widget::edit_text(c, cx, kind.field(), "", hint, (mid - fw / 2.0 + 13.0, y + 45.0, fw - 26.0), 13.0, 1.0, a, hits);
        c.text(if kind == Kind::Single || !together::joined() { tr("Kept only on this computer", "Chỉ lưu trên máy này") } else { tr("The same for both of you", "Dùng chung cho hai người") }, mid, y + 76.0, 10.5, 0.5, 0.5, WHITE, a * 0.45);
        return y + 86.0;
    };
    let (n, end) = kind.now(today).unwrap_or_default();
    let number = love::grouped(n);
    let word = match (n < 0, kind) {
        (true, _) => tr("days to go", "ngày nữa"),
        (_, Kind::Love) => tr("days", "ngày yêu"),
        _ => tr("days", "ngày độc thân"),
    };
    // the word after the number, or under it where there is no room
    let wpx = if big > 40.0 { 14.0 } else { 11.5 };
    let (nw, ww) = (c.text_width(&number, big), c.text_width(word, wpx));
    let beside = nw + 7.0 + ww <= room;
    let ny = y + big * 0.5;
    let nx = mid - if beside { (nw + 7.0 + ww) / 2.0 } else { nw / 2.0 };
    home::bold(c, &number, nx, ny, big, 0.0, 0.5, WHITE, a);
    let mut y = ny + big * 0.5 + 11.0;
    if beside {
        c.text(word, nx + nw + 7.0, ny + big * 0.18, wpx, 0.0, 0.5, WHITE, a * 0.7);
    } else {
        c.text(word, mid, y - 4.0, wpx, 0.5, 0.5, WHITE, a * 0.7);
        y += 12.0;
    }
    let long = if n < 0 { String::new() } else { love::span_text(since, end.unwrap_or(today)) };
    if !long.is_empty() {
        c.text(&c.fit(&long, 12.5, room), mid, y, 12.5, 0.5, 0.5, kind.color(), a);
        y += 20.0;
    }
    let label = if n < 0 { tr("from", "vào") } else { tr("since", "từ") };
    let date = day_text(since);
    let (tw, dw) = (c.text_width(label, 12.0), c.text_width(&date, 12.0).max(66.0));
    let sx = mid - (tw + 6.0 + dw) / 2.0;
    c.text(label, sx, y, 12.0, 0.0, 0.5, WHITE, a * 0.6);
    widget::edit_text(c, cx, kind.field(), &date, hint, (sx + tw + 6.0, y, dw + 6.0), 12.0, 0.9, a, hits);
    if let Some(end) = end {
        y += 18.0;
        c.text(&format!("{} {}", tr("until", "đến"), day_text(end)), mid, y, 12.0, 0.5, 0.5, WHITE, a * 0.75);
    }
    y + 12.0
}

fn day_text((y, m, d): Date) -> String {
    crate::widgets::date_text((y as i32, m as u32, d as u32))
}

/// What comes next, and the way to the couple's own days.
fn list(c: &mut Canvas, cx: &Ctx, today: Date, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    if h < 50.0 {
        return;
    }
    let all = love::all_coming(today);
    // (no count of the days together: no days of the couple either)
    if love::mode() != 1 {
        let hit = Hit::LoveDays(true);
        let t = if love::days().is_empty() { tr("+ Add a day", "+ Thêm ngày") } else { tr("Add, edit", "Thêm, sửa") };
        let bw = c.text_width(t, 10.5) + 16.0;
        c.rrect(x + w - bw, y - 1.0, bw, 18.0, 9.0, love::COLOR, a * mix(0.16, 0.34, cx.hv(hit)));
        c.text(t, x + w - bw / 2.0, y + 8.0, 10.5, 0.5, 0.5, WHITE, a * 0.9);
        hits.add(x + w - bw - 2.0, y - 4.0, bw + 4.0, 24.0, hit);
    }
    c.text(tr("Days to remember", "Ngày quan trọng"), x, y + 8.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
    let row = if h > 190.0 { 44.0 } else { 34.0 };
    // two columns where a row would be very wide
    let cols = if w > 420.0 { 2 } else { 1 };
    let tw = (w - 8.0 * (cols as f32 - 1.0)) / cols as f32;
    let fit = ((h - 20.0) / row).floor().clamp(0.0, 4.0) as usize * cols;
    for (i, (kind, party)) in all.iter().take(fit).enumerate() {
        let (pa, dy) = pop(cx, i);
        day_row(c, *kind, party, (x + (i % cols) as f32 * (tw + 8.0), y + 22.0 + (i / cols) as f32 * row + dy, tw, row - 6.0), row > 40.0, a * pa);
    }
}

/// A day to celebrate: what, how long until then; `dated`: when, under it.
fn day_row(c: &mut Canvas, kind: Kind, (what, on, left): &love::Party, (x, y, w, h): Area, dated: bool, a: f32) {
    let m = y + h / 2.0;
    c.rrect(x, y, w, h, 11.0, if *left == 0 { kind.color() } else { WHITE }, a * if *left == 0 { 0.28 } else { 0.06 });
    ic(c, kind.icon(), "\u{2665}", x + 14.0, m, 10.0, kind.color(), a);
    let soon = love::left_text(*left);
    let room = w - c.text_width(&soon, 11.0) - 46.0;
    let col = if *left <= 7 { kind.color() } else { WHITE };
    c.text(&soon, x + w - 11.0, m, 11.0, 1.0, 0.5, col, a * if *left <= 7 { 1.0 } else { 0.7 });
    if dated {
        home::bold(c, &c.fit(what, 12.0, room), x + 26.0, m - 7.0, 12.0, 0.0, 0.5, WHITE, a);
        c.text(&day_text(*on), x + 26.0, m + 8.0, 10.0, 0.0, 0.5, WHITE, a * 0.55);
    } else {
        home::bold(c, &c.fit(what, 12.0, room), x + 26.0, m, 12.0, 0.0, 0.5, WHITE, a);
    }
}

/// On the closed island or not, and whether the first day counts.
fn choices(c: &mut Canvas, cx: &Ctx, (x, y, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let rows = [
        (tr("Show on the closed island", "Hiện trên island"), crate::widgets::load_pins()[crate::widgets::LOVE] != crate::widgets::OFF, Hit::LovePin),
        (tr("The first day is day 1", "Tính ngày đầu là ngày 1"), love::from_one(), Hit::LoveFirst),
    ];
    for (i, (text, on, hit)) in rows.into_iter().enumerate() {
        let m = y + 34.0 * i as f32 + 17.0;
        c.text(&c.fit(text, 12.0, w - 54.0), x + 2.0, m, 12.0, 0.0, 0.5, WHITE, a * 0.85);
        toggle(c, cx, x + w - 2.0, m, on, hit, a, hits);
    }
}

/// One of the two: the picture in a circle, else the name's first letter. A click picks another.
/// `moved`: how far it is from its place just now.
fn face(c: &mut Canvas, cx: &Ctx, second: bool, (home, cy, r): (f32, f32, f32), moved: f32, a: f32, hits: &mut Hits) {
    let px = home + moved;
    let hit = Hit::LovePic(second);
    let hov = cx.hv(hit);
    let col = if love::mode() == 1 { Kind::Single } else { Kind::Love }.color();
    c.circle(px, cy, r + 2.5, col, a * mix(0.55, 0.9, hov));
    c.circle(px, cy, r + 0.8, BLACK, a);
    match hub::love_picture(second) {
        Some(p) => c.image_wh(&p.2, p.0, p.1, px - r, cy - r, 2.0 * r, 2.0 * r, r, a),
        None => {
            c.circle(px, cy, r, col, a * 0.22);
            let first = love::text(if second { love::NAME_B } else { love::NAME_A }).chars().next().map(|l| l.to_uppercase().to_string());
            match first {
                Some(l) => home::bold(c, &l, px, cy, r * 0.9, 0.5, 0.5, WHITE, a * 0.95),
                None => {
                    ic(c, '\u{E77B}', "?", px, cy, r * 0.8, WHITE, a * 0.5);
                }
            }
        }
    }
    if hov > 0.0 {
        c.circle(px, cy, r, BLACK, a * 0.5 * hov);
        ic(c, IC_CAMERA, "+", px, cy, 15.0, WHITE, a * hov);
    }
    hits.add(home - r, cy - r, 2.0 * r, 2.0 * r, hit);
}

/// A name under its picture, in the middle; a click types it.
fn name_field(c: &mut Canvas, cx: &Ctx, id: u8, hint: &str, (px, mid, room): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let typed = cx.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.clone());
    let name = love::text(id);
    let shown = typed.as_deref().unwrap_or(&name);
    let w = (c.text_width(if shown.is_empty() { hint } else { shown }, 13.0) + 8.0).min(room);
    widget::edit_text(c, cx, id, &name, hint, (px - w / 2.0 + 4.0, mid, w), 13.0, 0.95, a, hits);
}
