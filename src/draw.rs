//! Tiny CPU canvas: tiny-skia for shapes, ab_glyph for text. Coordinates are logical
//! (DPI-independent); everything is scaled to physical pixels internally.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont, point};
use tiny_skia::{Color, FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

pub type Rgb = [u8; 3];
pub const WHITE: Rgb = [255, 255, 255];
pub const BLACK: Rgb = [0, 0, 0];

pub struct Canvas {
    pub pm: Pixmap,
    pub scale: f32,
    font: FontVec,
}

impl Canvas {
    pub fn new(w: f32, h: f32, scale: f32) -> Self {
        let pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("pixmap");
        let bytes = std::fs::read("C:/Windows/Fonts/segoeui.ttf")
            .or_else(|_| std::fs::read("C:/Windows/Fonts/arial.ttf"))
            .expect("font");
        let font = FontVec::try_from_vec(bytes).expect("font parse");
        Self { pm, scale, font }
    }

    pub fn clear(&mut self) {
        self.pm.fill(Color::TRANSPARENT);
    }

    fn fill(&mut self, path: Option<Path>, c: Rgb, a: f32) {
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
        let r = r.min(w / 2.0).min(h / 2.0);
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
        self.fill(pb.finish(), c, a);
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

    pub fn text_width(&self, s: &str, px: f32) -> f32 {
        let sf = self.font.as_scaled(PxScale::from(px));
        let mut w = 0.0;
        let mut prev = None;
        for ch in s.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                w += sf.kern(p, id);
            }
            w += sf.h_advance(id);
            prev = Some(id);
        }
        w
    }

    /// Shorten `s` with "…" so it fits in `max_w`.
    pub fn fit(&self, s: &str, px: f32, max_w: f32) -> String {
        if self.text_width(s, px) <= max_w {
            return s.to_string();
        }
        let mut out: String = s.to_string();
        while !out.is_empty() {
            out.pop();
            let cand = format!("{}…", out.trim_end());
            if self.text_width(&cand, px) <= max_w {
                return cand;
            }
        }
        "…".into()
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
        let mut pen = x * scale - self.text_width(s, px) * scale * ha;
        let baseline = y * scale - line_h * va + sf.ascent();

        let (w, h) = (self.pm.width() as i32, self.pm.height() as i32);
        let mut glyphs = Vec::new();
        let mut prev = None;
        for ch in s.chars() {
            let id = sf.glyph_id(ch);
            if let Some(p) = prev {
                pen += sf.kern(p, id);
            }
            glyphs.push(id.with_scale_and_position(ppx, point(pen, baseline)));
            pen += sf.h_advance(id);
            prev = Some(id);
        }
        let data = self.pm.data_mut();
        for g in glyphs {
            let Some(og) = self.font.outline_glyph(g) else { continue };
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
}
