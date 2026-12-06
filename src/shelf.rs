//! File shelf: drop files on the island to park them, drag them back out anywhere,
//! or download them on the phone (see remote.rs). Only paths are kept, files are not copied.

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
pub const MAX: usize = 8;

#[derive(Clone, Debug)]
pub struct Item {
    pub id: u32,
    pub path: String,
    pub name: String,
    pub size: u64,
}

static ITEMS: Mutex<Vec<Item>> = Mutex::new(Vec::new());
/// The files of the last drop, for the island to offer converting them if they are images.
static DROPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The files of the last drop onto the island (empties the list).
pub fn take_dropped() -> Vec<String> {
    std::mem::take(&mut *DROPPED.lock().unwrap())
}
static NEXT_ID: AtomicU32 = AtomicU32::new(1);
static DRAGGING_OUT: AtomicBool = AtomicBool::new(false);

pub fn items() -> Vec<Item> {
    ITEMS.lock().unwrap().clone()
}

pub fn get(id: u32) -> Option<Item> {
    ITEMS.lock().unwrap().iter().find(|i| i.id == id).cloned()
}

pub fn remove(id: u32) {
    ITEMS.lock().unwrap().retain(|i| i.id != id);
}

pub fn add(path: String) {
    let meta = std::fs::metadata(&path);
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let name = std::path::Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let mut items = ITEMS.lock().unwrap();
    items.retain(|i| i.path != path);
    items.insert(0, Item { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), path, name, size });
    items.truncate(MAX);
}

pub fn register(hwnd: HWND) {
    unsafe {
        let target: IDropTarget = DropTarget { hwnd: hwnd.0 as isize }.into();
        if let Err(e) = RegisterDragDrop(hwnd, &target) {
            crate::events::log(&format!("shelf: RegisterDragDrop {e:?}"));
        }
    }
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
