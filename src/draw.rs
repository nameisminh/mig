//! Tiny CPU canvas: tiny-skia for shapes, ab_glyph for text. Coordinates are logical
//! (DPI-independent); everything is scaled to physical pixels internally.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, SpreadMode, Stroke, Transform};

pub type Rgb = [u8; 3];
pub const WHITE: Rgb = [255, 255, 255];
pub const BLACK: Rgb = [0, 0, 0];

pub struct Canvas {
    pub pm: Pixmap,
    pub scale: f32,
    font: FontVec,
    icons: Option<FontVec>,
    /// for characters the main font lacks (symbols, emoji), loaded on first use
    fallback: [std::cell::OnceCell<Option<FontVec>>; 2],
    /// measured text widths: (text, px bits) -> width
    widths: std::cell::RefCell<std::collections::HashMap<(String, u32), f32>>,
}

/// Segoe UI Symbol, then Segoe UI Emoji.
const FALLBACK: [&str; 2] = ["seguisym.ttf", "seguiemj.ttf"];

impl Canvas {
    pub fn new(w: f32, h: f32, scale: f32) -> Self {
        let pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("pixmap");
        let bytes = std::fs::read("C:/Windows/Fonts/segoeui.ttf")
            .or_else(|_| std::fs::read("C:/Windows/Fonts/arial.ttf"))
            .expect("font");
        let font = FontVec::try_from_vec(bytes).expect("font parse");
        let icons = std::fs::read("C:/Windows/Fonts/SegoeIcons.ttf")
            .or_else(|_| std::fs::read("C:/Windows/Fonts/segmdl2.ttf"))
            .ok()
            .and_then(|b| FontVec::try_from_vec(b).ok());
        Self { pm, scale, font, icons, fallback: Default::default(), widths: Default::default() }
    }

    /// New pixel size after a DPI / display change (keeps the loaded font).
    pub fn resize(&mut self, w: f32, h: f32, scale: f32) {
        self.scale = scale;
        self.pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("pixmap");
    }

    pub fn clear(&mut self) {
        self.pm.fill(Color::TRANSPARENT);
    }

    pub fn fill(&mut self, path: Option<Path>, c: Rgb, a: f32) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// Paint whose color runs from (c0, a0) at y0 to (c1, a1) at y1, flat beyond.
    fn vgrad(y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) -> Option<Paint<'static>> {
        let col = |c: Rgb, a: f32| Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        let shader = LinearGradient::new(
            Point::from_xy(0.0, y0),
            Point::from_xy(0.0, y1.max(y0 + 0.5)),
            vec![GradientStop::new(0.0, col(c0, a0)), GradientStop::new(1.0, col(c1, a1))],
            SpreadMode::Pad,
            Transform::identity(),
        )?;
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        Some(paint)
    }

    /// Turn light, colorless pixels in a rect dark (for content on a light taskbar), keeping
    /// colored ones (green bars, app badges) as they are.
    pub fn invert_grays(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let s = self.scale;
        let (x0, y0) = (((x * s) as i32).clamp(0, pw), ((y * s) as i32).clamp(0, ph));
        let (x1, y1) = ((((x + w) * s).ceil() as i32).clamp(0, pw), (((y + h) * s).ceil() as i32).clamp(0, ph));
        let data = self.pm.data_mut();
        for yy in y0..y1 {
            for xx in x0..x1 {
                let i = ((yy * pw + xx) * 4) as usize;
                let a = data[i + 3] as u32;
                if a < 3 {
                    continue;
                }
                // premultiplied: un-premultiply to judge the color
                let (r, g, b) = (data[i] as u32 * 255 / a, data[i + 1] as u32 * 255 / a, data[i + 2] as u32 * 255 / a);
                let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
                if mx - mn < 70 && mx > 110 {
                    for k in 0..3 {
                        let v = data[i + k] as u32 * 255 / a;
                        data[i + k] = ((255 - v.min(255)) * a / 255) as u8;
                    }
                }
            }
        }
    }

    /// Draw a square premultiplied RGBA image (`side` px) into a rounded rect.
    pub fn image(&mut self, px: &[u8], side: u32, x: f32, y: f32, w: f32, h: f32, r: f32, a: f32) {
        let Some(size) = tiny_skia::IntSize::from_wh(side, side) else { return };
        let Some(img) = Pixmap::from_vec(px.to_vec(), size) else { return };
        let Some(path) = rrect_path(x, y, w, h, r) else { return };
        let k = (w / side as f32, h / side as f32);
        let shader = tiny_skia::Pattern::new(
            img.as_ref(),
            SpreadMode::Pad,
            tiny_skia::FilterQuality::Bicubic,
            a.clamp(0.0, 1.0),
            Transform::from_row(k.0, 0.0, 0.0, k.1, x, y),
        );
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// Fill `path` with a vertical gradient (see `vgrad`).
    pub fn fill_vgrad(&mut self, path: Option<Path>, y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) {
        let (Some(path), Some(paint)) = (path, Self::vgrad(y0, c0, a0, y1, c1, a1)) else { return };
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// A rectangle filled with a vertical gradient.
    pub fn rect_vgrad(&mut self, x: f32, y: f32, w: f32, h: f32, c0: Rgb, a0: f32, c1: Rgb, a1: f32) {
        let p = tiny_skia::Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect);
        self.fill_vgrad(p, y, c0, a0, y + h, c1, a1);
    }

    /// Stroke `path` with a vertical gradient (see `vgrad`).
    pub fn stroke_vgrad(&mut self, path: Option<Path>, width: f32, y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) {
        let (Some(path), Some(paint)) = (path, Self::vgrad(y0, c0, a0, y1, c1, a1)) else { return };
        let t = Transform::from_scale(self.scale, self.scale);
        let stroke = Stroke { width, ..Default::default() };
        self.pm.stroke_path(&path, &paint, &stroke, t, None);
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
        self.fill(rrect_path(x, y, w, h, r), c, a);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        self.fill(PathBuilder::from_circle(cx, cy, r), c, a);
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32) {
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].0, pts[0].1);
        for p in &pts[1..] {
            pb.line_to(p.0, p.1);
        }
        pb.close();
        self.fill(pb.finish(), c, a);
    }

    /// The font (0 = main, 1.. = fallback) and glyph for `ch`; None for invisible joiners
    /// and emoji variation selectors.
    fn glyph(&self, ch: char) -> Option<(usize, ab_glyph::GlyphId)> {
        if matches!(ch, '\u{200D}' | '\u{FE00}'..='\u{FE0F}') {
            return None;
        }
        let id = self.font.glyph_id(ch);
        if id.0 != 0 || ch.is_whitespace() {
            return Some((0, id));
        }
        for i in 0..FALLBACK.len() {
            if let Some(f) = self.fallback_font(i) {
                let id = f.glyph_id(ch);
                if id.0 != 0 {
                    return Some((i + 1, id));
                }
            }
        }
        Some((0, id))
    }

    /// Fallback font `i`, read from disk the first time a character needs it (Segoe UI Emoji
    /// alone is ~10 MB, so most sessions never load it).
    fn fallback_font(&self, i: usize) -> Option<&FontVec> {
        self.fallback[i]
            .get_or_init(|| {
                std::fs::read(format!("C:/Windows/Fonts/{}", FALLBACK[i])).ok().and_then(|b| FontVec::try_from_vec(b).ok())
            })
            .as_ref()
    }

    fn font_at(&self, i: usize) -> &FontVec {
        if i == 0 { &self.font } else { self.fallback_font(i - 1).unwrap_or(&self.font) }
    }

    /// Glyphs of `s` laid out from pen 0 at pixel size `px`: (font, glyph, x) and the total width.
    fn layout(&self, s: &str, px: f32) -> (Vec<(usize, ab_glyph::GlyphId, f32)>, f32) {
        let scale = PxScale::from(px);
        let mut out = Vec::new();
        let mut pen = 0.0;
        let mut prev: Option<(usize, ab_glyph::GlyphId)> = None;
        for ch in s.chars() {
            let Some((fi, id)) = self.glyph(ch) else { continue };
            let sf = self.font_at(fi).as_scaled(scale);
            if let Some((pf, p)) = prev {
                if pf == fi {
                    pen += sf.kern(p, id);
                }
            }
            out.push((fi, id, pen));
            pen += sf.h_advance(id);
            prev = Some((fi, id));
        }
        (out, pen)
    }

    /// Width of `s` at `px` (logical). Remembered: the same lines are measured every frame.
    pub fn text_width(&self, s: &str, px: f32) -> f32 {
        let key = (s.to_string(), px.to_bits());
        if let Some(w) = self.widths.borrow().get(&key) {
            return *w;
        }
        let w = self.layout(s, px).1;
        let mut cache = self.widths.borrow_mut();
        if cache.len() > 2048 {
            cache.clear();
        }
        cache.insert(key, w);
        w
    }

    /// Shorten `s` with "…" so it fits in `max_w` (binary search on the length).
    pub fn fit(&self, s: &str, px: f32, max_w: f32) -> String {
        if self.text_width(s, px) <= max_w {
            return s.to_string();
        }
        let cut: Vec<usize> = s.char_indices().map(|(i, _)| i).collect();
        let cand = |n: usize| format!("{}…", s[..cut.get(n).copied().unwrap_or(s.len())].trim_end());
        // the longest prefix (in chars) that still fits with the ellipsis
        let (mut lo, mut hi) = (0usize, cut.len());
        while lo < hi {
            let mid = (lo + hi + 1) / 2;
            if self.text_width(&cand(mid), px) <= max_w { lo = mid } else { hi = mid - 1 }
        }
        cand(lo)
    }

    /// Draw text. `ha`: 0 = left, 0.5 = center, 1 = right of `x`.
    /// `va`: 0 = `y` is the top of the line, 0.5 = `y` is its vertical center.
    pub fn text(&mut self, s: &str, x: f32, y: f32, px: f32, ha: f32, va: f32, c: Rgb, a: f32) {
        if a <= 0.01 {
            return;
        }
        let scale = self.scale;
        let ppx = px * scale;
        let sf = self.font.as_scaled(PxScale::from(ppx));
        let line_h = sf.ascent() - sf.descent();
        let baseline = y * scale - line_h * va + sf.ascent();
        let (laid, width) = self.layout(s, ppx);
        let x0 = x * scale - width * ha;
        for fi in 0..=FALLBACK.len() {
            let glyphs: Vec<_> = laid
                .iter()
                .filter(|g| g.0 == fi)
                .map(|&(_, id, gx)| id.with_scale_and_position(ppx, point(x0 + gx, baseline)))
                .collect();
            if !glyphs.is_empty() {
                let font = if fi == 0 { &self.font } else { self.fallback[fi - 1].get().and_then(|f| f.as_ref()).unwrap_or(&self.font) };
                blit(&mut self.pm, font, glyphs, c, a);
            }
        }
    }

    /// Draw one glyph of the Segoe icon font centered on (cx, cy). Returns false if unavailable.
    pub fn icon(&mut self, code: char, cx: f32, cy: f32, px: f32, c: Rgb, a: f32) -> bool {
        let Some(font) = &self.icons else { return false };
        if a <= 0.01 {
            return true;
        }
        let ppx = px * self.scale;
        let sf = font.as_scaled(PxScale::from(ppx));
        let id = sf.glyph_id(code);
        if id.0 == 0 {
            return false;
        }
        // horizontal: center the advance box; vertical: center the ink box
        let x = cx * self.scale - sf.h_advance(id) / 2.0;
        let probe = id.with_scale_and_position(ppx, point(0.0, 0.0));
        let Some(og) = font.outline_glyph(probe) else { return true };
        // vertical: center the actual ink box (icon fonts have odd ascent metrics)
        let b = og.px_bounds();
        let dy = cy * self.scale - (b.min.y + b.max.y) / 2.0;
        let g = id.with_scale_and_position(ppx, point(x, dy));
        blit(&mut self.pm, font, vec![g], c, a);
        true
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, w, h) {
            self.fill(Some(PathBuilder::from_rect(r)), c, a);
        }
    }
}

fn blit(pm: &mut Pixmap, font: &FontVec, glyphs: Vec<ab_glyph::Glyph>, c: Rgb, a: f32) {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for g in glyphs {
        let Some(og) = font.outline_glyph(g) else { continue };
        let b = og.px_bounds();
        og.draw(|gx, gy, cov| {
            let px = b.min.x as i32 + gx as i32;
            let py = b.min.y as i32 + gy as i32;
            if px < 0 || py < 0 || px >= w || py >= h {
                return;
            }
            let k = cov.min(1.0) * a;
            let i = ((py * w + px) * 4) as usize;
            // premultiplied "source over"
            for ch in 0..3 {
                data[i + ch] = (c[ch] as f32 * k + data[i + ch] as f32 * (1.0 - k)) as u8;
            }
            data[i + 3] = (255.0 * k + data[i + 3] as f32 * (1.0 - k)) as u8;
        });
    }
}

pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    const K: f32 = 0.552_284_8; // circle bezier constant
    let k = r * K;
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// Tray icon: a black pill with a white rim (visible on light and dark taskbars).
/// Returns straight-alpha BGRA rows, top-down.
/// The mig icon at `size` px: a dark indigo tile holding a black island with two glowing eyes.
/// One drawing for the tray icon, the exe icon and the installer.
pub fn app_icon(size: u32) -> Pixmap {
    let s = size as f32;
    let mut pm = Pixmap::new(size, size).expect("icon");
    let mut paint = Paint::default();
    paint.anti_alias = true;
    // the tile, lighter at the top
    let tile = s * 0.04;
    if let Some(p) = rrect_path(tile, tile, s - 2.0 * tile, s - 2.0 * tile, s * 0.24) {
        paint.shader = LinearGradient::new(
            Point::from_xy(0.0, 0.0),
            Point::from_xy(0.0, s),
            vec![
                GradientStop::new(0.0, Color::from_rgba8(58, 66, 112, 255)),
                GradientStop::new(1.0, Color::from_rgba8(16, 18, 34, 255)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(tiny_skia::Shader::SolidColor(Color::from_rgba8(30, 34, 60, 255)));
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
    paint.shader = tiny_skia::Shader::SolidColor(Color::BLACK);
    // the island
    let (w, h) = (s * 0.74, s * 0.36);
    let (x, y) = ((s - w) / 2.0, (s - h) / 2.0);
    if let Some(p) = rrect_path(x, y, w, h, h / 2.0) {
        pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
    }
    // the eyes: a soft glow, then the capsules
    let (ew, eh) = ((s * 0.085).max(1.6), (s * 0.17).max(3.0));
    for side in [-1.0f32, 1.0] {
        let cx = s / 2.0 + side * s * 0.12;
        if size >= 32 {
            paint.set_color_rgba8(150, 200, 255, 70);
            let mut pb = PathBuilder::new();
            pb.push_circle(cx, s / 2.0, eh * 0.75);
            if let Some(p) = pb.finish() {
                pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
        paint.set_color_rgba8(214, 234, 255, 255);
        if let Some(p) = rrect_path(cx - ew / 2.0, s / 2.0 - eh / 2.0, ew, eh, ew / 2.0) {
            pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
    pm
}

/// The icon as a Windows .ico file (PNG images, 16 to 256 px).
pub fn app_icon_ico() -> Vec<u8> {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128, 256];
    let pngs: Vec<Vec<u8>> = sizes.iter().map(|&s| app_icon(s).encode_png().unwrap_or_default()).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (s, png) in sizes.iter().zip(&pngs) {
        let d = if *s >= 256 { 0 } else { *s as u8 };
        out.extend_from_slice(&[d, d, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }
    for png in &pngs {
        out.extend_from_slice(png);
    }
    out
}

pub fn tray_icon_bgra(size: u32) -> Vec<u8> {
    let pm = app_icon(size);
    pm.pixels()
        .iter()
        .flat_map(|px| {
            let c = px.demultiply();
            [c.blue(), c.green(), c.red(), c.alpha()]
        })
        .collect()
}

/// A panel standing on a surface at `jy`: rounded top corners `r`, concave corners `f` where
/// its sides meet the surface, then the surface strip down to `bottom`. With `closed` false,
/// only the outline from one foot over the top to the other (for a rim).
pub fn standing_path(x: f32, y: f32, w: f32, jy: f32, bottom: f32, r: f32, f: f32, closed: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    if closed {
        pb.move_to(x - f, bottom);
        pb.line_to(x - f, jy);
        pb.quad_to(x, jy, x, jy - f);
    } else {
        pb.move_to(x, jy - f);
    }
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, jy - f);
    if closed {
        pb.quad_to(x + w, jy, x + w + f, jy);
        pb.line_to(x + w + f, bottom);
        pb.close();
    }
    pb.finish()
}

/// A notch hanging from the screen's top edge at `top`: concave corners `f` where its sides
/// meet the edge, rounded bottom corners `r`.
pub fn hanging_path(x: f32, top: f32, w: f32, bottom: f32, r: f32, f: f32) -> Option<Path> {
    let r = r.min((bottom - top) / 2.0).max(0.0);
    let mut pb = PathBuilder::new();
    pb.move_to(x - f, top);
    pb.quad_to(x, top, x, top + f);
    pb.line_to(x, bottom - r);
    pb.quad_to(x, bottom, x + r, bottom);
    pb.line_to(x + w - r, bottom);
    pb.quad_to(x + w, bottom, x + w, bottom - r);
    pb.line_to(x + w, top + f);
    pb.quad_to(x + w, top, x + w + f, top);
    pb.close();
    pb.finish()
}
