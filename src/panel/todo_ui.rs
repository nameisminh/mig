//! The Reminders tab.

use super::*;

pub(super) fn alarm_slots(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, width: f32, h: f32, a: f32, hits: &mut Hits) {
    let count = cx.alarm_count;
    let more = count < cx.alarms.len();
    let n = cx.alarms.len() as f32;
    // the last column deletes the selected alarm (a bin, apart from the time's − / +)
    let tw = if h > 20. { 40. } else { width / (n + 1.) };
    let step = (width - tw) / n;
    let tx = x + width - tw;
    let hot = cx.hv(Hit::AlarmDel);
    c.rrect(tx + 1., mid - h * 0.5, tw - 2., h, h * 0.36, WHITE, a * (0.05 + 0.1 * hot));
    ic(c, IC_TRASH, "×", tx + tw / 2., mid, if h > 20. { 13. } else { 10. },
        if hot > 0. { [255, 135, 125] } else { WHITE }, a * if hot > 0. { 1. } else { 0.6 });
    hits.add(tx, mid - h * 0.5, tw, h, Hit::AlarmDel);
    if more {
        let left = x + step * count as f32;
        let bw = if h > 20. { 40. } else { step };
        c.rrect(left+1.,mid-h*0.5,bw-2.,h,h*0.36,GREEN,a*(0.14+0.14*cx.hv(Hit::AlarmAdd)));
        let r = h.min(bw)*0.22;
        c.rrect(left+bw/2.-r,mid-0.9,2.*r,1.8,0.9,GREEN,a);
        c.rrect(left+bw/2.-0.9,mid-r,1.8,2.*r,0.9,GREEN,a);
        hits.add(left,mid-h*0.5,bw,h,Hit::AlarmAdd);
    }
    for (i, alarm) in cx.alarms[..count].iter().enumerate() {
        let hit = Hit::AlarmSlot(i);
        let left = x + i as f32 * step;
        let selected = i == cx.alarm_slot;
        let color = if alarm.on { crate::TIMER_FOCUS } else { WHITE };
        c.rrect(left + 1.0, mid - h * 0.5, step - 2.0, h, h * 0.36, color,
            a * if selected { 0.25 } else { 0.05 + 0.1 * cx.hv(hit) });
        let text = if step >= 57.0 { crate::remind::hhmm(alarm.at) } else { (i + 1).to_string() };
        c.text(&text, left + step * 0.5, mid, if h > 20.0 { 12.5 } else { 11.0 },
            0.5, 0.5, color, a * if selected || alarm.on { 1.0 } else { 0.6 });
        if selected {
            c.rrect(left + step * 0.3, mid + h * 0.5 - 1.5, step * 0.4, 1.5, 0.75, color, a);
        }
        hits.add(left, mid - h * 0.5, step, h, hit);
    }
}

pub(super) fn todo_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let (x_all, w_all) = (x, w);
    // the alarm and the break reminder share a card, like the settings rows
    c.rrect(x, y, w, 88.0, 14.0, WHITE, a * 0.07);
    c.rect(x + 12.0, y + 48.0, w - 24.0, 1.0, WHITE, a * 0.06);
    let (x, w) = (x + 8.0, w - 20.0);
    let right = x + w;
    // the alarm: icon, label, time with - / +, switch
    let mid = y + 24.0;
    let alarm = cx.alarms[cx.alarm_slot];
    let (on, at) = (alarm.on, alarm.at);
    alarm_slots(c, cx, x + 22.0, mid - 8.0, (w - 180.0).min(150.0), 17.0, a, hits);
    ic(c, crate::remind::IC_ALARM, "A", x + 9.0, mid, 15.0, if on { crate::TIMER_FOCUS } else { WHITE }, a);
    // the alarm's name: click to rename it, Enter to keep
    let (name, typing) = &cx.alarm_name;
    let nx = x + 26.0;
    let room = right - 38.0 - 14.0 - 22.0 - 52.0 - 22.0 - nx - 8.0;
    let shown = if *typing { name.clone() } else { c.fit(name, 11.0, room) };
    let nw = c.text_width(&shown, 11.0);
    let hov = cx.hv(Hit::AlarmLabel);
    if *typing || hov > 0.0 {
        c.rrect(nx - 4.0, mid + 1.0, (nw + 8.0).max(40.0).min(room + 8.0), 15.0, 5.0, WHITE, a * if *typing { 0.14 } else { 0.08 * hov });
    }
    c.text(&shown, nx, mid + 8.0, 11.0, 0.0, 0.5, WHITE, a * if *typing { 0.95 } else { 0.5 });
    if *typing {
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if blink {
            c.rrect(nx + nw + 1.5, mid + 2.5, 1.4, 11.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(nx - 4.0, mid + 1.0, room + 8.0, 15.0, Hit::AlarmLabel);
    toggle(c, cx, right, mid, on, Hit::AlarmToggle, a, hits);
    let tx = right - 38.0 - 14.0 - 22.0 - 52.0 - 22.0;
    for (up, bx) in [(false, tx + 11.0), (true, tx + 22.0 + 52.0 + 11.0)] {
        let hov = cx.hv(Hit::AlarmStep(up));
        let k = bump(cx, Hit::AlarmStep(up));
        c.circle(bx, mid, 11.0 * k, WHITE, a * mix(0.12, 0.24, hov));
        // minus / plus drawn as bars
        c.rrect(bx - 5.0 * k, mid - k, 10.0 * k, 2.0 * k, k, WHITE, a);
        if up {
            c.rrect(bx - k, mid - 5.0 * k, 2.0 * k, 10.0 * k, k, WHITE, a);
        }
        hits.add(bx - 13.0, mid - 13.0, 26.0, 26.0, Hit::AlarmStep(up));
    }
    // the time: click it and type one (7:30, 0730, or just the hour)
    num_field(c, cx, N_ALARM, &crate::remind::hhmm(at), (tx + 22.0 + 26.0, mid), 0.5, 17.0, if on { 1.0 } else { 0.55 }, a, hits);

    // the break reminder
    let mid = y + 68.0;
    ic(c, crate::remind::IC_EYE, "E", x + 9.0, mid, 15.0, WHITE, a * 0.8);
    c.text(tr("Break reminder", "Nhắc nghỉ mắt"), x + 26.0, mid, 12.5, 0.0, 0.5, WHITE, a * 0.85);
    let seg_w = 38.0;
    let n = crate::remind::BREAKS.len() as f32;
    let x0 = right - seg_w * n;
    c.rrect(x0, mid - 11.0, seg_w * n, 22.0, 11.0, WHITE, a * 0.08);
    let (pos, shown) = pill(mkey("breaks", 0), crate::remind::BREAKS.iter().position(|m| *m == cx.break_every));
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        if cx.break_every != *m && cx.hv(Hit::Break(*m)) > 0.0 {
            c.rrect(x0 + seg_w * i as f32 + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.14 * cx.hv(Hit::Break(*m)));
        }
    }
    if shown > 0.0 {
        c.rrect(x0 + seg_w * pos + 2.0, mid - 9.0, seg_w - 4.0, 18.0, 9.0, WHITE, a * 0.92 * shown);
    }
    for (i, m) in crate::remind::BREAKS.iter().enumerate() {
        let sx = x0 + seg_w * i as f32;
        let k = chosen_k(pos, i, shown);
        let t = if *m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m}'") };
        c.text(&t, sx + seg_w / 2.0, mid, 11.0, 0.5, 0.5, mix_rgb(WHITE, BLACK, k), a * mix(0.75, 1.0, k));
        hits.add(sx, mid - 13.0, seg_w, 26.0, Hit::Break(*m));
    }

    // the to-do box
    let (text, focus) = cx.todo;
    let (x, w) = (x_all, w_all);
    let (fh, fy) = (32.0, y + 96.0);
    let hov = cx.hv(Hit::TodoField);
    c.rrect(x, fy, w, fh, fh / 2.0, WHITE, a * if focus { 0.16 } else { mix(0.08, 0.12, hov) });
    let tx = x + 16.0;
    if text.is_empty() && !focus {
        c.text(tr("Add a to-do, then Enter", "Thêm việc cần làm rồi Enter"), tx, fy + fh / 2.0, 12.5, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        let room = w - 32.0;
        let mut shown: &str = text;
        while c.text_width(shown, 13.0) > room {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, tx, fy + fh / 2.0, 13.0, 0.0, 0.5, WHITE, a);
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            let cxp = tx + c.text_width(shown, 13.0) + 2.0;
            c.rrect(cxp, fy + 9.0, 1.6, fh - 18.0, 0.8, WHITE, a * 0.9);
        }
    }
    hits.add(x, fy, w, fh, Hit::TodoField);

    // the list: undone first, as many as fit
    let row = 25.0;
    let top = fy + fh + 6.0;
    let fit_n = ((y + h - top) / row).floor().max(0.0) as usize;
    let mut order: Vec<usize> = (0..cx.todos.len()).collect();
    order.sort_by_key(|&i| cx.todos[i].done);
    let more = order.len().saturating_sub(fit_n);
    let shown_n = if more > 0 { fit_n.saturating_sub(1) } else { order.len() };
    for (k, &i) in order.iter().take(shown_n).enumerate() {
        let t = &cx.todos[i];
        let ry = top + k as f32 * row;
        let mid = ry + row / 2.0;
        let hov = matches!(cx.hover, Some(Hit::TodoToggle(j)) | Some(Hit::TodoDel(j)) | Some(Hit::TodoPin(j)) | Some(Hit::TodoRemind(j)) if j == i);
        if hov || cx.hv(Hit::TodoToggle(i)) > 0.0 {
            c.rrect(x - 4.0, ry + 1.0, w + 8.0, row - 2.0, 8.0, WHITE, a * 0.06 * cx.hv(Hit::TodoToggle(i)).max(cx.hv(Hit::TodoDel(i))));
        }
        // the tick circle
        if t.done {
            c.circle(x + 9.0, mid, 7.5, GREEN, a);
            c.rrect(x + 5.0, mid - 1.0, 8.0, 2.0, 1.0, BLACK, a);
        } else {
            c.circle(x + 9.0, mid, 7.5, WHITE, a * 0.55);
            c.circle(x + 9.0, mid, 6.0, BLACK, a);
        }
        // the pin and the reminder: shown when set, or under the cursor
        let now = crate::remind::unix_now();
        let bx = right - 34.0;
        let when = (t.at > now).then(|| crate::remind::left_text(t.at, now));
        let again = when.is_some() && t.every != crate::say_when::Every::No;
        let rw = when.as_ref().map_or(22.0, |s| c.text_width(s, 10.0) + 28.0);
        let rx = bx - rw - 5.0;
        if hov || when.is_some() {
            let on = when.is_some();
            c.rrect(rx, mid - 10.0, rw, 20.0, 10.0, if on { [255, 200, 80] } else { WHITE }, a * if on { 0.9 } else { mix(0.06, 0.16, cx.hv(Hit::TodoRemind(i))) });
            ic(c, if again { '\u{E8EE}' } else { '\u{EA8F}' }, "R", rx + 11.0, mid, 10.0, if on { BLACK } else { WHITE }, a * 0.9);
            if let Some(s) = &when {
                c.text(s, rx + 20.0, mid, 10.0, 0.0, 0.5, BLACK, a);
            }
            hits.add(rx, mid - 11.0, rw, 22.0, Hit::TodoRemind(i));
        }
        if hov || t.pin {
            c.circle(bx + 10.0, mid, 10.0, if t.pin { [90, 170, 255] } else { WHITE }, a * if t.pin { 0.9 } else { mix(0.06, 0.16, cx.hv(Hit::TodoPin(i))) });
            ic(c, if t.pin { IC_PINNED } else { IC_PIN }, "P", bx + 10.0, mid, 10.0, WHITE, a * 0.95);
            hits.add(bx, mid - 11.0, 21.0, 22.0, Hit::TodoPin(i));
        }
        let label = c.fit(&t.text, 12.5, rx - x - 32.0);
        let alpha = if t.done { 0.4 } else { 0.9 };
        c.text(&label, x + 24.0, mid, 12.5, 0.0, 0.5, WHITE, a * alpha);
        if t.done {
            let lw = c.text_width(&label, 12.5);
            c.rrect(x + 24.0, mid - 0.5, lw, 1.2, 0.6, WHITE, a * 0.45);
        }
        hits.add(x - 4.0, ry, rx - x - 2.0, row, Hit::TodoToggle(i));
        if hov {
            c.circle(right - 10.0, mid, 9.0, [60, 60, 64], a);
            ic(c, IC_X, "x", right - 10.0, mid, 8.0, WHITE, a);
        }
        hits.add(right - 22.0, ry, 26.0, row, Hit::TodoDel(i));
    }
    if more > 0 {
        let ry = top + shown_n as f32 * row + row / 2.0;
        let t = format!("+{} {}", order.len() - shown_n, tr("more", "việc nữa"));
        c.text(&t, x + 24.0, ry, 11.5, 0.0, 0.5, WHITE, a * 0.45);
    } else if cx.todos.is_empty() {
        c.text(tr("Nothing to do. Nice!", "Chưa có việc gì. Tuyệt!"), x + w / 2.0, top + 30.0, 12.0, 0.5, 0.5, WHITE, a * 0.35);
    }
}
