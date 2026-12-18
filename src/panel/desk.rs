use super::*;
pub fn tool_name(id: u8) -> &'static str {
    match id {
        0 => tr("Google Translate", "Dịch Google"),
        25 => tr("Speak", "Đọc"),
        26 => tr("Paste + translate", "Dán và dịch"),
        24 => tr("Keys RU ⇄ EN", "Gõ RU ⇄ EN"),
        1 => tr("To Latin", "Phiên âm"),
        2 => tr("UPPER", "IN HOA"),
        3 => tr("lower", "chữ thường"),
        4 => tr("Title Case", "Tiêu Đề"),
        5 => tr("Sentence", "Đầu câu"),
        6 => tr("Trim edges", "Cắt hai đầu"),
        7 => tr("Squeeze", "Gọn dấu cách"),
        8 => tr("Format JSON", "Định dạng JSON"),
        9 => tr("Minify JSON", "Nén JSON"),
        10 => tr("To Base64", "Mã Base64"),
        11 => tr("From Base64", "Giải Base64"),
        12 => tr("QR code", "Tạo mã QR"),
        13 => tr("Undo", "Hoàn tác"),
        14 => tr("Copy", "Chép"),
        15 => tr("Clear", "Xoá"),
        16 => tr("Paste", "Dán"),
        _ => "",
    }
}
pub(super) fn draw(
    c: &mut Canvas,
    cx: &Ctx,
    (x, y, w, h): (f32, f32, f32, f32),
    a: f32,
    hits: &mut Hits,
) -> bool {
    let d = cx.desk;
    let step = (w + 5.) / 3.;
    // Let the leading edge arrive before the trailing edge, without clipping the outer chips.
    let phase = if crate::sys::reduce_motion() {
        1.
    } else {
        d.changed.map_or(1., |t| {
            (t.elapsed().as_secs_f32() * crate::extras::speed() / 0.30).min(1.)
        })
    };
    let start = x + step * d.previous as f32;
    let end = x + step * d.page as f32;
    let front = mix(start, end, ease_out((phase / 0.78).min(1.)));
    let back = mix(start, end, ease_out(phase));
    c.rrect(
        front.min(back),
        y,
        step - 5. + (front - back).abs(),
        27.,
        13.5,
        cx.accent,
        a * 0.20,
    );
    for (i, t) in [
        tr("Search", "Hỏi nhanh"),
        tr("Text tools", "Văn bản"),
        tr("History", "Lịch sử"),
    ]
    .iter()
    .enumerate()
    {
        let hit = Hit::Desk(i as u8);
        let active = i as u8 == d.page;
        let bx = x + i as f32 * step;
        c.rrect(
            bx,
            y,
            step - 5.,
            27.,
            13.5,
            WHITE,
            a * if active {
                0.0
            } else {
                0.055 + 0.08 * cx.hv(hit)
            },
        );
        bold(
            c,
            t,
            bx + (step - 5.) / 2.,
            y + 13.5,
            12.,
            0.5,
            0.5,
            if active { cx.accent } else { WHITE },
            a * if active { 1. } else { 0.72 },
        );
        hits.add(bx, y, step - 5., 27., hit);
    }
    if d.page == 0 {
        return false;
    }
    let (y, h) = (y + 36., h - 36.);
    if d.page == 2 {
        history(c, cx, (x, y, w, h), a, hits);
        return true;
    }
    let rw = (w * 0.45).max(190.);
    let bw = w - rw - 10.;
    if bw < 144. {
        return true;
    }
    let rx = x + bw + 10.;
    let bh = h - 38.;
    c.rrect(
        x,
        y,
        bw,
        bh,
        14.,
        WHITE,
        a * if cx.ask.2 { 0.10 } else { 0.06 },
    );
    let text = &d.edit.text;
    if let Some((bits, n)) = &d.qr {
        let side = bw.min(bh) - 12.;
        let cell = side / (*n + 8) as f32;
        let (qx, qy) = (x + (bw - side) / 2., y + (bh - side) / 2.);
        c.rect(qx, qy, side, side, [255; 3], a);
        for (i, &bit) in bits.iter().enumerate() {
            if bit {
                c.rect(
                    qx + (4 + i % n) as f32 * cell,
                    qy + (4 + i / n) as f32 * cell,
                    cell,
                    cell,
                    [0; 3],
                    a,
                );
            }
        }
        hits.add(x, y, bw, bh, Hit::TextTool(20));
    } else {
        hits.add(x, y, bw, bh, Hit::AskField);
        editor(
            c,
            cx,
            &d.edit,
            (x, y, bw),
            ((bh - 42.) / 19.).floor().max(1.) as usize,
            cx.ask.2,
            a,
            hits,
        );
        let count = format!(
            "{} {}  ·  {} {}  ·  {} {}",
            text.chars().count(),
            tr("chars", "ký tự"),
            text.split_whitespace().count(),
            tr("words", "từ"),
            text.split('\n').count(),
            tr("lines", "dòng")
        );
        let status = c.fit(
            if d.message.is_empty() {
                &count
            } else {
                d.message
            },
            11.,
            bw - 20.,
        );
        c.text(
            &status,
            x + 10.,
            y + bh - 15.,
            11.,
            0.,
            0.5,
            if d.message.is_empty() {
                WHITE
            } else {
                cx.accent
            },
            a * 0.75,
        );
    }
    let b = (bw + 4.) / 4.;
    for (i, op) in [16, 15, 13, 14].into_iter().enumerate() {
        let bx = x + i as f32 * b;
        let hit = Hit::TextTool(op);
        c.rrect(
            bx,
            y + h - 30.,
            b - 4.,
            29.,
            9.,
            if op == 14 { cx.accent } else { WHITE },
            a * if op == 14 {
                0.85
            } else {
                0.09 + cx.hv(hit) * 0.12
            },
        );
        c.text(
            tool_name(op),
            bx + (b - 4.) / 2.,
            y + h - 15.5,
            11.,
            0.5,
            0.5,
            if op == 14 { BLACK } else { WHITE },
            a,
        );
        hits.add(bx, y + h - 30., b - 4., 29., hit);
    }
    let row = h / 9.;
    if let Some(src) = d.picking {
        language_menu(c, cx, (rx, y, rw, h), src, a, hits);
        return true;
    }
    let width = (rw - 42.) / 2.;
    for (id, idx, left) in [(21, d.pair.0, rx), (22, d.pair.1, rx + width + 42.)] {
        let hit = Hit::TextTool(id);
        let code = crate::workbench::LANGS[idx]
            .0
            .split('-')
            .next()
            .unwrap()
            .to_uppercase();
        c.rrect(
            left,
            y,
            width,
            row - 5.,
            9.,
            cx.accent,
            a * (0.14 + 0.11 * cx.hv(hit)),
        );
        bold(
            c,
            &format!("{code}  ▾"),
            left + width / 2.,
            y + (row - 5.) / 2.,
            12.,
            0.5,
            0.5,
            cx.accent,
            a,
        );
        hits.add(left, y, width, row - 5., hit);
    }
    let swap = Hit::TextTool(23);
    c.rrect(
        rx + width + 4.,
        y,
        34.,
        row - 5.,
        9.,
        WHITE,
        a * (0.08 + 0.13 * cx.hv(swap)),
    );
    c.text(
        "⇄",
        rx + rw / 2.,
        y + (row - 5.) / 2.,
        16.,
        0.5,
        0.5,
        WHITE,
        a,
    );
    hits.add(rx + width + 4., y, 34., row - 5., swap);
    let t = if crate::sys::reduce_motion() {
        1.
    } else {
        d.changed.map_or(1., |i| {
            i.elapsed().as_secs_f32() * crate::extras::speed() / 0.30
        })
    };
    for slot in 0..16 {
        let op = if slot >= 13 { slot + 11 } else { slot };
        let j = (slot / 2) as f32;
        let phase = ((t - j * 0.045) / 0.72).clamp(0., 1.);
        let k = ease_out(phase);
        let hit = if op == 12 && d.qr.is_some() {
            Hit::TextTool(20)
        } else {
            Hit::TextTool(op)
        };
        let left = rx + (slot % 2) as f32 * (rw + 5.) * 0.5;
        let top = y + (j + 1.) * row + 5. * (1. - k);
        let width = (rw - 5.) / 2.;
        let height = row - 5.;
        let alpha = a * (0.55 + 0.45 * k);
        let hover = cx.hv(hit);
        c.rrect(
            left,
            top,
            width,
            height,
            9.,
            if op == 12 { cx.accent } else { WHITE },
            alpha * (0.08 + 0.12 * hover),
        );
        let label = if op == 0 && d.busy() {
            tr("Translating…", "Đang dịch…")
        } else if op == 12 && d.qr.is_some() {
            tr("Back to text", "Về văn bản")
        } else {
            tool_name(op)
        };
        c.text(
            label,
            left + width / 2.,
            top + height / 2.,
            11.5,
            0.5,
            0.5,
            if op == 12 { cx.accent } else { WHITE },
            alpha * 0.94,
        );
        hits.add(left, top, width, height, hit);
    }
    true
}
fn history(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let d = cx.desk;
    let on = crate::reg::get_bool("Recent48", true);
    let enabled = crate::recent::enabled();
    let fw = w - 96.;
    c.rrect(x, y, fw, 32., 12., WHITE, 0.09 * a);
    let filter = if d.filter.is_empty() {
        tr("Search files and actions…", "Tìm tệp và thao tác…").to_string()
    } else {
        c.fit(&d.filter, 12., fw - 28.)
    };
    c.text(
        &filter,
        x + 12.,
        y + 16.,
        12.,
        0.,
        0.5,
        WHITE,
        a * if cx.ask.2 { 1. } else { 0.65 },
    );
    hits.add(x, y, fw, 32., Hit::AskField);
    button(
        c,
        cx,
        if on {
            tr("Pause", "Tạm dừng")
        } else {
            tr("Resume", "Bật lại")
        },
        x + fw + 6.,
        y,
        90.,
        32.,
        Hit::TextTool(19),
        false,
        a,
        hits,
    );
    let (rows, total, offset) = crate::recent::page(&d.filter, d.offset, d.day, d.kind);
    let date = [
        tr("All days", "Mọi ngày"),
        tr("Today", "Hôm nay"),
        tr("Yesterday", "Hôm qua"),
        tr("2 days ago", "Hôm kia"),
    ][d.day as usize];
    let kind = [
        tr("All types", "Mọi loại"),
        tr("Files", "Tệp"),
        tr("Images", "Ảnh"),
        tr("Media", "Nhạc, video"),
        tr("Documents", "Tài liệu"),
        tr("Actions", "Thao tác"),
    ][d.kind as usize];
    button(
        c,
        cx,
        date,
        x,
        y + 36.,
        96.,
        23.,
        Hit::TextTool(40),
        false,
        a,
        hits,
    );
    button(
        c,
        cx,
        kind,
        x + 102.,
        y + 36.,
        106.,
        23.,
        Hit::TextTool(41),
        false,
        a,
        hits,
    );
    let hint = if !d.message.is_empty() {
        d.message
    } else if !enabled {
        tr(
            "History paused or hidden for privacy",
            "Đang tạm dừng hoặc ẩn vì chế độ riêng tư",
        )
    } else {
        tr(
            "Pins stay on top · expire after 48 h",
            "Ghim lên đầu · vẫn tự dọn sau 48 giờ",
        )
    };
    let hint = c.fit(hint, 11.5, w - 218.);
    c.text(&hint, x + 216., y + 48., 11.5, 0., 0.5, WHITE, a * 0.68);
    if rows.is_empty() {
        c.text(
            tr("No recent items", "Chưa có mục nào"),
            x + w / 2.,
            y + h / 2.,
            13.,
            0.5,
            0.5,
            WHITE,
            a * 0.6,
        );
    }
    let step = (h - 92.) / 4.;
    for (i, r) in rows.iter().enumerate() {
        let top = y + 62. + i as f32 * step;
        let hit = Hit::Recent(r.id);
        c.rrect(
            x,
            top,
            w,
            step - 4.,
            9.,
            WHITE,
            a * (0.065 + 0.07 * cx.hv(hit)),
        );
        let name = c.fit(&r.name, 12.5, w - 156.);
        c.text(&name, x + 11., top + 11., 12.5, 0., 0.5, WHITE, a);
        let mins = crate::shelf::now().saturating_sub(r.at) / 60;
        let elapsed = match mins {
            0 => tr("just now", "vừa xong").to_owned(),
            1..=59 => format!("{} {}", mins, tr("min ago", "phút trước")),
            _ => format!(
                "{} {} {:02} {}",
                mins / 60,
                tr("h", "giờ"),
                mins % 60,
                tr("min ago", "phút trước")
            ),
        };
        let age = format!("{} · {}", crate::recent::label(r.kind), elapsed);
        c.text(
            &age,
            x + 11.,
            top + step - 14.,
            10.5,
            0.,
            0.5,
            WHITE,
            a * 0.56,
        );
        let action = if r.copy {
            tr("Restore to Shelf", "Khôi phục vào Kệ")
        } else if r.kind == 0 {
            tr("Use again", "Dùng lại")
        } else if matches!(r.kind, 1 | 2 | 5) {
            tr("Name only", "Chỉ lưu tên")
        } else {
            ""
        };
        c.text(
            action,
            x + w - 40.,
            top + step / 2. - 2.,
            11.5,
            1.,
            0.5,
            if r.copy || r.kind == 0 {
                cx.accent
            } else {
                WHITE
            },
            a * 0.85,
        );
        if r.copy || r.kind == 0 {
            hits.add(x, top, w - 36., step - 4., hit);
        }
        let pinned = crate::recent::pinned(r.id);
        c.text(
            if pinned { "★" } else { "☆" },
            x + w - 19.,
            top + step / 2. - 2.,
            18.,
            0.5,
            0.5,
            if pinned { cx.accent } else { WHITE },
            a,
        );
        hits.add(x + w - 36., top, 36., step - 4., Hit::PinRecent(r.id));
    }
    if offset > 0 {
        button(
            c,
            cx,
            tr("Previous", "Trước"),
            x,
            y + h - 29.,
            78.,
            27.,
            Hit::TextTool(17),
            false,
            a,
            hits,
        )
    }
    if offset + 4 < total {
        button(
            c,
            cx,
            tr("Next", "Sau"),
            x + w - 78.,
            y + h - 29.,
            78.,
            27.,
            Hit::TextTool(18),
            false,
            a,
            hits,
        )
    }
    if !rows.is_empty() {
        c.text(
            &format!("{} / {}", 1 + offset / 4, total.div_ceil(4)),
            x + w / 2.,
            y + h - 16.,
            11.,
            0.5,
            0.5,
            WHITE,
            a * 0.6,
        );
    }
}

fn language_menu(
    c: &mut Canvas,
    cx: &Ctx,
    (x, y, w, h): (f32, f32, f32, f32),
    source: bool,
    a: f32,
    hits: &mut Hits,
) {
    let title = if source {
        tr("Translate from", "Dịch từ")
    } else {
        tr("Translate to", "Dịch sang")
    };
    bold(c, title, x + 4., y + 13., 13., 0., 0.5, WHITE, a);
    button(
        c,
        cx,
        tr("Back", "Quay lại"),
        x + w - 72.,
        y,
        72.,
        26.,
        Hit::TextTool(20),
        false,
        a,
        hits,
    );
    let step = (h - 64.) / 5.;
    let width = (w - 5.) / 2.;
    let chosen = if source {
        cx.desk.pair.0
    } else {
        cx.desk.pair.1
    };
    for (i, &(_, en, vi)) in crate::workbench::LANGS.iter().enumerate() {
        let hit = Hit::TextTool(30 + i as u8);
        let left = x + (i % 2) as f32 * (width + 5.);
        let top = y + 34. + (i / 2) as f32 * step;
        let active = chosen == i;
        let tint = if active { cx.accent } else { WHITE };
        c.rrect(
            left,
            top,
            width,
            step - 5.,
            9.,
            tint,
            a * (if active { 0.21 } else { 0.08 } + 0.1 * cx.hv(hit)),
        );
        c.text(
            tr(en, vi),
            left + width / 2.,
            top + (step - 5.) / 2.,
            11.5,
            0.5,
            0.5,
            tint,
            a,
        );
        hits.add(left, top, width, step - 5., hit);
    }
    c.text(
        tr("⇄ swaps the two languages", "Bấm ⇄ để đảo chiều dịch"),
        x + w / 2.,
        y + h - 14.,
        11.,
        0.5,
        0.5,
        WHITE,
        a * 0.65,
    );
}
