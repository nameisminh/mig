//! The converter sheet.

use super::*;

/// What the converter sheet shows.
#[derive(Clone, Debug)]
pub struct ConvView {
    /// the file's name, or "3 images", or "Clipboard image"
    pub label: String,
    pub opts: crate::convert::Opts,
    /// a clipboard image has no folder: it is saved in Downloads\mig
    pub to_downloads: bool,
    /// one video that can be cut shorter (trim)
    pub trim: bool,
    /// video / music, not images
    pub media: bool,
    /// PDFs: pictures of their pages, or their text
    pub pdf: bool,
}

/// The converter over the whole panel: format, size, quality, then Convert / Cancel.
pub(super) fn conv_sheet(c: &mut Canvas, cx: &Ctx, cv: &ConvView, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    use crate::convert::{FORMATS, MEDIA, PDF, TXT, quality_names, size_names};
    // everything under it is dimmed and does not react
    c.rrect(x, y, w, h, 48.0, BLACK, a * 0.72); // the open island's corner radius
    hits.add(x, y, w, h, Hit::ConvBlock);
    let (cw, ch) = (w - 28.0, 262.0);
    let (cx0, cy0) = (x + 14.0, y + (h - ch) / 2.0);
    c.rrect(cx0, cy0, cw, ch, 22.0, [28, 28, 32], a);
    let (lx, right) = (cx0 + 18.0, cx0 + cw - 18.0);
    ic(c, if cv.pdf { '\u{E8A5}' } else if cv.media { '\u{E8B2}' } else { IC_IMAGE }, "", lx + 9.0, cy0 + 28.0, 16.0, WHITE, a);
    let title = if cv.pdf { tr("Convert PDF", "Chuyển đổi PDF") } else if cv.media { tr("Convert video / music", "Đổi định dạng video / nhạc") } else { tr("Convert image", "Chuyển đổi ảnh") };
    c.text(title, lx + 26.0, cy0 + 22.0, 15.0, 0.0, 0.5, WHITE, a);
    let label = c.fit(&cv.label, 11.0, cw - if cv.trim { 150.0 } else { 62.0 });
    c.text(&label, lx + 26.0, cy0 + 40.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    if cv.trim {
        let label = tr("Cut…", "Cắt ngắn");
        let bw = c.text_width(label, 11.0) + 24.0;
        button_small(c, cx, label, right - bw, cy0 + 14.0, bw, Hit::ConvTrim, a, hits);
    }
    let o = cv.opts;
    let row = |c: &mut Canvas, mid: f32, name: &str, dim: f32| c.text(name, lx, mid, 12.0, 0.0, 0.5, WHITE, a * 0.8 * dim);
    let go_fmt;
    let note;
    if cv.pdf {
        use crate::convert::PDF_TO;
        let mid = cy0 + 76.0;
        row(c, mid, tr("Into", "Thành"), 1.0);
        let names = [tr("PNG pages", "Ảnh PNG"), tr("JPG pages", "Ảnh JPG"), tr("Text", "Chữ")];
        let f: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvPdf(i))).collect();
        segments(c, cx, right, mid, 72.0, &f, Setting::ConvPdf(o.pdf), a, hits);
        let txt = o.pdf == 2;
        let mid = cy0 + 112.0;
        row(c, mid, tr("Page width", "Độ rộng trang"), if txt { 0.45 } else { 1.0 });
        if txt {
            c.text(tr("Read at full size", "Đọc ở kích thước gốc"), right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = ["2000px", "1000px", "1920px", "1280px"];
            let s: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvSize(i))).collect();
            segments(c, cx, right, mid, 56.0, &s, Setting::ConvSize(o.size), a, hits);
        }
        let what = if txt {
            tr("The text read off each page, in a .txt file", "Đọc chữ trên từng trang, lưu ra file .txt")
        } else {
            tr("A picture of each page; several pages go in a folder", "Mỗi trang một ảnh; nhiều trang thì gom vào một thư mục")
        };
        let what = c.fit(what, 11.0, cw - 36.0);
        c.text(&what, lx, cy0 + 148.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
        note = tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên");
        go_fmt = PDF_TO[o.pdf.min(PDF_TO.len() - 1)];
    } else if cv.media {
        let mid = cy0 + 76.0;
        row(c, mid, tr("Format", "Định dạng"), 1.0);
        let f: Vec<(&str, Setting)> = MEDIA.iter().enumerate().map(|(i, n)| (*n, Setting::ConvMedia(i))).collect();
        let seg = ((right - lx - 66.0) / MEDIA.len() as f32).min(46.0);
        segments(c, cx, right, mid, seg, &f, Setting::ConvMedia(o.media), a, hits);
        let mid = cy0 + 112.0;
        // a GIF has one size and speed (convert::GIF_*): no quality to pick
        if o.media != crate::convert::GIF {
            row(c, mid, tr("Quality", "Chất lượng"), 1.0);
            let names = if o.media == 0 { ["1080p", "720p", "480p"] } else { quality_names() };
            let q: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvQuality(i))).collect();
            segments(c, cx, right, mid, 52.0, &q, Setting::ConvQuality(o.quality), a, hits);
        }
        let what = if o.media == crate::convert::GIF {
            tr("A looping clip: the first 20 s, 10 frames a second, 480 px", "Ảnh động lặp lại: 20 giây đầu, 10 hình/giây, 480 px")
        } else if o.media == 0 {
            // small enough to send: its size instead of a line of words
            let mid = cy0 + 148.0;
            row(c, mid, tr("Fit in", "Nén vừa"), 1.0);
            let names = [tr("Any size", "Tuỳ ý"), "10 MB", "25 MB", "50 MB"];
            let f: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvFit(i))).collect();
            segments(c, cx, right, mid, 58.0, &f, Setting::ConvFit(o.fit), a, hits);
            ""
        } else if o.media == 3 {
            tr("Only the sound, uncompressed (a big file)", "Chỉ lấy tiếng, không nén (file lớn)")
        } else if o.media == 4 {
            tr("Only the sound, lossless and smaller than WAV", "Chỉ lấy tiếng, không mất chất lượng, nhỏ hơn WAV")
        } else {
            tr("Only the sound, the picture is left out", "Chỉ lấy tiếng, bỏ phần hình")
        };
        let what = c.fit(what, 11.0, cw - 36.0);
        c.text(&what, lx, cy0 + 148.0, 11.0, 0.0, 0.5, WHITE, a * 0.6);
        note = if o.media == 0 && o.fit > 0 {
            tr("To send on Discord or by mail; a long one gets a smaller picture", "Để gửi Discord, email; video càng dài hình càng nhỏ")
        } else {
            tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên")
        };
        go_fmt = MEDIA[o.media.min(MEDIA.len() - 1)];
    } else {
        let mid = cy0 + 76.0;
        row(c, mid, tr("Format", "Định dạng"), 1.0);
        let seg = ((right - lx - 72.0) / FORMATS.len() as f32).min(56.0);
        let f: Vec<(&str, Setting)> = FORMATS.iter().enumerate().map(|(i, n)| (*n, Setting::ConvFormat(i))).collect();
        segments(c, cx, right, mid, seg, &f, Setting::ConvFormat(o.format), a, hits);
        let txt = o.format == TXT;
        // size: the text is always read from the full picture
        let mid = cy0 + 112.0;
        row(c, mid, tr("Size", "Kích thước"), if txt { 0.45 } else { 1.0 });
        if txt {
            c.text(tr("Read at full size", "Đọc ở kích thước gốc"), right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = size_names();
            let s: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvSize(i))).collect();
            segments(c, cx, right, mid, 52.0, &s, Setting::ConvSize(o.size), a, hits);
        }
        // quality: PNG keeps every pixel, TXT has none
        let mid = cy0 + 148.0;
        // (TIFF and BMP keep every pixel too)
        let none = matches!(o.format, 0 | crate::convert::TIFF | crate::convert::BMP) || txt;
        row(c, mid, tr("Quality", "Chất lượng"), if none { 0.45 } else { 1.0 });
        if none {
            let t = if txt { tr("Text only", "Chỉ có chữ") } else { tr("Keeps every pixel", "Giữ nguyên từng điểm ảnh") };
            c.text(t, right, mid, 11.0, 1.0, 0.5, WHITE, a * 0.4);
        } else {
            let names = quality_names();
            let mut q: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::ConvQuality(i))).collect();
            let mut chosen = Setting::ConvQuality(o.quality);
            // ... or whatever quality is under a size
            if o.format != PDF {
                q.extend([("1 MB", Setting::ConvImgFit(1)), ("200 K", Setting::ConvImgFit(2))]);
                if o.img_fit > 0 {
                    chosen = Setting::ConvImgFit(o.img_fit);
                }
            }
            segments(c, cx, right, mid, ((right - lx - 72.0) / q.len() as f32).min(52.0), &q, chosen, a, hits);
        }
        note = match o.format {
            1 | 2 if o.img_fit > 0 => tr("Under that size, to attach to a form or a mail", "Nhỏ hơn mức đó, để nộp hồ sơ hoặc gửi email"),
            PDF => tr("All the images in one PDF, a page each", "Các ảnh gộp thành một file PDF, mỗi ảnh một trang"),
            TXT => tr("The text in the image, saved as a .txt file", "Đọc chữ trong ảnh, lưu ra file .txt"),
            _ if cv.to_downloads => tr("Saved in Downloads\\mig, and put on the shelf", "Lưu vào Downloads\\mig và lên kệ"),
            _ => tr("Saved next to the original, which stays as it is", "Lưu cạnh file gốc, file gốc giữ nguyên"),
        };
        go_fmt = FORMATS[o.format.min(FORMATS.len() - 1)];
    }
    let note = c.fit(note, 11.0, cw - 36.0);
    c.text(&note, lx, cy0 + 180.0, 11.0, 0.0, 0.5, WHITE, a * 0.45);
    let bw = (cw - 36.0 - 10.0) / 2.0;
    let by = cy0 + ch - 54.0;
    button(c, cx, tr("Cancel", "Huỷ"), lx, by, bw, 36.0, Hit::ConvCancel, false, a, hits);
    let go = format!("{} {go_fmt}", tr("Convert to", "Đổi sang"));
    button(c, cx, &go, lx + bw + 10.0, by, bw, 36.0, Hit::ConvGo, true, a, hits);
}
