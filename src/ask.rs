//! "Ask": a quick question box in the panel. Answers the time and date, arithmetic and
//! currency conversion (rates from open.er-api.com) on the spot, translates English <->
//! Vietnamese ("dịch ...", Google Translate); anything else is handed to a web search in the browser.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::ask_more::More;
use crate::events::{Event, emit};
use crate::i18n::{is_vi, tr};

pub enum Reply {
    /// answered right away
    Text(String),
    /// a new password: shown, and copied without the clipboard's histories keeping it
    Secret(String),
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
    if let Some(t) = units(&low) {
        return Reply::Text(t);
    }
    if is_speed_test(&low) {
        std::thread::spawn(|| {
            // debug: ISLAND_SPEED_DEMO=1 answers at once without the network (for screenshots)
            let r = match if std::env::var_os("ISLAND_SPEED_DEMO").is_some() { Some((351.8, 71)) } else { crate::net::speed_test() } {
                Some((mbps, ping)) => (format!("↓ {} Mbps  ·  ping {ping} ms", number((mbps * 10.0).round() / 10.0)), false),
                None => (tr("Could not reach the speed test server", "Không nối được máy chủ đo").to_string(), false),
            };
            *RESULT.lock().unwrap() = Some(r);
            emit(Event::Redraw);
        });
        return Reply::Pending(tr("Measuring the connection (about 10 s)…", "Đang đo mạng (khoảng 10 giây)…"));
    }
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
                Some((t, _, _)) => (t, true),
                None => (tr("Could not translate", "Không dịch được").to_string(), false),
            };
            *RESULT.lock().unwrap() = Some(r);
            emit(Event::Redraw);
        });
        return Reply::Pending(tr("Translating…", "Đang dịch…"));
    }
    match crate::ask_more::answer(q, (ymd.0, ymd.1, ymd.2)) {
        Some(More::Text(t)) => return Reply::Text(t),
        Some(More::Secret(p)) => return Reply::Secret(p),
        Some(More::City(i)) => {
            std::thread::spawn(move || {
                // (the first time, Windows' time zones are looked through first)
                let at = (0..40).find_map(|_| crate::widgets::city_time(i).or_else(|| { std::thread::sleep(Duration::from_millis(50)); None }));
                let c = crate::widgets::CITIES[i];
                let text = at.map_or(tr("Could not read that clock", "Không xem được giờ nơi đó").into(), |(h, m, day)| {
                    let day = match day { 1 => tr("tomorrow there", "bên đó đã sang ngày mai"), -1 => tr("still yesterday there", "bên đó vẫn là hôm qua"), _ => tr("the same day", "cùng ngày") };
                    format!("{} {h}:{m:02} · {day}", tr(c.0, c.1))
                });
                *RESULT.lock().unwrap() = Some((text, false));
                emit(Event::Redraw);
            });
            return Reply::Pending("…");
        }
        None => {}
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

/// Longest text sent for translation (bytes). shortcut: it travels in a GET URL (~3x when encoded), so a
/// longer screen of text is cut here; send it in parts (or POST) if that gets in the way.
pub(crate) const TRANSLATE_MAX: usize = 1800;
/// What the translator box takes (characters; Vietnamese letters take 2-3 bytes each).
pub const TRANSLATE_CHARS: usize = 700;

/// "dịch hello", "translate xin chào": the text to translate. "dịch" alone: what is on
/// the clipboard (handy right after Copy text). None: not a translation request.
/// "speed test", "tốc độ mạng", "đo mạng"… (the whole question)
fn is_speed_test(low: &str) -> bool {
    let q = low.trim().trim_end_matches(['?', '.', '!']).trim();
    ["speed test", "speedtest", "internet speed", "network speed", "tốc độ mạng", "toc do mang", "đo mạng", "do mang", "đo tốc độ mạng", "do toc do mang", "test mạng", "kiểm tra mạng", "tốc độ wifi", "đo wifi"]
        .contains(&q)
}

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
/// endpoint (free, no key; the source language is detected): (translation, from, to).
/// Line breaks (paragraphs, list items) are kept.
pub fn translate(text: &str) -> Option<(String, String, String)> {
    let mut cut = text.len().min(TRANSLATE_MAX);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let text = text[..cut].replace('\r', "");
    let first = if looks_vietnamese(&text) { "en" } else { "vi" };
    let (out, detected) = google(&text, "auto", first)?;
    // Vietnamese typed without accents is detected as such: then it goes to English
    if detected == first {
        let to = if first == "vi" { "en" } else { "vi" };
        return google(&text, "auto", to).map(|r| (r.0, r.1, to.to_string()));
    }
    Some((out, detected, first.to_string()))
}

/// The translator's: `sl` ("auto" to detect) into `tl`; (translation, from, to). Detected text
/// already in `tl` goes to English (or from English, to Vietnamese) instead, like `translate`.
pub fn translate_between(text: &str, sl: &str, tl: &str) -> Option<(String, String, String)> {
    let mut cut = text.len().min(TRANSLATE_MAX);
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let text = text[..cut].replace('\r', "");
    // translated before (typing back, an undo, a swap back): at once, no network
    type Entry = ((String, String, String), (String, String, String));
    static CACHE: std::sync::Mutex<Vec<Entry>> = std::sync::Mutex::new(Vec::new());
    let key = (text.clone(), sl.to_string(), tl.to_string());
    if let Some((_, r)) = CACHE.lock().unwrap().iter().find(|(k, _)| *k == key) {
        return Some(r.clone());
    }
    let (out, detected) = google(&text, sl, tl)?;
    let from = if sl == "auto" { detected } else { sl.to_string() };
    let r = if sl == "auto" && from == tl {
        let to = if tl == "en" { "vi" } else { "en" };
        google(&text, "auto", to).map(|r| (r.0, from, to.to_string()))?
    } else {
        (out, from, tl.to_string())
    };
    let mut cache = CACHE.lock().unwrap();
    if cache.len() >= 64 {
        cache.remove(0);
    }
    cache.push((key, r.clone()));
    Some(r)
}

/// Until when Google's main endpoint is left alone: it turned mig away ("429 Too many
/// requests"), so asking it first would only add a round trip to every translation.
static MAIN_OFF_UNTIL: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// (translation into `to`, detected source language)
fn google(text: &str, sl: &str, to: &str) -> Option<(String, String)> {
    let off = MAIN_OFF_UNTIL.lock().unwrap().is_some_and(|t| std::time::Instant::now() < t);
    if off {
        // the other one first; if that fails too, the main one may be back
        if let Some(r) = google_dict(text, sl, to) {
            return Some(r);
        }
    }
    let url = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={sl}&tl={to}&dt=t&q={}",
        url_encode(text)
    );
    let (status, body) = crate::net::get(&url)?;
    if status != 200 {
        // limited or gone: Google's other free endpoint, and that one first for a while
        *MAIN_OFF_UNTIL.lock().unwrap() = Some(std::time::Instant::now() + std::time::Duration::from_secs(15 * 60));
        return if off { None } else { google_dict(text, sl, to) };
    }
    *MAIN_OFF_UNTIL.lock().unwrap() = None;
    // [[["translated part", "source part", ...], ...], null, "en", ...]
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let out: String = v.get(0)?.as_array()?.iter().filter_map(|p| p.get(0)?.as_str()).collect();
    let detected = v.get(2).and_then(|d| d.as_str()).unwrap_or("").to_string();
    let out = out.trim().to_string();
    (!out.is_empty()).then_some((out, detected))
}

/// The same through the endpoint of Google's dictionary extension (free, no key), when the
/// first one turns mig away.
fn google_dict(text: &str, sl: &str, to: &str) -> Option<(String, String)> {
    let url = format!("https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl={sl}&tl={to}&q={}", url_encode(text));
    let (status, body) = crate::net::get(&url)?;
    if status != 200 {
        return None;
    }
    dict_answer(&body)
}

/// `[["translation", "en"]]` (source detected) or `["translation"]`.
fn dict_answer(body: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let first = v.get(0)?;
    let (out, from) = match first.as_str() {
        Some(s) => (s, ""),
        None => (first.get(0)?.as_str()?, first.get(1).and_then(|d| d.as_str()).unwrap_or("")),
    };
    let out = out.trim().to_string();
    (!out.is_empty()).then_some((out, from.to_string()))
}

pub(crate) fn url_encode(s: &str) -> String {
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


// ---------------------------------------------------------------- units

/// The units "5 km sang dặm" knows: kind, how many of the kind's base unit one is, the label
/// shown, and the names it goes by (lower case). Temperatures are worked out apart.
const UNITS: &[(u8, f64, &str, &[&str])] = &[
    // length (m)
    (0, 0.001, "mm", &["mm", "milimet", "millimeter", "millimeters"]),
    (0, 0.01, "cm", &["cm", "centimet", "centimeter", "centimeters"]),
    (0, 1.0, "m", &["m", "mét", "met", "meter", "meters", "metre"]),
    (0, 1000.0, "km", &["km", "kilomet", "kilometer", "kilometers", "cây số"]),
    (0, 0.0254, "inch", &["inch", "inches"]),
    (0, 0.3048, "ft", &["ft", "feet", "foot"]),
    (0, 0.9144, "yd", &["yd", "yard", "yards"]),
    (0, 1609.344, "mi", &["mi", "mile", "miles", "dặm"]),
    // mass (kg)
    (1, 0.000_001, "mg", &["mg", "miligam", "milligram", "milligrams"]),
    (1, 0.001, "g", &["g", "gam", "gram", "grams"]),
    (1, 0.1, "lạng", &["lạng"]),
    (1, 1.0, "kg", &["kg", "ký", "kí", "kilogram", "kilograms", "kilo"]),
    (1, 1000.0, "tấn", &["tấn", "tonne", "tonnes", "ton", "tons"]),
    (1, 0.453_592_37, "lb", &["lb", "lbs", "pound", "pounds", "pao"]),
    (1, 0.028_349_523_125, "oz", &["oz", "ounce", "ounces"]),
    // volume (l)
    (2, 0.001, "ml", &["ml", "mililit", "milliliter", "milliliters"]),
    (2, 1.0, "l", &["l", "lít", "lit", "liter", "liters", "litre"]),
    (2, 3.785_411_784, "gal", &["gal", "gallon", "gallons"]),
    (2, 0.236_588_236_5, "cup", &["cup", "cups"]),
    // speed (m/s)
    (3, 1.0 / 3.6, "km/h", &["km/h", "kmh", "kph", "km/giờ"]),
    (3, 0.447_04, "mph", &["mph"]),
    (3, 1.0, "m/s", &["m/s"]),
    (3, 0.514_444, "knot", &["knot", "knots", "hải lý/giờ"]),
    // area (m²)
    (4, 1.0, "m²", &["m2", "m²", "mét vuông"]),
    (4, 1_000_000.0, "km²", &["km2", "km²"]),
    (4, 10_000.0, "ha", &["ha", "hecta", "hectare", "hectares"]),
    (4, 4_046.856_422_4, "acre", &["acre", "acres", "mẫu anh"]),
    (4, 0.092_903_04, "ft²", &["ft2", "ft²"]),
    // data (bytes, 1024 a step as Windows counts)
    (5, 1.0, "byte", &["byte", "bytes"]),
    (5, 1024.0, "KB", &["kb"]),
    (5, 1_048_576.0, "MB", &["mb"]),
    (5, 1_073_741_824.0, "GB", &["gb"]),
    (5, 1_099_511_627_776.0, "TB", &["tb"]),
    // temperature (worked out in temperature())
    (6, 0.0, "°C", &["°c", "độ c", "c", "celsius"]),
    (6, 1.0, "°F", &["°f", "độ f", "f", "fahrenheit"]),
    (6, 2.0, "K", &["kelvin"]),
];

/// "5 km sang dặm", "30 độ c to f", "2,5 kg in lb": the answer, "5 km = 3,11 mi".
fn units(s: &str) -> Option<String> {
    // the amount: the first number (a comma before 1-2 digits is a decimal one), maybe negative
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let digits: String = s[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',').collect();
    let digits = digits.trim_end_matches(['.', ',']);
    let decimal_comma = !digits.contains('.') && digits.rsplit_once(',').is_some_and(|(_, b)| b.len() != 3);
    // in Vietnamese "1.000" is a thousand (dots between groups of 3)
    let dot_groups = is_vi() && !digits.contains(',') && digits.contains('.') && digits.split('.').skip(1).all(|g| g.len() == 3);
    let clean = if dot_groups { digits.replace('.', "") } else if decimal_comma { digits.replace(',', ".") } else { digits.replace(',', "") };
    let mut amount: f64 = clean.parse().ok()?;
    if s[..start].trim_end().ends_with('-') {
        amount = -amount;
    }
    // every unit named, in order; a longer name wins over one inside it ("km/h" over "km")
    let mut hits: Vec<(usize, usize, usize)> = Vec::new();
    for (u, (_, _, _, names)) in UNITS.iter().enumerate() {
        for n in *names {
            let mut from = 0;
            while let Some(i) = find_word(&s[from..], n).map(|i| i + from) {
                hits.push((i, i + n.len(), u));
                from = i + n.len();
            }
        }
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut taken: Vec<usize> = Vec::new();
    let mut end = 0;
    for (i, e, u) in hits {
        if i >= end && i >= start + digits.len() {
            taken.push(u);
            end = e;
        }
    }
    let from = *taken.first()?;
    let kind = UNITS[from].0;
    let to = *taken.iter().skip(1).find(|&&u| UNITS[u].0 == kind && u != from)?;
    let out = if kind == 6 {
        let c = match UNITS[from].1 as u8 {
            0 => amount,
            1 => (amount - 32.0) * 5.0 / 9.0,
            _ => amount - 273.15,
        };
        match UNITS[to].1 as u8 {
            0 => c,
            1 => c * 9.0 / 5.0 + 32.0,
            _ => c + 273.15,
        }
    } else {
        amount * UNITS[from].1 / UNITS[to].1
    };
    // a few significant digits are plenty
    let round = |v: f64| if v == 0.0 { 0.0 } else { let p = 10f64.powi(4 - v.abs().log10().floor() as i32); (v * p).round() / p };
    Some(format!("{} {} = {} {}", number(amount), UNITS[from].2, number(round(out)), UNITS[to].2))
}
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
    fn speed_test_questions() {
        for q in ["đo mạng", "tốc độ mạng?", "speed test", " speedtest "] {
            assert!(super::is_speed_test(q), "{q}");
        }
        for q in ["đo mạng lan", "tốc độ", "speed"] {
            assert!(!super::is_speed_test(q), "{q}");
        }
    }

    #[test]
    fn unit_conversions() {
        let _one = crate::i18n::LANGUAGE.lock().unwrap_or_else(|e| e.into_inner());
        let vi = crate::i18n::is_vi();
        crate::i18n::set_vi(false);
        assert_eq!(units("5 km to miles").as_deref(), Some("5 km = 3.11 mi"));
        assert_eq!(units("100 c sang f").as_deref(), Some("100 °C = 212 °F"));
        assert_eq!(units("-40 độ f sang độ c").as_deref(), Some("-40 °F = -40 °C"));
        assert_eq!(units("2,5 kg in lb").as_deref(), Some("2.5 kg = 5.51 lb"));
        assert_eq!(units("100 km/h to mph").as_deref(), Some("100 km/h = 62.14 mph"));
        assert_eq!(units("1 gb sang mb").as_deref(), Some("1 GB = 1,024 MB"));
        // not conversions: one unit, two kinds, no number, money
        assert_eq!(units("5 km"), None);
        assert_eq!(units("vitamin c 500 mg"), None);
        assert_eq!(units("km sang dặm"), None);
        assert_eq!(units("100 usd to vnd"), None);
        crate::i18n::set_vi(true);
        assert_eq!(units("1.000 m sang km").as_deref(), Some("1.000 m = 1 km"));
        assert_eq!(units("1,5 km sang m").as_deref(), Some("1,5 km = 1.500 m"));
        crate::i18n::set_vi(vi);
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
    fn dictionary_answers() {
        assert_eq!(dict_answer(r#"[["Chào buổi sáng","en"]]"#), Some(("Chào buổi sáng".into(), "en".into())));
        assert_eq!(dict_answer(r#"["Xin chào"]"#), Some(("Xin chào".into(), String::new())));
        assert_eq!(dict_answer("<html>Sorry"), None);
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
        let (vi, from, to) = translate("Good morning").expect("en -> vi");
        assert!(looks_vietnamese(&vi) && from == "en" && to == "vi", "{vi} {from} {to}");
        // line breaks survive
        let (two, _, _) = translate("Good morning\nGood night").expect("two lines");
        assert_eq!(two.lines().count(), 2, "{two}");
        let (en, _, _) = translate("Chúc ngủ ngon").expect("vi -> en");
        assert!(!looks_vietnamese(&en), "{en}");
        let (plain, _, _) = translate("chuc ngu ngon").expect("unaccented vi -> en");
        assert!(plain.to_lowercase().contains("night"), "{plain}");
    }
}
