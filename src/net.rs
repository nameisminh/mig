//! Minimal HTTP(S) GET using WinHTTP (system TLS and proxy settings, no extra crates).

use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

/// Returns (status code, body) or None on network failure.
pub fn get(url: &str) -> Option<(u32, String)> {
    unsafe {
        let session = WinHttpOpen(w!("RustDynamicIsland/0.1"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 5000, 5000, 10000, 15000);
        let out = request(session, url);
        let _ = WinHttpCloseHandle(session);
        out
    }
}

unsafe fn request(session: *mut core::ffi::c_void, url: &str) -> Option<(u32, String)> {
    unsafe {
        let wurl: Vec<u16> = url.encode_utf16().collect();
        let mut host = vec![0u16; 256];
        let mut path = vec![0u16; 4096];
        let mut extra = vec![0u16; 4096];
        let mut uc = URL_COMPONENTS {
            dwStructSize: size_of::<URL_COMPONENTS>() as u32,
            lpszHostName: windows::core::PWSTR(host.as_mut_ptr()),
            dwHostNameLength: host.len() as u32,
            lpszUrlPath: windows::core::PWSTR(path.as_mut_ptr()),
            dwUrlPathLength: path.len() as u32,
            lpszExtraInfo: windows::core::PWSTR(extra.as_mut_ptr()),
            dwExtraInfoLength: extra.len() as u32,
            ..Default::default()
        };
        WinHttpCrackUrl(&wurl, 0, &mut uc).ok()?;
        let secure = uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS;
        let mut object: Vec<u16> = path[..uc.dwUrlPathLength as usize].to_vec();
        object.extend_from_slice(&extra[..uc.dwExtraInfoLength as usize]);
        object.push(0);

        let conn = WinHttpConnect(session, PCWSTR(host.as_ptr()), uc.nPort, 0);
        if conn.is_null() {
            return None;
        }
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let req = WinHttpOpenRequest(conn, w!("GET"), PCWSTR(object.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags);
        let result = (|| {
            if req.is_null() {
                return None;
            }
            WinHttpSendRequest(req, None, None, 0, 0, 0).ok()?;
            WinHttpReceiveResponse(req, std::ptr::null_mut()).ok()?;
            let mut status = 0u32;
            let mut size = 4u32;
            let mut index = 0u32;
            WinHttpQueryHeaders(
                req,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut u32 as *mut _),
                &mut size,
                &mut index,
            )
            .ok()?;
            let mut body = Vec::new();
            let mut buf = vec![0u8; 16 * 1024];
            loop {
                let mut read = 0u32;
                WinHttpReadData(req, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut read).ok()?;
                if read == 0 || body.len() > 4 * 1024 * 1024 {
                    break;
                }
                body.extend_from_slice(&buf[..read as usize]);
            }
            Some((status, String::from_utf8_lossy(&body).into_owned()))
        })();
        if !req.is_null() {
            let _ = WinHttpCloseHandle(req);
        }
        let _ = WinHttpCloseHandle(conn);
        result
    }
}

/// Percent-encode a query value.
pub fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
