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
    // one session for every request, kept open: its connections stay alive between requests, so
    // the next one to the same server skips the TCP and TLS handshakes (a translation as you
    // type answers in one round trip). WinHTTP's session handles are safe across threads.
    static SESSION: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let session = *SESSION.get_or_init(|| unsafe {
        let s = WinHttpOpen(w!("mig"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        if !s.is_null() {
            let _ = WinHttpSetTimeouts(s, 5000, 5000, 10000, 15000);
        }
        s as usize
    });
    if session == 0 {
        return None;
    }
    unsafe { request(session as *mut core::ffi::c_void, url, sink) }
}

unsafe fn request(session: *mut core::ffi::c_void, url: &str, sink: &mut dyn FnMut(&[u8], u64) -> bool) -> Option<u32> {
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
            // the full length, when the server says (0 if not)
            let mut total = 0u64;
            let mut len = [0u16; 32];
            let (mut size, mut index) = (std::mem::size_of_val(&len) as u32, 0u32);
            if WinHttpQueryHeaders(req, WINHTTP_QUERY_CONTENT_LENGTH, PCWSTR::null(), Some(len.as_mut_ptr() as *mut _), &mut size, &mut index).is_ok() {
                total = String::from_utf16_lossy(&len[..size as usize / 2]).trim().parse().unwrap_or(0);
            }
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let mut read = 0u32;
                WinHttpReadData(req, buf.as_mut_ptr() as *mut _, buf.len() as u32, &mut read).ok()?;
                if read == 0 || !sink(&buf[..read as usize], total) {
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
