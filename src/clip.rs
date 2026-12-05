//! Clipboard: read/write text (for the history) and put a screenshot on it.

use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
    SetClipboardData,
};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows::core::w;

fn open(hwnd: HWND) -> bool {
    for _ in 0..10 {
        if unsafe { OpenClipboard(Some(hwnd)) }.is_ok() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    false
}

/// Current clipboard text, unless the source app (e.g. a password manager) asked
/// clipboard monitors to ignore it.
pub fn read_text(hwnd: HWND) -> Option<String> {
    unsafe {
        for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("Clipboard Viewer Ignore")] {
            let f = RegisterClipboardFormatW(name);
            if f != 0 && IsClipboardFormatAvailable(f).is_ok() {
                return None;
            }
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err() || !open(hwnd) {
            return None;
        }
        let text = (|| {
            let h = GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?;
            let g = windows::Win32::Foundation::HGLOBAL(h.0);
            let p = GlobalLock(g) as *const u16;
            if p.is_null() {
                return None;
            }
            let mut len = 0;
            while *p.add(len) != 0 && len < 1_000_000 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
            let _ = GlobalUnlock(g);
            Some(s)
        })();
        let _ = CloseClipboard();
        text
    }
}

fn put(hwnd: HWND, format: u32, bytes: &[u8]) -> bool {
    unsafe {
        if !open(hwnd) {
            return false;
        }
        let ok = (|| {
            EmptyClipboard().ok()?;
            let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).ok()?;
            let p = GlobalLock(g) as *mut u8;
            if p.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
            let _ = GlobalUnlock(g);
            SetClipboardData(format, Some(HANDLE(g.0))).ok()?;
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}

pub fn write_text(hwnd: HWND, s: &str) -> bool {
    let wide: Vec<u16> = s.encode_utf16().chain(Some(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
    put(hwnd, CF_UNICODETEXT.0 as u32, bytes)
}

/// Put a top-down BGRA image on the clipboard as a DIB.
pub fn write_image(hwnd: HWND, w: u32, h: u32, bgra: &[u8]) -> bool {
    let mut data = Vec::with_capacity(40 + bgra.len());
    let header: [u32; 10] = [40, w, h, 0, 0, 0, 0, 0, 0, 0]; // filled below
    let _ = header;
    data.extend_from_slice(&40u32.to_le_bytes()); // biSize
    data.extend_from_slice(&(w as i32).to_le_bytes()); // biWidth
    data.extend_from_slice(&(h as i32).to_le_bytes()); // biHeight > 0: bottom-up
    data.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    data.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    data.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    data.extend_from_slice(&((w * h * 4) as u32).to_le_bytes());
    data.extend_from_slice(&[0u8; 16]); // resolution + colors
    let row = (w * 4) as usize;
    for y in (0..h as usize).rev() {
        data.extend_from_slice(&bgra[y * row..(y + 1) * row]);
    }
    put(hwnd, CF_DIB.0 as u32, &data)
}
