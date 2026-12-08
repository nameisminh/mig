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
pub const ITEMS: usize = 10;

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
    loop {
        let idle = now_ms().saturating_sub(WANTED.load(Ordering::Relaxed)) > 3000;
        if idle {
            // nobody looks: forget the GPU query (it costs the most) and wait
            gpu = None;
            WANT_GPU.store(false, Ordering::Relaxed);
            net = Net::default();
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
        let s = Stats {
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
        std::thread::sleep(Duration::from_millis(1000));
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
    thread_local! {
        static ZONES: std::cell::RefCell<std::collections::HashMap<&'static str, Option<DYNAMIC_TIME_ZONE_INFORMATION>>> = Default::default();
    }
    let key = CITIES[i.min(CITIES.len() - 1)].3;
    let zone = ZONES.with(|z| {
        *z.borrow_mut().entry(key).or_insert_with(|| {
            let want: Vec<u16> = key.encode_utf16().collect();
            (0..400u32).find_map(|n| {
                let mut d = DYNAMIC_TIME_ZONE_INFORMATION::default();
                if unsafe { EnumDynamicTimeZoneInformation(n, &mut d) } != 0 {
                    return None;
                }
                let len = d.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(0);
                (d.TimeZoneKeyName[..len] == want[..]).then_some(d)
            })
        })
    })?;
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
pub fn load_pins() -> [u8; ITEMS] {
    let mut p = [OFF; ITEMS];
    if let Some(s) = reg::get_string("WidgetPins") {
        for (i, ch) in s.chars().take(ITEMS).enumerate() {
            p[i] = ch.to_digit(10).map_or(OFF, |d| (d as u8).min(NUMBER));
        }
    }
    p
}

pub fn save_pins(p: &[u8; ITEMS]) {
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

/// How many glasses of water a day aims for.
pub const WATER_GOAL: u8 = 8;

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

/// A pinned item: how it looks, and what it says in full when the cursor rests on it.
pub type Pinned = (Pin, String);

/// What the closed island shows for the pinned items, left to right.
pub fn pins(p: &[u8; ITEMS], today: (u16, u16, u16), cities: &[usize; CLOCKS], note: &str) -> Vec<Pinned> {
    let s = stats();
    let mut out = Vec::new();
    for (i, mode) in p.iter().enumerate() {
        if *mode == OFF {
            continue;
        }
        let col = COLORS[i];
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
                let tip = format!("{} · {n}/{WATER_GOAL} {}", tr("Water", "Uống nước"), tr("glasses", "cốc"));
                (if num { Pin::Text(IC_WATER, format!("{n}/{WATER_GOAL}"), if n >= WATER_GOAL { [80, 215, 140] } else { WHITE }) } else { Pin::Gauge(col, n as f32 / WATER_GOAL as f32) }, tip)
            }
            _ => {
                // every connected Bluetooth device with a battery, like the taskbar's corner
                for (name, level) in crate::bt::devices().into_iter().take(3) {
                    let icon = device_icon(&name);
                    let pin = if num { Pin::Text(icon, format!("{level}%"), level_col(level)) } else { Pin::Glyph(icon, if level <= 20 { [255, 90, 80] } else { WHITE }) };
                    out.push((pin, format!("{name} · {level}%")));
                }
                continue;
            }
        };
        out.push(pin);
    }
    out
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

/// Draw the pinned items from `x` to the right, centered on `cy`; each is a hit (Hit::Pin(i)), so
/// resting the cursor on one tells what it is (draw_pill).
pub fn draw_pins(c: &mut Canvas, pins: &[Pinned], mut x: f32, (y, h): (f32, f32), a: f32, hits: &mut crate::panel::Hits) {
    let cy = y + h / 2.0;
    for (i, (p, _)) in pins.iter().enumerate() {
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

#[cfg(test)]
mod tests {
    use super::*;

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
