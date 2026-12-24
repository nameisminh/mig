//! The Today page: the notifications that came in, the calendar's next events and the to-dos
//! left, on one page. Side by side in the wide panel, one above the other in the compact one.

use super::*;
use crate::studio::{Action, HISTORY};

const HEAD: f32 = 22.0;
const NOTE_H: f32 = 40.0;
const ROW: f32 = 25.0;

type Area = (f32, f32, f32, f32);

pub(super) fn today_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): Area, a: f32, hits: &mut Hits) {
    let (year, month, day, dow) = cx.info.ymd;
    if year == 0 {
        return;
    }
    // the day, and what it is (a holiday, the name given to it)
    let date = i18n::date_line(year, month, day, dow);
    home::bold(c, &date, x, y + 10.0, 16.0, 0.0, 0.5, WHITE, a);
    let used = c.text_width(&date, 16.0);
    let title = c.fit(&crate::calendar::title((year, month, day)), 12.0, (w - used - 16.0).max(1.0));
    c.text(&title, x + w, y + 11.0, 12.0, 1.0, 0.5, crate::TIMER_FOCUS, a);

    let (top, room) = (y + 30.0, h - 30.0);
    if w > 400.0 {
        let left = (w - 20.0) * 0.55;
        let (rx, rw) = (x + left + 20.0, w - left - 20.0);
        c.rect(x + left + 10.0, top + 4.0, 1.0, room - 8.0, WHITE, a * 0.09);
        notes(c, cx, (x, top, left, room), a, hits);
        events(c, cx, (rx, top, rw, HEAD + 4.0 * ROW), a, hits);
        let used = HEAD + 4.0 * ROW + 10.0;
        tasks(c, cx, (rx, top + used, rw, room - used), a, hits);
    } else {
        let (n, e) = (HEAD + 2.0 * NOTE_H, HEAD + 2.0 * ROW);
        notes(c, cx, (x, top, w, n), a, hits);
        events(c, cx, (x, top + n + 6.0, w, e), a, hits);
        let used = n + e + 12.0;
        tasks(c, cx, (x, top + used, w, room - used), a, hits);
    }
}

/// A part's name, and a small button at its right end.
fn head(c: &mut Canvas, cx: &Ctx, name: &str, action: Option<(&str, Hit)>, (x, y, w, _): Area, a: f32, hits: &mut Hits) {
    c.text(name, x, y + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
    if let Some((label, hit)) = action {
        let bw = c.text_width(label, 11.0) + 16.0;
        c.rrect(x + w - bw, y, bw, 18.0, 9.0, WHITE, a * mix(0.07, 0.18, cx.hv(hit)));
        c.text(label, x + w - bw / 2.0, y + 9.0, 11.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(x + w - bw, y - 2.0, bw, 22.0, hit);
    }
}

/// A line where a part has nothing to list.
fn nothing(c: &mut Canvas, text: &str, (x, y, w, _): Area, a: f32) {
    let text = c.fit(text, 12.0, w);
    c.text(&text, x, y + HEAD + 12.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
}

fn notes(c: &mut Canvas, cx: &Ctx, r: Area, a: f32, hits: &mut Hits) {
    let (x, y, w, h) = r;
    let name = tr("Notifications", "Thông báo");
    // not while the screen is shared, nor in private mode
    if crate::extras::hide_notifications() {
        head(c, cx, name, None, r, a, hits);
        return nothing(c, tr("Hidden while private or sharing", "Đang ẩn vì riêng tư hoặc chia sẻ màn hình"), r, a);
    }
    HISTORY.with_borrow(|q| {
        let clear = (!q.is_empty()).then_some((tr("Clear", "Xoá"), Hit::Set(Setting::Studio(Action::Clear))));
        head(c, cx, name, clear, r, a, hits);
        if q.is_empty() {
            let text = if cx.notif.0 == 2 { tr("Turned off in Settings", "Đang tắt trong Cài đặt") } else { tr("Nothing new", "Chưa có gì mới") };
            return nothing(c, text, r, a);
        }
        let now = crate::ai::unix_now();
        let fits = ((h - HEAD) / NOTE_H).floor().max(0.0) as usize;
        for (i, n) in q.iter().take(fits).enumerate() {
            let (k, dy) = pop(cx, i);
            let (a, top) = (a * k, y + HEAD + i as f32 * NOTE_H + dy);
            let mid = top + NOTE_H / 2.0;
            let hit = Hit::Note(n.id);
            if !n.aumid.is_empty() {
                c.rrect(x - 5.0, top + 1.0, w + 10.0, NOTE_H - 2.0, 10.0, WHITE, a * 0.08 * cx.hv(hit));
                hits.add(x - 5.0, top, w + 10.0, NOTE_H, hit);
            }
            crate::act_draw::app_badge(c, &n.app, n.icon.as_deref(), x + 13.0, mid, 13.0, 12.0, a);
            let tx = x + 35.0;
            let time = crate::ical::short_when(n.at, now);
            c.text(&time, x + w, mid - 8.0, 10.5, 1.0, 0.5, WHITE, a * 0.5);
            let title = if n.title.is_empty() { &n.app } else { &n.title };
            let title = c.fit(title, 12.5, x + w - tx - c.text_width(&time, 10.5) - 8.0);
            c.text(&title, tx, mid - 8.0, 12.5, 0.0, 0.5, WHITE, a * 0.95);
            let body = c.fit(&n.body.replace(['\r', '\n'], " "), 11.5, x + w - tx);
            c.text(&body, tx, mid + 8.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
        }
    });
}

fn events(c: &mut Canvas, cx: &Ctx, r: Area, a: f32, hits: &mut Hits) {
    let (x, y, w, h) = r;
    let linked = !crate::ical::url().trim().is_empty();
    let list = crate::ical::upcoming();
    let link = (!linked).then_some((tr("Link calendar", "Nối lịch"), Hit::CalendarLink));
    head(c, cx, tr("Coming up", "Sắp tới"), link, r, a, hits);
    if list.is_empty() {
        let text = if linked { tr("Nothing in the next 7 days", "7 ngày tới chưa có gì") } else { tr("Google or Outlook events", "Sự kiện từ Google, Outlook") };
        return nothing(c, text, r, a);
    }
    let now = crate::ai::unix_now();
    let fits = ((h - HEAD) / ROW).floor().max(0.0) as usize;
    for (i, e) in list.iter().take(fits).enumerate() {
        let (k, dy) = pop(cx, i);
        let (a, mid) = (a * k, y + HEAD + (i as f32 + 0.5) * ROW + dy);
        // an all-day one: the day without a time
        let when = crate::ical::short_when(e.at, now);
        let when = match (e.all_day, when.split_once(' ')) {
            (false, _) => when,
            (true, Some((day, _))) => day.to_string(),
            (true, None) => tr("All day", "Cả ngày").to_string(),
        };
        // the next one is lit
        let col = if i == 0 { crate::TIMER_FOCUS } else { WHITE };
        c.rrect(x, mid - 7.0, 3.0, 14.0, 1.5, col, a * if i == 0 { 1.0 } else { 0.3 });
        c.text(&when, x + w, mid, 11.5, 1.0, 0.5, col, a * if i == 0 { 1.0 } else { 0.6 });
        let title = if e.title.is_empty() { tr("Event", "Sự kiện") } else { &e.title };
        let mut room = w - 20.0 - c.text_width(&when, 11.5);
        // its online meeting
        if e.link.is_some() {
            let (label, hit) = (tr("Join", "Vào họp"), Hit::Join(i));
            let bw = c.text_width(label, 10.5) + 14.0;
            let bx = x + 11.0 + room - bw;
            c.rrect(bx, mid - 9.0, bw, 18.0, 9.0, crate::TIMER_FOCUS, a * mix(0.2, 0.4, cx.hv(hit)));
            c.text(label, bx + bw / 2.0, mid, 10.5, 0.5, 0.5, crate::TIMER_FOCUS, a);
            hits.add(bx - 2.0, mid - ROW / 2.0, bw + 4.0, ROW, hit);
            room -= bw + 6.0;
        }
        let title = c.fit(title, 12.5, room);
        c.text(&title, x + 11.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.92);
    }
}

fn tasks(c: &mut Canvas, cx: &Ctx, r: Area, a: f32, hits: &mut Hits) {
    let (x, y, w, h) = r;
    let left: Vec<usize> = (0..cx.todos.len()).filter(|&i| !cx.todos[i].done).collect();
    let name = tr("To do", "Việc cần làm");
    let name = if left.is_empty() { name.to_string() } else { format!("{name} · {}", left.len()) };
    head(c, cx, &name, Some((tr("Open", "Mở"), Hit::TodoOpen)), r, a, hits);
    if left.is_empty() {
        let text = if cx.todos.is_empty() { tr("Nothing yet", "Chưa có việc nào") } else { tr("All done", "Xong hết rồi") };
        return nothing(c, text, r, a);
    }
    let fits = ((h - HEAD) / ROW).floor().max(0.0) as usize;
    for (k, &i) in left.iter().take(fits).enumerate() {
        let (p, dy) = pop(cx, k);
        let (a, mid) = (a * p, y + HEAD + (k as f32 + 0.5) * ROW + dy);
        let hit = Hit::TodoToggle(i);
        let hov = cx.hv(hit);
        c.rrect(x - 5.0, mid - ROW / 2.0 + 1.0, w + 10.0, ROW - 2.0, 8.0, WHITE, a * 0.08 * hov);
        c.ring(x + 8.0, mid, 6.5, 1.5, mix_rgb(WHITE, GREEN, hov), a * mix(0.55, 1.0, hov), 1.0);
        let text = c.fit(&cx.todos[i].text, 12.5, w - 24.0);
        c.text(&text, x + 23.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.92);
        hits.add(x - 5.0, mid - ROW / 2.0, w + 10.0, ROW, hit);
    }
}
