//! Look inside a clipboard item or a shelf file without opening it (the eye button): the whole
//! text, the image at full size, the list of files in an archive (ZIP read here; RAR, 7Z, TAR,
//! GZ through Windows' own tar.exe), or the file's details when there is nothing to show.
//! Files are read on a worker thread; the panel shows "Opening…" meanwhile.

use std::cell::RefCell;
use std::io::{Read, Seek, SeekFrom};
use std::sync::mpsc::{self, Receiver};

use tiny_skia::Pixmap;

use crate::i18n::tr;

#[path = "shell_peek.rs"]
mod shell;
#[path = "office.rs"]
pub mod office;

pub(crate) fn start_apps() -> std::collections::HashMap<String, String> {
    let _com=shell::init();
    shell::start_apps()
}

/// Most text shown (characters); a log file of megabytes stops here.
const MAX_TEXT: usize = 30_000;
/// Most archive entries listed.
const MAX_ENTRIES: usize = 2000;
/// The longer side of a shown image, in pixels.
const MAX_SIDE: u32 = 720;

pub struct Peek {
    /// the file's name, or "Copied text"
    pub title: String,
    /// "Text · 1,234 characters", "Image · 1920 × 1080", "ZIP · 12 files · 3.4 MB"
    pub sub: String,
    pub body: Body,
    /// the file "Open" opens (a shelf file, or one taken out of an archive)
    pub path: Option<String>,
    /// a second button: (label, what it opens) for a copied link, mail address or phone number
    pub link: Option<(&'static str, String)>,
    /// a PDF: the page shown (from 0) and how many there are
    pub page: Option<(u32, u32)>,
}

pub enum Body {
    /// `more`: cut at MAX_TEXT. `wrapped`: the lines for one width (wrapped once, when drawn).
    /// `code`: source code, drawn with colors
    Text { text: String, more: bool, code: bool, wrapped: RefCell<(f32, Vec<String>)> },
    Image(Pixmap),
    /// a document: its blocks, and where each piece goes at one width (worked out once, when drawn)
    Doc { blocks: Vec<office::Block>, laid: RefCell<(f32, Laid)> },
    /// `archive`: the archive the entries are in (their names are paths inside it); None when
    /// they are files on disk (copied in Explorer) with their own `path`
    Files { list: Vec<Entry>, more: usize, archive: Option<String> },
    /// a copied color code: the color and its other notations
    Color([u8; 3], Vec<String>),
    /// nothing to show inside: a line about the file
    Note(String),
}

/// A document laid out: its height, and each piece from the top.
#[derive(Default)]
pub struct Laid {
    pub high: f32,
    pub rows: Vec<(f32, Piece)>,
}

pub enum Piece {
    Row(office::Style, String),
    /// the picture in this block, this wide and high
    Picture(usize, f32, f32),
}

pub struct Entry {
    pub name: String,
    pub size: u64,
    pub dir: bool,
    /// a file on disk (copied files); None inside an archive
    pub path: Option<String>,
}

impl Entry {
    fn new(name: String, size: u64, dir: bool) -> Self {
        Entry { name, size: if dir { 0 } else { size }, dir, path: None }
    }
}

impl Peek {
    fn new(title: String, sub: String, body: Body) -> Self {
        Peek { title, sub, body, path: None, link: None, page: None }
    }

    /// Notes to read (what is new in mig): the text under a title and a line of its own.
    pub fn notes(title: String, sub: String, text: &str) -> Self {
        let mut p = Peek::text(title, text);
        p.sub = sub;
        if let Body::Text { code, .. } = &mut p.body {
            *code = false;
        }
        p
    }

    fn text(title: String, text: &str) -> Self {
        let chars = text.chars().count();
        let more = chars > MAX_TEXT;
        let text: String = if more { text.chars().take(MAX_TEXT).collect() } else { text.to_string() };
        let lines = text.lines().count().max(1);
        let code = looks_code(&text);
        let sub = format!("{} · {} {} · {} {}", if code { "Code" } else { tr("Text", "Chữ") }, group(chars as u64), tr("characters", "ký tự"), group(lines as u64), tr("lines", "dòng"));
        Peek::new(title, sub, Body::Text { text, more, code, wrapped: RefCell::new((0.0, Vec::new())) })
    }

    fn image(title: String, w: u32, h: u32, rgba: &[u8], kind: &str) -> Option<Self> {
        let pm = fit_pixmap(w, h, rgba, MAX_SIDE)?;
        Some(Peek::new(title, format!("{kind} · {w} × {h}"), Body::Image(pm)))
    }
}

/// Source code rather than prose: several lines, and many of them end or start the way code does.
fn looks_code(t: &str) -> bool {
    let lines: Vec<&str> = t.lines().filter(|l| !l.trim().is_empty()).take(200).collect();
    if lines.len() < 2 {
        return false;
    }
    let hits = lines
        .iter()
        .filter(|l| {
            let s = l.trim();
            s.ends_with(';') || s.ends_with('{') || s.ends_with('}') || s.ends_with(':') && l.starts_with(char::is_whitespace)
                || s.starts_with("//") || s.starts_with('#') && !s.starts_with("# ") || s.starts_with("def ") || s.starts_with("fn ")
                || s.starts_with("import ") || s.starts_with("const ") || s.starts_with("let ") || s.starts_with("function ")
                || s.starts_with("<") && s.ends_with(">") || s.starts_with("return ")
        })
        .count();
    hits * 3 >= lines.len()
}

/// What a copied text can be opened as: a link, a mail address, a phone number.
fn link_of(t: &str) -> Option<(&'static str, String)> {
    let t = t.trim();
    if t.is_empty() || t.len() > 2000 || t.contains(char::is_whitespace) && !t.chars().all(|c| c.is_ascii_digit() || " +-.()".contains(c)) {
        return None;
    }
    let low = t.to_ascii_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") {
        return Some((tr("Open link", "Mở link"), t.to_string()));
    }
    if low.starts_with("www.") && t.contains('.') {
        return Some((tr("Open link", "Mở link"), format!("https://{t}")));
    }
    if let Some((user, host)) = t.split_once('@') {
        if !user.is_empty() && host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !host.contains('@') {
            return Some((tr("Write mail", "Gửi mail"), format!("mailto:{t}")));
        }
    }
    let digits = t.chars().filter(char::is_ascii_digit).count();
    if (8..=15).contains(&digits) && t.chars().all(|c| c.is_ascii_digit() || " +-.()".contains(c)) {
        let n: String = t.chars().filter(|c| c.is_ascii_digit() || *c == '+').collect();
        return Some((tr("Call", "Gọi"), format!("tel:{n}")));
    }
    None
}

/// 12345 -> "12.345" in Vietnamese, "12,345" in English.
pub fn group(n: u64) -> String {
    let s = n.to_string();
    let sep = if crate::i18n::is_vi() { '.' } else { ',' };
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

/// A clipboard item: its whole text, or its image.
pub fn clip(it: &crate::clip::Item) -> Peek {
    if let Some(img) = &it.image {
        let title = tr("Copied image", "Ảnh đã copy").to_string();
        return crate::clip::dib_rgba(&img.dib)
            .and_then(|(w, h, px)| Peek::image(title.clone(), w, h, &px, tr("Image", "Ảnh")))
            .unwrap_or(Peek::new(title, format!("{} × {}", img.w, img.h), Body::Note(tr("This image can't be shown", "Không hiện được ảnh này").into())));
    }
    if it.files {
        // copied in Explorer: the files, each one can be looked at
        let list: Vec<Entry> = it
            .paths()
            .iter()
            .map(|p| {
                let meta = std::fs::metadata(p).ok();
                let dir = meta.as_ref().is_some_and(|m| m.is_dir());
                let mut e = Entry::new(p.to_string(), meta.map(|m| m.len()).unwrap_or(0), dir);
                e.path = Some(p.to_string());
                e
            })
            .collect();
        let total: u64 = list.iter().map(|e| e.size).sum();
        let sub = format!("{} {} · {}", list.len(), tr("files", "file"), crate::panel::size_text(total));
        return Peek::new(tr("Copied files", "File đã copy").into(), sub, Body::Files { list, more: 0, archive: None });
    }
    if let Some(col) = crate::panel::color_of(&it.text) {
        let [r, g, b] = col;
        let (h, s, l) = hsl(col);
        let names = vec![
            format!("HEX   #{r:02X}{g:02X}{b:02X}"),
            format!("RGB   rgb({r}, {g}, {b})"),
            format!("HSL   hsl({h}, {s}%, {l}%)"),
        ];
        return Peek::new(tr("Copied color", "Màu đã copy").into(), it.text.trim().to_string(), Body::Color(col, names));
    }
    let mut p = Peek::text(tr("Copied text", "Chữ đã copy").to_string(), &it.text);
    if !it.rich.is_empty() {
        p.sub += tr(" · with formatting", " · có định dạng");
    }
    p.link = link_of(&it.text);
    p
}

/// (hue 0..360, saturation %, lightness %)
fn hsl([r, g, b]: [u8; 3]) -> (u32, u32, u32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    if d == 0.0 {
        return (0, 0, (l * 100.0).round() as u32);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if mx == r { ((g - b) / d).rem_euclid(6.0) } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 } * 60.0;
    (h.round() as u32 % 360, (s * 100.0).round() as u32, (l * 100.0).round() as u32)
}

/// Read a file on a worker thread; the answer comes on the channel.
pub fn file(path: String, name: String) -> Receiver<Peek> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _com = shell::init();
        let mut p = read_file(&path, name);
        p.path.get_or_insert(path);
        let _ = tx.send(p);
    });
    rx
}

/// Page `i` of a PDF, drawn on a worker thread.
pub fn page(path: String, name: String, i: u32) -> Receiver<Peek> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _com = shell::init();
        let mut p = pdf(&path, &name, i).unwrap_or_else(|_| Peek::new(name, String::new(), Body::Note(tr("Couldn't show this page", "Không hiện được trang này").into())));
        p.path = Some(path);
        let _ = tx.send(p);
    });
    rx
}

fn pdf(path: &str, name: &str, i: u32) -> Result<Peek, String> {
    // (sharp when zoomed in)
    let (n, pages) = crate::convert::pdf_draw(path, 1400, Some(i))?;
    let (w, h, px) = pages.into_iter().next().ok_or("no page")?;
    let pm = tiny_skia::IntSize::from_wh(w, h).and_then(|s| Pixmap::from_vec(px, s)).ok_or("size")?;
    let size = std::fs::metadata(path).map_or(0, |m| m.len());
    let mut p = Peek::new(name.to_string(), format!("PDF · {n} {} · {}", if n == 1 { tr("page", "trang") } else { tr("pages", "trang") }, crate::panel::size_text(size)), Body::Image(pm));
    p.page = Some((i, n));
    Ok(p)
}

/// A picture of the document shown, on a sheet of its own (to zoom into it).
pub fn picture(doc: &Peek, k: usize) -> Option<Receiver<Peek>> {
    let Body::Doc { blocks, .. } = &doc.body else { return None };
    let office::Block::Picture(pm, _) = blocks.get(k)? else { return None };
    let mut p = Peek::new(doc.title.clone(), tr("Picture in the document", "Ảnh trong tài liệu").into(), Body::Image(pm.clone()));
    p.path = doc.path.clone();
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(p);
    Some(rx)
}

/// One file inside an archive: taken out to a temporary folder on a worker thread, then shown
/// like a file of its own ("Open" opens that copy).
pub fn entry(archive: String, name: String) -> Receiver<Peek> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _com = shell::init();
        let leaf = name.rsplit(['/', '\\']).next().unwrap_or(&name).to_string();
        let p = match take_out(&archive, &name) {
            Some(bytes) => {
                let dir = std::env::temp_dir().join("mig-peek");
                let _ = std::fs::remove_dir_all(&dir);
                let _ = std::fs::create_dir_all(&dir);
                let file = dir.join(&leaf);
                match std::fs::write(&file, bytes) {
                    Ok(()) => {
                        let f = file.to_string_lossy().into_owned();
                        let mut p = read_file(&f, leaf);
                        p.path = Some(f);
                        p
                    }
                    Err(_) => Peek::new(leaf, String::new(), Body::Note(tr("Couldn't take this file out", "Không lấy được file này ra").into())),
                }
            }
            None => Peek::new(
                leaf,
                String::new(),
                Body::Note(tr("Couldn't take this file out (too big, or locked with a password)", "Không lấy được file này ra (quá lớn hoặc có mật khẩu)").into()),
            ),
        };
        let _ = tx.send(p);
    });
    rx
}

/// The most taken out of an archive to look at.
const MAX_TAKE: u64 = 256 << 20;

/// The bytes of `name` inside `archive`: ZIP read here, others through the shell (Windows 11
/// opens RAR / 7Z / TAR like folders), then tar.exe.
fn take_out(archive: &str, name: &str) -> Option<Vec<u8>> {
    if let Some(b) = zip_take(archive, name) {
        return Some(b);
    }
    if let Some(b) = shell::read(archive, name) {
        return Some(b);
    }
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(tar_exe()).args(["-xOf", archive, name]).creation_flags(0x0800_0000).output().ok()?;
    // it can fail on another entry whose name it can't read and still have given this one
    (!out.stdout.is_empty() && out.stdout.len() as u64 <= MAX_TAKE).then_some(out.stdout)
}

fn tar_exe() -> std::path::PathBuf {
    std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32\\tar.exe")
}

fn ext(name: &str) -> String {
    std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

const TEXT_EXT: &[&str] = &[
    "txt", "md", "log", "csv", "tsv", "json", "xml", "html", "htm", "css", "js", "ts", "tsx", "jsx", "py", "rs", "c", "h", "cpp", "hpp",
    "cs", "java", "kt", "go", "rb", "php", "sh", "bat", "cmd", "ps1", "ini", "cfg", "conf", "toml", "yaml", "yml", "sql", "srt", "lrc",
    "vtt", "gitignore", "env", "lua", "dart", "swift", "vue", "svelte",
];
const ZIP_EXT: &[&str] = &["zip", "jar", "apk", "xapk", "apks", "aab", "ipa", "nupkg", "vsix", "cbz", "epub"];
const TAR_EXT: &[&str] = &["rar", "7z", "tar", "gz", "tgz", "bz2", "tbz", "xz", "txz", "zst", "cab", "iso", "lzh", "cbr"];

fn read_file(path: &str, name: String) -> Peek {
    let meta = std::fs::metadata(path);
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let e = ext(&name);
    let note = |name: String, sub: String, line: &str| Peek::new(name, sub, Body::Note(line.to_string()));
    let Ok(meta) = meta else {
        return note(name, String::new(), tr("The file is gone (moved or deleted)", "Không còn file này (đã chuyển hoặc xoá)"));
    };
    if meta.is_dir() {
        return note(name, tr("Folder", "Thư mục").into(), tr("A folder: drag it out to open it", "Đây là thư mục, kéo ra để mở"));
    }
    if crate::convert::is_image(path) {
        if let Ok((w, h, px)) = crate::convert::load_rgba(path) {
            // the picture's own size (it was loaded scaled down)
            let (fw, fh) = crate::convert::image_size(path).unwrap_or((w, h));
            if let Some(mut p) = Peek::image(name.clone(), w, h, &px, "") {
                p.sub = format!("{} · {fw} × {fh} · {}", e.to_uppercase(), crate::panel::size_text(size));
                return p;
            }
        }
    }
    if e == "pdf" {
        match pdf(path, &name, 0) {
            Ok(p) => return p,
            Err(why) if why.contains("password") => return note(name, format!("PDF · {}", crate::panel::size_text(size)), tr("This document is locked with a password", "Tài liệu này có mật khẩu")),
            Err(why) => crate::events::log(&format!("peek: pdf: {why}")),
        }
    }
    if office::EXT.contains(&e.as_str()) {
        let sub = format!("{} · {}", e.to_uppercase(), crate::panel::size_text(size));
        match office::read(path, &e) {
            Some(blocks) if !blocks.is_empty() => {
                use office::{Block, Style};
                let words: usize = blocks.iter().map(|b| match b { Block::Text(s, t) if *s != Style::Label => t.split_whitespace().count(), _ => 0 }).sum();
                let pictures = blocks.iter().filter(|b| matches!(b, Block::Picture(..))).count();
                let mut sub = format!("{sub} · {} {}", group(words as u64), tr("words", "từ"));
                if pictures > 0 {
                    sub += &format!(" · {pictures} {}", if pictures == 1 { tr("picture", "ảnh") } else { tr("pictures", "ảnh") });
                }
                return Peek::new(name, sub, Body::Doc { blocks, laid: Default::default() });
            }
            _ if office::locked(path) => return note(name, sub, tr("This document is locked with a password", "Tài liệu này có mật khẩu")),
            _ => {} // (empty or broken: what Windows shows of it)
        }
    }
    if ZIP_EXT.contains(&e.as_str()) || (e.is_empty() && looks_zip(path)) {
        if let Some(list) = zip_list(path) {
            return files(name, &e, size, list, path);
        }
    }
    if TAR_EXT.contains(&e.as_str()) || ZIP_EXT.contains(&e.as_str()) {
        // RAR5 read here: tar.exe prints names in the ANSI code page, so Vietnamese ones break
        match rar5_list(path) {
            Some(Ok(list)) => return files(name, "rar", size, list, path),
            Some(Err(())) => {
                return note(
                    name,
                    format!("RAR · {}", crate::panel::size_text(size)),
                    tr("This archive is locked with a password", "File nén này có mật khẩu"),
                );
            }
            None => {}
        }
        if let Some(list) = shell::list(path).or_else(|| tar_list(path)) {
            return files(name, &e, size, list, path);
        }
        return note(
            name,
            format!("{} · {}", e.to_uppercase(), crate::panel::size_text(size)),
            tr("Windows can't read inside this archive (it may be locked with a password)", "Windows không đọc được bên trong file nén này (có thể có mật khẩu)"),
        );
    }
    if TEXT_EXT.contains(&e.as_str()) || (size < 512 * 1024 && looks_text(path)) {
        if let Some(text) = read_text(path) {
            let mut p = Peek::text(name, &text);
            p.sub = format!("{} · {}", p.sub, crate::panel::size_text(size));
            return p;
        }
    }
    let when = modified(&meta);
    let kind = if e.is_empty() { tr("File", "File").to_string() } else { e.to_uppercase() };
    // what Explorer shows for it: the first page of a PDF, a frame of a video, a document's page
    if let Some((w, h, px)) = shell::thumbnail(path, MAX_SIDE as i32) {
        if let Some(mut p) = Peek::image(name.clone(), w, h, &px, "") {
            p.sub = format!("{kind} · {}{when}", crate::panel::size_text(size));
            return p;
        }
    }
    note(
        name,
        format!("{kind} · {}{when}", crate::panel::size_text(size)),
        tr("No preview for this kind of file: drag it out to open it", "Loại file này không xem trước được, kéo ra để mở"),
    )
}

/// " · 06/12/2026 13:05", local time.
fn modified(meta: &std::fs::Metadata) -> String {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let Ok(t) = meta.modified() else { return String::new() };
    let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) else { return String::new() };
    // FILETIME: 100 ns since 1601
    let ft = (d.as_nanos() / 100) as u64 + 116_444_736_000_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        if FileTimeToSystemTime(&ft, &mut utc).is_err() || SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_err() {
            return String::new();
        }
    }
    format!(" · {:02}/{:02}/{} {:02}:{:02}", local.wDay, local.wMonth, local.wYear, local.wHour, local.wMinute)
}

fn files(name: String, e: &str, size: u64, mut list: Vec<Entry>, archive: &str) -> Peek {
    // "./src/a.rs" → "src/a.rs"; the "." folder itself goes
    for x in list.iter_mut() {
        while let Some(r) = x.name.strip_prefix("./").or_else(|| x.name.strip_prefix(".\\")) {
            x.name = r.to_string();
        }
    }
    list.retain(|x| !x.name.is_empty() && x.name != ".");
    for x in list.iter_mut() {
        x.name = x.name.replace('\\', "/");
    }
    // folders an archive leaves out (RAR, some ZIPs) come back, so it reads as a tree
    let have: std::collections::HashSet<String> = list.iter().filter(|x| x.dir).map(|x| x.name.clone()).collect();
    let mut add = std::collections::BTreeSet::new();
    for x in &list {
        let mut p = x.name.as_str();
        while let Some(i) = p.rfind('/') {
            p = &p[..i];
            if !have.contains(p) {
                add.insert(p.to_string());
            }
        }
    }
    list.extend(add.into_iter().map(|name| Entry::new(name, 0, true)));
    // in each folder: its folders first, then its files, A to Z
    let key = |x: &Entry| -> Vec<(bool, String)> {
        let parts: Vec<&str> = x.name.split('/').collect();
        let n = parts.len();
        parts.iter().enumerate().map(|(i, s)| (i + 1 == n && !x.dir, s.to_lowercase())).collect()
    };
    list.sort_by_cached_key(key);
    let n_files = list.iter().filter(|x| !x.dir).count();
    let total: u64 = list.iter().map(|x| x.size).sum();
    let more = list.len().saturating_sub(MAX_ENTRIES);
    list.truncate(MAX_ENTRIES);
    let kind = if e.is_empty() { "ZIP".to_string() } else { e.to_uppercase() };
    let sub = format!(
        "{kind} · {} {} · {}, {} {}",
        group(n_files as u64),
        tr("files", "file"),
        crate::panel::size_text(size),
        tr("unpacks to", "giải nén ra"),
        crate::panel::size_text(total)
    );
    Peek::new(name, sub, Body::Files { list, more, archive: Some(archive.to_string()) })
}

fn looks_zip(path: &str) -> bool {
    let mut b = [0u8; 4];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut b)).is_ok() && b == *b"PK\x03\x04"
}

/// Text with no NUL bytes in its first 4 KB.
fn looks_text(path: &str) -> bool {
    let mut b = vec![0u8; 4096];
    let Ok(n) = std::fs::File::open(path).and_then(|mut f| f.read(&mut b)) else { return false };
    n > 0 && !b[..n].contains(&0)
}

/// UTF-8 (with or without BOM) or UTF-16 LE; other bytes as Windows' own code page.
fn read_text(path: &str) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut b = Vec::new();
    f.by_ref().take((MAX_TEXT * 4) as u64).read_to_end(&mut b).ok()?;
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return Some(String::from_utf16_lossy(&u));
    }
    let b = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
    match std::str::from_utf8(b) {
        Ok(s) => Some(s.to_string()),
        // cut in the middle of a character at the end: keep what's whole
        Err(e) if e.error_len().is_none() => Some(String::from_utf8_lossy(&b[..e.valid_up_to()]).into_owned()),
        Err(_) => Some(ansi(b)),
    }
}

/// Bytes in the system's ANSI code page (old Vietnamese text files, file names in old ZIPs).
fn ansi(b: &[u8]) -> String {
    use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
    unsafe {
        let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, None);
        if n <= 0 {
            return String::from_utf8_lossy(b).into_owned();
        }
        let mut w = vec![0u16; n as usize];
        MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), b, Some(&mut w));
        String::from_utf16_lossy(&w)
    }
}

/// The entries of a ZIP, from its central directory (ZIP64 too).
pub fn zip_list(path: &str) -> Option<Vec<Entry>> {
    Some(zip_dir(path)?.into_iter().map(|r| r.entry).collect())
}

/// A ZIP entry and where its data is.
struct ZipRec {
    entry: Entry,
    /// local header offset, compression method, compressed size, flags (bit 0: encrypted)
    at: u64,
    method: u64,
    packed: u64,
    flags: u64,
}

/// The bytes of one ZIP entry (stored or deflated, not encrypted).
fn zip_take(path: &str, name: &str) -> Option<Vec<u8>> {
    let r = zip_dir(path)?.into_iter().find(|r| r.entry.name.replace('\\', "/").trim_start_matches("./") == name)?;
    if r.flags & 1 != 0 || r.entry.size > MAX_TAKE || r.packed > MAX_TAKE {
        return None;
    }
    let mut f = std::fs::File::open(path).ok()?;
    let mut lh = [0u8; 30];
    f.seek(SeekFrom::Start(r.at)).ok()?;
    f.read_exact(&mut lh).ok()?;
    if lh[..4] != [0x50, 0x4b, 0x03, 0x04] {
        return None;
    }
    let skip = u16::from_le_bytes([lh[26], lh[27]]) as i64 + u16::from_le_bytes([lh[28], lh[29]]) as i64;
    f.seek(SeekFrom::Current(skip)).ok()?;
    let mut packed = vec![0u8; r.packed as usize];
    f.read_exact(&mut packed).ok()?;
    match r.method {
        0 => Some(packed),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(&packed, MAX_TAKE as usize).ok(),
        _ => None,
    }
}

fn zip_dir(path: &str) -> Option<Vec<ZipRec>> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    if len < 22 {
        return None;
    }
    // the end record sits in the last 22 bytes + up to 64 KB of comment
    let tail_len = len.min(22 + 65_535 + 20);
    f.seek(SeekFrom::Start(len - tail_len)).ok()?;
    let mut tail = vec![0u8; tail_len as usize];
    f.read_exact(&mut tail).ok()?;
    let eocd = (0..=tail.len() - 22).rev().find(|&i| tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])?;
    let u16_at = |b: &[u8], o: usize| u16::from_le_bytes([b[o], b[o + 1]]) as u64;
    let u32_at = |b: &[u8], o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as u64;
    let u64_at = |b: &[u8], o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
    let (mut count, mut cd_size, mut cd_off) = (u16_at(&tail, eocd + 10), u32_at(&tail, eocd + 12), u32_at(&tail, eocd + 16));
    // ZIP64: the real numbers are in the ZIP64 end record, found through its locator
    if (count == 0xFFFF || cd_size == 0xFFFF_FFFF || cd_off == 0xFFFF_FFFF) && eocd >= 20 && tail[eocd - 20..eocd - 16] == [0x50, 0x4b, 0x06, 0x07] {
        let at = u64_at(&tail, eocd - 20 + 8);
        f.seek(SeekFrom::Start(at)).ok()?;
        let mut z = [0u8; 56];
        f.read_exact(&mut z).ok()?;
        if z[..4] != [0x50, 0x4b, 0x06, 0x06] {
            return None;
        }
        (count, cd_size, cd_off) = (u64_at(&z, 32), u64_at(&z, 40), u64_at(&z, 48));
    }
    if cd_size > 64 << 20 || cd_off.saturating_add(cd_size) > len {
        return None;
    }
    f.seek(SeekFrom::Start(cd_off)).ok()?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).ok()?;
    let mut out = Vec::new();
    let mut p = 0usize;
    while out.len() < count as usize && p + 46 <= cd.len() && cd[p..p + 4] == [0x50, 0x4b, 0x01, 0x02] {
        let flags = u16_at(&cd, p + 8);
        let method = u16_at(&cd, p + 10);
        let (mut packed, mut size, mut at) = (u32_at(&cd, p + 20), u32_at(&cd, p + 24), u32_at(&cd, p + 42));
        let (nl, xl, cl) = (u16_at(&cd, p + 28) as usize, u16_at(&cd, p + 30) as usize, u16_at(&cd, p + 32) as usize);
        let name_b = cd.get(p + 46..p + 46 + nl)?;
        let name = if flags & 0x800 != 0 { String::from_utf8_lossy(name_b).into_owned() } else { std::str::from_utf8(name_b).map(str::to_string).unwrap_or_else(|_| ansi(name_b)) };
        // ZIP64 extra field: the real numbers of those that are 0xFFFFFFFF, in this order
        if size == 0xFFFF_FFFF || packed == 0xFFFF_FFFF || at == 0xFFFF_FFFF {
            let extra = cd.get(p + 46 + nl..p + 46 + nl + xl)?;
            let mut q = 0;
            while q + 4 <= extra.len() {
                let (id, sz) = (u16_at(extra, q), u16_at(extra, q + 2) as usize);
                if id == 1 {
                    let mut k = q + 4;
                    for v in [&mut size, &mut packed, &mut at] {
                        if *v == 0xFFFF_FFFF && k + 8 <= extra.len() {
                            *v = u64_at(extra, k);
                            k += 8;
                        }
                    }
                    break;
                }
                q += 4 + sz;
            }
        }
        let dir = name.ends_with('/') || name.ends_with('\\');
        let entry = Entry::new(name.trim_end_matches(['/', '\\']).to_string(), size, dir);
        out.push(ZipRec { entry, at, method, packed, flags });
        p += 46 + nl + xl + cl;
    }
    Some(out)
}

/// The entries of a RAR5 archive (WinRAR's default): None when it is not one, Err when its
/// headers are encrypted. Headers are not compressed, so it is a walk from block to block.
pub fn rar5_list(path: &str) -> Option<Result<Vec<Entry>, ()>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let mut sig = [0u8; 8];
    f.read_exact(&mut sig).ok()?;
    if sig != *b"Rar!\x1a\x07\x01\x00" {
        return None;
    }
    fn vint(b: &[u8], p: &mut usize) -> Option<u64> {
        let mut v = 0u64;
        for k in 0..10 {
            let x = *b.get(*p)?;
            *p += 1;
            v |= ((x & 0x7f) as u64) << (7 * k);
            if x & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }
    let mut out = Vec::new();
    let mut pos = 8u64;
    while pos + 7 <= len && out.len() < 200_000 {
        // CRC32, then the header size as a vint (at most 3 bytes for a 2 MB header)
        let mut head = [0u8; 7];
        f.seek(SeekFrom::Start(pos)).ok()?;
        f.read_exact(&mut head).ok()?;
        let mut p = 4;
        let hsize = vint(&head, &mut p)? as usize;
        if hsize == 0 || hsize > 2 << 20 {
            break;
        }
        let start = pos + p as u64;
        let mut hb = vec![0u8; hsize];
        f.seek(SeekFrom::Start(start)).ok()?;
        f.read_exact(&mut hb).ok()?;
        let mut q = 0;
        let kind = vint(&hb, &mut q)?;
        let flags = vint(&hb, &mut q)?;
        if flags & 1 != 0 {
            vint(&hb, &mut q)?; // extra area size
        }
        let data = if flags & 2 != 0 { vint(&hb, &mut q)? } else { 0 };
        match kind {
            4 => return Some(Err(())), // encrypted headers: nothing readable without the password
            5 => break,                // end of archive
            2 => {
                let fflags = vint(&hb, &mut q)?;
                let size = vint(&hb, &mut q)?;
                vint(&hb, &mut q)?; // attributes
                if fflags & 2 != 0 {
                    q += 4; // mtime
                }
                if fflags & 4 != 0 {
                    q += 4; // CRC32
                }
                vint(&hb, &mut q)?; // compression
                vint(&hb, &mut q)?; // host OS
                let nl = vint(&hb, &mut q)? as usize;
                let name = String::from_utf8_lossy(hb.get(q..q + nl)?).into_owned();
                let dir = fflags & 1 != 0;
                out.push(Entry::new(name.trim_end_matches(['/', '\\']).to_string(), size, dir));
            }
            _ => {}
        }
        pos = start + hsize as u64 + data;
    }
    Some(Ok(out))
}

/// Other archives through Windows' tar.exe (libarchive: RAR, 7Z, TAR, GZ, CAB, ISO…).
fn tar_list(path: &str) -> Option<Vec<Entry>> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let tar = std::path::Path::new(&std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32\\tar.exe");
    let out = std::process::Command::new(tar).args(["-tvf", path]).creation_flags(CREATE_NO_WINDOW).output().ok()?;
    if !out.status.success() && out.stdout.is_empty() {
        return None;
    }
    let text = match std::str::from_utf8(&out.stdout) {
        Ok(s) => s.to_string(),
        Err(_) => ansi(&out.stdout),
    };
    let list: Vec<Entry> = text.lines().filter_map(tar_line).collect();
    (!list.is_empty()).then_some(list)
}

/// "-rw-r--r--  0 0      0        1234 Dec 06 13:05 folder/name.txt"
fn tar_line(l: &str) -> Option<Entry> {
    let mut rest = l;
    let mut fields = Vec::new();
    for _ in 0..8 {
        rest = rest.trim_start();
        let end = rest.find(char::is_whitespace)?;
        fields.push(&rest[..end]);
        rest = &rest[end..];
    }
    let name = rest.trim_start().to_string();
    if name.is_empty() {
        return None;
    }
    let dir = fields[0].starts_with('d') || name.ends_with('/');
    Some(Entry::new(name.trim_end_matches('/').to_string(), fields[4].parse().unwrap_or(0), dir))
}

/// Straight RGBA, made at most MAX_SIDE on its longer side (area average), premultiplied.
fn fit_pixmap(w: u32, h: u32, px: &[u8], side: u32) -> Option<Pixmap> {
    if w == 0 || h == 0 || px.len() < (w * h * 4) as usize {
        return None;
    }
    let k = (side as f32 / w.max(h) as f32).min(1.0);
    let (tw, th) = (((w as f32 * k).round() as u32).max(1), ((h as f32 * k).round() as u32).max(1));
    let mut pm = Pixmap::new(tw, th)?;
    let out = pm.data_mut();
    let (kx, ky) = (w as f32 / tw as f32, h as f32 / th as f32);
    for y in 0..th {
        let (y0, y1) = ((y as f32 * ky) as u32, (((y + 1) as f32 * ky).ceil() as u32).min(h).max((y as f32 * ky) as u32 + 1));
        for x in 0..tw {
            let (x0, x1) = ((x as f32 * kx) as u32, (((x + 1) as f32 * kx).ceil() as u32).min(w).max((x as f32 * kx) as u32 + 1));
            let mut s = [0u32; 4];
            let mut n = 0u32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * w + sx) * 4) as usize;
                    let a = px[i + 3] as u32;
                    for c in 0..3 {
                        s[c] += px[i + c] as u32 * a / 255;
                    }
                    s[3] += a;
                    n += 1;
                }
            }
            let o = ((y * tw + x) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (s[c] / n.max(1)) as u8;
            }
        }
    }
    Some(pm)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tiny ZIP made by hand: one stored file "a/b.txt" (3 bytes) and the folder "a/".
    fn tiny_zip() -> Vec<u8> {
        let mut z = Vec::new();
        let mut cd = Vec::new();
        let mut add = |name: &str, data: &[u8], z: &mut Vec<u8>| {
            let off = z.len() as u32;
            z.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04, 20, 0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            z.extend_from_slice(&(data.len() as u32).to_le_bytes());
            z.extend_from_slice(&(data.len() as u32).to_le_bytes());
            z.extend_from_slice(&(name.len() as u16).to_le_bytes());
            z.extend_from_slice(&0u16.to_le_bytes());
            z.extend_from_slice(name.as_bytes());
            z.extend_from_slice(data);
            cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02, 20, 0, 20, 0, 0, 0x08, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(data.len() as u32).to_le_bytes());
            cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
            cd.extend_from_slice(&[0; 12]);
            cd.extend_from_slice(&off.to_le_bytes());
            cd.extend_from_slice(name.as_bytes());
        };
        add("a/", b"", &mut z);
        add("a/bài.txt", b"abc", &mut z);
        let off = z.len() as u32;
        z.extend_from_slice(&cd);
        z.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06, 0, 0, 0, 0, 2, 0, 2, 0]);
        z.extend_from_slice(&(cd.len() as u32).to_le_bytes());
        z.extend_from_slice(&off.to_le_bytes());
        z.extend_from_slice(&[0, 0]);
        z
    }

    #[test]
    fn lists_a_zip() {
        let p = std::env::temp_dir().join("mig_peek_test.zip");
        std::fs::write(&p, tiny_zip()).unwrap();
        let l = zip_list(p.to_str().unwrap()).unwrap();
        std::fs::remove_file(&p).ok();
        assert_eq!(l.len(), 2);
        assert!(l[0].dir && l[0].name == "a");
        assert_eq!((l[1].name.as_str(), l[1].size, l[1].dir), ("a/bài.txt", 3, false));
    }

    #[test]
    fn reads_tar_lines() {
        let e = tar_line("-rw-r--r--  0 0      0        1234 Dec 06 13:05 thư mục/tên file.txt").unwrap();
        assert_eq!((e.name.as_str(), e.size, e.dir), ("thư mục/tên file.txt", 1234, false));
        assert!(tar_line("drwxr-xr-x  0 0      0           0 Dec 06 13:05 thư mục/").unwrap().dir);
    }

    #[test]
    fn groups_digits() {
        let _one = crate::i18n::LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
        let vi = crate::i18n::is_vi();
        crate::i18n::set_vi(true);
        assert_eq!(group(1234567), "1.234.567");
        assert_eq!(group(12), "12");
        crate::i18n::set_vi(vi);
    }

    #[test]
    fn shrinks_big_images() {
        let px = vec![200u8; 2000 * 1000 * 4];
        let pm = fit_pixmap(2000, 1000, &px, MAX_SIDE).unwrap();
        assert_eq!((pm.width(), pm.height()), (720, 360));
    }
}

#[cfg(test)]
mod shell_tests {
    /// PEEK_PATH=<archive> cargo test --release shell_lists -- --ignored --nocapture
    #[test]
    #[ignore]
    fn shell_lists() {
        let _com = super::shell::init();
        let p = std::env::var("PEEK_PATH").unwrap();
        let l = super::shell::list(&p);
        println!("shell: {:?}", l.map(|l| l.iter().take(12).map(|e| format!("{} {} {}", e.name, e.size, e.dir)).collect::<Vec<_>>()));
        println!("thumb: {:?}", super::shell::thumbnail(&p, 720).map(|t| (t.0, t.1)));
        if let Ok(e) = std::env::var("PEEK_ENTRY") {
            println!("shell read: {:?}", super::shell::read(&p, &e).map(|b| b.len()));
            println!("take_out: {:?}", super::take_out(&p, &e).map(|b| b.len()));
        }
    }
}

#[cfg(test)]
mod kind_tests {
    #[test]
    fn knows_links_and_numbers() {
        assert_eq!(super::link_of("https://a.org/x").map(|l| l.1), Some("https://a.org/x".into()));
        assert_eq!(super::link_of("www.a.org").map(|l| l.1), Some("https://www.a.org".into()));
        assert_eq!(super::link_of("ai@b.vn").map(|l| l.1), Some("mailto:ai@b.vn".into()));
        assert_eq!(super::link_of("+84 912 345 678").map(|l| l.1), Some("tel:+84912345678".into()));
        assert!(super::link_of("hello world").is_none());
        assert!(super::link_of("2026").is_none());
    }

    #[test]
    fn knows_colors_and_code() {
        assert_eq!(crate::panel::color_of("#fff"), Some([255, 255, 255]));
        assert_eq!(crate::panel::color_of(" #3B82F6 "), Some([59, 130, 246]));
        assert_eq!(crate::panel::color_of("rgb(1, 2, 3)"), Some([1, 2, 3]));
        assert!(crate::panel::color_of("#xyz").is_none());
        assert_eq!(super::hsl([59, 130, 246]), (217, 91, 60));
        assert!(super::looks_code("fn main() {\n    let x = 1;\n}\n"));
        assert!(!super::looks_code("Xin chào.\nHôm nay trời đẹp."));
    }
}

/// An app's icon by its AppUserModelID, `side` px square, premultiplied RGBA (for a notification).
pub fn app_icon(aumid: &str, side: u32) -> Option<Vec<u8>> {
    let _com = shell::init();
    let (w, h, px) = shell::app_icon(aumid, side as i32)?;
    // fit into the square (box-sampled down, or nearest up), centered, premultiplied
    let k = (w.max(h) as f32 / side as f32).max(1e-3);
    let (ox, oy) = ((side as f32 - w as f32 / k) / 2.0, (side as f32 - h as f32 / k) / 2.0);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..side {
        for x in 0..side {
            let (sx0, sy0) = ((x as f32 - ox) * k, (y as f32 - oy) * k);
            let n = k.ceil().max(1.0) as u32;
            let mut acc = [0u32; 4];
            let mut cnt = 0;
            for j in 0..n {
                for i in 0..n {
                    let (sx, sy) = (sx0 + i as f32 * k / n as f32, sy0 + j as f32 * k / n as f32);
                    if sx < 0.0 || sy < 0.0 || sx >= w as f32 || sy >= h as f32 {
                        cnt += 1;
                        continue;
                    }
                    let p = &px[((sy as u32 * w + sx as u32) * 4) as usize..][..4];
                    let al = p[3] as u32;
                    for c in 0..3 {
                        acc[c] += p[c] as u32 * al / 255;
                    }
                    acc[3] += al;
                    cnt += 1;
                }
            }
            let o = &mut out[((y * side + x) * 4) as usize..][..4];
            for c in 0..4 {
                o[c] = (acc[c] / cnt.max(1)) as u8;
            }
        }
    }
    out.chunks(4).any(|p| p[3] > 0).then_some(out)
}

/// A frame of a video (what Explorer shows), cropped to fill `w` x `h` and premultiplied: for the
/// tray card a screen recording leaves. None while Windows can't read it yet.
pub fn video_frame(path: &str, w: u32, h: u32) -> Option<Vec<u8>> {
    let _com = shell::init();
    let (sw, sh, px) = shell::thumbnail(path, (w.max(h) * 2) as i32)?;
    if sw == 0 || sh == 0 {
        return None;
    }
    // cover: scale so the frame fills the box, cut what sticks out (centered)
    let k = (sw as f32 / w as f32).min(sh as f32 / h as f32);
    let (ox, oy) = ((sw as f32 - w as f32 * k) / 2.0, (sh as f32 - h as f32 * k) / 2.0);
    let n = k.ceil().max(1.0) as u32;
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 4];
            for j in 0..n {
                for i in 0..n {
                    let sx = ((ox + (x as f32 + (i as f32 + 0.5) / n as f32) * k) as u32).min(sw - 1);
                    let sy = ((oy + (y as f32 + (j as f32 + 0.5) / n as f32) * k) as u32).min(sh - 1);
                    let p = &px[((sy * sw + sx) * 4) as usize..][..4];
                    for c in 0..4 {
                        acc[c] += p[c] as u32;
                    }
                }
            }
            let d = &mut out[((y * w + x) * 4) as usize..][..4];
            let al = acc[3] / (n * n);
            for c in 0..3 {
                d[c] = (acc[c] / (n * n) * al / 255) as u8;
            }
            d[3] = al as u8;
        }
    }
    Some(out)
}
