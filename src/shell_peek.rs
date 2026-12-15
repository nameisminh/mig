//! What Explorer knows about a file, for the preview sheet: its thumbnail (PDF pages, video
//! frames, Office documents… through the thumbnail handlers Windows has), and the inside of
//! archives Windows 11 opens like folders (7Z, RAR, TAR, GZ…) with their Unicode names.

use windows::Win32::Foundation::{PROPERTYKEY, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP, HGDIOBJ,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IStream, STATFLAG_NONAME, STATSTG};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, BHID_Stream, IEnumShellItems, IShellItem, IShellItem2, IShellItemImageFactory, SHCreateItemFromParsingName,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY,
};
use windows::core::{GUID, HSTRING, Interface};

use windows::Win32::System::SystemServices::{SFGAO_FOLDER, SFGAO_STREAM};

use super::{Entry, MAX_TAKE};

/// COM for this (worker) thread, undone when dropped.
pub struct Com(bool);

impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() };
        }
    }
}

pub fn init() -> Com {
    Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
}

fn item<T: Interface>(path: &str) -> Option<T> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.replace('/', "\\")), None).ok() }
}

/// The thumbnail Explorer would show (never the plain file-type icon): (w, h, straight RGBA).
pub fn thumbnail(path: &str, side: i32) -> Option<(u32, u32, Vec<u8>)> {
    let f: IShellItemImageFactory = item(path)?;
    let hb = unsafe { f.GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK) }.ok()?;
    let px = bitmap_rgba(hb);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hb.0));
    }
    px
}

/// An app's icon as the Start menu shows it, by its AppUserModelID (desktop apps and Store
/// apps alike): (w, h, straight RGBA).
pub fn app_icon(aumid: &str, side: i32) -> Option<(u32, u32, Vec<u8>)> {
    if aumid.is_empty() {
        return None;
    }
    let f: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{aumid}")), None).ok()? };
    let hb = unsafe { f.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY) }.ok()?;
    let px = bitmap_rgba(hb);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(hb.0));
    }
    px
}

fn bitmap_rgba(hb: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hb.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut _)) == 0 {
            return None;
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        if w <= 0 || h <= 0 {
            return None;
        }
        let mut bi = BITMAPINFO::default();
        bi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // top-down
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let rows = GetDIBits(dc, hb, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut bi, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        if rows == 0 {
            return None;
        }
        // BGRA, premultiplied when it has alpha; all-zero alpha means opaque
        let any_alpha = px.chunks_exact(4).any(|p| p[3] != 0);
        for p in px.chunks_exact_mut(4) {
            p.swap(0, 2);
            if !any_alpha {
                p[3] = 255;
            } else if p[3] != 0 && p[3] != 255 {
                for c in 0..3 {
                    p[c] = ((p[c] as u32 * 255) / p[3] as u32).min(255) as u8;
                }
            }
        }
        Some((w as u32, h as u32, px))
    }
}

/// PKEY_Size
const SIZE_KEY: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac), pid: 12 };

/// Everything inside an archive the shell opens as a folder, as paths with "/".
pub fn list(path: &str) -> Option<Vec<Entry>> {
    let root: IShellItem = item(path)?;
    let mut out = Vec::new();
    walk(&root, "", &mut out, 0);
    (!out.is_empty()).then_some(out)
}

fn walk(folder: &IShellItem, prefix: &str, out: &mut Vec<Entry>, depth: usize) -> Option<()> {
    if depth > 24 || out.len() > 200_000 {
        return None;
    }
    let en: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }.ok()?;
    loop {
        let mut one = [None];
        let mut got = 0u32;
        if unsafe { en.Next(&mut one, Some(&mut got)) }.is_err() || got == 0 {
            break;
        }
        let Some(child) = one[0].take() else { break };
        let name = unsafe {
            let Ok(p) = child.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        };
        let attrs = unsafe { child.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.unwrap_or_default();
        // a folder that is not also a file (a ZIP inside is both: listed as a file)
        let dir = attrs.contains(SFGAO_FOLDER) && !attrs.contains(SFGAO_STREAM);
        let full = if prefix.is_empty() { name.clone() } else { format!("{prefix}/{name}") };
        let size = if dir { 0 } else { child.cast::<IShellItem2>().ok().and_then(|i| unsafe { i.GetUInt64(&SIZE_KEY) }.ok()).unwrap_or(0) };
        out.push(Entry::new(full.clone(), size, dir));
        if dir {
            walk(&child, &full, out, depth + 1);
        }
    }
    Some(())
}

/// Display names in the user's Start menu, including packaged apps without an accessible exe.
pub(super) fn start_apps() -> std::collections::HashMap<String, String> {
    use windows::Win32::UI::Shell::{SIGDN, SIGDN_NORMALDISPLAY};
    fn label(app: &IShellItem, kind: SIGDN) -> Option<String> {
        unsafe {
            let p = app.GetDisplayName(kind).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        }
    }
    let mut apps = std::collections::HashMap::new();
    let Some(folder) = item::<IShellItem>("shell:AppsFolder") else { return apps };
    let Ok(en): Result<IEnumShellItems, _> = (unsafe { folder.BindToHandler(None, &BHID_EnumItems) }) else { return apps };
    loop {
        let mut one = [None];
        let mut got = 0;
        if unsafe { en.Next(&mut one, Some(&mut got)) }.is_err() || got == 0 {
            break;
        }
        let Some(app) = one[0].take() else { continue };
        if let (Some(name), Some(id)) = (label(&app, SIGDN_NORMALDISPLAY), label(&app, SIGDN_PARENTRELATIVEPARSING)) {
            apps.entry(name.to_lowercase()).or_insert(id);
        }
    }
    apps
}

/// The child of `folder` with this name.
fn child(folder: &IShellItem, name: &str) -> Option<IShellItem> {
    let en: IEnumShellItems = unsafe { folder.BindToHandler(None, &BHID_EnumItems) }.ok()?;
    loop {
        let mut one = [None];
        let mut got = 0u32;
        if unsafe { en.Next(&mut one, Some(&mut got)) }.is_err() || got == 0 {
            return None;
        }
        let c = one[0].take()?;
        let n = unsafe {
            let Ok(p) = c.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const _));
            s
        };
        if n == name {
            return Some(c);
        }
    }
}

/// The bytes of a file inside an archive: `inner` is its path in there ("folder/file.txt"),
/// found a folder at a time the way `list` named it.
pub fn read(archive: &str, inner: &str) -> Option<Vec<u8>> {
    let mut it: IShellItem = item(archive)?;
    for part in inner.split(['/', '\\']).filter(|p| !p.is_empty()) {
        it = child(&it, part)?;
    }
    stream_bytes(&it).or_else(|| copy_bytes(&it))
}

/// Read the item as a stream (ZIP folders give one).
fn stream_bytes(it: &IShellItem) -> Option<Vec<u8>> {
    let st: IStream = unsafe { it.BindToHandler(None, &BHID_Stream) }.ok()?;
    let mut stat = STATSTG::default();
    unsafe { st.Stat(&mut stat, STATFLAG_NONAME) }.ok()?;
    if stat.cbSize > MAX_TAKE {
        return None;
    }
    let mut out = Vec::with_capacity(stat.cbSize as usize);
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let mut n = 0u32;
        let hr = unsafe { st.Read(buf.as_mut_ptr() as *mut _, buf.len() as u32, Some(&mut n)) };
        if hr.is_err() {
            return None;
        }
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n as usize]);
        if out.len() as u64 > MAX_TAKE {
            return None;
        }
    }
    Some(out)
}

/// Copy the item out the way Explorer does (RAR / 7Z / TAR folders give no stream), quietly.
fn copy_bytes(it: &IShellItem) -> Option<Vec<u8>> {
    use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
    use windows::Win32::UI::Shell::{FOF_NO_UI, FileOperation, IFileOperation};
    let dir = std::env::temp_dir().join("mig-peek-copy");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).ok()?;
    let to: IShellItem = item(&dir.to_string_lossy())?;
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL).ok()?;
        op.SetOperationFlags(FOF_NO_UI).ok()?;
        op.CopyItem(it, &to, None, None).ok()?;
        op.PerformOperations().ok()?;
    }
    let file = std::fs::read_dir(&dir).ok()?.flatten().find(|e| e.path().is_file())?.path();
    let out = (std::fs::metadata(&file).ok()?.len() <= MAX_TAKE).then(|| std::fs::read(&file).ok()).flatten();
    let _ = std::fs::remove_dir_all(&dir);
    out
}
