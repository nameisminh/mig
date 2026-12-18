//! Resolve an opt-in video presence from an exact public permalink.
//! Never use a feed URL, search results or another window's title.
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::{
    Accessibility::*,
    WindowsAndMessaging::GetWindowTextW,
};

pub fn canonical(text: &str) -> Option<String> {
    let text = text.trim();
    let url = text.strip_prefix("https://").unwrap_or(text);
    let path = url
        .strip_prefix("www.tiktok.com/")
        .or_else(|| url.strip_prefix("tiktok.com/"))?;
    let mut parts = path
        .split(['?', '#'])
        .next()?
        .trim_end_matches('/')
        .split('/');
    let user = parts.next()?.strip_prefix('@')?;
    if user.is_empty()
        || user.len() > 32
        || !user
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.'))
    {
        return None;
    }
    if parts.next()? != "video" {
        return None;
    }
    let id = parts.next()?;
    if parts.next().is_some()
        || !(15..=20).contains(&id.len())
        || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(format!("https://www.tiktok.com/@{user}/video/{id}"))
}

pub fn youtube(text: &str) -> Option<String> {
    let raw = text.trim();
    let url = raw.strip_prefix("https://").unwrap_or(raw);
    let (host, path) = url.split_once('/')?;
    let path = path.split('#').next()?;
    let id = match host {
        "youtu.be" => path.split('?').next()?,
        "youtube.com" | "www.youtube.com" | "m.youtube.com" => {
            if let Some(q) = path.strip_prefix("watch?") {
                let mut ids = q.split('&').filter_map(|kv| kv.strip_prefix("v="));
                let id = ids.next()?;
                if ids.next().is_some() {
                    return None;
                }
                id
            } else {
                path.strip_prefix("shorts/")
                    .or_else(|| path.strip_prefix("live/"))?
                    .split('?')
                    .next()?
            }
        }
        _ => return None,
    };
    if id.len() != 11
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return None;
    }
    Some(format!("https://www.youtube.com/watch?v={id}"))
}

pub fn youtube_page(window: &str, title: &str, browser: &str) -> bool {
    let normalize = |s: &str| s.replace(['\u{200b}', '\u{200e}', '\u{200f}', '\u{feff}'], "")
        .split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let window = normalize(window);
    let title = normalize(title);
    let title = title.strip_suffix(" - youtube").unwrap_or(&title);
    if title.is_empty() {
        return false;
    }
    let Some((page, end)) = window.rsplit_once(" - youtube") else {
        return false;
    };
    // Edge may append the number of other tabs before the profile name.
    let end = if browser == "Edge" {
        edge_tab_suffix(end).unwrap_or(end)
    } else { end };
    let page = page
        .strip_prefix('(')
        .and_then(|s| s.split_once(") "))
        .filter(|(n, _)| n.parse::<u32>().is_ok())
        .map_or(page, |(_, p)| p);
    page == title
        && (end.is_empty() && browser.is_empty()
            || (end.starts_with(" - ") || end.starts_with(" — "))
                && end.contains(&browser.to_lowercase()))
}

fn edge_tab_suffix(end: &str) -> Option<&str> {
    let rest = end.strip_prefix(" và ").or_else(|| end.strip_prefix(" and "))?;
    let (number, rest) = rest.split_once(' ')?;
    number.parse::<u32>().ok()?;
    ["trang khác", "tab khác", "thẻ khác", "more pages", "more page", "more tabs", "more tab", "other tabs", "other tab"]
        .iter().find_map(|suffix| rest.strip_prefix(suffix))
}

fn matches_page(window: &str, title: &str, browser: &str) -> bool {
    let window = window.to_lowercase();
    let Some((page, suffix)) = window
        .rsplit_once(" - ")
        .or_else(|| window.rsplit_once(" — "))
    else {
        return false;
    };
    if !suffix.contains(&browser.to_ascii_lowercase()) || !page.contains("tiktok") {
        return false;
    }
    let clean = |s: &str| {
        let s = s.trim();
        let s = s
            .strip_prefix("tiktok - ")
            .or_else(|| s.strip_prefix("tiktok · "))
            .unwrap_or(s);
        [
            " | tiktok",
            " - tiktok",
            " on tiktok",
            " trên tiktok",
            " • tiktok",
        ]
        .iter()
        .find_map(|p| s.strip_suffix(p))
        .unwrap_or(s)
        .trim()
        .to_string()
    };
    let title = clean(&title.to_lowercase());
    title != "tiktok" && title.chars().count() >= 4 && clean(page) == title
}

/// YouTube Music's tab: "Song - YouTube Music - <browser>" (often with the artist too).
fn music_page(window: &str, title: &str, browser: &str) -> bool {
    let (w, t) = (window.to_lowercase(), title.trim().to_lowercase());
    !t.is_empty() && w.contains(&t) && w.contains(" - youtube music") && w.contains(&browser.to_lowercase())
}

/// A reel's own link: facebook.com/reel/<number>, instagram.com/reel(s)/<code>.
pub fn reel(text: &str) -> Option<String> {
    let raw = text.trim();
    let url = raw.strip_prefix("https://").unwrap_or(raw);
    let (host, path) = url.split_once('/')?;
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let fits = |id: &str, ok: fn(u8) -> bool| (5..=40).contains(&id.len()) && id.bytes().all(ok);
    match host {
        "facebook.com" | "www.facebook.com" | "m.facebook.com" | "web.facebook.com" => {
            let id = path.strip_prefix("reel/")?;
            fits(id, |b| b.is_ascii_digit()).then(|| format!("https://www.facebook.com/reel/{id}"))
        }
        "instagram.com" | "www.instagram.com" => {
            let id = path.strip_prefix("reel/").or_else(|| path.strip_prefix("reels/"))?;
            fits(id, |b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')).then(|| format!("https://www.instagram.com/reel/{id}/"))
        }
        _ => None,
    }
}

/// The site a browser window's shown tab is on, when that tab is the one playing `title`:
/// Facebook or Instagram (their reels and videos).
pub fn reels_page(window: &str, title: &str, browser: &str) -> Option<&'static str> {
    let (w, t) = (window.to_lowercase(), title.trim().to_lowercase());
    if t.chars().count() < 2 || !w.contains(&t) || !w.contains(&browser.to_lowercase()) {
        return None;
    }
    if w.contains("facebook") { Some("Facebook") } else if w.contains("instagram") { Some("Instagram") } else { None }
}

/// The playing page's own link, read from the address bar of the browser window whose
/// shown tab is that page, in front or behind (YouTube, YouTube Music, TikTok, reels).
pub fn current(title: &str, source: &str) -> Option<String> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible};
    let (platform, browser) = source.split_once(" · ")?;
    let fits: fn(&str, &str, &str) -> bool = match platform {
        "YouTube" => youtube_page,
        "YouTube Music" => music_page,
        "TikTok" => matches_page,
        "Facebook" => |w, t, b| reels_page(w, t, b) == Some("Facebook"),
        "Instagram" => |w, t, b| reels_page(w, t, b) == Some("Instagram"),
        _ => return None,
    };
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> windows::core::BOOL {
        if unsafe { IsWindowVisible(h) }.as_bool() {
            unsafe { &mut *(l.0 as *mut Vec<HWND>) }.push(h);
        }
        true.into()
    }
    let mut all: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut all as *mut _ as isize));
    }
    let mut found = None;
    for hwnd in all.into_iter().filter(|&h| fits(&caption(h), title, browser)) {
        let link = unsafe { address(hwnd, platform) };
        // two windows playing the same title with different links: say nothing
        if found.is_some() && link.is_some() && found != link {
            return None;
        }
        found = found.or(link);
    }
    found
}

fn caption(hwnd: windows::Win32::Foundation::HWND) -> String {
    let mut buf = [0u16; 1024];
    let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
    String::from_utf16_lossy(&buf[..n])
}

/// The address bar of a browser window, as a public link of that platform.
unsafe fn address(hwnd: windows::Win32::Foundation::HWND, platform: &str) -> Option<String> {
    let yt = platform.starts_with("YouTube");
    let before = caption(hwnd);
    // Only visible browser chrome. Ignore a focused address bar while the user types.
    unsafe {
        use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
        let ua: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = ua.ElementFromHandle(hwnd).ok()?;
        let toolbar = ua
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_ToolBarControlTypeId.0),
            )
            .ok()?;
        let edit = ua
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &VARIANT::from(UIA_EditControlTypeId.0),
            )
            .ok()?;
        let bars = root.FindAll(TreeScope_Descendants, &toolbar).ok()?;
        let walker = ua.ControlViewWalker().ok()?;
        let mut found = None;
        for i in 0..bars.Length().ok()?.min(12) {
            let bar = bars.GetElement(i).ok()?;
            if bar.CurrentIsOffscreen().ok()?.as_bool() {
                continue;
            }
            // Ignore toolbars belonging to web documents.
            let mut node = bar.clone();
            let mut chrome = false;
            for _ in 0..20 {
                let Ok(parent) = walker.GetParentElement(&node) else {
                    break;
                };
                if parent.CurrentControlType().ok()? == UIA_DocumentControlTypeId {
                    break;
                }
                if ua.CompareElements(&parent, &root).ok()?.as_bool() {
                    chrome = true;
                    break;
                }
                node = parent;
            }
            if !chrome {
                continue;
            }
            let Ok(field) = bar.FindFirst(TreeScope_Descendants, &edit) else {
                continue;
            };
            if field.CurrentHasKeyboardFocus().ok()?.as_bool()
                || field.CurrentIsOffscreen().ok()?.as_bool()
                || field.CurrentIsPassword().ok()?.as_bool()
            {
                continue;
            }
            let name = String::from_utf16_lossy(&field.CurrentName().ok()?).to_lowercase();
            let id = String::from_utf16_lossy(&field.CurrentAutomationId().ok()?).to_lowercase();
            if !name.contains("address")
                && !name.contains("địa chỉ")
                && !matches!(id.as_str(), "addresseditbox" | "urlbar-input" | "omnibox")
            {
                continue;
            }
            let Ok(pattern) =
                field.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            else {
                continue;
            };
            let value = String::from_utf16_lossy(&pattern.CurrentValue().ok()?);
            let link = if yt {
                // YouTube Music's song is a YouTube video: its link opens anywhere
                youtube(&value.replacen("music.youtube.com/", "www.youtube.com/", 1))
                    .filter(|_| platform == "YouTube Music" || !value.contains("music.youtube.com"))
            } else if platform == "TikTok" {
                canonical(&value)
            } else {
                reel(&value)
            };
            if let Some(url) = link {
                if found.as_ref().is_some_and(|s| s != &url) {
                    return None;
                }
                found = Some(url);
            }
        }
        // the tab changed while reading: the link may be another page's
        if caption(hwnd) != before {
            return None;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn youtube_videos_and_shorts() {
        let link = "https://www.youtube.com/watch?v=ab_cd-12345";
        for url in [
            "youtu.be/ab_cd-12345?si=1",
            "www.youtube.com/shorts/ab_cd-12345?feature=share",
            "https://youtube.com/watch?list=demo&v=ab_cd-12345&t=55",
        ] {
            assert_eq!(youtube(url).as_deref(), Some(link));
        }
        for url in [
            "https://www.youtube.com.evil/watch?v=ab_cd-12345",
            "youtube.com/watch?v=invalid",
            "music.youtube.com/watch?v=ab_cd-12345",
        ] {
            assert_eq!(youtube(url), None);
        }
        assert!(youtube_page(
            "(3) Nhạc Việt - YouTube - Google Chrome",
            "Nhạc Việt",
            "Chrome"
        ));
        assert!(youtube_page(
            "(5) Nhạc\u{a0}Việt - YouTube - Cá nhân - Microsoft\u{200b} Edge",
            "Nhạc Việt",
            "Edge"
        ));
        assert!(!youtube_page(
            "Song - YouTube Music - Google Chrome",
            "Song",
            "Chrome"
        ));
        assert!(!youtube_page(
            "Other - YouTube - Google Chrome",
            "Song",
            "Chrome"
        ));
    }
    #[test]
    fn edge_multi_tab_titles() {
        for suffix in [" và 3 trang khác", " và 1 tab khác", " and 4 more pages", " and 1 more tab"] {
            let window = format!("(12) Một ngày - YouTube{suffix} - Cá nhân - Microsoft Edge");
            assert!(youtube_page(&window, "Một ngày", "Edge"));
            assert!(!youtube_page(&window, "Ngày khác", "Edge"));
            assert!(!youtube_page(&window, "Một ngày", "Chrome"));
        }
        assert!(!youtube_page("Clip - YouTube Music và 2 trang khác - Microsoft Edge", "Clip", "Edge"));
    }

    #[test]
    fn public_video_only() {
        let link = "https://www.tiktok.com/@abc.123/video/7420123456789012345";
        assert_eq!(
            canonical(&format!("{link}?share_token=123#fragment")).as_deref(),
            Some(link)
        );
        for bad in [
            "https://www.tiktok.com/foryou",
            "https://tiktok.com.evil/@abc/video/7420123456789012345",
            "https://www.tiktok.com/@a/video/123",
            "https://www.tiktok.com/@a/video/7420123456789012345/private",
            "https://www.tiktok.com/@a/video/742012345678901234x",
        ] {
            assert_eq!(canonical(bad), None);
        }
    }
    #[test]
    fn reels_links_and_tabs() {
        assert_eq!(reel("https://www.facebook.com/reel/1234567890123?s=x").as_deref(), Some("https://www.facebook.com/reel/1234567890123"));
        assert_eq!(reel("instagram.com/reels/C9abc_-XYZ/").as_deref(), Some("https://www.instagram.com/reel/C9abc_-XYZ/"));
        assert_eq!(reel("https://www.facebook.com/profile.php?id=1"), None);
        assert_eq!(reel("https://evil.com/reel/1234567"), None);
        assert_eq!(reels_page("(3) Reels | Facebook - Cốc Cốc", "Reels | Facebook", "Cốc Cốc"), Some("Facebook"));
        assert_eq!(reels_page("Instagram - Microsoft Edge", "Instagram", "Edge"), Some("Instagram"));
        assert_eq!(reels_page("Facebook và 4 trang khác - Cá nhân - Microsoft\u{200b} Edge", "Facebook", "Edge"), Some("Facebook"));
        assert_eq!(reels_page("Song - YouTube - Google Chrome", "Song", "Chrome"), None);
    }
    #[test]
    fn youtube_music_tab() {
        assert!(music_page("Hẹn Ước - YouTube Music - Cá nhân - Microsoft Edge", "Hẹn Ước", "Edge"));
        assert!(!music_page("Hẹn Ước - YouTube - Google Chrome", "Hẹn Ước", "Chrome"));
        assert!(!music_page("Khác - YouTube Music - Google Chrome", "Hẹn Ước", "Chrome"));
    }
    #[test]
    fn title_matches_only_the_active_clip() {
        let w = "Mèo con | TikTok - Google Chrome";
        assert!(matches_page(w, "Mèo con", "Chrome"));
        assert!(!matches_page(w, "Mèo con", "Edge"));
        assert!(!matches_page(w, "TikTok", "Chrome"));
        assert!(!matches_page(w, "Mèo con khác", "Chrome"));
    }
}
