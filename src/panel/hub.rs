//! Two tabs of the island: Screen time (how long each app was used today or over the week, a
//! bar a day) and AI (a tile per AI chat site; a click opens it in the browser).

use super::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------- icons

/// premultiplied RGBA, its size
type Pic = Arc<(u32, u32, Vec<u8>)>;

/// key → its picture (None: tried, there is none), filled on a thread of its own.
static PICS: Mutex<Option<HashMap<String, Option<Pic>>>> = Mutex::new(None);
static LOADING: Mutex<Vec<(String, Source)>> = Mutex::new(Vec::new());
/// entries whose icon could not be fetched, and when: asked for again a while later
static RETRY: Mutex<Vec<(String, std::time::Instant)>> = Mutex::new(Vec::new());
/// a running program's file name → its name as shown ("Path of Exile")
static NAMES: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// A running program (by its file name, "msedge.exe"): its icon and its name as shown, once
/// read in the background (None meanwhile, or when it has none).
pub(super) fn running_app(file: &str) -> (Option<Pic>, Option<String>) {
    let key = file.to_lowercase();
    let pic = pic(&format!("proc:{key}"), || Some(Source::Proc(key.clone())));
    let name = NAMES.lock().unwrap().as_ref().and_then(|m| m.get(&key).cloned());
    (pic, name)
}

#[derive(Clone)]
enum Source {
    /// an app counted by name: its program found first (usage::find_exe), then its icon
    App(String),
    /// a program running now, by its file name ("msedge.exe"): its icon, and its name as shown
    Proc(String),
    /// a site's icon (fetched once, then kept beside the settings)
    Site(String),
    /// one of the couple's pictures (love::picture)
    Love(bool),
}

/// One of the two on the love page, if a picture was chosen.
pub(super) fn love_picture(second: bool) -> Option<Pic> {
    let version = crate::love::PICTURES.load(std::sync::atomic::Ordering::Relaxed);
    pic(&format!("love:{second}:{version}"), || Some(Source::Love(second)))
}

/// The picture for `key`, asked for in the background the first time.
fn pic(key: &str, src: impl FnOnce() -> Option<Source>) -> Option<Pic> {
    let mut g = PICS.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if let Some(p) = map.get(key) {
        // Retry missing icons after a network or app update.
        let mut r = RETRY.lock().unwrap();
        let due = p.is_none() && r.iter().any(|(k, at)| k == key && at.elapsed().as_secs() >= 30);
        if !due {
            return p.clone();
        }
        r.retain(|(k, _)| k != key);
    }
    map.insert(key.to_string(), None);
    drop(g);
    let Some(src) = src() else { return None };
    let mut q = LOADING.lock().unwrap();
    let start = q.is_empty();
    q.push((key.to_string(), src));
    drop(q);
    if start {
        std::thread::spawn(load_pics);
    }
    None
}

fn usage_icon(name: &str, start: &mut Option<HashMap<String, String>>) -> Option<(u32, u32, Vec<u8>)> {
    let lower = name.to_lowercase();
    // Windows gives dllhost and temporary installers a generic application icon.
    if matches!(lower.as_str(), "com surrogate" | "setup/uninstall") {
        return None;
    }
    let exe = crate::usage::exe_of(name);
    if let Some(path) = exe.as_deref() {
        let file = std::path::Path::new(path);
        if let Some(package) = file.ancestors().find(|dir| dir.parent().and_then(|p| p.file_name()).is_some_and(|p| p.eq_ignore_ascii_case("WindowsApps"))) {
            // Packaged apps may record a helper executable instead of their launcher.
            for asset in ["Square44x44Logo.targetsize-64_altform-unplated.png", "Square44x44Logo.scale-200.png", "Square44x44Logo.png"] {
                let logo = package.join("assets").join(asset);
                if !logo.metadata().is_ok_and(|m| m.len() <= 1_048_576) {
                    continue;
                }
                if let Ok(pm) = tiny_skia::Pixmap::load_png(logo) {
                    return Some((pm.width(), pm.height(), pm.take()));
                }
            }
        } else if lower != "file explorer" && file.is_file() {
            if let Some(icon) = crate::pins::read_icon(path) {
                return Some(icon);
            }
        }
    }
    let apps = start.get_or_insert_with(crate::peek::start_apps);
    let id = apps.get(&lower).map(String::as_str)
        .or_else(|| (lower == "file explorer").then_some("Microsoft.Windows.Explorer"));
    if let Some(px) = id.and_then(|id| crate::peek::app_icon(id, 64)) {
        if px.chunks_exact(4).any(|p| p[3] > 0) {
            return Some((64, 64, px));
        }
    }
    let path = crate::usage::find_exe(name)?;
    if lower == "codex" && path.to_lowercase().contains("\\windowsapps\\") {
        return None;
    }
    crate::pins::read_icon(&path)
}

fn system_badge(name: &str) -> Option<([u8; 3], char)> {
    Some(match name.to_lowercase().as_str() {
        "file explorer" => ([213, 150, 28], IC_FOLDER),
        "com surrogate" => ([76, 111, 147], IC_GEAR),
        "setup/uninstall" => ([119, 83, 190], '\u{E896}'),
        "codex" => ([37, 108, 221], '\u{E756}'),
        _ => return None,
    })
}

fn load_pics() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let mut start = None;
    loop {
        let next = LOADING.lock().unwrap().first().cloned();
        let Some((key, src)) = next else { break };
        let got = match &src {
            Source::App(name) => usage_icon(name, &mut start),
            Source::Proc(file) => crate::usage::running_app(file).and_then(|(path, name)| {
                NAMES.lock().unwrap().get_or_insert_with(HashMap::new).insert(file.clone(), name);
                crate::pins::read_icon(&path)
            }),
            Source::Site(domain) => site_icon(domain),
            Source::Love(second) => tiny_skia::Pixmap::load_png(crate::love::picture(*second)).ok().map(|p| (p.width(), p.height(), p.take())),
        };
        if let Some(m) = PICS.lock().unwrap().as_mut() {
            if got.is_none() && !matches!(src, Source::Love(_)) && !matches!(&src, Source::App(n) if matches!(n.to_lowercase().as_str(), "com surrogate" | "setup/uninstall")) {
                RETRY.lock().unwrap().push((key.clone(), std::time::Instant::now()));
            }
            m.insert(key.clone(), got.map(Arc::new));
        }
        LOADING.lock().unwrap().retain(|(k, _)| *k != key);
        crate::events::emit(crate::events::Event::Redraw);
    }
    unsafe { CoUninitialize() };
}

/// A site's icon: kept in "ai-icons" beside the settings, fetched once (a 64 px PNG).
fn site_icon(domain: &str) -> Option<(u32, u32, Vec<u8>)> {
    let dir = crate::reg::settings_path().with_file_name("ai-icons");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("{}.png", domain.replace(['/', ':', '\\'], "_")));
    // (Google's stand-in for a site without an icon is a 16 px globe: not worth showing)
    let read = || {
        let bytes = std::fs::read(&file).ok()?;
        crate::convert::decode(&bytes, 64).ok().filter(|p| p.0 >= 24)
    };
    let mut got = read();
    if got.is_none() {
        // Google's service now and then fails for a site (it hands over to a server that
        // cannot reach it): then the site's own icon, then DuckDuckGo's copy
        let host = domain.split('/').next().unwrap_or(domain);
        let urls = [
            format!("https://www.google.com/s2/favicons?domain={domain}&sz=64"),
            format!("https://{host}/apple-touch-icon.png"),
            format!("https://icons.duckduckgo.com/ip3/{host}.ico"),
        ];
        for url in &urls {
            if crate::net::download(url, &file, &mut |_, _| {}) {
                got = read();
                if got.is_some() {
                    break;
                }
            }
        }
        if got.is_none() {
            let _ = std::fs::remove_file(&file);
            return None;
        }
    }
    let (w, h, mut px) = got?;
    for p in px.chunks_exact_mut(4) {
        let al = p[3] as u32;
        for v in &mut p[..3] {
            *v = (*v as u32 * al / 255) as u8;
        }
    }
    Some((w, h, px))
}

// ---------------------------------------------------------------- screen time

/// The days the tab adds up: 1 (today), 7 or 30.
pub fn stats_days() -> u32 {
    match crate::reg::get_dword(crate::reg::SETTINGS, "StatsDays") {
        Some(d @ (7 | 30)) => d,
        _ => 1,
    }
}

pub fn set_stats_days(d: u32) {
    crate::reg::set_dword(crate::reg::SETTINGS, "StatsDays", if matches!(d, 7 | 30) { d } else { 1 });
}

/// The bin was clicked once, then: a second click within a few seconds forgets the range shown.
static ARMED: Mutex<Option<std::time::Instant>> = Mutex::new(None);
const ARM_SECS: f32 = 4.0;

fn armed() -> bool {
    ARMED.lock().unwrap().is_some_and(|t| t.elapsed().as_secs_f32() < ARM_SECS)
}

/// A click on the bin: the first one asks, the second forgets what the tab shows.
pub fn stats_clear_click() {
    if armed() {
        crate::usage::forget(stats_days());
        *ARMED.lock().unwrap() = None;
    } else {
        *ARMED.lock().unwrap() = Some(std::time::Instant::now());
    }
}

/// "2 min", "1 h 05", "under 1 min".
fn span(secs: u64) -> String {
    let m = secs / 60;
    if m < 1 {
        tr("under 1 min", "dưới 1 phút").to_string()
    } else if m < 60 {
        format!("{m} {}", tr("min", "phút"))
    } else {
        format!("{} {} {:02}", m / 60, tr("h", "giờ"), m % 60)
    }
}

/// Today written out: "Monday 14 December" / "Thứ Hai, 14 tháng 12".
fn today_line() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let wd = t.wDayOfWeek as usize % 7;
    if crate::i18n::is_vi() {
        const D: [&str; 7] = ["Chủ Nhật", "Thứ Hai", "Thứ Ba", "Thứ Tư", "Thứ Năm", "Thứ Sáu", "Thứ Bảy"];
        format!("{}, {} tháng {}", D[wd], t.wDay, t.wMonth)
    } else {
        const D: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
        const M: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
        format!("{} {} {}", D[wd], t.wDay, M[(t.wMonth as usize).clamp(1, 12) - 1])
    }
}

/// A weekday's short name, `back` days before today.
fn weekday(back: usize) -> &'static str {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let wd = (t.wDayOfWeek as usize + 7 * 3 - back) % 7;
    if crate::i18n::is_vi() { ["CN", "T2", "T3", "T4", "T5", "T6", "T7"][wd] } else { ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"][wd] }
}

pub(super) fn usage_badge(c: &mut Canvas, app: &str, x: f32, mid: f32, a: f32) {
    let path = crate::usage::exe_of(app).unwrap_or_default();
    if let Some(p) = pic(&format!("app:{app}:{path}"), || Some(Source::App(app.to_string()))) {
        c.image_wh(&p.2, p.0, p.1, x, mid - 11.0, 22.0, 22.0, 0.0, a);
        return;
    }
    let (color, glyph) = system_badge(app).unwrap_or(([70, 99, 124], IC_WIDGETS));
    c.rrect(x, mid - 11.0, 22.0, 22.0, 6.0, color, a);
    if !c.icon(glyph, x + 11.0, mid, 14.0, WHITE, a) {
        c.text(&app.chars().take(1).collect::<String>(), x + 11.0, mid, 11.0, 0.5, 0.5, WHITE, a);
    }
}

#[test]
#[ignore = "manual offscreen preview using Windows icons"]
fn preview_usage_icons() {
    let output = std::env::var_os("MIG_ICON_PREVIEW").unwrap();
    let _ = crate::usage::summary(1);
    let names = ["Codex", "File Explorer", "COM Surrogate", "Setup/Uninstall"];
    let mut c = Canvas::new(214.0, 174.0, 2.0);
    for _ in 0..2 {
        c.rrect(0.0, 0.0, 214.0, 174.0, 12.0, [23, 23, 26], 1.0);
        for (i, app) in names.iter().enumerate() {
            let mid = 27.0 + 40.0 * i as f32;
            usage_badge(&mut c, app, 16.0, mid, 1.0);
            home::bold(&mut c, app, 48.0, mid, 12.5, 0.0, 0.5, WHITE, 1.0);
        }
        for _ in 0..200 {
            if LOADING.lock().unwrap().is_empty() { break; }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(LOADING.lock().unwrap().is_empty());
    }
    c.pm.save_png(output).unwrap();
}

/// The Screen time tab: the range and the total on the left over a bar a day (the last 7), the
/// apps used most on the right (beside each other when the panel is wide, one under the other
/// when it is compact).
pub(super) fn stats_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let days = stats_days();
    let s = crate::usage::summary(days);
    // the chart: the last 7 days, or the last 30 when that is the range shown
    let week = crate::usage::summary(if days == 30 { 30 } else { 7 });
    let accent = crate::theme::BASE_ACCENT;
    let wide = w >= 420.0;
    let lw = if wide { (w * 0.4).floor() } else { w };

    // ---- Today / 7 days / 30 days, and the bin
    let mut sx = x;
    for (d, label) in [(1u32, tr("Today", "Hôm nay")), (7, tr("7 days", "7 ngày")), (30, tr("30 days", "30 ngày"))] {
        // (three pills and the bin share the left column: kept snug)
        let bw = c.text_width(label, 12.0) + 18.0;
        let on = d == days;
        let hit = Hit::StatsDays(d as u8);
        c.rrect(sx, y, bw, 26.0, 13.0, WHITE, a * if on { 0.14 } else { mix(0.0, 0.08, cx.hv(hit)) });
        if on {
            home::bold(c, label, sx + bw / 2.0, y + 13.0, 12.0, 0.5, 0.5, WHITE, a);
        } else {
            c.text(label, sx + bw / 2.0, y + 13.0, 12.0, 0.5, 0.5, WHITE, a * 0.6);
        }
        hits.add(sx, y - 3.0, bw, 32.0, hit);
        sx += bw + 2.0;
    }
    let bin = Hit::StatsClear;
    let bx = x + lw - 14.0;
    if armed() {
        // asked once: a red pill says what a second click does
        motion_keep();
        let t = tr("Click again to clear", "Bấm lần nữa để xoá");
        let tw = c.text_width(t, 11.0) + 34.0;
        c.rrect(bx + 14.0 - tw, y, tw, 26.0, 13.0, RED, a * 0.85);
        c.text(t, bx + 14.0 - tw + 12.0, y + 13.0, 11.0, 0.0, 0.5, WHITE, a);
        ic(c, IC_TRASH, "x", bx, y + 13.0, 12.0, WHITE, a);
        hits.add(bx + 14.0 - tw, y, tw, 28.0, bin);
    } else {
        c.circle(bx, y + 13.0, 13.0, WHITE, a * 0.10 * cx.hv(bin));
        ic(c, IC_TRASH, "x", bx, y + 13.0, 12.0, WHITE, a * mix(0.5, 0.9, cx.hv(bin)));
        hits.add(bx - 14.0, y, 28.0, 28.0, bin);
    }

    // ---- the total
    let total = s.active;
    home::bold(c, &span(total), x, y + 58.0, 26.0, 0.0, 0.5, WHITE, a);
    // the average a day: over the days since counting began (a new install has not 30 behind it)
    let counted = s.per_day.iter().position(|d| d.1 > 0).map_or(1, |i| s.per_day.len() - i).max(1);
    let sub = if days == 1 { today_line() } else { format!("{} {}", tr("A day:", "Mỗi ngày:"), span(total / counted as u64)) };
    c.text(&sub, x, y + 82.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);

    // ---- a bar a day, the last 7 or 30 (today's the brightest)
    let (cy, ch) = if wide { (y + 100.0, h - 100.0) } else { (y + 98.0, 70.0) };
    let n = week.per_day.len().max(1);
    let max = week.per_day.iter().map(|d| d.1).max().unwrap_or(0).max(1800) as f32;
    let slot = lw / n as f32;
    for (i, (_, t)) in week.per_day.iter().enumerate() {
        let last = i + 1 == n;
        let bxi = x + i as f32 * slot;
        let room = ch - 18.0;
        let bh = (*t as f32 / max * room).max(3.0);
        let bw = (slot * 0.62).min(26.0).max(2.0);
        let lit = last || days > 1;
        c.rrect(bxi + (slot - bw) / 2.0, cy + room - bh, bw, bh, (bw / 2.0).min(6.0), if *t > 0 { accent } else { WHITE }, a * if *t == 0 { 0.10 } else if lit { 1.0 } else { 0.35 });
        // 30 bars: a date ("14/12") under every 7th, counting back from today
        let back = n - 1 - i;
        if n > 7 && back % 7 != 0 {
            continue;
        }
        let date;
        let lab = if n > 7 {
            let (m, d) = week.per_day[i].0.split_once('-').unwrap_or(("", ""));
            date = format!("{}/{}", d.trim_start_matches('0'), m.trim_start_matches('0'));
            date.as_str()
        } else {
            weekday(back)
        };
        if last {
            home::bold(c, lab, bxi + slot / 2.0, cy + ch - 6.0, 10.5, 0.5, 0.5, WHITE, a);
        } else {
            c.text(lab, bxi + slot / 2.0, cy + ch - 6.0, 10.5, 0.5, 0.5, WHITE, a * 0.45);
        }
    }

    // ---- the apps used most
    let (ax, ay, aw) = if wide { (x + lw + 24.0, y, w - lw - 24.0) } else { (x, cy + ch + 12.0, w) };
    let row = 38.0;
    let fit = (((y + h) - ay) / row).floor().max(1.0) as usize;
    if s.apps.is_empty() {
        c.text(tr("Counting… apps show after a few minutes", "Đang đếm… app hiện ra sau vài phút"), ax + aw / 2.0, ay + 40.0, 11.5, 0.5, 0.5, WHITE, a * 0.4);
        return;
    }
    let top = s.apps.iter().map(|p| p.1).max().unwrap_or(1).max(1) as f32;
    for (i, (app, t)) in s.apps.iter().take(fit).enumerate() {
        let ry = ay + i as f32 * row;
        let mid = ry + 13.0;
        // a click sets how long it may be used a day; the cursor on it shows what it is set to
        let hit = Hit::AppLimit(crate::widgets::app_key(app));
        if cx.hv(hit) > 0.0 {
            c.rrect(ax - 6.0, ry - 3.0, aw + 12.0, row - 2.0, 9.0, WHITE, a * 0.06 * cx.hv(hit));
        }
        hits.add(ax - 6.0, ry - 3.0, aw + 12.0, row, hit);
        let limit = crate::usage::limit(app);
        usage_badge(c, app, ax, mid, a);
        let tx = ax + 32.0;
        let behind = s.behind.get(app).copied().unwrap_or(0);
        let right_t = if *t > 0 { span(*t) } else { "—".to_string() };
        let rw = c.text_width(&right_t, 11.5);
        let name = c.fit(app, 12.5, aw - 32.0 - rw - 14.0);
        home::bold(c, &name, tx, mid - 4.0, 12.5, 0.0, 0.5, WHITE, a);
        c.text(&right_t, ax + aw, mid - 4.0, 11.5, 1.0, 0.5, WHITE, a * 0.8);
        // a bar as long as its share of the most used
        let bw = (aw - 32.0) * 0.62;
        c.rrect(tx, mid + 8.0, bw, 3.0, 1.5, WHITE, a * 0.08);
        c.rrect(tx, mid + 8.0, (bw * *t as f32 / top).max(3.0), 3.0, 1.5, accent, a * (1.0 - i as f32 * 0.1).max(0.45));
        if limit > 0 || cx.hv(hit) > 0.0 {
            let used = if days == 1 { *t } else { 0 };
            let (b, col) = match limit {
                0 => (tr("No limit", "Không giới hạn").to_string(), WHITE),
                m => (format!("{} {}", tr("limit", "giới hạn"), span(m as u64 * 60)), if used >= m as u64 * 60 { RED } else { crate::TIMER_FOCUS }),
            };
            c.text(&b, ax + aw, mid + 10.0, 10.0, 1.0, 0.5, col, a * if limit > 0 { 0.95 } else { 0.55 * cx.hv(hit) });
        } else if behind >= 60 {
            let b = format!("+{} {}", span(behind), tr("background", "chạy nền"));
            c.text(&b, ax + aw, mid + 10.0, 10.0, 1.0, 0.5, WHITE, a * 0.45);
        }
    }
}

// ---------------------------------------------------------------- AI sites

/// (name, address, the domain its icon comes from, its color)
pub const AI_SITES: [(&str, &str, &str, Rgb); 14] = [
    ("ChatGPT", "https://chatgpt.com", "chatgpt.com", [16, 163, 127]),
    ("Claude", "https://claude.ai", "claude.ai", [217, 119, 87]),
    ("Gemini", "https://gemini.google.com", "gemini.google.com", [66, 133, 244]),
    ("Perplexity", "https://www.perplexity.ai", "perplexity.ai", [32, 128, 141]),
    ("Copilot", "https://copilot.microsoft.com", "copilot.microsoft.com", [0, 120, 212]),
    ("Grok", "https://grok.com", "grok.com", [120, 120, 128]),
    ("DeepSeek", "https://chat.deepseek.com", "deepseek.com", [77, 107, 254]),
    ("Meta AI", "https://www.meta.ai", "meta.ai", [0, 129, 251]),
    ("Mistral", "https://chat.mistral.ai", "mistral.ai", [250, 82, 15]),
    ("Qwen", "https://chat.qwen.ai", "chat.qwen.ai", [97, 92, 237]),
    ("Kimi", "https://www.kimi.com", "kimi.com", [40, 40, 48]),
    ("NotebookLM", "https://notebooklm.google.com", "notebooklm.google.com", [60, 60, 70]),
    ("Poe", "https://poe.com", "poe.com", [93, 92, 222]),
    ("HuggingChat", "https://huggingface.co/chat", "huggingface.co", [255, 157, 0]),
];

/// The social sites under them: (name, address, domain for its icon, its color).
pub const SOCIAL_SITES: [(&str, &str, &str, Rgb); 14] = [
    ("Facebook", "https://www.facebook.com", "facebook.com", [24, 119, 242]),
    ("Messenger", "https://www.messenger.com", "messenger.com", [0, 132, 255]),
    ("Instagram", "https://www.instagram.com", "instagram.com", [225, 48, 108]),
    ("TikTok", "https://www.tiktok.com", "tiktok.com", [37, 37, 45]),
    ("YouTube", "https://www.youtube.com", "youtube.com", [255, 0, 0]),
    ("X", "https://x.com", "x.com", [30, 30, 34]),
    ("Threads", "https://www.threads.com", "threads.com", [30, 30, 34]),
    ("Zalo", "https://chat.zalo.me", "zalo.me", [0, 104, 255]),
    ("Discord", "https://discord.com/app", "discord.com", [88, 101, 242]),
    ("Telegram", "https://web.telegram.org", "telegram.org", [38, 165, 228]),
    ("Reddit", "https://www.reddit.com", "reddit.com", [255, 69, 0]),
    ("LinkedIn", "https://www.linkedin.com", "linkedin.com", [10, 102, 194]),
    ("Pinterest", "https://www.pinterest.com", "pinterest.com", [230, 0, 35]),
    ("Twitch", "https://www.twitch.tv", "twitch.tv", [145, 70, 255]),
];

/// The site behind the tab's tile `i`: the AI ones first, then the social ones.
pub fn site(i: usize) -> Option<&'static (&'static str, &'static str, &'static str, Rgb)> {
    AI_SITES.get(i).or_else(|| SOCIAL_SITES.get(i.checked_sub(AI_SITES.len())?))
}

/// The AI tab: two groups of tiles (AI chats, then social sites), each an icon over its name;
/// a click opens it.
pub(super) fn ai_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let cols = ((w + 8.0) / 64.0).floor().clamp(4.0, 8.0) as usize;
    let gap = 6.0;
    let head = 18.0;
    let rows_of = |n: usize| n.div_ceil(cols);
    let rows = rows_of(AI_SITES.len()) + rows_of(SOCIAL_SITES.len());
    let tw = (w - gap * (cols - 1) as f32) / cols as f32;
    let th = ((h - 2.0 * head - 8.0 - gap * (rows - 2) as f32) / rows as f32).min(tw).max(44.0);
    let mut gy = y;
    for (group, (title, sites)) in [(tr("AI", "AI"), &AI_SITES[..]), (tr("Social", "Mạng xã hội"), &SOCIAL_SITES[..])].into_iter().enumerate() {
        c.text(title, x + 2.0, gy + 7.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);
        gy += head;
        let base = if group == 0 { 0 } else { AI_SITES.len() };
        for (j, (name, _, domain, col)) in sites.iter().enumerate() {
            let i = base + j;
            let (cx0, cy0) = (x + (j % cols) as f32 * (tw + gap), gy + (j / cols) as f32 * (th + gap));
            let hit = Hit::Ai(i as u8);
            let hv = cx.hv(hit);
            let lift = 2.0 * hv;
            c.rrect(cx0, cy0 - lift, tw, th, 12.0, WHITE, a * mix(0.07, 0.14, hv));
            let s = (th * 0.40).min(26.0);
            let (mx, my) = (cx0 + tw / 2.0, cy0 - lift + th * 0.40);
            match pic(&format!("site:{domain}"), || Some(Source::Site(domain.to_string()))) {
                Some(p) => c.image_wh(&p.2, p.0, p.1, mx - s / 2.0, my - s / 2.0, s, s, s * 0.22, a),
                None => {
                    c.rrect(mx - s / 2.0, my - s / 2.0, s, s, s * 0.28, *col, a);
                    let first: String = name.chars().take(1).collect();
                    home::bold(c, &first, mx, my, s * 0.5, 0.5, 0.5, [255, 255, 254], a);
                }
            }
            let label = c.fit(name, 10.5, tw - 6.0);
            c.text(&label, mx, cy0 - lift + th - 11.0, 10.5, 0.5, 0.5, WHITE, a * mix(0.85, 1.0, hv));
            hits.add(cx0, cy0, tw, th, hit);
        }
        gy += rows_of(sites.len()) as f32 * (th + gap) + 8.0 - gap;
    }
}
