//! Pick a region of the screen (to record, or to copy the text in it): a dimmed overlay over one
//! monitor, drag a rectangle, let go to take it (Esc or right click cancels). It does not block:
//! the result comes back as Event::RegionPicked, so the island keeps running meanwhile.

use std::cell::RefCell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, DT_CENTER, DT_SINGLELINE, DT_VCENTER, EndPaint, FillRect, FrameRect,
    InvalidateRect, PAINTSTRUCT, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, SetFocus, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, w};

use crate::events::{self, Event};
use crate::i18n::tr;

/// Pixels in this color are see-through: the picked area shows the screen undimmed.
const KEY: COLORREF = COLORREF(0x00FF00FF);

/// What the picked region is for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Purpose {
    #[default]
    Record,
    Text,
    /// the text in the area, translated (Vietnamese <-> English)
    Translate,
    /// the QR code in the area
    Qr,
    /// a screenshot of the area
    Shot,
    /// one click: the color under it
    Color,
}

#[derive(Default)]
struct State {
    hwnd: Option<HWND>,
    purpose: Purpose,
    from: Option<POINT>,
    to: POINT,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

/// Is the overlay up?
pub fn active() -> bool {
    STATE.with(|s| s.borrow().hwnd.is_some())
}

/// A second record shortcut cancels only the recording picker.
pub fn cancel_recording() -> bool {
    let hwnd = STATE.with(|s| {
        let state = s.borrow();
        state.hwnd.filter(|_| state.purpose == Purpose::Record)
    });
    if let Some(hwnd) = hwnd {
        finish(hwnd, None);
    }
    hwnd.is_some()
}

/// Cover `mon` (screen pixels) with the overlay.
pub fn open(mon: RECT, purpose: Purpose) {
    if active() {
        return;
    }
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.select");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: inst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&wc); // fails harmlessly when already registered
        let Ok(hwnd) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            PCWSTR::null(),
            WS_POPUP,
            mon.left,
            mon.top,
            mon.right - mon.left,
            mon.bottom - mon.top,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            events::emit(Event::RegionPicked(purpose, None));
            return;
        };
        // picking a color: only a faint veil, so the colors show nearly as they are
        let veil = if purpose == Purpose::Color { 50 } else { 120 };
        let _ = SetLayeredWindowAttributes(hwnd, KEY, veil, LWA_ALPHA | LWA_COLORKEY);
        STATE.with(|s| *s.borrow_mut() = State { hwnd: Some(hwnd), purpose, ..Default::default() });
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
    }
}

/// The dragged rectangle, normalized, in the overlay's (= the monitor's) pixels.
fn rect(s: &State) -> Option<RECT> {
    let a = s.from?;
    let b = s.to;
    Some(RECT { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) })
}

fn finish(hwnd: HWND, pick: Option<RECT>) {
    let purpose = STATE.with(|s| std::mem::take(&mut *s.borrow_mut()).purpose);
    unsafe {
        let _ = ReleaseCapture();
        let _ = DestroyWindow(hwnd);
    }
    // a recording needs some size; a single word of text can be small
    let min = match purpose {
        Purpose::Text | Purpose::Translate => 6,
        Purpose::Color => 1,
        _ => 16,
    };
    let pick = pick.filter(|r| r.right - r.left >= min && r.bottom - r.top >= min);
    events::emit(Event::RegionPicked(purpose, pick.map(|r| (r.left, r.top, r.right - r.left, r.bottom - r.top))));
}

fn point(lp: LPARAM) -> POINT {
    POINT { x: (lp.0 & 0xFFFF) as i16 as i32, y: ((lp.0 >> 16) & 0xFFFF) as i16 as i32 }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_LBUTTONDOWN => {
                let p = point(lp);
                STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.from = Some(p);
                    s.to = p;
                });
                SetCapture(hwnd);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let moved = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.to = point(lp);
                    s.from.is_some()
                });
                if moved {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let pick = STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.to = point(lp);
                    if s.purpose == Purpose::Color {
                        let p = s.to;
                        return Some(RECT { left: p.x, top: p.y, right: p.x + 1, bottom: p.y + 1 });
                    }
                    rect(&s)
                });
                finish(hwnd, pick);
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                finish(hwnd, None);
                LRESULT(0)
            }
            WM_KEYDOWN if wp.0 as u16 == VK_ESCAPE.0 => {
                finish(hwnd, None);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let mut client = RECT::default();
                let _ = GetClientRect(hwnd, &mut client);
                let dim = CreateSolidBrush(COLORREF(0));
                let key = CreateSolidBrush(KEY);
                let white = CreateSolidBrush(COLORREF(0x00FFFFFF));
                FillRect(dc, &client, dim);
                let sel = STATE.with(|s| rect(&s.borrow()));
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0x00FFFFFF));
                match sel {
                    Some(r) if STATE.with(|s| s.borrow().purpose) != Purpose::Color => {
                        FillRect(dc, &r, key);
                        let outer = RECT { left: r.left - 2, top: r.top - 2, right: r.right + 2, bottom: r.bottom + 2 };
                        FrameRect(dc, &outer, white);
                        let size: Vec<u16> = format!("{} \u{00D7} {}", r.right - r.left, r.bottom - r.top).encode_utf16().collect();
                        let mut lab = RECT { left: r.left, top: (r.top - 30).max(0), right: r.left + 160, bottom: (r.top - 4).max(26) };
                        let mut size = size;
                        DrawTextW(dc, &mut size, &mut lab, DT_SINGLELINE | DT_VCENTER);
                    }
                    _ => {
                        let purpose = STATE.with(|s| s.borrow().purpose);
                        let text_pick = matches!(purpose, Purpose::Text | Purpose::Translate);
                        let hint = if purpose == Purpose::Translate {
                            tr("Drag around the text to translate · Esc to cancel", "Kéo quanh chữ cần dịch · Esc để huỷ").to_string()
                        } else if purpose == Purpose::Qr {
                            tr("Drag around the QR code · Esc to cancel", "Kéo quanh mã QR · Esc để huỷ").to_string()
                        } else if purpose == Purpose::Shot {
                            tr("Drag to pick the area to capture · Esc to cancel", "Kéo để chọn vùng cần chụp · Esc để huỷ").to_string()
                        } else if purpose == Purpose::Color {
                            tr("Click where the color is · Esc to cancel", "Bấm vào chỗ có màu cần lấy · Esc để huỷ").to_string()
                        } else if !text_pick {
                            tr("Drag to pick the area to record · Esc to cancel", "Kéo để chọn vùng cần quay · Esc để huỷ").to_string()
                        } else if crate::i18n::is_vi() && !crate::ocr::has_vietnamese() {
                            "Kéo quanh chữ cần copy · Esc để huỷ   (đang tải gói tiếng Việt: từ lần sau chữ có dấu)".to_string()
                        } else {
                            tr("Drag around the text to copy · Esc to cancel", "Kéo quanh chữ cần copy · Esc để huỷ").to_string()
                        };
                        let mut text: Vec<u16> = hint.encode_utf16().collect();
                        let mut r = client;
                        DrawTextW(dc, &mut text, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    }
                }
                let _ = DeleteObject(dim.into());
                let _ = DeleteObject(key.into());
                let _ = DeleteObject(white.into());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
