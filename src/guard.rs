//! Keeps mig running: `mig.exe` starts a small watcher that runs the island as a child
//! (`mig.exe --island`) and starts it again if it crashes. A panic is written to
//! %APPDATA%\mig\crash.log first. Quitting from the tray exits with 0, which ends the watcher.
//! With "Restart after a crash" off in Settings (`AutoRestart`) there is no watcher: one process.

use std::os::windows::io::AsRawHandle;
use std::process::Command;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_BREAKAWAY_OK, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};

/// the argument that marks the island process itself
const ISLAND_ARG: &str = "--island";
/// exit code of the island after a panic
const PANIC_EXIT: i32 = 3;
/// give up after this many crashes within RESTART_WINDOW (something is broken for good)
const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW: Duration = Duration::from_secs(60);
/// crash.log is cut back to its newest part past this size
const LOG_MAX: usize = 64 * 1024;

/// Whether mig runs a watcher that restarts the island after a crash (Settings, on by default).
pub fn enabled() -> bool {
    crate::reg::get_bool("AutoRestart", true)
}

/// True in the island process (go on starting the island). In the watcher this runs the
/// island until it quits normally, then returns false.
pub fn island_or_watch() -> bool {
    if std::env::args().any(|a| a == ISLAND_ARG) || !enabled() {
        std::panic::set_hook(Box::new(|p| {
            crash_log(&p.to_string().replace('\n', " "));
            // leave right away: unwinding into a Win32 callback would abort through Windows
            // Error Reporting, which holds the restart up for seconds
            std::process::exit(PANIC_EXIT);
        }));
        return true;
    }
    let Ok(exe) = std::env::current_exe() else { return true };
    let job = kill_with_me();
    let mut crashes: Vec<Instant> = Vec::new();
    loop {
        let mut cmd = Command::new(&exe);
        cmd.arg(ISLAND_ARG).args(std::env::args().skip(1));
        let Ok(mut child) = cmd.spawn() else { return true }; // can't watch: run it here
        if let Some(job) = job {
            unsafe {
                let _ = AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()));
            }
        }
        let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
        if code == 0 {
            return false;
        }
        let now = Instant::now();
        crashes.retain(|t| now.duration_since(*t) < RESTART_WINDOW);
        crashes.push(now);
        if crashes.len() > MAX_RESTARTS {
            crash_log(&format!("island exited with code {code:#x}; crashed too often, giving up"));
            return false;
        }
        crash_log(&format!("island exited with code {code:#x}, starting it again"));
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Whatever this process starts from here on ends when it does.
pub(crate) fn end_with_me() {
    if let Some(job) = kill_with_me() {
        unsafe {
            let _ = AssignProcessToJobObject(job, windows::Win32::System::Threading::GetCurrentProcess());
        }
    }
}

/// A job that ends the island with the watcher (closing or killing the watcher kills both).
fn kill_with_me() -> Option<HANDLE> {
    unsafe {
        let job = CreateJobObjectW(None, None).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        // breakaway: the island can start a fresh mig that outlives this watcher (`restart`)
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_BREAKAWAY_OK;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            &info as *const _ as *const _,
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .ok()?;
        Some(job)
    }
}

pub(crate) fn start_installer(cmd: &mut Command) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::{JobObjects::IsProcessInJob, Threading::{GetCurrentProcess, CREATE_BREAKAWAY_FROM_JOB}};
    let mut in_job = windows::core::BOOL::default();
    unsafe { IsProcessInJob(GetCurrentProcess(), None, &mut in_job) }?;
    // Only the watcher's --island child needs to break away. An unrelated
    // launcher can put a standalone mig in a job that forbids breakaway.
    if in_job.as_bool() && std::env::args().any(|arg| arg == ISLAND_ARG) {
        cmd.creation_flags(CREATE_BREAKAWAY_FROM_JOB.0);
    }
    cmd.spawn()
}

/// Append a timestamped line to %APPDATA%\mig\crash.log (next to settings.ini).
pub fn crash_log(msg: &str) {
    append("crash.log", msg);
}

/// What a full-screen app or a game was that the island went away for, in hide.log beside it: the
/// answer to "it vanished, and I don't know why". It stays on this computer.
pub fn hide_log(msg: &str) {
    append("hide.log", msg);
}

fn append(file: &str, msg: &str) {
    let path = crate::reg::settings_path().with_file_name(file);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let mut old = std::fs::read_to_string(&path).unwrap_or_default();
    if old.len() > LOG_MAX {
        let mut cut = old.len() - LOG_MAX / 2;
        while !old.is_char_boundary(cut) {
            cut += 1;
        }
        old = old[cut..].to_string();
    }
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let stamp = format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let _ = std::fs::write(&path, format!("{old}{stamp}  v{}  {msg}\n", env!("CARGO_PKG_VERSION")));
    crate::events::log(msg);
}

/// A bug report to paste into a GitHub issue: version, Windows build, screen, the crash log's
/// last lines, what hid the island last. Nothing leaves the PC: it goes to the clipboard, the user
/// reads it and pastes it.
pub fn report(screen: (i32, i32), scale: f32, taskbar: bool) -> String {
    let build = crate::vcam::hklm_string(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").unwrap_or_default();
    let tail = |file: &str, n: usize| {
        let log = std::fs::read_to_string(crate::reg::settings_path().with_file_name(file)).unwrap_or_default();
        let lines: Vec<&str> = log.lines().collect();
        lines[lines.len().saturating_sub(n)..].join("\n")
    };
    let (hidden, tail) = (tail("hide.log", 5), tail("crash.log", 20));
    format!(
        "**What happened:**\n\n\n**Steps to make it happen again:**\n\n\n---\n- mig v{}\n- Windows build {build}\n- Screen {}×{} at {:.0}%\n- Position: {}\n\n<details><summary>crash.log, hide.log</summary>\n\n```\n{tail}\n\n{hidden}\n```\n</details>\n",
        env!("CARGO_PKG_VERSION"), screen.0, screen.1, scale * 100.0,
        if taskbar { "taskbar" } else { "top edge" },
    )
}

/// Start a fresh mig that waits for this island to be gone (`--after <pid>`), outside the
/// watcher's job so it survives the watcher. The caller then quits normally (exit code 0).
/// `settings`: the Settings page to open again in the new mig (`--settings <page>`), so a
/// switch that restarts mig doesn't look like the panel just vanished.
pub fn restart(settings: Option<u8>) -> bool {
    use std::os::windows::process::CommandExt;
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let Ok(exe) = std::env::current_exe() else { return false };
    let pid = std::process::id().to_string();
    let page = settings.map(|p| p.to_string());
    let spawn = |flags: u32| {
        let mut cmd = Command::new(&exe);
        cmd.args(["--after", &pid]);
        if let Some(p) = &page {
            cmd.args(["--settings", p]);
        }
        cmd.creation_flags(flags).spawn().is_ok()
    };
    // no watcher: nothing to break away from, and Windows refuses the flag outside a job
    spawn(CREATE_BREAKAWAY_FROM_JOB) || spawn(0)
}

/// `--settings <page>`: the Settings page a restart asked to open again.
pub fn settings_page() -> Option<u8> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == "--settings").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok())
}

/// `--after <pid>`: wait (up to 10 s) for the mig being replaced to quit and free the island.
pub fn wait_for_previous() {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};
    let args: Vec<String> = std::env::args().collect();
    let Some(pid) = args.iter().position(|a| a == "--after").and_then(|i| args.get(i + 1)).and_then(|p| p.parse::<u32>().ok()) else {
        return;
    };
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 10_000);
            let _ = windows::Win32::Foundation::CloseHandle(h);
        }
    }
    // its watcher leaves a moment after it
    std::thread::sleep(Duration::from_millis(300));
}
