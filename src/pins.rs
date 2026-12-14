//! Pinned apps on the wide Home page: their paths in the settings file ("HomePins", one a line),
//! the icons read once each on a background thread (the shell's own icon, any size it gives).

use std::sync::{Arc, Mutex};

use crate::events::{self, Event};
use crate::reg;

/// the icon size asked of the shell
const ICON: i32 = 64;
pub const MAX: usize = 8;

/// premultiplied RGBA and its size
pub type Icon = Arc<(u32, u32, Vec<u8>)>;

#[derive(Clone)]
pub struct Pin {
    pub path: String,
    pub name: String,
    pub icon: Option<Icon>,
    tried: bool,
}

struct State {
    pins: Vec<Pin>,
    loaded: bool,
    loading: bool,
}

static STATE: Mutex<State> = Mutex::new(State { pins: Vec::new(), loaded: false, loading: false });

fn defaults() -> Vec<String> {
    let win = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    vec![format!(r"{win}\explorer.exe"), format!(r"{win}\System32\notepad.exe"), format!(r"{win}\System32\Taskmgr.exe")]
}

fn pin(path: String) -> Pin {
    let p = std::path::Path::new(&path);
    let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    // explorer.exe reads better as "Explorer"
    let mut ch = name.chars();
    let name = ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or_default();
    Pin { path, name, icon: None, tried: false }
}

/// The pins, in order. Starts reading the icons not read yet.
pub fn list() -> Vec<Pin> {
    let mut s = STATE.lock().unwrap();
    if !s.loaded {
        s.loaded = true;
        let paths: Vec<String> = match reg::get_string("HomePins") {
            Some(v) => v.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect(),
            None => defaults(),
        };
        s.pins = paths.into_iter().take(MAX).map(pin).collect();
    }
    if !s.loading && s.pins.iter().any(|p| !p.tried) {
        s.loading = true;
        std::thread::spawn(load_icons);
    }
    s.pins.clone()
}

fn save(s: &State) {
    let all: Vec<&str> = s.pins.iter().map(|p| p.path.as_str()).collect();
    reg::set_string("HomePins", &all.join("\n"));
}

pub fn add(path: String) {
    list();
    let mut s = STATE.lock().unwrap();
    if s.pins.len() < MAX && !s.pins.iter().any(|p| p.path.eq_ignore_ascii_case(&path)) {
        s.pins.push(pin(path));
        save(&s);
    }
}

pub fn remove(i: usize) {
    let mut s = STATE.lock().unwrap();
    if i < s.pins.len() {
        s.pins.remove(i);
        save(&s);
    }
}


fn load_icons() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    loop {
        let next = {
            let s = STATE.lock().unwrap();
            s.pins.iter().find(|p| !p.tried).map(|p| p.path.clone())
        };
        let Some(path) = next else { break };
        let icon = read_icon(&path).map(Arc::new);
        let mut s = STATE.lock().unwrap();
        for p in s.pins.iter_mut().filter(|p| p.path == path) {
            p.tried = true;
            p.icon = icon.clone();
        }
        drop(s);
        events::emit(Event::Redraw);
    }
    STATE.lock().unwrap().loading = false;
    unsafe { CoUninitialize() };
}

/// The shell's icon for a file (an app, a shortcut, a folder…) as premultiplied RGBA.
pub(crate) fn read_icon(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC,
    };
    use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY};
    use windows::core::HSTRING;
    unsafe {
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bmp = f.GetImage(SIZE { cx: ICON, cy: ICON }, SIIGBF_ICONONLY).ok()?;
        let mut bm = BITMAP::default();
        GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as _));
        let (w, h) = (bm.bmWidth, bm.bmHeight.abs());
        let mut out = None;
        if w > 0 && h > 0 && w <= 512 && h <= 512 {
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(None);
            let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bmi, DIB_RGB_COLORS);
            ReleaseDC(None, dc);
            if n > 0 {
                // old icons have no alpha at all: then all of it shows
                let no_alpha = px.chunks_exact(4).all(|p| p[3] == 0);
                for p in px.chunks_exact_mut(4) {
                    if no_alpha {
                        p[3] = 255;
                    }
                    let al = p[3];
                    // BGRA → RGBA, kept premultiplied (no channel above its alpha)
                    let (b, g, r) = (p[0].min(al), p[1].min(al), p[2].min(al));
                    p[0] = r;
                    p[1] = g;
                    p[2] = b;
                }
                out = Some((w as u32, h as u32, px));
            }
        }
        let _ = DeleteObject(bmp.into());
        out
    }
}
