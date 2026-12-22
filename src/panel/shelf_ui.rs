//! The Shelf tab.

use super::*;

pub(super) fn shelf_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let bar = y + h - 10.0;
    if cx.shelf.is_empty() {
        // a drop zone with a fine outline
        let (zx, zy, zw, zh) = (x, y + 2.0, w, h - 34.0);
        c.rrect(zx, zy, zw, zh, 18.0, WHITE, a * 0.035);
        if let Some(p) = crate::draw::rrect_path(zx + 0.5, zy + 0.5, zw - 1.0, zh - 1.0, 17.5) {
            c.stroke(&p, 1.0, WHITE, a * 0.12);
        }
        let hint = tr(
            "Kept here for good, copied into Documents\\mig. Screen recordings, voice notes and files from the phone come here too.",
            "Cất lâu dài ở đây, island chép vào Documents\\mig. Video quay màn hình, ghi âm và file từ điện thoại cũng tự vào đây.",
        );
        empty_state(c, IC_FOLDER, tr("Drop files here", "Thả file vào đây"), hint, (x + w / 2.0, zy + zh / 2.0 - 6.0, w), a);
        let vw = shelf_voice(c, cx, x, bar, a, hits);
        shelf_buttons(c, cx, x + vw + 6.0, bar, a, hits);
        return;
    }
    let now = shelf::now();
    let (filter, scroll) = cx.shelf_view;

    let selection = cx.shelf_selection;
    let select = if selection.is_some() { tr("Cancel", "Hủy") } else { tr("Select", "Chọn") };
    let select_w = c.text_width(select, 11.5) + 26.;
    let select_x = x + w - select_w;
    c.rrect(select_x, y-1., select_w, 22., 11., cx.accent, a*mix(0.15,0.27,cx.hv(Hit::ShelfSelect)));
    home::bold(c, select, select_x+select_w/2., y+10., 11.5, 0.5, 0.5, cx.accent, a);
    hits.add(select_x, y-1., select_w, 22., Hit::ShelfSelect);
    // ---- the filter chips: all, each kind there is, not opened yet, long unused
    let count = |f: u8| cx.shelf.iter().filter(|i| shelf::passes(i, f, now)).count();
    let mut chips = vec![(shelf::FILTER_ALL, tr("All", "Tất cả"), cx.shelf.len())];
    for k in 0..shelf::KINDS {
        let n = count(k + 1);
        if n > 0 {
            chips.push((k + 1, shelf::kind_name(k), n));
        }
    }
    for (f, name) in [(shelf::FILTER_UNSEEN, tr("New", "Chưa xem")), (shelf::FILTER_OLD, tr("Unused", "Để lâu"))] {
        let n = count(f);
        if n > 0 {
            chips.push((f, name, n));
        }
    }
    // the one picked has emptied: all of them
    let filter = if chips.iter().any(|ch| ch.0 == filter) { filter } else { shelf::FILTER_ALL };
    // too many for the row: the kinds with the fewest files go (All still has them); never the
    // one picked, New or Unused
    let chip_w = |c: &Canvas, name: &str, n: usize| c.text_width(name, 11.5) + c.text_width(&n.to_string(), 10.5) + 26.0;
    while chips.iter().map(|ch| chip_w(c, ch.1, ch.2) + 6.0).sum::<f32>() > w - select_w {
        let kinds = chips.iter().enumerate().filter(|(_, ch)| ch.0 >= 1 && ch.0 <= shelf::KINDS && ch.0 != filter);
        let Some(i) = kinds.min_by_key(|(_, ch)| ch.2).map(|(i, _)| i) else { break };
        chips.remove(i);
    }
    let mut px = x;
    for (f, name, n) in chips {
        let num = n.to_string();
        let cw = chip_w(c, name, n);
        if px + cw > select_x - 5. {
            break;
        }
        let on = f == filter;
        let hit = Hit::ShelfFilter(f);
        let hov = cx.hv(hit);
        c.rrect(px, y - 1.0, cw, 22.0, 11.0, WHITE, a * if on { 0.92 } else { mix(0.07, 0.14, hov) });
        let fg = if on { BLACK } else { WHITE };
        c.text(name, px + 10.0, y + 10.0, 11.5, 0.0, 0.5, fg, a * if on { 1.0 } else { 0.85 });
        let numc = if f == shelf::FILTER_OLD && !on { [255, 159, 10] } else if f == shelf::FILTER_UNSEEN && !on { cx.accent } else { fg };
        c.text(&num, px + cw - 10.0, y + 10.0, 10.5, 1.0, 0.5, numc, a * if on { 0.6 } else { 0.75 });
        hits.add(px, y - 1.0, cw, 22.0, hit);
        px += cw + 6.0;
    }

    // ---- the files, five a row; the wheel glides through them
    let list: Vec<&shelf::Item> = cx.shelf.iter().filter(|i| shelf::passes(i, filter, now)).collect();
    let (gy, gb) = (y + 30.0, y + h - 26.0);
    let cols = if w < 400.0 { 3 } else { SHELF_COLS };
    let (row, colw) = (SHELF_TILE, w / cols as f32);
    let content = list.len().div_ceil(cols) as f32 * row;
    let max = (content - (gb - gy)).max(0.0);
    cx.shelf_max.set(max);
    let scroll = scroll.clamp(0.0, max);
    if max > 0.0 {
        let vh = gb - gy;
        let th = (vh * vh / content).max(18.0);
        let ty = gy + (vh - th) * scroll / max;
        c.rrect(x + w + 5.0, ty, 3.0, th, 1.5, WHITE, a * 0.3);
    }
    // files cut by the list's edges can't be clicked
    let mut cut = Hits(Vec::new());
    c.clip_v(x - 16.0, x + w + 4.0, gy - 4.0, gb, row + 16.0, |c| {
        for (i, it) in list.iter().enumerate() {
            let ty = gy + (i / cols) as f32 * row - scroll;
            if ty + row < gy - 4.0 || ty > gb {
                continue;
            }
            let whole = ty >= gy - 5.0 && ty + row - 4.0 <= gb + 1.0;
            let tx = x + colw * (i % cols) as f32;
            shelf_item(c, cx, it, (tx, ty, colw), now, a, if whole { &mut *hits } else { &mut cut });
        }
    });

    if let Some(sel) = selection {
        let n = sel.ids.len();
        let total = list.iter().filter(|it| !it.copying).count();
        let delete = if sel.confirm { tr("Confirm", "Xác nhận") } else { tr("Delete", "Xóa") };
        let label = format!("{delete} ({n})");
        let bw = c.text_width(&label, 11.5) + 38.;
        let bx = if sel.confirm { x } else { x+w-bw };
        let hit = if sel.confirm { Hit::ShelfConfirm } else { Hit::ShelfDelete };
        let fg = [255, 150, 144];
        let alpha = if n == 0 { a*0.4 } else { a };
        c.rrect(bx, bar-11., bw, 22., 11., RED, alpha*mix(0.2,0.36,cx.hv(hit)));
        ic(c, IC_TRASH, "×", bx+14., bar, 11., fg, alpha);
        home::bold(c, &label, bx+26., bar, 11.5, 0., 0.5, fg, alpha);
        if n > 0 { hits.add(bx, bar-11., bw, 22., hit); }
        if sel.confirm {
            let recycled = sel.recycle_count;
            let unlinked = n.saturating_sub(recycled);
            let mut parts = Vec::new();
            if recycled > 0 { parts.push(format!("{recycled} {}",tr("to Recycle Bin","tệp vào Thùng rác"))); }
            if unlinked > 0 { parts.push(format!("{unlinked} {}",tr("removed from shelf only","mục chỉ gỡ khỏi Kệ"))); }
            let room = w-bw-10.;
            let message = parts.join(" · ");
            if parts.len() == 2 && c.text_width(&message,11.5) > room {
                for (j,part) in parts.iter().enumerate() {
                    c.text(part,x+bw+10.,bar-6.+j as f32*12.,10.,0.,0.5,WHITE,a*0.85);
                }
            } else {
                c.text(&message,x+bw+10.,bar,11.5,0.,0.5,WHITE,a*0.85);
            }
        } else {
            let all = if total > 0 && n == total { tr("Deselect all","Bỏ chọn tất cả") } else { tr("Select all","Chọn tất cả") };
            let aw = c.text_width(all,11.5)+24.;
            c.rrect(x,bar-11.,aw,22.,11.,WHITE,a*mix(0.1,0.18,cx.hv(Hit::ShelfAll)));
            c.text(all,x+aw/2.,bar,11.5,0.5,0.5,WHITE,a);
            hits.add(x,bar-11.,aw,22.,Hit::ShelfAll);
            let summary = format!("{} {n}/{total}",tr("Selected","Đã chọn"));
            if c.text_width(&summary,11.) + 20. < bx-x-aw {
                c.text(&summary,x+aw+12.,bar,11.,0.,0.5,WHITE,a*0.65);
            }
        }
        return;
    }

    // ---- the bar: a voice note, what a click does, and on "unused": clear them out
    let vw = shelf_voice(c, cx, x, bar, a, hits);
    let vw = vw + 6.0 + shelf_buttons(c, cx, x + vw + 6.0, bar, a, hits);
    let mut end = x + w;
    if filter == shelf::FILTER_OLD {
        let label = tr("Delete all", "Xoá hết");
        let bw = c.text_width(label, 11.0) + 20.0;
        let bx = x + w - bw;
        let hov = cx.hv(Hit::ShelfClear);
        c.rrect(bx, bar - 11.0, bw, 22.0, 11.0, RED, a * mix(0.22, 0.36, hov));
        c.text(label, bx + bw / 2.0, bar, 11.0, 0.5, 0.5, [255, 140, 130], a);
        hits.add(bx, bar - 11.0, bw, 22.0, Hit::ShelfClear);
        end = bx - 8.0;
    }
    let s = if matches!(cx.hover, Some(Hit::ShelfDel(_))) {
        tr("Review before deleting", "Xác nhận trước khi xoá")
    } else if matches!(cx.hover, Some(Hit::ShelfFolder(_))) {
        tr("Show in File Explorer", "Mở thư mục chứa tệp")
    } else if matches!(cx.hover, Some(Hit::ShelfOpen(_))) {
        tr("Open in the default app", "Mở bằng ứng dụng mặc định")
    } else if filter == shelf::FILTER_OLD {
        tr("Deleted files go to the Recycle Bin", "File xoá sẽ vào Thùng rác")
    } else if cx.clients > 0 {
        tr("Click to open · drag out · blue sends to the phone", "Bấm để mở · kéo ra · nút xanh gửi điện thoại")
    } else {
        tr("Click to open · drag out to use it", "Bấm để mở · kéo ra để dùng")
    };
    let s = c.fit(s, 11.0, end - (x + vw + 10.0));
    c.text(&s, x + vw + 10.0, bar, 11.0, 0.0, 0.5, WHITE, a * 0.4);
}

/// The shelf's "Add files" and "To phone" buttons, from `x` on the bar: their width together.
pub(super) fn shelf_buttons(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, a: f32, hits: &mut Hits) -> f32 {
    let mut bx = x;
    for (hit, icon, label, fill, fg) in [
        (Hit::ShelfPick, IC_FOLDER, tr("Add files", "Thêm file"), WHITE, WHITE),
        (Hit::ShelfToPhone, IC_PHONE, tr("To phone", "Gửi điện thoại"), [10, 132, 255], [120, 185, 255]),
    ] {
        let bw = c.text_width(label, 11.0) + 36.0;
        let hov = cx.hv(hit);
        c.rrect(bx, mid - 11.0, bw, 22.0, 11.0, fill, a * if fill == WHITE { mix(0.10, 0.20, hov) } else { mix(0.22, 0.36, hov) });
        ic(c, icon, "", bx + 14.0, mid, 11.0, fg, a);
        c.text(label, bx + 26.0, mid, 11.0, 0.0, 0.5, fg, a);
        hits.add(bx, mid - 11.0, bw, 22.0, hit);
        bx += bw + 6.0;
    }
    bx - 6.0 - x
}

/// The shelf's voice note button (stop, with the time, while one records): its width.
pub(super) fn shelf_voice(c: &mut Canvas, cx: &Ctx, x: f32, mid: f32, a: f32, hits: &mut Hits) -> f32 {
    let label = match cx.voice {
        Some(s) => format!("{} {}:{:02}", tr("Stop", "Dừng"), s / 60, s % 60),
        None => tr("Voice note", "Ghi âm").to_string(),
    };
    let bw = c.text_width(&label, 11.0) + 36.0;
    let hov = cx.hv(Hit::Voice);
    c.rrect(x, mid - 11.0, bw, 22.0, 11.0, RED, a * if cx.voice.is_some() { 0.9 } else { mix(0.22, 0.36, hov) });
    let fg = if cx.voice.is_some() { WHITE } else { [255, 140, 130] };
    ic(c, IC_MIC, "", x + 14.0, mid, 11.0, fg, a);
    c.text(&label, x + 26.0, mid, 11.0, 0.0, 0.5, fg, a);
    hits.add(x, mid - 11.0, bw, 22.0, Hit::Voice);
    bw
}

/// One file on the shelf: its type on a little document, the name (a dot: not opened yet), and
/// the size (or how long it has sat unused); hovered, its buttons.
pub(super) fn shelf_item(c: &mut Canvas, cx: &Ctx, it: &shelf::Item, (tx, ty, col): (f32, f32, f32), now: u64, a: f32, hits: &mut Hits) {
    let id = it.id;
    let hov = matches!(cx.hover, Some(Hit::Shelf(i)) | Some(Hit::ShelfOpen(i)) | Some(Hit::ShelfFolder(i)) | Some(Hit::ShelfToggle(i)) | Some(Hit::ShelfDel(i)) | Some(Hit::ShelfPhone(i)) | Some(Hit::ShelfConvert(i)) | Some(Hit::ShelfView(i)) if i == id);
    let lit = cx.hv(Hit::Shelf(id)).max(cx.hv(Hit::ShelfDel(id))).max(if hov { 1.0 } else { 0.0 });
    // the tile: a soft card, a little lighter (and lifted) under the cursor
    let (cx0, cw, ch) = (tx + 4.0, col - 8.0, SHELF_TILE - 8.0);
    let cy0 = ty - 1.5 * lit;
    let selected = cx.shelf_selection.is_some_and(|sel| sel.ids.contains(&id));
    c.rrect(cx0, cy0, cw, ch, 14.0, if selected { cx.accent } else { WHITE }, a * if selected { 0.18 } else { mix(0.07, 0.13, lit) });
    if selected {
        if let Some(p) = crate::draw::rrect_path(cx0+0.7, cy0+0.7, cw-1.4, ch-1.4, 13.5) {
            c.stroke(&p, 1.4, cx.accent, a*0.88);
        }
    }
    // the file's kind: a rounded square in its color with its glyph
    let s = 40.0;
    let (dx, dy) = (cx0 + cw / 2.0 - s / 2.0, cy0 + 8.0);
    // (a name without an extension: a folder, in folder yellow)
    let col_ = if it.name.contains('.') { ext_color(&it.name) } else { [240, 175, 50] };
    c.rrect(dx, dy, s, s, 11.0, col_, a * if it.copying { 0.45 } else { 1.0 });
    c.rrect(dx, dy, s, s / 2.0, 11.0, WHITE, a * 0.10);
    ic(c, kind_glyph(&it.name), "", dx + s / 2.0, dy + s / 2.0, 18.0, WHITE, a);
    // the name (a dot before it: not opened yet), then its size or how long it has sat unused
    let recording = it.recording_label();
    let size = if recording.is_some() { 9.5 } else { 11.0 };
    let name = c.fit(recording.as_deref().unwrap_or(&it.name), size, cw - if it.unseen() { 17. } else { 10. });
    let nw = c.text_width(&name, size);
    let ny = dy + s + 11.0;
    if it.unseen() {
        c.circle(cx0 + cw / 2.0 - nw / 2.0 - 7.0, ny, 3.0, cx.accent, a);
    }
    c.text(&name, cx0 + cw / 2.0, ny, size, 0.5, 0.5, WHITE, a * 0.9);
    let (sub, sc, sa) = if it.copying {
        (tr("Copying…", "Đang chép…").to_string(), WHITE, 0.4)
    } else if it.old(now) {
        (format!("{} {}", it.idle_days(now), tr("days unused", "ngày chưa dùng")), [255, 159, 10], 0.8)
    } else {
        (size_text(it.size), WHITE, 0.4)
    };
    let sub = c.fit(&sub, 9.5, cw - 8.0);
    c.text(&sub, cx0 + cw / 2.0, ny + 14.0, 9.5, 0.5, 0.5, sc, a * sa);
    if it.copying { return; }
    let mid = cy0 + ch - 16.;
    if cx.shelf_selection.is_some() {
        hits.add(cx0, cy0, cw, ch, Hit::ShelfToggle(id));
        let mx = cx0 + cw/2.;
        c.circle(mx, mid, 9., if selected { cx.accent } else { WHITE }, a*if selected { 1. } else { 0.25 });
        if selected {
            ic(c, IC_CHECK, "✓", mx, mid, 10., BLACK, a);
        } else {
            c.circle(mx, mid, 7.5, [43,44,50], a);
        }
        return;
    }
    hits.add(cx0, cy0, cw, ch, Hit::Shelf(id));
    let open = Hit::ShelfOpen(id);
    let folder = Hit::ShelfFolder(id);
    let left = cx0+6.;
    let bw = cw-38.;
    c.rrect(left, mid-10., bw, 20., 7., cx.accent, a*mix(0.13,0.28,cx.hv(open)));
    let label = tr("Open","Mở");
    if c.text_width(label,11.)+3. <= bw {
        home::bold(c, label, left+bw/2., mid, 11., 0.5, 0.5, cx.accent, a);
    } else {
        ic(c, '\u{E8A7}', "↗", left+bw/2., mid, 10., cx.accent, a);
    }
    hits.add(left,mid-11.,bw,22.,open);
    let fx = cx0+cw-17.;
    c.rrect(fx-11.,mid-10.,22.,20.,7.,WHITE,a*mix(0.09,0.21,cx.hv(folder)));
    ic(c, IC_FOLDER, "F", fx, mid, 11., WHITE, a*0.9);
    hits.add(fx-11.,mid-11.,22.,22.,folder);
    delete_button(c, cx, (cx0 + cw - 12., cy0 + 12.), Hit::ShelfDel(id), a, hits);
    if !hov {
        return;
    }
    // send it to the phone, top-left (none connected yet: the Phone tab shows how)
    let (px, py) = (cx0 + 11.0, cy0 + 11.0);
    let ph = cx.hover == Some(Hit::ShelfPhone(id));
    c.circle(px, py, 8.5, [10, 132, 255], a * if ph { 1.0 } else { 0.85 });
    ic(c, IC_PHONE, "P", px, py, 8.0, WHITE, a);
    hits.add(px - 10.0, py - 10.0, 20.0, 20.0, Hit::ShelfPhone(id));
    // look inside: bottom-right of the glyph square
    let (vx, vy) = (dx + s + 2.0, dy + s - 2.0);
    let vh = cx.hover == Some(Hit::ShelfView(id));
    c.circle(vx, vy, 9.5, [70, 70, 76], a);
    if vh {
        c.circle(vx, vy, 9.5, WHITE, a * 0.18);
    }
    ic(c, IC_VIEW, "o", vx, vy, 9.5, WHITE, a);
    hits.add(vx - 11.0, vy - 11.0, 22.0, 22.0, Hit::ShelfView(id));
    // an image, a video, music or a PDF: convert it (over the glyph)
    if crate::convert::is_image(&it.path) || crate::convert::is_media(&it.path) || crate::convert::is_pdf(&it.path) {
        let (bx, by) = (dx + s / 2.0, dy + s / 2.0);
        let lit = cx.hover == Some(Hit::ShelfConvert(id));
        c.rrect(bx - 20.0, by - 10.0, 40.0, 20.0, 10.0, [28, 28, 32], a * if lit { 1.0 } else { 0.88 });
        c.text(tr("Convert", "Đổi"), bx, by, 11.0, 0.5, 0.5, WHITE, a);
        hits.add(bx - 22.0, by - 12.0, 44.0, 24.0, Hit::ShelfConvert(id));
    }
}

/// A shelf tile's height (with the gap under it).
pub(super) const SHELF_TILE: f32 = 120.0;
/// Files a shelf row holds.
pub(super) const SHELF_COLS: usize = 5;

/// The glyph for a file's kind on its tile.
pub(super) fn kind_glyph(name: &str) -> char {
    if !name.contains('.') {
        return IC_FOLDER;
    }
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => IC_IMAGE,
        "mp4" | "mkv" | "mov" | "avi" | "webm" => '\u{E8B2}',
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" => '\u{EC4F}',
        "xls" | "xlsx" | "csv" => '\u{E80A}',
        "zip" | "rar" | "7z" => '\u{E7B8}',
        "exe" | "msi" => '\u{E756}',
        _ => '\u{E8A5}',
    }
}

pub(super) fn ext_color(name: &str) -> Rgb {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => [255, 149, 0],
        "mp4" | "mkv" | "mov" | "avi" | "webm" => [175, 82, 222],
        "mp3" | "wav" | "flac" | "m4a" | "ogg" => [255, 55, 95],
        "pdf" => [255, 69, 58],
        "doc" | "docx" | "txt" | "md" => [0, 122, 255],
        "xls" | "xlsx" | "csv" => [52, 199, 89],
        "zip" | "rar" | "7z" => [142, 142, 147],
        _ => [72, 72, 78],
    }
}

pub fn size_text(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.1} MB", b / 1e6)
    } else {
        format!("{} KB", (b / 1e3).round().max(1.0))
    }
}
