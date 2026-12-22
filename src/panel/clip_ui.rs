//! The Clipboard tab.

use super::*;

pub(super) fn clip_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.clips.is_empty() {
        let hint = tr(
            "Text, pictures and files you copy show up here. Click one to copy it again.",
            "Chữ, ảnh và file bạn copy sẽ hiện ở đây. Bấm vào để copy lại.",
        );
        empty_state(c, IC_PASTE, tr("Nothing copied yet", "Chưa copy gì"), hint, (x + w / 2.0, y + h / 2.0 - 10.0, w), a);
        return;
    }
    let clear = tr("Clear", "Xoá hết");
    let cw = c.text_width(clear, 12.0) + 26.0;
    let hov = cx.hv(Hit::ClipClear);
    c.rrect(x + w - cw, y - 3.0, cw, 22.0, 11.0, WHITE, a * mix(0.1, 0.2, hov));
    ic(c, IC_TRASH, "", x + w - cw + 11.0, y + 8.0, 10.0, WHITE, a * 0.8);
    c.text(clear, x + w - 8.0, y + 8.0, 12.0, 1.0, 0.5, WHITE, a * 0.8);
    hits.add(x + w - cw, y - 3.0, cw, 22.0, Hit::ClipClear);

    // the search box: typing keeps the entries that have it (accents and case don't matter)
    let (query, focus, scroll) = cx.clip_find;
    let (sx, sw) = (x, w - cw - 8.0);
    c.rrect(sx, y - 3.0, sw, 22.0, 11.0, WHITE, a * if focus { 0.16 } else { mix(0.07, 0.12, cx.hv(Hit::ClipSearch)) });
    ic(c, IC_SEARCH, "", sx + 13.0, y + 8.0, 10.0, WHITE, a * 0.6);
    if query.is_empty() && !focus {
        let t = format!("{} {} {}", tr("Search", "Tìm trong"), cx.clips.len(), tr("items", "mục"));
        c.text(&t, sx + 26.0, y + 8.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
    } else {
        let mut shown: &str = query;
        while c.text_width(shown, 12.0) > sw - 40.0 {
            let mut ch = shown.char_indices();
            ch.next();
            shown = ch.next().map_or("", |(i, _)| &shown[i..]);
        }
        c.text(shown, sx + 26.0, y + 8.0, 12.0, 0.0, 0.5, WHITE, a);
        let blink = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis()) / 500 % 2 == 0;
        if focus && blink {
            c.rrect(sx + 27.0 + c.text_width(shown, 12.0), y + 2.0, 1.4, 12.0, 0.7, WHITE, a * 0.9);
        }
    }
    hits.add(sx, y - 3.0, sw, 22.0, Hit::ClipSearch);

    // which kind: a chip each, with how many there are
    let kind = crate::clip::kind();
    let mut kx = x;
    for (k, name) in [tr("All", "Tất cả"), tr("Text", "Chữ"), tr("Links", "Link"), tr("Images", "Ảnh"), tr("Files", "File")].iter().enumerate() {
        let n = cx.clips.iter().filter(|i| i.is_kind(k as u8)).count();
        let label = if k == 0 { name.to_string() } else { format!("{name} {n}") };
        let (kw, hit) = (c.text_width(&label, 11.0) + 18.0, Hit::ClipKind(k as u8));
        let on = kind == k as u8;
        c.rrect(kx, y + 24.0, kw, 20.0, 10.0, if on { cx.accent } else { WHITE }, a * if on { 0.32 } else { mix(0.06, 0.13, cx.hv(hit)) });
        c.text(&label, kx + kw / 2.0, y + 34.0, 11.0, 0.5, 0.5, WHITE, a * if on { 1.0 } else if n == 0 { 0.35 } else { 0.7 });
        hits.add(kx, y + 23.0, kw, 22.0, hit);
        kx += kw + 5.0;
    }

    let row = 29.0;
    let q = fold(query.trim());
    let found: Vec<usize> = (0..cx.clips.len()).filter(|&i| cx.clips[i].is_kind(kind) && cx.clips[i].has_words(&q)).collect();
    if found.is_empty() {
        c.text(tr("Nothing has that", "Không có mục nào khớp"), x + w / 2.0, y + 84.0, 12.5, 0.5, 0.5, WHITE, a * 0.45);
    }
    // as many rows as fit above the hint; the wheel moves through the rest
    let fit = (((h - 50.0 - 18.0) / (row + 2.0)).floor() as usize).max(1);
    cx.clip_max.set(found.len().saturating_sub(fit));
    // the scroll glides between rows: rows partly past the list's edges are cut off there
    let first = scroll.clamp(0.0, found.len().saturating_sub(fit) as f32);
    let (base, frac) = (first.floor() as usize, first.fract());
    if found.len() > fit {
        let total = found.len();
        let th = (h - 68.0) * fit as f32 / total as f32;
        let ty = y + 50.0 + (h - 68.0 - th) * first / (total - fit) as f32;
        c.rrect(x + w + 5.0, ty, 3.0, th, 1.5, WHITE, a * 0.3);
    }
    let (top, bottom) = (y + 50.0, y + 50.0 + fit as f32 * (row + 2.0) - 2.0);
    let rows = fit + (frac > 0.0) as usize;
    c.clip_v(x - 1.0, x + w + 1.0, top, bottom, row + 2.0, |c| for (k, &i) in found.iter().skip(base).take(rows).enumerate() {
        let it = &cx.clips[i];
        let ry = top + (k as f32 - frac) * (row + 2.0);
        // a row cut off at an edge takes no clicks (the search box is right above)
        let mut cut = Hits(Vec::new());
        let hits: &mut Hits = if ry >= top - 0.5 && ry + row <= bottom + 0.5 { &mut *hits } else { &mut cut };
        let hov = matches!(cx.hover, Some(Hit::Clip(j)) | Some(Hit::ClipPin(j)) | Some(Hit::ClipDelete(j)) | Some(Hit::ClipConvert(j)) | Some(Hit::ClipView(j)) if j == i);
        c.rrect(x, ry, w, row, 9.0, WHITE, a * mix(0.07, 0.16, cx.hv(Hit::Clip(i)).max(cx.hv(Hit::ClipPin(i)))));
        // held down: the row fills up until it pastes
        if let Some((j, k)) = cx.hold {
            if j == i && k > 0.0 {
                c.rrect(x, ry, (w * ease_out(k)).max(18.0), row, 9.0, WHITE, a * 0.14);
            }
        }
        // a bar in the color of the kind: text, image, pinned
        let bar = if it.pinned { CLIP_PIN } else if it.image.is_some() { GREEN } else if it.files { [255, 196, 70] } else { CLIP_TEXT };
        c.rrect(x + 8.0, ry + 7.0, 3.0, row - 14.0, 1.5, bar, a);
        let mut tx = x + 18.0;
        let label = match &it.image {
            Some(img) => {
                c.image(&img.thumb, crate::clip::THUMB, tx, ry + 4.0, row - 8.0, row - 8.0, 4.0, a);
                tx += row - 2.0;
                format!("{} · {}×{}", tr("Image", "Ảnh"), img.w, img.h)
            }
            None if it.files => {
                // copied files: a folder / file mark, then the names
                let paths = it.paths();
                let leaf = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_string();
                let dir = paths.len() == 1 && std::path::Path::new(paths[0]).is_dir();
                ic(c, if dir { IC_FOLDER } else { IC_FILE }, "", tx + 7.0, ry + row / 2.0, 13.0, [255, 196, 70], a);
                tx += 20.0;
                match paths.len() {
                    1 => leaf(paths[0]),
                    n => format!("{n} file · {}", paths.iter().map(|p| leaf(p)).collect::<Vec<_>>().join(", ")),
                }
            }
            None => match color_of(&it.text) {
                // a color code: a dot of that color in front
                Some(col) => {
                    c.circle(tx + 7.0, ry + row / 2.0, 8.0, WHITE, a * 0.3);
                    c.circle(tx + 7.0, ry + row / 2.0, 7.0, col, a);
                    tx += 20.0;
                    it.text.trim().to_string()
                }
                None => it.text.split_whitespace().collect::<Vec<_>>().join(" "),
            },
        };
        let pin_w = 26.0;
        let tag = if it.pinned { tr(" · Pinned", " · Đã ghim") } else { "" };
        let tag_w = if tag.is_empty() { 0.0 } else { c.text_width(tag, 12.0) };
        // the eye (left of Save on an image, left of the pin otherwise); on hover the text makes room
        let pin_x = x + w - 40.;
        let save_x = pin_x - 37.;
        let ex = if it.image.is_some() { save_x - 37. } else { pin_x - 28. };
        let room = if hov { ex - 15. } else if it.pinned { pin_x - 15. } else { x + w - 30. };
        let one = c.fit(&label, 13.0, room - tx - tag_w);
        c.text(&one, tx, ry + row / 2.0, 13.0, 0.0, 0.5, WHITE, a * 0.9);
        if !tag.is_empty() {
            let after = tx + c.text_width(&one, 13.0);
            c.text(tag, after, ry + row / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.45);
        }
        hits.add(x, ry, w, row, Hit::Clip(i));
        delete_button(c, cx, (x + w - 14., ry + row / 2.), Hit::ClipDelete(i), a, hits);
        // pin button: always on a pinned row, on hover otherwise
        if it.pinned || hov {
            let px = pin_x;
            let on = cx.hover == Some(Hit::ClipPin(i));
            if on {
                c.circle(px, ry + row / 2.0, 11.0, WHITE, a * 0.14);
            }
            let (code, col) = if it.pinned { (IC_PINNED, CLIP_PIN) } else { (IC_PIN, WHITE) };
            ic(c, code, "^", px, ry + row / 2.0, 12.0, col, a * if it.pinned || on { 1.0 } else { 0.6 });
            hits.add(px - pin_w / 2.0, ry, pin_w, row, Hit::ClipPin(i));
        }
        // look at it in full
        if hov {
            let on = cx.hover == Some(Hit::ClipView(i));
            c.circle(ex, ry + row / 2.0, 11.0, [44, 44, 50], a);
            if on {
                c.circle(ex, ry + row / 2.0, 11.0, WHITE, a * 0.14);
            }
            ic(c, IC_VIEW, "o", ex, ry + row / 2.0, 12.0, WHITE, a * if on { 1.0 } else { 0.75 });
            hits.add(ex - 13.0, ry, 26.0, row, Hit::ClipView(i));
        }
        // an image: save it as PNG / JPG / WEBP
        if it.image.is_some() && hov {
            let px = save_x;
            let on = cx.hover == Some(Hit::ClipConvert(i));
            c.rrect(px - 21.0, ry + 5.0, 42.0, row - 10.0, (row - 10.0) / 2.0, WHITE, a * if on { 0.3 } else { 0.16 });
            c.text(tr("Save", "Lưu"), px, ry + row / 2.0, 11.0, 0.5, 0.5, WHITE, a);
            hits.add(px - 22.0, ry, 44.0, row, Hit::ClipConvert(i));
        }
    });
    if matches!(cx.hover, Some(Hit::ClipDelete(_))) {
        c.text(tr("Remove from history only", "Chỉ xoá khỏi lịch sử"), x + w / 2., y + h - 6., 11., 0.5, 0.5, WHITE, a * 0.75);
    } else if cx.clips.len() > 1 && cx.hold.is_none() {
        let hint = tr("Hold to paste right away, or drag it out", "Nhấn giữ để dán ngay, hoặc kéo ra ngoài");
        c.text(hint, x + w / 2.0, y + h - 6.0, 11.0, 0.5, 0.5, WHITE, a * 0.35);
    }
}
