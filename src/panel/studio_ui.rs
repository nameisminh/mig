use super::*;
use crate::{reg, studio::Action::*, studio::*};
pub fn rows(
    c: &mut Canvas,
    cx: &Ctx,
    (x, mut y, w): (f32, f32, f32),
    a: f32,
    hits: &mut Hits,
    page: u8,
) -> f32 {
    let mut list: Vec<(String, Vec<(&str, Action, bool)>)> = vec![];
    match page {
        2 => {
            list.push((
                tr("Apply style", "Gán kiểu mắt").into(),
                vec![
                    (tr("Left", "Trái"), Pin(0), get("EyeLeft") > 0),
                    (tr("Right", "Phải"), Pin(1), get("EyeRight") > 0),
                    (
                        tr("Sync", "Đồng bộ"),
                        Pin(2),
                        get("EyeLeft") == 0 && get("EyeRight") == 0,
                    ),
                ],
            ));
            let m = get("EyeMode");
            list.push((
                tr("Color", "Màu").into(),
                vec![
                    (tr("Solid", "Đơn"), Mode(0), m == 0),
                    ("Gradient", Mode(1), m == 1),
                    ("RGB", Mode(2), m == 2),
                    (tr("Cover", "Bìa"), Mode(3), m == 3),
                ],
            ));
            for i in 1..=3 {
                let exists = reg::get_string(&format!("EyeSlot{i}")).is_some();
                let mut buttons = vec![(
                    if exists {
                        tr("Replace", "Lưu đè")
                    } else {
                        tr("Save", "Lưu")
                    },
                    Save(i),
                    false,
                )];
                if exists {
                    buttons.push((tr("Apply", "Dùng"), Recall(i), true));
                }
                list.push((format!("{} {i}", tr("Eye preset", "Mẫu mắt")), buttons));
            }
        }
        1 => {
            card(c, x, y, w, &[ROW_H; 2], a);
            for (label, action, on) in [
                (
                    tr("Vinyl record", "Đĩa Vinyl"),
                    Vinyl,
                    reg::get_bool("Vinyl", false),
                ),
                (
                    tr("Slide on track change", "Trượt khi chuyển bài"),
                    Slide,
                    reg::get_bool("Slide", true),
                ),
            ] {
                let set = Setting::Studio(action);
                let hit = Hit::Set(set);
                row_hover(c, x, y, w, ROW_H, cx.hv(hit), a);
                hits.add(x, y, w, ROW_H, hit);
                row_label(c, label, x, y, a);
                switch(c, cx, x + w - IN, y + ROW_H / 2., on, set, a, hits);
                y += ROW_H;
            }
            return y + GAP;
        }
        _ => {
            use crate::modes;
            let on = modes::on();
            let title = tr("Modes: gaming, work, film", "Tự đổi: game, làm việc, xem phim");
            list.push((
                if on { format!("{title} · {}", modes::name(modes::now())) } else { title.into() },
                vec![(if on { tr("On", "Đang bật") } else { tr("Off", "Đang tắt") }, Modes, on)],
            ));
            if on {
                for (i, m) in modes::MODES.iter().enumerate() {
                    list.push((
                        format!("    {}", modes::name(*m)),
                        vec![
                            (tr("Fewer effects", "Bớt hiệu ứng"), ModeCalm(i as u8), modes::has(i, false)),
                            (tr("Quiet", "Im thông báo"), ModeQuiet(i as u8), modes::has(i, true)),
                        ],
                    ));
                }
            }
            let saver = get(crate::sys::SAVER);
            list.push((
                tr("Battery saver", "Tiết kiệm pin").into(),
                vec![
                    (tr("On battery", "Khi dùng pin"), Saver(0), !matches!(saver, 1 | 2)),
                    (tr("Always", "Luôn bật"), Saver(1), saver == 1),
                    (tr("Never", "Tắt"), Saver(2), saver == 2),
                ],
            ));
            list.push((
                tr("Share look", "Chia sẻ giao diện").into(),
                vec![
                    (tr("Export", "Xuất"), Share(true), false),
                    (tr("Import", "Nhập"), Share(false), false),
                ],
            ));
            APP.with_borrow(|app| {
                if app.is_empty() {
                    list.push((
                        tr(
                            "Focus an app to save its look",
                            "Chuyển sang một ứng dụng để lưu giao diện riêng",
                        )
                        .into(),
                        vec![],
                    ));
                } else {
                    let saved = reg::get_string(&profile_key(app)).is_some_and(|s| !s.is_empty());
                    let mut buttons =
                        vec![(tr("Save look", "Lưu giao diện"), Profile(true), saved)];
                    if saved {
                        buttons.push((tr("Remove", "Gỡ"), Profile(false), false));
                    }
                    list.push((
                        format!(
                            "{} · {}",
                            tr("App", "Ứng dụng"),
                            app.rsplit('\\').next().unwrap_or("")
                        ),
                        buttons,
                    ));
                }
            });
            list.push((
                format!(
                    "{} · {}",
                    tr("Notifications", "Thông báo"),
                    HISTORY.with_borrow(|q| q.len())
                ),
                vec![
                    (tr("History", "Lịch sử"), History, EXPAND.get()),
                    (tr("Clear", "Xóa"), Clear, false),
                ],
            ));
        }
    }
    card(c, x, y, w, &vec![ROW_H; list.len()], a);
    for (idx, (label, buttons)) in list.into_iter().enumerate() {
        let mid = y + ROW_H / 2.;
        let mut bx = x + w - IN;
        if let Some((_, action, _)) = buttons.first() {
            hits.add(x, y, w, ROW_H, Hit::Hint(Setting::Studio(*action)));
        }
        for (name, action, on) in buttons.into_iter().rev() {
            let bw = c.text_width(name, 11.) + 18.;
            bx -= bw;
            let hit = Hit::Set(Setting::Studio(action));
            c.rrect(
                bx,
                mid - 11.,
                bw,
                22.,
                11.,
                if on { cx.accent } else { WHITE },
                a * ((if on { 0.35 } else { 0.09 }) + 0.14 * cx.hv(hit)),
            );
            c.text(name, bx + bw / 2., mid, 11., 0.5, 0.5, WHITE, a * 0.94);
            hits.add(bx, mid - 13., bw, 26., hit);
            bx -= 5.;
        }
        let text = c.fit(&label, 12., (bx - x - IN).max(1.));
        c.text(&text, x + IN, mid, 12., 0., 0.5, WHITE, a * 0.9);
        if page == 2 && idx == 0 && bx > x + IN + 125. {
            crate::eyes::draw(
                c,
                crate::eyes::Eyes {
                    look: (0., 0.),
                    blink: 0.,
                    mood: crate::eyes::Mood::Normal,
                    t: 0.,
                    charging: false,
                },
                bx - 21.,
                mid,
                a,
            );
        }
        y += ROW_H;
    }
    if page == 0 && EXPAND.get() {
        HISTORY.with_borrow(|q| {
            for n in q {
                y += 4.;
                card(c, x, y, w, &[48.], a);
                crate::act_draw::app_badge(c, &n.app, n.icon.as_deref(), x + IN + 13., y + 24., 13., 12., a);
                let (tx, right) = (x + IN + 36., x + w - IN);
                let time = crate::ical::short_when(n.at, crate::ai::unix_now());
                c.text(&time, right, y + 15., 11., 1., 0.5, WHITE, a * 0.55);
                for (s, dy, alpha, room) in [(&format!("{} · {}", n.app, n.title), 15., 0.95, right - tx - c.text_width(&time, 11.) - 10.), (&n.body, 33., 0.68, right - tx)] {
                    let line = c.fit(&s.replace(['\r', '\n'], " "), 11., room);
                    c.text(&line, tx, y + dy, 11., 0., 0.5, WHITE, a * alpha);
                }
                hits.add(x, y, w, 48., Hit::Set(Setting::MenuClose));
                y += 48.;
            }
        });
    }
    y + GAP
}
