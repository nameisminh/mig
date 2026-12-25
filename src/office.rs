//! The words of a document, for the preview: Word, Excel, PowerPoint, OpenDocument, EPUB and RTF.
//! Read here, so no Office is needed. What is written, with its pictures in their places, headings
//! and bold paragraphs; not the page's look.
//!
//! The readers give one long text. A line that begins with one of these letters (which no document
//! can hold) is more than plain words: `HEAD`, `BOLD`, `LABEL` (a slide's or a sheet's name), and
//! `PICTURE`: the picture's place in the file, then `|` and its width in inches (0: not said).

use std::collections::{HashMap, HashSet};

use tiny_skia::Pixmap;

use super::{MAX_TEXT, fit_pixmap, zip_take};
use crate::i18n::tr;

pub const EXT: &[&str] = &["docx", "docm", "dotx", "xlsx", "xlsm", "xltx", "pptx", "pptm", "ppsx", "odt", "ods", "odp", "epub", "rtf"];

/// The most taken from one part of the file (a sheet of a big workbook is this long).
const MAX_PART: usize = 48 << 20;
/// Rows shown of one sheet.
const MAX_ROWS: usize = 500;

const HEAD: char = '\u{1}';
const PICTURE: char = '\u{2}';
const BOLD: char = '\u{3}';
const LABEL: char = '\u{4}';

/// The longer side pictures are kept at (px), and the most memory they may take together.
const SIDE: u32 = 1280;
const MAX_PICTURES: usize = 96 << 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    Plain,
    Head,
    Bold,
    Label,
}

pub enum Block {
    /// one or more plain lines, or one line of another style
    Text(Style, String),
    /// a picture and its width in inches (0: by its own size)
    Picture(Pixmap, f32),
}

/// The document in blocks; None when it can't be read.
pub fn read(path: &str, ext: &str) -> Option<Vec<Block>> {
    let mut left = MAX_PICTURES;
    let mut seen: HashMap<String, Option<Pixmap>> = HashMap::new();
    Some(blocks(&text(path, ext)?, |name| {
        // (a logo on every slide is read once)
        let pm = seen.entry(name.to_string()).or_insert_with(|| picture(&zip_take(path, name)?)).clone()?;
        left = left.checked_sub(pm.data().len())?;
        Some(pm)
    }))
}

fn blocks(text: &str, mut picture: impl FnMut(&str) -> Option<Pixmap>) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for l in text.lines() {
        let mut ch = l.chars();
        let style = match ch.next() {
            Some(HEAD) => Style::Head,
            Some(BOLD) => Style::Bold,
            Some(LABEL) => Style::Label,
            Some(PICTURE) => {
                let (name, wide) = ch.as_str().rsplit_once('|').unwrap_or((ch.as_str(), "0"));
                out.push(match picture(name) {
                    Some(pm) => Block::Picture(pm, wide.parse().unwrap_or(0.0)),
                    None => Block::Text(Style::Label, tr("[a picture that can't be shown here]", "[ảnh này không hiện được ở đây]").into()),
                });
                continue;
            }
            _ => {
                match out.last_mut() {
                    Some(Block::Text(Style::Plain, t)) => {
                        t.push('\n');
                        t.push_str(l);
                    }
                    _ => out.push(Block::Text(Style::Plain, l.to_string())),
                }
                continue;
            }
        };
        out.push(Block::Text(style, ch.as_str().to_string()));
    }
    out
}

/// PNG, JPEG and all else Windows opens; EMF and WMF drawn.
fn picture(b: &[u8]) -> Option<Pixmap> {
    // (scaled down while it is read: a huge one never stands in memory whole)
    let (w, h, px) = metafile(b).or_else(|| crate::convert::decode(b, 3).ok())?;
    fit_pixmap(w, h, &px, SIDE)
}

/// Windows' drawings (EMF, and WMF as Office keeps it), on white.
fn metafile(b: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::System::DataExchange::{METAFILEPICT, SetWinMetaFileBits};
    unsafe {
        let file = if b.get(..4)? == [1, 0, 0, 0] && b.get(40..44)? == b" EMF" {
            SetEnhMetaFileBits(b)
        } else if b.starts_with(&[0xD7, 0xCD, 0xC6, 0x9A]) {
            // its box and how many units an inch has stand before it
            let n = |i: usize| i16::from_le_bytes([b[i], b[i + 1]]) as i32;
            let body = b.get(22..)?;
            let inch = (n(14) as u16 as i32).max(1);
            let size = METAFILEPICT { mm: MM_ANISOTROPIC.0, xExt: (n(10) - n(6)).abs() * 2540 / inch, yExt: (n(12) - n(8)).abs() * 2540 / inch, ..Default::default() };
            SetWinMetaFileBits(body, None, Some(&size))
        } else {
            return None;
        };
        if file.is_invalid() {
            return None;
        }
        let mut head = ENHMETAHEADER::default();
        GetEnhMetaFileHeader(file, size_of::<ENHMETAHEADER>() as u32, Some(&mut head));
        // its frame, in hundredths of a millimeter, at 150 dots an inch
        let f = head.rclFrame;
        let (fw, fh) = ((f.right as f64 - f.left as f64).max(1.0), (f.bottom as f64 - f.top as f64).max(1.0));
        let k = (150.0 / 2540.0f64).min(SIDE as f64 / fw.max(fh));
        let (w, h) = (((fw * k) as i32).max(1), ((fh * k) as i32).max(1));
        let dc = CreateCompatibleDC(None);
        let bmi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut();
        let out = CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok().map(|bmp| {
            let old = SelectObject(dc, bmp.into());
            let r = RECT { left: 0, top: 0, right: w, bottom: h };
            FillRect(dc, &r, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let _ = PlayEnhMetaFile(dc, file, &r);
            let _ = GdiFlush();
            let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
            (w as u32, h as u32, px)
        });
        let _ = DeleteDC(dc);
        let _ = DeleteEnhMetaFile(Some(file));
        out
    }
}

/// The document's text, marked as above; None when it can't be read.
fn text(path: &str, ext: &str) -> Option<String> {
    let part = |name: &str| zip_take(path, name).filter(|b| b.len() <= MAX_PART).map(|b| String::from_utf8_lossy(&b).into_owned());
    let out = match ext {
        "docx" | "docm" | "dotx" => word(&part("word/document.xml")?, &links(part("word/_rels/document.xml.rels"), "word"), &heads(part("word/styles.xml"))),
        "xlsx" | "xlsm" | "xltx" => excel(&part)?,
        "pptx" | "pptm" | "ppsx" => slides(&part)?,
        "odt" | "ods" | "odp" => open_document(&part("content.xml")?),
        "epub" => book(&part)?,
        _ => {
            use std::io::Read;
            let mut b = Vec::new();
            std::fs::File::open(path).ok()?.take(MAX_PART as u64).read_to_end(&mut b).ok()?;
            b.starts_with(b"{\\rtf").then(|| rtf(&b))?
        }
    };
    Some(tidy(&whole(&out)))
}

/// Letters and their marks as one ("o" + "\u{300}" -> "ò"): old Vietnamese files keep them apart.
fn whole(s: &str) -> String {
    use windows::Win32::Globalization::{NormalizationC, NormalizeString};
    if !s.chars().any(|c| ('\u{300}'..'\u{370}').contains(&c)) {
        return s.to_string();
    }
    let from: Vec<u16> = s.encode_utf16().collect();
    let mut to = vec![0u16; from.len() + 16];
    let n = unsafe { NormalizeString(NormalizationC, &from, Some(&mut to)) };
    if n > 0 { String::from_utf16_lossy(&to[..n as usize]) } else { s.to_string() }
}

/// Is it a document locked with a password? (Office wraps those in its old file format.)
pub fn locked(path: &str) -> bool {
    use std::io::Read;
    let mut b = [0u8; 8];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]
}

/// No spaces at line ends, and never more than one empty line.
fn tidy(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut empty = 0;
    for l in s.lines().map(str::trim_end) {
        empty = if l.is_empty() { empty + 1 } else { 0 };
        if empty < 2 && !(out.is_empty() && l.is_empty()) {
            out.push_str(l);
            out.push('\n');
        }
    }
    out.truncate(out.trim_end().len());
    out
}

/// Long enough: the preview stops there. (bytes, so a little past it)
fn full(s: &str) -> bool {
    s.len() > MAX_TEXT * 4
}

// ---------------------------------------------------------------- XML

#[derive(Debug, PartialEq)]
enum Bit<'a> {
    /// a tag's name without its prefix, what stands in it, and whether it closes itself
    Open(&'a str, &'a str, bool),
    Close(&'a str),
    Text(&'a str),
}

struct Xml<'a>(&'a str);

impl<'a> Iterator for Xml<'a> {
    type Item = Bit<'a>;
    fn next(&mut self) -> Option<Bit<'a>> {
        loop {
            let s = self.0;
            if s.is_empty() {
                return None;
            }
            if !s.starts_with('<') {
                let end = s.find('<').unwrap_or(s.len());
                self.0 = &s[end..];
                return Some(Bit::Text(&s[..end]));
            }
            if let Some(r) = s.strip_prefix("<![CDATA[") {
                let end = r.find("]]>").unwrap_or(r.len());
                self.0 = r.get(end + 3..).unwrap_or("");
                return Some(Bit::Text(&r[..end]));
            }
            let stop = if s.starts_with("<!--") { "-->" } else { ">" };
            let Some(end) = s.find(stop) else {
                self.0 = "";
                return None;
            };
            let tag = &s[1..end];
            self.0 = &s[end + stop.len()..];
            if tag.starts_with(['?', '!']) {
                continue;
            }
            let short = |n: &'a str| n.rsplit(':').next().unwrap_or(n);
            if let Some(n) = tag.strip_prefix('/') {
                return Some(Bit::Close(short(n.trim())));
            }
            let own = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let (name, rest) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
            return Some(Bit::Open(short(name), rest, own));
        }
    }
}

/// An attribute by its name (with its prefix, if it has one).
fn attr<'a>(rest: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(i) = rest[from..].find(name).map(|i| i + from) {
        let after = rest[i + name.len()..].trim_start();
        if (i == 0 || rest[..i].ends_with(char::is_whitespace)) && after.starts_with('=') {
            let v = after[1..].trim_start();
            let q = v.chars().next().filter(|q| matches!(q, '"' | '\''))?;
            return v[1..].split(q).next();
        }
        from = i + name.len();
    }
    None
}

/// "&amp;" and the like, back to what they stand for.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let ch = end.and_then(|e| {
            let n = &rest[1..e];
            match n {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => {
                    let n = n.strip_prefix('#')?;
                    let code = n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(code).filter(|c| *c >= ' ' || matches!(c, '\t' | '\n' | '\r'))
                }
            }
        });
        match (ch, end) {
            (Some(ch), Some(e)) => {
                out.push(ch);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out + rest
}

/// What a part links to: id -> its place in the file. `base`: the folder of the part.
fn links(xml: Option<String>, base: &str) -> HashMap<String, String> {
    let xml = xml.unwrap_or_default();
    Xml(&xml)
        .filter_map(|b| match b {
            Bit::Open("Relationship", r, _) => Some((attr(r, "Id")?.to_string(), join(base, &plain(attr(r, "Target")?)))),
            _ => None,
        })
        .collect()
}

/// `links` of a part, from the file that stands beside it: "a/b.xml" -> "a/_rels/b.xml.rels".
fn beside(part: &dyn Fn(&str) -> Option<String>, file: &str) -> HashMap<String, String> {
    let (dir, name) = file.rsplit_once('/').unwrap_or(("", file));
    links(part(&format!("{dir}/_rels/{name}.rels")), dir)
}

fn join(base: &str, to: &str) -> String {
    let mut parts: Vec<&str> = if to.starts_with('/') { Vec::new() } else { base.split('/').filter(|p| !p.is_empty()).collect() };
    for p in to.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

// ---------------------------------------------------------------- Word, PowerPoint

/// Word's own headings, by the ids its paragraphs name them with (the names are English in every
/// language, the ids are not).
fn heads(styles: Option<String>) -> HashSet<String> {
    let xml = styles.unwrap_or_default();
    let mut id = "";
    let mut out = HashSet::new();
    for b in Xml(&xml) {
        match b {
            Bit::Open("style", r, _) => id = attr(r, "w:styleId").unwrap_or(""),
            Bit::Open("name", r, _) => {
                let n = attr(r, "w:val").unwrap_or("").to_ascii_lowercase();
                if n == "title" || n.starts_with("heading ") {
                    out.insert(id.to_string());
                }
            }
            _ => {}
        }
    }
    out
}

/// A picture's own line.
fn put(out: &mut String, file: &str, wide: f32) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    out.push_str(&format!("{PICTURE}{file}|{wide:.2}\n"));
}

/// Paragraphs of Word's or PowerPoint's XML; a table's row on one line, its cells apart by " | ".
/// `to`: what the part links to; `heads`: the styles that are headings.
fn word(xml: &str, to: &HashMap<String, String>, heads: &HashSet<String>) -> String {
    let off = |r: &str| matches!(attr(r, "w:val"), Some("0" | "false"));
    let mut out = String::new();
    let (mut said, mut cells, mut skip) = (false, 0, 0);
    // this paragraph: where it began, a heading, all of it bold so far; this run: bold
    let (mut from, mut head, mut all, mut run, mut bold) = (0usize, false, true, false, false);
    let (mut title, mut wide) = (false, 0.0f32);
    for b in Xml(xml) {
        match b {
            // the same words again, for old versions of Office
            Bit::Open("Fallback", _, false) => skip += 1,
            Bit::Close("Fallback") => skip -= 1,
            _ if skip > 0 => {}
            // (PowerPoint: the box of a slide's title)
            Bit::Open("ph", r, _) => title = matches!(attr(r, "type"), Some("title" | "ctrTitle")),
            Bit::Close("sp") => title = false,
            Bit::Open("p", _, false) => (from, head, all, run) = (out.len(), title, true, false),
            Bit::Open("pStyle", r, _) => head |= attr(r, "w:val").is_some_and(|v| heads.contains(v)),
            Bit::Open("r", _, false) => (run, bold) = (true, false),
            Bit::Close("r") => run = false,
            Bit::Open("b", r, _) if run => bold = !off(r),
            Bit::Open("rPr", r, _) if run => bold |= attr(r, "b") == Some("1"),
            Bit::Open("t", _, false) => said = true,
            Bit::Close("t") => said = false,
            Bit::Text(s) if said => {
                all &= bold || s.trim().is_empty();
                out.push_str(&plain(s));
            }
            Bit::Open("tab", r, _) if r.is_empty() => out.push('\t'),
            Bit::Open("br" | "cr", ..) => out.push('\n'),
            Bit::Open("numPr", ..) => out.push_str("• "),
            // (914,400 to the inch)
            Bit::Open("extent", r, _) => wide = attr(r, "cx").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0) / 914_400.0,
            Bit::Open("blip", r, _) => {
                if let Some(f) = attr(r, "r:embed").and_then(|i| to.get(i)) {
                    put(&mut out, f, std::mem::take(&mut wide));
                    from = out.len();
                }
            }
            Bit::Open("imagedata", r, _) => {
                if let Some(f) = attr(r, "r:id").and_then(|i| to.get(i)) {
                    put(&mut out, f, 0.0);
                    from = out.len();
                }
            }
            Bit::Open("tc", _, false) => cells += 1,
            Bit::Close("tc") => {
                cells -= 1;
                out.truncate(out.trim_end_matches([' ', '\t']).len());
                if !out.ends_with('\n') {
                    out.push_str(" | ");
                }
            }
            Bit::Close("tr") => {
                out.truncate(out.trim_end_matches([' ', '|']).len());
                if !out.ends_with('\n') {
                    out.push('\n');
                }
            }
            Bit::Close("p") => {
                if cells == 0 && (head || all) && out.get(from..).is_some_and(|p| !p.trim().is_empty() && !p.trim().contains('\n')) {
                    out.insert(from, if head { HEAD } else { BOLD });
                }
                // (after a picture alone its line has ended already)
                if !(from > 0 && from == out.len() && out[..from].lines().last().is_some_and(|l| l.starts_with(PICTURE))) {
                    out.push(if cells > 0 { ' ' } else { '\n' });
                }
                (from, all) = (out.len(), true);
            }
            _ => {}
        }
        if full(&out) {
            break;
        }
    }
    out
}


fn slides(part: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let deck = part("ppt/presentation.xml")?;
    let to = links(part("ppt/_rels/presentation.xml.rels"), "ppt");
    let mut out = String::new();
    // (the order they are shown in, not that of their file names)
    let list = Xml(&deck).filter_map(|b| match b {
        Bit::Open("sldId", r, _) => to.get(attr(r, "r:id")?),
        _ => None,
    });
    for (i, file) in list.enumerate() {
        out += &format!("{LABEL}{} {}\n{}\n\n", tr("Slide", "Trang"), i + 1, word(&part(file).unwrap_or_default(), &beside(part, file), &HashSet::new()).trim_matches([' ', '\n']));
        if full(&out) {
            break;
        }
    }
    Some(out)
}

// ---------------------------------------------------------------- Excel

/// "BC12" -> 54: which column a cell is in, from 0.
fn column(cell: &str) -> usize {
    cell.bytes().take_while(u8::is_ascii_alphabetic).fold(0usize, |n, c| n.saturating_mul(26).saturating_add((c.to_ascii_uppercase() - b'A') as usize + 1)).saturating_sub(1)
}

/// Day `n` of Excel's calendar, with the time when it has one: "22/12/2026 08:30".
fn day(n: f64, from_1904: bool) -> Option<String> {
    let n = if from_1904 { n + 1462.0 } else { n };
    if !(0.0..2_958_466.0).contains(&n) {
        return None;
    }
    let minutes = (n.fract() * 1440.0).round() as u32;
    let time = format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60);
    if n < 1.0 {
        return Some(time);
    }
    // (Excel believes there was a 29 February 1900)
    let days = n as i64 - 25_569 + (n < 60.0) as i64;
    // days since 1970 to a date (Howard Hinnant's civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let date = format!("{d:02}/{m:02}/{}", yoe + era * 400 + (m <= 2) as i64);
    Some(if minutes == 0 { date } else { format!("{date} {time}") })
}

/// Is a number written this way a date or a time?
fn is_date(code: &str) -> bool {
    // (not what is quoted, escaped or in brackets: [Red], "days")
    let (mut quote, mut bracket, mut skip) = (false, false, false);
    code.chars().any(|c| {
        if std::mem::take(&mut skip) {
            return false;
        }
        match c {
            '"' => quote = !quote,
            '\\' | '_' if !quote => skip = true,
            '[' if !quote => bracket = true,
            ']' if !quote => bracket = false,
            _ => return !quote && !bracket && matches!(c, 'd' | 'D' | 'y' | 'Y' | 'm' | 'M' | 'h' | 'H'),
        }
        false
    })
}

fn excel(part: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let book = part("xl/workbook.xml")?;
    let to = links(part("xl/_rels/workbook.xml.rels"), "xl");
    // the words of all sheets, once each
    let mut words: Vec<String> = Vec::new();
    let xml = part("xl/sharedStrings.xml").unwrap_or_default();
    let (mut said, mut sound) = (false, false);
    for b in Xml(&xml) {
        match b {
            Bit::Open("si", ..) => {
                words.push(String::new());
                (said, sound) = (false, false);
            }
            // (how a Japanese word is read, beside it)
            Bit::Open("rPh", _, false) => sound = true,
            Bit::Close("rPh") => sound = false,
            Bit::Open("t", _, false) => said = true,
            Bit::Close("t") => said = false,
            Bit::Text(s) if said && !sound => {
                if let Some(w) = words.last_mut() {
                    w.push_str(&plain(s));
                }
            }
            _ => {}
        }
    }
    // which cell styles are dates
    let xml = part("xl/styles.xml").unwrap_or_default();
    let mut codes: HashMap<u32, bool> = HashMap::new();
    let (mut dates, mut inside) = (Vec::new(), false);
    for b in Xml(&xml) {
        match b {
            Bit::Open("numFmt", r, _) => {
                if let (Some(id), Some(code)) = (attr(r, "numFmtId").and_then(|v| v.parse().ok()), attr(r, "formatCode")) {
                    codes.insert(id, is_date(&plain(code)));
                }
            }
            Bit::Open("cellXfs", _, false) => inside = true,
            Bit::Close("cellXfs") => inside = false,
            Bit::Open("xf", r, _) if inside => {
                let id: u32 = attr(r, "numFmtId").and_then(|v| v.parse().ok()).unwrap_or(0);
                dates.push(codes.get(&id).copied().unwrap_or(matches!(id, 14..=22 | 27..=36 | 45..=47 | 50..=58)));
            }
            _ => {}
        }
    }
    let old = Xml(&book).any(|b| matches!(b, Bit::Open("workbookPr", r, _) if matches!(attr(r, "date1904"), Some("1" | "true"))));
    let sheets: Vec<(String, &String)> = Xml(&book)
        .filter_map(|b| match b {
            Bit::Open("sheet", r, _) => Some((plain(attr(r, "name")?), to.get(attr(r, "r:id")?)?)),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    for (name, file) in &sheets {
        let Some(xml) = part(file) else { continue };
        out += &format!("{LABEL}{name}\n");
        let mut rows = 0;
        let mut row: Vec<String> = Vec::new();
        let (mut at, mut kind, mut style, mut said) = (0, "", 0usize, false);
        let mut value = String::new();
        for b in Xml(&xml) {
            match b {
                Bit::Open("row", ..) => row.clear(),
                Bit::Open("c", r, _) => {
                    at = attr(r, "r").map_or(row.len(), column);
                    kind = attr(r, "t").unwrap_or("");
                    style = attr(r, "s").and_then(|v| v.parse().ok()).unwrap_or(0);
                    value.clear();
                }
                Bit::Open("v" | "t", _, false) => said = true,
                Bit::Close("v" | "t") => said = false,
                Bit::Text(s) if said => value.push_str(&plain(s)),
                Bit::Close("c") if !value.is_empty() => {
                    let v = std::mem::take(&mut value);
                    let v = match kind {
                        "s" => v.trim().parse::<usize>().ok().and_then(|i| words.get(i).cloned()).unwrap_or_default(),
                        "b" => if v == "1" { "TRUE".into() } else { "FALSE".into() },
                        "" | "n" => match v.parse::<f64>() {
                            Ok(n) if dates.get(style) == Some(&true) => day(n, old).unwrap_or(v),
                            // 0.30000000000000004 -> 0.3
                            Ok(n) if v.len() > 12 && n.abs() < 1e15 => format!("{}", (n * 1e9).round() / 1e9),
                            _ => v,
                        },
                        _ => v,
                    };
                    // (a far cell on an empty row does not push it off the page)
                    if at < 200 {
                        row.resize(row.len().max(at + 1), String::new());
                        row[at] = v.replace('\n', " ");
                    }
                }
                Bit::Close("row") => {
                    let line = row.join(" | ");
                    let line = line.trim_end_matches([' ', '|']);
                    if !line.is_empty() {
                        rows += 1;
                        if rows > MAX_ROWS {
                            out += "…\n";
                            break;
                        }
                        out += line;
                        out.push('\n');
                    }
                }
                _ => {}
            }
            if full(&out) {
                return Some(out);
            }
        }
        // its pictures lie over the cells: after them here
        for f in beside(part, file).values().filter(|f| f.contains("/drawing")) {
            let mut all: Vec<String> = beside(part, f).into_values().filter(|f| f.contains("/media/")).collect();
            all.sort();
            all.iter().for_each(|f| put(&mut out, f, 0.0));
        }
        out.push('\n');
    }
    Some(out)
}

// ---------------------------------------------------------------- OpenDocument, EPUB

fn open_document(xml: &str) -> String {
    let xml = xml.find("<office:body").map_or(xml, |i| &xml[i..]);
    let mut out = String::new();
    let (mut said, mut cells, mut skip, mut pages) = (0, 0, 0, 0);
    for b in Xml(xml) {
        match b {
            Bit::Open("annotation" | "tracked-changes", _, false) => skip += 1,
            Bit::Close("annotation" | "tracked-changes") => skip -= 1,
            _ if skip > 0 => {}
            Bit::Open("page", ..) => {
                pages += 1;
                out += &format!("\n{LABEL}{} {pages}\n", tr("Slide", "Trang"));
            }
            Bit::Open("table", r, false) => {
                if let Some(n) = attr(r, "table:name").filter(|_| xml.starts_with("<office:body><office:spreadsheet")) {
                    out += &format!("\n{LABEL}{}\n", plain(n));
                }
            }
            Bit::Open(t @ ("p" | "h"), _, false) => {
                said += 1;
                if t == "h" && cells == 0 {
                    out.push(HEAD);
                }
            }
            Bit::Open("image", r, _) => {
                if let Some(f) = attr(r, "xlink:href") {
                    put(&mut out, &plain(f), 0.0);
                }
            }
            Bit::Close("p" | "h") => {
                said -= 1;
                out.push(if cells > 0 { ' ' } else { '\n' });
            }
            Bit::Text(s) if said > 0 => out.push_str(&plain(s)),
            Bit::Open("s", r, _) => out.push_str(&" ".repeat(attr(r, "text:c").and_then(|n| n.parse().ok()).unwrap_or(1usize).min(80))),
            Bit::Open("tab", ..) => out.push('\t'),
            Bit::Open("line-break", ..) => out.push('\n'),
            Bit::Open("list-item", _, false) => out.push_str("• "),
            Bit::Open("table-cell" | "covered-table-cell", r, own) => {
                let blank = attr(r, "table:number-columns-repeated").and_then(|n| n.parse().ok()).unwrap_or(1usize);
                if own {
                    out.push_str(&" | ".repeat(blank.min(50)));
                } else {
                    cells += 1;
                }
            }
            Bit::Close("table-cell" | "covered-table-cell") => {
                cells -= 1;
                out.truncate(out.trim_end_matches(' ').len());
                out.push_str(" | ");
            }
            Bit::Close("table-row") => {
                out.truncate(out.trim_end_matches([' ', '|']).len());
                out.push('\n');
            }
            _ => {}
        }
        if full(&out) {
            break;
        }
    }
    out
}

fn book(part: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let meta = part("META-INF/container.xml")?;
    let opf = Xml(&meta).find_map(|b| match b {
        Bit::Open("rootfile", r, _) => attr(r, "full-path").map(plain),
        _ => None,
    })?;
    let xml = part(&opf)?;
    let base = opf.rsplit_once('/').map_or("", |p| p.0);
    let files: HashMap<&str, String> = Xml(&xml)
        .filter_map(|b| match b {
            Bit::Open("item", r, _) => Some((attr(r, "id")?, join(base, &unescape(&plain(attr(r, "href")?))))),
            _ => None,
        })
        .collect();
    let mut out = String::new();
    for b in Xml(&xml) {
        if let Bit::Open("itemref", r, _) = b {
            if let Some(page) = attr(r, "idref").and_then(|i| files.get(i)).and_then(|f| Some((f, part(f)?))) {
                out += &web(&page.1, page.0.rsplit_once('/').map_or("", |p| p.0));
                out.push_str("\n\n");
            }
        }
        if full(&out) {
            break;
        }
    }
    Some(out)
}

/// "%20" -> " ".
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b.get(i + 1..i + 3).filter(|_| b[i] == b'%').and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()) {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The words of a book's page.
fn web(xml: &str, base: &str) -> String {
    let mut out = String::new();
    let mut skip = 0;
    for b in Xml(xml) {
        match b {
            Bit::Open("head" | "style" | "script", _, false) => skip += 1,
            Bit::Close("head" | "style" | "script") => skip -= 1,
            _ if skip > 0 => {}
            Bit::Text(s) => {
                // line breaks of the file itself are only spaces
                let s = plain(s);
                for w in s.split_inclusive(char::is_whitespace) {
                    let word = w.trim_end();
                    out.push_str(word);
                    if word.len() != w.len() && !out.ends_with(|c: char| c.is_whitespace() || c == HEAD) {
                        out.push(' ');
                    }
                }
            }
            Bit::Open("h1" | "h2" | "h3", _, false) => {
                out.push('\n');
                out.push(HEAD);
            }
            Bit::Open("img" | "image", r, _) => {
                if let Some(f) = attr(r, "src").or_else(|| attr(r, "xlink:href")).or_else(|| attr(r, "href")) {
                    put(&mut out, &join(base, &unescape(&plain(f))), 0.0);
                }
            }
            Bit::Open("li", ..) => out.push_str("\n• "),
            Bit::Open("br", ..) => out.push('\n'),
            Bit::Close("p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote") => out.push_str("\n\n"),
            Bit::Close("div" | "tr" | "li") => out.push('\n'),
            Bit::Close("td" | "th") => out.push_str(" | "),
            _ => {}
        }
    }
    out
}

// ---------------------------------------------------------------- RTF

fn rtf(b: &[u8]) -> String {
    use windows::Win32::Globalization::{MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
    let mut out: Vec<u16> = Vec::new();
    // each group: its text is not the document's (fonts, colors, pictures), letters after a \u to skip
    let mut groups: Vec<(bool, usize)> = vec![(false, 1)];
    let mut page = 1252u32;
    let mut bytes: Vec<u8> = Vec::new();
    let (mut i, mut skip) = (0, 0usize);
    fn flush(bytes: &mut Vec<u8>, page: u32, out: &mut Vec<u16>) {
        if !bytes.is_empty() {
            let mut w = vec![0u16; bytes.len() * 2];
            let n = unsafe { MultiByteToWideChar(page, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut w)) };
            out.extend_from_slice(&w[..n.max(0) as usize]);
            bytes.clear();
        }
    }
    while i < b.len() && out.len() < MAX_TEXT * 2 {
        let c = b[i];
        i += 1;
        let hidden = groups.last().is_none_or(|g| g.0);
        match c {
            b'{' => {
                let g = groups.last().copied().unwrap_or((false, 1));
                groups.push(g);
                skip = 0;
            }
            b'}' => {
                groups.pop();
                skip = 0;
            }
            b'\r' | b'\n' => {}
            b'\\' => {
                let Some(&n) = b.get(i) else { break };
                if !n.is_ascii_alphabetic() {
                    i += 1;
                    let ch = match n {
                        b'\'' => {
                            let v = b.get(i..i + 2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok());
                            i += 2;
                            v
                        }
                        b'*' => {
                            if let Some(g) = groups.last_mut() {
                                g.0 = true;
                            }
                            None
                        }
                        b'~' => Some(b' '),
                        b'\\' | b'{' | b'}' => Some(n),
                        b'\r' | b'\n' => Some(b'\n'),
                        _ => None,
                    };
                    if let Some(ch) = ch {
                        if skip > 0 {
                            skip -= 1;
                        } else if !hidden {
                            bytes.push(ch);
                        }
                    }
                    continue;
                }
                let from = i;
                while b.get(i).is_some_and(u8::is_ascii_alphabetic) {
                    i += 1;
                }
                let word = &b[from..i];
                let from = i;
                if b.get(i) == Some(&b'-') {
                    i += 1;
                }
                while b.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                let num: Option<i32> = std::str::from_utf8(&b[from..i]).ok().and_then(|n| n.parse().ok());
                if b.get(i) == Some(&b' ') {
                    i += 1;
                }
                match word {
                    b"ansicpg" => page = num.unwrap_or(1252) as u32,
                    b"uc" => {
                        if let Some(g) = groups.last_mut() {
                            g.1 = num.unwrap_or(1).max(0) as usize;
                        }
                    }
                    b"bin" => i += num.unwrap_or(0).max(0) as usize,
                    b"fonttbl" | b"colortbl" | b"stylesheet" | b"info" | b"pict" | b"object" | b"header" | b"footer" | b"headerl" | b"headerr" | b"headerf" | b"footerl" | b"footerr" | b"footerf" | b"fldinst" | b"listtext" | b"pntext" => {
                        if let Some(g) = groups.last_mut() {
                            g.0 = true;
                        }
                    }
                    _ if hidden => {}
                    b"u" => {
                        flush(&mut bytes, page, &mut out);
                        out.push(num.unwrap_or(63) as u16);
                        skip = groups.last().map_or(1, |g| g.1);
                    }
                    b"par" | b"line" | b"row" | b"sect" => bytes.push(b'\n'),
                    b"tab" => bytes.push(b'\t'),
                    b"cell" => bytes.extend_from_slice(b" | "),
                    b"bullet" | b"emdash" | b"endash" | b"lquote" | b"rquote" | b"ldblquote" | b"rdblquote" => {
                        flush(&mut bytes, page, &mut out);
                        let c = match word {
                            b"bullet" => '•',
                            b"emdash" => '—',
                            b"endash" => '–',
                            b"lquote" => '‘',
                            b"rquote" => '’',
                            b"ldblquote" => '“',
                            _ => '”',
                        };
                        out.push(c as u16);
                    }
                    _ => {}
                }
            }
            _ if skip > 0 => skip -= 1,
            _ if !hidden => bytes.push(c),
            _ => {}
        }
        // (letters of two bytes stay together: only cut at a plain one)
        if bytes.len() > 4096 && c < 128 {
            flush(&mut bytes, page, &mut out);
        }
    }
    flush(&mut bytes, page, &mut out);
    String::from_utf16_lossy(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_letter_with_a_list_and_a_table() {
        let xml = r#"<?xml version="1.0"?><w:document><w:body><w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs></w:pPr><w:r><w:t>Kính gửi anh</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; chị</w:t></w:r></w:p>
            <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>một</w:t><w:tab/><w:t>hai</w:t></w:r><w:del><w:r><w:delText>đã xoá</w:delText></w:r></w:del></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>Tên</w:t></w:r></w:p></w:tc><w:tc><w:p/><w:p><w:r><w:t>Giá</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>Bút</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>5&#x20AB;</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            <mc:AlternateContent><mc:Choice><w:p><w:r><w:t>khung</w:t></w:r></w:p></mc:Choice><mc:Fallback><w:p><w:r><w:t>khung</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent></w:body></w:document>"#;
        assert_eq!(tidy(&word(xml, &HashMap::new(), &HashSet::new())), "Kính gửi anh & chị\n• một\thai\nTên | Giá\nBút | 5₫\nkhung");
    }

    #[test]
    fn pictures_headings_and_bold() {
        let to = links(Some(r#"<Relationships><Relationship Id="rId5" Target="media/image1.png"/><Relationship Id="rId6" Target="media/image2.emf"/></Relationships>"#.into()), "word");
        let heads = heads(Some(r#"<w:styles><w:style w:styleId="u1"><w:name w:val="heading 1"/></w:style><w:style w:styleId="a"><w:name w:val="Normal"/></w:style></w:styles>"#.into()));
        let xml = r#"<w:p><w:pPr><w:pStyle w:val="u1"/><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>Mở đầu</w:t></w:r></w:p><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>đậm</w:t></w:r></w:p><w:p><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>thường</w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t> đậm</w:t></w:r></w:p>
            <w:p><w:r><w:t>trước</w:t><w:drawing><wp:inline><wp:extent cx="1828800" cy="914400"/><a:graphic><pic:blipFill><a:blip r:embed="rId5"><a:extLst/></a:blip></pic:blipFill></a:graphic></wp:inline></w:drawing><w:t>sau</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:pict><v:imagedata r:id="rId6"/></w:pict></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>chú thích</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
        let s = tidy(&word(xml, &to, &heads));
        assert_eq!(s, "\u{1}Mở đầu\n\u{3}đậm\nthường đậm\ntrước\n\u{2}word/media/image1.png|2.00\nsau\n\u{2}word/media/image2.emf|0.00\nchú thích");
        let pm = Pixmap::new(4, 2).unwrap();
        let b = blocks(&s, |n| n.ends_with(".png").then(|| pm.clone()));
        let kinds: Vec<&str> = b.iter().map(|b| match b { Block::Text(Style::Head, _) => "head", Block::Text(Style::Bold, _) => "bold", Block::Text(Style::Label, _) => "label", Block::Text(..) => "text", Block::Picture(_, w) => if *w == 2.0 { "picture" } else { "?" } }).collect();
        assert_eq!(kinds, ["head", "bold", "text", "picture", "text", "label", "text"]);
        // a document can't write these marks itself
        assert_eq!(plain("&#2;a&#x1;"), "&#2;a&#x1;");
    }

    #[test]
    fn a_workbook() {
        let part = |n: &str| {
            Some(match n {
                "xl/workbook.xml" => r#"<workbook><sheets><sheet name="Chi &amp; thu" sheetId="1" r:id="rId2"/></sheets></workbook>"#,
                "xl/_rels/workbook.xml.rels" => r#"<Relationships><Relationship Id="rId2" Target="worksheets/sheet7.xml"/></Relationships>"#,
                "xl/sharedStrings.xml" => r#"<sst><si><t>Ngày</t></si><si><r><t>Số </t></r><r><t>tiền</t></r><rPh><t>x</t></rPh></si></sst>"#,
                "xl/styles.xml" => r##"<styleSheet><numFmts><numFmt numFmtId="170" formatCode="dd\-mmm&quot; năm &quot;yyyy"/><numFmt numFmtId="171" formatCode="#,##0 &quot;đồng&quot;[Red]"/></numFmts><cellStyleXfs><xf numFmtId="14"/></cellStyleXfs><cellXfs><xf numFmtId="0"/><xf numFmtId="170"/><xf numFmtId="171"/><xf numFmtId="22"/></cellXfs></styleSheet>"##,
                "xl/worksheets/sheet7.xml" => r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1" t="s"><v>1</v></c></row><row r="2"><c r="A2" s="1"><v>46378</v></c><c r="B2"/><c r="C2" s="2"><f>1+2</f><v>0.30000000000000004</v></c><c r="D2" t="b"><v>1</v></c></row><row r="3"><c r="A3" s="3"><v>46378.354166666664</v></c><c r="B3" t="inlineStr"><is><t>ghi chú</t></is></c></row></sheetData></worksheet>"#,
                _ => return None,
            }
            .to_string())
        };
        assert_eq!(tidy(&excel(&part).unwrap()), "\u{4}Chi & thu\nNgày |  | Số tiền\n22/12/2026 |  | 0.3 | TRUE\n22/12/2026 08:30 | ghi chú");
        assert_eq!((column("A1"), column("Z9"), column("AA10"), column("BC12")), (0, 25, 26, 54));
        assert_eq!((day(1.0, false).as_deref(), day(61.0, false).as_deref(), day(0.5, false).as_deref()), (Some("01/01/1900"), Some("01/03/1900"), Some("12:00")));
    }

    #[test]
    fn slides_in_their_shown_order() {
        let part = |n: &str| {
            Some(match n {
                "ppt/presentation.xml" => r#"<p:presentation><p:sldIdLst><p:sldId id="256" r:id="rId3"/><p:sldId id="257" r:id="rId2"/></p:sldIdLst></p:presentation>"#,
                "ppt/_rels/presentation.xml.rels" => r#"<Relationships><Relationship Id="rId2" Target="slides/slide1.xml"/><Relationship Id="rId3" Target="/ppt/slides/slide2.xml"/></Relationships>"#,
                "ppt/slides/slide1.xml" => "<p:sld><a:p><a:r><a:t>sau</a:t></a:r></a:p></p:sld>",
                "ppt/slides/slide2.xml" => "<p:sld><a:p><a:r><a:t>trước</a:t></a:r></a:p></p:sld>",
                _ => return None,
            }
            .to_string())
        };
        let s = slides(&part).unwrap();
        assert!(s.find("trước").unwrap() < s.find("sau").unwrap() && s.matches(LABEL).count() == 2, "{s}");
    }

    #[test]
    fn open_documents_books_and_rtf() {
        let xml = r#"<office:document-content><office:body><office:text><text:h>Tựa</text:h><text:p>a<text:s text:c="2"/>b<text:span>c</text:span></text:p><text:list><text:list-item><text:p>mục</text:p></text:list-item></text:list><table:table table:name="B1"><table:table-row><table:table-cell><text:p>1</text:p></table:table-cell><table:table-cell/><table:table-cell><text:p>3</text:p></table:table-cell></table:table-row></table:table></office:text></office:body></office:document-content>"#;
        assert_eq!(tidy(&open_document(xml)), "\u{1}Tựa\na  bc\n• mục\n1 |  | 3");
        let page = "<html><head><title>x</title></head><body><h1>Chương 1</h1>\n<p>Một\n câu <b>dài</b>.</p><ul><li>a</li></ul></body></html>";
        assert_eq!(tidy(&web(page, "")).trim_matches('\n'), "\u{1}Chương 1\n\nMột câu dài.\n\n• a");
        assert_eq!((unescape("a%20b%"), join("OEBPS/text", "../img/a.x")), ("a b%".to_string(), "OEBPS/img/a.x".to_string()));
        let r = br"{\rtf1\ansi\ansicpg1258{\fonttbl{\f0 Arial;}}{\*\generator x;}\uc1 Ch\u224?o \'e1\{b\}\par do\'ccng 2\tab x}";
        assert_eq!(whole(&rtf(r)), "Chào á{b}\ndòng 2\tx");
    }

    /// PDF=<file of several pages> cargo test --release turns_pages -- --ignored
    #[test]
    #[ignore = "reads the file named in PDF"]
    fn turns_pages() {
        let f = std::env::var("PDF").unwrap();
        let get = |i| super::super::page(f.clone(), "x.pdf".into(), i).recv().unwrap();
        let (first, second) = (get(0), get(1));
        let (Some((0, n)), Some((1, m))) = (first.page, second.page) else { panic!() };
        assert!(n == m && n > 1);
        let px = |p: &super::super::Peek| match &p.body { super::super::Body::Image(pm) => pm.data().to_vec(), _ => panic!() };
        assert!(px(&first) != px(&second));
        assert_eq!(get(n - 1).page, Some((n - 1, n)));
    }

    /// DOC=<file> cargo test --release real_document -- --ignored --nocapture
    #[test]
    #[ignore = "reads the file named in DOC"]
    fn real_document() {
        for f in std::env::var("DOC").unwrap().split(';') {
            let t = std::time::Instant::now();
            let s = text(f, &super::super::ext(f));
            println!("== {f}: {:?} letters in {:?}\n{}", s.as_ref().map(|s| s.chars().count()), t.elapsed(), s.unwrap_or_default().chars().take(700).collect::<String>());
        }
    }

    #[test]
    fn broken_files_do_no_harm() {
        for s in ["", "<", "<a", "<a b=", "</", "<![CDATA[x", "&#xZZ; &amp", "<w:t>&", "<!-- x", "<c r=\"\" t='s'>é"] {
            let _ = (word(s, &HashMap::new(), &HashSet::new()), open_document(s), web(s, ""), plain(s), metafile(s.as_bytes()));
        }
        for s in [&b"{\\rtf"[..], b"{\\rtf1 \\'", b"{\\rtf1 \\u", b"}}}}\\bin99999 x", b"{\\rtf1 \\'zz\\"] {
            let _ = rtf(s);
        }
        assert_eq!(attr("xid=\"1\" id = '2'", "id"), Some("2"));
        assert_eq!(attr("id", "id"), None);
    }
}
