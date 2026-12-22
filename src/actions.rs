//! Local actions for the search panel and drag targets.
use crate::{
    events::{Event, emit},
    i18n::tr,
};
use std::{
    io::{self, Write},
    path::Path,
    sync::OnceLock,
};
static APPS: OnceLock<Vec<(String, String)>> = OnceLock::new();
pub fn index() {
    static START: std::sync::Once = std::sync::Once::new();
    START.call_once(|| {
        std::thread::spawn(|| {
            let mut apps: Vec<_> = crate::peek::start_apps().into_iter().collect();
            apps.sort_unstable();
            let _ = APPS.set(apps);
            emit(Event::Redraw);
        });
    });
}
/// The apps are read.
pub fn ready() -> bool {
    APPS.get().is_some()
}
pub fn find(q: &str) -> Vec<(usize, &'static str)> {
    let q = q.trim().to_lowercase();
    if q.len() < 2 {
        return vec![];
    }
    let Some(apps) = APPS.get() else {
        return vec![];
    };
    let mut hits = apps
        .iter()
        .enumerate()
        .filter(|(_, a)| a.0.contains(&q))
        .map(|(i, a)| (i, a.0.as_str()))
        .collect::<Vec<_>>();
    hits.sort_by_key(|(_, s)| (!s.starts_with(&q), s.len()));
    hits.truncate(3);
    hits
}
pub fn launch(i: usize) {
    if let Some((_, id)) = APPS.get().and_then(|v| v.get(i)) {
        crate::controls::open_url(&format!("shell:AppsFolder\\{id}"));
    }
}
pub fn speak(text: &str, lang: &str) {
    let text: String = text.chars().take(1800).collect();
    let lang = lang.split('-').next().unwrap_or("en").to_owned();
    std::thread::spawn(move || {
        use std::{
            os::windows::process::CommandExt,
            process::{Command, Stdio},
        };
        // No interpolated command or temporary files. Speak plain text, never SSML.
        let result = (|| -> io::Result<bool> {
            let ps = Path::new(&std::env::var_os("SystemRoot").ok_or(io::ErrorKind::NotFound)?)
                .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
            let mut child=Command::new(ps).creation_flags(0x08000000)
                .args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Speech
$r=[IO.StreamReader]::new([Console]::OpenStandardInput(),[Text.Encoding]::UTF8)
$lang=$r.ReadLine()
$s=[System.Speech.Synthesis.SpeechSynthesizer]::new()
foreach($v in $s.GetInstalledVoices()){if($v.Enabled -and $v.VoiceInfo.Culture.TwoLetterISOLanguageName -eq $lang){$s.SelectVoice($v.VoiceInfo.Name);break}}
$s.Speak($r.ReadToEnd())
$s.Dispose()"#]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
            let sent = write!(child.stdin.take().unwrap(), "{lang}\n{text}");
            let status = child.wait()?;
            Ok(sent.is_ok() && status.success())
        })();
        emit(Event::LocalAction(
            tr("Read aloud", "Đọc thành tiếng"),
            result.unwrap_or(false),
        ));
    });
}
static ARCHIVING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn archiving() -> bool {
    ARCHIVING.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn zip(files: Vec<String>) {
    if ARCHIVING.swap(true, std::sync::atomic::Ordering::Relaxed) {
        emit(Event::LocalAction(
            tr("ZIP busy", "Đang nén tệp khác"),
            false,
        ));
        return;
    }
    std::thread::spawn(move || {
        let ok = crate::shelf::folder().is_some_and(|d| {
            let path = Path::new(&d).join(format!(
                "mig-{}-{}.zip",
                crate::shelf::now(),
                std::process::id()
            ));
            if archive(&files, &path).is_err() {
                return false;
            }
            crate::shelf::put(path.to_string_lossy().into_owned(), false);
            true
        });
        ARCHIVING.store(false, std::sync::atomic::Ordering::Relaxed);
        emit(Event::LocalAction(tr("ZIP to Shelf", "Nén ZIP vào Kệ"), ok));
    });
}
// Single-disk ZIP32. Stream each file and patch the local header after compression.
fn archive(files: &[String], path: &Path) -> io::Result<()> {
    use std::{
        fs::File,
        io::{Read, Seek, SeekFrom},
        os::windows::fs::MetadataExt,
    };
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    if files.is_empty() || files.len() > 4096 {
        return Err(invalid());
    }
    let mut f = File::create_new(path)?;
    let result = (|| {
        let mut names = std::collections::HashSet::new();
        let mut dir = Vec::new();
        let mut buf = vec![0u8; 65536];
        for file in files {
            let src = Path::new(file);
            let meta = src.symlink_metadata()?;
            if !meta.is_file()
                || meta.file_attributes() & 0x400 != 0
                || meta.len() >= u32::MAX as u64
            {
                return Err(invalid());
            }
            let base = src
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or_else(invalid)?;
            if base.contains([':', '/', '\\']) {
                return Err(invalid());
            }
            let mut name = base.to_string();
            let mut n = 1;
            while !names.insert(name.to_lowercase()) {
                n += 1;
                name = format!("{n}-{base}");
            }
            let name = name.as_bytes();
            let mut input = File::open(src)?;
            let start = f.stream_position()?;
            let mut header = vec![20, 0, 0, 8, 8, 0, 0, 0, 33, 0];
            header.extend([0; 12]);
            header.extend((name.len() as u16).to_le_bytes());
            header.extend([0; 2]);
            f.write_all(b"PK\x03\x04")?;
            f.write_all(&header)?;
            f.write_all(name)?;
            let mut encoder =
                flate2::write::DeflateEncoder::new(&mut f, flate2::Compression::fast());
            let mut crc = crc32fast::Hasher::new();
            let mut size = 0u64;
            loop {
                let n = input.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                size += n as u64;
                if size >= u32::MAX as u64 {
                    return Err(invalid());
                }
                crc.update(&buf[..n]);
                encoder.write_all(&buf[..n])?;
            }
            encoder.finish()?;
            let end = f.stream_position()?;
            if end >= u32::MAX as u64 || size != meta.len() {
                return Err(invalid());
            }
            let packed = end - start - 30 - name.len() as u64;
            header[10..14].copy_from_slice(&crc.finalize().to_le_bytes());
            header[14..18].copy_from_slice(&(packed as u32).to_le_bytes());
            header[18..22].copy_from_slice(&(size as u32).to_le_bytes());
            f.seek(SeekFrom::Start(start + 4))?;
            f.write_all(&header)?;
            f.seek(SeekFrom::Start(end))?;
            dir.extend(b"PK\x01\x02\x14\x00");
            dir.extend(header);
            dir.extend([0; 10]);
            dir.extend((start as u32).to_le_bytes());
            dir.extend(name);
        }
        let offset = f.stream_position()?;
        if offset + dir.len() as u64 + 22 >= u32::MAX as u64 {
            return Err(invalid());
        }
        f.write_all(&dir)?;
        f.write_all(b"PK\x05\x06\0\0\0\0")?;
        for _ in 0..2 {
            f.write_all(&(files.len() as u16).to_le_bytes())?;
        }
        f.write_all(&(dir.len() as u32).to_le_bytes())?;
        f.write_all(&(offset as u32).to_le_bytes())?;
        f.write_all(&[0, 0])?;
        f.sync_all()
    })();
    drop(f);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}
#[test]
fn zip_roundtrip() {
    use std::fs;
    let d = std::env::temp_dir().join(format!("mig-zip-{}", crate::remote::token()));
    fs::create_dir(&d).unwrap();
    let src = d.join("ví dụ.txt");
    let zip = d.join("out.zip");
    fs::write(&src, "hello").unwrap();
    let files = vec![src.to_str().unwrap().to_string(); 2];
    archive(&files, &zip).unwrap();
    assert!(archive(&files, &zip).is_err());
    assert_eq!(
        crate::peek::zip_list(zip.to_str().unwrap()).unwrap().len(),
        2
    );
    let mut decoder = flate2::read::DeflateDecoder::new(std::io::Cursor::new(
        fs::read(&zip).unwrap()[30 + "ví dụ.txt".len()..].to_vec(),
    ));
    let mut out = String::new();
    std::io::Read::read_to_string(&mut decoder, &mut out).unwrap();
    assert_eq!(out, "hello");
    fs::remove_file(src).unwrap();
    fs::remove_file(zip).unwrap();
    fs::remove_dir(d).unwrap();
}
