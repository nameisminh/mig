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

#[derive(Clone)]
enum Source {
    /// a program's own icon
    Exe(String),
    /// a site's icon (fetched once, then kept beside the settings)
    Site(String),
}

/// The picture for `key`, asked for in the background the first time.
fn pic(key: &str, src: impl FnOnce() -> Option<Source>) -> Option<Pic> {
    let mut g = PICS.lock().unwrap();
    let map = g.get_or_insert_with(HashMap::new);
    if let Some(p) = map.get(key) {
        return p.clone();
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

fn load_pics() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    loop {
        let next = LOADING.lock().unwrap().first().cloned();
        let Some((key, src)) = next else { break };
        let got = match &src {
            Source::Exe(path) => crate::pins::read_icon(path),
            Source::Site(domain) => site_icon(domain),
        };
        if let Some(m) = PICS.lock().unwrap().as_mut() {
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
    if !file.is_file() || std::fs::metadata(&file).is_ok_and(|m| m.len() == 0) {
        let url = format!("https://www.google.com/s2/favicons?domain={domain}&sz=64");
        if !crate::net::download(&url, &file, &mut |_, _| {}) {
            let _ = std::fs::remove_file(&file);
            return None;
        }
    }
    let bytes = std::fs::read(&file).ok()?;
    let (w, h, mut px) = crate::convert::decode(&bytes, 64).ok()?;
    // (Google's stand-in for a site without an icon is a 16 px globe: not worth showing)
    if w < 24 {
        return None;
    }
    for p in px.chunks_exact_mut(4) {
        let al = p[3] as u32;
        for v in &mut p[..3] {
            *v = (*v as u32 * al / 255) as u8;
        }
    }
    Some((w, h, px))
}

// ---------------------------------------------------------------- screen time

/// The days the tab adds up: 1 (today) or 7.
pub fn stats_days() -> u32 {
    if crate::reg::get_dword(crate::reg::SETTINGS, "StatsDays") == Some(7) { 7 } else { 1 }
}

pub fn set_stats_days(d: u32) {
    crate::reg::set_dword(crate::reg::SETTINGS, "StatsDays", if d == 7 { 7 } else { 1 });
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

/// The Screen time tab: the range and the total on the left over a bar a day (the last 7), the
/// apps used most on the right (beside each other when the panel is wide, one under the other
/// when it is compact).
pub(super) fn stats_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let days = stats_days();
    let s = crate::usage::summary(days);
    let week = crate::usage::summary(7);
    let accent = crate::theme::BASE_ACCENT;
    let wide = w >= 420.0;
    let lw = if wide { (w * 0.4).floor() } else { w };

    // ---- Today / 7 days, and the bin
    let mut sx = x;
    for (d, label) in [(1u32, tr("Today", "Hôm nay")), (7, tr("7 days", "7 ngày"))] {
        let bw = c.text_width(label, 12.0) + 26.0;
        let on = d == days;
        let hit = Hit::StatsDays(d as u8);
        c.rrect(sx, y, bw, 26.0, 13.0, WHITE, a * if on { 0.14 } else { mix(0.0, 0.08, cx.hv(hit)) });
        if on {
            home::bold(c, label, sx + bw / 2.0, y + 13.0, 12.0, 0.5, 0.5, WHITE, a);
        } else {
            c.text(label, sx + bw / 2.0, y + 13.0, 12.0, 0.5, 0.5, WHITE, a * 0.6);
        }
        hits.add(sx, y - 3.0, bw, 32.0, hit);
        sx += bw + 4.0;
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
    let sub = if days == 1 { today_line() } else { format!("{} {}", tr("A day:", "Mỗi ngày:"), span(total / 7)) };
    c.text(&sub, x, y + 82.0, 11.5, 0.0, 0.5, WHITE, a * 0.55);

    // ---- a bar a day, the last 7 (today's the brightest)
    let (cy, ch) = if wide { (y + 100.0, h - 100.0) } else { (y + 98.0, 70.0) };
    let n = week.per_day.len().max(1);
    let max = week.per_day.iter().map(|d| d.1).max().unwrap_or(0).max(1800) as f32;
    let slot = lw / n as f32;
    for (i, (_, t)) in week.per_day.iter().enumerate() {
        let last = i + 1 == n;
        let bxi = x + i as f32 * slot;
        let room = ch - 18.0;
        let bh = (*t as f32 / max * room).max(3.0);
        let bw = (slot * 0.62).min(26.0);
        let lit = last || days == 7;
        c.rrect(bxi + (slot - bw) / 2.0, cy + room - bh, bw, bh, (bw / 2.0).min(6.0), if *t > 0 { accent } else { WHITE }, a * if *t == 0 { 0.10 } else if lit { 1.0 } else { 0.35 });
        let lab = weekday(n - 1 - i);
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
        // its icon (the program's own), else its first letter
        let icon = crate::usage::exe_of(app).and_then(|exe| pic(&format!("exe:{exe}"), || Some(Source::Exe(exe.clone()))));
        match icon {
            Some(p) => c.image_wh(&p.2, p.0, p.1, ax, mid - 11.0, 22.0, 22.0, 0.0, a),
            None => {
                c.rrect(ax, mid - 11.0, 22.0, 22.0, 6.0, accent, a * 0.3);
                let first: String = app.chars().take(1).collect();
                c.text(&first, ax + 11.0, mid, 11.0, 0.5, 0.5, WHITE, a * 0.9);
            }
        }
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
        if behind >= 60 {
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

/// The AI tab: a tile per site, its icon over its name; a click opens it.
pub(super) fn ai_tab(c: &mut Canvas, cx: &Ctx, (x, y, w, h): (f32, f32, f32, f32), a: f32, hits: &mut Hits) {
    let n = AI_SITES.len();
    let cols = ((w + 8.0) / 72.0).floor().clamp(3.0, 7.0) as usize;
    let rows = n.div_ceil(cols);
    let gap = 8.0;
    let tw = (w - gap * (cols - 1) as f32) / cols as f32;
    let th = ((h - gap * (rows - 1) as f32) / rows as f32).min(tw * 1.05).max(54.0);
    for (i, (name, _, domain, col)) in AI_SITES.iter().enumerate() {
        let (cx0, cy0) = (x + (i % cols) as f32 * (tw + gap), y + (i / cols) as f32 * (th + gap));
        let hit = Hit::Ai(i as u8);
        let hv = cx.hv(hit);
        let lift = 2.0 * hv;
        c.rrect(cx0, cy0 - lift, tw, th, 14.0, WHITE, a * mix(0.07, 0.14, hv));
        let s = (th * 0.42).min(30.0);
        let (mx, my) = (cx0 + tw / 2.0, cy0 - lift + th * 0.42);
        match pic(&format!("site:{domain}"), || Some(Source::Site(domain.to_string()))) {
            Some(p) => c.image_wh(&p.2, p.0, p.1, mx - s / 2.0, my - s / 2.0, s, s, s * 0.22, a),
            None => {
                c.rrect(mx - s / 2.0, my - s / 2.0, s, s, s * 0.28, *col, a);
                let first: String = name.chars().take(1).collect();
                home::bold(c, &first, mx, my, s * 0.5, 0.5, 0.5, [255, 255, 254], a);
            }
        }
        let label = c.fit(name, 11.0, tw - 6.0);
        c.text(&label, mx, cy0 - lift + th - 13.0, 11.0, 0.5, 0.5, WHITE, a * mix(0.85, 1.0, hv));
        hits.add(cx0, cy0, tw, th, hit);
    }
}
