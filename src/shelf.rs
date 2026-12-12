//! File shelf: drop files on the island to keep them, drag them back out anywhere, or download
//! them on the phone (see remote.rs). Dropped files are copied into Documents\mig; mig's own files
//! (recordings, voice notes, files from the phone) stay where they are. The list is kept on disk.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, POINTL, WPARAM};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE, DROPEFFECT_NONE, DoDragDrop,
    IDropSource, IDropSource_Impl, IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{
    BHID_DataObject, DragQueryFileW, HDROP, IShellItemArray, ILFree, SHCreateShellItemArrayFromIDLists,
    SHParseDisplayName,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows::core::{BOOL, HRESULT, HSTRING, Ref, Result, implement};

/// Posted to the island when a file drag enters (wParam 1) / files were dropped (wParam 2).
pub const WM_SHELF: u32 = WM_APP + 3;

#[derive(Clone, Debug)]
pub struct Item {
    pub id: u32,
    pub path: String,
    pub name: String,
    pub size: u64,
    /// what it is (KIND_*): set once, from the extension and the folder
    pub kind: u8,
    /// when it came on the shelf, and when it was last opened (0: never), unix seconds
    pub added: u64,
    pub used: u64,
    /// still being copied into the shelf's folder
    pub copying: bool,
}

/// The kinds, in the order of the shelf's filter chips.
pub const KIND_MUSIC: u8 = 0;
pub const KIND_VOICE: u8 = 1;
pub const KIND_DOC: u8 = 2;
pub const KIND_IMAGE: u8 = 3;
pub const KIND_VIDEO: u8 = 4;
pub const KIND_OTHER: u8 = 5;
pub const KINDS: u8 = 6;

/// Not opened this long after it came: "not looked at yet". Not used this long: "kept too long".
pub const UNSEEN_SECS: u64 = 24 * 3600;
pub const OLD_DAYS: u64 = 30;

impl Item {
    pub fn unseen(&self) -> bool {
        self.used == 0 && !self.copying
    }
    /// unopened for a day since it came: worth a reminder
    pub fn unseen_due(&self, now: u64) -> bool {
        self.unseen() && now.saturating_sub(self.added) >= UNSEEN_SECS
    }
    /// days since it came or was last opened
    pub fn idle_days(&self, now: u64) -> u64 {
        now.saturating_sub(self.added.max(self.used)) / 86400
    }
    pub fn old(&self, now: u64) -> bool {
        self.idle_days(now) >= OLD_DAYS
    }
}

pub fn kind_name(k: u8) -> &'static str {
    use crate::i18n::tr;
    match k {
        KIND_MUSIC => tr("Music", "Nhạc"),
        KIND_VOICE => tr("Voice", "Ghi âm"),
        KIND_DOC => tr("Docs", "Tài liệu"),
        KIND_IMAGE => tr("Images", "Ảnh"),
        KIND_VIDEO => tr("Video", "Video"),
        _ => tr("Other", "Khác"),
    }
}

fn kind_of(path: &str) -> u8 {
    let p = std::path::Path::new(path);
    let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "aac" | "wma" | "opus" | "aiff" => {
            // voice notes are saved in Music\mig
            static VOICE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
            let voice = VOICE.get_or_init(crate::voice::folder);
            let dir = p.parent().map(|d| d.to_string_lossy().to_lowercase()).unwrap_or_default();
            if voice.as_ref().is_some_and(|v| v.trim_end_matches('\\').to_lowercase() == dir) { KIND_VOICE } else { KIND_MUSIC }
        }
        "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "xls" | "xlsx" | "csv" | "ods" | "ppt" | "pptx" | "odp" | "epub" => KIND_DOC,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "heif" | "tif" | "tiff" | "svg" | "avif" | "ico" => KIND_IMAGE,
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "wmv" | "m4v" | "flv" => KIND_VIDEO,
        _ => KIND_OTHER,
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// At most this many files on the shelf (the oldest go first).
pub const MAX: usize = 2000;

static ITEMS: Mutex<Option<Vec<Item>>> = Mutex::new(None);
/// The files of the last drop, for the island to offer converting them if they are images.
static DROPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The files of the last drop onto the island (empties the list).
pub fn take_dropped() -> Vec<String> {
    std::mem::take(&mut *DROPPED.lock().unwrap())
}
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static DRAGGING_OUT: AtomicBool = AtomicBool::new(false);

/// The shelf's list, kept next to the settings: "added \t used \t path" a line, newest first.
fn index_path() -> std::path::PathBuf {
    crate::reg::settings_path().with_file_name("shelf.tsv")
}

/// The shelf, read from disk the first time (files gone since are left out).
fn with<R>(f: impl FnOnce(&mut Vec<Item>) -> R) -> R {
    let mut g = ITEMS.lock().unwrap();
    let items = g.get_or_insert_with(|| {
        let text = std::fs::read_to_string(index_path()).unwrap_or_default();
        text.lines()
            .filter_map(|l| {
                let mut it = l.splitn(3, '\t');
                let added = it.next()?.parse().ok()?;
                let used = it.next()?.parse().ok()?;
                let path = it.next()?.to_string();
                let meta = std::fs::metadata(&path).ok()?;
                Some(item(path, meta.len(), added, used))
            })
            .collect()
    });
    f(items)
}

fn item(path: String, size: u64, added: u64, used: u64) -> Item {
    let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    Item { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), kind: kind_of(&path), path, name, size, added, used, copying: false }
}

fn save(items: &[Item]) {
    let text: String = items.iter().filter(|i| !i.copying).map(|i| format!("{}\t{}\t{}\n", i.added, i.used, i.path)).collect();
    let p = index_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap_or(std::path::Path::new(".")));
    let _ = std::fs::write(p, text);
}

pub fn items() -> Vec<Item> {
    with(|v| v.clone())
}

pub fn get(id: u32) -> Option<Item> {
    with(|v| v.iter().find(|i| i.id == id).cloned())
}

/// Opened, dragged out, sent or converted: no longer new, and not idle.
pub fn mark_used(id: u32) {
    with(|v| {
        if let Some(i) = v.iter_mut().find(|i| i.id == id) {
            i.used = now();
            save(v);
        }
    });
}

/// Off the shelf. A file in one of mig's folders (a copy the shelf made, a recording, a voice
/// note, a file from the phone) goes to the Recycle Bin with it; any other file stays where it is.
pub fn remove(id: u32) {
    let gone = with(|v| {
        let i = v.iter().position(|i| i.id == id)?;
        let it = v.remove(i);
        save(v);
        Some(it)
    });
    if let Some(it) = gone.filter(|it| ours(&it.path)) {
        recycle(&it.path);
    }
}

/// The folder files dropped on the shelf are copied to: Documents\mig (ISLAND_SHELF_DIR for tests).
pub fn folder() -> Option<String> {
    if let Ok(d) = std::env::var("ISLAND_SHELF_DIR") {
        let _ = std::fs::create_dir_all(&d);
        return Some(d);
    }
    use windows::Win32::UI::Shell::{FOLDERID_Documents, KF_FLAG_CREATE, SHGetKnownFolderPath};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
        let dir = std::path::Path::new(&s?).join("mig");
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir.to_string_lossy().into_owned())
    }
}

/// In one of mig's own folders (Documents\mig, Videos\mig, Music\mig, Downloads\mig...).
fn ours(path: &str) -> bool {
    let p = std::path::Path::new(path);
    let in_mig = p.parent().and_then(|d| d.file_name()).is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("mig"));
    in_mig || folder().is_some_and(|f| p.parent().is_some_and(|d| d == std::path::Path::new(&f)))
}

/// Into the Recycle Bin (it can be got back from there).
fn recycle(path: &str) {
    use windows::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};
    let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        crate::events::log(&format!("shelf: recycle {path} failed ({r})"));
    }
}

/// A file on the shelf, kept: one of mig's own files stays where it is, any other is copied into
/// the shelf's folder (in the background), so moving or deleting the original loses nothing.
pub fn add(path: String) {
    put(path, true);
}

/// A file on the shelf, where it is (no copy): files only passing through, like ones sent to the phone.
pub fn keep(path: String) {
    put(path, false);
}

fn put(path: String, copy: bool) {
    let size = std::fs::metadata(&path).map_or(0, |m| m.len());
    let copy = copy && !ours(&path);
    let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let id = with(|v| {
        // the same file again (by place, or a copy of it by name and size): to the front
        if let Some(i) = v.iter().position(|i| i.path == path || (copy && i.name == name && i.size == size)) {
            let it = v.remove(i);
            let id = it.id;
            v.insert(0, it);
            save(v);
            return Some((id, false));
        }
        let mut it = item(path.clone(), size, now(), 0);
        it.copying = copy;
        let id = it.id;
        v.insert(0, it);
        v.truncate(MAX);
        save(v);
        Some((id, copy))
    });
    if let Some((id, true)) = id {
        std::thread::spawn(move || copy_in(id, path));
    }
}

fn copy_in(id: u32, src: String) {
    let done = (|| -> Option<String> {
        let dir = folder()?;
        let p = std::path::Path::new(&src);
        let stem = p.file_stem()?.to_string_lossy().into_owned();
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        // "name.ext", or "name (2).ext" when that is taken
        let dest = (1..1000)
            .map(|n| std::path::Path::new(&dir).join(if n == 1 { format!("{stem}{ext}") } else { format!("{stem} ({n}){ext}") }))
            .find(|d| !d.exists())?;
        std::fs::copy(p, &dest).ok()?;
        Some(dest.to_string_lossy().into_owned())
    })();
    if done.is_none() {
        crate::events::log(&format!("shelf: could not copy {src}, kept where it is"));
    }
    with(|v| {
        if let Some(i) = v.iter_mut().find(|i| i.id == id) {
            if let Some(dest) = done {
                i.name = std::path::Path::new(&dest).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                i.path = dest;
            }
            i.copying = false;
            save(v);
        }
    });
    crate::events::emit(crate::events::Event::ShelfChanged);
}

pub fn register(hwnd: HWND) {
    unsafe {
        let target: IDropTarget = DropTarget { hwnd: hwnd.0 as isize }.into();
        if let Err(e) = RegisterDragDrop(hwnd, &target) {
            crate::events::log(&format!("shelf: RegisterDragDrop {e:?}"));
        }
    }
    make_catcher(hwnd);
}

// ---------------------------------------------------------------- the catch zone

/// An invisible window around the island, up only while the mouse button is held (a drag on its
/// way): files dropped anywhere near the island land on the shelf, not only right on its small
/// shape. It takes nothing else: a press is already captured by the window it began in.
static CATCHER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static CATCH_AT: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

fn make_catcher(island: HWND) {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};
    unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(h, m, wp, lp) }
    }
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let class = w!("mig.dropzone");
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let Ok(h) = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(inst.into()),
            None,
        ) else {
            return;
        };
        // all but invisible, yet still there for the pointer (alpha 0 would let drags through)
        let _ = SetLayeredWindowAttributes(h, windows::Win32::Foundation::COLORREF(0), 1, LWA_ALPHA);
        // drops on it count as drops on the island
        let target: IDropTarget = DropTarget { hwnd: island.0 as isize }.into();
        if let Err(e) = RegisterDragDrop(h, &target) {
            crate::events::log(&format!("shelf: catch zone {e:?}"));
            let _ = DestroyWindow(h);
            return;
        }
        CATCHER.store(h.0 as isize, Ordering::Relaxed);
    }
}

/// Put the catch zone over this screen rectangle (left, top, right, bottom), or take it away.
pub fn catch_zone(at: Option<(i32, i32, i32, i32)>) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let h = CATCHER.load(Ordering::Relaxed);
    if h == 0 {
        return;
    }
    let mut now = CATCH_AT.lock().unwrap();
    if *now == at {
        return;
    }
    *now = at;
    let h = HWND(h as *mut _);
    unsafe {
        match at {
            Some((l, t, r, b)) => {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), l, t, r - l, b - t, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
            None => {
                let _ = ShowWindow(h, SW_HIDE);
            }
        }
    }
}

/// The catch zone: the island's outline grown by `pad` px on every side, kept on its monitor.
pub fn catch_rect(island: (i32, i32, i32, i32), pad: i32, mon: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (l, t, r, b) = island;
    ((l - pad).max(mon.0), (t - pad).max(mon.1), (r + pad).min(mon.2), (b + pad).min(mon.3))
}

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

#[implement(IDropTarget)]
struct DropTarget {
    hwnd: isize,
}

impl DropTarget {
    fn post(&self, what: usize) {
        unsafe {
            let _ = PostMessageW(Some(HWND(self.hwnd as *mut _)), WM_SHELF, WPARAM(what), LPARAM(0));
        }
    }
}

fn has_files(obj: &Option<IDataObject>) -> bool {
    obj.as_ref().is_some_and(|o| unsafe { o.QueryGetData(&hdrop_format()) }.is_ok())
}

impl IDropTarget_Impl for DropTarget_Impl {
    fn DragEnter(&self, obj: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ok = !DRAGGING_OUT.load(Ordering::Relaxed) && has_files(&obj.cloned());
        unsafe { *effect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        if ok {
            self.post(1);
        }
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        let ok = !DRAGGING_OUT.load(Ordering::Relaxed);
        unsafe { *effect = if ok { DROPEFFECT_COPY } else { DROPEFFECT_NONE } };
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        Ok(())
    }

    fn Drop(&self, obj: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        unsafe { *effect = DROPEFFECT_NONE };
        if DRAGGING_OUT.load(Ordering::Relaxed) {
            return Ok(());
        }
        let Some(obj) = obj.cloned() else { return Ok(()) };
        unsafe {
            let mut medium = obj.GetData(&hdrop_format())?;
            let hdrop = HDROP(medium.u.hGlobal.0);
            let n = DragQueryFileW(hdrop, u32::MAX, None);
            let mut dropped = Vec::new();
            for i in 0..n {
                let len = DragQueryFileW(hdrop, i, None) as usize;
                let mut buf = vec![0u16; len + 1];
                DragQueryFileW(hdrop, i, Some(&mut buf));
                let path = String::from_utf16_lossy(&buf[..len]);
                if std::path::Path::new(&path).is_file() {
                    dropped.push(path.clone());
                    add(path);
                }
            }
            ReleaseStgMedium(&mut medium);
            *DROPPED.lock().unwrap() = dropped;
            *effect = DROPEFFECT_COPY;
        }
        self.post(2);
        Ok(())
    }
}

#[implement(IDropSource)]
struct DropSource;

impl IDropSource_Impl for DropSource_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        const DRAGDROP_S_DROP: HRESULT = HRESULT(0x0004_0100);
        const DRAGDROP_S_CANCEL: HRESULT = HRESULT(0x0004_0101);
        const MK_LBUTTON: u32 = 1;
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON == 0 {
            DRAGDROP_S_DROP
        } else {
            HRESULT(0)
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        HRESULT(0x0004_0102) // DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Drag what is on the clipboard out of the island (blocks until it is dropped): the
/// clipboard's own data object, so text and images drop wherever they could be pasted.
pub fn drag_clipboard() {
    unsafe {
        let Ok(data) = windows::Win32::System::Ole::OleGetClipboard() else { return };
        let source: IDropSource = DropSource.into();
        let mut effect = DROPEFFECT_NONE;
        DRAGGING_OUT.store(true, Ordering::Relaxed);
        let _ = DoDragDrop(&data, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE, &mut effect);
        DRAGGING_OUT.store(false, Ordering::Relaxed);
    }
}

/// Start dragging a shelf file out (blocks until it is dropped). Uses the shell's own
/// data object, so Explorer, browsers, chat apps etc. all accept it.
pub fn drag_out(path: &str) {
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(path), None, &mut pidl, 0, None).is_err() || pidl.is_null() {
            return;
        }
        let res = (|| -> Result<()> {
            let arr: IShellItemArray = SHCreateShellItemArrayFromIDLists(&[pidl as *const _])?;
            let data: IDataObject = arr.BindToHandler(None, &BHID_DataObject)?;
            let source: IDropSource = DropSource.into();
            let mut effect = DROPEFFECT_NONE;
            DRAGGING_OUT.store(true, Ordering::Relaxed);
            let _ = DoDragDrop(&data, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut effect);
            DRAGGING_OUT.store(false, Ordering::Relaxed);
            Ok(())
        })();
        if let Err(e) = res {
            crate::events::log(&format!("shelf: drag out {e:?}"));
        }
        ILFree(Some(pidl));
    }
}

// ---------------------------------------------------------------- reminders

/// Remind about files not opened yet, and files kept a long time unused (Settings → General).
pub fn remind_on() -> bool {
    crate::reg::get_bool("ShelfRemind", true)
}
pub fn set_remind(on: bool) {
    crate::reg::set_bool("ShelfRemind", on);
}

/// What the island should say about the shelf now, if anything: (what, the button, the filter
/// it opens on: FILTER_UNSEEN / FILTER_OLD). Each kind at most once a day.
/// Debug: ISLAND_SHELF_NUDGE=new|old says it now, whatever the time and the setting.
pub fn nudge() -> Option<(String, &'static str, u8)> {
    use crate::i18n::tr;
    let force = std::env::var("ISLAND_SHELF_NUDGE").ok();
    if force.is_none() && !remind_on() {
        return None;
    }
    let now = now();
    let items = items();
    let due = |key: &str| force.is_some() || crate::reg::get_string(key).and_then(|v| v.parse::<u64>().ok()).is_none_or(|t| now.saturating_sub(t) >= 20 * 3600);
    let unseen = items.iter().filter(|i| i.unseen_due(now)).count();
    let old = items.iter().filter(|i| i.old(now)).count();
    let want_old = force.as_deref() == Some("old");
    if unseen > 0 && !want_old && due("ShelfNudgeNew") {
        crate::reg::set_string("ShelfNudgeNew", &now.to_string());
        let label = format!("{unseen} {}", tr("files on the shelf not opened yet", "file trong kho chưa xem"));
        return Some((label, tr("Look", "Xem"), FILTER_UNSEEN));
    }
    if old > 0 && due("ShelfNudgeOld") {
        crate::reg::set_string("ShelfNudgeOld", &now.to_string());
        let label = format!("{old} {}", tr("files unused for a month", "file để lâu không dùng"));
        return Some((label, tr("Tidy", "Dọn"), FILTER_OLD));
    }
    None
}

/// The shelf's filter chips: all, a kind (KIND_* + 1), not opened yet, kept long unused.
pub const FILTER_ALL: u8 = 0;
pub const FILTER_UNSEEN: u8 = KINDS + 1;
pub const FILTER_OLD: u8 = KINDS + 2;

pub fn passes(it: &Item, filter: u8, now: u64) -> bool {
    match filter {
        FILTER_ALL => true,
        FILTER_UNSEEN => it.unseen(),
        FILTER_OLD => it.old(now),
        f => it.kind + 1 == f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_and_filters() {
        assert_eq!(kind_of(r"C:\x\song.MP3"), KIND_MUSIC);
        assert_eq!(kind_of(r"C:\x\report.pdf"), KIND_DOC);
        assert_eq!(kind_of(r"C:\x\a.webp"), KIND_IMAGE);
        assert_eq!(kind_of(r"C:\x\clip.mkv"), KIND_VIDEO);
        assert_eq!(kind_of(r"C:\x\setup.exe"), KIND_OTHER);
        let now = 100 * 86400;
        let mut it = Item { id: 1, path: String::new(), name: "a.pdf".into(), size: 1, kind: KIND_DOC, added: now - 3600, used: 0, copying: false };
        assert!(it.unseen() && !it.unseen_due(now) && !it.old(now));
        assert!(passes(&it, FILTER_UNSEEN, now) && passes(&it, KIND_DOC + 1, now) && !passes(&it, KIND_MUSIC + 1, now));
        it.added = now - 40 * 86400;
        assert!(it.unseen_due(now) && it.old(now) && passes(&it, FILTER_OLD, now));
        it.used = now - 86400;
        assert!(!it.unseen() && !it.old(now));
    }

    /// A file dropped on the shelf is copied into its folder, and the list lives on disk.
    #[test]
    fn copies_in_and_remembers() {
        let dir = std::env::temp_dir().join(format!("mig_shelf_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let src = dir.join("src").join("notes.txt");
        std::fs::write(&src, "hello").unwrap();
        unsafe {
            std::env::set_var("ISLAND_SETTINGS", dir.join("settings.ini"));
            std::env::set_var("ISLAND_SHELF_DIR", dir.join("kept"));
        }
        add(src.to_string_lossy().into_owned());
        let t = std::time::Instant::now();
        while items().iter().any(|i| i.copying) && t.elapsed().as_secs() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let it = items().into_iter().find(|i| i.name == "notes.txt").expect("on the shelf");
        let kept = dir.join("kept").join("notes.txt");
        assert_eq!(std::path::Path::new(&it.path), kept);
        assert_eq!(std::fs::read_to_string(&kept).unwrap(), "hello");
        assert!(std::fs::read_to_string(dir.join("shelf.tsv")).unwrap().contains("notes.txt"));
        // the same file again: no second copy
        add(src.to_string_lossy().into_owned());
        assert_eq!(items().iter().filter(|i| i.name.starts_with("notes")).count(), 1);
        mark_used(it.id);
        assert!(!get(it.id).unwrap().unseen());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
