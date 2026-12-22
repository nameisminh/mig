//! The panel's frosted glass and picture backgrounds.

use super::*;

/// The background picture in the island's shape. Once the shape holds still for a frame
/// it is cut out once and stamped after that (~10x cheaper than filling with the picture).
/// The open panel's frosted glass (Settings → Look, on by default): what is on screen behind
/// the island's window, small and blurred, with a dark tint drawn over it. mig is left out of
/// screen captures, so the picture has the desktop and windows behind, not the island itself.
pub(crate) fn glass_on() -> bool {
    reg::get_bool("PanelGlass", true)
}
pub(crate) fn set_glass(on: bool) {
    reg::set_bool("PanelGlass", on);
}

/// The screen inside `r` (px), shrunk by `shrink` and blurred: a frosted-glass picture.
pub(super) fn frosted(r: RECT, shrink: i32) -> Option<tiny_skia::Pixmap> {
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = ((r.right - r.left) / shrink, (r.bottom - r.top) / shrink);
    if w < 4 || h < 4 {
        return None;
    }
    let mut px = vec![0u8; (w * h * 4) as usize];
    unsafe {
        let screen = GetDC(None);
        let dc = CreateCompatibleDC(Some(screen));
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let bmp = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok();
        let ok = if let Some(bmp) = bmp {
            let old = SelectObject(dc, bmp.into());
            // halftone: each small pixel the average of the screen's under it (a first blur)
            SetStretchBltMode(dc, HALFTONE);
            let done = StretchBlt(dc, 0, 0, w, h, Some(screen), r.left, r.top, r.right - r.left, r.bottom - r.top, SRCCOPY).as_bool();
            if done {
                std::ptr::copy_nonoverlapping(bits as *const u8, px.as_mut_ptr(), px.len());
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            done
        } else {
            false
        };
        let _ = DeleteDC(dc);
        ReleaseDC(None, screen);
        if !ok {
            return None;
        }
    }
    // three box blurs make a soft, even blur
    for _ in 0..3 {
        box_blur(&mut px, w as usize, h as usize, 3);
    }
    // BGRA → RGBA, all opaque
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    tiny_skia::Pixmap::from_vec(px, tiny_skia::IntSize::from_wh(w as u32, h as u32)?)
}

/// A box blur of radius `r`, across then down (4 bytes a pixel).
pub(super) fn box_blur(px: &mut [u8], w: usize, h: usize, r: usize) {
    let mut tmp = vec![0u8; px.len()];
    let pass = |src: &[u8], dst: &mut [u8], len: usize, lines: usize, at: &dyn Fn(usize, usize) -> usize| {
        for l in 0..lines {
            for ch in 0..3 {
                let mut sum = 0u32;
                let get = |i: isize| src[at(l, i.clamp(0, len as isize - 1) as usize) + ch] as u32;
                for i in -(r as isize)..=(r as isize) {
                    sum += get(i);
                }
                for i in 0..len {
                    dst[at(l, i) + ch] = (sum / (2 * r as u32 + 1)) as u8;
                    sum += get(i as isize + r as isize + 1);
                    sum -= get(i as isize - r as isize);
                }
            }
        }
    };
    pass(px, &mut tmp, w, h, &|l, i| (l * w + i) * 4);
    pass(&tmp, px, h, w, &|l, i| (i * w + l) * 4);
}

/// The gradient stays at its first color above the panel, including the entire wave.
pub(super) fn paint_classic_panel(c: &mut Canvas, shape: Option<tiny_skia::Path>, col: Rgb, y: f32, jy: f32) {
    let top = col.map(|v| (v as f32 + (255.0 - v as f32) * 0.07) as u8);
    c.fill_vgrad(shape, y, top, 1.0, (y + 90.0).min(jy), col, 1.0);
}

/// The frosted glass inside the island's outline: the blurred screen (stretched over the whole
/// window, where it was taken from), a dark tint over it so the words stay readable, and a
/// faint light at the top like the edge of a pane of glass.
pub(super) fn paint_glass(c: &mut Canvas, body: Option<&tiny_skia::Path>, glass: &tiny_skia::Pixmap, (ww, wh): (f32, f32), k: f32, y: f32) {
    let Some(body) = body else { return };
    c.fill_pixmap(Some(body.clone()), glass, (0.0, 0.0, ww, wh), k);
    // a light theme writes in dark letters, so its glass is milky rather than smoky
    match theme::glass_tint() {
        Some(bg) => c.fill(Some(body.clone()), bg, 0.78 * k),
        None => c.fill(Some(body.clone()), [14, 12, 20], setwin::glass() as f32 / 100.0 * k),
    }
    // Keep the light anchored to the panel, even when the tallest peak moves.
    c.fill_vgrad(Some(body.clone()), y, WHITE, 0.15 * k, y + 64.0, WHITE, 0.0);
    // The wave has its own rim. Stroking the joined path draws a seam at its base.
    if body.bounds().top() >= y - 0.5 {
        c.stroke_vgrad(Some(body.clone()), 1.3, y, WHITE, 0.55 * k, body.bounds().bottom(), WHITE, 0.16 * k);
    }
}

pub(super) fn paint_backdrop(c: &mut Canvas, cache: &mut (String, Option<(tiny_skia::Pixmap, i32, i32)>), shape: &tiny_skia::Path, pm: &std::rc::Rc<tiny_skia::Pixmap>, rect: (f32, f32, f32, f32), kind: usize, waving: bool) {
    // Two different waves can have identical bounds. Only cache the static outline.
    if waving {
        c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0);
        return;
    }
    let b = shape.bounds();
    let key = format!("{:p}|{kind}|{:.2}|{:.2}|{:.2}|{:.2}|{:?}|{}", std::rc::Rc::as_ptr(pm), b.left(), b.top(), b.width(), b.height(), rect, c.scale);
    match cache {
        (k, Some((sp, px, py))) if *k == key => c.stamp(sp, *px, *py),
        (k, _) if *k == key => {
            // the same shape twice in a row: cut it out for the frames to come
            cache.1 = c.pixmap_sprite(shape, pm, rect);
            match &cache.1 {
                Some((sp, px, py)) => c.stamp(sp, *px, *py),
                None => c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0),
            }
        }
        _ => {
            // still changing shape (opening, closing): fill straight from the picture
            *cache = (key, None);
            c.fill_pixmap(Some(shape.clone()), pm, rect, 1.0);
        }
    }
}
