//! One user-requested HTTPS transfer. Browser jobs are observed separately.
use crate::{
    events::{Event, emit},
    i18n::tr,
    progress,
};
use std::{
    io::Write,
    path::Path,
    sync::Mutex,
    time::{Duration, Instant},
};
#[derive(Clone, Default)]
pub struct Job {
    pub name: String,
    pub detail: String,
    pub paused: bool,
    pub cancel: bool,
    pub confirm: bool,
    pub pct: Option<f32>,
}
static JOB: Mutex<Option<Job>> = Mutex::new(None);
pub fn active() -> bool {
    JOB.lock().unwrap().is_some()
}
pub fn preview() {
    *JOB.lock().unwrap() = Some(Job {
        name: "mig-demo.zip".into(),
        detail: progress::download_detail(42_000_000, 3_100_000., Some(0.42)),
        pct: Some(0.42),
        ..Default::default()
    });
}
pub fn status() -> Option<Job> {
    JOB.lock().unwrap().clone()
}
pub fn control(cancel: bool) {
    let mut state = JOB.lock().unwrap();
    if let Some(j) = state.as_mut() {
        if cancel {
            if j.confirm {
                j.cancel = true;
            } else {
                j.confirm = true;
            }
        } else if j.confirm {
            j.confirm = false
        } else {
            j.paused = !j.paused;
        }
    }
}
fn filename(url: &str) -> Option<String> {
    let tail = url.strip_prefix("https://")?;
    if url.len() > 2048
        || url.contains(['@', '\\'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    let (host, path) = tail.split_once('/')?;
    if host.is_empty() || host.contains(['?', '#']) {
        return None;
    }
    let name: String = path
        .split(['?', '#'])
        .next()?
        .rsplit('/')
        .next()?
        .chars()
        .take(100)
        .map(|c| {
            if c.is_alphanumeric() || "_-.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let name = name.trim_matches('.');
    Some(format!(
        "mig-{}",
        if name.is_empty() {
            "download.bin"
        } else {
            name
        }
    ))
}
pub fn start(url: &str) -> Result<(), &'static str> {
    let Some(name) = filename(url) else {
        return Err(tr(
            "Use /download https://…/file",
            "Dùng /download https://…/tệp",
        ));
    };
    let mut state = JOB.lock().unwrap();
    if state.is_some() {
        return Err(tr("One file at a time", "Đang tải một tệp khác"));
    }
    *state = Some(Job {
        name: name.clone(),
        detail: tr("Connecting…", "Đang kết nối…").into(),
        ..Default::default()
    });
    let url = url.to_owned();
    std::thread::spawn(move || {
        let path = progress::downloads_dir()
            .and_then(|dir| save(&dir, &name, |sink| crate::net::fetch_with(&url, None, sink)));
        let cancelled = JOB.lock().unwrap().take().is_some_and(|j| j.cancel);
        if let Some(path) = path {
            emit(Event::Progress {
                kind: progress::DOWNLOAD,
                name,
                pct: Some(1.),
                detail: tr("Saved", "Đã lưu").into(),
                done: true,
                path: Some(path),
            });
        } else {
            emit(Event::LocalAction(
                if cancelled {
                    tr("Cancelled", "Đã huỷ")
                } else {
                    tr("Download", "Tải xuống")
                },
                cancelled,
            ));
        }
        emit(Event::Redraw);
    });
    Ok(())
}
fn save(
    dir: &Path,
    name: &str,
    fetch: impl FnOnce(&mut dyn FnMut(&[u8], u64, u32) -> bool) -> Option<u32>,
) -> Option<String> {
    let temp = dir.join(format!(".mig-{}.partial-mig", crate::remote::token()));
    let mut f = std::fs::File::create_new(&temp).ok()?;
    let mut size = 0u64;
    let mut expected = 0;
    let mut ok = true;
    let mut sample = Instant::now();
    let mut bytes = 0;
    let mut first = true;
    let status = fetch(&mut |chunk, total, code| {
        if code != 200 {
            ok = false;
            return false;
        }
        loop {
            let Some((paused, cancel)) = JOB.lock().unwrap().as_ref().map(|j| (j.paused, j.cancel))
            else {
                ok = false;
                return false;
            };
            if cancel {
                ok = false;
                return false;
            }
            if !paused {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
            sample = Instant::now();
            bytes = size;
        }
        if f.write_all(chunk).is_err() {
            ok = false;
            return false;
        }
        expected = total;
        size += chunk.len() as u64;
        if first || sample.elapsed() >= Duration::from_millis(500) {
            let speed = if first {
                0.
            } else {
                (size - bytes) as f64 / sample.elapsed().as_secs_f64()
            };
            let pct = (total > 0).then(|| size as f32 / total as f32);
            let detail = progress::download_detail(size, speed, pct);
            if let Some(j) = JOB.lock().unwrap().as_mut() {
                j.pct = pct;
                j.detail = detail.clone();
            }
            emit(Event::Progress {
                kind: progress::DOWNLOAD,
                name: name.into(),
                pct,
                detail,
                done: false,
                path: None,
            });
            emit(Event::Redraw);
            first = false;
            sample = Instant::now();
            bytes = size;
        }
        true
    });
    let complete = ok
        && status == Some(200)
        && size > 0
        && (expected == 0 || size == expected)
        && f.sync_all().is_ok();
    drop(f);
    let mut result = None;
    // Mark the file as Internet content before making it visible with its final extension.
    if complete
        && std::fs::write(
            format!("{}:Zone.Identifier", temp.display()),
            b"[ZoneTransfer]\r\nZoneId=3\r\n",
        )
        .is_ok()
    {
        let state = JOB.lock().unwrap();
        if state.as_ref().is_some_and(|j| !j.cancel) {
            for i in 0..100 {
                let target = dir.join(if i == 0 {
                    name.to_string()
                } else {
                    format!("{i}-{name}")
                });
                match std::fs::hard_link(&temp, &target) {
                    Ok(()) => {
                        result = Some(target.to_string_lossy().into_owned());
                        break;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(_) => break,
                }
            }
        }
    }
    let _ = std::fs::remove_file(temp);
    result
}
#[test]
fn controlled_transfer() {
    use std::fs;
    assert!(filename("file:///x").is_none());
    assert!(filename("https://user@example.com/x").is_none());
    assert_eq!(
        filename("https://site/f/a.zip?secret=1").unwrap(),
        "mig-a.zip"
    );
    let dir = std::env::temp_dir().join(crate::remote::token());
    fs::create_dir(&dir).unwrap();
    *JOB.lock().unwrap() = Some(Job::default());
    control(false);
    assert!(status().unwrap().paused);
    control(false);
    assert!(
        save(&dir, "a", |cb| {
            cb(b"a", 3, 200);
            Some(200)
        })
        .is_none()
    );
    let path = save(&dir, "a", |cb| {
        cb(b"abc", 3, 200);
        Some(200)
    })
    .unwrap();
    control(true);
    assert!(!status().unwrap().cancel);
    control(true);
    assert!(
        save(&dir, "a", |cb| {
            assert!(!cb(b"bad", 3, 200));
            Some(200)
        })
        .is_none()
    );
    assert_eq!(fs::read(&path).unwrap(), b"abc");
    *JOB.lock().unwrap() = None;
    fs::remove_file(path).unwrap();
    fs::remove_dir(dir).unwrap();
}
