//! The settings window: an ordinary window (dark title bar, on the taskbar, in Alt+Tab) that
//! the island's own canvas draws into. Only what makes the window lives here; what it shows is
//! panel::settings_window, and its clicks go through the island's own handlers (settings_app.rs).

use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetMonitorInfoW,
    HBITMAP, HDC, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, ReleaseDC, SRCCOPY, SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

use crate::draw::Canvas;
use crate::panel::{Hit, Hits};

/// The window draws well larger than the island (easier to read and click): its rows were
/// made for the island's small panel.
const ZOOM: f32 = 1.4;
const STYLE: WINDOW_STYLE = WINDOW_STYLE(WS_OVERLAPPED.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0);

pub struct Win {
    pub hwnd: HWND,
    pub canvas: Canvas,
    dc: HDC,
    bmp: HBITMAP,
    bits: *mut u8,
    pub hits: Hits,
    pub mouse: Option<(f32, f32)>,
    /// hover highlights fading in and out, like the island's
    pub fx: Vec<(Hit, f32)>,
    /// where the page is scrolled to; `shown` glides there after a wheel notch
    pub scroll: f32,
    pub shown: f32,
    pub glide: bool,
    /// the highlights or the page moved last frame
    pub moving: bool,
    /// how tall the page is (logical px)
    pub height: f32,
    pub dirty: bool,
    /// a WM_MOUSELEAVE is asked for
    pub tracking: bool,
    /// when it was last drawn (live values redraw once a second)
    pub drawn_at: std::time::Instant,
    /// the last frame (for the highlights' fading)
    pub ticked: std::time::Instant,
}

/// Open the window (hidden until the first frame is drawn: `show`).
pub fn create(proc_: WNDPROC, title: &str) -> Option<Win> {
    static REGISTERED: AtomicBool = AtomicBool::new(false);
    unsafe {
        let hinst = GetModuleHandleW(None).ok()?;
        let class = w!("migSettings");
        if !REGISTERED.swap(true, Ordering::Relaxed) {
            let wc = WNDCLASSW {
                lpfnWndProc: proc_,
                hInstance: hinst.into(),
                lpszClassName: class,
                hIcon: LoadIconW(Some(hinst.into()), PCWSTR(1 as _)).unwrap_or_default(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
        let hwnd = CreateWindowExW(WS_EX_APPWINDOW, class, &HSTRING::from(title), STYLE, CW_USEDEFAULT, CW_USEDEFAULT, 400, 300, None, None, Some(hinst.into()), None).ok()?;
        // a dark title bar, in the window's own color
        let dark: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(20), &dark as *const _ as _, 4);
        let bg = crate::theme::map(crate::draw::BLACK);
        let caption = bg[0] as u32 | (bg[1] as u32) << 8 | (bg[2] as u32) << 16;
        let _ = DwmSetWindowAttribute(hwnd, DWMWINDOWATTRIBUTE(35), &caption as *const _ as _, 4);
        let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0 * ZOOM;
        let canvas = Canvas::new(crate::panel::SW_W, crate::panel::SW_H, scale);
        let dc = CreateCompatibleDC(None);
        let (bmp, bits) = dib(dc, &canvas)?;
        SelectObject(dc, bmp.into());
        let mut win = Win { hwnd, canvas, dc, bmp, bits, hits: Hits(Vec::new()), mouse: None, fx: Vec::new(), scroll: 0.0, shown: 0.0, glide: false, moving: false, height: 0.0, dirty: true, tracking: false, drawn_at: std::time::Instant::now(), ticked: std::time::Instant::now() };
        win.place(None);
        Some(win)
    }
}

unsafe fn dib(dc: HDC, canvas: &Canvas) -> Option<(HBITMAP, *mut u8)> {
    let (pw, ph) = (canvas.pm.width() as i32, canvas.pm.height() as i32);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: pw,
            biHeight: -ph,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let bmp = unsafe { CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }.ok()?;
    Some((bmp, bits as *mut u8))
}

impl Win {
    /// Size the window for its DPI: in the middle of the screen the cursor is on, or in the
    /// rectangle Windows suggests after a DPI change.
    pub fn place(&mut self, suggested: Option<RECT>) {
        unsafe {
            let dpi = GetDpiForWindow(self.hwnd).max(96);
            // the screen's free area (without the taskbar): the window must fit in it whole, or
            // its bottom rows hide under the taskbar; on a small or highly scaled screen it is
            // drawn a bit smaller instead
            let wa = {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mon = match suggested {
                    Some(s) => windows::Win32::Graphics::Gdi::MonitorFromRect(&s, MONITOR_DEFAULTTONEAREST),
                    None => MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST),
                };
                let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(mon, &mut mi);
                mi.rcWork
            };
            let mut frame = RECT::default();
            let _ = AdjustWindowRectExForDpi(&mut frame, STYLE, false, WS_EX_APPWINDOW, dpi);
            let (fw, fh) = ((frame.right - frame.left) as f32, (frame.bottom - frame.top) as f32);
            let margin = 16.0 * dpi as f32 / 96.0;
            let fit_h = ((wa.bottom - wa.top) as f32 - fh - margin) / crate::panel::SW_H;
            let fit_w = ((wa.right - wa.left) as f32 - fw - margin) / crate::panel::SW_W;
            let scale = (dpi as f32 / 96.0 * ZOOM).min(fit_h).min(fit_w).max(0.5);
            if (scale - self.canvas.scale).abs() > 0.001 {
                self.canvas.resize(crate::panel::SW_W, crate::panel::SW_H, scale);
                let _ = DeleteObject(self.bmp.into());
                if let Some((bmp, bits)) = dib(self.dc, &self.canvas) {
                    SelectObject(self.dc, bmp.into());
                    (self.bmp, self.bits) = (bmp, bits);
                }
            }
            let (cw, ch) = (self.canvas.pm.width() as i32, self.canvas.pm.height() as i32);
            let mut r = RECT { left: 0, top: 0, right: cw, bottom: ch };
            let _ = AdjustWindowRectExForDpi(&mut r, STYLE, false, WS_EX_APPWINDOW, dpi);
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let (x, y) = match suggested {
                // where Windows suggests, but pulled back above the taskbar if it would reach under
                Some(s) => (s.left.min(wa.right - w).max(wa.left), s.top.min(wa.bottom - h).max(wa.top)),
                None => (wa.left + ((wa.right - wa.left - w) / 2).max(0), wa.top + ((wa.bottom - wa.top - h) / 2).max(0)),
            };
            let _ = SetWindowPos(self.hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
        self.dirty = true;
    }

    /// Copy the drawn canvas into the window.
    pub fn present(&self) {
        let pm = &self.canvas.pm;
        let src = pm.data();
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, src.len()) };
        for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            d[0] = s[2];
            d[1] = s[1];
            d[2] = s[0];
            d[3] = 255;
        }
        unsafe {
            let wdc = GetDC(Some(self.hwnd));
            let _ = BitBlt(wdc, 0, 0, pm.width() as i32, pm.height() as i32, Some(self.dc), 0, 0, SRCCOPY);
            ReleaseDC(Some(self.hwnd), wdc);
        }
    }

    /// WM_PAINT: the last frame again (the window was covered, or restored).
    pub fn repaint(&self, hdc: HDC) {
        let pm = &self.canvas.pm;
        unsafe {
            let _ = BitBlt(hdc, 0, 0, pm.width() as i32, pm.height() as i32, Some(self.dc), 0, 0, SRCCOPY);
        }
    }
}

impl Drop for Win {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
