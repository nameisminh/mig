//! The Search tab and the translator.

use super::*;

/// A language's name from its code ("en" -> English), or the code itself.
pub(super) fn lang_name(code: &str) -> String {
    TR_LANGS.iter().find(|l| l.0 == code).map_or_else(|| code.to_uppercase(), |l| tr(l.1, l.2).to_string())
}

/// `s` wrapped to `w`, its own line breaks kept (blank lines too), at most `max` lines.
pub(super) fn wrap_lines(c: &Canvas, s: &str, px: f32, w: f32, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        if para.trim().is_empty() {
            out.push(String::new());
        } else {
            out.extend(wrap(c, para, px, w, max));
        }
    }
    if out.len() > max {
        out.truncate(max);
        if let Some(last) = out.last_mut() {
            *last = c.fit(&format!("{last} …"), px, w);
        }
    }
    out
}


/// What the translator shows (main's state).
pub struct TrView<'a> {
    pub edit: &'a crate::textbox::TextBox,
    pub out: &'a str,
    /// the language detected
    pub from: &'a str,
    /// source and target, indices into TR_LANGS
    pub sl: usize,
    pub tl: usize,
    /// translating now
    pub busy: bool,
    /// a language list open: the source's (true) or the target's
    pub pick: Option<bool>,
}

/// The typed text in lines of width `w`, every character kept where it is: (first character's
/// index, the line, where each of its carets sits from the line's left: n + 1 of them). A line
/// break ends a line; a word that does not fit moves down. Each letter is measured once.
pub(super) fn editor(c:&mut Canvas,cx:&Ctx,edit:&crate::textbox::TextBox,(x,by,bw):(f32,f32,f32),max:usize,focus:bool,a:f32,hits:&mut Hits){
    let (px,lead,pad)=(13.5,19.0,12.0);
    let text=&edit.text;
    if text.is_empty() {
        c.text(tr("Type or paste text", "Nhập hoặc dán chữ"), x + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.4);
    }
    // Reuse line breaks and caret positions while a tab animates or the cursor blinks.
    type Layout=std::rc::Rc<Vec<(usize,String,Vec<f32>)>>;
    thread_local!{static LAST:std::cell::RefCell<Option<(String,f32,f32,Layout)>>=const{std::cell::RefCell::new(None)};}
    let lines=LAST.with(|cell|{
        let mut cached=cell.borrow_mut();
        if let Some((value,width,scale,rows))=&*cached {
            if value==text && *width==bw && *scale==c.scale{return rows.clone()}
        }
        let rows=std::rc::Rc::new(edit_lines(c,text,px,bw-2.0*pad-18.0));
        *cached=Some((text.clone(),bw,c.scale,rows.clone()));
        rows
    });
    // keep the caret's line in view
    let caret = edit.caret;
    let cl = lines.iter().rposition(|(s, _, _)| *s <= caret).unwrap_or(0);
    let first = cl.saturating_sub(max - 1);
    let sel = edit.sel();
    for (row, (start, line, xs)) in lines.iter().enumerate().skip(first).take(max) {
        let ly = by + pad + 9.0 + (row - first) as f32 * lead;
        let n = xs.len() - 1;
        let x_at = |_: &Canvas, k: usize| x + pad + xs[k.min(n)];
        if let Some((s0, s1)) = sel {
            let (a0, a1) = (s0.max(*start), s1.min(start + n));
            if a0 < a1 || (s0 <= *start && s1 > start + n) {
                let (l, r) = (x_at(c, a0.saturating_sub(*start)), x_at(c, a1.max(*start) - start));
                c.rrect(l, ly - 9.0, (r - l).max(4.0), 18.0, 3.0, cx.accent, a * 0.4);
            }
        }
        c.text(line, x + pad, ly, px, 0.0, 0.5, WHITE, a);
        // a click between two letters puts the caret there
        let mut prev = x;
        for k in 0..=n {
            let here = x_at(c, k);
            let next = if k < n { (here + x_at(c, k + 1)) / 2.0 } else { x + bw };
            hits.add(prev, ly - lead / 2.0, next - prev, lead, Hit::TrAt(start + k));
            prev = next;
        }
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink && row == cl && sel.is_none() {
            c.rrect(x_at(c, caret - start) + 0.5, ly - 9.0, 1.6, 18.0, 0.8, WHITE, a * 0.9);
        }
    }
}

pub(super) fn edit_lines(c: &Canvas, s: &str, px: f32, w: f32) -> Vec<(usize, String, Vec<f32>)> {
    let mut out = Vec::new();
    let mut at = 0;
    for para in s.split('\n') {
        let chars: Vec<char> = para.chars().collect();
        let widths: Vec<f32> = chars.iter().map(|ch| c.text_width(ch.encode_utf8(&mut [0; 4]), px)).collect();
        let mut i = 0;
        loop {
            // as many characters as fit, then back to the last space
            let (mut j, mut run) = (i, 0.0);
            while j < chars.len() && run + widths[j] <= w {
                run += widths[j];
                j += 1;
            }
            if j < chars.len() {
                if let Some(sp) = (i + 1..j).rev().find(|&k| chars[k] == ' ') {
                    j = sp + 1;
                }
                j = j.max(i + 1);
            }
            let mut xs = vec![0.0];
            for k in i..j {
                xs.push(xs[xs.len() - 1] + widths[k]);
            }
            out.push((at + i, chars[i..j].iter().collect(), xs));
            i = j;
            if i >= chars.len() {
                break;
            }
        }
        at += chars.len() + 1;
    }
    out
}

/// Like Google Translate: the languages (each opens a list to choose from, swapped between),
/// the typed text on the left (a real field: caret, selection, Ctrl+A/C/X/V/Z; it translates
/// once typing pauses), the translation on the right.
pub(super) fn translator(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let t = &cx.tr;
    let (text, out, from) = (t.edit.text.as_str(), t.out, t.from);
    let focus = cx.ask.2;
    let y = y + 2.0;
    // languages: source ⇄ target
    let (lh, gap, sw) = (34.0, 8.0, 34.0);
    let lw = (w - sw - 2.0 * gap) / 2.0;
    let chip_x = |src: bool| if src { x } else { x + lw + sw + 2.0 * gap };
    for src in [true, false] {
        let lx = chip_x(src);
        let hit = Hit::TrLang(src);
        let open = t.pick == Some(src);
        c.rrect(lx, y, lw, lh, lh / 2.0, WHITE, a * if open { 0.18 } else { mix(0.08, 0.15, cx.hv(hit)) });
        let idx = (if src { t.sl } else { t.tl }).min(TR_LANGS.len() - 1);
        let mut name = tr(TR_LANGS[idx].1, TR_LANGS[idx].2).to_string();
        // detecting: what was found
        if src && idx == 0 && !from.is_empty() && !out.is_empty() {
            name = format!("{} · {}", lang_name(from), tr("detected", "tự nhận"));
        }
        let name = c.fit(&name, 12.5, lw - 34.0);
        c.text(&name, lx + lw / 2.0 - 6.0, y + lh / 2.0, 12.5, 0.5, 0.5, WHITE, a * 0.92);
        ic(c, if open { '\u{E70E}' } else { '\u{E70D}' }, "v", lx + lw - 16.0, y + lh / 2.0, 9.0, WHITE, a * 0.6);
        hits.add(lx, y, lw, lh, hit);
    }
    let sx = x + lw + gap;
    c.circle(sx + sw / 2.0, y + lh / 2.0, sw / 2.0, cx.accent, a * mix(0.2, 0.36, cx.hv(Hit::TrSwap)));
    ic(c, '\u{E8AB}', "<>", sx + sw / 2.0, y + lh / 2.0, 13.0, cx.accent, a);
    hits.add(sx, y, sw, lh, Hit::TrSwap);

    // the two boxes
    let by = y + lh + 10.0;
    let bh = (h - (by - y) - 6.0).clamp(90.0, 260.0);
    let bw = (w - gap) / 2.0;
    let (px, lead, pad) = (13.5, 19.0, 12.0);
    let max = ((bh - 2.0 * pad - 22.0) / lead).floor().max(1.0) as usize;
    // left: the field
    c.rrect(x, by, bw, bh, 14.0, WHITE, a * if focus { 0.13 } else { mix(0.07, 0.1, cx.hv(Hit::AskField)) });
    hits.add(x, by, bw, bh, Hit::AskField);
    editor(c,cx,t.edit,(x,by,bw),max,focus,a,hits);
    if !text.is_empty() {
        let (cxp, cyp) = (x + bw - 16.0, by + 16.0);
        c.circle(cxp, cyp, 10.0, WHITE, a * mix(0.0, 0.14, cx.hv(Hit::TrClear)));
        c.text("×", cxp, cyp - 0.5, 15.0, 0.5, 0.5, WHITE, a * 0.7);
        hits.add(cxp - 12.0, cyp - 12.0, 24.0, 24.0, Hit::TrClear);
    }
    let count = format!("{} / {}", text.chars().count(), crate::ask::TRANSLATE_CHARS);
    c.text(&count, x + pad, by + bh - 14.0, 10.5, 0.0, 0.5, WHITE, a * 0.38);
    // right: the translation
    let rx = x + bw + gap;
    c.rrect(rx, by, bw, bh, 14.0, cx.accent, a * 0.1);
    if t.busy && out.is_empty() {
        c.text(tr("Translating…", "Đang dịch…"), rx + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.5);
    } else if out.is_empty() {
        c.text(tr("Translation", "Bản dịch"), rx + pad, by + pad + 9.0, px, 0.0, 0.5, WHITE, a * 0.3);
    }
    for (i, l) in wrap_lines(c, out, px, bw - 2.0 * pad, max).iter().enumerate() {
        c.text(l, rx + pad, by + pad + 9.0 + i as f32 * lead, px, 0.0, 0.5, WHITE, a * if t.busy { 0.55 } else { 1.0 });
    }
    if !out.is_empty() {
        let hit = Hit::TrCopy;
        let name = tr("Copy", "Chép");
        let cw = c.text_width(name, 11.5) + 34.0;
        let (cxp, cyp) = (rx + bw - cw - 8.0, by + bh - 32.0);
        c.rrect(cxp, cyp, cw, 24.0, 12.0, cx.accent, a * mix(0.22, 0.4, cx.hv(hit)));
        ic(c, '\u{E8C8}', "C", cxp + 14.0, cyp + 12.0, 11.0, WHITE, a * 0.9);
        c.text(name, cxp + 24.0, cyp + 12.0, 11.5, 0.0, 0.5, WHITE, a * 0.95);
        hits.add(cxp, cyp, cw, 24.0, hit);
    }
    c.text("Google", rx + pad, by + bh - 14.0, 10.5, 0.0, 0.5, WHITE, a * 0.32);

    // an open language list, over the boxes: every language in a grid, the chosen one lit
    if let Some(src) = t.pick {
        hits.add(-4000.0, -4000.0, 9000.0, 9000.0, Hit::TrPickClose);
        let langs: Vec<usize> = (if src { 0 } else { 1 }..TR_LANGS.len()).collect();
        let chosen = if src { t.sl } else { t.tl };
        let (cols, ih) = (3usize, 32.0);
        let rows = langs.len().div_ceil(cols);
        let (mx, my, mw) = (x, by - 4.0, w);
        let mh = rows as f32 * ih + 12.0;
        for (grow, al) in [(10.0, 0.05), (6.0, 0.08), (3.0, 0.12)] {
            c.rrect(mx - grow, my - grow + 4.0, mw + 2.0 * grow, mh + 2.0 * grow, 14.0 + grow, BLACK, a * al);
        }
        c.rrect(mx - 1.0, my - 1.0, mw + 2.0, mh + 2.0, 15.0, WHITE, a * 0.14);
        c.rrect(mx, my, mw, mh, 14.0, crate::theme::BASE_BG, a);
        c.rrect(mx, my, mw, mh, 14.0, WHITE, a * 0.07);
        hits.add(mx, my, mw, mh, Hit::TrPickNone);
        let iw = (mw - 12.0) / cols as f32;
        for (k, &i) in langs.iter().enumerate() {
            let (ix, iy) = (mx + 6.0 + (k % cols) as f32 * iw, my + 6.0 + (k / cols) as f32 * ih);
            let hit = Hit::TrPick(i);
            let on = i == chosen;
            let hv = cx.hv(hit);
            if on || hv > 0.0 {
                c.rrect(ix + 2.0, iy + 2.0, iw - 4.0, ih - 4.0, 9.0, if on { cx.accent } else { WHITE }, a * if on { 0.3 } else { 0.08 * hv });
            }
            c.text(tr(TR_LANGS[i].1, TR_LANGS[i].2), ix + 14.0, iy + ih / 2.0, 12.5, 0.0, 0.5, WHITE, a * if on { 1.0 } else { 0.85 });
            if on {
                ic(c, IC_CHECK, "*", ix + iw - 16.0, iy + ih / 2.0, 11.0, WHITE, a * 0.9);
            }
            hits.add(ix, iy, iw, ih, hit);
        }
    }
}
pub(super) fn ask_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, _h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if desk::draw(c,cx,(x,y,w,_h),a,hits){return}
    let y=y+34.0;
    let (text, answer, focus) = cx.ask;
    // the input box
    let (fh, fy) = (40.0, y + 2.0);
    let hov = cx.hv(Hit::AskField);
    c.rrect(x, fy, w, fh, fh / 2.0, WHITE, a * if focus { 0.16 } else { mix(0.08, 0.12, hov) });
    ic(c, IC_SEARCH, "?", x + 22.0, fy + fh / 2.0, 14.0, WHITE, a * 0.6);
    let tx = x + 42.0;
    if text.is_empty() && !focus {
        c.text(tr("Apps, files, actions, 12*7, / …", "Tìm app, file, hành động, 12*7, gõ / …"), tx, fy + fh / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        // keep the end of a long line in view
        let room = w - 42.0 - 18.0;
        let mut shown: &str = text;
        while c.text_width(shown, 14.0) > room {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, tx, fy + fh / 2.0, 14.0, 0.0, 0.5, WHITE, a);
        // caret, blinking
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            let cxp = tx + c.text_width(shown, 14.0) + 2.0;
            c.rrect(cxp, fy + 11.0, 1.6, fh - 22.0, 0.8, WHITE, a * 0.9);
        }
    }
    hits.add(x, fy, w, fh, Hit::AskField);

    if text.is_empty(){
        if let Some(job)=crate::transfer::status(){
            let top=fy+fh+14.;
            c.rrect(x,top,w,136.,14.,WHITE,a*0.07);
            let label=c.fit(&job.name,14.,w-94.);
            c.text(&label,x+14.,top+20.,14.,0.,0.5,WHITE,a);
            let pct=job.pct.map_or_else(||"…".into(),|v|format!("{:.0}%",v*100.));
            c.text(&pct,x+w-14.,top+20.,14.,1.,0.5,cx.accent,a);
            let detail=if job.cancel{tr("Cancelling…","Đang huỷ…")}else if job.confirm{tr("Cancel this download?","Huỷ tải tệp này?")}else if job.paused{tr("Paused","Đã tạm dừng")}else{&job.detail};
            let detail=c.fit(detail,12.,w-28.);
            c.text(&detail,x+14.,top+46.,12.,0.,0.5,WHITE,a*0.78);
            c.rrect(x+14.,top+67.,w-28.,4.,2.,WHITE,0.14*a);
            if let Some(f)=job.pct{c.rrect(x+14.,top+67.,(w-28.)*f.clamp(0.,1.),4.,2.,cx.accent,a);}
            let pause=if job.confirm{tr("Back","Quay lại")}else if job.paused{tr("Resume","Tiếp tục")}else{tr("Pause","Tạm dừng")};
            let stop=if job.confirm{tr("Confirm cancel","Xác nhận huỷ")}else{tr("Cancel","Huỷ tải")};
            button(c,cx,pause,x+14.,top+87.,w/2.-18.,33.,Hit::Transfer(false),true,a,hits);
            button(c,cx,stop,x+w/2.+4.,top+87.,w/2.-18.,33.,Hit::Transfer(true),false,a,hits);
            return
        }
    }
    let (rows, chosen) = crate::palette::rows(text);
    if answer.is_empty() && !rows.is_empty() {
        found_list(c, cx, &rows, chosen, (x, fy + fh + 10.0, w, y + _h - 34.0 - (fy + fh + 10.0)), a, hits);
        return;
    }
    // the answer: one big line, or a long one (a translation) wrapped smaller, in place of the tips
    let long = !answer.is_empty() && c.text_width(answer, 20.0) > w - 8.0;
    if long {
        for (i, line) in wrap(c, answer, 14.0, w - 8.0, 7).iter().enumerate() {
            c.text(line, x + 4.0, fy + fh + 24.0 + i as f32 * 21.0, 14.0, 0.0, 0.5, WHITE, a);
        }
        return;
    }
    if !answer.is_empty() {
        c.text(answer, x + 4.0, fy + fh + 30.0, 20.0, 0.0, 0.5, WHITE, a);
    }
    // what it can do: examples to tap, which ask them right away
    let cy = fy + fh + if answer.is_empty() { 22.0 } else { 62.0 };
    caption(c, tr("Try", "Thử hỏi"), x, cy, a);
    let (ch, gap) = (26.0, 6.0);
    let (mut tx, mut ty) = (x, cy + 20.0);
    for (i, q) in ask_examples().iter().enumerate() {
        let tw = c.text_width(q, 12.0) + 24.0;
        if tx + tw > x + w && tx > x {
            tx = x;
            ty += ch + gap;
        }
        let hit = Hit::AskTry(i);
        c.rrect(tx, ty, tw, ch, ch / 2.0, WHITE, a * mix(0.08, 0.16, cx.hv(hit)));
        c.text(q, tx + tw / 2.0, ty + ch / 2.0, 12.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(tx, ty, tw, ch, hit);
        tx += tw + gap;
    }
    let mut ny = ty + ch + 14.0;
    if ny+12.0>y+_h-34.0{return}
    caption(c, tr("Anything else: Enter searches the web", "Câu khác: Enter để tìm trên web"), x, ny, a);
    let hk = cx.hotkeys[crate::keys::HK_ASK];
    if hk.vk != 0 && ny+31.0 < y+_h-34.0 {
        ny += 18.0;
        caption(c, &format!("{} {}", tr("From anywhere:", "Mở từ bất cứ đâu:"), crate::keys::name(hk)), x, ny, a);
    }
}

/// What the search found: apps, actions, pages, settings, files. A click or Enter runs one.
pub(super) fn found_list(c: &mut Canvas, cx: &Ctx, rows: &[crate::palette::Row], chosen: Option<usize>, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::palette::Do;
    let hint = tr("↑ ↓ to choose · Enter to run · Esc to clear", "↑ ↓ để chọn · Enter để chạy · Esc để xoá");
    let rh = 34.0;
    let fit = (((h - 18.0) / rh).max(1.0) as usize).min(rows.len());
    // the list follows the chosen row
    let first = chosen.map_or(0, |i| (i + 1).saturating_sub(fit));
    let (pos, lit) = pill(mkey("found", 0), chosen.map(|i| i - first));
    if lit > 0.0 {
        c.rrect(x, y + pos * rh, w, rh - 3.0, 10.0, cx.accent, a * 0.24 * lit);
    }
    for (k, (i, r)) in rows.iter().enumerate().skip(first).take(fit).enumerate() {
        let (ry, hit) = (y + k as f32 * rh, Hit::Found(i));
        let mid = ry + (rh - 3.0) / 2.0;
        c.rrect(x, ry, w, rh - 3.0, 10.0, WHITE, a * mix(0.05, 0.12, cx.hv(hit)));
        let icon = match r.what {
            Do::App(_) => IC_WIDGETS,
            Do::Action(_) => '\u{E945}', // lightning
            Do::Page(_) => IC_HOME,
            Do::Setting(_) => IC_GEAR,
            Do::File(_) => IC_FILE,
            Do::Snippet(_) => IC_PASTE,
            Do::Eject(_) => crate::IC_USB,
            Do::Remind(_) => crate::say_when::IC_BELL,
        };
        ic(c, icon, "*", x + 17.0, mid, 12.5, if chosen == Some(i) { cx.accent } else { WHITE }, a * 0.8);
        let note = c.fit(&r.note, 11.0, w * 0.4);
        let nw = c.text_width(&note, 11.0);
        c.text(&note, x + w - 12.0, mid, 11.0, 1.0, 0.5, WHITE, a * 0.45);
        let title = c.fit(&r.title, 13.0, w - 34.0 - nw - 24.0);
        c.text(&title, x + 34.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.93);
        hits.add(x, ry, w, rh - 3.0, hit);
    }
    caption(c, hint, x + 2.0, y + fit as f32 * rh + 8.0, a);
}

/// Questions the Ask tab offers to try (main asks the one tapped).
pub fn ask_examples() -> [&'static str; 12] {
    [
        tr("what time", "mấy giờ"),
        tr("remind", "nhắc"),
        "/download",
        tr("/snippet", "/mẫu"),
        "12*7",
        tr("15% of 200", "15% của 200"),
        tr("days until christmas", "bao nhiêu ngày đến tết"),
        tr("new password", "mật khẩu mới"),
        tr("100 usd to vnd", "100 usd sang vnd"),
        tr("5 km to miles", "5 km sang dặm"),
        tr("translate hello", "dịch hello"),
        tr("speed test", "đo mạng"),
    ]
}

/// Break `s` into at most `max` lines of width `w` at spaces (a last line that does not fit
/// ends with "…").
pub(crate) fn wrap(c: &Canvas, s: &str, px: f32, w: f32, max: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    for word in s.split_whitespace() {
        let next = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
        if c.text_width(&next, px) <= w || cur.is_empty() {
            cur = next;
        } else {
            lines.push(std::mem::replace(&mut cur, word.to_string()));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    if lines.len() > max {
        let rest = lines[max - 1..].join(" ");
        lines.truncate(max - 1);
        lines.push(c.fit(&format!("{rest} …"), px, w));
    }
    lines.into_iter().map(|l| c.fit(&l, px, w)).collect()
}
