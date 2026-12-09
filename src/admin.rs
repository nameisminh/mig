//! "Run as administrator" (Settings → General): mig runs elevated, so it works over apps that
//! run as admin too (Task Manager, some games and launchers) and its keys reach them.
//!
//! Switching it on asks Windows once (UAC) and makes a scheduled task, "mig (admin)", that
//! starts mig with the highest rights and no triggers of its own. After that any normal start
//! of mig (Start with Windows, the Start menu, an update) runs that task and steps aside, so
//! there is no UAC prompt at every boot. Switching it off removes the task and starts mig
//! again as a normal app.

use std::os::windows::process::CommandExt;
use std::process::Command;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::UI::Shell::{SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

const TASK: &str = "mig (admin)";
/// the argument of the elevated start that makes the task
pub const SETUP_ARG: &str = "--admin-setup";
const NO_WINDOW: u32 = 0x0800_0000;

/// The setting: mig should run as administrator.
pub fn wanted() -> bool {
    crate::reg::get_bool("RunAsAdmin", false)
}

/// Is this process running elevated?
pub fn elevated() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(token, TokenElevation, Some(&mut e as *mut _ as *mut _), size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        let _ = CloseHandle(token);
        ok && e.TokenIsElevated != 0
    }
}

/// At start, before anything else: should this (normal) mig hand over to an elevated one?
/// True when it did (this process just leaves; the elevated mig waits for it to be gone).
pub fn hand_over() -> bool {
    if !wanted() || elevated() {
        return false;
    }
    // the task starts it elevated without asking; without the task, ask Windows (UAC)
    run_task() || run_elevated(&[])
}

/// Elevated start with `--admin-setup`: make the task (it needs admin rights) so later starts
/// don't ask again.
pub fn setup_if_asked() {
    if !std::env::args().any(|a| a == SETUP_ARG) || !elevated() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let xml = task_xml(&exe.display().to_string());
    let path = std::env::temp_dir().join("mig-admin-task.xml");
    // schtasks reads the XML as UTF-16 with its byte-order mark
    let bytes: Vec<u8> = std::iter::once(0xFEFFu16).chain(xml.encode_utf16()).flat_map(|u| u.to_le_bytes()).collect();
    if std::fs::write(&path, bytes).is_err() {
        return;
    }
    let ok = Command::new("schtasks")
        .args(["/Create", "/TN", TASK, "/XML"])
        .arg(&path)
        .arg("/F")
        .creation_flags(NO_WINDOW)
        .status()
        .is_ok_and(|s| s.success());
    let _ = std::fs::remove_file(&path);
    if !ok {
        crate::events::log("admin: could not create the scheduled task");
    }
}

/// The switch was turned on in a normal mig: ask Windows for an elevated mig that makes the
/// task. True when it started (this mig should then quit); false when the user said no.
pub fn turn_on() -> bool {
    crate::reg::set_bool("RunAsAdmin", true);
    if run_elevated(&[SETUP_ARG]) {
        return true;
    }
    crate::reg::set_bool("RunAsAdmin", false);
    false
}

/// The switch was turned off: drop the task and start mig again as a normal app (through
/// Explorer, which runs without admin rights). True when this mig should quit.
pub fn turn_off() -> bool {
    crate::reg::set_bool("RunAsAdmin", false);
    if !elevated() {
        return false; // already a normal app (Windows said no earlier): nothing to restart
    }
    let _ = Command::new("schtasks").args(["/Delete", "/TN", TASK, "/F"]).creation_flags(NO_WINDOW).status();
    let Ok(exe) = std::env::current_exe() else { return false };
    Command::new("explorer.exe").arg(&exe).spawn().is_ok()
}

fn run_task() -> bool {
    Command::new("schtasks")
        .args(["/Run", "/TN", TASK])
        .creation_flags(NO_WINDOW)
        .output()
        .is_ok_and(|o| o.status.success())
}

/// Start this exe as administrator (Windows asks first). False when refused or failed.
fn run_elevated(args: &[&str]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let file = HSTRING::from(exe.as_os_str());
    let params = HSTRING::from(args.join(" "));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut info).is_ok() }
}

/// A task with no triggers (it only runs when asked), highest rights, this user's desktop,
/// no time limit, fine on battery.
fn task_xml(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Starts mig as administrator (Settings → Run as administrator).</Description></RegistrationInfo>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <Priority>5</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec><Command>{exe}</Command></Exec>
  </Actions>
</Task>
"#
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_task_names_the_exe() {
        let x = super::task_xml(r"C:\A & B\mig.exe");
        assert!(x.contains(r"<Command>C:\A &amp; B\mig.exe</Command>"));
        assert!(x.contains("HighestAvailable"));
    }
}
