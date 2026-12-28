use crate::{i18n::tr, textbox::TextBox};
pub const LIMIT: usize = 8192;
use std::sync::mpsc::{Receiver, TryRecvError};
pub const LANGS: [(&str, &str, &str); 10] = [
    ("vi", "Vietnamese", "Tiếng Việt"),
    ("en", "English", "Tiếng Anh"),
    ("zh-CN", "Chinese", "Tiếng Trung"),
    ("ja", "Japanese", "Tiếng Nhật"),
    ("ko", "Korean", "Tiếng Hàn"),
    ("th", "Thai", "Tiếng Thái"),
    ("fr", "French", "Tiếng Pháp"),
    ("de", "German", "Tiếng Đức"),
    ("es", "Spanish", "Tây Ban Nha"),
    ("ru", "Russian", "Tiếng Nga"),
];
#[derive(Debug, PartialEq, Eq)]
pub struct Pair(pub usize, pub usize);
impl Default for Pair {
    fn default() -> Self {
        Self(0, 1)
    }
}
impl Pair {
    fn parse(saved: &str) -> Self {
        let find = |code: &str| LANGS.iter().position(|l| l.0 == code);
        saved
            .split_once(',')
            .and_then(|(a, b)| Some(Self(find(a)?, find(b)?)))
            .filter(|p| p.0 != p.1)
            .unwrap_or_default()
    }
    fn choose(&mut self, source: bool, i: usize) {
        if i >= LANGS.len() {
            return;
        }
        if (source && i == self.1) || (!source && i == self.0) {
            self.swap()
        } else if source {
            self.0 = i
        } else {
            self.1 = i
        }
    }
    fn swap(&mut self) {
        std::mem::swap(&mut self.0, &mut self.1)
    }
    fn saved(&self) -> String {
        format!("{},{}", LANGS[self.0].0, LANGS[self.1].0)
    }
}
#[derive(Default)]
pub struct Desk {
    pub pair: Pair,
    pub picking: Option<bool>,
    pending: Option<Receiver<Option<String>>>,
    pub page: u8,
    pub previous: u8,
    pub edit: TextBox,
    pub message: &'static str,
    pub qr: Option<(Vec<bool>, usize)>,
    pub offset: usize,
    pub filter: String,
    pub day: u8,
    pub kind: u8,
    pub changed: Option<std::time::Instant>,
}
impl Desk {
    pub fn load() -> Self {
        let pair = Pair::parse(&crate::reg::get_string("TextLanguages").unwrap_or_default());
        Self {
            pair,
            ..Default::default()
        }
    }
    pub fn languages(&mut self, op: u8) {
        let pick = self.picking;
        self.reset();
        match op {
            21 | 22 => {
                self.picking = Some(op == 21);
                return;
            }
            23 => self.pair.swap(),
            30..=39 => {
                if let Some(src) = pick {
                    self.pair.choose(src, (op - 30) as usize)
                } else {
                    return;
                }
            }
            _ => return,
        }
        crate::reg::set_string("TextLanguages", &self.pair.saved());
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn translate(&mut self) {
        self.request(false)
    }
    pub fn translate_auto(&mut self) {
        self.request(true)
    }
    fn request(&mut self, auto: bool) {
        if self.busy() {
            return;
        }
        self.reset();
        let input = self.edit.selected().unwrap_or(&self.edit.text);
        if input.trim().is_empty() {
            self.message = tr("Enter text first", "Nhập văn bản trước");
            return;
        }
        if input.contains('@') {
            self.message = tr(
                "Select text without an email address",
                "Chọn đoạn không chứa ký tự @",
            );
            return;
        }
        if input.len() > crate::ask::TRANSLATE_MAX {
            self.message = tr("Select a shorter passage", "Chọn đoạn ngắn hơn để dịch");
            return;
        }
        let input = input.to_owned();
        let (from, to) = (
            if auto { "auto" } else { LANGS[self.pair.0].0 },
            LANGS[self.pair.1].0,
        );
        let (tx, rx) = std::sync::mpsc::channel();
        self.pending = Some(rx);
        self.message = tr("Translating…", "Đang dịch…");
        std::thread::spawn(move || {
            let result = crate::ask::translate_between(&input, from, to).map(|v| v.0);
            let _ = tx.send(result);
            crate::events::emit(crate::events::Event::Redraw);
        });
    }
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(r) => r,
            _ => None,
        };
        self.pending = None;
        let Some(out) = result.filter(|v| !v.trim().is_empty()) else {
            self.message = tr(
                "Translation failed. Try again.",
                "Chưa dịch được. Thử lại sau.",
            );
            return true;
        };
        let old = self
            .edit
            .selected()
            .unwrap_or(&self.edit.text)
            .chars()
            .count();
        if self.edit.text.chars().count() - old + out.chars().count() > LIMIT {
            self.message = tr("Translation too long", "Bản dịch quá dài");
            return true;
        }
        if self.edit.sel().is_some() {
            self.edit.insert(&out, LIMIT)
        } else {
            self.edit.set(out)
        }
        self.message = tr(
            "Translated · Ctrl+Z to undo",
            "Đã dịch · Ctrl+Z để hoàn tác",
        );
        true
    }

    pub fn switch(&mut self, page: u8) {
        self.previous = self.page;
        self.changed = (page != self.page).then(std::time::Instant::now);
        self.page = page;
        self.reset();
    }
    pub fn reset(&mut self) {
        self.pending = None;
        self.picking = None;
        self.qr = None;
        self.message = "";
    }
    pub fn tool(&mut self, op: u8) {
        self.reset();
        if op == 12 {
            let qr = crate::remote::qr(&self.edit.text);
            if qr.1 == 0 || qr.1 > 101 || self.edit.text.is_empty() {
                self.message = tr("Shorter text needed", "Cần đoạn chữ ngắn")
            } else {
                self.qr = Some(qr)
            }
            return;
        }
        match transform(op, &self.edit.text) {
            Some(out) if out.chars().count() <= LIMIT => {
                if self.edit.text != out {
                    self.edit.set(out)
                }
            }
            Some(_) => self.message = tr("Over 8192 characters", "Quá 8192 ký tự"),
            None => {
                self.message = if op == 11 {
                    tr("Invalid Base64 or UTF-8", "Sai Base64 hoặc UTF-8")
                } else {
                    tr("Invalid JSON", "JSON không hợp lệ")
                }
            }
        }
    }
}
fn keyboard(s: &str) -> String {
    let en = "qwertyuiop[]asdfghjkl;'zxcvbnm,./QWERTYUIOP{}ASDFGHJKL:\"ZXCVBNM<>?~\u{60}";
    let ru = "йцукенгшщзхъфывапролджэячсмитьбю.ЙЦУКЕНГШЩЗХЪФЫВАПРОЛДЖЭЯЧСМИТЬБЮ,Ёё";
    let (src, dst) = if s
        .chars()
        .any(|c| ('А'..='я').contains(&c) || matches!(c, 'Ё' | 'ё'))
    {
        (ru, en)
    } else {
        (en, ru)
    };
    let map: std::collections::HashMap<_, _> = src.chars().zip(dst.chars()).collect();
    s.chars()
        .map(|c| map.get(&c).copied().unwrap_or(c))
        .collect()
}
fn latin(s: &str) -> String {
    let table = [
        "a", "b", "v", "g", "d", "e", "yo", "zh", "z", "i", "y", "k", "l", "m", "n", "o", "p", "r",
        "s", "t", "u", "f", "kh", "ts", "ch", "sh", "shch", "", "y", "", "e", "yu", "ya",
    ];
    let mut out = String::new();
    for c in s.chars() {
        if let Some(i) = "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"
            .chars()
            .position(|a| Some(a) == c.to_lowercase().next())
        {
            let mut part = table[i].to_owned();
            if c.is_uppercase() && !part.is_empty() {
                part[..1].make_ascii_uppercase()
            }
            out.push_str(&part);
        } else {
            out.push(c)
        }
    }
    out
}
pub(crate) fn base64(s: &str, decode: bool) -> Option<String> {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    if !decode {
        for chunk in s.as_bytes().chunks(3) {
            let n = (chunk[0] as u32) << 16
                | (chunk.get(1).copied().unwrap_or(0) as u32) << 8
                | chunk.get(2).copied().unwrap_or(0) as u32;
            for i in 0..4 {
                out.push(if i > chunk.len() {
                    b'='
                } else {
                    ABC[((n >> (18 - i * 6)) & 63) as usize]
                })
            }
        }
    } else {
        let b: Vec<_> = s.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
        if b.len() % 4 != 0 {
            return None;
        }
        for (i, group) in b.chunks_exact(4).enumerate() {
            let mut n = 0u32;
            let mut pad = 0;
            for &c in group {
                n <<= 6;
                if c == b'=' {
                    pad += 1
                } else {
                    if pad > 0 {
                        return None;
                    }
                    n |= ABC.iter().position(|&v| v == c)? as u32
                }
            }
            if pad > 2 || (pad > 0 && (i * 4 + 4 != b.len() || n & ((1 << (8 * pad)) - 1) != 0)) {
                return None;
            }
            out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
        }
    }
    String::from_utf8(out).ok()
}
fn transform(op: u8, s: &str) -> Option<String> {
    Some(match op {
        24 => keyboard(s),
        1 => latin(s),
        2 => s.to_uppercase(),
        3 => s.to_lowercase(),
        4 | 5 => {
            let mut cap = true;
            let mut out = String::new();
            for c in s.chars() {
                if c.is_alphabetic() {
                    if cap {
                        out.extend(c.to_uppercase())
                    } else {
                        out.extend(c.to_lowercase())
                    }
                    cap = false
                } else {
                    if (op == 4 && !c.is_alphanumeric() && c != '\'')
                        || matches!(c, '.' | '?' | '!' | '\n')
                    {
                        cap = true
                    }
                    out.push(c)
                }
            }
            out
        }
        6 => s.trim().into(),
        7 => s
            .split('\n')
            .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n"),
        8 | 9 => {
            let v: serde_json::Value = serde_json::from_str(s).ok()?;
            if op == 8 {
                serde_json::to_string_pretty(&v)
            } else {
                serde_json::to_string(&v)
            }
            .ok()?
        }
        10 | 11 => base64(s, op == 11)?,
        _ => return None,
    })
}
#[test]
fn tools() {
    assert_eq!(keyboard("Ghbdtn! Rfr ltkf?"), "Привет! Как дела,");
    assert_eq!(keyboard("Привет"), "Ghbdtn");
    assert_eq!(latin("Привет"), "Privet");
    assert_eq!(transform(5, "xIN CHÀO! mIG").unwrap(), "Xin chào! Mig");
    assert_eq!(transform(4, "đi hỌc").unwrap(), "Đi Học");
    assert_eq!(transform(7, " a   b \n c ").unwrap(), "a b\nc");
    assert_eq!(transform(9, " { \"a\": 1 } ").unwrap(), "{\"a\":1}");
    for s in ["a", "ab", "abc", "xin chào 📎"] {
        assert_eq!(base64(&base64(s, false).unwrap(), true).unwrap(), s)
    }
    for s in ["=", "ab==", "????", "AA=A"] {
        assert!(base64(s, true).is_none())
    }
}

#[test]
fn language_pairs() {
    assert_eq!(Pair::parse("bad,en"), Pair(0, 1));
    assert_eq!(Pair::parse("vi,vi"), Pair(0, 1));
    for a in 0..LANGS.len() {
        for b in 0..LANGS.len() {
            let mut p = Pair::default();
            p.choose(true, a);
            p.choose(false, b);
            assert_ne!(p.0, p.1);
            assert_eq!(p.1, b);
            if a != b {
                assert_eq!(p.0, a)
            }
            assert_eq!(Pair::parse(&p.saved()), p);
            p.swap();
            assert_eq!(p.0, b);
        }
    }
}
#[test]
fn translation_result_is_undoable_and_cancellable() {
    let mut d = Desk::default();
    d.edit.set("Xin chào mig".into());
    d.edit.go(0, false);
    d.edit.go(8, true);
    let (tx, rx) = std::sync::mpsc::channel();
    d.pending = Some(rx);
    tx.send(Some("Hello".into())).unwrap();
    assert!(d.poll());
    assert_eq!(d.edit.text, "Hello mig");
    d.edit.undo(true);
    assert_eq!(d.edit.text, "Xin chào mig");
    let (tx, rx) = std::sync::mpsc::channel();
    d.pending = Some(rx);
    d.reset();
    assert!(tx.send(Some("stale".into())).is_err());
    assert!(!d.poll());
    d.edit.set("á".repeat(901));
    d.translate();
    assert!(!d.busy());
}
