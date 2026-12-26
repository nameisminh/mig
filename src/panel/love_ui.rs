//! The page that counts days together or days single: who, how long, what comes next, the
//! couple's own days, and things to do with a click (a kiss, a hug, sweet words). Its widget too.

use std::borrow::Cow;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use std::time::Instant;

use super::*;
use crate::calendar::Date;
use crate::love::{self, Kind};
use crate::love_pic;
use crate::together::{self, Status};

type Area = (f32, f32, f32, f32);

/// What lies over the page: nothing, the couple's days (being added to or removed), or joining
/// the two; and which part of a long list of days shows.
static SHEET: AtomicU8 = AtomicU8::new(0);
const DAYS: u8 = 1;
const LINK: u8 = 2;
const LOG: u8 = 3;
const SHOT: u8 = 4;
/// The count in 0 days, 1 weeks, 2 months, 3 hours (a click on it: the next).
static UNIT: AtomicU8 = AtomicU8::new(0);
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
/// The moods stand in the buttons' place since then, to choose one.
static MOODS: Mutex<Option<Instant>> = Mutex::new(None);

pub fn love_moods(open: bool) {
    *MOODS.lock().unwrap() = open.then(Instant::now);
}

fn choosing() -> bool {
    MOODS.lock().unwrap().is_some_and(|t| t.elapsed().as_secs() < 20) && together::joined()
}

/// The song that plays here, to look at before it is sent.
pub fn love_song(words: String) {
    *LINE.lock().unwrap() = Some(Line { what: love::SONG, at: Some(0), text: words, done: false, since: Instant::now() });
}

pub fn love_days(open: bool) {
    SHEET.store(if open { DAYS } else { 0 }, Ordering::Relaxed);
    DAYS_PART.store(0, Ordering::Relaxed);
}

pub fn love_log(open: bool) {
    SHEET.store(if open { LOG } else { 0 }, Ordering::Relaxed);
    DAYS_PART.store(0, Ordering::Relaxed);
    if open {
        love::UNREAD.store(false, Ordering::Relaxed);
    }
}

/// The sheet with a picture for the other one, or from them (love_pic::view).
pub fn love_shot(open: bool) {
    SHEET.store(if open { SHOT } else { 0 }, Ordering::Relaxed);
    if !open {
        love_pic::away();
    }
}

/// Letters are moving there.
pub fn love_plays() -> bool {
    SHEET.load(Ordering::Relaxed) == SHOT && !crate::sys::reduce_motion() && love_pic::view().is_some_and(|v| v.pic.is_some_and(|p| p.art.as_ref().is_some_and(crate::pyart::Art::moves)))
}

pub fn love_unit() {
    UNIT.store((UNIT.load(Ordering::Relaxed) + 1) % 4, Ordering::Relaxed);
}

pub fn love_link(open: bool) {
    SHEET.store(if open { LINK } else { 0 }, Ordering::Relaxed);
    *SURE.lock().unwrap() = None;
}

pub fn love_copied() {
    *COPIED.lock().unwrap() = Some(Instant::now());
}

/// What must not be missed.
const WARN: [u8; 3] = [255, 200, 110];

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
    if what == love::OWN {
        // (from the list of what was said, too)
        SHEET.store(0, Ordering::Relaxed);
        *line = Some(Line { what, at: Some(0), text: String::new(), done: false, since: Instant::now() });
        return;
    }
    let last = line.as_ref().filter(|l| l.what == what).and_then(|l| l.at);
    let (at, text) = love::line(what, last);
    *line = Some(Line { what, at: Some(at), text, done: false, since: Instant::now() });
}

/// They call each other something else: the line on show says it.
pub fn love_called() {
    if let Some(l) = LINE.lock().unwrap().as_mut().filter(|l| calls(l)) {
        l.text = love::line_at(l.what, l.at.unwrap_or(0));
        (l.since, l.done) = (Instant::now(), false);
    }
}

/// One of mig's own lines, in the language where that matters.
fn calls(l: &Line) -> bool {
    l.at.is_some() && !matches!(l.what, love::SONG | love::OWN) && i18n::is_vi()
}

/// The count as a picture to keep or to post: the faces, the names, how long: (w, h, BGRA).
pub fn love_photo(today: Date) -> Option<(u32, u32, Vec<u8>)> {
    let kind = love::kind();
    let (since, n) = (kind.since()?, kind.now(today)?);
    // (a hair off the theme's own black and white: a light theme would turn them round)
    let (ink, ground) = ([254, 254, 255], [11, 8, 13]);
    let (w, h, mid, col) = (360.0, 450.0, 180.0, kind.color());
    let mut c = Canvas::new(w, h, 3.0);
    c.fill_vgrad(crate::draw::rrect_path(0.0, 0.0, w, h, 0.0), 0.0, mix_rgb(col, ground, 0.5), 1.0, h, ground, 1.0);
    for i in 0..18 {
        // (spread evenly but not in rows: the golden ratio)
        let (u, v) = ((i as f32 * 0.618).fract(), (i as f32 + 0.5) / 18.0);
        ic(&mut c, kind.icon(), "\u{2665}", 12.0 + u * (w - 24.0), v * h, 11.0 + (i % 4) as f32 * 5.0, col, 0.07 + 0.05 * (i % 3) as f32);
    }
    let r = 58.0;
    let faces: &[(bool, f32)] = if kind == Kind::Love { &[(false, 92.0), (true, 268.0)] } else { &[(false, 180.0)] };
    for (second, px) in faces {
        portrait(&mut c, *second, (*px, 112.0, r), col, 0.95, (ink, ground), 1.0);
        let name = love::text(if *second { love::NAME_B } else { love::NAME_A });
        let name = c.fit(&name, 17.0, 160.0);
        home::bold(&mut c, &name, *px, 192.0, 17.0, 0.5, 0.5, ink, 1.0);
    }
    if kind == Kind::Love {
        ic(&mut c, love::IC_HEART, "\u{2665}", mid, 112.0, 34.0, love::COLOR, 1.0);
    }
    home::bold(&mut c, &love::grouped(n), mid, 268.0, 84.0, 0.5, 0.5, ink, 1.0);
    c.text(count_word(n, kind), mid, 324.0, 19.0, 0.5, 0.5, ink, 0.85);
    if n >= 0 {
        c.text(&love::span_text(since, today), mid, 352.0, 16.0, 0.5, 0.5, col, 1.0);
    }
    let label = if n < 0 { tr("from", "vào") } else { tr("since", "từ") };
    c.text(&format!("{label} {}", day_text(since)), mid, 378.0, 14.0, 0.5, 0.5, ink, 0.7);
    // what today is
    if let Some(party) = love::all_coming(today).into_iter().find(|p| p.2 == 0) {
        let t = c.fit(&party.0, 14.0, w - 80.0);
        let tw = c.text_width(&t, 14.0) + 32.0;
        c.rrect(mid - tw / 2.0, 402.0, tw, 30.0, 15.0, col, 0.35);
        c.text(&t, mid, 417.0, 14.0, 0.5, 0.5, ink, 1.0);
    }
    let bgra = c.pm.data().chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
    Some((c.pm.width(), c.pm.height(), bgra))
}

/// Something came from the other computer: on the page, not behind the sheet that joined them.
pub fn love_got(what: u8, text: &str, who: &str) {
    let _ = SHEET.compare_exchange(LINK, 0, Ordering::Relaxed, Ordering::Relaxed);
    if what >= love::WORDS {
        // (someone is writing: not over that, it is in the list, with a dot)
        let writing = LINE.lock().unwrap().as_ref().is_some_and(|l| l.what == love::OWN && !l.done && l.since.elapsed().as_secs() < LINE_SECS)
            || SHEET.load(Ordering::Relaxed) == SHOT;
        return if writing { love::UNREAD.store(true, Ordering::Relaxed) } else { love_words(what, text) };
    }
    love_touch(what);
    *WHO.lock().unwrap() = Some((who.into(), Instant::now()));
}

/// Words from the other computer.
pub fn love_words(what: u8, text: &str) {
    love::UNREAD.store(false, Ordering::Relaxed);
    if let Some(n) = text.parse().ok().filter(|_| what == love::PIC) {
        love_pic::see(n);
        return love_shot(true);
    }
    *LINE.lock().unwrap() = Some(Line { what, at: None, text: text.into(), done: false, since: Instant::now() });
}

/// The words on show are taken along (true) or put away: what they are, the words, and whether
/// they go to the other computer (else to the clipboard). None: nothing on show, or nothing to
/// send (not written yet, or it is sent).
pub fn love_line(take: bool) -> Option<(u8, String, bool)> {
    let mut line = LINE.lock().unwrap();
    let l = line.as_mut()?;
    if l.what == love::OWN && !l.done {
        l.text = love::text(love::MESSAGE);
    }
    let out = (l.what, l.text.clone(), sends(l));
    if !take {
        *line = None;
        return Some(out);
    }
    if l.text.is_empty() || l.done && out.2 {
        return None;
    }
    if l.what == love::OWN {
        let _ = love::keep(love::MESSAGE, "");
    }
    l.done = true;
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
        LOG if mode != 1 && together::joined() => return log_sheet(c, cx, (x, y, w, h), a, hits),
        SHOT if mode != 1 && together::joined() => if let Some(v) = love_pic::view() { return shot_sheet(c, cx, v, (x, y, w, h), a, hits) },
        LINK => return link_sheet(c, cx, (x, y, w, h), a, hits),
        _ => {}
    }
    // ---- what is counted, and the way to join another computer
    // (on the left: the picture of the count, and deleting it)
    let ways: &[Hit] = match love::kind().since() {
        None => &[],
        Some(_) if mode == 1 => &[Hit::LovePhoto],
        Some(_) => &[Hit::LovePhoto, Hit::LoveAside(together::WIPE)],
    };
    let left = 34.0 * ways.len().max(1) as f32;
    let kw = ((w - left - 34.0) / 2.0).min(150.0);
    let x0 = (x + (w - kw * 2.0) / 2.0).max(x + left);
    let (hit, bx, status) = (Hit::LoveLink(true), x + w - 14.0, together::status());
    if mode != 1 || status != Status::Out {
        c.circle(bx, y + 13.0, 13.0, WHITE, a * mix(0.07, 0.18, cx.hv(hit)));
        ic(c, '\u{E71B}', "&", bx, y + 13.0, 12.0, WHITE, a * 0.85);
        if !matches!(status, Status::Out | Status::Alone) {
            c.circle(bx + 9.0, y + 4.0, 3.5, if status == Status::Online { GREEN } else { [150, 150, 158] }, a);
        }
        hits.add(bx - 15.0, y - 2.0, 30.0, 30.0, hit);
    }
    for (i, hit) in ways.iter().enumerate() {
        let (bx, hov) = (x + 14.0 + 32.0 * i as f32, cx.hv(*hit));
        let (sign, col) = if i == 0 { (IC_IMAGE, WHITE) } else { (IC_TRASH, mix_rgb(WHITE, RED, hov)) };
        c.circle(bx, y + 13.0, 13.0, col, a * mix(0.07, 0.18, hov));
        ic(c, sign, "x", bx, y + 13.0, 12.0 * bump(cx, *hit), col, a * if i == 0 { 0.85 } else { mix(0.6, 1.0, hov) });
        hits.add(bx - 15.0, y - 2.0, 30.0, 30.0, *hit);
    }
    c.rrect(x0, y, kw * 2.0, 26.0, 13.0, WHITE, a * 0.07);
    let (pos, lit) = pill(mkey("love", 0), Some(mode as usize));
    c.rrect(x0 + kw * pos + 2.0, y + 2.0, kw - 4.0, 22.0, 11.0, WHITE, a * 0.2 * lit);
    for (i, t) in [tr("In love", "Có tình yêu"), tr("Single", "Độc thân")].into_iter().enumerate() {
        let hit = Hit::LoveMode(i as u8);
        home::bold(c, t, x0 + kw * (i as f32 + 0.5), y + 13.0, 12.0, 0.5, 0.5, WHITE, a * if mode as usize == i { 1.0 } else { mix(0.55, 0.85, cx.hv(hit)) });
        hits.add(x0 + kw * i as f32, y - 2.0, kw, 30.0, hit);
    }
    let (y, h) = (y + 36.0, h - 36.0);
    let gap = 20.0;
    // (a day to celebrate: hearts, now and then while the page is looked at)
    if mode != 1 && love::all_coming(today).first().is_some_and(|p| p.2 == 0) {
        static LAST: Mutex<Option<Instant>> = Mutex::new(None);
        let mut last = LAST.lock().unwrap();
        if last.is_none_or(|t| t.elapsed().as_secs() > 45) {
            *last = Some(Instant::now());
            if playing().is_none() {
                *PLAY.lock().unwrap() = Some((love::HEART, Instant::now()));
            }
        }
    }
    let play = playing();
    // ---- who on the left, what comes next on the right
    let kind = love::kind();
    let lw = if wide { (w * 0.52).floor() } else { w };
    let r = if wide { 32.0 } else { 23.0 };
    let (mid, cy) = (x + lw / 2.0, y + r + 3.0);
    let apart = couple(c, cx, kind, (mid, cy, lw), r, play, true, a, hits);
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
    // (on the narrow one down to the buttons: the list under it would show in half)
    let under = if wide || !play_it { bottom + 4.0 } else { y + h - 50.0 };
    let card = (x, cy + r + 24.0, lw - if wide { 4.0 } else { 0.0 }, under - cy - r - 24.0);
    if kind == Kind::Love && cx.typing.as_ref().is_some_and(|t| love::is_bond(t.0)) {
        bond_card(c, cx, card, a, hits);
    } else {
        said(c, cx, card, a, hits);
    }
}

/// What the two are to each other: the usual ones, or their own words. Over the count.
fn bond_card(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let h = h.max(120.0);
    c.rrect(x, y, w, h, 16.0, BLACK, a);
    c.rrect(x, y, w, h, 16.0, love::COLOR, a * 0.24);
    hits.add(x, y, w, h, Hit::WEdit(love::BOND));
    let vi = i18n::is_vi();
    let top = y + (h - if vi { 102.0 } else { 76.0 }) / 2.0;
    home::bold(c, tr("What are you two?", "Hai người là gì của nhau?"), x + w / 2.0, top + 6.0, 12.5, 0.5, 0.5, WHITE, a);
    // the usual ones, and a field for their own words
    let field = |c: &mut Canvas, id: u8, text: &str, hint: &str, (fx, m, fw): (f32, f32, f32), hits: &mut Hits| {
        c.rrect(fx, m - 12.0, fw, 24.0, 12.0, WHITE, a * 0.1);
        widget::edit_text(c, cx, id, text, hint, (fx + 11.0, m, fw - 18.0), 12.0, 1.0, a, hits);
    };
    let bw = (w - 28.0 - 12.0) / 3.0;
    for (i, (en, vi)) in love::BONDS.iter().enumerate() {
        button(c, cx, &c.fit(tr(en, vi), 13.0, bw - 10.0), x + 14.0 + i as f32 * (bw + 6.0), top + 18.0, bw, 24.0, Hit::LoveBond(i as u8), love::bond_at() == Some(i), a, hits);
    }
    let own = if love::bond_at().is_none() { love::bond() } else { tr("Type it…", "Tự gõ…").into() };
    field(c, love::BOND, "", &own, (x + w - 14.0 - bw, top + 30.0, bw), hits);
    // what one says for "I" and "you" (Vietnamese only): typed, or the next of the usual ones
    let (half, done) = ((w - 28.0 - 6.0) / 2.0, tr("Done", "Xong"));
    if vi {
        for (fx, before, bw, id) in [(x + 14.0, "Xưng", 36.0, love::CALL_ME), (x + 20.0 + half, "gọi", 28.0, love::CALL_YOU)] {
            c.text(before, fx + 2.0, top + 60.0, 12.0, 0.0, 0.5, WHITE, a * 0.75);
            field(c, id, &love::text(id), "", (fx + bw, top + 60.0, half - bw), hits);
        }
        button(c, cx, "Kiểu khác", x + 14.0, top + 78.0, half, 24.0, Hit::LoveCall, false, a, hits);
        button(c, cx, done, x + 20.0 + half, top + 78.0, half, 24.0, Hit::LoveBond(u8::MAX), false, a, hits);
    } else {
        button(c, cx, done, x + 14.0, top + 52.0, w - 28.0, 24.0, Hit::LoveBond(u8::MAX), false, a, hits);
    }
}

/// The two of them with a heart between (or the one): pictures, names. They come together for a
/// kiss or a hug. `page`: one's mood can be chosen (not on the widget). How far each is from the middle.
#[allow(clippy::too_many_arguments)]
fn couple(c: &mut Canvas, cx: &Ctx, kind: Kind, (mid, cy, room): (f32, f32, f32), r: f32, play: Option<(u8, f32)>, page: bool, a: f32, hits: &mut Hits) -> f32 {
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
        mood_pill(c, cx, second, (px - side * near, cy + r - 5.0, 2.0 * apart - 34.0), a, page.then_some(&mut *hits));
    }
    let heart = Hit::LoveTouch(love::HEART);
    ic(c, love::IC_HEART, "\u{2665}", mid, cy - up * r * 0.75, (r * 0.8) * (bump(cx, heart) + 0.08 * cx.hv(heart) - 0.25 * up), love::COLOR, a);
    hits.add(mid - 20.0, cy - 20.0, 40.0, 40.0, heart);
    // what the two are, under the heart; a click changes it
    if page {
        let hit = Hit::WEdit(love::BOND);
        let t = c.fit(&love::bond(), 10.5, 2.0 * (apart - r) - 12.0);
        let (w, y) = (c.text_width(&t, 10.5) + 14.0, cy + r - 5.0);
        c.rrect(mid - w / 2.0, y - 9.0, w, 18.0, 9.0, WHITE, a * mix(0.1, 0.24, cx.hv(hit)));
        c.text(&t, mid, y, 10.5, 0.5, 0.5, WHITE, a * 0.9);
        hits.add(mid - w / 2.0 - 2.0, y - 9.0, w + 4.0, 22.0, hit);
    }
    apart
}

/// How one of the two feels today, on the edge of the picture; one's own is a button.
fn mood_pill(c: &mut Canvas, cx: &Ctx, second: bool, (mid, cy, room): (f32, f32, f32), a: f32, hits: Option<&mut Hits>) {
    let mood = together::mood(second).and_then(love::mood_name);
    let own = hits.filter(|_| !second && together::joined());
    let text = match mood {
        Some((sign, name)) => format!("{sign} {name}"),
        None if own.is_some() => format!("+ {}", tr("Mood", "Tâm trạng")),
        None => return,
    };
    let hit = Hit::LoveMoods(!choosing());
    let hov = if own.is_some() { cx.hv(hit) } else { 0.0 };
    let text = c.fit(&text, 10.0, room - 14.0);
    let w = c.text_width(&text, 10.0) + 14.0;
    c.rrect(mid - w / 2.0, cy - 9.0, w, 18.0, 9.0, BLACK, a);
    c.rrect(mid - w / 2.0, cy - 9.0, w, 18.0, 9.0, love::COLOR, a * mix(if mood.is_some() { 0.42 } else { 0.22 }, 0.6, hov));
    c.text(&text, mid, cy, 10.0, 0.5, 0.5, WHITE, a * if mood.is_some() { 1.0 } else { 0.75 });
    if let Some(hits) = own {
        hits.add(mid - w / 2.0 - 2.0, cy - 11.0, w + 4.0, 22.0, hit);
    }
}

/// Hearts for what was just done: they rise from the heart, or fly from one face to the other.
fn hearts(c: &mut Canvas, play: Option<(u8, f32)>, (mx, my): (f32, f32), faces: Option<(f32, f32)>, a: f32) {
    let who = WHO.lock().unwrap().clone().filter(|w| w.1.elapsed().as_secs() < 4);
    if let Some((who, _)) = who {
        let who = c.fit(&who, 12.0, 220.0);
        // (between the two names)
        let (w, y) = (c.text_width(&who, 12.0) + 24.0, my + 38.0);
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

/// The buttons for the two of them; with room, their names under them. Or the moods to choose from.
fn touches(c: &mut Canvas, cx: &Ctx, today: Date, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let choosing = choosing();
    let mut all: Vec<(Hit, &str, &str)> = if choosing {
        (1..).map_while(|m| love::mood_name(m).map(|(sign, name)| (Hit::LoveMood(m), sign, name))).collect()
    } else {
        [
            (love::KISS, "\u{1F48B}", tr("Kiss", "Hôn")),
            (love::HUG, "\u{1F917}", tr("Hug", "Ôm")),
            (love::MISS, "\u{1F4AD}", tr("Miss you", "Nhớ")),
            (love::WORDS, "\u{1F48C}", tr("Say it", "Lời yêu")),
            (love::IDEA, "\u{1F3B2}", tr("Date idea", "Hẹn hò")),
        ].map(|(what, sign, name)| (Hit::LoveTouch(what), sign, name)).to_vec()
    };
    // (a song goes to someone; dim while nothing plays, the others keep their places)
    let song = Hit::LoveTouch(love::SONG);
    if !choosing && together::joined() {
        all.push((song, "\u{1F3B5}", tr("Song", "Gửi bài")));
        all.push((Hit::LoveShot(love_pic::CHOOSE), "\u{1F4F7}", tr("Send, .py", "Ảnh, .py")));
    }
    let mine = together::mood(false).filter(|_| choosing);
    let now = if choosing { [0; 3] } else { love::touches(today).0 };
    let gap = 5.0;
    let bw = (w - gap * (all.len() - 1) as f32) / all.len() as f32;
    let named = h >= 36.0;
    for (i, (hit, sign, name)) in all.into_iter().enumerate() {
        let off = hit == song && love::now_playing(cx.info.media.as_ref()).is_none();
        let a = if off { a * 0.4 } else { a };
        let bx = x + i as f32 * (bw + gap);
        let k = bump(cx, hit);
        let lit = if mine.is_some_and(|m| hit == Hit::LoveMood(m)) { 0.45 } else { 0.13 };
        c.rrect(bx, y, bw, h, 11.0f32.min(h / 2.0), love::COLOR, a * mix(lit, lit + 0.15, cx.hv(hit)));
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
        if !off {
            hits.add(bx, y, bw, h, hit);
        }
    }
}

/// The words to send, or the idea, in a bubble over the count.
fn said(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let typing = cx.typing.as_ref().filter(|t| t.0 == love::MESSAGE).map(|t| t.1.clone());
    if typing.is_some() {
        // (it stays while it is written)
        LINE.lock().unwrap().as_mut().filter(|l| l.what == love::OWN).into_iter().for_each(|l| l.since = Instant::now());
    }
    let Some(l) = LINE.lock().unwrap().clone().filter(|l| l.since.elapsed().as_secs() < LINE_SECS) else { return };
    let h = h.max(120.0);
    let writing = l.what == love::OWN && !l.done;
    c.rrect(x, y, w, h, 16.0, BLACK, a);
    c.rrect(x, y, w, h, 16.0, love::COLOR, a * 0.24);
    hits.add(x, y, w, h, Hit::LoveLine(false));
    let song = love::song(&l.text).map(|s| s.0);
    // whose it is, or who it is for
    let who = if l.at.is_none() {
        love::sent_text(&together::mate(), l.what, song.is_some())
    } else if l.what == love::SONG {
        format!("{} {}", tr("To", "Gửi cho"), together::mate())
    } else {
        String::new()
    };
    home::bold(c, &c.fit(&who, 12.0, w - 28.0), x + w / 2.0, y + 17.0, 12.0, 0.5, 0.5, love::COLOR, a);
    // one of mig's own: what kind (another kind is a click away), and what they call each other
    let kinds: &[(u8, &str, &str)] = match l.what {
        _ if l.at.is_none() => &[],
        love::SONG => &[],
        love::WORDS | love::OWN if together::joined() => &[(love::WORDS, "Sweet words", "Lời yêu"), (love::OWN, "My own", "Tự viết")],
        love::WORDS | love::OWN => &[(love::WORDS, "Sweet words", "Lời yêu")],
        _ => &[(love::IDEA, "Date", "Hẹn hò"), (love::EAT, "Food", "Ăn gì"), (love::ASK, "Question", "Hỏi nhau")],
    };
    let mut bx = x + 8.0;
    for (what, en, vi) in kinds {
        let (t, hit, on) = (tr(en, vi), Hit::LoveTouch(*what), *what == l.what);
        let bw = c.text_width(t, 10.5) + 14.0;
        c.rrect(bx, y + 8.0, bw, 18.0, 9.0, love::COLOR, a * if on { 0.5 } else { 0.25 * cx.hv(hit) });
        c.text(t, bx + bw / 2.0, y + 17.0, 10.5, 0.5, 0.5, WHITE, a * if on { 1.0 } else { 0.65 });
        hits.add(bx, y + 4.0, bw, 26.0, hit);
        bx += bw + 2.0;
    }
    if calls(&l) {
        let (me, you) = love::call();
        let t = c.fit(&format!("{me} – {you}"), 10.0, x + w - bx - 24.0);
        let (bw, hit) = (c.text_width(&t, 10.0) + 12.0, Hit::WEdit(love::BOND));
        let left = (x + w - bw - 8.0).max(bx);
        c.rrect(left, y + 8.0, bw, 18.0, 9.0, WHITE, a * mix(0.1, 0.22, cx.hv(hit)));
        c.text(&t, left + bw / 2.0, y + 17.0, 10.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(left, y + 4.0, bw + 6.0, 26.0, hit);
    }
    // ---- the words; one's own as they are written: the last lines, with the caret
    let own = typing.clone().unwrap_or_else(|| love::text(love::MESSAGE));
    let mut lines = ask_ui::wrap(c, if writing { &own } else { song.as_ref().unwrap_or(&l.text) }, 13.0, w - 32.0, if writing { 20 } else { 3 });
    if writing {
        c.rrect(x + 9.0, y + 31.0, w - 18.0, h - 72.0, 10.0, WHITE, a * mix(0.07, 0.12, cx.hv(Hit::WEdit(love::MESSAGE))));
        hits.add(x + 9.0, y + 31.0, w - 18.0, h - 72.0, Hit::WEdit(love::MESSAGE));
        lines.drain(..lines.len().saturating_sub(((h - 72.0) / 17.0) as usize));
        let blink = typing.is_some() && std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if own.is_empty() {
            c.text(&c.fit(&format!("{} {}…", tr("Write to", "Viết gì đó cho"), together::mate()), 13.0, w - 40.0), x + w / 2.0, y + 31.0 + (h - 72.0) / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.4);
        }
        if blink {
            // (a space just typed counts too)
            let last = lines.last().map_or(0.0, |t| c.text_width(t, 13.0)) + if own.ends_with(' ') { 4.0 } else { 0.0 };
            let my = y + 31.0 + (h - 72.0) / 2.0 + (lines.len().max(1) as f32 - 1.0) * 8.5;
            c.rrect(x + w / 2.0 + last / 2.0 + 1.0, my - 7.0, 1.4, 14.0, 0.7, WHITE, a * 0.9);
        }
    }
    let (mid, step) = if writing { (y + 31.0 + (h - 72.0) / 2.0, 17.0) } else { (y + (h - 12.0) / 2.0, 18.0) };
    let top = mid - (lines.len() as f32 - 1.0) * step / 2.0;
    for (i, t) in lines.iter().enumerate() {
        c.text(t, x + w / 2.0, top + i as f32 * step, 13.0, 0.5, 0.5, WHITE, a);
    }
    let send = format!("{} {}", tr("Send", "Gửi"), together::mate());
    let take = match (sends(&l), l.done) {
        (true, false) => send.as_str(),
        (true, true) => tr("Sent", "Đã gửi"),
        _ if song.is_some() => tr("Listen", "Nghe"),
        (false, false) => tr("Copy", "Chép"),
        (false, true) => tr("Copied", "Đã chép"),
    };
    let another = l.at.is_some() && !matches!(l.what, love::SONG | love::OWN);
    let close = if another { (tr("Another", "Câu khác"), Hit::LoveTouch(l.what)) } else { (tr("Close", "Đóng"), Hit::LoveLine(false)) };
    let mut all = vec![(take, Hit::LoveLine(true)), close];
    if l.at.is_none() && together::joined() {
        all.insert(0, (tr("Reply", "Trả lời"), Hit::LoveTouch(love::OWN)));
    }
    let bw = (w - 28.0 - 6.0 * (all.len() - 1) as f32) / all.len() as f32;
    for (i, (t, hit)) in all.into_iter().enumerate() {
        button(c, cx, &c.fit(t, 13.0, bw - 12.0), x + 14.0 + i as f32 * (bw + 6.0), y + h - 34.0, bw, 26.0, hit, i == 0, a, hits);
    }
}

/// What went between the two, the newest first; the other one's words open whole.
fn log_sheet(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let mut right = sheet_head(c, cx, tr("Between you two", "Giữa hai người"), Hit::LoveLog(false), (x, y, w), a, hits);
    let all = love::log_all();
    let (row, top) = (34.0, y + 36.0);
    let fit = ((h - 32.0) / row).floor().max(1.0) as usize;
    let parts = all.len().div_ceil(fit).max(1);
    let part = DAYS_PART.load(Ordering::Relaxed) % parts;
    if parts > 1 {
        right = more_button(c, cx, &format!("{}/{parts}", part + 1), (right, y), a, hits) - 8.0;
    }
    let write = tr("Write", "Viết tin");
    let bw = c.text_width(write, 12.0) + 26.0;
    button(c, cx, write, right - bw, y, bw, 26.0, Hit::LoveTouch(love::OWN), false, a, hits);
    if all.is_empty() {
        c.text(tr("Nothing yet. Send the first kiss!", "Chưa có gì. Gửi cái hôn đầu tiên đi!"), x + w / 2.0, y + h / 2.0, 12.5, 0.5, 0.5, WHITE, a * 0.6);
    }
    let mate = c.fit(&together::mate(), 11.0, 64.0);
    let names = c.text_width(&mate, 11.0).max(c.text_width(tr("You", "Bạn"), 11.0)) + 12.0;
    for (i, l) in all.iter().enumerate().skip(part * fit).take(fit) {
        let (by, m) = (top + (i - part * fit) as f32 * row, top + (i - part * fit) as f32 * row + (row - 5.0) / 2.0);
        let hit = Hit::LoveSaid(i as u8);
        let pic = l.what == love::PIC;
        let whole = pic || !l.me && l.what >= love::WORDS;
        c.rrect(x, by, w, row - 5.0, 10.0, if l.me { WHITE } else { love::COLOR }, a * if l.me { 0.05 } else { mix(0.14, 0.26, if whole { cx.hv(hit) } else { 0.0 }) });
        home::bold(c, if l.me { tr("You", "Bạn") } else { &mate }, x + 12.0, m, 11.0, 0.0, 0.5, if l.me { WHITE } else { love::COLOR }, a * if l.me { 0.6 } else { 1.0 });
        let when = love::said_when(l.at);
        c.text(&when, x + w - 12.0, m, 10.5, 1.0, 0.5, WHITE, a * 0.5);
        let text = match l.what {
            0..love::WORDS => love::felt_text(l.what, l.n),
            _ if pic => format!("{} · {}", love::pic_words(), tr("see it", "bấm để xem")),
            _ => love::song(&l.text).map_or_else(|| l.text.clone(), |s| s.0),
        };
        c.text(&c.fit(&text, 12.0, w - names - c.text_width(&when, 10.5) - 36.0), x + 12.0 + names, m, 12.0, 0.0, 0.5, WHITE, a * 0.95);
        if whole {
            hits.add(x, by, w, row - 5.0, hit);
        }
    }
}

/// A picture, or letters that move, as large as there is room: chosen here, to be sent, or one that
/// went between the two.
fn shot_sheet(c: &mut Canvas, cx: &Ctx, v: love_pic::View, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let mate = together::mate();
    let name = if v.n.is_some() { tr("Picture", "Ảnh").to_string() } else { format!("{} {mate}", if v.py.is_some() { tr("Letters for", "Gửi hình chữ cho") } else { tr("A picture for", "Gửi ảnh cho") }) };
    sheet_head(c, cx, &c.fit(&name, 14.0, w - 90.0), Hit::LoveShot(love_pic::AWAY), (x, y, w), a, hits);
    let (top, room) = (y + 34.0, h - 34.0 - 36.0);
    let scale = c.scale;
    let mut place = |px: &[u8], pw: u32, ph: u32| {
        let k = (w / pw as f32).min(room / ph as f32);
        let (pw2, ph2) = (pw as f32 * k, ph as f32 * k);
        c.image_wh(px, pw, ph, x + (w - pw2) / 2.0, top + (room - ph2) / 2.0, pw2, ph2, 10.0f32.min(ph2 / 2.0), a);
    };
    match &v.pic {
        Some(p) => match &p.art {
            Some(art) => art.draw(v.since.elapsed(), (w * scale, room * scale), place),
            None => place(&p.px, p.w, p.h),
        },
        None => {
            let t: Cow<str> = match (&v.py, v.got) {
                _ if !v.why.is_empty() => v.why.clone(),
                (_, Some(p)) => format!("{} {p}%", tr("Fetching Python…", "Đang tải Python…")).into(),
                (Some(_), _) if v.busy => format!("{} {} {}", tr("Running the file…", "Đang chạy file…"), v.since.elapsed().as_secs(), tr("s", "giây")).into(),
                (Some(path), _) => {
                    let file = path.rsplit(['\\', '/']).next().unwrap_or_default();
                    let first = if crate::pyart::ready() { "" } else { tr(" The first time, mig fetches Python and numpy (24 MB, from python.org and pypi.org).", " Lần đầu mig tải Python và numpy (24 MB, từ python.org và pypi.org).") };
                    format!("{file}: {}{first}", tr("mig runs this file on your computer and takes down what it draws. Only run a file you trust.", "mig chạy file này trên máy bạn để lấy hình chữ nó vẽ. Chỉ chạy file bạn tin.")).into()
                }
                _ => tr("One moment…", "Đợi chút…").into(),
            };
            let lines = wrap(c, &t, 13.0, w - 40.0, 5);
            for (i, line) in lines.iter().enumerate() {
                c.text(line, x + w / 2.0, top + room / 2.0 + (i as f32 - (lines.len() as f32 - 1.0) / 2.0) * 19.0, 13.0, 0.5, 0.5, WHITE, a * 0.75);
            }
        }
    }
    let send = format!("{} {mate}", tr("Send", "Gửi"));
    let mut all: Vec<(&str, Hit)> = match (v.n, &v.pic) {
        (None, Some(_)) => vec![(if v.done { tr("Sent", "Đã gửi") } else { &send }, Hit::LoveShot(love_pic::SEND))],
        (None, None) if v.py.is_some() && !v.busy => vec![(if crate::pyart::ready() { tr("Run it", "Chạy file") } else { tr("Fetch, then run", "Tải rồi chạy") }, Hit::LoveShot(love_pic::RUN))],
        (Some(_), Some(p)) => {
            let mut all = vec![(tr("Write", "Viết tin"), Hit::LoveTouch(love::OWN))];
            if p.art.is_none() {
                all.push((if v.done { tr("Saved", "Đã lưu") } else { tr("Save", "Lưu ảnh") }, Hit::LoveShot(love_pic::SAVE)));
            }
            all
        }
        _ => vec![],
    };
    if v.n.is_none() && !v.busy {
        all.push((tr("Another one", "Chọn cái khác"), Hit::LoveShot(love_pic::CHOOSE)));
    }
    if all.is_empty() {
        return;
    }
    let by = y + h - 28.0;
    // what went wrong, over the picture's lower edge
    if !v.why.is_empty() && v.pic.is_some() {
        let t = c.fit(&v.why, 12.0, w - 40.0);
        let tw = c.text_width(&t, 12.0) + 24.0;
        c.rrect(x + (w - tw) / 2.0, by - 34.0, tw, 24.0, 12.0, BLACK, a * 0.75);
        c.text(&t, x + w / 2.0, by - 22.0, 12.0, 0.5, 0.5, WHITE, a);
    }
    let bw = ((w - 6.0 * (all.len() as f32 - 1.0)) / all.len() as f32).min(190.0);
    let left = x + (w - bw * all.len() as f32 - 6.0 * (all.len() as f32 - 1.0)) / 2.0;
    for (i, (t, hit)) in all.into_iter().enumerate() {
        button(c, cx, &c.fit(t, 13.0, bw - 12.0), left + i as f32 * (bw + 6.0), by, bw, 26.0, hit, i == 0, a, hits);
    }
}

/// The way to the next part of a long list, ending at `right`. Where it begins.
fn more_button(c: &mut Canvas, cx: &Ctx, t: &str, (right, y): (f32, f32), a: f32, hits: &mut Hits) -> f32 {
    let (bw, hit) = (c.text_width(t, 11.0) + 34.0, Hit::LoveDaysMore);
    let bx = right - bw;
    c.rrect(bx, y, bw, 26.0, 13.0, WHITE, a * mix(0.07, 0.16, cx.hv(hit)));
    c.text(t, bx + 12.0, y + 13.0, 11.0, 0.0, 0.5, WHITE, a * 0.8);
    ic(c, '\u{E76C}', ">", bx + bw - 13.0, y + 13.0, 8.5, WHITE, a * 0.8);
    hits.add(bx, y - 2.0, bw, 30.0, hit);
    bx
}

/// One of the other one's words from the list, on the page again.
pub fn love_said(at: usize) {
    if let Some(l) = love::log_all().into_iter().nth(at) {
        SHEET.store(0, Ordering::Relaxed);
        love_words(l.what, &l.text);
    }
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
    let wiping = together::side() == together::WIPE;
    sheet_head(c, cx, if wiping { tr("Delete the love count", "Xoá đếm ngày yêu") } else { tr("Join with your love", "Nối với người ấy") }, Hit::LoveLink(false), (x, y, w), a, hits);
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
        } else if sure(Hit::LoveOut) {
            (tr("Did you save the code? A sealed copy stays on this computer. Not your computer? Remove the code too.", "Đã lưu mã chưa? Máy này vẫn cất một bản mã hoá. Nếu là máy người khác, bấm “Xoá cả mã”."), [255, 179, 196])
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
    // ---- the count about to go: what is lost with it, then the password
    if wiping {
        let Some(_) = Kind::Love.since() else { return told(c, x + 2.0, y + 50.0) };
        let t = tr("Gone is gone: there is no way to get it back.", "Xoá là mất hẳn, không lấy lại được.");
        ic(c, '\u{E7BA}', "!", x + 10.0, y + 48.0, 13.0, WARN, a);
        home::bold(c, &c.fit(t, 12.5, w - 28.0), x + 24.0, y + 48.0, 12.5, 0.0, 0.5, WARN, a);
        let n = love::days().len();
        let t = format!("{} {n} {}", tr("This computer loses the day you two began,", "Máy này sẽ mất ngày bắt đầu,"), tr("days to remember, and their name and picture.", "ngày quan trọng, tên và ảnh của người ấy."));
        let mut ty = words(c, &t, (x + 2.0, y + 72.0, w - 8.0), 0.85) + 2.0;
        let t = match (together::joined(), user.is_some()) {
            (true, _) => tr("You two are parted. They keep their days over there, and your account stays.", "Hai người sẽ bị ngắt kết nối. Bên người ấy vẫn giữ ngày của họ, tài khoản của bạn vẫn còn."),
            (_, true) => tr("Your account and the days single stay.", "Tài khoản và ngày độc thân vẫn còn."),
            _ => tr("The days single stay.", "Ngày độc thân vẫn còn."),
        };
        ty = words(c, t, (x + 2.0, ty, w - 8.0), 0.6) + 4.0;
        let hint = match &user {
            Some(u) => format!("{} {u}", tr("Password of", "Mật khẩu của")),
            None => tr("Type DELETE", "Gõ XOA để xác nhận").into(),
        };
        let bw = 104.0;
        field(c, together::PASS, &hint, (x, ty, w - bw - 8.0), hits);
        let hit = Hit::LoveWipeDays;
        c.rrect(x + w - bw, ty + 3.0, bw, 30.0, 15.0, RED, a * mix(0.75, 1.0, cx.hv(hit)));
        home::bold(c, tr("Delete it", "Xoá hẳn"), x + w - bw / 2.0, ty + 18.0, 12.5, 0.5, 0.5, WHITE, a);
        hits.add(x + w - bw, ty, bw, 36.0, hit);
        return told(c, x + 2.0, ty + 54.0);
    }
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
            let here = together::code_here().is_some();
            let t = if here { tr("This computer has your recovery code: leave the code empty, type a new password and set it.", "Máy này có cất mã khôi phục của bạn: để trống ô mã, nhập mật khẩu mới rồi bấm Đặt mật khẩu.") } else { tr("Still signed in on a device? Set a new password there, under Account. If not, use your recovery code, or your love's help: they press “Forgot theirs?” and give you a code.", "Còn máy nào đang đăng nhập thì đổi mật khẩu trong mục Tài khoản ở đó. Nếu không, dùng mã khôi phục, hoặc nhờ người ấy bấm “Người ấy quên mật khẩu?” để lấy mã cho bạn.") };
            let mut ty = words(c, t, (x + 2.0, y + 46.0, w - 8.0), 0.85) + 4.0;
            let fw = if wide { (w - 10.0) / 2.0 } else { w };
            let set = tr("Set the password", "Đặt mật khẩu");
            for (i, (which, hint)) in [(together::USER, tr("Account name", "Tên đăng nhập")), (together::REC, if here { tr("Code: filled in by mig", "Mã: mig tự điền") } else { tr("Code (20 digits)", "Mã (20 số)") }), (together::PASS, new)].into_iter().enumerate() {
                let right = wide && i == 1;
                field(c, which, hint, (if right { x + fw + 10.0 } else { x }, ty, fw), hits);
                ty += if wide && i == 0 { 0.0 } else { 42.0 };
            }
            let (bx, by) = if wide { (x + fw + 10.0, ty - 39.0) } else { (x, ty + 2.0) };
            button(c, cx, set, bx, by, 130.0, 30.0, Hit::LoveSign(false), true, a, hits);
            // (the narrow one has no room under it)
            if wide { told(c, x + 2.0, by + 50.0) } else { told(c, bx + 140.0, by + 7.0) }
        } else {
            // what is lost with it, before anything else
            let t = tr("Lose this code and forget the password, and the account is lost. Save it now!", "Mất mã này mà quên mật khẩu là mất luôn tài khoản. Hãy lưu lại ngay!");
            let lines = ask_ui::wrap(c, t, 12.5, w - 28.0, 2);
            ic(c, '\u{E7BA}', "!", x + 10.0, y + 46.0, 13.0, WARN, a);
            lines.iter().enumerate().for_each(|(i, l)| home::bold(c, l, x + 24.0, y + 46.0 + i as f32 * 17.0, 12.5, 0.0, 0.5, WARN, a));
            let t = tr("It sets a new password. Keep it outside this computer (a photo, on paper) and give it to no one.", "Mã dùng để đặt lại mật khẩu. Cất ở ngoài máy này (chụp ảnh, ghi ra giấy), đừng đưa cho ai.");
            let mut ty = words(c, t, (x + 2.0, y + 47.0 + lines.len() as f32 * 17.0, w - 8.0), 0.75) + 4.0;
            let bw = 104.0;
            code_card(c, &together::recovery().unwrap_or_default(), ty, bw, hits);
            ty += 56.0;
            field(c, together::PASS, new, (x, ty, w - bw - 16.0), hits);
            button(c, cx, tr("Change it", "Đổi mật khẩu"), x + w - bw - 8.0, ty + 3.0, bw, 30.0, Hit::LoveSign(false), false, a, hits);
            told(c, x + 2.0, ty + 54.0);
            let out = if sure(Hit::LoveOut) { tr("Click again", "Bấm lần nữa") } else { tr("Sign out", "Đăng xuất") };
            right = turn(c, out, Hit::LoveOut, right, hits);
            if sure(Hit::LoveOut) {
                right = turn(c, tr("Remove the code too", "Xoá cả mã"), Hit::LoveWipe, right, hits);
            } else {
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

/// The couple's own days: a calendar to pick one in, its name, and all that come. The narrow panel
/// has the calendar first, then the list.
fn days_sheet(c: &mut Canvas, cx: &Ctx, today: Date, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let wide = w >= 420.0;
    let own = love::days();
    let picked = cx.calendar_date.unwrap_or(today);
    // which of their own, what comes, and whether it is on the day picked: that one first
    let mut rows: Vec<(Option<usize>, love::Party, bool)> = own.iter().enumerate().map(|(i, d)| (Some(i), d.party(today), d.party(picked).2 == 0)).collect();
    if let Some(since) = Kind::Love.since() {
        rows.extend(love::coming(Kind::Love, since, today, love::from_one()).into_iter().map(|p| { let here = p.1 == picked; (None, p, here) }));
    }
    rows.sort_by_key(|r| (!r.2, r.1.2));
    let right = sheet_head(c, cx, tr("Days to remember", "Ngày quan trọng"), Hit::LoveDays(false), (x, y, w), a, hits);
    let row = 40.0;
    let fits = |room: f32| ((room + 6.0) / row).floor().max(0.0) as usize;
    let mut top = y + 36.0;
    // (the narrow list has the two switches under it: there is no room for them on the page)
    let pages = rows.len().div_ceil(fits(h - 108.0).max(1)).max(1);
    let mut part = DAYS_PART.load(Ordering::Relaxed);
    if !wide {
        part %= pages + 1;
    }
    let month = wide || part == 0;
    let (lx, lw) = if wide { (x + 252.0, w - 252.0) } else { (x, w) };
    if month {
        let cw = if wide { 232.0 } else { w };
        month_head(c, cx, picked, (x, y + 46.0, cw), true, a, hits);
        month_days(c, cx, today, picked, (x, y + 66.0, cw, if wide { ((h - 76.0) / 6.0).min(32.0) } else { 22.0 }), a, hits);
        if !wide {
            top = y + 210.0;
        }
        // ---- the day it will be (a date typed goes first), and what the calendar has on it
        let typed = cx.typing.as_ref().filter(|t| t.0 == love::NEW_DAY).map_or_else(|| love::text(love::NEW_DAY), |t| t.1.clone());
        let day = love::drafted(&typed, picked, today);
        let mut says = day.as_ref().map_or_else(|| day_text(picked), |d| d.date());
        if day.is_some_and(|d| d.yearly()) {
            says += tr(", every year", ", hằng năm");
        }
        let known = crate::calendar::title(picked);
        if !known.is_empty() {
            says = format!("{says} · {known}");
        }
        home::bold(c, &c.fit(&says, 12.0, lw - 4.0), lx + 2.0, top + 8.0, 12.0, 0.0, 0.5, love::COLOR, a);
        top += 20.0;
        let add = tr("Add", "Thêm");
        let aw = c.text_width(add, 12.0) + 28.0;
        c.rrect(lx, top, lw - aw - 8.0, 32.0, 11.0, WHITE, a * 0.09);
        widget::edit_text(c, cx, love::NEW_DAY, &love::text(love::NEW_DAY), tr("Name this day", "Đặt tên cho ngày này"), (lx + 13.0, top + 16.0, lw - aw - 34.0), 13.0, 1.0, a, hits);
        button(c, cx, add, lx + lw - aw, top, aw, 32.0, Hit::LoveDayAdd, true, a, hits);
        top += 40.0;
        // ---- names to begin with: the calendar's own for that day, the usual ones
        let mut names: Vec<(usize, String)> = Vec::new();
        let here = crate::calendar::own(picked);
        if !here.is_empty() && !own.iter().any(|d| d.name == here) {
            names.push((love::NAMES.len(), here));
        }
        if own.len() < 3 {
            names.extend(love::names().into_iter().map(String::from).enumerate());
        }
        let (mut bx, mut lines) = (lx, if wide { 2 } else { 1 });
        for (i, name) in &names {
            let name = c.fit(name, 11.0, lw - 20.0);
            let bw = c.text_width(&name, 11.0) + 20.0;
            if bx + bw > lx + lw {
                lines -= 1;
                if lines == 0 {
                    break;
                }
                (bx, top) = (lx, top + 26.0);
            }
            let hit = Hit::LoveDayName(*i as u8);
            c.rrect(bx, top, bw, 22.0, 11.0, love::COLOR, a * mix(0.14, 0.3, cx.hv(hit)));
            c.text(&name, bx + bw / 2.0, top + 11.0, 11.0, 0.5, 0.5, WHITE, a * 0.9);
            hits.add(bx, top - 2.0, bw, 26.0, hit);
            bx += bw + 6.0;
        }
        if !names.is_empty() {
            top += 30.0;
        }
    } else {
        choices(c, cx, (x, y + h - 68.0, w), a, hits);
    }
    // ---- all that come, the nearest first
    let fit = fits(if month { y + h } else { y + h - 72.0 } - top);
    let parts = if wide { rows.len().div_ceil(fit.max(1)).max(1) } else { pages + 1 };
    part %= parts;
    if parts > 1 {
        let t = match part {
            _ if wide => format!("{}/{parts}", part + 1),
            0 => tr("The list", "Danh sách").into(),
            p if p == pages => tr("Calendar", "Lịch").into(),
            p => format!("{p}/{pages}"),
        };
        more_button(c, cx, &t, (right, y), a, hits);
    }
    let from = if wide { part } else { part.saturating_sub(1) } * fit;
    for (i, (which, party, _)) in rows.iter().skip(from).take(fit).enumerate() {
        let by = top + i as f32 * row;
        let del = which.map(|w| Hit::LoveDayDel(w as u8));
        let rw = lw - if del.is_some() { 26.0 } else { 0.0 };
        day_row(c, Kind::Love, party, (lx, by, rw, row - 6.0), true, a);
        if month {
            // (shown in the calendar)
            hits.add(lx, by, rw, row - 6.0, Hit::Calendar(Some(party.1)));
        }
        if let Some(hit) = del {
            let (mx, my) = (lx + lw - 11.0, by + (row - 6.0) / 2.0);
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
    let kind = love::kind();
    tiles::tile(c, (x, y, w, th), kind.color(), a);
    hits.add(x, y, w, th, Hit::LoveOpen);
    widget::widget_head(c, kind.icon(), if kind == Kind::Love { tr("Love days", "Ngày yêu") } else { tr("Single days", "Ngày độc thân") }, kind.color(), (x, y), a);
    // the faces on the left, the count on the right
    let r = if wide { 30.0 } else { 19.0 };
    let half = w * if wide { 0.5 } else { 0.46 };
    let cy = y + 34.0 + r + if wide { 8.0 } else { 6.0 };
    let mid = x + half / 2.0 + 4.0;
    let apart = couple(c, cx, kind, (mid, cy, half), r, play, false, a, hits);
    counter(c, cx, kind, today, (x + half + (w - half) / 2.0, y + 32.0, w - half - 10.0), if wide { 44.0 } else { 28.0 }, a, hits);
    hearts(c, play, (mid, cy), (kind == Kind::Love).then_some((mid - apart, mid + apart)), a);
    if wide && kind == Kind::Love && kind.since().is_some() {
        let (tx, room) = (x + w / 2.0 + 4.0, w / 2.0 - 18.0);
        touches(c, cx, today, (tx, y + th - 38.0, room, 28.0), a, hits);
        said(c, cx, (tx - 6.0, y + 30.0, room + 12.0, th - 38.0), a, hits);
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
        let ask = match kind {
            Kind::Love if love::lovers() => tr("Together since which day?", "Yêu nhau từ ngày nào?"),
            Kind::Love => tr("Together since which day?", "Bên nhau từ ngày nào?"),
            Kind::Single => tr("Single since which day?", "Độc thân từ ngày nào?"),
        };
        c.text(&c.fit(ask, 13.0, room), mid, y + 14.0, 13.0, 0.5, 0.5, WHITE, a * 0.9);
        let fw = 142.0f32.min(room);
        c.rrect(mid - fw / 2.0, y + 30.0, fw, 30.0, 10.0, WHITE, a * 0.10);
        widget::edit_text(c, cx, kind.field(), "", hint, (mid - fw / 2.0 + 13.0, y + 45.0, fw - 26.0), 13.0, 1.0, a, hits);
        c.text(if kind == Kind::Single || !together::joined() { tr("Kept only on this computer", "Chỉ lưu trên máy này") } else { tr("The same for both of you", "Dùng chung cho hai người") }, mid, y + 76.0, 10.5, 0.5, 0.5, WHITE, a * 0.45);
        return y + 86.0;
    };
    let n = kind.now(today).unwrap_or_default();
    // in days, or in what was clicked for
    let (years, months, _) = love::span(since, today);
    let whole = (n - love::from_one() as i64).max(0);
    let (n2, unit) = match UNIT.load(Ordering::Relaxed) {
        _ if n < 0 => (n, String::new()),
        1 => (whole / 7, tr("weeks", "tuần").into()),
        2 => (years as i64 * 12 + months as i64, tr("months", "tháng").into()),
        3 => (whole * 24 + love::hour() as i64, tr("hours", "giờ").into()),
        _ => (n, String::new()),
    };
    let (number, word) = (love::grouped(n2), if unit.is_empty() { count_word(n, kind).to_string() } else { format!("{unit} {}", kind.word()) });
    let word = word.as_str();
    // the word after the number, or under it where there is no room
    let wpx = if big > 40.0 { 14.0 } else { 11.5 };
    let (nw, ww) = (c.text_width(&number, big), c.text_width(word, wpx));
    let beside = nw + 7.0 + ww <= room;
    let ny = y + big * 0.5;
    let nx = mid - if beside { (nw + 7.0 + ww) / 2.0 } else { nw / 2.0 };
    home::bold(c, &number, nx, ny, big, 0.0, 0.5, WHITE, a);
    hits.add(nx, ny - big / 2.0, nw, big, Hit::LoveUnit);
    let mut y = ny + big * 0.5 + 11.0;
    if beside {
        c.text(word, nx + nw + 7.0, ny + big * 0.18, wpx, 0.0, 0.5, WHITE, a * 0.7);
    } else {
        c.text(word, mid, y - 4.0, wpx, 0.5, 0.5, WHITE, a * 0.7);
        y += 12.0;
    }
    let long = if n < 0 { String::new() } else { love::span_text(since, today) };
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
    y + 12.0
}

fn count_word(n: i64, kind: Kind) -> &'static str {
    match (n < 0, kind) {
        (true, _) => tr("days to go", "ngày nữa"),
        (_, Kind::Love) if love::lovers() => tr("days in love", "ngày yêu"),
        (_, Kind::Love) => tr("days together", "ngày bên nhau"),
        _ => tr("days single", "ngày độc thân"),
    }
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
        // what went between the two; a dot: something new
        if together::joined() {
            let (bx, hit) = (x + w - bw - 18.0, Hit::LoveLog(true));
            c.circle(bx, y + 8.0, 10.0, love::COLOR, a * mix(0.16, 0.34, cx.hv(hit)));
            ic(c, '\u{E8BD}', "\"", bx, y + 8.0, 10.0, WHITE, a * 0.9);
            if love::UNREAD.load(Ordering::Relaxed) {
                c.circle(bx + 7.0, y + 1.0, 3.5, RED, a);
            }
            hits.add(bx - 13.0, y - 5.0, 26.0, 26.0, hit);
        }
    }
    c.text(tr("Days to remember", "Ngày quan trọng"), x, y + 8.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
    let row = if h > 190.0 { 44.0 } else { 34.0 };
    // two columns where a row would be very wide
    let cols = if w > 420.0 { 2 } else { 1 };
    let tw = (w - 8.0 * (cols as f32 - 1.0)) / cols as f32;
    let fit = ((h - 20.0) / row).floor().clamp(0.0, 4.0) as usize * cols;
    for (i, party) in all.iter().take(fit).enumerate() {
        let (pa, dy) = pop(cx, i);
        day_row(c, love::kind(), party, (x + (i % cols) as f32 * (tw + 8.0), y + 22.0 + (i / cols) as f32 * row + dy, tw, row - 6.0), row > 40.0, a * pa);
    }
}

/// A day to celebrate: what, how long until then; `dated`: when, under it, and the name has all
/// the room.
fn day_row(c: &mut Canvas, kind: Kind, (what, on, left): &love::Party, (x, y, w, h): Area, dated: bool, a: f32) {
    let m = y + h / 2.0;
    c.rrect(x, y, w, h, 11.0, if *left == 0 { kind.color() } else { WHITE }, a * if *left == 0 { 0.28 } else { 0.06 });
    ic(c, kind.icon(), "\u{2665}", x + 14.0, m, 10.0, kind.color(), a);
    let soon = love::left_text(*left);
    let (px, sy) = if dated { (10.5, m + 8.0) } else { (11.0, m) };
    let room = w - if dated { 36.0 } else { c.text_width(&soon, px) + 46.0 };
    let col = if *left <= 7 { kind.color() } else { WHITE };
    c.text(&soon, x + w - 11.0, sy, px, 1.0, 0.5, col, a * if *left <= 7 { 1.0 } else { 0.7 });
    home::bold(c, &c.fit(what, 12.0, room), x + 26.0, if dated { m - 7.0 } else { m }, 12.0, 0.0, 0.5, WHITE, a);
    if dated {
        c.text(&day_text(*on), x + 26.0, sy, px, 0.0, 0.5, WHITE, a * 0.6);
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
    portrait(c, second, (px, cy, r), love::kind().color(), mix(0.55, 0.9, hov), (WHITE, BLACK), a);
    if hov > 0.0 {
        c.circle(px, cy, r, BLACK, a * 0.5 * hov);
        ic(c, IC_CAMERA, "+", px, cy, 15.0, WHITE, a * hov);
    }
    hits.add(home - r, cy - r, 2.0 * r, 2.0 * r, hit);
}

/// The picture in its ring, else the first letter of the name, in `ink` on `ground`.
fn portrait(c: &mut Canvas, second: bool, (px, cy, r): (f32, f32, f32), col: Rgb, ring: f32, (ink, ground): (Rgb, Rgb), a: f32) {
    c.circle(px, cy, r + 2.5, col, a * ring);
    c.circle(px, cy, r + 0.8, ground, a);
    match hub::love_picture(second) {
        Some(p) => c.image_wh(&p.2, p.0, p.1, px - r, cy - r, 2.0 * r, 2.0 * r, r, a),
        None => {
            c.circle(px, cy, r, col, a * 0.22);
            let first = love::text(if second { love::NAME_B } else { love::NAME_A }).chars().next().map(|l| l.to_uppercase().to_string());
            match first {
                Some(l) => home::bold(c, &l, px, cy, r * 0.9, 0.5, 0.5, ink, a * 0.95),
                None => {
                    ic(c, '\u{E77B}', "?", px, cy, r * 0.8, ink, a * 0.5);
                }
            }
        }
    }
}

/// A name under its picture, in the middle; a click types it.
fn name_field(c: &mut Canvas, cx: &Ctx, id: u8, hint: &str, (px, mid, room): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let typed = cx.typing.as_ref().filter(|t| t.0 == id).map(|t| t.1.clone());
    let name = love::text(id);
    let shown = typed.as_deref().unwrap_or(&name);
    let w = (c.text_width(if shown.is_empty() { hint } else { shown }, 13.0) + 8.0).min(room);
    widget::edit_text(c, cx, id, &name, hint, (px - w / 2.0 + 4.0, mid, w), 13.0, 0.95, a, hits);
}
