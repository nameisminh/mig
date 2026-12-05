//! Game stats strip: CPU, GPU and RAM load, sampled once a second only while a full-screen
//! app is in front. (Real FPS needs admin rights + ETW tracing, so it is not shown.)

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::{
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY, PdhAddEnglishCounterW, PdhCollectQueryData,
    PdhGetFormattedCounterArrayW, PdhOpenQueryW,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;
use windows::core::w;

#[derive(Clone, Copy, Default)]
pub struct Stats {
    pub cpu: f32,
    pub gpu: Option<f32>,
    pub ram: f32,
}

static STATS: Mutex<Option<Stats>> = Mutex::new(None);
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn get() -> Option<Stats> {
    *STATS.lock().unwrap()
}

pub fn set_active(on: bool) {
    ACTIVE.store(on, Ordering::Relaxed);
}

pub fn spawn() {
    std::thread::spawn(|| unsafe {
        // GPU: sum of the 3D engine utilization of every process
        let mut query = PDH_HQUERY::default();
        let mut counter = PDH_HCOUNTER::default();
        let gpu_ok = PdhOpenQueryW(None, 0, &mut query) == 0
            && PdhAddEnglishCounterW(
                query,
                w!(r"\GPU Engine(*engtype_3D)\Utilization Percentage"),
                0,
                &mut counter,
            ) == 0;
        let mut prev: Option<(u64, u64)> = None;
        loop {
            if !ACTIVE.load(Ordering::Relaxed) {
                prev = None;
                *STATS.lock().unwrap() = None;
                std::thread::sleep(Duration::from_millis(500));
                continue;
            }
            let mut s = Stats::default();
            // CPU: busy share of the time since the last sample
            let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
                let (i, total) = (ft(idle), ft(kernel) + ft(user)); // kernel time includes idle
                if let Some((pi, pt)) = prev {
                    let dt = total.saturating_sub(pt).max(1);
                    s.cpu = 1.0 - (i.saturating_sub(pi) as f32 / dt as f32).clamp(0.0, 1.0);
                }
                prev = Some((i, total));
            }
            let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                s.ram = m.dwMemoryLoad as f32 / 100.0;
            }
            if gpu_ok && PdhCollectQueryData(query) == 0 {
                s.gpu = gpu_sum(counter);
            }
            *STATS.lock().unwrap() = Some(s);
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

unsafe fn gpu_sum(counter: PDH_HCOUNTER) -> Option<f32> {
    unsafe {
        let (mut size, mut count) = (0u32, 0u32);
        let _ = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(items)) != 0 {
            return None;
        }
        let mut sum = 0.0;
        for k in 0..count as usize {
            let it = &*items.add(k);
            if it.FmtValue.CStatus == 0 {
                sum += it.FmtValue.Anonymous.doubleValue;
            }
        }
        Some((sum / 100.0).clamp(0.0, 1.0) as f32)
    }
}
