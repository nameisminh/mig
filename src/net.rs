//! Minimal HTTP(S) GET using WinHTTP (system TLS and proxy settings, no extra crates).

use windows::Win32::Networking::WinHttp::*;
use windows::core::{PCWSTR, w};

/// Returns (status code, body) or None on network failure.
pub fn get(url: &str) -> Option<(u32, String)> {
    let mut body = Vec::new();
    let status = fetch(url, &mut |chunk, _| {
        body.extend_from_slice(chunk);
        body.len() <= 4 * 1024 * 1024
    })?;
    Some((status, String::from_utf8_lossy(&body).into_owned()))
}

/// Save `url` (redirects followed) to the file `to`, telling `progress` (bytes so far, total or
/// 0) as it goes. True when the whole file arrived with status 200.
pub fn download(url: &str, to: &std::path::Path, progress: &mut dyn FnMut(u64, u64)) -> bool {
    use std::io::Write;
    let Ok(mut f) = std::fs::File::create(to) else { return false };
    let mut got = 0u64;
    let mut ok = true;
    let status = fetch(url, &mut |chunk, total| {
        ok = f.write_all(chunk).is_ok();
        got += chunk.len() as u64;
        progress(got, total);
        ok
    });
    ok && status == Some(200) && got > 0 && f.flush().is_ok()
}

/// GET `url`, handing the body to `sink` piece by piece (with the full length, 0 if unknown);
/// `sink` returns false to stop. The status code, or None on network failure.
fn fetch(url: &str, sink: &mut dyn FnMut(&[u8], u64) -> bool) -> Option<u32> {
    fetch_with(url, None, &mut |chunk, total, _| sink(chunk, total))
}

// Only the updater uses byte ranges. Never append an error page or a different range.
fn valid_response(status: u32, offset: u64, size: u64, len: u64, range: &str) -> bool {
    match status {
        200 => len == 0 || len == size,
        206 => offset < size && (len == 0 || len == size - offset)
            && range == format!("bytes {offset}-{}/{size}", size - 1),
        _ => false,
    }
}

fn append_update(bytes: &mut Vec<u8>, size: u64, chunk: &[u8], restart: bool) -> bool {
    if restart { bytes.clear(); }
    if (bytes.len() + chunk.len()) as u64 > size {
        bytes.clear();
        return false;
    }
    bytes.extend_from_slice(chunk);
    true
}

pub(crate) fn update_bytes(url: &str, size: u64, bytes: &mut Vec<u8>, progress: &mut dyn FnMut(u64, u64)) -> bool {
    let offset = bytes.len() as u64;
    let mut first = true;
    let response = fetch_with(url, Some((offset, size)), &mut |chunk, _, status| {
        // Some mirrors ignore Range and return a full body. Replace, never concatenate.
        if !append_update(bytes, size, chunk, first && status == 200) { return false; }
        first = false;
        progress(bytes.len() as u64, size);
        true
    });
    if response == Some(416) { bytes.clear(); }
    bytes.len() as u64 == size
}

pub(crate) fn fetch_with(url: &str, range: Option<(u64, u64)>, sink: &mut dyn FnMut(&[u8], u64, u32) -> bool) -> Option<u32> {
    // one session for every request, kept open: its connections stay alive between requests, so
    // the next one to the same server skips the TCP and TLS handshakes (a translation as you
    // type answers in one round trip). WinHTTP's session handles are safe across threads.
    static SESSION: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    // A failed WinHttpOpen must not poison the session for the rest of the day.
    let session = if let Some(&handle) = SESSION.get() { handle } else { unsafe {
        let s = WinHttpOpen(w!("mig"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if s.is_null() { return None; }
        let _ = WinHttpSetTimeouts(s, 5000, 5000, 10000, 15000);
        let shared = *SESSION.get_or_init(|| s as usize);
        if shared != s as usize { let _ = WinHttpCloseHandle(s); }
        shared
    }};
    unsafe { request(session as *mut core::ffi::c_void, url, range, sink) }
}

/// A link's parts as Windows asks for them: the server, its port, the page there, and how to open it.
pub fn parts(url: &str) -> Option<(Vec<u16>, u16, Vec<u16>, WINHTTP_OPEN_REQUEST_FLAGS)> {
    let (mut host, mut path, mut extra) = (vec![0u16; 256], vec![0u16; 4096], vec![0u16; 4096]);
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
    unsafe { WinHttpCrackUrl(&url.encode_utf16().collect::<Vec<_>>(), 0, &mut uc) }.ok()?;
    let page = [&path[..uc.dwUrlPathLength as usize], &extra[..uc.dwExtraInfoLength as usize], &[0]].concat();
    let flags = if uc.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
    Some((host, uc.nPort, page, flags))
}

unsafe fn request(session: *mut core::ffi::c_void, url: &str, range: Option<(u64,u64)>, sink: &mut dyn FnMut(&[u8], u64, u32) -> bool) -> Option<u32> {
    unsafe {
        let (host, port, object, flags) = parts(url)?;

        let conn = WinHttpConnect(session, PCWSTR(host.as_ptr()), port, 0);
        if conn.is_null() {
            return None;
        }
        // (QQ Music gives its lyrics to its own pages only)
        let from = if url.starts_with("https://c.y.qq.com/") { w!("https://y.qq.com/") } else { PCWSTR::null() };
        let req = WinHttpOpenRequest(conn, w!("GET"), PCWSTR(object.as_ptr()), PCWSTR::null(), from, std::ptr::null(), flags);
        let result = (|| {
            if req.is_null() {
                return None;
            }
            let headers = range.map(|(offset,_)| {
                let _ = WinHttpSetTimeouts(req, 15000, 20000, 30000, 60000);
                let mut headers = String::from("Accept-Encoding: identity\r\n");
                if offset > 0 { headers.push_str(&format!("Range: bytes={offset}-\r\n")); }
                headers.encode_utf16().collect::<Vec<_>>()
            });
            WinHttpSendRequest(req, headers.as_deref(), None, 0, 0, 0).ok()?;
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
            // the full length, when the server says (0 if not)
            let mut total = 0u64;
            let mut len = [0u16; 32];
            let (mut size, mut index) = (std::mem::size_of_val(&len) as u32, 0u32);
            if WinHttpQueryHeaders(req, WINHTTP_QUERY_CONTENT_LENGTH, PCWSTR::null(), Some(len.as_mut_ptr() as *mut _), &mut size, &mut index).is_ok() {
                total = String::from_utf16_lossy(&len[..size as usize / 2]).trim().parse().unwrap_or(0);
            }
            if let Some((offset, expected)) = range {
                let mut raw = [0u16; 96];
                let (mut size, mut index) = (std::mem::size_of_val(&raw) as u32, 0u32);
                let content_range = if status == 206 {
                    WinHttpQueryHeaders(req, WINHTTP_QUERY_CONTENT_RANGE, PCWSTR::null(),
                        Some(raw.as_mut_ptr() as *mut _), &mut size, &mut index).ok()?;
                    String::from_utf16_lossy(&raw[..size as usize / 2])
                } else { String::new() };
                if !valid_response(status, offset, expected, total, content_range.trim()) {
                    if status == 206 { return Some(416); }
                    return Some(status);
                }
            }
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let mut read = 0u32;
                WinHttpReadData(req, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut read).ok()?;
                if read == 0 || !sink(&buf[..read as usize], total, status) {
                    break;
                }
            }
            Some(status)
        })();
        if !req.is_null() {
            let _ = WinHttpCloseHandle(req);
        }
        let _ = WinHttpCloseHandle(conn);
        result
    }
}

/// Download speed (Mbit/s) and ping (ms), measured against Cloudflare's speed test server:
/// ping is the quickest of a few empty requests on a kept-alive connection, speed is 4 downloads
/// of 25 MB
/// at once (100 MB at most) for up to 8 s. None when the server cannot be reached.
pub fn speed_test() -> Option<(f64, u32)> {
    const SERVER: &str = "https://speed.cloudflare.com/__down?bytes=";
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{Duration, Instant};
    // the first request opens the connection (TCP + TLS), the rest are one round trip each
    fetch(&format!("{SERVER}0"), &mut |_, _| true)?;
    let ping = (0..4)
        .filter_map(|_| {
            let t = Instant::now();
            fetch(&format!("{SERVER}0"), &mut |_, _| true).filter(|s| *s == 200)?;
            Some(t.elapsed())
        })
        .min()?;
    let got = AtomicU64::new(0);
    let start = Instant::now();
    let limit = Duration::from_secs(8);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                fetch(&format!("{SERVER}25000000"), &mut |chunk, _| {
                    got.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                    start.elapsed() < limit
                })
            });
        }
    });
    let secs = start.elapsed().as_secs_f64();
    let bytes = got.load(Ordering::Relaxed);
    (bytes > 0).then(|| (bytes as f64 * 8.0 / secs / 1e6, ping.as_millis() as u32))
}

/// The body of `url` as bytes when it answers 200 (None past `max` bytes).
pub fn get_bytes(url: &str, max: usize) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    let status = fetch(url, &mut |chunk, _| {
        body.extend_from_slice(chunk);
        body.len() <= max
    })?;
    (status == 200 && body.len() <= max && !body.is_empty()).then_some(body)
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

#[cfg(test)]
mod tests {
    #[test]
    fn a_link_in_parts() {
        use super::{WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, parts};
        let text = |v: &[u16]| String::from_utf16_lossy(&v[..v.iter().position(|&c| c == 0).unwrap()]);
        for (link, server, port, page, flags) in [("https://example.com/a/b?q=1&r=x%20y", "example.com", 443, "/a/b?q=1&r=x%20y", WINHTTP_FLAG_SECURE), ("http://127.0.0.1:8795/l/0?after=3", "127.0.0.1", 8795, "/l/0?after=3", WINHTTP_OPEN_REQUEST_FLAGS(0))] {
            let got = parts(link).unwrap();
            assert_eq!((text(&got.0).as_str(), got.1, text(&got.2).as_str(), got.3), (server, port, page, flags));
        }
        assert!(parts("not a link").is_none());
    }

    #[test]
    fn update_resume_or_restart() {
        use super::append_update;
        let mut bytes = b"MZ".to_vec();
        assert!(append_update(&mut bytes, 6, b"12", false));
        assert!(append_update(&mut bytes, 6, b"34", false));
        assert_eq!(bytes, b"MZ1234");
        assert!(append_update(&mut bytes, 6, b"MZnew", true));
        assert_eq!(bytes, b"MZnew");
        assert!(!append_update(&mut bytes, 6, b"junk", false));
        assert!(bytes.is_empty());
    }

    #[test]
    fn update_ranges() {
        use super::valid_response as ok;
        assert!(ok(206, 40, 100, 60, "bytes 40-99/100"));
        assert!(ok(200, 40, 100, 100, ""));
        assert!(!ok(206, 40, 100, 60, "bytes 0-59/100"));
        assert!(!ok(206, 40, 100, 60, "bytes 40-99/101"));
        assert!(!ok(200, 40, 100, 60, ""));
        assert!(!ok(503, 40, 100, 0, ""));
    }

    /// Needs the internet: cargo test --release -- --ignored downloads_the_installer
    #[test]
    #[ignore]
    fn downloads_the_installer() {
        let to = std::env::temp_dir().join("mig-net-test.exe");
        let mut last = (0, 0);
        let ok = super::download("https://github.com/nameisminh/mig/releases/latest/download/mig-Setup.exe", &to, &mut |g, t| last = (g, t));
        let bytes = std::fs::read(&to).unwrap();
        let _ = std::fs::remove_file(&to);
        assert!(ok, "{last:?}");
        assert_eq!(last.0, bytes.len() as u64);
        assert_eq!(last.0, last.1, "the whole file");
        assert_eq!(&bytes[..2], b"MZ");
    }

    /// network: cargo test --release -- --ignored speed_test_runs --nocapture
    #[test]
    #[ignore]
    fn speed_test_runs() {
        let t = std::time::Instant::now();
        let (mbps, ping) = super::speed_test().expect("speed test server");
        println!("{mbps:.1} Mbps, ping {ping} ms, took {:.1} s", t.elapsed().as_secs_f32());
        assert!(mbps > 0.0 && ping < 5000);
    }
}
