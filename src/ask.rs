//! "Ask": a quick question box in the panel. Answers the time and date, arithmetic and
//! currency conversion (rates from open.er-api.com) on the spot, translates English <->
//! Vietnamese ("dịch ...", Google Translate); anything else is handed to a web search in the browser.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::events::{Event, emit};
use crate::i18n::{is_vi, tr};

pub enum Reply {
    /// answered right away
    Text(String),
    /// being fetched (rates, a translation); shows this until the answer arrives via `take_result`
    Pending(&'static str),
    /// nothing local: search the web for it
    Web,
}

/// Latest fetched answer, and whether it goes on the clipboard too (a translation).
static RESULT: Mutex<Option<(String, bool)>> = Mutex::new(None);
/// Cached rates: base currency, fetched at, JSON body.
static RATES: Mutex<Option<(String, Instant, String)>> = Mutex::new(None);

pub fn take_result() -> Option<(String, bool)> {
    RESULT.lock().unwrap().take()
}

pub fn reply(q: &str, clock: &str, ymd: (u16, u16, u16, u16)) -> Reply {
    let q = q.trim();
    if q.is_empty() {
        return Reply::Text(String::new());
    }
    let low = q.to_lowercase();
    if let Some((amount, from, to)) = currency(&low) {
        std::thread::spawn(move || {
            let text = convert(amount, from, to)
                .unwrap_or_else(|| tr("Could not get exchange rates", "Không lấy được tỷ giá").to_string());
            *RESULT.lock().unwrap() = Some((text, false));
            emit(Event::Redraw);
        });
        return Reply::Pending(tr("Looking up rates…", "Đang lấy tỷ giá…"));
    }
    if let Some(text) = translate_request(q) {
        if text.trim().is_empty() {
            return Reply::Text(tr("Nothing to translate", "Không có chữ để dịch").into());
        }
        std::thread::spawn(move || {
            let r = match translate(&text) {
                Some(t) => (t, true),
                None => (tr("Could not translate", "Không dịch được").to_string(), false),
            };
            *RESULT.lock().unwrap() = Some(r);
            emit(Event::Redraw);
        });
        return Reply::Pending(tr("Translating…", "Đang dịch…"));
    }
    if let Some(v) = calc(&low) {
        return Reply::Text(format!("= {}", number(v)));
    }
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    if has(&["mấy giờ", "giờ", "time", "clock"]) {
        return Reply::Text(format!("{} {clock}", tr("It is", "Bây giờ là")));
    }
    if has(&["ngày", "hôm nay", "thứ mấy", "date", "today", "day"]) {
        return Reply::Text(crate::i18n::date_line(ymd.0, ymd.1, ymd.2, ymd.3));
    }
    Reply::Web
}

// ---------------------------------------------------------------- translation

/// Longest text sent for translation (it travels in the URL).
const TRANSLATE_MAX: usize = 480;

/// "dịch hello", "translate xin chào": the text to translate. "dịch" alone: what is on
/// the clipboard (handy right after Copy text). None: not a translation request.
fn translate_request(q: &str) -> Option<String> {
    let low = q.to_lowercase();
    for p in ["dịch", "dich", "translate"] {
        let Some(rest) = low.strip_prefix(p) else { continue };
        if !(rest.is_empty() || rest.starts_with([' ', ':'])) {
            continue; // "dịch vụ" is a search, not a translation
        }
        // same byte offset in the original (lowercasing these prefixes keeps lengths)
        let text = q.get(p.len()..).unwrap_or("").trim_start_matches([' ', ':']).trim();
        if text.is_empty() {
            return Some(crate::clip::read_text(windows::Win32::Foundation::HWND::default()).unwrap_or_default());
        }
        return Some(text.to_string());
    }
    None
}

/// Does `s` look Vietnamese (has its letters with diacritics)?
fn looks_vietnamese(s: &str) -> bool {
    s.chars().any(|c| {
        "ăâđêôơưĂÂĐÊÔƠƯàáãèéìíòóõùúýÀÁÃÈÉÌÍÒÓÕÙÚÝ".contains(c) || ('\u{1EA0}'..='\u{1EF9}').contains(&c)
    })
}

/// Vietnamese -> English or anything else -> Vietnamese, with Google Translate's public
/// endpoint (free, no key; the source language is detected).
fn translate(text: &str) -> Option<String> {
    let mut cut = text.len().min(TRANSLATE_MAX);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let text = text[..cut].replace(['\r', '\n'], " ");
    let first = if looks_vietnamese(&text) { "en" } else { "vi" };
    let (out, detected) = google(&text, first)?;
    // Vietnamese typed without accents is detected as such: then it goes to English
    if detected == first {
        return google(&text, if first == "vi" { "en" } else { "vi" }).map(|r| r.0);
    }
    Some(out)
}

/// (translation into `to`, detected source language)
fn google(text: &str, to: &str) -> Option<(String, String)> {
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl=auto&tl={to}&dt=t&q={}",
        url_encode(text)
    );
    let (status, body) = crate::net::get(&url)?;
    if status != 200 {
        return None;
    }
    // [[["translated part", "source part", ...], ...], null, "en", ...]
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let out: String = v.get(0)?.as_array()?.iter().filter_map(|p| p.get(0)?.as_str()).collect();
    let detected = v.get(2).and_then(|d| d.as_str()).unwrap_or("").to_string();
    let out = out.trim().to_string();
    (!out.is_empty()).then_some((out, detected))
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Open a web search for `q` in the default browser.
pub fn search_web(q: &str) {
    let enc: String = q
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect();
    crate::controls::open_url(&format!("https://www.google.com/search?q={enc}"));
}

// ---------------------------------------------------------------- arithmetic

/// Evaluate `12*7`, `(3+4)^2`, `15% của 200` style input; None if it is not arithmetic.
fn calc(s: &str) -> Option<f64> {
    let s = s.replace("của", "*").replace(" of ", "*").replace('x', "*").replace('×', "*").replace('÷', "/").replace(':', "/");
    let s = s.trim().trim_end_matches('=').trim();
    if !s.chars().any(|c| c.is_ascii_digit()) || !s.chars().all(|c| c.is_ascii_digit() || "+-*/%^()., ".contains(c)) {
        return None;
    }
    // a lone number is not a question
    if !s.chars().any(|c| "+-*/%^".contains(c)) {
        return None;
    }
    let toks: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    let mut p = Parser { t: &toks, i: 0 };
    let v = p.expr()?;
    (p.i == toks.len() && v.is_finite()).then_some(v)
}

struct Parser<'a> {
    t: &'a [char],
    i: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.t.get(self.i).copied()
    }
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(c @ ('+' | '-')) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if c == '+' { v + r } else { v - r };
        }
        Some(v)
    }
    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let Some(c @ ('*' | '/')) = self.peek() {
            self.i += 1;
            let r = self.power()?;
            v = if c == '*' { v * r } else { v / r };
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if self.peek() == Some('^') {
            self.i += 1;
            let e = self.power()?;
            return Some(b.powf(e));
        }
        Some(b)
    }
    fn unary(&mut self) -> Option<f64> {
        if self.peek() == Some('-') {
            self.i += 1;
            return Some(-self.unary()?);
        }
        let mut v = self.atom()?;
        // 15% = 0.15
        while self.peek() == Some('%') {
            self.i += 1;
            v /= 100.0;
        }
        Some(v)
    }
    fn atom(&mut self) -> Option<f64> {
        if self.peek() == Some('(') {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != Some(')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.' || c == ',') {
            self.i += 1;
        }
        let raw: String = self.t[start..self.i].iter().collect();
        // "1,5" is a decimal comma; "1,000" groups thousands
        let num = if raw.contains('.') || raw.split(',').skip(1).all(|g| g.len() == 3) && raw.contains(',') {
            raw.replace(',', "")
        } else {
            raw.replace(',', ".")
        };
        num.parse().ok()
    }
}

/// 1234567.891 -> "1,234,567.89" (English) / "1.234.567,89" (Vietnamese)
fn number(v: f64) -> String {
    let neg = v < 0.0;
    let v = v.abs();
    let decimals = if v >= 1000.0 || v.fract() == 0.0 { 0 } else if v >= 1.0 { 2 } else { 6 };
    let s = format!("{v:.decimals$}");
    let (int, frac) = s.split_once('.').map_or((s.as_str(), ""), |(a, b)| (a, b));
    let frac = frac.trim_end_matches('0');
    let (group, dot) = if is_vi() { ('.', ',') } else { (',', '.') };
    let mut out = String::new();
    for (i, ch) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(group);
        }
        out.push(ch);
    }
    if !frac.is_empty() {
        out.push(dot);
        out.push_str(frac);
    }
    if neg { format!("-{out}") } else { out }
}

// ---------------------------------------------------------------- currency

const CURRENCIES: &[(&str, &[&str])] = &[
    ("USD", &["usd", "đô", "dollar", "dollars", "$"]),
    ("VND", &["vnd", "vnđ", "đồng", "dong"]),
    ("EUR", &["eur", "euro", "€"]),
    ("JPY", &["jpy", "yên", "yen", "¥"]),
    ("KRW", &["krw", "won"]),
    ("CNY", &["cny", "tệ", "nhân dân tệ", "yuan"]),
    ("GBP", &["gbp", "bảng anh", "pound", "£"]),
    ("THB", &["thb", "baht", "bạt"]),
    ("SGD", &["sgd"]),
    ("AUD", &["aud"]),
    ("TWD", &["twd", "đài tệ"]),
];

/// "100 usd", "50k vnd sang usd", "20 euro to yen" -> (amount, from, to)
fn currency(s: &str) -> Option<(f64, &'static str, &'static str)> {
    // find the amount: the first number, "k" = thousand, "tr"/"m" = million
    let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    if digits.is_empty() {
        return None;
    }
    let mut amount: f64 = digits.replace(',', "").parse().ok()?;
    let after = &s[s.find(&digits)? + digits.len()..];
    let after_t = after.trim_start();
    if after_t.starts_with("tr") || after_t.starts_with("m ") || after_t == "m" {
        amount *= 1_000_000.0;
    } else if after_t.starts_with('k') {
        amount *= 1000.0;
    }
    // currencies in the order they appear
    let mut found: Vec<(usize, &'static str)> = Vec::new();
    for (code, names) in CURRENCIES {
        if let Some(pos) = names.iter().filter_map(|n| find_word(s, n)).min() {
            found.push((pos, code));
        }
    }
    found.sort();
    let from = found.first()?.1;
    let to = found.get(1).map(|f| f.1).unwrap_or(if from == "VND" { "USD" } else { "VND" });
    (from != to).then_some((amount, from, to))
}

/// Position of `w` in `s` as a whole word (symbols match anywhere).
fn find_word(s: &str, w: &str) -> Option<usize> {
    let symbol = !w.chars().any(|c| c.is_alphanumeric());
    let mut from = 0;
    while let Some(i) = s[from..].find(w).map(|i| i + from) {
        let before = s[..i].chars().next_back();
        let after = s[i + w.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphabetic());
        if symbol || (edge(before) && edge(after)) {
            return Some(i);
        }
        from = i + w.len();
    }
    None
}

fn convert(amount: f64, from: &str, to: &str) -> Option<String> {
    let body = {
        let cached = RATES.lock().unwrap().clone();
        match cached {
            Some((base, at, body)) if base == from && at.elapsed() < Duration::from_secs(6 * 3600) => body,
            _ => {
                let (status, body) = crate::net::get(&format!("https://open.er-api.com/v6/latest/{from}"))?;
                if status != 200 {
                    return None;
                }
                *RATES.lock().unwrap() = Some((from.to_string(), Instant::now(), body.clone()));
                body
            }
        }
    };
    // "rates":{..., "VND":26123.5, ...}
    let key = format!("\"{to}\":");
    let i = body.find(&key)? + key.len();
    let rate: f64 = body[i..].chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == 'e' || *c == '-').collect::<String>().parse().ok()?;
    Some(format!("{} {from} = {} {to}", number(amount), number(amount * rate)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic() {
        assert_eq!(calc("12*7"), Some(84.0));
        assert_eq!(calc("(3+4)^2"), Some(49.0));
        assert_eq!(calc("15% của 200"), Some(30.0));
        assert_eq!(calc("10 / 4"), Some(2.5));
        assert_eq!(calc("1,5 + 1"), Some(2.5));
        assert_eq!(calc("1,000 * 2"), Some(2000.0));
        assert_eq!(calc("-3 + 5 ="), Some(2.0));
        assert_eq!(calc("42"), None);
        assert_eq!(calc("mấy giờ"), None);
    }

    #[test]
    fn currencies() {
        assert_eq!(currency("100 usd"), Some((100.0, "USD", "VND")));
        assert_eq!(currency("50k vnd sang usd"), Some((50_000.0, "VND", "USD")));
        assert_eq!(currency("20 euro to yen"), Some((20.0, "EUR", "JPY")));
        assert_eq!(currency("2tr đồng"), Some((2_000_000.0, "VND", "USD")));
        assert_eq!(currency("12*7"), None);
        assert_eq!(currency("100 dollars"), Some((100.0, "USD", "VND")));
    }

    #[test]
    fn translation_requests() {
        assert_eq!(translate_request("dịch Hello world").as_deref(), Some("Hello world"));
        assert_eq!(translate_request("Translate: Xin chào").as_deref(), Some("Xin chào"));
        assert_eq!(translate_request("dich good morning").as_deref(), Some("good morning"));
        assert_eq!(translate_request("dịch vụ ngân hàng"), Some("vụ ngân hàng".to_string()));
        assert_eq!(translate_request("dịchvụ"), None);
        assert_eq!(translate_request("12*7"), None);
        assert!(looks_vietnamese("Xin chào"));
        assert!(looks_vietnamese("Đà Nẵng"));
        assert!(!looks_vietnamese("Hello world"));
    }

    /// Goes online: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn translates_online() {
        let vi = translate("Good morning").expect("en -> vi");
        assert!(looks_vietnamese(&vi), "{vi}");
        let en = translate("Chúc ngủ ngon").expect("vi -> en");
        assert!(!looks_vietnamese(&en), "{en}");
        let plain = translate("chuc ngu ngon").expect("unaccented vi -> en");
        assert!(plain.to_lowercase().contains("night"), "{plain}");
    }
}
