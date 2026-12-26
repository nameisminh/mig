//! Tiny CPU canvas: tiny-skia for shapes, ab_glyph for text. Coordinates are logical
//! (DPI-independent); everything is scaled to physical pixels internally.

use ab_glyph::{Font, PxScale, ScaleFont, point};
use tiny_skia::{Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, SpreadMode, Stroke, Transform};

pub type Rgb = [u8; 3];
pub const WHITE: Rgb = [255, 255, 255];
pub const BLACK: Rgb = [0, 0, 0];

/// A font of Windows, read straight from its mapped file (see `font_file`).
type FontVec = ab_glyph::FontRef<'static>;

/// Font file `name` in Windows\Fonts, parsed, or None. Every canvas shares one mapping.
fn system_font(name: &str) -> Option<FontVec> {
    // a collection (.ttc): its first font
    font_file(name).and_then(|b| FontVec::try_from_slice_and_index(b, 0).ok())
}

/// The bytes of a font file in Windows\Fonts, mapped read-only once for the whole process.
/// Mapped pages are shared with every other program showing that font and come and go with
/// use, so the fonts (Segoe UI Emoji alone is ~13 MB) cost mig almost no memory of its own,
/// where reading them in once per canvas cost it a copy each.
fn font_file(name: &str) -> Option<&'static [u8]> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_DELETE, FILE_SHARE_READ, GetFileSizeEx, OPEN_EXISTING};
    use windows::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_READ, MapViewOfFile, PAGE_READONLY};
    static MAPS: std::sync::Mutex<Vec<(String, Option<&'static [u8]>)>> = std::sync::Mutex::new(Vec::new());
    let mut maps = MAPS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, v)) = maps.iter().find(|(n, _)| n == name) {
        return *v;
    }
    let path: Vec<u16> = format!("C:\\Windows\\Fonts\\{name}").encode_utf16().chain([0]).collect();
    // the mapping and the view outlive the handles; the view stays for the life of the process
    let bytes = unsafe {
        CreateFileW(windows::core::PCWSTR(path.as_ptr()), 0x8000_0000 /* GENERIC_READ */, FILE_SHARE_READ | FILE_SHARE_DELETE, None, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).ok().and_then(|f| {
            let mut size = 0i64;
            let size = GetFileSizeEx(f, &mut size).ok().map(|_| size);
            let map = CreateFileMappingW(f, None, PAGE_READONLY, 0, 0, None);
            let _ = CloseHandle(f);
            let map = map.ok()?;
            let view = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
            let _ = CloseHandle(map);
            match size {
                Some(n) if n > 0 && !view.Value.is_null() => Some(std::slice::from_raw_parts(view.Value as *const u8, n as usize)),
                _ => None,
            }
        })
    };
    maps.push((name.to_string(), bytes));
    bytes
}

pub struct Canvas {
    pub pm: Pixmap,
    pub scale: f32,
    font: FontVec,
    icons: Option<FontVec>,
    /// for characters the main font lacks (symbols, emoji), loaded on first use
    fallback: [std::cell::OnceCell<Option<FontVec>>; FALLBACK.len()],
    /// measured text widths: (text, px bits) -> width
    widths: std::cell::RefCell<std::collections::HashMap<(String, u32), f32>>,
    /// rasterized glyphs, so a line of text costs a copy instead of a rasterization
    glyphs: GlyphCache,
    /// while Some: text is noted here (string, y) instead of drawn (the settings search reads
    /// what each page says this way)
    pub record: Option<Vec<(String, f32)>>,
    /// while Some: what is drawn is noted too, for a screen reader (see reader)
    pub heard: Option<Vec<crate::reader::Said>>,
}

/// Segoe UI Symbol, Segoe UI Emoji, then the scripts Segoe UI lacks (song titles and lyrics in
/// them): Korean (Malgun Gothic), Japanese (Yu Gothic, also most Chinese), Chinese (Microsoft
/// YaHei, the simplified forms Yu Gothic lacks), Thai and more (Leelawadee UI), Indian scripts
/// (Nirmala UI). Each is read the first time a character needs it.
const FALLBACK: [&str; 7] = ["seguisym.ttf", "seguiemj.ttf", "malgun.ttf", "YuGothM.ttc", "msyh.ttc", "LeelawUI.ttf", "Nirmala.ttc"];

impl Canvas {
    pub fn trim_idle(&mut self) {
        *self.widths.get_mut() = Default::default();
        *self.glyphs.get_mut() = Default::default();
    }

    /// One that writes in bold letters, all equally wide.
    pub fn mono(w: f32, h: f32) -> Self {
        let mut c = Self::new(w, h, 1.0);
        c.font = system_font("consolab.ttf").unwrap_or(c.font);
        c
    }

    pub fn new(w: f32, h: f32, scale: f32) -> Self {
        let pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("pixmap");
        let font = system_font("segoeui.ttf").or_else(|| system_font("arial.ttf")).expect("font");
        let icons = system_font("SegoeIcons.ttf").or_else(|| system_font("segmdl2.ttf"));
        Self { pm, scale, font, icons, fallback: Default::default(), widths: Default::default(), glyphs: Default::default(), record: None, heard: None }
    }

    /// New pixel size after a DPI / display change (keeps the loaded font).
    pub fn resize(&mut self, w: f32, h: f32, scale: f32) {
        self.scale = scale;
        self.pm = Pixmap::new((w * scale).ceil() as u32, (h * scale).ceil() as u32).expect("pixmap");
    }

    /// Publish a new size only when its matching Windows bitmap exists.
    /// Otherwise the BGRA copy could write a larger frame into the old DIB.
    pub fn resize_with<T>(&mut self,w:f32,h:f32,scale:f32,allocate:impl FnOnce(&Self)->Option<T>)->Option<T>{
        let next=Pixmap::new((w*scale).ceil() as u32,(h*scale).ceil() as u32)?;
        let old=std::mem::replace(&mut self.pm,next);
        let Some(buffer)=allocate(self) else{self.pm=old;return None};
        self.scale=scale;
        self.trim_idle();
        Some(buffer)
    }

    /// Clear only pixel rows r0..r1 (the rest is already clear).
    /// Draw with `f`, keeping only what lands between `y0` and `y1` (logical) in the columns
    /// `x0`..`x1`: the `margin` px above and below are put back as they were (a list whose
    /// rows glide past its top and bottom edges).
    pub fn clip_v<R>(&mut self, x0: f32, x1: f32, y0: f32, y1: f32, margin: f32, f: impl FnOnce(&mut Canvas) -> R) -> R {
        let s = self.scale;
        let (pw, ph) = (self.pm.width() as usize, self.pm.height() as usize);
        let px = |v: f32, max: usize| ((v * s).round().max(0.0) as usize).min(max);
        let (c0, c1) = (px(x0, pw), px(x1, pw));
        let bands = [(px(y0 - margin, ph), px(y0, ph)), (px(y1, ph), px(y1 + margin, ph))];
        let saved: Vec<Vec<u8>> = bands.iter().flat_map(|&(r0, r1)| r0..r1).map(|r| self.pm.data()[(r * pw + c0) * 4..(r * pw + c1) * 4].to_vec()).collect();
        let out = f(self);
        let mut it = saved.into_iter();
        let data = self.pm.data_mut();
        for &(r0, r1) in &bands {
            for r in r0..r1 {
                if let Some(row) = it.next() {
                    data[(r * pw + c0) * 4..(r * pw + c1) * 4].copy_from_slice(&row);
                }
            }
        }
        out
    }

    /// Keep what is in `outer` but outside `inner` (logical x0, y0, x1, y1) as it is now: draw,
    /// then `restore_outside` puts it back, so only what lands inside `inner` stays.
    pub fn save_outside(&self, inner: (f32, f32, f32, f32), outer: (f32, f32, f32, f32)) -> Outside {
        let s = self.scale;
        let (pw, ph) = (self.pm.width() as usize, self.pm.height() as usize);
        let px = |v: f32, max: usize| ((v * s).round().max(0.0) as usize).min(max);
        let o = (px(outer.0, pw), px(outer.1, ph), px(outer.2, pw), px(outer.3, ph));
        let i = (px(inner.0, pw).max(o.0), px(inner.1, ph).max(o.1), px(inner.2, pw).min(o.2), px(inner.3, ph).min(o.3));
        let mut pixels = Vec::with_capacity((o.2 - o.0) * (o.3 - o.1) * 4);
        for r in o.1..o.3 {
            pixels.extend_from_slice(&self.pm.data()[(r * pw + o.0) * 4..(r * pw + o.2) * 4]);
        }
        Outside { outer: o, inner: i, pixels }
    }

    // Blend two complete renders of the same eyes, preserving the backdrop and antialiasing.
    pub fn gradient_pair(&mut self,x:f32,y:f32,draw:impl Fn(&mut Self,bool)){
        let rect=(x-40.,y-30.,x+40.,y+30.);
        let save=|c:&Self|c.save_outside((0.,0.,0.,0.),rect);
        let base=save(self);
        draw(self,false);
        let first=save(self);
        self.restore_outside(base);
        draw(self,true);
        let (l,t,r,b)=first.outer;
        let width=self.pm.width() as usize;
        for row in t..b {
            let f=((row as f32/self.scale-y+5.)/10.).clamp(0.,1.);
            let dst=&mut self.pm.data_mut()[(row*width+l)*4..(row*width+r)*4];
            for (v,old) in dst.iter_mut().zip(&first.pixels[(row-t)*(r-l)*4..]){
                *v=(*v as f32*f+*old as f32*(1.-f)).round() as u8;
            }
        }
    }

    pub fn restore_outside(&mut self, k: Outside) {
        let pw = self.pm.width() as usize;
        let (o, i) = (k.outer, k.inner);
        let span = (o.2 - o.0) * 4;
        let data = self.pm.data_mut();
        for (n, r) in (o.1..o.3).enumerate() {
            let src = &k.pixels[n * span..(n + 1) * span];
            let dst = &mut data[(r * pw + o.0) * 4..(r * pw + o.2) * 4];
            if r < i.1 || r >= i.3 || i.0 >= i.2 {
                dst.copy_from_slice(src);
            } else {
                let (a, b) = ((i.0 - o.0) * 4, (i.2 - o.0) * 4);
                dst[..a].copy_from_slice(&src[..a]);
                dst[b..].copy_from_slice(&src[b..]);
            }
        }
    }

    /// Copy `from` (the same size) over the canvas, but not inside `inner` (left, top, right,
    /// bottom; logical px).
    pub fn copy_outside(&mut self, from: &Pixmap, inner: (f32, f32, f32, f32)) {
        let (pw, ph) = (self.pm.width() as usize, self.pm.height() as usize);
        if (from.width() as usize, from.height() as usize) != (pw, ph) {
            return;
        }
        let at = |v: f32, max: usize| ((v * self.scale).round().max(0.0) as usize).min(max);
        let (l, t, r, b) = (at(inner.0, pw) * 4, at(inner.1, ph), at(inner.2, pw) * 4, at(inner.3, ph));
        for (y, (to, from)) in self.pm.data_mut().chunks_exact_mut(pw * 4).zip(from.data().chunks_exact(pw * 4)).enumerate() {
            if y < t || y >= b || l >= r {
                to.copy_from_slice(from);
            } else {
                to[..l].copy_from_slice(&from[..l]);
                to[r..].copy_from_slice(&from[r..]);
            }
        }
    }

    pub fn clear_rows(&mut self, r0: usize, r1: usize) {
        let row = self.pm.width() as usize * 4;
        let h = self.pm.height() as usize;
        let (r0, r1) = (r0.min(h), r1.min(h));
        self.pm.data_mut()[r0 * row..r1 * row].fill(0);
    }

    /// Nothing of the band y0 ..= y1 (logical px) lands on the canvas: drawing it can be skipped
    /// (a long page draws everything, most of it scrolled out of sight).
    fn off_v(&self, y0: f32, y1: f32) -> bool {
        y1 * self.scale < -2.0 || y0 * self.scale > self.pm.height() as f32 + 2.0
    }

    pub fn fill(&mut self, path: Option<Path>, c: Rgb, a: f32) {
        let c = crate::theme::map(c);
        let Some(path) = path else { return };
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// Paint whose color runs from (c0, a0) at y0 to (c1, a1) at y1, flat beyond.
    pub fn vgrad(y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) -> Option<Paint<'static>> {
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
        self.image_wh(px, side, side, x, y, w, h, r, a);
    }

    /// Like `image`, for a picture `pw` x `ph` px.
    pub fn image_wh(&mut self, px: &[u8], pw: u32, ph: u32, x: f32, y: f32, w: f32, h: f32, r: f32, a: f32) {
        self.rotated(px,pw,ph,x,y,w,h,r,a,0.);
    }

    pub fn cover(&mut self, px:&[u8], side:u32,x:f32,y:f32,w:f32,h:f32,r:f32,a:f32){
        if !crate::reg::get_bool("Vinyl",false){return self.image(px,side,x,y,w,h,r,a)}
        let (cx,cy,rad)=(x+w/2.,y+h/2.,w/2.);
        self.circle(cx,cy,rad,[23,23,30],a);
        for k in [0.81,0.88,0.96] {self.ring(cx,cy,k*rad,0.7,WHITE,a*0.26,1.);}
        self.rotated(px,side,side,x+w*0.13,y+h*0.13,w*0.74,h*0.74,rad*0.74,a,crate::studio::ANGLE.get());
        self.circle(cx,cy,rad*0.085,WHITE,a*0.75);
        self.circle(cx,cy,rad*0.055,BLACK,a);
    }

    fn rotated(&mut self, px: &[u8], pw:u32, ph:u32, x:f32,y:f32,w:f32,h:f32,r:f32,a:f32,angle:f32) {
        // read in place: no copy of the picture each frame
        let Some(img) = tiny_skia::PixmapRef::from_bytes(px, pw, ph) else { return };
        let Some(path) = rrect_path(x, y, w, h, r) else { return };
        let k = (w / pw as f32, h / ph as f32);
        let shader = tiny_skia::Pattern::new(
            img,
            SpreadMode::Pad,
            tiny_skia::FilterQuality::Bicubic,
            a.clamp(0.0, 1.0),
            {
                let (s,c)=angle.sin_cos();
                Transform::from_row(k.0*c,k.0*s,-k.1*s,k.1*c,x+(w*(1.-c)+h*s)*0.5,y+(h*(1.-c)-w*s)*0.5)
            },
        );
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// Fill `path` with a vertical gradient (see `vgrad`).
    pub fn fill_vgrad(&mut self, path: Option<Path>, y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) {
        let (c0, c1) = (crate::theme::map(c0), crate::theme::map(c1));
        let (Some(path), Some(paint)) = (path, Self::vgrad(y0, c0, a0, y1, c1, a1)) else { return };
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
    }

    /// Fill `path` with a left-to-right gradient, `c0` at `x0` to `c1` at `x1` (colors as given,
    /// not remapped by the theme).
    pub fn fill_hgrad(&mut self, path: Option<Path>, x0: f32, c0: Rgb, x1: f32, c1: Rgb, a: f32) {
        let col = |c: Rgb| Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        let Some(path) = path else { return };
        let Some(shader) = LinearGradient::new(
            Point::from_xy(x0, 0.0),
            Point::from_xy(x1.max(x0 + 0.5), 0.0),
            vec![GradientStop::new(0.0, col(c0)), GradientStop::new(1.0, col(c1))],
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        self.pm.fill_path(&path, &paint, FillRule::Winding, Transform::from_scale(self.scale, self.scale), None);
    }

    /// The part `(x, y, w, h)` of a left-to-right gradient that runs from `c0` at `x0` to `c1`
    /// at `x1`, as solid columns one color step apart (no banding to see, and far cheaper than a
    /// gradient over a whole window).
    pub fn hgrad_columns(&mut self, (x, y, w, h): (f32, f32, f32, f32), x0: f32, c0: Rgb, x1: f32, c1: Rgb, a: f32) {
        let steps = (0..3).map(|i| (c0[i] as i32 - c1[i] as i32).unsigned_abs()).max().unwrap_or(0).clamp(1, 96) as usize;
        let span = (x1 - x0).max(1.0);
        let lerp = |t: f32| -> Rgb { std::array::from_fn(|i| (c0[i] as f32 + (c1[i] as f32 - c0[i] as f32) * t).round() as u8) };
        for k in 0..steps {
            let (a0, a1) = (x0 + span * k as f32 / steps as f32, x0 + span * (k + 1) as f32 / steps as f32);
            let (l, r) = (a0.max(x), a1.min(x + w));
            // the first and last columns reach past the gradient's ends
            let (l, r) = (if k == 0 { x } else { l }, if k + 1 == steps { x + w } else { r });
            // whole device pixels, so neighbours meet without a seam
            let s = self.scale;
            let (l, r) = ((l * s).round() / s, (r * s).round() / s);
            if r > l {
                let t = (k as f32 + 0.5) / steps as f32;
                self.rect(l, y, r - l, h, lerp(t), a);
            }
        }
    }

    /// Taskbar mode: the panel's last px fade column by column into the taskbar color right
    /// below them. Stop before the first taskbar pixel.
    /// `cols`: (x, fade height above `jy`, color), each `cw` wide. Plain pixel writes: one
    /// gradient fill per column costs far more.
    pub fn taskbar_band(&mut self, cols: &[(f32, f32, Rgb)], cw: f32, jy: f32) {
        let s = self.scale;
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let data = self.pm.data_mut();
        let jy_px = jy * s;
        let bottom = jy_px.round() as i32;
        for &(x, fade, c) in cols {
            // rounded both ends: columns meet exactly (floor / ceil overlapped a px, blended twice:
            // fine dark stripes)
            let (x0, x1) = (((x * s).round() as i32).max(0), (((x + cw) * s).round() as i32).min(pw));
            let top = (jy - fade) * s;
            for py in (top.floor() as i32).max(0)..bottom.min(ph) {
                let yc = py as f32 + 0.5;
                // alpha: 0 at the top of the fade, 1 at the taskbar's edge and below
                let k = if yc >= jy_px || fade <= 0.0 { 1.0 } else { ((yc - top) / (jy_px - top)).clamp(0.0, 1.0) };
                let k = (k * 255.0 + 0.5) as u32;
                if k == 0 {
                    continue;
                }
                let inv = 255 - k;
                for px in x0..x1 {
                    let i = ((py * pw + px) * 4) as usize;
                    let d = &mut data[i..i + 4];
                    d[0] = ((c[0] as u32 * k + d[0] as u32 * inv) / 255) as u8;
                    d[1] = ((c[1] as u32 * k + d[1] as u32 * inv) / 255) as u8;
                    d[2] = ((c[2] as u32 * k + d[2] as u32 * inv) / 255) as u8;
                    d[3] = ((255 * k + d[3] as u32 * inv) / 255) as u8;
                }
            }
        }
    }

    /// Stroke `path` with a vertical gradient (see `vgrad`).
    pub fn stroke_vgrad(&mut self, path: Option<Path>, width: f32, y0: f32, c0: Rgb, a0: f32, y1: f32, c1: Rgb, a1: f32) {
        let (c0, c1) = (crate::theme::map(c0), crate::theme::map(c1));
        let (Some(path), Some(paint)) = (path, Self::vgrad(y0, c0, a0, y1, c1, a1)) else { return };
        let t = Transform::from_scale(self.scale, self.scale);
        let stroke = Stroke { width, ..Default::default() };
        self.pm.stroke_path(&path, &paint, &stroke, t, None);
    }

    /// A filled rounded rectangle (the shape of `rrect_path`), its alpha running from `top` to
    /// `low`. Nearly everything on screen is one of these, so it is drawn row by row here,
    /// much faster than as a general path.
    pub fn plate(&mut self, (x, y, w, h): (f32, f32, f32, f32), r: f32, c: Rgb, top: f32, low: f32) {
        let s = self.scale;
        let (x0, y0, x1, y1) = (x * s, y * s, (x + w) * s, (y + h) * s);
        let (w, h) = (x1 - x0, y1 - y0);
        if !(w > 0.0 && h > 0.0) || !(x0 + y0 + x1 + y1).is_finite() {
            return;
        }
        let c = crate::theme::map(c);
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        const N: usize = 96;
        let (e, k) = corner(r * s, w, h);
        // how far in from the side the edge is, by the distance from the top (or bottom): closer
        // readings near the top, where the edge runs almost flat
        let deep = |i: usize| e * (i as f32 / N as f32).powi(2);
        let mut bend = [0.0f32; N + 1];
        if e > 0.0 {
            let at = |t: f32, a: f32, b: f32, c: f32, d: f32| {
                let u = 1.0 - t;
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            let (mut i, mut last) = (0, (0.0f32, e));
            for n in 1..=2 * N {
                let t = n as f32 / (2 * N) as f32;
                let p = (at(t, 0.0, 0.0, k, e), at(t, e, k, 0.0, 0.0));
                while i <= N && deep(i) <= p.0 {
                    let q = if p.0 > last.0 { (deep(i) - last.0) / (p.0 - last.0) } else { 1.0 };
                    bend[i] = last.1 + (p.1 - last.1) * q;
                    i += 1;
                }
                last = p;
            }
        }
        let inset = |d: f32| {
            if d >= e {
                return 0.0;
            }
            let p = (d.max(0.0) / e).sqrt() * N as f32;
            let i = (p as usize).min(N - 1);
            bend[i] + (bend[i + 1] - bend[i]) * (p - i as f32)
        };
        let data = self.pm.data_mut();
        for py in (y0.floor() as i32).max(0)..(y1.ceil() as i32).min(ph) {
            let (ya, yb) = (y0.max(py as f32), y1.min(py as f32 + 1.0));
            let tall = yb - ya;
            if tall <= 0.0 {
                continue;
            }
            let al = (top + (low - top) * ((ya + yb) / 2.0 - y0) / h).clamp(0.0, 1.0) * 255.0;
            // the row's edges, at 8 heights within it
            let mut ins = [0.0f32; 8];
            if ya - y0 < e || y1 - yb < e {
                for (i, v) in ins.iter_mut().enumerate() {
                    let yy = ya + (i as f32 + 0.5) / 8.0 * tall;
                    *v = inset((yy - y0).min(y1 - yy));
                }
            }
            let (near, far) = ins.iter().fold((f32::MAX, 0.0f32), |m, v| (m.0.min(*v), m.1.max(*v)));
            let row = &mut data[(py * pw * 4) as usize..((py + 1) * pw * 4) as usize];
            let (left, right) = (((x0 + near).floor() as i32).max(0), ((x1 - near).ceil() as i32).min(pw));
            let (mut full_l, mut full_r) = (((x0 + far).ceil() as i32).max(left), ((x1 - far).floor() as i32).min(right));
            if full_l >= full_r {
                (full_l, full_r) = (right, right);
            }
            for px in (left..full_l).chain(full_r..right) {
                let p = px as f32;
                let cover = ins.iter().map(|i| ((p + 1.0).min(x1 - i) - p.max(x0 + i)).max(0.0)).sum::<f32>() / 8.0;
                over(&mut row[(px * 4) as usize..(px * 4 + 4) as usize], c, al * tall * cover);
            }
            if full_l < full_r {
                over(&mut row[(full_l * 4) as usize..(full_r * 4) as usize], c, al * tall);
            }
        }
    }

    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Rgb, a: f32) {
        if a <= 0.004 || self.off_v(y, y + h) {
            return;
        }
        // a faint plate (a card, a tile, a button): lit a little from above, so it reads as a soft
        // surface rather than a flat patch
        if c == WHITE && a <= 0.2 && h >= 24.0 && w >= 40.0 {
            // (on a light theme the plate is a dark veil: thinner at the top is the lit side)
            let dark = crate::theme::map(WHITE)[1] < 128;
            let (top, low) = if dark { (0.7, 1.15) } else { (1.3, 0.75) };
            return self.plate((x, y, w, h), r, c, a * top, a * low);
        }
        self.plate((x, y, w, h), r, c, a, a);
    }

    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgb, a: f32) {
        if a <= 0.004 || self.off_v(cy - r, cy + r) {
            return;
        }
        self.plate((cx - r, cy - r, 2.0 * r, 2.0 * r), r, c, a, a);
    }

    /// A line through `pts`, `width` thick, with round joins.
    pub fn polyline(&mut self, pts: &[(f32, f32)], width: f32, c: Rgb, a: f32) {
        let mut pb = tiny_skia::PathBuilder::new();
        let Some(first) = pts.first() else { return };
        pb.move_to(first.0, first.1);
        for p in &pts[1..] {
            pb.line_to(p.0, p.1);
        }
        let Some(path) = pb.finish() else { return };
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        paint.anti_alias = true;
        let stroke = tiny_skia::Stroke { width: width * self.scale, line_join: tiny_skia::LineJoin::Round, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
        let s = self.scale;
        self.pm.stroke_path(&path, &paint, &stroke, Transform::from_scale(s, s), None);
    }

    /// A line from (x0, y0) to (x1, y1), round ends.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Rgb, a: f32) {
        self.polyline(&[(x0, y0), (x1, y1)], width, c, a);
    }

    /// A ring of radius `r`, drawn from the top clockwise for `k` of a full turn (a gauge).
    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, width: f32, c: Rgb, a: f32, k: f32) {
        if self.off_v(cy - r - width, cy + r + width) {
            return;
        }
        let k = k.clamp(0.0, 1.0);
        let n = ((48.0 * k).ceil() as usize).max(2);
        let pts: Vec<(f32, f32)> = (0..=n)
            .map(|i| {
                let t = (i as f32 / n as f32 * k) * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                (cx + r * t.cos(), cy + r * t.sin())
            })
            .collect();
        self.polyline(&pts, width, c, a);
    }

    /// Keep the entire rim in one stroke, including the two rounded corners.
    pub fn wave_rim(&mut self, outer: &[(f32, f32)], rim: Rgb, rim_a: f32) {
        if outer.len()<4 || rim_a<=0.0 {return}
        let mut pb=PathBuilder::new();
        wave_curve(&mut pb,outer);
        let Some(path)=pb.finish() else{return};
        // At least two physical pixels keep the core saturated between pixel centers.
        let stroke=Stroke {
            width:1.65_f32.max(2.0/self.scale),
            line_cap:tiny_skia::LineCap::Round,
            line_join:tiny_skia::LineJoin::Round,
            ..Default::default()
        };
        let mut paint=Paint::default();
        paint.set_color_rgba8(rim[0],rim[1],rim[2],(rim_a.clamp(0.,1.)*255.).round() as u8);
        paint.anti_alias=true;
        self.pm.stroke_path(&path,&paint,&stroke,Transform::from_scale(self.scale,self.scale),None);
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], c: Rgb, a: f32) {
        self.fill(poly_path(pts), c, a);
    }

    /// `fill_pixmap` made once into a sprite: the picture cut to the shape, in pixels, with
    /// where it goes. Stamping it (`stamp`) costs a fraction of filling with the picture.
    pub fn pixmap_sprite(&self, path: &Path, img: &Pixmap, (x, y, w, h): (f32, f32, f32, f32)) -> Option<(Pixmap, i32, i32)> {
        let s = self.scale;
        let b = path.bounds();
        let (px0, py0) = ((b.left() * s).floor() as i32 - 1, (b.top() * s).floor() as i32 - 1);
        let (pw, ph) = ((b.right() * s).ceil() as i32 - px0 + 2, (b.bottom() * s).ceil() as i32 - py0 + 2);
        let mut sp = Pixmap::new(pw.max(1) as u32, ph.max(1) as u32)?;
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let k = (w / iw).max(h / ih);
        let (ox, oy) = (x + (w - iw * k) / 2.0, y + (h - ih * k) / 2.0);
        let mut paint = Paint::default();
        paint.shader = tiny_skia::Pattern::new(img.as_ref(), SpreadMode::Pad, tiny_skia::FilterQuality::Bilinear, 1.0, Transform::from_row(k, 0.0, 0.0, k, ox, oy));
        paint.anti_alias = true;
        sp.fill_path(path, &paint, FillRule::Winding, Transform::from_row(s, 0.0, 0.0, s, -px0 as f32, -py0 as f32), None);
        Some((sp, px0, py0))
    }

    /// Draw a sprite from `pixmap_sprite` at its pixel spot; `inside`: only on what is there
    /// already, as much as that covers.
    pub fn stamp(&mut self, sp: &Pixmap, px: i32, py: i32, inside: bool) {
        // source-over by hand, four pixels at once
        use std::arch::x86_64::*;
        let (dw, dh) = (self.pm.width() as i32, self.pm.height() as i32);
        let (sw, sh) = (sp.width() as i32, sp.height() as i32);
        let (x0, x1) = (px.max(0), (px + sw).min(dw));
        if x0 >= x1 {
            return;
        }
        let one = |s: &[u8], d: &mut [u8]| {
            let part = |v: u8, k: u8| (v as u32 * k as u32 + 127) / 255;
            let cover = if inside { d[3] } else { 255 };
            let k = 255 - part(s[3], cover) as u8;
            for i in 0..4 {
                d[i] = (part(s[i], cover) + part(d[i], k)) as u8;
            }
        };
        let src = sp.data();
        let dst = self.pm.data_mut();
        for y in py.max(0)..(py + sh).min(dh) {
            let so = (((y - py) * sw + (x0 - px)) * 4) as usize;
            let d0 = ((y * dw + x0) * 4) as usize;
            let n = ((x1 - x0) * 4) as usize;
            let (mut s_four, mut d_four) = (src[so..so + n].chunks_exact(16), dst[d0..d0 + n].chunks_exact_mut(16));
            for (s, d) in s_four.by_ref().zip(d_four.by_ref()) {
                // (SSE2: every 64-bit processor has it; both slices are 16 bytes long)
                unsafe {
                    let (sv, dv) = (_mm_loadu_si128(s.as_ptr() as _), _mm_loadu_si128(d.as_ptr() as _));
                    if inside && _mm_movemask_epi8(_mm_cmpeq_epi8(dv, _mm_set1_epi8(-1))) & 0x8888 != 0x8888 {
                        s.chunks_exact(4).zip(d.chunks_exact_mut(4)).for_each(|(s, d)| one(s, d));
                        continue;
                    }
                    // two pixels, 16 bits a channel: what is under them times 255 - alpha, / 255
                    let zero = _mm_setzero_si128();
                    let left = |s, d| {
                        let k = _mm_sub_epi16(_mm_set1_epi16(255), _mm_shufflehi_epi16(_mm_shufflelo_epi16(s, 0xFF), 0xFF));
                        let t = _mm_add_epi16(_mm_mullo_epi16(d, k), _mm_set1_epi16(128));
                        _mm_srli_epi16(_mm_add_epi16(t, _mm_srli_epi16(t, 8)), 8)
                    };
                    let (lo, hi) = (left(_mm_unpacklo_epi8(sv, zero), _mm_unpacklo_epi8(dv, zero)), left(_mm_unpackhi_epi8(sv, zero), _mm_unpackhi_epi8(dv, zero)));
                    _mm_storeu_si128(d.as_mut_ptr() as _, _mm_add_epi8(sv, _mm_packus_epi16(lo, hi)));
                }
            }
            s_four.remainder().chunks_exact(4).zip(d_four.into_remainder().chunks_exact_mut(4)).for_each(|(s, d)| one(s, d));
        }
    }

    /// Stroke `path` in one color.
    pub fn stroke(&mut self, path: &Path, width: f32, c: Rgb, a: f32) {
        let c = crate::theme::map(c);
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8);
        paint.anti_alias = true;
        let stroke = Stroke { width, ..Default::default() };
        self.pm.stroke_path(path, &paint, &stroke, Transform::from_scale(self.scale, self.scale), None);
    }

    /// Soft round pools of light inside `path`, each (center x, center y, radius, color, alpha):
    /// full strength in the middle, about half way out at half the radius, nothing at the rim.
    /// Done by hand over the pools' boxes only: tiny-skia's radial gradient shades every pixel
    /// of the shape through its slow pipeline (~1.5 ms a pool over the open panel).
    pub fn glow_pools(&mut self, path: &Path, pools: &[(f32, f32, f32, Rgb, f32)]) {
        let s = self.scale;
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let b = path.bounds();
        let (bx0, by0) = (((b.left() * s).floor() as i32).max(0), ((b.top() * s).floor() as i32).max(0));
        let (bx1, by1) = (((b.right() * s).ceil() as i32).min(pw), ((b.bottom() * s).ceil() as i32).min(ph));
        // the shape's coverage, just over its box
        let mw = bx1 - bx0;
        let Some(mut mask) = tiny_skia::Mask::new(mw.max(1) as u32, (by1 - by0).max(1) as u32) else { return };
        mask.fill_path(path, FillRule::Winding, true, Transform::from_scale(s, s).post_translate(-bx0 as f32, -by0 as f32));
        let m = mask.data();
        // the falloff by squared distance (0..1 of the radius squared): no square root per pixel
        static FALL: std::sync::OnceLock<[f32; 1025]> = std::sync::OnceLock::new();
        let fall = FALL.get_or_init(|| {
            std::array::from_fn(|i| {
                let d = (i as f32 / 1024.0).sqrt();
                // the stops 1 → 0.45 → 0 at 0, 0.5, 1 of the radius
                if d < 0.5 { 1.0 - 1.1 * d } else { 0.9 * (1.0 - d) }
            })
        });
        // each pool in pixels: center, 1 / radius², color, alpha, and its box
        let ps: Vec<(f32, f32, f32, [f32; 3], f32, i32, i32, i32, i32)> = pools
            .iter()
            .filter(|p| p.4 > 0.0)
            .map(|&(cx, cy, r, col, a)| {
                let (cx, cy, r) = (cx * s, cy * s, (r * s).max(1.0));
                let c = crate::theme::map(col).map(|v| v as f32);
                let bx = (((cx - r).floor() as i32).max(bx0), ((cx + r).ceil() as i32).min(bx1));
                let by = (((cy - r).floor() as i32).max(by0), ((cy + r).ceil() as i32).min(by1));
                (cx, cy, 1.0 / (r * r), c, a.min(1.0), bx.0, bx.1, by.0, by.1)
            })
            .collect();
        if ps.is_empty() {
            return;
        }
        let x0 = ps.iter().map(|p| p.5).min().unwrap_or(bx0);
        let x1 = ps.iter().map(|p| p.6).max().unwrap_or(bx1);
        let y0 = ps.iter().map(|p| p.7).min().unwrap_or(by0);
        let y1 = ps.iter().map(|p| p.8).max().unwrap_or(by1);
        let px = self.pm.data_mut();
        for y in y0..y1 {
            let fy = y as f32 + 0.5;
            let row = (y * pw) as usize;
            let mrow = ((y - by0) * mw - bx0) as isize;
            // the pools this row passes through, and their squared distance down
            let live: Vec<(f32, f32, [f32; 3], f32, i32, i32, f32)> = ps
                .iter()
                .filter(|p| y >= p.7 && y < p.8)
                .filter_map(|p| {
                    let dy2 = (fy - p.1) * (fy - p.1) * p.2;
                    (dy2 < 1.0).then_some((p.0, p.2, p.3, p.4, p.5, p.6, dy2))
                })
                .collect();
            if live.is_empty() {
                continue;
            }
            let lx0 = live.iter().map(|p| p.4).min().unwrap_or(x0).max(x0);
            let lx1 = live.iter().map(|p| p.5).max().unwrap_or(x1).min(x1);
            for x in lx0..lx1 {
                let cover = m[(mrow + x as isize) as usize];
                if cover == 0 {
                    continue;
                }
                let k = cover as f32 * (1.0 / 255.0);
                let fx = x as f32 + 0.5;
                let i = (row + x as usize) * 4;
                let p = &mut px[i..i + 4];
                let mut d = [p[0] as f32, p[1] as f32, p[2] as f32, p[3] as f32];
                let mut hit = false;
                for &(cx, inv, c, a, _, _, dy2) in &live {
                    let d2 = (fx - cx) * (fx - cx) * inv + dy2;
                    if d2 >= 1.0 {
                        continue;
                    }
                    let al = a * k * fall[(d2 * 1024.0) as usize];
                    let keep = 1.0 - al;
                    d = [c[0] * al + d[0] * keep, c[1] * al + d[1] * keep, c[2] * al + d[2] * keep, 255.0 * al + d[3] * keep];
                    hit = true;
                }
                if hit {
                    for j in 0..4 {
                        p[j] = (d[j] + 0.5) as u8;
                    }
                }
            }
        }
    }

    /// Fill `path` with a picture stretched to cover the box (x, y, w, h), cropped to keep its shape.
    pub fn fill_pixmap(&mut self, path: Option<Path>, img: &Pixmap, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
        let Some(path) = path else { return };
        let (iw, ih) = (img.width() as f32, img.height() as f32);
        let k = (w / iw).max(h / ih);
        let (ox, oy) = (x + (w - iw * k) / 2.0, y + (h - ih * k) / 2.0);
        let shader = tiny_skia::Pattern::new(
            img.as_ref(),
            SpreadMode::Pad,
            tiny_skia::FilterQuality::Bilinear,
            a.clamp(0.0, 1.0),
            Transform::from_row(k, 0.0, 0.0, k, ox, oy),
        );
        let mut paint = Paint::default();
        paint.shader = shader;
        paint.anti_alias = true;
        let t = Transform::from_scale(self.scale, self.scale);
        self.pm.fill_path(&path, &paint, FillRule::Winding, t, None);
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
                system_font(FALLBACK[i])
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
        if let Some(r) = self.record.as_mut() {
            r.push((s.to_string(), y));
            return;
        }
        let c = crate::theme::map(c);
        if a <= 0.01 || self.off_v(y - px * 1.5, y + px * 1.5) {
            return;
        }
        let scale = self.scale;
        let ppx = px * scale;
        let sf = self.font.as_scaled(PxScale::from(ppx));
        let line_h = sf.ascent() - sf.descent();
        let baseline = y * scale - line_h * va + sf.ascent();
        let (laid, width) = self.layout(s, ppx);
        let x0 = x * scale - width * ha;
        self.say(s, x0 / scale, y + line_h * (0.5 - va) / scale, width / scale);
        for fi in 0..=FALLBACK.len() {
            let glyphs: Vec<_> = laid
                .iter()
                .filter(|g| g.0 == fi)
                .map(|&(_, id, gx)| id.with_scale_and_position(ppx, point(x0 + gx, baseline)))
                .collect();
            if !glyphs.is_empty() {
                let font = if fi == 0 { &self.font } else { self.fallback[fi - 1].get().and_then(|f| f.as_ref()).unwrap_or(&self.font) };
                blit(&mut self.pm, &self.glyphs, fi as u8, font, glyphs, c, a);
            }
        }
    }

    /// Words for a screen reader: from `x` on, `w` wide, `y` the middle of their line.
    pub fn say(&mut self, text: &str, x: f32, y: f32, w: f32) {
        if let Some(h) = self.heard.as_mut() {
            h.push(crate::reader::Said { text: text.to_string(), x, y, w });
        }
    }

    /// Karaoke text: like `text`, but the part left of `k` (0..1 of its width) is drawn in `hi`
    /// and the rest in `lo`, with the glyph under the edge blended between the two.
    pub fn text_sweep(&mut self, s: &str, x: f32, y: f32, px: f32, ha: f32, va: f32, lo: (Rgb, f32), hi: (Rgb, f32), k: f32) {
        if k <= 0.0 {
            return self.text(s, x, y, px, ha, va, lo.0, lo.1);
        }
        if k >= 1.0 {
            return self.text(s, x, y, px, ha, va, hi.0, hi.1);
        }
        let (lo_c, hi_c) = (crate::theme::map(lo.0), crate::theme::map(hi.0));
        let scale = self.scale;
        let ppx = px * scale;
        let sf = self.font.as_scaled(PxScale::from(ppx));
        let line_h = sf.ascent() - sf.descent();
        let baseline = y * scale - line_h * va + sf.ascent();
        let (laid, width) = self.layout(s, ppx);
        let x0 = x * scale - width * ha;
        self.say(s, x0 / scale, y + line_h * (0.5 - va) / scale, width / scale);
        let cut = width * k;
        for (n, &(fi, id, gx)) in laid.iter().enumerate() {
            let right = laid.get(n + 1).map_or(width, |g| g.2).max(gx + 0.5);
            let t = ((cut - gx) / (right - gx)).clamp(0.0, 1.0);
            let col: Rgb = std::array::from_fn(|i| (lo_c[i] as f32 + (hi_c[i] as f32 - lo_c[i] as f32) * t).round() as u8);
            let a = lo.1 + (hi.1 - lo.1) * t;
            if a <= 0.01 {
                continue;
            }
            let g = id.with_scale_and_position(ppx, point(x0 + gx, baseline));
            let font = if fi == 0 { &self.font } else { self.fallback[fi - 1].get().and_then(|f| f.as_ref()).unwrap_or(&self.font) };
            blit(&mut self.pm, &self.glyphs, fi as u8, font, vec![g], col, a);
        }
    }

    /// Draw one glyph of the Segoe icon font centered on (cx, cy). Returns false if unavailable.
    pub fn icon(&mut self, code: char, cx: f32, cy: f32, px: f32, c: Rgb, a: f32) -> bool {
        let c = crate::theme::map(c);
        let Some(font) = &self.icons else { return false };
        if a <= 0.01 || self.off_v(cy - px, cy + px) {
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
        blit(&mut self.pm, &self.glyphs, ICON_FONT, font, vec![g], c, a);
        true
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgb, a: f32) {
        if self.off_v(y, y + h) {
            return;
        }
        self.plate((x, y, w, h), 0.0, c, a, a);
    }
}

/// Cache key for the icon font (text fonts use their index 0..).
const ICON_FONT: u8 = 255;
/// Glyph positions are rounded to 1/4 px, so each glyph has at most 16 rasterized variants.
const SUBPX: f32 = 4.0;

/// (font, glyph, pixel size bits, x quarter, y quarter)
type GlyphKey = (u8, u16, u32, u8, u8);
type GlyphCache = std::cell::RefCell<std::collections::HashMap<GlyphKey, Option<Coverage>>>;

/// A rasterized glyph: 8-bit coverage, placed at (ox, oy) from its whole-pixel origin.
struct Coverage {
    ox: i32,
    oy: i32,
    w: usize,
    h: usize,
    data: Vec<u8>,
}

fn rasterize(font: &FontVec, g: ab_glyph::Glyph) -> Option<Coverage> {
    let og = font.outline_glyph(g)?;
    let b = og.px_bounds();
    let (w, h) = (b.width() as usize, b.height() as usize);
    let mut data = vec![0u8; w * h];
    og.draw(|x, y, cov| {
        if let Some(d) = data.get_mut(y as usize * w + x as usize) {
            *d = (cov.min(1.0) * 255.0 + 0.5) as u8;
        }
    });
    Some(Coverage { ox: b.min.x as i32, oy: b.min.y as i32, w, h, data })
}

fn blit(pm: &mut Pixmap, cache: &GlyphCache, fkey: u8, font: &FontVec, glyphs: Vec<ab_glyph::Glyph>, c: Rgb, a: f32) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    let a255 = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
    let mut cache = cache.borrow_mut();
    if cache.len() > 8192 {
        cache.clear();
    }
    for g in glyphs {
        let (x, y) = (g.position.x, g.position.y);
        let (mut ix, mut iy) = (x.floor(), y.floor());
        let mut qx = ((x - ix) * SUBPX).round();
        let mut qy = ((y - iy) * SUBPX).round();
        if qx >= SUBPX {
            ix += 1.0;
            qx = 0.0;
        }
        if qy >= SUBPX {
            iy += 1.0;
            qy = 0.0;
        }
        let key = (fkey, g.id.0, g.scale.x.to_bits(), qx as u8, qy as u8);
        let cov = cache.entry(key).or_insert_with(|| {
            rasterize(font, g.id.with_scale_and_position(g.scale, point(qx / SUBPX, qy / SUBPX)))
        });
        let Some(cov) = cov else { continue };
        let (bx, by) = (ix as i32 + cov.ox, iy as i32 + cov.oy);
        for gy in 0..cov.h {
            let py = by + gy as i32;
            if py < 0 || py >= ph {
                continue;
            }
            let row = &cov.data[gy * cov.w..(gy + 1) * cov.w];
            for (gx, &cv) in row.iter().enumerate() {
                if cv == 0 {
                    continue;
                }
                let px = bx + gx as i32;
                if px < 0 || px >= pw {
                    continue;
                }
                // premultiplied "source over", in integers
                let k = cv as u32 * a255 / 255;
                let inv = 255 - k;
                let i = ((py * pw + px) * 4) as usize;
                let d = &mut data[i..i + 4];
                d[0] = ((c[0] as u32 * k + d[0] as u32 * inv) / 255) as u8;
                d[1] = ((c[1] as u32 * k + d[1] as u32 * inv) / 255) as u8;
                d[2] = ((c[2] as u32 * k + d[2] as u32 * inv) / 255) as u8;
                d[3] = ((255 * k + d[3] as u32 * inv) / 255) as u8;
            }
        }
    }
}
/// A closed polygon through `pts`.
pub fn poly_path(pts: &[(f32, f32)]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    let first = pts.first()?;
    pb.move_to(first.0, first.1);
    for p in &pts[1..] {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish()
}

/// A rounded corner: (where the bend starts, how far its handles are), from the corner. The bend
/// starts a little before the corner's circle and eases into it, so the edge has no visible kink
/// (a pill or a circle, with no straight edge to ease from, stays round); halfway round it
/// touches the same circle.
fn corner(r: f32, w: f32, h: f32) -> (f32, f32) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let e = (r * 1.3).min(w / 2.0).min(h / 2.0);
    (e, (8.0 * r * (1.0 - std::f32::consts::FRAC_1_SQRT_2) - e) / 3.0)
}

/// Lay a color with this alpha (0..255) over a run of premultiplied pixels.
fn over(px: &mut [u8], c: Rgb, al: f32) {
    let al = (al + 0.5) as u32;
    if al == 0 {
        return;
    }
    let s = [c[0], c[1], c[2], 255].map(|v| ((v as u32 * al + 127) / 255) as u8);
    if al >= 255 {
        px.chunks_exact_mut(4).for_each(|d| d.copy_from_slice(&s));
        return;
    }
    let left = 255 - al as u16;
    for d in px.chunks_exact_mut(4) {
        for i in 0..4 {
            // x / 255, rounded, within 16 bits: the compiler does many at once
            let v = d[i] as u16 * left + 128;
            d[i] = s[i].saturating_add(((v + (v >> 8)) >> 8) as u8);
        }
    }
}

pub fn rrect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (e, k) = corner(r, w, h);
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + e, y);
    pb.line_to(x1 - e, y);
    pb.cubic_to(x1 - k, y, x1, y + k, x1, y + e);
    pb.line_to(x1, y1 - e);
    pb.cubic_to(x1, y1 - k, x1 - k, y1, x1 - e, y1);
    pb.line_to(x + e, y1);
    pb.cubic_to(x + k, y1, x, y1 - k, x, y1 - e);
    pb.line_to(x, y + e);
    pb.cubic_to(x, y + k, x + k, y, x + e, y);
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

// Same quadratic path for the island fill and the colored stroke.
fn wave_curve(pb:&mut PathBuilder, outer:&[(f32,f32)]) {
    let last = outer.len() - 1;
    pb.move_to(outer[0].0, outer[0].1);
    for i in 1..last {
        let (p, q) = (outer[i], outer[i + 1]);
        pb.quad_to(p.0, p.1, (p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0);
    }
    pb.line_to(outer[last].0, outer[last].1);
}

#[cfg(test)]
mod clip_tests {
    /// A stamp blends as arithmetic says, to one step of color, and with `inside` only where
    /// something is already.
    #[test]
    fn a_stamp_blends_exactly_and_stays_inside() {
        let px = |c: [u8; 4]| tiny_skia::Pixmap::from_vec(c.repeat(5), tiny_skia::IntSize::from_wh(5, 1).unwrap()).unwrap();
        for a in 0..=255u32 {
            for (under, cover) in [([255, 255, 255, 255], 255), ([90, 17, 200, 255], 255), ([40, 0, 128, 128], 128), ([0, 0, 0, 0], 0)] {
                let top = [a as u8, (a / 2) as u8, 0, a as u8];
                for inside in [false, true] {
                    let mut c = super::Canvas::new(5.0, 1.0, 1.0);
                    c.pm.data_mut().chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&under));
                    c.stamp(&px(top), 0, 0, inside);
                    assert_eq!(c.pm.data()[..4], c.pm.data()[12..16]);
                    assert!(c.pm.data()[..4].iter().zip(&c.pm.data()[16..]).all(|(a, b)| a.abs_diff(*b) <= 1));
                    let k = if inside { cover as f32 / 255.0 } else { 1.0 };
                    for i in 0..4 {
                        let want = top[i] as f32 * k + under[i] as f32 * (1.0 - a as f32 * k / 255.0);
                        assert!((c.pm.data()[i] as f32 - want).abs() <= 1.5, "{top:?} on {under:?}, inside {inside}: {:?}", c.pm.data());
                    }
                }
            }
        }
    }

    #[test]
    fn plates_match_the_same_shape_drawn_8x_larger() {
        const K: usize = 8;
        for (x, y, w, h, r, s) in [(3.0, 2.0, 60.0, 40.0, 11.0, 1.3), (5.3, 7.7, 70.2, 22.4, 11.2, 1.5), (10.0, 10.0, 30.0, 30.0, 15.0, 1.0), (4.0, 5.25, 80.0, 1.5, 0.75, 1.3), (2.5, 3.5, 40.0, 30.0, 0.0, 1.25), (-8.0, -6.0, 50.0, 30.0, 9.0, 1.3)] {
            let mut a = super::Canvas::new(90.0, 60.0, s);
            a.plate((x, y, w, h), r, [255, 255, 255], 1.0, 1.0);
            let mut coarse = super::Canvas::new(90.0, 60.0, s);
            coarse.fill(super::rrect_path(x, y, w, h, r), [255, 255, 255], 1.0);
            let (pw, ph) = (a.pm.width() as usize, a.pm.height() as usize);
            let mut big = tiny_skia::Pixmap::new((pw * K) as u32, (ph * K) as u32).unwrap();
            let mut paint = super::Paint::default();
            paint.set_color_rgba8(255, 255, 255, 255);
            big.fill_path(&super::rrect_path(x, y, w, h, r).unwrap(), &paint, super::FillRule::Winding, super::Transform::from_scale(s * K as f32, s * K as f32), None);
            let (mut worst, mut old) = (0, 0);
            for i in 0..pw * ph {
                let (px, py) = (i % pw, i / pw);
                let sum: usize = (0..K * K).map(|n| big.data()[((py * K + n / K) * pw * K + px * K + n % K) * 4 + 3] as usize).sum();
                let want = (sum / (K * K)) as u8;
                worst = worst.max(a.pm.data()[i * 4 + 3].abs_diff(want));
                old = old.max(coarse.pm.data()[i * 4 + 3].abs_diff(want));
            }
            println!("r{r} {w}x{h}: off by {worst}, the general path by {old}");
            assert!(worst <= 8, "{worst} off at {x},{y} {w}x{h} r{r} s{s}");
        }
    }

    #[test]
    fn clip_v_keeps_the_edges() {
        let mut c = super::Canvas::new(40.0, 40.0, 1.0);
        c.rect(0.0, 0.0, 40.0, 10.0, [255, 0, 0], 1.0); // something above the list
        c.clip_v(0.0, 40.0, 10.0, 30.0, 10.0, |c| c.rect(0.0, 4.0, 40.0, 32.0, [0, 0, 255], 1.0));
        let px = |y: usize| &c.pm.data()[(y * 40 + 20) * 4..(y * 40 + 20) * 4 + 4];
        assert_eq!(px(5), &[255, 0, 0, 255]); // above: untouched
        assert_eq!(px(20), &[0, 0, 255, 255]); // inside: drawn
        assert_eq!(px(33), &[0, 0, 0, 0]); // below: put back
    }
}

/// Pixels kept by `Canvas::save_outside` (device px boxes: x0, y0, x1, y1).
pub struct Outside {
    outer: (usize, usize, usize, usize),
    inner: (usize, usize, usize, usize),
    pixels: Vec<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lyrics and titles in Korean, Japanese, Chinese, Thai and Hindi find a real glyph
    /// (not the empty box). ISLAND_FONT_PNG=<file> saves them drawn, to look at.
    #[test]
    fn other_scripts() {
        let lines = ["너를 사랑해 오늘 밤", "君の名は ありがとう", "我爱你 月亮代表我的心", "ฉันรักเธอ", "मैं तुमसे प्यार करता हूँ", "Ánh trăng ♥ 🎵"];
        let mut c = Canvas::new(420.0, 30.0 * lines.len() as f32, 1.0);
        for (i, l) in lines.iter().enumerate() {
            for ch in l.chars().filter(|c| !c.is_whitespace()) {
                let g = c.glyph(ch);
                assert!(g.is_none() || g.is_some_and(|(_, id)| id.0 != 0), "no glyph for {ch:?} in {l}");
            }
            c.text(l, 10.0, 15.0 + 30.0 * i as f32, 18.0, 0.0, 0.5, [255, 255, 255], 1.0);
        }
        if let Ok(p) = std::env::var("ISLAND_FONT_PNG") {
            let _ = c.pm.save_png(p);
        }
    }
}

/// Add the wave to the panel before painting. The 1 px overlap must wind in the same
/// direction as the panel or the nonzero fill rule leaves a transparent seam.
pub fn join_wave(body: Option<Path>, outer: &[(f32, f32)], base: &[(f32, f32)]) -> Option<Path> {
    if outer.len() < 4 || base.len() != outer.len() {
        return body;
    }
    let mut pb = PathBuilder::new();
    pb.push_path(&body?);
    wave_curve(&mut pb,outer);
    for p in base.iter().rev() {
        pb.line_to(p.0, p.1);
    }
    pb.close();
    pb.finish()
}
