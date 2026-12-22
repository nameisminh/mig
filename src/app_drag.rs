//! Files dragged over the island, and the converter they can open.

use super::*;

impl App {
    /// Files dragged over the island (shelf::DRAG_*). Closed, it opens into drop targets (keep on
    /// the shelf, send to the phone, convert) and the one under the pointer lights up; dropped
    /// there, that is done and the island folds back, without the panel opening. Open, the shelf
    /// tab takes them as before.
    pub(super) fn on_drag(&mut self, what: usize) {
        self.dirty = true;
        match what {
            shelf::DRAG_IN if self.open => {
                self.tab = panel::T_SHELF;
            }
            shelf::DRAG_IN => {
                // (only folders: nothing to take)
                let Some((files, _)) = shelf::dragging().filter(|(f, _)| !f.is_empty()) else { return };
                if let Some(d) = &mut self.drag {
                    // back in after passing between mig's windows: the same drag
                    d.left_at = None;
                } else {
                    let zones = drop_zones(&files);
                    self.drag = Some(DragUi { glow: vec![0.0; zones.len()], zones, files, hot: None, since: Instant::now(), left_at: None });
                }
                self.user_hidden = false;
                self.drag_hot();
            }
            shelf::DRAG_MOVE => self.drag_hot(),
            shelf::DRAG_OUT => {
                if let Some(d) = &mut self.drag {
                    d.left_at = Some(Instant::now());
                }
            }
            _ => {
                let (files, at) = shelf::take_drop();
                let drag = self.drag.take();
                if files.is_empty() {
                    return;
                }
                if drag.is_none() || self.open {
                    let (ox,oy) = self.origin();
                    let pos = ((at.0-ox) as f32 / self.canvas.scale, (at.1-oy) as f32 / self.canvas.scale);
                    if self.open && matches!(self.hits.at(pos).map(|r| r.hit),
                        Some(Hit::Tab(panel::T_PHONE) | Hit::ShelfToPhone | Hit::Tool(11))) {
                        self.send_to_phone(files);
                        return;
                    }
                    // the open panel: on the shelf, and pictures / media go to the converter
                    for f in files.iter().rev() {
                        shelf::add(f.clone());
                    }
                    self.open = true;
                    self.tab = panel::T_SHELF;
                    self.act = None;
                    if drop_zones(&files).contains(&DROP_CONVERT) {
                        self.open_converter(files);
                    }
                    return;
                }
                let zones = drag.map(|d| d.zones).unwrap_or_default();
                let zone = self.drop_zone_at(at, &zones).unwrap_or(DROP_SHELF);
                self.act = None;
                let n = files.len();
                match zone {
                    DROP_ZIP => actions::zip(files),
                    DROP_PHONE => self.send_to_phone(files),
                    DROP_CONVERT => {
                        for f in files.iter().rev() {
                            shelf::add(f.clone());
                        }
                        self.open_converter(files);
                    }
                    _ => {
                        for f in files.iter().rev() {
                            shelf::add(f.clone());
                        }
                        self.show(Act::Info {
                            icon: '\u{E8B7}',
                            label: tr("On the shelf", "Đã cất vào Kệ file").into(),
                            state: format!("{n} {}", tr(if n == 1 { "file" } else { "files" }, "tệp")),
                            on: true,
                        });
                    }
                }
            }
        }
    }

    /// The island's drop target under a screen point, if any.
    pub(super) fn drop_zone_at(&self, (px, py): (i32, i32), zones: &[u8]) -> Option<u8> {
        let (ox, oy) = self.origin();
        let s = self.canvas.scale;
        let (lx, ly) = ((px - ox) as f32 / s, (py - oy) as f32 / s);
        let rect = if self.lay_to.2 > 0.0 { self.lay_to } else { self.shape() };
        drop_tiles(rect, zones.len())
            .iter()
            .position(|&(x, y, w, h)| lx >= x - 4.0 && lx <= x + w + 4.0 && ly >= y - 4.0 && ly <= y + h + 4.0)
            .map(|i| zones[i])
    }

    /// Which target the pointer is over now.
    pub(super) fn drag_hot(&mut self) {
        let Some(at) = shelf::dragging().map(|d| d.1) else { return };
        let zones = self.drag.as_ref().map(|d| d.zones.clone()).unwrap_or_default();
        let hot = self.drop_zone_at(at, &zones).and_then(|z| zones.iter().position(|&q| q == z));
        if let Some(d) = &mut self.drag {
            d.hot = hot;
        }
    }

    /// Each frame of a drag: the lit target eases in, the others out, and the card follows; a
    /// drag gone for good folds the island back.
    pub(super) fn step_drag(&mut self, dt: f32) {
        let Some(d) = &mut self.drag else { return };
        if self.open || d.left_at.is_some_and(|t| t.elapsed() > Duration::from_millis(250)) {
            self.drag = None;
            if matches!(self.act, Some((Act::Drop { .. }, _))) {
                self.act = None;
            }
            self.dirty = true;
            return;
        }
        // nothing under the pointer: the shelf, where a drop goes then, glows a little
        let k = 1.0 - (-dt * 14.0).exp();
        for (i, g) in d.glow.iter_mut().enumerate() {
            let to = match d.hot {
                Some(h) if h == i => 1.0,
                None if i == 0 => 0.35,
                _ => 0.0,
            };
            *g += (to - *g) * k;
        }
        let first = d.files.first().and_then(|f| std::path::Path::new(f).file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let act = Act::Drop {
            n: d.files.len(),
            first,
            zones: d.zones.iter().copied().zip(d.glow.iter().copied()).collect(),
            t: d.since.elapsed().as_secs_f32(),
        };
        self.act = Some((act, Instant::now() + Duration::from_secs(120)));
        self.dirty = true;
    }

    /// Open the converter sheet on these files, on the shelf tab; files already waiting join them
    /// (Explorer sends each of several chosen files on its own).
    pub(super) fn open_converter(&mut self, files: Vec<String>) {
        // one kind at a time: the images if there are any, else the video / music
        let files: Vec<String> = if files.iter().any(|f| convert::is_image(f)) {
            files.into_iter().filter(|f| convert::is_image(f)).collect()
        } else if files.iter().any(|f| convert::is_media(f)) {
            files.into_iter().filter(|f| convert::is_media(f)).collect()
        } else {
            files.into_iter().filter(|f| convert::is_pdf(f)).collect()
        };
        if files.is_empty() {
            return;
        }
        self.user_hidden = false;
        self.open = true;
        self.act = None;
        self.tab = panel::T_SHELF;
        self.dirty = true;
        match &mut self.conv {
            Some((ConvSrc::Files(have), _)) => {
                for f in files {
                    if !have.contains(&f) {
                        have.push(f);
                    }
                }
            }
            _ => self.conv = Some((ConvSrc::Files(files), convert::Opts::load())),
        }
    }
}
