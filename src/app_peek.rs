//! The preview sheet: opening, zooming, panning and its tools.

use super::*;

impl App {
    /// The preview sheet goes away.
    pub(super) fn close_peek(&mut self) {
        self.sheet = None;
        self.peek_rx = None;
        self.peek_src = None;
        self.peek_scroll = 0.0;
        self.peek_stack.clear();
        self.peek_qr = None;
        self.peek_fixed = None;
        self.peek_zoom = 1.0;
        self.peek_anchor = None;
        self.peek_drag = None;
        self.dirty = true;
    }

    /// The quick changes offered for the clip in the sheet (none once a file from it is open).
    pub(super) fn peek_tools(&self) -> Vec<u8> {
        use panel::*;
        let Some(PeekSrc::Clip(it)) = &self.peek_src else { return Vec::new() };
        if !self.peek_stack.is_empty() || it.files || self.peek_fixed.as_ref() == Some(&it.text) {
            return Vec::new();
        }
        if it.image.is_some() {
            return vec![TOOL_OCR, TOOL_SHARPEN];
        }
        let t = &it.text;
        let mut v = Vec::new();
        if !it.rich.is_empty() {
            v.push(TOOL_PLAIN);
        }
        if t.chars().any(char::is_lowercase) {
            v.push(TOOL_UPPER);
        }
        if t.chars().any(char::is_uppercase) {
            v.push(TOOL_LOWER);
        }
        if t.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) {
            v.push(TOOL_NO_ACCENTS);
        }
        if t.trim().lines().count() > 1 {
            v.push(TOOL_JOIN);
        }
        if t.len() <= 1500 {
            v.push(TOOL_QR);
        }
        v
    }

    /// Do a quick change: the new text goes on the clipboard as plain text, or the QR shows,
    /// or the picture's text is read.
    pub(super) fn peek_tool(&mut self, t: u8) {
        use panel::*;
        let Some(PeekSrc::Clip(it)) = self.peek_src.clone() else { return };
        if t == TOOL_QR {
            self.peek_qr = if self.peek_qr.is_some() { None } else { Some(remote::qr(it.text.trim())) };
            return;
        }
        if t == TOOL_SHARPEN {
            if let Some(img) = it.image.clone() {
                // a big screenshot takes a moment: off the UI thread, the clipboard written back here
                std::thread::spawn(move || {
                    let done = clip::dib_rgba(&img.dib).map(|(w, h, rgba)| (w, h, clip::sharpen(w, h, &rgba)));
                    events::emit(Event::Sharpened(done));
                });
                self.show(Act::Info { icon: '\u{E91B}', label: tr("Sharpen", "Làm nét").into(), state: tr("Working…", "Đang làm…").into(), on: true });
            }
            self.close_peek();
            self.open = false;
            return;
        }
        if t == TOOL_OCR {
            if let Some((w, h, px)) = it.image.as_ref().and_then(|img| clip::dib_rgba(&img.dib)) {
                ocr::start_image(w, h, px);
                self.show(Act::Info { icon: '\u{E8C8}', label: tr("Copy text", "Copy chữ").into(), state: tr("Reading…", "Đang đọc chữ…").into(), on: true });
            }
            self.close_peek();
            self.open = false;
            return;
        }
        let text = match t {
            TOOL_UPPER => it.text.to_uppercase(),
            TOOL_LOWER => it.text.to_lowercase(),
            TOOL_NO_ACCENTS => no_accents(&it.text),
            TOOL_JOIN => join_lines(&it.text),
            _ => it.text.clone(),
        };
        if clip::write_text(self.hwnd, &text) {
            let first: String = text.lines().next().unwrap_or_default().chars().take(40).collect();
            self.show(Act::Info { icon: '\u{E8C8}', label: tr("Copied", "Đã copy").into(), state: first, on: true });
        }
        self.close_peek();
        self.open = false;
    }

    /// Open a sheet on top of the one shown (Back returns to it).
    pub(super) fn peek_push(&mut self, rx: Receiver<peek::Peek>) {
        if let Some(cur) = self.sheet.take() {
            self.peek_stack.push((cur, self.peek_scroll));
        }
        self.peek_rx = Some(rx);
        self.peek_scroll = 0.0;
        self.peek_zoom = 1.0;
        self.peek_anchor = None;
        self.peek_pan = (0.5, 0.5);
    }

    /// Zoom the image in the sheet by `k` keeping the point under `m` where it is.
    pub(super) fn peek_zoom_at(&mut self, k: f32, m: (f32, f32)) {
        let [bx, by, bw, bh, dw0, dh0] = self.peek_geom.get();
        if dw0 <= 0.0 {
            return;
        }
        let z0 = self.peek_zoom_shown;
        let z1 = (self.peek_zoom * k).clamp(1.0, 8.0);
        let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
        // the image point under the pointer (as it shows now, mid-glide too) stays under it
        let u = self.peek_pan_shown.0 + (m.0 - cx) / (dw0 * z0);
        let v = self.peek_pan_shown.1 + (m.1 - cy) / (dh0 * z0);
        self.peek_zoom = z1;
        self.peek_pan = (u - (m.0 - cx) / (dw0 * z1), v - (m.1 - cy) / (dh0 * z1));
        self.peek_clamp_pan();
        self.peek_anchor = Some((m, (u, v)));
        self.dirty = true;
    }

    /// Moves the shown zoom toward `peek_zoom` (evenly in scale, so each notch feels the same),
    /// the pan following from the anchor; true while it moves. Without a glide (a drag, a new
    /// sheet) the shown values are the targets.
    pub(super) fn step_peek_zoom(&mut self, dt: f32) -> bool {
        let Some((m, (u, v))) = self.peek_anchor else {
            if (self.peek_zoom_shown, self.peek_pan_shown) != (self.peek_zoom, self.peek_pan) {
                self.peek_zoom_shown = self.peek_zoom;
                self.peek_pan_shown = self.peek_pan;
                self.dirty = true;
            }
            return false;
        };
        let [bx, by, bw, bh, dw0, dh0] = self.peek_geom.get();
        let (lz, lt) = (self.peek_zoom_shown.ln(), self.peek_zoom.ln());
        let done = (lt - lz).abs() < 0.002 || dw0 <= 0.0;
        let z = if done { self.peek_zoom } else { (lz + (lt - lz) * (1.0 - (-dt / 0.06).exp())).exp() };
        self.peek_zoom_shown = z;
        self.peek_pan_shown = if done {
            self.peek_pan
        } else {
            let (cx, cy) = (bx + bw / 2.0, by + bh / 2.0);
            let (dw, dh) = (dw0 * z, dh0 * z);
            let fit = |p: f32, d: f32, b: f32| if d <= b { 0.5 } else { p.clamp(b / 2.0 / d, 1.0 - b / 2.0 / d) };
            (fit(u - (m.0 - cx) / dw, dw, bw), fit(v - (m.1 - cy) / dh, dh, bh))
        };
        if done {
            self.peek_anchor = None;
        }
        self.dirty = true;
        !done
    }

    /// Keep the zoomed image covering the body (centered on a side that fits).
    pub(super) fn peek_clamp_pan(&mut self) {
        let [_, _, bw, bh, dw0, dh0] = self.peek_geom.get();
        let (dw, dh) = (dw0 * self.peek_zoom, dh0 * self.peek_zoom);
        let fit = |p: f32, d: f32, b: f32| if d <= b { 0.5 } else { p.clamp(b / 2.0 / d, 1.0 - b / 2.0 / d) };
        self.peek_pan = (fit(self.peek_pan.0, dw, bw), fit(self.peek_pan.1, dh, bh));
    }

    /// A QR code of `text`, on the preview sheet (as a copied text shows).
    pub(super) fn qr_sheet(&mut self, text: &str) {
        if text.len() > 1500 {
            self.show(Act::Info { icon: '\u{ED14}', label: tr("QR code", "Mã QR").into(), state: tr("The text is too long", "Chữ dài quá").into(), on: false });
            return;
        }
        let it = clip::Item { text: text.to_string(), image: None, pinned: false, rich: Vec::new(), files: false };
        self.peek_qr = Some(remote::qr(text));
        self.sheet = Some(peek::clip(&it));
        self.peek_rx = None;
        self.peek_src = Some(PeekSrc::Clip(it));
        self.peek_scroll = 0.0;
    }
}
