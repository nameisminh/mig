//! The preview sheet of a file, picture or clip.

use super::*;

/// A clip or a shelf file in full, over the panel: the whole text (scrolls), the image (zooms),
/// the files inside an archive (each one opens), a color. A click beside the card closes it.
pub(super) fn peek_sheet(c: &mut Canvas, cx: &Ctx, pv: &PeekView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::peek::Body;
    c.rrect(x, y, w, h, 48.0, BLACK, a * 0.72);
    hits.add(x, y, w, h, Hit::PeekClose);
    let (sx, sy, sw, sh) = (x + 12.0, y + 12.0, w - 24.0, h - 24.0);
    c.rrect(sx, sy, sw, sh, 22.0, [28, 28, 32], a);
    hits.add(sx, sy, sw, sh, Hit::ConvBlock); // the card itself: no-op
    let (mut lx, right) = (sx + 18.0, sx + sw - 18.0);
    // back to the archive / the copied files this was opened from
    if pv.back {
        let (bx, by) = (lx + 9.0, sy + 32.0);
        c.circle(bx, by, 13.0, WHITE, a * mix(0.08, 0.18, cx.hv(Hit::PeekBack)));
        ic(c, IC_BACK, "<", bx, by, 11.0, WHITE, a * 0.85);
        hits.add(bx - 15.0, by - 15.0, 30.0, 30.0, Hit::PeekBack);
        lx += 32.0;
    }
    // header: name, what it is, close
    let (title, sub) = match pv.peek {
        Some(p) => (p.title.as_str(), p.sub.as_str()),
        None => (tr("Opening…", "Đang mở…"), ""),
    };
    let t = c.fit(title, 14.0, right - 40.0 - lx);
    bold(c, &t, lx, sy + 24.0, 14.0, 0.0, 0.5, WHITE, a);
    let s = c.fit(sub, 11.0, right - 30.0 - lx);
    c.text(&s, lx, sy + 42.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    let (qx, qy) = (right - 4.0, sy + 26.0);
    c.circle(qx, qy, 13.0, WHITE, a * mix(0.08, 0.18, cx.hv(Hit::PeekX)));
    ic(c, IC_X, "x", qx, qy, 10.0, WHITE, a * 0.85);
    hits.add(qx - 15.0, qy - 15.0, 30.0, 30.0, Hit::PeekX);
    // the body, between the header and the button row
    let lx = sx + 18.0;
    let tools_h = if pv.tools.is_empty() || pv.peek.is_none() { 0.0 } else { 34.0 };
    let (bx, by, bw, bh) = (lx, sy + 58.0, sw - 36.0, sh - 58.0 - 46.0 - tools_h);
    c.rect(bx, by - 6.0, bw, 1.0, WHITE, a * 0.08);
    let mut max = 0.0;
    let mut hint = "";
    // the quick changes: chips under the body (the QR one stays lit while its code shows)
    if tools_h > 0.0 {
        let mut tx = bx;
        let ty = by + bh + 8.0;
        for &t in pv.tools {
            let name = tool_name(t);
            let tw = c.text_width(name, 11.5) + 22.0;
            let on = t == TOOL_QR && pv.qr.is_some();
            c.rrect(tx, ty, tw, 24.0, 12.0, WHITE, a * if on { 0.9 } else { mix(0.09, 0.2, cx.hv(Hit::PeekTool(t))) });
            c.text(name, tx + tw / 2.0, ty + 12.0, 11.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * 0.9);
            hits.add(tx, ty, tw, 24.0, Hit::PeekTool(t));
            tx += tw + 6.0;
        }
    }
    let body = if pv.qr.is_some() { None } else { pv.peek.map(|p| &p.body) };
    if let Some((mods, n)) = pv.qr {
        // black on white with a quiet border, as big as fits
        let n = *n as f32;
        let side = bh.min(bw) - 4.0;
        let m = ((side / (n + 4.0)).floor()).max(1.0);
        let full = m * (n + 4.0);
        let (qx, qy) = (bx + (bw - full) / 2.0, by + (bh - full) / 2.0);
        c.rrect(qx, qy, full, full, 10.0, WHITE, a);
        let nn = n as usize;
        for row in 0..nn {
            // a run of dark modules is one rectangle
            let mut col = 0;
            while col < nn {
                if mods[row * nn + col] {
                    let start = col;
                    while col < nn && mods[row * nn + col] {
                        col += 1;
                    }
                    c.rect(qx + (2.0 + start as f32) * m, qy + (2.0 + row as f32) * m, (col - start) as f32 * m, m, BLACK, a);
                } else {
                    col += 1;
                }
            }
        }
        hint = tr("Scan with the phone's camera", "Quét bằng camera điện thoại");
    }
    match body {
        None if pv.qr.is_some() => {}
        None => {
            c.text(tr("Opening…", "Đang mở…"), bx + bw / 2.0, by + bh / 2.0, 13.0, 0.5, 0.5, WHITE, a * 0.5);
        }
        Some(Body::Note(line)) => {
            ic(c, IC_FILE, "", bx + bw / 2.0, by + bh / 2.0 - 24.0, 28.0, WHITE, a * 0.45);
            for (i, l) in wrap(c, line, 12.5, bw - 20.0, 3).iter().enumerate() {
                c.text(l, bx + bw / 2.0, by + bh / 2.0 + 16.0 + i as f32 * 17.0, 12.5, 0.5, 0.5, WHITE, a * 0.7);
            }
        }
        Some(Body::Image(pm)) => {
            // fitted (at most 2x), then zoomed around `pan` (the image point at the middle)
            let (iw, ih) = (pm.width() as f32, pm.height() as f32);
            let k0 = (bw / iw).min(bh / ih).min(2.0);
            let (dw0, dh0) = (iw * k0, ih * k0);
            pv.geom.set([bx, by, bw, bh, dw0, dh0]);
            let (dw, dh) = (dw0 * pv.zoom, dh0 * pv.zoom);
            let (dx, dy) = (bx + bw / 2.0 - pv.pan.0 * dw, by + bh / 2.0 - pv.pan.1 * dh);
            // only what falls inside the body shows
            let (vx0, vy0) = (dx.max(bx), dy.max(by));
            let (vx1, vy1) = ((dx + dw).min(bx + bw), (dy + dh).min(by + bh));
            if vx1 > vx0 && vy1 > vy0 {
                let r = if pv.zoom > 1.01 { 0.0 } else { 8.0 };
                c.rrect(vx0, vy0, vx1 - vx0, vy1 - vy0, r, [60, 60, 66], a);
                c.fill_pixmap(draw::rrect_path(vx0, vy0, vx1 - vx0, vy1 - vy0, r), pm, (dx, dy, dw, dh), a);
            }
            hits.add(bx, by, bw, bh, Hit::PeekImage);
            hint = if pv.zoom > 1.01 { "zoom" } else { tr("Scroll to zoom in", "Cuộn chuột để phóng to") };
        }
        Some(Body::Color(col, names)) => {
            let side = (bh - 20.0).min(110.0);
            c.rrect(bx + 2.0, by + 6.0, side, side, 18.0, WHITE, a * 0.12);
            c.rrect(bx + 3.0, by + 7.0, side - 2.0, side - 2.0, 17.0, *col, a);
            for (i, n) in names.iter().enumerate() {
                let ty = by + 22.0 + i as f32 * 30.0;
                let (k, v) = n.split_once("   ").unwrap_or(("", n));
                c.text(k, bx + side + 26.0, ty, 11.0, 0.0, 0.5, WHITE, a * 0.45);
                c.text(v, bx + side + 66.0, ty, 13.5, 0.0, 0.5, WHITE, a * 0.92);
            }
        }
        Some(Body::Text { text, more, code, wrapped }) => {
            const PX: f32 = 12.5;
            const LH: f32 = 17.0;
            {
                let mut wr = wrapped.borrow_mut();
                if wr.0 != bw {
                    let mut lines = wrap_all(c, text, PX, bw - 8.0, *code);
                    if *more {
                        lines.push(String::new());
                        lines.push(tr("… there's more: open the file to read it all", "… còn nữa, mở file để đọc hết").to_string());
                    }
                    *wr = (bw, lines);
                }
            }
            let wr = wrapped.borrow();
            let lines = &wr.1;
            let rows = (bh / LH).floor().max(1.0) as usize;
            max = ((lines.len() as f32 - rows as f32) * LH).max(0.0);
            let first = (pv.scroll.min(max) / LH).round() as usize;
            for (i, l) in lines.iter().skip(first).take(rows).enumerate() {
                let ly = by + LH / 2.0 + i as f32 * LH;
                if *code {
                    // color the whole source line, draw this piece of it (a wrapped comment stays gray)
                    let idx = first + i;
                    let mut head = idx;
                    while head > 0 && lines[head].starts_with('\u{1}') {
                        head -= 1;
                    }
                    let mut joined = String::new();
                    let mut start = 0;
                    for (k, piece) in lines[head..=idx].iter().enumerate() {
                        if k > 0 {
                            joined.push(' ');
                        }
                        if head + k == idx {
                            start = joined.len();
                        }
                        joined.push_str(piece.trim_start_matches('\u{1}'));
                    }
                    let mut tx = bx;
                    let mut off = 0;
                    for (seg, col, al) in code_tokens(&joined) {
                        let (s0, s1) = (off, off + seg.len());
                        off = s1;
                        if s1 <= start {
                            continue;
                        }
                        let piece = &joined[s0.max(start)..s1];
                        c.text(piece, tx, ly, PX, 0.0, 0.5, col, a * al);
                        tx += c.text_width(piece, PX);
                    }
                } else {
                    c.text(l, bx, ly, PX, 0.0, 0.5, WHITE, a * 0.9);
                }
            }
            scrollbar(c, (bx + bw + 6.0, by, bh), first, rows, lines.len(), a);
        }
        Some(Body::Doc { blocks, laid }) => {
            use crate::peek::{Laid, Piece, office::{Block, Style}};
            // (letters, line height) of each style
            let size = |s: Style| match s { Style::Head => (16.5, 23.0), Style::Label => (11.0, 20.0), _ => (12.5, 17.0) };
            let mut l = laid.borrow_mut();
            if l.0 != bw {
                let mut out = Laid::default();
                for (k, b) in blocks.iter().enumerate() {
                    match b {
                        Block::Text(style, text) => {
                            let (px, lh) = size(*style);
                            if *style != Style::Plain && out.high > 0.0 {
                                out.high += 5.0;
                            }
                            for row in wrap_all(c, text, px, bw - 8.0, false) {
                                out.rows.push((out.high, Piece::Row(*style, row)));
                                out.high += lh;
                            }
                        }
                        Block::Picture(pm, inches) => {
                            // as wide as on its page (a page's text is about 6.3 inches wide), or by its own size
                            let (pw, ph) = (pm.width() as f32, pm.height() as f32);
                            let full = bw - 8.0;
                            let want = if *inches > 0.0 { full * inches / 6.3 } else { pw * 0.6 };
                            let w = want.clamp(12.0, full).min(320.0 * pw / ph);
                            let h = w * ph / pw;
                            out.rows.push((out.high + 5.0, Piece::Picture(k, w, h)));
                            out.high += h + 10.0;
                        }
                    }
                }
                *l = (bw, out);
            }
            let l = &l.1;
            max = (l.high - bh).max(0.0);
            let from = pv.scroll.min(max);
            // (a tall picture is cut to what shows, so nothing is drawn far outside)
            c.clip_v(bx - 2.0, bx + bw + 2.0, by, by + bh, 26.0, |c| {
                for (top, piece) in &l.rows {
                    let y = by + top - from;
                    match piece {
                        Piece::Row(style, s) => {
                            let (px, lh) = size(*style);
                            if y + lh < by || y > by + bh {
                                continue;
                            }
                            let mid = y + lh / 2.0;
                            match style {
                                Style::Plain => c.text(s, bx, mid, px, 0.0, 0.5, WHITE, a * 0.9),
                                Style::Label => c.text(s, bx, mid, px, 0.0, 0.5, cx.accent, a * 0.9),
                                _ => bold(c, s, bx, mid, px, 0.0, 0.5, WHITE, a),
                            }
                        }
                        Piece::Picture(k, w, h) => {
                            let (y0, y1) = (y.max(by - 20.0), (y + h).min(by + bh + 20.0));
                            let Some(Block::Picture(pm, _)) = blocks.get(*k).filter(|_| y1 > y0) else { continue };
                            // white under it: drawings are often black on nothing
                            c.rect(bx, y0, *w, y1 - y0, [250, 250, 250], a);
                            c.fill_pixmap(draw::rrect_path(bx, y0, *w, y1 - y0, 0.0), pm, (bx, y, *w, *h), a);
                            let hv = cx.hv(Hit::PeekPicture(*k));
                            if hv > 0.0 {
                                c.rect(bx, y0, *w, y1 - y0, BLACK, a * 0.18 * hv);
                            }
                            let (z0, z1) = (y0.max(by), y1.min(by + bh));
                            if z1 > z0 {
                                hits.add(bx, z0, *w, z1 - z0, Hit::PeekPicture(*k));
                            }
                        }
                    }
                }
            });
            scrollbar(c, (bx + bw + 6.0, by, bh), from as usize, bh as usize, l.high as usize, a);
        }
        Some(Body::Files { list, more, archive }) => {
            const LH: f32 = 22.0;
            let total = list.len() + (*more > 0) as usize;
            let rows = (bh / LH).floor().max(1.0) as usize;
            max = ((total as f32 - rows as f32) * LH).max(0.0);
            let first = (pv.scroll.min(max) / LH).round() as usize;
            for i in 0..rows.min(total.saturating_sub(first)) {
                let k = first + i;
                let top = by + i as f32 * LH;
                let mid = top + LH / 2.0;
                let Some(e) = list.get(k) else {
                    let t = format!("… {} {}", more, tr("more", "mục nữa"));
                    c.text(&t, bx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.45);
                    continue;
                };
                // a file (inside the archive, or on disk) opens in the sheet
                let opens = !e.dir || e.path.is_some();
                if opens {
                    if cx.hover == Some(Hit::PeekEntry(k)) {
                        c.rrect(bx - 6.0, top + 1.0, bw + 12.0, LH - 2.0, 7.0, WHITE, a * 0.08);
                    }
                    hits.add(bx - 6.0, top, bw + 12.0, LH, Hit::PeekEntry(k));
                }
                // nested entries step in, like a tree (copied files: just their names)
                let (depth, leaf) = match archive {
                    Some(_) => (e.name.matches(['/', '\\']).count().min(5) as f32, e.name.rsplit(['/', '\\']).next().unwrap_or(&e.name)),
                    None => (0.0, e.name.rsplit(['/', '\\']).next().unwrap_or(&e.name)),
                };
                let ix = bx + 8.0 + depth * 12.0;
                let (code, col) = if e.dir { (IC_FOLDER, [255, 196, 70]) } else { (IC_FILE, ext_color(leaf)) };
                ic(c, code, "", ix, mid, 12.0, col, a * 0.9);
                let size = if e.dir { String::new() } else { size_text(e.size) };
                let sw_ = c.text_width(&size, 11.0);
                let name = c.fit(leaf, 12.0, bx + bw - sw_ - 12.0 - (ix + 12.0));
                c.text(&name, ix + 12.0, mid, 12.0, 0.0, 0.5, WHITE, a * if e.dir { 0.95 } else { 0.85 });
                c.text(&size, bx + bw, mid, 11.0, 1.0, 0.5, WHITE, a * 0.45);
            }
            scrollbar(c, (bx + bw + 6.0, by, bh), first, rows, total, a);
            if max <= 0.0 && list.iter().any(|e| !e.dir) {
                hint = tr("Click a file to look at it", "Bấm vào một file để xem");
            }
        }
    }
    pv.max.set(max);
    // the button row: a hint, and Copy / Open (and Open link / Mail / Call)
    let fy = sy + sh - 34.0;
    if max > 0.0 {
        hint = tr("Scroll for more · click a file to look at it", "Cuộn chuột để xem tiếp");
        if !matches!(pv.peek.map(|p| &p.body), Some(Body::Files { .. })) {
            hint = tr("Scroll for more", "Cuộn chuột để xem tiếp");
        }
        if matches!(pv.peek.map(|p| &p.body), Some(Body::Doc { blocks, .. }) if blocks.iter().any(|b| matches!(b, crate::peek::office::Block::Picture(..)))) {
            hint = tr("Scroll for more · click a picture to zoom", "Cuộn để xem tiếp · bấm vào ảnh để phóng to");
        }
    }
    let mut lx = lx;
    if let Some((i, n)) = pv.peek.and_then(|p| p.page).filter(|p| p.1 > 1) {
        let t = format!("{} / {n}", i + 1);
        let tw = c.text_width(&t, 12.0).max(34.0);
        for (next, bx, on) in [(false, lx + 12.0, i > 0), (true, lx + 40.0 + tw, i + 1 < n)] {
            let hit = Hit::PeekPage(next);
            c.circle(bx, fy + 12.0, 12.0, WHITE, a * if on { mix(0.1, 0.22, cx.hv(hit)) } else { 0.04 });
            ic(c, if next { '\u{E76C}' } else { '\u{E76B}' }, if next { ">" } else { "<" }, bx, fy + 12.0, 9.5, WHITE, a * if on { 0.9 } else { 0.25 });
            if on {
                hits.add(bx - 14.0, fy - 2.0, 28.0, 28.0, hit);
            }
        }
        c.text(&t, lx + 26.0 + tw / 2.0, fy + 12.0, 12.0, 0.5, 0.5, WHITE, a * 0.8);
        lx += tw + 66.0;
    }
    if hint == "zoom" {
        let z = format!("{:.0}%", pv.zoom * 100.0);
        c.text(&format!("{z} · {}", tr("drag to move", "kéo để di chuyển")), lx, fy + 12.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    } else if !hint.is_empty() {
        c.text(hint, lx, fy + 12.0, 11.0, 0.0, 0.5, WHITE, a * 0.4);
    }
    let mut bxr = right;
    if !pv.action.is_empty() && pv.peek.is_some() {
        let bw2 = c.text_width(pv.action, 12.0) + 34.0;
        bxr -= bw2;
        button(c, cx, pv.action, bxr, fy, bw2, 26.0, Hit::PeekAct, true, a, hits);
    }
    if let Some((label, _)) = pv.peek.and_then(|p| p.link.as_ref()) {
        let bw2 = c.text_width(label, 12.0) + 34.0;
        bxr -= bw2 + 8.0;
        button(c, cx, label, bxr, fy, bw2, 26.0, Hit::PeekLink, false, a, hits);
    }
}

/// One line of code in colored pieces: comments, strings, numbers, keywords, the rest.
pub(super) fn code_tokens(l: &str) -> Vec<(&str, Rgb, f32)> {
    let l: &str = l;
    const KW: &[&str] = &[
        "fn", "let", "mut", "pub", "use", "mod", "impl", "struct", "enum", "match", "if", "else", "for", "while", "loop", "return", "in",
        "const", "static", "def", "class", "import", "from", "as", "function", "var", "export", "async", "await", "try", "catch", "new",
        "public", "private", "void", "int", "true", "false", "null", "None", "True", "False", "self", "this", "and", "or", "not", "elif",
        "with", "yield", "break", "continue", "type", "interface", "package", "func", "val", "fun", "override", "where", "trait",
    ];
    const KEY: Rgb = [198, 140, 255];
    const STR: Rgb = [152, 215, 121];
    const NUM: Rgb = [240, 170, 100];
    const DIM: Rgb = [150, 155, 165];
    let mut out = Vec::new();
    let b = l.as_bytes();
    let mut i = 0;
    let mut plain = 0;
    fn flush<'a>(out: &mut Vec<(&'a str, Rgb, f32)>, l: &'a str, from: usize, to: usize) {
        if to > from {
            out.push((&l[from..to], WHITE, 0.9));
        }
    }
    while i < b.len() {
        let ch = b[i];
        let rest = &l[i..];
        // a comment runs to the end of the line
        if rest.starts_with("//") || rest.starts_with('#') && (i == 0 || b[i - 1] == b' ') && !rest.starts_with("#[") || rest.starts_with("--") && i == l.len() - l.trim_start().len() {
            flush(&mut out, l, plain, i);
            out.push((rest, DIM, 0.8));
            return out;
        }
        if ch == b'"' || ch == b'\'' || ch == b'`' {
            // a quoted string (a lone ' in Rust lifetimes ends at the line end; fine)
            let mut j = i + 1;
            while j < b.len() && b[j] != ch {
                j += if b[j] == b'\\' { 2 } else { 1 };
            }
            let j = (j + 1).min(b.len());
            if ch == b'\'' && j - i > 4 && !l[i..j].ends_with('\'') {
                i += 1;
                continue;
            }
            flush(&mut out, l, plain, i);
            out.push((&l[i..j], STR, 0.95));
            i = j;
            plain = i;
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == b'_' {
            let mut j = i;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'.' && ch.is_ascii_digit()) {
                j += 1;
            }
            let word = &l[i..j];
            let col = if ch.is_ascii_digit() { Some(NUM) } else if KW.contains(&word) { Some(KEY) } else { None };
            if let Some(col) = col {
                flush(&mut out, l, plain, i);
                out.push((word, col, 1.0));
                plain = j;
            }
            i = j;
            continue;
        }
        // other characters: step over a whole UTF-8 character
        i += l[i..].chars().next().map_or(1, char::len_utf8);
    }
    flush(&mut out, l, plain, b.len());
    out
}

/// Quick changes of a clip in the preview sheet.
pub const TOOL_PLAIN: u8 = 0;
pub const TOOL_UPPER: u8 = 1;
pub const TOOL_LOWER: u8 = 2;
pub const TOOL_NO_ACCENTS: u8 = 3;
pub const TOOL_JOIN: u8 = 4;
pub const TOOL_QR: u8 = 5;
pub const TOOL_OCR: u8 = 6;
pub const TOOL_SHARPEN: u8 = 7;

pub(super) fn tool_name(t: u8) -> &'static str {
    match t {
        TOOL_PLAIN => tr("Plain text", "Chữ trơn"),
        TOOL_UPPER => tr("UPPER", "VIẾT HOA"),
        TOOL_LOWER => tr("lower", "viết thường"),
        TOOL_NO_ACCENTS => tr("No accents", "Bỏ dấu"),
        TOOL_JOIN => tr("Join lines", "Gộp dòng"),
        TOOL_QR => "QR",
        TOOL_SHARPEN => tr("Sharpen", "Làm nét"),
        _ => tr("Copy its text", "Lấy chữ"),
    }
}

/// A thin bar on the right when there is more than fits.
pub(super) fn scrollbar(c: &mut Canvas, (x, y, h): (f32, f32, f32), first: usize, rows: usize, total: usize, a: f32) {
    if total <= rows {
        return;
    }
    let k = rows as f32 / total as f32;
    let th = (h * k).max(18.0);
    let ty = y + (h - th) * (first as f32 / (total - rows) as f32).min(1.0);
    c.rrect(x - 1.5, y, 3.0, h, 1.5, WHITE, a * 0.06);
    c.rrect(x - 1.5, ty, 3.0, th, 1.5, WHITE, a * 0.35);
}

/// All of `text` in lines at most `w` wide: paragraphs kept, broken at spaces, words longer
/// than a line broken anywhere. Measured a character at a time (cached), so a long text is cheap.
/// `mark`: lines that go on from the one before start with U+0001 (code colors them as one).
pub(super) fn wrap_all(c: &Canvas, text: &str, px: f32, w: f32, mark: bool) -> Vec<String> {
    let mut widths: std::collections::HashMap<char, f32> = std::collections::HashMap::new();
    let mut out: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let p0 = out.len();
        let para = para.trim_end_matches('\r').replace('\t', "    ");
        let mut line = String::new();
        let mut lw = 0.0;
        let mut space: Option<(usize, f32)> = None;
        for ch in para.chars() {
            let cw = *widths.entry(ch).or_insert_with(|| {
                let mut b = [0u8; 4];
                c.text_width(ch.encode_utf8(&mut b), px)
            });
            if lw + cw > w && !line.is_empty() {
                match space.take() {
                    Some((i, wi)) if i < line.len() => {
                        let rest = line.split_off(i);
                        out.push(line.trim_end().to_string());
                        line = rest;
                        lw -= wi;
                    }
                    _ => {
                        out.push(std::mem::take(&mut line));
                        lw = 0.0;
                    }
                }
            }
            line.push(ch);
            lw += cw;
            if ch == ' ' {
                space = Some((line.len(), lw));
            }
        }
        out.push(line);
        if mark {
            for l in &mut out[p0 + 1..] {
                l.insert(0, '\u{1}');
            }
        }
    }
    out
}
