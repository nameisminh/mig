//! What a screen reader (Narrator, NVDA) is told: the island and the settings window draw
//! themselves, so Windows sees two empty windows. Each frame drawn while one is listening notes
//! the words it put where; those and the click areas make up a list of buttons and lines of
//! text, given out through UI Automation. A button pressed from there is a click at its place.
#![allow(non_upper_case_globals)] // Windows' own names, matched on

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::ClientToScreen;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayPutElement};
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Variant::{VARIANT, VT_I4};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{BSTR, Error, IUnknown, Interface, Result, implement};

use crate::i18n::tr;
use crate::panel::{Hit, HitRect, hover_help};

/// To the window: press the item with this id (0: draw again, someone is listening).
pub const WM_READER: u32 = WM_APP + 5;
/// The item that opens the island, and folds it.
pub const OPEN: i32 = 1;
/// A listener that has asked nothing for this long is gone (ms).
const GONE: u64 = 5 * 60_000;

/// Words drawn: where they begin, the middle of their line, how wide (logical px).
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Item {
    id: i32,
    name: String,
    help: String,
    /// on the canvas, logical px
    rect: (f32, f32, f32, f32),
    /// where a press lands; None: only words
    press: Option<(f32, f32)>,
}

struct Page {
    hwnd: isize,
    items: Vec<Item>,
    scale: f32,
    /// the canvas pixel at the window's corner
    crop: (i32, i32),
}

/// The island, and the settings window.
static PAGES: Mutex<[Option<Page>; 2]> = Mutex::new([None, None]);
/// When a listener last asked (GetTickCount64; 0: never).
static ASKED: AtomicU64 = AtomicU64::new(0);

fn tick() -> u64 {
    unsafe { GetTickCount64() }
}

/// Someone listens: the words drawn are worth noting.
pub fn listening() -> bool {
    let at = ASKED.load(Ordering::Relaxed);
    at > 0 && tick() - at < GONE
}

/// WM_GETOBJECT: a screen reader (or a test) asks what the window holds.
pub fn on_ask(hwnd: HWND, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if lp.0 as i32 != UiaRootObjectId {
        return None;
    }
    asked(hwnd);
    let root: IRawElementProviderSimple = Root { hwnd: hwnd.0 as isize }.into();
    Some(unsafe { UiaReturnRawElementProvider(hwnd, wp, lp, &root) })
}

fn asked(hwnd: HWND) {
    if !listening() {
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_READER, WPARAM(0), LPARAM(0));
        }
    }
    ASKED.store(tick(), Ordering::Relaxed);
}

/// The window goes: Windows lets go of what it was given.
pub fn closed(hwnd: HWND) {
    if ASKED.load(Ordering::Relaxed) > 0 {
        unsafe { UiaReturnRawElementProvider(hwnd, WPARAM(0), LPARAM(0), None) };
        PAGES.lock().unwrap().iter_mut().filter(|p| p.as_ref().is_some_and(|p| p.hwnd == hwnd.0 as isize)).for_each(|p| *p = None);
    }
}

/// A frame was drawn. `open`: the island's own button in front ("open", "close"), with the
/// island's outline; `news`: what a card that just came up says, to be read out.
pub fn publish(which: usize, hwnd: HWND, said: Vec<Said>, hits: &[HitRect], area: (f32, f32, f32, f32), scale: f32, crop: (i32, i32), open: Option<bool>, news: bool) {
    static LAST: Mutex<String> = Mutex::new(String::new());
    let all = items(&said, hits, area, open);
    if which == 0 {
        let text = if news { all.iter().filter(|i| i.id != OPEN).map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ") } else { String::new() };
        let mut last = LAST.lock().unwrap();
        if *last != text {
            last.clone_from(&text);
            if !text.is_empty() {
                let root: IRawElementProviderSimple = Root { hwnd: hwnd.0 as isize }.into();
                unsafe {
                    let _ = UiaRaiseNotificationEvent(&root, NotificationKind_Other, NotificationProcessing_ImportantMostRecent, &BSTR::from(text), &BSTR::from("mig"));
                }
            }
        }
    }
    let mut pages = PAGES.lock().unwrap();
    let ids = |p: &[Item]| p.iter().map(|i| i.id).collect::<Vec<_>>();
    let changed = pages[which].as_ref().is_none_or(|p| ids(&p.items) != ids(&all));
    pages[which] = Some(Page { hwnd: hwnd.0 as isize, items: all, scale, crop });
    drop(pages);
    if changed {
        let root: IRawElementProviderSimple = Root { hwnd: hwnd.0 as isize }.into();
        unsafe {
            let _ = UiaRaiseStructureChangedEvent(&root, StructureChangeType_ChildrenInvalidated, std::ptr::null_mut(), 0);
        }
    }
}

/// The island's window was trimmed to another part of its canvas.
pub fn moved(hwnd: HWND, crop: (i32, i32)) {
    if let Some(p) = PAGES.lock().unwrap()[0].as_mut().filter(|p| p.hwnd == hwnd.0 as isize) {
        p.crop = crop;
    }
}

/// Where to click for this item (logical px on the canvas).
pub fn point(hwnd: HWND, id: i32) -> Option<(f32, f32)> {
    with(hwnd.0 as isize, |p| p.items.iter().find(|i| i.id == id)?.press)?
}

fn with<R>(hwnd: isize, f: impl FnOnce(&Page) -> R) -> Option<R> {
    PAGES.lock().unwrap().iter().flatten().find(|p| p.hwnd == hwnd).map(f)
}

/// The buttons and the words, as they read: from the top, left to right.
fn items(said: &[Said], hits: &[HitRect], area: (f32, f32, f32, f32), open: Option<bool>) -> Vec<Item> {
    let inside = |x: f32, y: f32| x >= area.0 && x <= area.0 + area.2 && y >= area.1 && y <= area.1 + area.3;
    // (bold is drawn twice, a hair apart)
    let mut words: Vec<&Said> = Vec::new();
    for s in said.iter().filter(|s| !s.text.trim().is_empty() && inside(s.x + s.w / 2.0, s.y)) {
        if !words.iter().any(|o| o.text == s.text && (o.x - s.x).abs() < 2.0 && (o.y - s.y).abs() < 2.0) {
            words.push(s);
        }
    }
    let hits: Vec<&HitRect> = hits.iter().filter(|r| !matches!(r.hit, Hit::Hint(_) | Hit::Pin(_))).collect();
    let top = |p: (f32, f32)| hits.iter().rposition(|r| r.contains(p));
    let owner: Vec<Option<usize>> = words.iter().map(|s| top((s.x + s.w / 2.0, s.y))).collect();
    let mut used = vec![false; words.len()];
    let mut out = Vec::new();
    for (k, r) in hits.iter().enumerate() {
        let mid = r.y + r.h / 2.0;
        // where a click still reaches it: another may lie over its middle
        let press = [0.5, 0.15, 0.85].iter().map(|f| (r.x + r.w * f, mid)).find(|p| inside(p.0, p.1) && top(*p) == Some(k));
        let Some(press) = press else { continue };
        let own: Vec<usize> = (0..words.len()).filter(|&i| owner[i] == Some(k)).collect();
        own.iter().for_each(|&i| used[i] = true);
        let mut name = own.iter().map(|&i| words[i].text.trim()).collect::<Vec<_>>().join(", ");
        let help = hover_help::describe(r.hit);
        // a switch, a symbol: called by the words before it on its line
        // (an icon with a "5" on it is no name either)
        if own.iter().all(|&i| words[i].text.chars().count() < 2) && called(r.hit).is_some() {
            name = called(r.hit).unwrap_or_default().to_string();
        } else if own.iter().all(|&i| words[i].text == state(true) || words[i].text == state(false)) {
            let before = (0..words.len()).filter(|&i| owner[i].is_none() && (words[i].y - mid).abs() < 12.0 && words[i].x < r.x).max_by(|&a, &b| words[a].x.total_cmp(&words[b].x));
            let label = match before {
                Some(i) if own.len() == 1 => words[i].text.trim(),
                _ if called(r.hit).is_some() => called(r.hit).unwrap_or_default(),
                _ if !help.is_empty() => &help,
                Some(i) => words[i].text.trim(),
                None => tr("Button", "Nút"),
            };
            name = if name.is_empty() { label.to_string() } else { format!("{label}: {name}") };
        }
        out.push(Item { id: 0, help: if help == name { String::new() } else { help }, name, rect: (r.x, r.y, r.w, r.h), press: Some(press) });
    }
    for (i, s) in words.iter().enumerate().filter(|w| !used[w.0]) {
        let _ = i;
        out.push(Item { id: 0, name: s.text.trim().to_string(), help: String::new(), rect: (s.x, s.y - 8.0, s.w, 16.0), press: None });
    }
    out.sort_by(|a, b| {
        let line = |i: &Item| ((i.rect.1 + i.rect.3 / 2.0) / 10.0).round();
        line(a).total_cmp(&line(b)).then(a.rect.0.total_cmp(&b.rect.0))
    });
    // the closed island is one button, its words its name
    if let Some(is_open) = open {
        let name = if is_open {
            tr("Close mig", "Đóng mig").to_string()
        } else {
            let shows = out.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(", ");
            if shows.is_empty() { tr("Open mig", "Mở mig").to_string() } else { format!("{}, {shows}", tr("Open mig", "Mở mig")) }
        };
        if !is_open {
            out.retain(|i| i.press.is_some());
        }
        out.insert(0, Item { id: OPEN, name, help: String::new(), rect: area, press: Some((area.0 + area.2 / 2.0, area.1 + area.3 / 2.0)) });
    }
    // the same thing keeps its id from frame to frame: by what it is and which of its kind
    let mut seen = std::collections::HashMap::new();
    for i in out.iter_mut().filter(|i| i.id == 0) {
        let base = i.name.bytes().chain([i.press.is_some() as u8]).fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619));
        let n = seen.entry(base).or_insert(0u32);
        *n += 1;
        i.id = ((base.wrapping_add(*n * 7919) & 0x7fff_ffff) as i32).max(16);
    }
    out
}

/// What a button with only a symbol on it is called.
fn called(hit: Hit) -> Option<&'static str> {
    use crate::panel::{Setting, T_SETTINGS, page_name};
    use crate::sys::MediaCmd;
    Some(match hit {
        Hit::Tab(T_SETTINGS) | Hit::Group(_) | Hit::WSettings => tr("Settings", "Cài đặt"),
        Hit::LoveTouch(crate::love::HEART) => tr("Heart", "Trái tim"),
        Hit::LoveLog(true) => tr("Between you two", "Giữa hai người"),
        Hit::LoveDayDel(_) => tr("Remove this day", "Xoá ngày này"),
        Hit::LoveLink(true) => tr("Join with your love", "Nối với người ấy"),
        Hit::LoveDaysMore => tr("The list, the calendar", "Danh sách, lịch"),
        Hit::LoveAside(crate::together::WIPE) => tr("Delete the love count", "Xoá đếm ngày yêu"),
        Hit::LovePic(_) => tr("Choose a picture", "Chọn ảnh"),
        Hit::LovePhoto => tr("Picture of the count", "Ảnh kỷ niệm"),
        Hit::Tab(p) => page_name(p),
        Hit::Media(MediaCmd::Toggle) => tr("Play or pause", "Phát hoặc tạm dừng"),
        Hit::Media(MediaCmd::Next) => tr("Next track", "Bài sau"),
        Hit::Media(MediaCmd::Prev) => tr("Previous track", "Bài trước"),
        Hit::Media(MediaCmd::Shuffle) => tr("Shuffle", "Trộn bài"),
        Hit::Media(MediaCmd::Repeat) => tr("Repeat", "Lặp lại"),
        Hit::Media(MediaCmd::Switch) => tr("Switch player", "Đổi trình phát"),
        Hit::Skip(true) => tr("Forward 5 seconds", "Tiến 5 giây"),
        Hit::Skip(false) => tr("Back 5 seconds", "Lùi 5 giây"),
        Hit::Seek => tr("Position in the track", "Vị trí trong bài"),
        Hit::Volume => tr("Volume", "Âm lượng"),
        Hit::VolumeMute => tr("Mute or unmute sound", "Tắt hoặc bật tiếng"),
        Hit::Bright => tr("Screen brightness", "Độ sáng màn hình"),
        Hit::AppVol(_) => tr("App volume", "Âm lượng của app"),
        Hit::AppMute(_) => tr("Mute or unmute the app", "Tắt hoặc bật tiếng của app"),
        Hit::Mixer | Hit::Outputs => tr("Volume of each app", "Âm lượng từng app"),
        Hit::MusicBig(_) => tr("Large or small player", "Trình phát to hoặc nhỏ"),
        Hit::LyricsHide(_) => tr("Show or hide lyrics", "Hiện hoặc ẩn lời bài hát"),
        Hit::Stage => tr("Full-screen lyrics", "Lời toàn màn hình"),
        Hit::LyricShift(true) => tr("Lyrics earlier", "Lời nhanh lên"),
        Hit::LyricShift(false) => tr("Lyrics later", "Lời chậm lại"),
        Hit::LyricNow => tr("The next line starts now", "Câu tiếp bắt đầu hát lúc này"),
        Hit::HomeEdit => tr("Edit the home page", "Sửa trang chính"),
        Hit::AppPinAdd => tr("Add an app", "Thêm ứng dụng"),
        Hit::Clip(_) => tr("Copy this", "Chép mục này"),
        Hit::ClipPin(_) => tr("Pin or unpin", "Ghim hoặc bỏ ghim"),
        Hit::ClipSearch | Hit::SetSearch => tr("Search", "Tìm"),
        Hit::SetSearchClear | Hit::TrClear => tr("Clear the text", "Xoá chữ"),
        Hit::ClipView(_) | Hit::ShelfView(_) => tr("Preview", "Xem trước"),
        Hit::ClipConvert(_) | Hit::ShelfConvert(_) => tr("Convert", "Đổi định dạng"),
        Hit::ClipDelete(_) | Hit::ShelfDel(_) | Hit::TodoDel(_) | Hit::QrLogDel(_) | Hit::ColorDel(_) | Hit::AppPinDel(_) => tr("Remove", "Xoá"),
        Hit::ClipClear | Hit::ShelfClear | Hit::StatsClear => tr("Clear all", "Xoá hết"),
        Hit::ShelfToggle(_) => tr("Select", "Chọn"),
        Hit::ShelfPhone(_) | Hit::ShelfToPhone => tr("Send to the phone", "Gửi sang điện thoại"),
        Hit::ShelfOpen(_) => tr("Open", "Mở"),
        Hit::ShelfFolder(_) => tr("Show in its folder", "Mở thư mục chứa"),
        Hit::Undo => tr("Undo", "Hoàn tác"),
        Hit::TodoField | Hit::AskField => tr("Text box", "Ô nhập chữ"),
        Hit::TodoToggle(_) => tr("Done or not", "Đánh dấu xong"),
        Hit::TodoPin(_) => tr("Pin or unpin", "Ghim hoặc bỏ ghim"),
        Hit::TodoRemind(_) => tr("Remind me", "Nhắc tôi"),
        Hit::CalendarPin(_) => tr("Pin this day", "Ghim ngày này"),
        Hit::PeekClose | Hit::PeekX | Hit::TrPickClose | Hit::Set(Setting::MenuClose) => tr("Close", "Đóng"),
        Hit::PeekBack => tr("Back", "Quay lại"),
        Hit::PeekPage(true) | Hit::WPage(true) => tr("Next page", "Trang sau"),
        Hit::PeekPage(false) | Hit::WPage(false) => tr("Previous page", "Trang trước"),
        Hit::TrSwap => tr("Swap languages", "Đảo chiều dịch"),
        Hit::TrCopy => tr("Copy the translation", "Chép bản dịch"),
        Hit::RecPause => tr("Pause or resume recording", "Tạm dừng hoặc quay tiếp"),
        Hit::NotifMute => tr("Mute this app's notifications", "Tắt thông báo của app này"),
        Hit::GreetingReplay => tr("Play the greeting", "Phát lại lời chào"),
        _ => return None,
    })
}

/// How a switch reads.
pub fn state(on: bool) -> &'static str {
    if on { tr("on", "đang bật") } else { tr("off", "đang tắt") }
}

/// "Nothing there": success with an empty answer.
fn none<T>() -> Result<T> {
    Err(Error::empty())
}

fn on_screen(p: &Page, (x, y, w, h): (f32, f32, f32, f32)) -> UiaRect {
    let mut at = POINT { x: (x * p.scale) as i32 - p.crop.0, y: (y * p.scale) as i32 - p.crop.1 };
    unsafe {
        let _ = ClientToScreen(HWND(p.hwnd as *mut _), &mut at);
    }
    UiaRect { left: at.x as f64, top: at.y as f64, width: (w * p.scale) as f64, height: (h * p.scale) as f64 }
}

/// A window, as UI Automation sees it.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IRawElementProviderFragmentRoot)]
struct Root {
    hwnd: isize,
}

/// A button or a line of words in it.
#[implement(IRawElementProviderSimple, IRawElementProviderFragment, IInvokeProvider)]
struct Part {
    hwnd: isize,
    id: i32,
}

fn part(hwnd: isize, id: i32) -> IRawElementProviderFragment {
    Part { hwnd, id }.into()
}

impl IRawElementProviderSimple_Impl for Root_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> Result<IUnknown> {
        none()
    }
    fn GetPropertyValue(&self, what: UIA_PROPERTY_ID) -> Result<VARIANT> {
        asked(HWND(self.hwnd as *mut _));
        Ok(match what {
            UIA_NamePropertyId => "mig".into(),
            UIA_ControlTypePropertyId => UIA_PaneControlTypeId.0.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(HWND(self.hwnd as *mut _)) }
    }
}

impl IRawElementProviderFragment_Impl for Root_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        asked(HWND(self.hwnd as *mut _));
        let id = with(self.hwnd, |p| match to {
            NavigateDirection_FirstChild => p.items.first().map(|i| i.id),
            NavigateDirection_LastChild => p.items.last().map(|i| i.id),
            _ => None,
        });
        id.flatten().map_or_else(none, |id| Ok(part(self.hwnd, id)))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        // (the window's own)
        Ok(std::ptr::null_mut())
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(UiaRect::default())
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { hwnd: self.hwnd }.into())
    }
}

impl IRawElementProviderFragmentRoot_Impl for Root_Impl {
    fn ElementProviderFromPoint(&self, x: f64, y: f64) -> Result<IRawElementProviderFragment> {
        let id = with(self.hwnd, |p| {
            let over = |i: &&Item| {
                let r = on_screen(p, i.rect);
                x >= r.left && x <= r.left + r.width && y >= r.top && y <= r.top + r.height
            };
            // (the smallest one there: a small button may lie on a large one)
            p.items.iter().filter(over).min_by(|a, b| (a.rect.2 * a.rect.3).total_cmp(&(b.rect.2 * b.rect.3))).map(|i| i.id)
        });
        id.flatten().map_or_else(none, |id| Ok(part(self.hwnd, id)))
    }
    fn GetFocus(&self) -> Result<IRawElementProviderFragment> {
        none()
    }
}

impl IRawElementProviderSimple_Impl for Part_Impl {
    fn ProviderOptions(&self) -> Result<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, what: UIA_PATTERN_ID) -> Result<IUnknown> {
        let presses = with(self.hwnd, |p| p.items.iter().any(|i| i.id == self.id && i.press.is_some())) == Some(true);
        if what != UIA_InvokePatternId || !presses {
            return none();
        }
        let me: IInvokeProvider = Part { hwnd: self.hwnd, id: self.id }.into();
        me.cast()
    }
    fn GetPropertyValue(&self, what: UIA_PROPERTY_ID) -> Result<VARIANT> {
        asked(HWND(self.hwnd as *mut _));
        let Some(item) = with(self.hwnd, |p| p.items.iter().find(|i| i.id == self.id).cloned()).flatten() else {
            return Err(Error::from_hresult(windows::core::HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32)));
        };
        Ok(match what {
            UIA_NamePropertyId => item.name.as_str().into(),
            UIA_HelpTextPropertyId if !item.help.is_empty() => item.help.as_str().into(),
            UIA_ControlTypePropertyId => (if item.press.is_some() { UIA_ButtonControlTypeId } else { UIA_TextControlTypeId }).0.into(),
            UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId | UIA_IsEnabledPropertyId => true.into(),
            _ => VARIANT::default(),
        })
    }
    fn HostRawElementProvider(&self) -> Result<IRawElementProviderSimple> {
        none()
    }
}

impl IRawElementProviderFragment_Impl for Part_Impl {
    fn Navigate(&self, to: NavigateDirection) -> Result<IRawElementProviderFragment> {
        if to == NavigateDirection_Parent {
            return Ok(Root { hwnd: self.hwnd }.into());
        }
        let id = with(self.hwnd, |p| {
            let at = p.items.iter().position(|i| i.id == self.id)?;
            match to {
                NavigateDirection_NextSibling => p.items.get(at + 1).map(|i| i.id),
                NavigateDirection_PreviousSibling => at.checked_sub(1).map(|k| p.items[k].id),
                _ => None,
            }
        });
        id.flatten().map_or_else(none, |id| Ok(part(self.hwnd, id)))
    }
    fn GetRuntimeId(&self) -> Result<*mut SAFEARRAY> {
        unsafe {
            let ids = SafeArrayCreateVector(VT_I4, 0, 2);
            if ids.is_null() {
                return Err(windows::Win32::Foundation::E_OUTOFMEMORY.into());
            }
            for (i, v) in [UiaAppendRuntimeId as i32, self.id].into_iter().enumerate() {
                SafeArrayPutElement(ids, &(i as i32), &v as *const i32 as *const _)?;
            }
            Ok(ids)
        }
    }
    fn BoundingRectangle(&self) -> Result<UiaRect> {
        Ok(with(self.hwnd, |p| p.items.iter().find(|i| i.id == self.id).map(|i| on_screen(p, i.rect))).flatten().unwrap_or_default())
    }
    fn GetEmbeddedFragmentRoots(&self) -> Result<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }
    fn SetFocus(&self) -> Result<()> {
        Ok(())
    }
    fn FragmentRoot(&self) -> Result<IRawElementProviderFragmentRoot> {
        Ok(Root { hwnd: self.hwnd }.into())
    }
}

impl IInvokeProvider_Impl for Part_Impl {
    fn Invoke(&self) -> Result<()> {
        // (the island's own thread presses it, once this call is answered)
        unsafe { PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_READER, WPARAM(self.id as usize), LPARAM(0)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, x: f32, y: f32, w: f32) -> Said {
        Said { text: text.into(), x, y, w }
    }

    #[test]
    fn buttons_and_words_in_the_order_they_read() {
        let hit = |x, y, w, h, hit| HitRect { x, y, w, h, hit };
        let said = [
            at("14:05", 10.0, 12.0, 40.0),
            at("Rain", 100.0, 40.0, 30.0),
            at("Rain", 100.45, 40.0, 30.0),
            at("Warn before it rains", 10.0, 80.0, 120.0),
            at(state(true), 200.0, 80.0, 10.0),
            at("outside", 900.0, 40.0, 30.0),
        ];
        let hits = [hit(0.0, 70.0, 180.0, 20.0, Hit::Hint(crate::panel::Setting::RainWarn)), hit(190.0, 70.0, 40.0, 20.0, Hit::Set(crate::panel::Setting::RainWarn)), hit(90.0, 30.0, 50.0, 20.0, Hit::Noise(1))];
        let all = items(&said, &hits, (0.0, 0.0, 300.0, 200.0), Some(true));
        let names: Vec<&str> = all.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, [tr("Close mig", ""), "14:05", "Rain", "Warn before it rains", &format!("Warn before it rains: {}", state(true))]);
        assert_eq!(all.iter().map(|i| i.press.is_some()).collect::<Vec<_>>(), [true, false, true, false, true]);
        assert_eq!(all[4].press, Some((210.0, 80.0)));
        // the same frame again: the same ids, each its own
        let again = items(&said, &hits, (0.0, 0.0, 300.0, 200.0), Some(true));
        assert_eq!(all, again);
        let mut ids: Vec<i32> = all.iter().map(|i| i.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all.len());
        // closed: one button that says what shows
        let closed = items(&said[..1], &[], (0.0, 0.0, 300.0, 200.0), Some(false));
        assert_eq!((closed.len(), closed[0].name.as_str()), (1, "Open mig, 14:05"));
    }
}
