//! The Sun page: today's path of the sun as an arc over the horizon, where it is now, the next
//! moment (sunrise, noon, golden hour, sunset) with a countdown, and the day's moments in a row.

use super::*;

const GOLD: Rgb = [255, 196, 90];
const DUSK: Rgb = [255, 128, 84];
const NIGHT: Rgb = [120, 150, 255];

/// Now, in seconds after midnight where the weather is (it may be another city's).
fn now_secs(offset: i64) -> u32 {
    (crate::ai::unix_now() + offset).rem_euclid(86400) as u32
}

fn hm(min: u32) -> String {
    format!("{:02}:{:02}", (min / 60) % 24, min % 60)
}

pub(super) fn sun_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    let Some((rise, set)) = cx.weather.as_ref().and_then(|wt| wt.sun).filter(|(r, s)| r < s) else {
        empty_state(c, IC_SUN, tr("No sun times yet", "Chưa có giờ mặt trời"), tr("They come with the weather", "Có cùng lúc với thời tiết"), (x + w / 2.0, y + h / 2.0 - 20.0, w), a);
        return;
    };
    let noon = (rise + set) / 2;
    let golden = set.saturating_sub(60).max(noon);
    // the day's moments, in order
    let moments = [
        (rise, tr("Sunrise", "Mọc"), GOLD),
        (noon, tr("Noon", "Giữa trưa"), WHITE),
        (golden, tr("Golden hour", "Giờ vàng"), GOLD),
        (set, tr("Sunset", "Lặn"), DUSK),
    ];
    let now = now_secs(cx.weather.as_ref().map_or(0, |wt| wt.offset));
    let now_min = now / 60;
    // the next moment; after sunset it is tomorrow's sunrise
    let next = moments.iter().position(|m| m.0 * 60 > now);
    let (next_at, next_name, next_col) = match next {
        Some(i) => (moments[i].0 * 60, moments[i].1, moments[i].2),
        None => ((rise + 24 * 60) * 60, tr("Sunrise", "Mọc"), GOLD),
    };
    let left = next_at - now;

    // ---- the top: the next moment, its time, and how long until it
    c.text(&format!("\u{25CF}  {}", tr("NEXT", "TIẾP THEO")), x, y + 6.0, 10.5, 0.0, 0.5, next_col, a * 0.9);
    bold(c, next_name, x, y + 30.0, 22.0, 0.0, 0.5, WHITE, a);
    bold(c, &hm(next_at / 60), x + w, y + 30.0, 22.0, 1.0, 0.5, next_col, a);
    let cd = format!("{}:{:02}:{:02}", left / 3600, (left / 60) % 60, left % 60);
    c.text(&cd, x, y + 58.0, 15.0, 0.0, 0.5, WHITE, a * 0.85);
    c.text(tr("left", "nữa"), x + c.text_width(&cd, 15.0) + 8.0, y + 58.0, 11.5, 0.0, 0.5, WHITE, a * 0.45);
    let day = set - rise;
    let len = format!("{} {}h{:02}", tr("Daylight", "Ngày dài"), day / 60, day % 60);
    c.text(&len, x + w, y + 58.0, 11.0, 1.0, 0.5, WHITE, a * 0.5);

    // ---- the arc: sunrise on the left, sunset on the right, the horizon under it
    let (ax0, ax1) = (x + 18.0, x + w - 18.0);
    let base = y + h - 62.0;
    let rise_h = (base - (y + 88.0)).max(30.0);
    let pt = |k: f32| (ax0 + (ax1 - ax0) * k, base - rise_h * (std::f32::consts::PI * k).sin());
    let k_now = ((now as f32 / 60.0 - rise as f32) / day as f32).clamp(0.0, 1.0);
    let up = now_min >= rise && now_min < set;
    let n = 48;
    let all: Vec<(f32, f32)> = (0..=n).map(|i| pt(i as f32 / n as f32)).collect();
    c.polyline(&all, 2.0, WHITE, a * 0.16);
    if up {
        // the part already travelled, warming from gold to orange
        let done = (k_now * n as f32).ceil() as usize;
        for i in 0..done.min(n) {
            let t = i as f32 / n as f32;
            let seg = [all[i], if i + 1 >= done { pt(k_now) } else { all[i + 1] }];
            c.polyline(&seg, 3.0, mix_rgb(GOLD, DUSK, t), a);
        }
    }
    c.polyline(&[(x, base), (x + w, base)], 1.0, WHITE, a * 0.25);
    // the golden-hour mark on the arc
    let kg = (golden - rise) as f32 / day as f32;
    let (gx, gy) = pt(kg);
    c.circle(gx, gy, 3.0, GOLD, a * 0.7);
    if up {
        let (sx, sy) = pt(k_now);
        c.circle(sx, sy, 13.0, GOLD, a * 0.18);
        c.circle(sx, sy, 8.5, GOLD, a * 0.35);
        c.circle(sx, sy, 6.0, [255, 236, 180], a);
    } else {
        // night: the moon low over the middle of the horizon
        let mx = x + w / 2.0;
        c.circle(mx, base - 22.0, 7.0, NIGHT, a * 0.9);
        c.circle(mx + 3.5, base - 25.0, 6.0, BLACK, a);
        c.circle(ax0, base, 3.0, WHITE, a * 0.4);
        c.circle(ax1, base, 3.0, WHITE, a * 0.4);
    }

    // ---- the moments in a row, the next one lit
    let cw = w / 4.0;
    let ry = y + h - 26.0;
    let lit = next.unwrap_or(0);
    for (i, (min, name, col)) in moments.iter().enumerate() {
        let mx = x + cw * (i as f32 + 0.5);
        let on = i == lit;
        if on {
            c.rrect(mx - cw / 2.0 + 3.0, ry - 22.0, cw - 6.0, 42.0, 10.0, WHITE, a * 0.10);
        }
        let name = c.fit(name, 10.5, cw - 10.0);
        c.text(&name, mx, ry - 9.0, 10.5, 0.5, 0.5, if on { *col } else { WHITE }, a * if on { 1.0 } else { 0.55 });
        c.text(&hm(*min), mx, ry + 8.0, 12.5, 0.5, 0.5, WHITE, a * if on { 1.0 } else { 0.75 });
    }
}

/// The Mirror page: the camera's picture, flipped like a mirror, filling the page (cut to fit).
pub(super) fn mirror_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::camera::View;
    let h = h - 6.0;
    c.rrect(x, y, w, h, 20.0, WHITE, a * 0.06);
    match &cx.mirror {
        Some(View::Off) | None => {
            let mid = x + w / 2.;
            empty_state(c, IC_CAMERA, tr("Camera off", "Camera đang tắt"),
                tr("Allow a preview until you leave Mirror?", "Cho phép xem trước đến khi rời Gương?"),
                (mid, y + h / 2. - 32., w), a);
            button(c, cx, tr("Turn on camera", "Bật camera"), mid - 64., y + h / 2. + 24., 128., 32., Hit::CamStart, true, a, hits);
            c.text(tr("Virtual camera sharing stays off", "Chia sẻ qua camera ảo vẫn tắt"), mid, y + h / 2. + 76., 11., 0.5, 0.5, WHITE, a * 0.65);
            return;
        }
        Some(View::Live(f)) => {
            let (fw, fh, px) = (&f.0, &f.1, &f.2);
            // cut the frame to the page's shape, from its middle
            let ta = w / h;
            let (cw, ch) = if *fw as f32 / *fh as f32 > ta { (((*fh as f32) * ta) as u32, *fh) } else { (*fw, ((*fw as f32) / ta) as u32) };
            let (cw, ch) = (cw.clamp(1, *fw), ch.clamp(1, *fh));
            let (x0, y0) = ((fw - cw) / 2, (fh - ch) / 2);
            let mut out = Vec::with_capacity((cw * ch * 4) as usize);
            for row in y0..y0 + ch {
                let s = ((row * fw + x0) * 4) as usize;
                out.extend_from_slice(&px[s..s + (cw * 4) as usize]);
            }
            c.image_wh(&out, cw, ch, x, y, w, h, 20.0, a);
            // the background behind the person: as it is, blurred, or a picture
            use crate::camera_bg::{BLUR, NONE, PICTURE};
            let mode = crate::camera_bg::mode();
            let (right, mid, seg_w) = (x + w - 12.0, y + 22.0, 54.0);
            c.rrect(right - seg_w * 3.0 - 3.0, mid - 14.0, seg_w * 3.0 + 6.0, 28.0, 14.0, BLACK, a * 0.5);
            let items = [
                (tr("Plain", "Gốc"), Setting::MirrorBg(NONE)),
                (tr("Blur", "Mờ"), Setting::MirrorBg(BLUR)),
                (tr("Picture", "Ảnh"), Setting::MirrorBg(PICTURE)),
            ];
            super::segments(c, cx, right, mid, seg_w, &items, Setting::MirrorBg(mode), a, hits);
            if mode == BLUR {
                // how frosted: a light blur .. thick milky glass
                let t = tr("Frost", "Độ mờ");
                let sw = 120.0;
                let tw = c.text_width(t, 11.0);
                // label, slider, then the percent (click it to type one)
                let nw = 36.0;
                let (bw, my) = (tw + sw + nw + 42.0, mid + 34.0);
                c.rrect(right - bw, my - 14.0, bw, 28.0, 14.0, BLACK, a * 0.5);
                c.text(t, right - bw + 14.0, my, 11.0, 0.0, 0.5, WHITE, a * 0.85);
                let frost = crate::camera_bg::frost();
                super::slider(c, cx, right - sw - nw - 14.0, my, sw, frost, Hit::MirrorFrost, a, hits);
                super::num_field(c, cx, super::N_FROST, &super::pct(frost), (right - 12.0, my), 1.0, 11.0, 0.8, a, hits);
            }
            if mode == PICTURE {
                let t = tr("Change", "Đổi ảnh");
                let bw = c.text_width(t, 11.0) + 22.0;
                let bx = right - seg_w * 3.0 - 10.0 - bw;
                c.rrect(bx - 3.0, mid - 14.0, bw + 6.0, 28.0, 14.0, BLACK, a * 0.5);
                super::button_small(c, cx, t, bx, mid - 10.0, bw, Hit::Set(Setting::MirrorPick), a, hits);
                let t = tr("Remove picture", "Xoá ảnh");
                let bw = c.text_width(t, 11.0) + 22.0;
                let (bx, my) = (right - bw, mid + 34.0);
                c.rrect(bx - 3.0, my - 14.0, bw + 6.0, 28.0, 14.0, BLACK, a * 0.5);
                super::button_small(c, cx, t, bx, my - 10.0, bw, Hit::Set(Setting::MirrorForget), a, hits);
            }
            // the virtual camera (Windows 11): this picture as a webcam for calls
            let vc = crate::vcam::enabled();
            if crate::vcam::supported() {
                let t = tr("Virtual camera", "Camera ảo");
                let pw = c.text_width(t, 11.0) + 66.0;
                let px = x + 12.0;
                let mid = y + 56.;
                c.rrect(px, mid - 14.0, pw, 28.0, 14.0, BLACK, a * 0.7);
                hits.add(px, mid - 14.0, pw, 28.0, Hit::Set(Setting::VCam));
                c.text(t, px + 12.0, mid, 11.0, 0.0, 0.5, WHITE, a * 0.85);
                super::switch(c, cx, px + pw - 6.0, mid, vc, Setting::VCam, a, hits);
            }
            use crate::vcam::Status;
            let t = match crate::vcam::status() {
                Status::Busy => tr("Waiting for Windows to allow it…", "Đang chờ Windows cho phép…"),
                Status::Failed => tr("Windows didn't allow the virtual camera", "Windows không cho phép camera ảo"),
                Status::Idle if crate::camera::sharing() => tr("Sharing with mig Camera", "Đang chia sẻ qua mig Camera"),
                Status::Idle => tr("Preview · closes when you leave", "Xem trước · tự tắt khi rời Gương"),
            };
            if vc {
                let label = if crate::camera::sharing() { tr("Stop sharing", "Dừng chia sẻ") } else { tr("Share video", "Chia sẻ hình") };
                button(c, cx, label, x+w-122., y+h-72., 110., 30., Hit::CamShare, true, a, hits);
            }
            let tw = c.text_width(t, 10.0) + 18.0;
            c.rrect(x + w / 2.0 - tw / 2.0, y + h - 28.0, tw, 20.0, 10.0, BLACK, a * 0.55);
            c.text(t, x + w / 2.0, y + h - 18.0, 10.0, 0.5, 0.5, WHITE, a * 0.85);
        }
        Some(View::NoCamera) => {
            empty_state(c, IC_CAMERA, tr("No camera found", "Không thấy camera"), tr("Plug one in, then come back here", "Cắm camera rồi mở lại trang này"), (x + w / 2.0, y + h / 2.0 - 20.0, w), a);
        }
        Some(View::Failed) => {
            empty_state(
                c,
                IC_CAMERA,
                tr("The camera did not open", "Không mở được camera"),
                tr("Another app may hold it, or Windows blocks it", "Có app khác đang dùng, hoặc Windows đang chặn"),
                (x + w / 2.0, y + h / 2.0 - 30.0, w),
                a,
            );
            let t = tr("Camera privacy settings", "Mở quyền camera của Windows");
            let bw = c.text_width(t, 11.0) + 30.0;
            button(c, cx, t, x + w / 2.0 - bw / 2.0, y + h / 2.0 + 30.0, bw, 30.0, Hit::CamPrivacy, false, a, hits);
        }
        Some(View::Starting) => {
            ic(c, IC_CAMERA, "", x + w / 2.0, y + h / 2.0 - 8.0, 22.0, WHITE, a * 0.4);
            c.text(tr("Opening the camera…", "Đang mở camera…"), x + w / 2.0, y + h / 2.0 + 18.0, 12.0, 0.5, 0.5, WHITE, a * 0.5);
        }
    }
    c.rrect(x+12., y+h-72., 110., 30., 15., [175, 36, 44], a);
    button(c, cx, tr("Camera off", "Tắt camera"), x+12., y+h-72., 110., 30., Hit::CamStop, false, a, hits);
}
