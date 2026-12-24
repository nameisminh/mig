//! The Widget tab: the computer's load (CPU, RAM, GPU, network), a countdown to a day, the time
//! in a few cities and a quick note. Any of them can be pinned to the closed island, as a small
//! icon or as a number.
//!
//! The load is read on its own thread, once a second, and only while something shows it (the
//! tab is open or a load item is pinned): otherwise the thread just sleeps.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use crate::draw::{Canvas, Rgb, WHITE};
use crate::i18n::tr;
use crate::reg;

/// What can be pinned, in the order of `Pins`.
pub const CPU: usize = 0;
pub const RAM: usize = 1;
pub const GPU: usize = 2;
pub const NET: usize = 3;
pub const COUNT: usize = 4;
pub const CLOCK: usize = 5;
pub const NOTE: usize = 6;
/// the batteries of connected Bluetooth devices (headphones, mouse...)
pub const BT: usize = 7;
/// the stopwatch, and the glasses of water today (page 2)
pub const WATCH: usize = 8;
pub const WATER: usize = 9;
/// page 3: Claude Code's tokens, Codex's limits, the ping (ai.rs)
pub const CLAUDE: usize = 10;
pub const CODEX: usize = 11;
pub const PING: usize = 12;
/// page 4 (Today): the week, the moon's phase, the computer's battery
pub const WEEK: usize = 13;
pub const MOON: usize = 14;
pub const BATTERY: usize = 15;
pub const ITEMS: usize = 16;

/// More cards, numbered after the items: these only show in the tab, but the lunar date and
/// the love days pin too (see pinnable).
pub const DRIVES: usize = 16;
pub const POWER: usize = 17;
pub const PROGRESS: usize = 18;
pub const IP: usize = 19;
pub const LUNAR: usize = 20;
pub const LOVE: usize = 21;
pub const CARDS: usize = 22;

/// Can this card sit on the closed island?
pub fn pinnable(card: usize) -> bool {
    card < ITEMS || card == LUNAR || card == LOVE
}

/// How an item shows on the closed island: not at all, a small icon, or a number.
pub const OFF: u8 = 0;
pub const ICON: u8 = 1;
pub const NUMBER: u8 = 2;

/// Each item's color (gauges, icons).
pub const COLORS: [Rgb; ITEMS] = [
    [90, 170, 255],  // CPU
    [190, 130, 255], // RAM
    [80, 215, 140],  // GPU
    [255, 170, 70],  // network
    [255, 110, 110], // countdown
    [120, 200, 255], // world clock
    [255, 214, 90],  // note
    [110, 160, 255], // Bluetooth devices
    [255, 200, 80],  // stopwatch
    [80, 190, 255],  // water
    [230, 140, 100], // Claude Code
    [120, 220, 200], // Codex
    [130, 230, 120], // ping
    [255, 120, 160], // week
    [255, 226, 150], // moon
    [110, 220, 120], // battery
];

/// How many past CPU readings the tab draws as a line.
pub const HISTORY: usize = 40;

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Stats {
    /// 0..1
    pub cpu: f32,
    pub ram: f32,
    /// None: the GPU's load can't be read here
    pub gpu: Option<f32>,
    /// used and total memory, bytes
    pub ram_used: u64,
    pub ram_total: u64,
    /// bytes a second, down and up
    pub down: f64,
    pub up: f64,
    /// CPU, oldest first
    pub cpu_hist: Vec<f32>,
    /// the disks' reads and writes together, bytes a second
    pub disk: f64,
    /// RAM, GPU (0..1), disk and network (bytes a second, down + up): oldest first
    pub ram_hist: Vec<f32>,
    pub gpu_hist: Vec<f32>,
    pub disk_hist: Vec<f32>,
    pub net_hist: Vec<f32>,
    /// when this was read, and how long after the one before (s): the charts flow on between
    pub at: Option<Instant>,
    pub every: f32,
    /// the apps running, the busiest first (only while the Performance page shows)
    pub apps: Vec<AppUse>,
}

/// An app running: its program's name, its CPU share (0..1) and memory (bytes), all of its
/// processes together.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct AppUse {
    pub exe: String,
    pub cpu: f32,
    pub mem: u64,
}

static WANT_APPS: AtomicBool = AtomicBool::new(false);

/// The Performance page shows: read the apps too (for the next few seconds).
pub fn want_apps() {
    want(true);
    WANT_APPS.store(true, Ordering::Relaxed);
}

static STATS: Mutex<Option<Stats>> = Mutex::new(None);
/// when something last wanted the load (ms since START), and whether the GPU too
static WANTED: AtomicU64 = AtomicU64::new(0);
static WANT_GPU: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);
static START: Mutex<Option<Instant>> = Mutex::new(None);

fn now_ms() -> u64 {
    let mut s = START.lock().unwrap();
    s.get_or_insert_with(Instant::now).elapsed().as_millis() as u64
}

/// Something on screen shows the load: keep reading it (for the next few seconds).
pub fn want(gpu: bool) {
    WANTED.store(now_ms().max(1), Ordering::Relaxed);
    if gpu {
        WANT_GPU.store(true, Ordering::Relaxed);
    }
    if !STARTED.swap(true, Ordering::Relaxed) {
        std::thread::spawn(sampler);
    }
}

/// The latest reading (None before the first one).
pub fn stats() -> Option<Stats> {
    STATS.lock().unwrap().clone()
}

fn sampler() {
    let mut cpu = Cpu::default();
    let mut net = Net::default();
    let mut gpu: Option<Gpu> = None;
    let mut hist: Vec<f32> = Vec::new();
    let mut hists: [Vec<f32>; 4] = Default::default();
    let mut disk: Option<Disk> = None;
    let mut procs = Procs::default();
    let mut last: Option<Instant> = None;
    loop {
        let idle = now_ms().saturating_sub(WANTED.load(Ordering::Relaxed)) > 4000;
        if idle {
            // nobody looks: forget the GPU query (it costs the most) and wait
            gpu = None;
            disk = None;
            WANT_GPU.store(false, Ordering::Relaxed);
            WANT_APPS.store(false, Ordering::Relaxed);
            procs = Procs::default();
            net = Net::default();
            last = None;
            std::thread::sleep(Duration::from_millis(400));
            continue;
        }
        let c = cpu.read();
        let (used, total) = memory();
        let (down, up) = net.read();
        let g = if WANT_GPU.load(Ordering::Relaxed) {
            if gpu.is_none() {
                gpu = Gpu::open();
            }
            gpu.as_mut().and_then(|g| g.read())
        } else {
            None
        };
        if let Some(c) = c {
            hist.push(c);
            if hist.len() > HISTORY {
                hist.remove(0);
            }
        }
        if disk.is_none() {
            disk = Disk::open();
        }
        let dk = disk.as_mut().and_then(|d| d.read()).unwrap_or(0.0);
        let ram = if total > 0 { used as f32 / total as f32 } else { 0.0 };
        for (h, v) in hists.iter_mut().zip([ram, g.unwrap_or(0.0), dk as f32, (down + up) as f32]) {
            h.push(v);
            if h.len() > HISTORY {
                h.remove(0);
            }
        }
        let apps = if WANT_APPS.load(Ordering::Relaxed) { procs.read() } else { Vec::new() };
        let now = Instant::now();
        let every = last.map_or(1.0, |t| (now - t).as_secs_f32()).clamp(0.5, 4.0);
        last = Some(now);
        let s = Stats {
            at: Some(now),
            every,
            disk: dk,
            ram_hist: hists[0].clone(),
            gpu_hist: hists[1].clone(),
            disk_hist: hists[2].clone(),
            net_hist: hists[3].clone(),
            apps,
            cpu: c.unwrap_or(0.0),
            ram: if total > 0 { used as f32 / total as f32 } else { 0.0 },
            gpu: g,
            ram_used: used,
            ram_total: total,
            down,
            up,
            cpu_hist: hist.clone(),
        };
        *STATS.lock().unwrap() = Some(s);
        crate::events::emit(crate::events::Event::Redraw);
        // (on battery: a third as often)
        std::thread::sleep(Duration::from_millis(if crate::sys::power_saving() { 3000 } else { 1000 }));
    }
}

#[derive(Default)]
struct Cpu {
    last: Option<(u64, u64)>, // (idle, total)
}

impl Cpu {
    fn read(&mut self) -> Option<f32> {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::GetSystemTimes;
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)) }.ok()?;
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        // kernel time includes idle time
        let (idle, total) = (n(i), n(k) + n(u));
        let r = self.last.and_then(|(li, lt)| {
            let dt = total.saturating_sub(lt);
            (dt > 0).then(|| 1.0 - idle.saturating_sub(li) as f32 / dt as f32)
        });
        self.last = Some((idle, total));
        r.map(|v| v.clamp(0.0, 1.0))
    }
}

fn memory() -> (u64, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return (0, 0);
    }
    (m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys)
}

#[derive(Default)]
struct Net {
    last: Option<(u64, u64, Instant)>,
}

impl Net {
    /// Bytes a second down and up, over the real network cards (not loopback or virtual ones).
    fn read(&mut self) -> (f64, f64) {
        use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
        use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
        let mut t: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
        let (mut inb, mut outb) = (0u64, 0u64);
        unsafe {
            if GetIfTable2(&mut t).is_err() || t.is_null() {
                return (0.0, 0.0);
            }
            let n = (*t).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*t).Table.as_ptr(), n);
            for r in rows {
                // bit 0: a hardware interface
                if r.InterfaceAndOperStatusFlags._bitfield & 1 == 1 && r.OperStatus == IfOperStatusUp && r.Type != 24 {
                    inb += r.InOctets;
                    outb += r.OutOctets;
                }
            }
            FreeMibTable(t as *const _);
        }
        let now = Instant::now();
        let r = match self.last {
            Some((li, lo, lt)) => {
                let dt = now.duration_since(lt).as_secs_f64().max(0.001);
                (inb.saturating_sub(li) as f64 / dt, outb.saturating_sub(lo) as f64 / dt)
            }
            None => (0.0, 0.0),
        };
        self.last = Some((inb, outb, now));
        r
    }
}

/// The GPU's 3D load, the way Task Manager reads it (a performance counter per engine).
struct Gpu {
    query: windows::Win32::System::Performance::PDH_HQUERY,
    counter: windows::Win32::System::Performance::PDH_HCOUNTER,
    primed: bool,
}

impl Gpu {
    fn open() -> Option<Gpu> {
        use windows::Win32::System::Performance::*;
        use windows::core::w;
        unsafe {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            let mut c = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(q, w!("\\GPU Engine(*engtype_3D)\\Utilization Percentage"), 0, &mut c) != 0 {
                let _ = PdhCloseQuery(q);
                return None;
            }
            Some(Gpu { query: q, counter: c, primed: false })
        }
    }

    fn read(&mut self) -> Option<f32> {
        use windows::Win32::System::Performance::*;
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            // a rate needs two readings: the first one only primes it
            if !std::mem::replace(&mut self.primed, true) {
                return Some(0.0);
            }
            let (mut size, mut count) = (0u32, 0u32);
            let r = PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
            if r != PDH_MORE_DATA || size == 0 {
                return Some(0.0);
            }
            let mut buf = vec![0u8; size as usize];
            let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            if PdhGetFormattedCounterArrayW(self.counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
                return None;
            }
            let all = std::slice::from_raw_parts(items, count as usize);
            let sum: f64 = all.iter().filter(|i| i.FmtValue.CStatus == 0).map(|i| i.FmtValue.Anonymous.doubleValue).sum();
            Some((sum / 100.0).clamp(0.0, 1.0) as f32)
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
        }
    }
}

/// The disks' reads and writes, bytes a second (a performance counter over all of them).
struct Disk {
    query: windows::Win32::System::Performance::PDH_HQUERY,
    counter: windows::Win32::System::Performance::PDH_HCOUNTER,
}

impl Disk {
    fn open() -> Option<Disk> {
        use windows::Win32::System::Performance::*;
        use windows::core::w;
        unsafe {
            let mut q = PDH_HQUERY::default();
            if PdhOpenQueryW(None, 0, &mut q) != 0 {
                return None;
            }
            let mut c = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(q, w!("\\PhysicalDisk(_Total)\\Disk Bytes/sec"), 0, &mut c) != 0 {
                let _ = PdhCloseQuery(q);
                return None;
            }
            // a rate needs two readings: this one primes it
            let _ = PdhCollectQueryData(q);
            Some(Disk { query: q, counter: c })
        }
    }

    fn read(&mut self) -> Option<f64> {
        use windows::Win32::System::Performance::*;
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut v = PDH_FMT_COUNTERVALUE::default();
            if PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut v) != 0 || v.CStatus != 0 {
                return None;
            }
            Some(v.Anonymous.doubleValue.max(0.0))
        }
    }
}

impl Drop for Disk {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Performance::PdhCloseQuery(self.query);
        }
    }
}

/// The programs with a window of their own: their exe names (lower case). What Task Manager
/// lists under "Apps", without Windows' own shell.
fn window_apps() -> std::collections::HashSet<u32> {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> windows::core::BOOL {
        unsafe {
            let set = &mut *(lp.0 as *mut std::collections::HashSet<u32>);
            let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
            if IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).is_err() && ex & WS_EX_TOOLWINDOW.0 == 0 && GetWindowTextLengthW(h) > 0 {
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                set.insert(pid);
            }
        }
        true.into()
    }
    let mut set = std::collections::HashSet::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut set as *mut _ as isize));
    }
    set
}

/// Programs never listed (Windows itself, and mig).
const NOT_APPS: [&str; 7] = ["explorer.exe", "mig.exe", "applicationframehost.exe", "textinputhost.exe", "shellexperiencehost.exe", "startmenuexperiencehost.exe", "searchhost.exe"];

/// Every process: (pid, exe name lower case).
fn processes() -> Vec<(u32, String)> {
    use windows::Win32::System::Diagnostics::ToolHelp::*;
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = windows::Win32::Foundation::CloseHandle(snap);
    }
    out
}

/// A process's CPU time so far (100 ns) and memory in use (bytes).
fn proc_use(pid: u32) -> Option<(u64, u64)> {
    use windows::Win32::Foundation::{CloseHandle, FILETIME};
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::*;
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut c, mut x, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let t = GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u).is_ok();
        let mut m = PROCESS_MEMORY_COUNTERS { cb: size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        let mem = GetProcessMemoryInfo(h, &mut m, m.cb).is_ok();
        let _ = CloseHandle(h);
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        t.then(|| (n(k) + n(u), if mem { m.WorkingSetSize as u64 } else { 0 }))
    }
}

/// The apps' use between two readings.
#[derive(Default)]
struct Procs {
    /// CPU time per process at the last reading, and when
    last: std::collections::HashMap<u32, u64>,
    at: Option<Instant>,
}

impl Procs {
    fn read(&mut self) -> Vec<AppUse> {
        let now = Instant::now();
        let wall = self.at.map_or(0.0, |t| now.duration_since(t).as_secs_f64());
        self.at = Some(now);
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
        let procs = processes();
        // the apps: the programs that own a window; every process of theirs counts
        let with_window = window_apps();
        let names: std::collections::HashSet<&str> =
            procs.iter().filter(|(pid, name)| with_window.contains(pid) && !NOT_APPS.contains(&name.as_str())).map(|(_, n)| n.as_str()).collect();
        let mut by: std::collections::HashMap<&str, AppUse> = std::collections::HashMap::new();
        let mut last = std::collections::HashMap::new();
        for (pid, name) in &procs {
            if !names.contains(name.as_str()) {
                continue;
            }
            let Some((t, mem)) = proc_use(*pid) else { continue };
            let e = by.entry(name.as_str()).or_insert_with(|| AppUse { exe: name.clone(), ..Default::default() });
            e.mem += mem;
            if wall > 0.0 {
                let dt = t.saturating_sub(self.last.get(pid).copied().unwrap_or(t));
                e.cpu += (dt as f64 / 1e7 / wall / cores) as f32;
            }
            last.insert(*pid, t);
        }
        self.last = last;
        let mut v: Vec<AppUse> = by.into_values().collect();
        v.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem)));
        v
    }
}

/// End an app (the × on the Performance page): its windows are asked to close first (it may
/// save), and what is still running a few seconds later is ended.
pub fn end_app(exe: &str) {
    let exe = exe.to_lowercase();
    if NOT_APPS.contains(&exe.as_str()) {
        return;
    }
    std::thread::spawn(move || {
        use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
        use windows::Win32::System::Threading::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let me = std::process::id();
        let pids: Vec<u32> = processes().into_iter().filter(|(p, n)| *n == exe && *p != me).map(|(p, _)| p).collect();
        unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> windows::core::BOOL {
            unsafe {
                let pids = &*(lp.0 as *const Vec<u32>);
                let mut pid = 0;
                GetWindowThreadProcessId(h, Some(&mut pid));
                if pids.contains(&pid) && IsWindowVisible(h).as_bool() {
                    let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
            true.into()
        }
        unsafe {
            let _ = EnumWindows(Some(each), LPARAM(&pids as *const _ as isize));
        }
        std::thread::sleep(Duration::from_secs(3));
        for (pid, name) in processes() {
            if name == exe && pid != me {
                unsafe {
                    if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                        let _ = TerminateProcess(h, 1);
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
    });
}

// ---------------------------------------------------------------- world clock

/// The cities to pick from: (English, Vietnamese, short code, Windows time zone).
pub const CITIES: &[(&str, &str, &str, &str)] = &[
    ("Hanoi", "Hà Nội", "HN", "SE Asia Standard Time"),
    ("Tokyo", "Tokyo", "TYO", "Tokyo Standard Time"),
    ("Seoul", "Seoul", "SEL", "Korea Standard Time"),
    ("Beijing", "Bắc Kinh", "BJS", "China Standard Time"),
    ("Singapore", "Singapore", "SIN", "Singapore Standard Time"),
    ("Delhi", "New Delhi", "DEL", "India Standard Time"),
    ("Dubai", "Dubai", "DXB", "Arabian Standard Time"),
    ("Moscow", "Moskva", "MOW", "Russian Standard Time"),
    ("Berlin", "Berlin", "BER", "W. Europe Standard Time"),
    ("Paris", "Paris", "PAR", "Romance Standard Time"),
    ("London", "London", "LON", "GMT Standard Time"),
    ("New York", "New York", "NYC", "Eastern Standard Time"),
    ("Los Angeles", "Los Angeles", "LA", "Pacific Standard Time"),
    ("Sydney", "Sydney", "SYD", "AUS Eastern Standard Time"),
];

/// How many cities the card shows.
pub const CLOCKS: usize = 3;

pub fn city_name(i: usize) -> &'static str {
    let c = CITIES[i.min(CITIES.len() - 1)];
    tr(c.0, c.1)
}

pub fn city_code(i: usize) -> &'static str {
    CITIES[i.min(CITIES.len() - 1)].2
}

/// The time in a city now: (hour, minute, days ahead of here: -1, 0 or 1).
pub fn city_time(i: usize) -> Option<(u16, u16, i32)> {
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    use windows::Win32::System::Time::{DYNAMIC_TIME_ZONE_INFORMATION, EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx};
    static ZONES: Mutex<Vec<(&str, Option<DYNAMIC_TIME_ZONE_INFORMATION>)>> = Mutex::new(Vec::new());
    let key = CITIES[i.min(CITIES.len() - 1)].3;
    let mut zones = ZONES.lock().unwrap();
    let Some(known) = zones.iter().find(|z| z.0 == key).map(|z| z.1) else {
        // Windows takes ~15 ms to go through its zones: not while the page slides in
        zones.push((key, None));
        std::thread::spawn(move || {
            let want: Vec<u16> = key.encode_utf16().collect();
            let found = (0..400u32).map_while(|n| {
                let mut d = DYNAMIC_TIME_ZONE_INFORMATION::default();
                (unsafe { EnumDynamicTimeZoneInformation(n, &mut d) } == 0).then_some(d)
            }).find(|d| {
                let len = d.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(0);
                d.TimeZoneKeyName[..len] == want[..]
            });
            if let Some(z) = ZONES.lock().unwrap().iter_mut().find(|z| z.0 == key) {
                z.1 = found;
            }
            crate::events::emit(crate::events::Event::Redraw);
        });
        return None;
    };
    drop(zones);
    let zone = known?;
    let (utc, here) = unsafe { (GetSystemTime(), GetLocalTime()) };
    let mut t = SYSTEMTIME::default();
    unsafe { SystemTimeToTzSpecificLocalTimeEx(Some(&zone), &utc, &mut t) }.ok()?;
    let day = |s: &SYSTEMTIME| days_from_civil(s.wYear as i32, s.wMonth as u32, s.wDay as u32);
    Some((t.wHour, t.wMinute, (day(&t) - day(&here)).clamp(-1, 1) as i32))
}

// ---------------------------------------------------------------- countdown

/// Days since 1970-01-01 (proleptic Gregorian).
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// "25/01/2027" (or with - or .) as (year, month, day), if it is a real date.
pub fn parse_date(s: &str) -> Option<(i32, u32, u32)> {
    let p: Vec<&str> = s.trim().split(['/', '-', '.']).collect();
    let [d, m, y] = p[..] else { return None };
    let (d, m): (u32, u32) = (d.trim().parse().ok()?, m.trim().parse().ok()?);
    let mut y: i32 = y.trim().parse().ok()?;
    if y < 100 {
        y += 2000;
    }
    let dim = [31, if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    ((1..=12).contains(&m) && d >= 1 && d <= dim[m as usize - 1] && (1900..=2200).contains(&y)).then_some((y, m, d))
}

pub fn date_text((y, m, d): (i32, u32, u32)) -> String {
    format!("{d:02}/{m:02}/{y}")
}

/// The countdown: its name and day. A new one counts to next New Year.
pub fn countdown(today: (u16, u16, u16)) -> (String, (i32, u32, u32)) {
    let name = reg::get_string("CountName").filter(|s| !s.trim().is_empty()).unwrap_or_else(|| tr("New Year", "Năm mới").to_string());
    let date = reg::get_string("CountDate").and_then(|s| parse_date(&s)).unwrap_or((today.0 as i32 + 1, 1, 1));
    (name, date)
}

/// Days from `today` to the date (negative: it has passed).
pub fn days_left(today: (u16, u16, u16), (y, m, d): (i32, u32, u32)) -> i64 {
    days_from_civil(y, m, d) - days_from_civil(today.0 as i32, today.1 as u32, today.2 as u32)
}

/// "52 days", "Today", "3 days ago".
pub fn days_text(n: i64, short: bool) -> String {
    match n {
        0 => tr("Today", "Hôm nay").to_string(),
        n if n > 0 && short => format!("{n}{}", tr("d", " ngày")),
        n if n > 0 => format!("{n} {}", if n == 1 { tr("day", "ngày") } else { tr("days", "ngày") }),
        n => format!("{} {}", -n, tr("days ago", "ngày trước")),
    }
}

// ---------------------------------------------------------------- saved choices

/// How each item shows on the closed island (OFF / ICON / NUMBER), saved as "0102000".
pub fn load_pins() -> [u8; CARDS] {
    let mut p = [OFF; CARDS];
    if let Some(s) = reg::get_string("WidgetPins") {
        for (i, ch) in s.chars().take(CARDS).enumerate() {
            p[i] = if pinnable(i) { ch.to_digit(10).map_or(OFF, |d| (d as u8).min(NUMBER)) } else { OFF };
        }
    }
    p
}

pub fn save_pins(p: &[u8; CARDS]) {
    let s: String = p.iter().map(|v| char::from(b'0' + v)).collect();
    reg::set_string("WidgetPins", &s);
}

/// The world clock's cities (indexes into CITIES): Tokyo, London, New York at first.
pub fn load_cities() -> [usize; CLOCKS] {
    let mut c = [1, 10, 11];
    if let Some(s) = reg::get_string("WidgetCities") {
        for (i, v) in s.split(',').take(CLOCKS).enumerate() {
            if let Ok(n) = v.trim().parse::<usize>() {
                c[i] = n.min(CITIES.len() - 1);
            }
        }
    }
    c
}

pub fn save_cities(c: &[usize; CLOCKS]) {
    let s: Vec<String> = c.iter().map(|v| v.to_string()).collect();
    reg::set_string("WidgetCities", &s.join(","));
}

pub fn load_note() -> String {
    reg::get_string("WidgetNote").unwrap_or_default().replace("\\n", "\n")
}

pub fn save_note(s: &str) {
    reg::set_string("WidgetNote", s.trim());
}

// ---------------------------------------------------------------- page 2: small tools

/// The stopwatch: time counted before the last start, and when it was started (None: stopped).
static WATCH_STATE: Mutex<(Duration, Option<Instant>)> = Mutex::new((Duration::ZERO, None));

/// The stopwatch's time and whether it runs.
pub fn watch() -> (Duration, bool) {
    let s = WATCH_STATE.lock().unwrap();
    (s.0 + s.1.map_or(Duration::ZERO, |t| t.elapsed()), s.1.is_some())
}

/// Start the stopwatch, or pause it.
pub fn watch_toggle() {
    let mut s = WATCH_STATE.lock().unwrap();
    match s.1.take() {
        Some(t) => s.0 += t.elapsed(),
        None => s.1 = Some(Instant::now()),
    }
}

pub fn watch_reset() {
    *WATCH_STATE.lock().unwrap() = (Duration::ZERO, None);
}

/// "1:02:03" or "02:03".
pub fn watch_text(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

/// Something on this page moves all the time: charts, a second hand, water, a running stopwatch.
pub fn moves(page: u8, (y, m, d, _): (u16, u16, u16, u16)) -> bool {
    let shows = |card: usize| hidden() & (1 << card) == 0;
    match page {
        PERF_PAGE => true,
        TIME_PAGE => shows(CLOCK),
        TOOLS_PAGE => (shows(WATER) && water((y, m, d)) > 0) || (shows(WATCH) && watch().1),
        _ => false,
    }
}

/// How many glasses of water a day aims for: the choices, and the one picked (8 at first).
pub const WATER_GOALS: [u8; 6] = [4, 6, 8, 10, 12, 15];
/// The most glasses a goal can be typed as.
pub const WATER_MAX: u8 = 40;
pub fn water_goal() -> u8 {
    reg::get_string("WaterGoal").and_then(|s| s.parse().ok()).filter(|n| (1..=WATER_MAX).contains(n)).unwrap_or(8)
}

// ---------------------------------------------------------------- the tab's own settings

/// Page 2's tools, in the order they fill its grid.
pub const TOOL_CARDS: [usize; 6] = [WATCH, WATER, DRIVES, POWER, PROGRESS, IP];
/// The pages, in order, and the cards on each.
pub const PAGE_NAMES: [(&str, &str); 8] = [("Performance", "Hiệu năng"), ("Time and notes", "Thời gian và ghi chú"), ("Handy tools", "Tiện ích"), ("AI & network", "AI & mạng"), ("Week & battery", "Tuần và pin"), ("Screen time", "Thời gian dùng"), ("Sun", "Mặt trời"), ("Love & single days", "Ngày yêu, độc thân")];
pub const PAGES: [&[usize]; 8] = [&[CPU, RAM, GPU, NET], &[COUNT, CLOCK, NOTE, BT], &TOOL_CARDS, &[CLAUDE, CODEX, PING, LUNAR], &[WEEK, MOON, BATTERY], &[], &[], &[LOVE]];
/// the days together or single (love.rs)
pub const LOVE_PAGE: u8 = 7;
/// the sun's path today: a page of its own, always on (it has no cards)
pub const SUN_PAGE: u8 = 6;
/// how the computer was used: today, 7 or 30 days (usage.rs)
pub const USAGE_PAGE: u8 = 5;
/// the pages by number: the computer'"'"'s load and its apps, the countdown / clocks / note,
/// the handy tools, AI and network, today
pub const PERF_PAGE: u8 = 0;
pub const TIME_PAGE: u8 = 1;
pub const TOOLS_PAGE: u8 = 2;
pub const AI_PAGE: u8 = 3;
pub const TODAY_PAGE: u8 = 4;

/// A card's name, icon and color (the settings window's gallery).
pub fn card_name(id: usize) -> &'static str {
    const N: [(&str, &str); CARDS] = [
        ("CPU", "CPU"),
        ("RAM", "RAM"),
        ("GPU", "GPU"),
        ("Network", "Mạng"),
        ("Countdown", "Đếm ngược"),
        ("World clock", "Giờ thế giới"),
        ("Note", "Ghi chú"),
        ("Devices", "Thiết bị"),
        ("Stopwatch", "Bấm giờ"),
        ("Water", "Uống nước"),
        ("Claude Code", "Claude Code"),
        ("Codex", "Codex"),
        ("Ping", "Ping"),
        ("This week", "Tuần này"),
        ("Moon", "Mặt trăng"),
        ("Battery", "Pin"),
        ("Drives", "Ổ đĩa"),
        ("Power", "Nguồn"),
        ("Progress", "Tiến độ"),
        ("Local address", "Địa chỉ IP"),
        ("Lunar calendar", "Âm lịch"),
        ("Love days", "Ngày yêu"),
    ];
    let (en, vi) = N[id.min(CARDS - 1)];
    tr(en, vi)
}
pub fn card_icon(id: usize) -> char {
    const I: [char; CARDS] = [IC_CPU, IC_RAM, IC_GPU, IC_NET, IC_CAL, IC_GLOBE, IC_NOTE, IC_BT, IC_WATCH, IC_WATER, IC_AI, IC_CODE, IC_PING, IC_WEEK, IC_MOON, IC_BATT, IC_DISK, IC_POWER, IC_PROGRESS, IC_IP, IC_MOON, crate::love::IC_HEART];
    I[id.min(CARDS - 1)]
}
pub fn card_color(id: usize) -> Rgb {
    match id {
        i if i < ITEMS => COLORS[i],
        DRIVES => [150, 170, 255],
        POWER => [255, 170, 90],
        PROGRESS => [120, 220, 170],
        IP => [140, 200, 255],
        LOVE => crate::love::COLOR,
        _ => [255, 205, 110],
    }
}

/// A saved bit set, read once and kept (it is asked every frame).
struct Bits {
    key: &'static str,
    v: AtomicU64,
}
const UNREAD: u64 = u64::MAX;
impl Bits {
    const fn new(key: &'static str) -> Self {
        Self { key, v: AtomicU64::new(UNREAD) }
    }
    fn get(&self, first: impl FnOnce() -> u32) -> u32 {
        let v = self.v.load(Ordering::Relaxed);
        if v != UNREAD {
            return v as u32;
        }
        let v = reg::get_string(self.key).and_then(|s| s.parse().ok()).unwrap_or_else(first);
        self.v.store(v as u64, Ordering::Relaxed);
        v
    }
    fn flip(&self, bit: usize, first: impl FnOnce() -> u32) {
        let v = self.get(first) ^ (1 << bit);
        self.v.store(v as u64, Ordering::Relaxed);
        reg::set_string(self.key, &v.to_string());
    }
}
static HIDDEN: Bits = Bits::new("WidgetHidden");
static LEFT: Bits = Bits::new("WidgetLeft");

/// The cards hidden from the tab (bit per card). The first time, from the older page and tool
/// switches.
pub fn hidden() -> u32 {
    HIDDEN.get(|| {
        let old = |k: &str| reg::get_string(k).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
        let (pages, tools) = (old("WidgetPagesOff"), old("WidgetToolsOff"));
        let mut h = 0;
        // (the pages as they were then: the computer and time on one, the tools, AI)
        const OLD: [&[usize]; 3] = [&[CPU, RAM, GPU, NET, COUNT, CLOCK, NOTE, BT], &TOOL_CARDS, &[CLAUDE, CODEX, PING, LUNAR]];
        for (p, cards) in OLD.iter().enumerate() {
            if pages & (1 << p) != 0 {
                cards.iter().for_each(|c| h |= 1 << c);
            }
        }
        for (t, c) in TOOL_CARDS.iter().enumerate() {
            if tools & (1 << t) != 0 {
                h |= 1 << c;
            }
        }
        h
    })
}
pub fn shown(card: usize) -> bool {
    hidden() & (1 << card) == 0
}
pub fn toggle_shown(card: usize) {
    HIDDEN.flip(card, hidden);
}
/// Pinned items on the left of the island (bit per item); the rest sit on the right.
pub fn left() -> u32 {
    LEFT.get(|| 0)
}
pub fn set_left(item: usize, on_left: bool) {
    if (left() & (1 << item) != 0) != on_left {
        LEFT.flip(item, left);
    }
}
/// The pages with a card that shows, in order (the first page when none has).
pub fn pages_on() -> Vec<u8> {
    let on: Vec<u8> = order().into_iter().filter(|p| *p == SUN_PAGE || *p == USAGE_PAGE || PAGES[*p as usize].iter().any(|c| shown(*c))).collect();
    if on.is_empty() { vec![0] } else { on }
}
/// The next page that is on, going forward or back from `page` (or `page` itself).
pub fn next_page(page: u8, forward: bool) -> u8 {
    let on = pages_on();
    let Some(i) = on.iter().position(|p| *p == page) else { return shown_page(page) };
    let j = if forward { i + 1 } else { i.wrapping_sub(1) };
    on.get(j).copied().unwrap_or(page)
}
/// `page` if it is on, else the first page that is.
pub fn shown_page(page: u8) -> u8 {
    let on = pages_on();
    if on.contains(&page) { page } else { on.first().copied().unwrap_or(0) }
}

/// Glasses of water today (saved as "2026-12-08:3"; a new day starts at 0).
pub fn water(today: (u16, u16, u16)) -> u8 {
    let key = format!("{:04}-{:02}-{:02}", today.0, today.1, today.2);
    reg::get_string("Water").and_then(|s| s.strip_prefix(&format!("{key}:")).and_then(|n| n.parse().ok())).unwrap_or(0)
}

pub fn water_add(today: (u16, u16, u16), more: bool) {
    let n = water(today);
    let n = if more { n.saturating_add(1).min(30) } else { n.saturating_sub(1) };
    reg::set_string("Water", &format!("{:04}-{:02}-{:02}:{n}", today.0, today.1, today.2));
}

/// The fixed drives: (letter, free bytes, total bytes), read at most every 15 seconds.
pub fn drives() -> Vec<(char, u64, u64)> {
    use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
    use windows::core::HSTRING;
    static CACHE: Mutex<Option<(Instant, Vec<(char, u64, u64)>)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = c.as_ref() {
        if t.elapsed() < Duration::from_secs(15) {
            return v.clone();
        }
    }
    let mask = unsafe { GetLogicalDrives() };
    let mut v = Vec::new();
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root = HSTRING::from(format!("{letter}:\\"));
        // 3: a fixed disk (not a USB stick, CD or network drive)
        if unsafe { GetDriveTypeW(&root) } != 3 {
            continue;
        }
        let (mut free, mut total) = (0u64, 0u64);
        if unsafe { GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None) }.is_ok() && total > 0 {
            v.push((letter, free, total));
        }
        if v.len() == 3 {
            break;
        }
    }
    *c = Some((Instant::now(), v.clone()));
    v
}

/// How long Windows has been running.
pub fn uptime() -> Duration {
    Duration::from_millis(unsafe { windows::Win32::System::SystemInformation::GetTickCount64() })
}

/// "3 h 12 min" / "2 days 4 h".
pub fn span_text(d: Duration) -> String {
    let m = d.as_secs() / 60;
    let (days, h, m) = (m / 1440, m / 60 % 24, m % 60);
    if days > 0 {
        format!("{days} {} {h} {}", tr("d", "ngày"), tr("h", "giờ"))
    } else {
        format!("{h} {} {m} {}", tr("h", "giờ"), tr("min", "phút"))
    }
}

/// This computer's address on the local network (what the phone would reach), checked at most
/// every 30 seconds. Asking the system which way it would go to a public address sends nothing.
pub fn local_ip() -> Option<String> {
    static CACHE: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);
    let mut c = CACHE.lock().unwrap();
    if let Some((t, v)) = c.as_ref() {
        if t.elapsed() < Duration::from_secs(30) {
            return v.clone();
        }
    }
    let ip = std::net::UdpSocket::bind("0.0.0.0:0").ok().and_then(|s| {
        s.connect("8.8.8.8:80").ok()?;
        s.local_addr().ok().map(|a| a.ip().to_string())
    });
    *c = Some((Instant::now(), ip.clone()));
    ip
}

/// How far through the day and the year we are (0..1).
pub fn progress(today: (u16, u16, u16), hour: u16, minute: u16) -> (f32, f32) {
    let day = (hour as f32 * 60.0 + minute as f32) / 1440.0;
    let y = today.0 as i32;
    let start = days_from_civil(y, 1, 1);
    let len = (days_from_civil(y + 1, 1, 1) - start) as f32;
    let year = ((days_from_civil(y, today.1 as u32, today.2 as u32) - start) as f32 + day) / len;
    (day.clamp(0.0, 1.0), year.clamp(0.0, 1.0))
}

// ---------------------------------------------------------------- the closed island

/// One pinned item as the closed island draws it.
#[derive(Clone, Debug, PartialEq)]
pub enum Pin {
    /// a ring filled to `k` (0..1) in the item's color
    Gauge(Rgb, f32),
    /// an icon in a color
    Glyph(char, Rgb),
    /// a tiny clock face showing h:m
    Face(Rgb, u16, u16),
    /// like the taskbar's corner: a thin white icon and a value beside it ("🎧 30%");
    /// the value turns `Rgb` (e.g. red for a weak battery)
    Text(char, String, Rgb),
    /// the moon at this point of its month (0 new, 0.5 full)
    Moon(f32),
}

/// Bytes a second as a short speed: "820K", "1.4M".
pub fn speed(b: f64) -> String {
    if b >= 1e6 {
        format!("{:.1}M", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0}K", b / 1e3)
    } else {
        format!("{:.0}B", b)
    }
}

pub const IC_CPU: char = '\u{E950}';
pub const IC_RAM: char = '\u{E964}';
pub const IC_GPU: char = '\u{E7F4}';
pub const IC_NET: char = '\u{E968}';
pub const IC_DOWN: char = '\u{E896}';
pub const IC_CAL: char = '\u{E787}';
pub const IC_NOTE: char = '\u{E70B}';
pub const IC_GLOBE: char = '\u{E774}';
pub const IC_BT: char = '\u{E702}';
pub const IC_WATCH: char = '\u{E916}';
pub const IC_WATER: char = '\u{EB42}';
pub const IC_DISK: char = '\u{EDA2}';
pub const IC_POWER: char = '\u{E83F}';
pub const IC_IP: char = '\u{E839}';
pub const IC_PROGRESS: char = '\u{E9D2}';
pub const IC_AI: char = '\u{E99A}';
pub const IC_CODE: char = '\u{E943}';
pub const IC_PING: char = '\u{E701}';
pub const IC_MOON: char = '\u{E708}';
pub const IC_WEEK: char = '\u{E8BF}';
pub const IC_BATT: char = '\u{EBA7}';

/// A battery glyph for the level (Segoe's ten steps), the charging one while plugged in.
pub fn battery_icon(p: u8, charging: bool) -> char {
    char::from_u32(if charging { 0xEBAB } else { 0xEBA0 } + (p.min(100) as u32 + 5) / 10).unwrap_or(IC_BATT)
}

// ---------------------------------------------------------------- the week and the moon

/// The ISO week number of a day (weeks start on Monday; week 1 holds the year's first Thursday).
pub fn iso_week((y, m, d): (u16, u16, u16)) -> u32 {
    let day = days_from_civil(y as i32, m as u32, d as u32);
    let monday0 = (day + 3).rem_euclid(7); // 1970-01-01 was a Thursday
    let thursday = day - monday0 + 3;
    let jan1 = |y: i32| days_from_civil(y, 1, 1);
    let yt = if thursday < jan1(y as i32) {
        y as i32 - 1
    } else if thursday >= jan1(y as i32 + 1) {
        y as i32 + 1
    } else {
        y as i32
    };
    ((thursday - jan1(yt)) / 7 + 1) as u32
}

/// The moon on a day: how far through its month it is (0 new, 0.5 full) and how much of it is
/// lit (0..1). From the mean synodic month and the new moon of 2000-01-06 18:14 UTC: within a
/// day or so, plenty for a picture.
pub fn moon((y, m, d): (u16, u16, u16), hour: f32) -> (f32, f32) {
    const MONTH: f64 = 29.530_588_853;
    let days = (days_from_civil(y as i32, m as u32, d as u32) - days_from_civil(2000, 1, 6)) as f64 + (hour as f64 - 18.23) / 24.0;
    let p = (days.rem_euclid(MONTH) / MONTH) as f32;
    (p, (1.0 - (p * std::f32::consts::TAU).cos()) / 2.0)
}

/// The phase's name.
pub fn moon_name(p: f32) -> &'static str {
    const N: [(&str, &str); 8] = [
        ("New moon", "Trăng non"),
        ("Waxing crescent", "Trăng lưỡi liềm đầu"),
        ("First quarter", "Bán nguyệt đầu"),
        ("Waxing gibbous", "Trăng khuyết đầu"),
        ("Full moon", "Trăng tròn"),
        ("Waning gibbous", "Trăng khuyết cuối"),
        ("Last quarter", "Bán nguyệt cuối"),
        ("Waning crescent", "Trăng lưỡi liềm cuối"),
    ];
    let (en, vi) = N[((p * 8.0 + 0.5) as usize) % 8];
    tr(en, vi)
}

/// "We 9/12" / "T4 9/12": the weekday and the date.
pub fn day_short((_, m, d, wd): (u16, u16, u16, u16)) -> String {
    const VI: [&str; 7] = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"];
    const EN: [&str; 7] = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
    let w = wd as usize % 7;
    format!("{} {d}/{m}", tr(EN[w], VI[w]))
}

/// The icon for a Bluetooth device, guessed from its name: headphones, a mouse, a keyboard, a
/// game controller, or the Bluetooth mark.
pub fn device_icon(name: &str) -> char {
    let n = name.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| n.contains(w));
    if has(&["bud", "pod", "head", "phone", "wh-", "wf-", "ear", "tai nghe", "jbl", "beats", "soundcore", "freebuds"]) {
        '\u{E7F6}'
    } else if has(&["mouse", "mx ", "chuột", "g304", "g502", "viper", "pebble"]) {
        '\u{E962}'
    } else if has(&["keyboard", "keys", "bàn phím", "k380", "k780"]) {
        '\u{E765}'
    } else if has(&["controller", "xbox", "gamepad", "dualsense", "pro con"]) {
        '\u{E7FC}'
    } else {
        IC_BT
    }
}

/// A battery percent's color: red when weak, else plain.
fn level_col(p: u8) -> Rgb {
    if p <= 20 { [255, 90, 80] } else { WHITE }
}

/// A ping's color: green when quick, amber when slow, red when laggy.
pub fn ping_col(ms: u32) -> Rgb {
    match ms {
        0..=60 => [130, 230, 120],
        61..=120 => [255, 200, 80],
        _ => [255, 90, 80],
    }
}

/// A pinned item: how it looks, and what it says in full when the cursor rests on it.
pub type Pinned = (Pin, String);

/// What the closed island shows for the pinned items, left to right.
/// The left ones come first; the count of them is returned with the list.
pub fn pins(p: &[u8; CARDS], ymd: (u16, u16, u16, u16), hour: f32, bat: Option<(u8, bool)>, cities: &[usize; CLOCKS], note: &str) -> (Vec<Pinned>, usize) {
    let today = (ymd.0, ymd.1, ymd.2);
    let s = stats();
    let ai = crate::ai::usage();
    let lefts = left();
    let mut sides: Vec<(bool, Pinned)> = Vec::new();
    for (i, mode) in p.iter().enumerate() {
        if *mode == OFF {
            continue;
        }
        let on_left = lefts & (1 << i) != 0;
        let mut out = Vec::new();
        let col = card_color(i);
        let num = *mode == NUMBER;
        let pct = |v: f32| format!("{:.0}%", v * 100.0);
        let pin = match i {
            CPU | RAM | GPU => {
                let v = match i {
                    CPU => s.as_ref().map(|s| s.cpu),
                    RAM => s.as_ref().map(|s| s.ram),
                    _ => s.as_ref().and_then(|s| s.gpu),
                };
                let name = ["CPU", "RAM", "GPU"][i];
                let mut tip = format!("{name} · {}", v.map_or("–".into(), pct));
                if let (RAM, Some(s)) = (i, s.as_ref()) {
                    tip += &format!(" · {:.1}/{:.0} GB", s.ram_used as f64 / 1e9, s.ram_total as f64 / 1e9);
                }
                let pin = if num { Pin::Text([IC_CPU, IC_RAM, IC_GPU][i], v.map_or("–".into(), pct), WHITE) } else { Pin::Gauge(col, v.unwrap_or(0.0)) };
                (pin, tip)
            }
            NET => {
                let (down, up) = s.as_ref().map_or((0.0, 0.0), |s| (s.down, s.up));
                let tip = format!("{} · ↓ {}/s  ↑ {}/s", tr("Network", "Mạng"), speed(down), speed(up));
                (if num { Pin::Text(IC_DOWN, speed(down), WHITE) } else { Pin::Glyph(IC_NET, col) }, tip)
            }
            COUNT => {
                if today.0 == 0 {
                    continue;
                }
                let (name, date) = countdown(today);
                let n = days_left(today, date);
                let tip = format!("{name} · {}", days_text(n, false));
                (if num { Pin::Text(IC_CAL, days_text(n, true), WHITE) } else { Pin::Glyph(IC_CAL, col) }, tip)
            }
            CLOCK => {
                let Some((h, m, _)) = city_time(cities[0]) else { continue };
                let tip = format!("{} · {h:02}:{m:02}", city_name(cities[0]));
                (if num { Pin::Text(IC_GLOBE, format!("{} {h:02}:{m:02}", city_code(cities[0])), WHITE) } else { Pin::Face(col, h, m) }, tip)
            }
            NOTE => {
                let first = note.lines().next().unwrap_or("").trim();
                if first.is_empty() {
                    continue;
                }
                let short = if first.chars().count() > 14 { format!("{}…", first.chars().take(13).collect::<String>().trim_end()) } else { first.to_string() };
                (if num { Pin::Text(IC_NOTE, short, WHITE) } else { Pin::Glyph(IC_NOTE, col) }, first.to_string())
            }
            WATCH => {
                // only while it counts (or holds a paused time)
                let (d, running) = watch();
                if d.is_zero() {
                    continue;
                }
                let tcol = if running { WHITE } else { [170, 170, 170] };
                let tip = format!("{} · {}{}", tr("Stopwatch", "Bấm giờ"), watch_text(d), if running { "" } else { tr(" (paused)", " (dừng)") });
                (if num { Pin::Text(IC_WATCH, watch_text(d), tcol) } else { Pin::Glyph(IC_WATCH, if running { col } else { [150, 150, 150] }) }, tip)
            }
            WATER => {
                if today.0 == 0 {
                    continue;
                }
                let n = water(today);
                let goal = water_goal();
                let tip = format!("{} · {n}/{goal} {}", tr("Water", "Uống nước"), tr("glasses", "cốc"));
                (if num { Pin::Text(IC_WATER, format!("{n}/{goal}"), if n >= goal { [80, 215, 140] } else { WHITE }) } else { Pin::Gauge(col, n as f32 / goal as f32) }, tip)
            }
            CLAUDE => {
                let Some(c) = ai.as_ref().map(|u| &u.claude).filter(|c| c.found) else { continue };
                let off = crate::ai::local_offset();
                let tip = match c.block_end {
                    Some(end) => format!(
                        "Claude Code · {} {} · {} {}",
                        crate::ai::tokens_text(c.block),
                        tr("tokens in this 5 h", "token trong 5 giờ này"),
                        tr("resets", "đặt lại lúc"),
                        crate::ai::clock_text(end, off)
                    ),
                    None => format!("Claude Code · {} {}", crate::ai::tokens_text(c.today), tr("tokens today", "token hôm nay")),
                };
                let v = crate::ai::tokens_text(if c.block_end.is_some() { c.block } else { c.today });
                (if num { Pin::Text(IC_AI, v, WHITE) } else { Pin::Glyph(IC_AI, if c.block_end.is_some() { col } else { [150, 150, 150] }) }, tip)
            }
            CODEX => {
                let Some(x) = ai.as_ref().map(|u| &u.codex).filter(|x| x.five.is_some() || x.week.is_some()) else { continue };
                let five = x.five.map_or(0.0, |w| w.used);
                let week = x.week.map_or(0.0, |w| w.used);
                let tip = format!("Codex · {} {five:.0}% · {} {week:.0}%", tr("5 h", "5 giờ"), tr("week", "tuần"));
                let c = if five >= 90.0 { [255, 90, 80] } else { WHITE };
                (if num { Pin::Text(IC_CODE, format!("{five:.0}%"), c) } else { Pin::Gauge(col, five / 100.0) }, tip)
            }
            WEEK => {
                if today.0 == 0 {
                    continue;
                }
                let tip = format!("{} {} · {}", tr("Week", "Tuần"), iso_week(today), day_short(ymd));
                (if num { Pin::Text(IC_WEEK, day_short(ymd), WHITE) } else { Pin::Glyph(IC_WEEK, col) }, tip)
            }
            MOON => {
                if today.0 == 0 {
                    continue;
                }
                let (ph, lit) = moon(today, hour);
                let tip = format!("{} · {} {:.0}%", moon_name(ph), tr("lit", "sáng"), lit * 100.0);
                (if num { Pin::Text(IC_MOON, format!("{:.0}%", lit * 100.0), WHITE) } else { Pin::Moon(ph) }, tip)
            }
            BATTERY => {
                let Some((level, charging)) = bat else { continue };
                let tip = format!("{} · {level}%{}", tr("Battery", "Pin"), if charging { tr(" · charging", " · đang sạc") } else { "" });
                let c = if charging { col } else if level <= 20 { [255, 90, 80] } else { WHITE };
                (if num { Pin::Text(battery_icon(level, charging), format!("{level}%"), level_col(level)) } else { Pin::Gauge(c, level as f32 / 100.0) }, tip)
            }
            LUNAR => {
                let Some(((d, m, yy, leap), full, new)) = crate::lunar::today(today) else { continue };
                let leap = if leap { tr(" (leap)", " nhuận") } else { "" };
                let when = |n: i64| if n == 0 { tr("today", "hôm nay").to_string() } else { format!("{} {n} {}", tr("in", "còn"), tr("d", "ngày")) };
                let tip = format!(
                    "{} · {d}/{m}{leap} · {} {} · {} {}",
                    tr("Lunar", "Âm lịch"),
                    tr("year", "năm"),
                    crate::lunar::year_name(yy),
                    tr("full moon", "Rằm"),
                    when(full)
                );
                let _ = new;
                (if num { Pin::Text(IC_MOON, format!("{d}/{m}"), WHITE) } else { Pin::Glyph(IC_MOON, col) }, tip)
            }
            LOVE => {
                // (both counted: one each, while they go on)
                if today.0 > 0 {
                    for (kind, n, tip) in crate::love::pins(today) {
                        sides.push((on_left, (if num { Pin::Text(kind.icon(), n, kind.color()) } else { Pin::Glyph(kind.icon(), kind.color()) }, tip)));
                    }
                }
                continue;
            }
            PING => {
                let Some(u) = ai.as_ref() else { continue };
                let (v, c) = match u.ping {
                    Some(0) => ("<1 ms".to_string(), ping_col(0)),
                    Some(ms) => (format!("{ms} ms"), ping_col(ms)),
                    None => (tr("offline", "mất mạng").to_string(), [255, 90, 80]),
                };
                (if num { Pin::Text(IC_PING, v.clone(), c) } else { Pin::Glyph(IC_PING, c) }, format!("Ping · {v}"))
            }
            _ => {
                // every connected Bluetooth device with a battery, like the taskbar's corner
                for (name, level) in crate::bt::devices().into_iter().take(3) {
                    let icon = device_icon(&name);
                    let pin = if num { Pin::Text(icon, format!("{level}%"), level_col(level)) } else { Pin::Glyph(icon, if level <= 20 { [255, 90, 80] } else { WHITE }) };
                    out.push((pin, format!("{name} · {level}%")));
                }
                sides.extend(out.into_iter().map(|p| (on_left, p)));
                continue;
            }
        };
        sides.push((on_left, pin));
    }
    let n_left = sides.iter().filter(|s| s.0).count();
    // the left ones first, each side in item order
    sides.sort_by_key(|s| !s.0);
    (sides.into_iter().map(|s| s.1).collect(), n_left)
}

const GAP: f32 = 10.0;
const PX: f32 = 12.5;
const ICON_PX: f32 = 13.0;

/// How wide the pinned items are on the closed island (0 when none).
pub fn pins_width(c: &Canvas, pins: &[Pinned]) -> f32 {
    if pins.is_empty() {
        return 0.0;
    }
    pins.iter().map(|p| one_width(c, &p.0) + GAP).sum::<f32>() + 2.0
}

fn one_width(c: &Canvas, p: &Pin) -> f32 {
    match p {
        Pin::Text(_, v, _) => 16.0 + 4.0 + c.text_width(v, PX),
        _ => 16.0,
    }
}

/// Draw the pinned items from `x` to the right, centered on `cy`; each is a hit (Hit::Pin(first
/// + i)), so resting the cursor on one tells what it is (draw_pill).
pub fn draw_pins(c: &mut Canvas, pins: &[Pinned], first: usize, mut x: f32, (y, h): (f32, f32), a: f32, hits: &mut crate::panel::Hits) {
    let cy = y + h / 2.0;
    for (i, (p, _)) in pins.iter().enumerate() {
        let i = first + i;
        let w = one_width(c, p);
        match p {
            Pin::Gauge(col, k) => {
                let (cx, r) = (x + 8.0, 6.5);
                c.ring(cx, cy, r, 2.2, *col, a * 0.25, 1.0);
                c.ring(cx, cy, r, 2.2, *col, a, k.clamp(0.02, 1.0));
            }
            Pin::Glyph(ch, col) => {
                if !c.icon(*ch, x + 8.0, cy, ICON_PX, *col, a) {
                    c.circle(x + 8.0, cy, 4.0, *col, a);
                }
            }
            Pin::Face(col, h, m) => {
                let (cx, r) = (x + 8.0, 7.0);
                c.ring(cx, cy, r, 1.6, *col, a, 1.0);
                let ang = |turn: f32| turn * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
                let hm = ang(((*h % 12) as f32 + *m as f32 / 60.0) / 12.0);
                let mm = ang(*m as f32 / 60.0);
                c.line(cx, cy, cx + hm.cos() * 3.4, cy + hm.sin() * 3.4, 1.6, WHITE, a);
                c.line(cx, cy, cx + mm.cos() * 5.0, cy + mm.sin() * 5.0, 1.2, WHITE, a);
            }
            Pin::Moon(ph) => draw_moon(c, x + 8.0, cy, 7.0, *ph, a),
            Pin::Text(ch, v, col) => {
                if !c.icon(*ch, x + 8.0, cy, ICON_PX, WHITE, a * 0.92) {
                    c.circle(x + 8.0, cy, 3.0, WHITE, a * 0.8);
                }
                c.text(v, x + 20.0, cy, PX, 0.0, 0.5, *col, a * 0.92);
            }
        }
        hits.add(x - GAP / 2.0, y, w + GAP, h, crate::panel::Hit::Pin(i));
        x += w + GAP;
    }
}

/// The moon at phase `p` (0 new, 0.5 full): the dark disc, and its lit part (the right side
/// while it grows, as seen from the north).
pub fn draw_moon(c: &mut Canvas, cx: f32, cy: f32, r: f32, p: f32, a: f32) {
    c.circle(cx, cy, r, WHITE, a * 0.14);
    let side = if p < 0.5 { 1.0 } else { -1.0 };
    let t = (p * std::f32::consts::TAU).cos();
    let n = 20;
    let mut pts = Vec::with_capacity(2 * n + 2);
    for i in 0..=n {
        let th = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * i as f32 / n as f32;
        pts.push((cx + side * r * th.cos(), cy + r * th.sin()));
    }
    for i in 0..=n {
        let th = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * i as f32 / n as f32;
        pts.push((cx + side * t * r * th.cos(), cy + r * th.sin()));
    }
    c.fill(crate::draw::poly_path(&pts), COLORS[MOON], a);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn week_and_moon() {
        assert_eq!(iso_week((2026, 12, 9)), 50);
        assert_eq!(iso_week((2027, 1, 1)), 53);
        assert_eq!(iso_week((2021, 1, 4)), 1);
        // a full moon: 2026-12-24 (around 01:28 UTC)
        let (p, lit) = moon((2026, 12, 24), 1.5);
        assert!((p - 0.5).abs() < 0.04 && lit > 0.98, "{p} {lit}");
        assert_eq!(battery_icon(100, false), '\u{EBAA}');
    }

    #[test]
    fn dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 8) - days_from_civil(2026, 12, 1), 7);
        assert_eq!(days_from_civil(2027, 1, 1) - days_from_civil(2026, 12, 31), 1);
        assert_eq!(parse_date("25/01/2027"), Some((2027, 1, 25)));
        assert_eq!(parse_date("29-02-2028"), Some((2028, 2, 29)));
        assert_eq!(parse_date("29/02/2027"), None);
        assert_eq!(parse_date("1.1.27"), Some((2027, 1, 1)));
        assert_eq!(days_left((2026, 12, 8), (2027, 1, 1)), 24);
        assert_eq!(speed(1_400_000.0), "1.4M");
    }
}

/// The Performance page's apps sorted by memory (else by CPU); kept.
pub fn apps_by_memory() -> bool {
    reg::get_bool("AppsByMemory", false)
}
pub fn set_apps_by_memory(v: bool) {
    reg::set_bool("AppsByMemory", v);
}

/// A short key for an app's name (what its × on the Performance page carries).
pub fn app_key(exe: &str) -> u32 {
    exe.bytes().fold(2166136261u32, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

fn parse_order(text: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for p in text.split(',').filter_map(|n|n.parse::<u8>().ok()).chain(0..PAGES.len() as u8) {
        if (p as usize)<PAGES.len() && !out.contains(&p) { out.push(p); }
    }
    out
}
pub fn order() -> Vec<u8> {parse_order(&crate::reg::get_string("WidgetOrder").unwrap_or_default())}
pub fn move_widget(p:u8,o:u8) {
    if p==o {return}
    let mut v=order();
    crate::panel::move_page(&mut v,p,o);
    crate::reg::set_string("WidgetOrder",&v.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
}
/// The grids whose cards can be moved: the load tiles, the tools.
const GRIDS: [(&str, usize); 2] = [("LoadOrder", 5), ("ToolOrder", TOOL_CARDS.len())];
/// The cards of a grid in the order the user put them.
pub fn card_order(grid: usize) -> Vec<usize> {
    let (key, n) = GRIDS[grid];
    let mut v: Vec<usize> = Vec::new();
    for i in crate::reg::get_string(key).unwrap_or_default().split(',').filter_map(|x| x.parse().ok()).chain(0..n) {
        if i < n && !v.contains(&i) { v.push(i) }
    }
    v
}
pub fn move_card(grid: usize, card: u8, to: u8) {
    let mut v: Vec<u8> = card_order(grid).into_iter().map(|i| i as u8).collect();
    crate::panel::move_page(&mut v, card, to);
    crate::reg::set_string(GRIDS[grid].0, &v.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
}
#[test]
fn widget_order_recovers_missing_pages(){assert_eq!(parse_order("6,2,2,9,b"), [6,2,0,1,3,4,5,7]);}
