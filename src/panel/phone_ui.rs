//! The Phone tab.

use super::*;

pub(super) fn phone_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let Some(info) = &cx.phone else {
        let hint = tr(
            "Touchpad, keyboard, media keys, files both ways and the computer's clipboard. Same Wi-Fi, or anywhere over the internet.",
            "Bàn di chuột, gõ phím, nút nhạc, gửi file hai chiều và clipboard máy tính. Chung Wi-Fi, hoặc mọi nơi qua internet.",
        );
        empty_state(c, IC_PHONE, tr("Your phone as a remote", "Điện thoại làm remote"), hint, (x + w / 2.0, y + h / 2.0 - 36.0, w), a);
        button(c, cx, tr("Turn on", "Bật"), x + w / 2.0 - 70.0, y + h - 50.0, 140.0, 38.0, Hit::Phone, true, a, hits);
        return;
    };
    phone_on(c, cx, info, (x, y, w, h), a, hits);
}

// Snap the origin as well as each module to device pixels, with four clear modules on each edge.
pub(super) fn pairing_code(c: &mut Canvas, bits: &[bool], n: usize, x: f32, y: f32, side: f32, a: f32) {
    if n == 0 || side <= 0. { return; }
    let scale = c.scale;
    let cell = (side * scale / (n + 8) as f32).floor().max(1.);
    let offset = (side * scale - n as f32 * cell) / 2.;
    let left = (x * scale + offset).round();
    let top = (y * scale + offset).round();
    c.rrect(x, y, side, side, 8., QR_LIGHT, a);
    for (i, &dark) in bits.iter().enumerate() {
        if dark {
            let px = left + (i % n) as f32 * cell;
            let py = top + (i / n) as f32 * cell;
            c.rect(px / scale, py / scale, cell / scale, cell / scale, QR_DARK, a);
        }
    }
}

#[cfg(test)]
#[test]
pub(super) fn pairing_code_preview() {
    let Some(dir) = std::env::var_os("MIG_QR_TEST_DIR") else { return };
    let url = format!("{}/r/{}/?k={}&l=192.168.100.100:8765", crate::relay::SHARED, "a".repeat(24), "b".repeat(24));
    let (bits, n) = remote::qr(&url);
    assert!(n > 0);
    for scale in [1., 1.15, 1.25, 1.5, 1.75, 2.] {
        for side in [150., 268.] {
            let mut c = Canvas::new(side + 24., side + 24., scale);
            c.rect(0., 0., side + 24., side + 24., BLACK, 1.);
            pairing_code(&mut c, &bits, n, 11.37, 12.65, side, 1.);
            c.pm.save_png(std::path::Path::new(&dir).join(format!("qr-{side}-{scale}.png"))).unwrap();
        }
    }
}

pub(super) fn phone_on(c: &mut Canvas, cx: &Ctx, info: &remote::Info, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    if cx.phone_zoom {
        let side = (h - 26.).min(w).max(1.);
        let left = x + (w - side) / 2.;
        pairing_code(c, &info.qr, info.qr_size, left, y, side, a);
        let hint = if crate::relay::enabled() {
            tr("Scan with mig on 4G · Click to shrink", "Dùng mig quét qua 4G · Bấm để thu nhỏ")
        } else {
            tr("LAN only · Click to shrink", "Chỉ cùng mạng nội bộ · Bấm để thu nhỏ")
        };
        c.text(hint, x + w / 2., y + side + 13., 11.5, 0.5, 0.5, WHITE, a * 0.84);
        hits.add(x, y, w, h, Hit::PhoneZoom);
        return;
    }
    let card = 150.0;
    pairing_code(c, &info.qr, info.qr_size, x, y + 2., card, a);
    hits.add(x, y, card, card + 2., Hit::PhoneZoom);
    // beside the code: what to do, and whether a phone is there
    let tx = x + card + 16.0;
    let tw = w - card - 16.0;
    let title = c.fit(tr("Scan to connect", "Quét để kết nối"), 15.0, tw);
    c.text(&title, tx, y + 14.0, 15.0, 0.0, 0.5, WHITE, a);
    let how = c.fit(tr("Click QR to enlarge", "Bấm QR để phóng to"), 12.0, tw);
    hits.add(tx, y + 20., tw, 26., Hit::PhoneZoom);
    c.text(&how, tx, y + 33.0, 12.0, 0.0, 0.5, WHITE, a * 0.55);
    let (dot, txt) = if cx.clients > 0 {
        (GREEN, tr("Remote connected", "Đã kết nối điều khiển"))
    } else if crate::relay::online() {
        (GREEN, tr("Ready for files", "Sẵn sàng gửi nhận tệp"))
    } else if !info.lan.starts_with("127.") {
        (GREEN, tr("LAN ready", "Sẵn sàng trong mạng nội bộ"))
    } else {
        (MIC_ORANGE, tr("Waiting for network", "Đang chờ mạng"))
    };
    let (sy, sh) = (y + 52.0, 26.0);
    let status = if let Some(level) = remote::battery().filter(|_| cx.clients > 0) {
        format!("{} · {level}%", tr("Connected","Đã nối"))
    } else { txt.to_owned() };
    let txt = c.fit(&status, 12.0, tw - 30.0);
    let sw = c.text_width(&txt, 12.0) + 32.0;
    c.rrect(tx, sy, sw.min(tw), sh, sh / 2.0, WHITE, a * 0.07);
    c.circle(tx + 13.0, sy + sh / 2.0, 4.0, dot, a);
    c.text(&txt, tx + 23.0, sy + sh / 2.0, 12.0, 0.0, 0.5, WHITE, a * 0.9);
    // no Wi-Fi address found: only "Over the internet" can reach this computer
    let lan = if info.lan.starts_with("127.") { tr("No local address", "Chưa có địa chỉ mạng nội bộ") } else { info.lan.as_str() };
    let host = c.fit(lan, 11.0, tw);
    c.text(&host, tx, y + 92.0, 11.0, 0.0, 0.5, WHITE, a * 0.42);
    let _ = CAM_GREEN;
    let bw = (tw - 8.0) / 2.0;
    button(c, cx, tr("New code", "Mã mới"), tx, y + card - 34.0, bw, 34.0, Hit::PhoneKey, false, a, hits);
    button(c, cx, tr("Turn off", "Tắt"), tx + bw + 8.0, y + card - 34.0, bw, 34.0, Hit::Phone, false, a, hits);

    // two settings on one card
    let top = (y + card + 12.0).min(y + h - 2.0 * 44.0);
    phone_prefs(c, cx, (x, top, w), a, hits);
}

/// The phone's two settings on one card: over the internet, and asking before taking files.
pub(super) fn phone_prefs(c: &mut Canvas, cx: &Ctx, (x, top, w): (f32, f32, f32), a: f32, hits: &mut Hits) {
    let rh = 44.0;
    card_rows(c, x, top, w, &[rh, rh], a);
    // over the internet, through the shared relay (or your own)
    let (on, online) = (crate::relay::enabled(), crate::relay::online());
    let (state, scol) = match (on, online) {
        (false, _) => (tr("off · local network only", "tắt · chỉ dùng mạng nội bộ"), None),
        (true, _) if cx.phone.is_none() => (tr("Enable Phone remote first", "Bật điều khiển điện thoại trước"), Some(MIC_ORANGE)),
        (true, true) => (tr("Connected · 4G ready", "Đã kết nối · sẵn sàng cho 4G"), Some(GREEN)),
        (true, false) => (tr("Connecting to relay…", "Đang kết nối máy chủ…"), Some(MIC_ORANGE)),
    };
    let mid = top + rh / 2.0;
    row_hover(c, x, top, w, rh, cx.hv(Hit::PhoneRelay), a);
    c.text(tr("Over the internet", "Qua internet"), x + 14.0, mid - 8.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let mut sx = x + 14.0;
    if let Some(col) = scol {
        c.circle(sx + 3.0, mid + 9.0, 3.0, col, a);
        sx += 11.0;
    }
    let state = c.fit(state, 11.5, w - 90.0);
    c.text(&state, sx, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    toggle(c, cx, x + w - 12.0, mid, on, Hit::PhoneRelay, a, hits);
    hits.add(x, top, w - 60.0, rh, Hit::PhoneRelay);
    // files from the phone: ask first (like LocalSend), saved in Downloads\mig
    let mid = top + rh * 1.5;
    c.text(tr("Ask before receiving files", "Hỏi trước khi nhận file"), x + 14.0, mid - 8.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let note = c.fit(tr("saved in Downloads\\mig", "lưu vào Downloads\\mig"), 11.5, w - 90.0);
    c.text(&note, x + 14.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    hits.add(x,top+rh,w,rh,Hit::Set(Setting::PhoneAsk));
    switch(c, cx, x + w - 12.0, mid, crate::remote::ask_first(), Setting::PhoneAsk, a, hits);
}
