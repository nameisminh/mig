//! The focus timer and the timed shutdown.

use super::*;

/// Seconds from `now` (seconds into the day) until the clock says `at` (minutes into the day):
/// tomorrow when that is past, or less than a minute away (no time left to call it off).
fn until_clock(at: u32, now: u32) -> u32 {
    let left = (at * 60 + 86_400 - now) % 86_400;
    if left < 60 { left + 86_400 } else { left }
}

/// Seconds until the clock next says `at` (minutes from midnight).
fn secs_until(at: u32) -> u32 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    until_clock(at, t.wHour as u32 * 3600 + t.wMinute as u32 * 60 + t.wSecond as u32)
}

fn at_text(at: u32) -> String {
    format!("{} {:02}:{:02}", tr("At", "Lúc"), at / 60, at % 60)
}

/// A music note.
const IC_NOTE: char = '\u{E8D6}';

#[test]
fn the_next_time_the_clock_says_so() {
    assert_eq!(until_clock(23 * 60, 22 * 3600 + 30), 3600 - 30);
    assert_eq!(until_clock(30, 23 * 3600), 5400);
    assert_eq!(until_clock(600, 600 * 60), 86_400);
    assert_eq!(until_clock(600, 600 * 60 - 20), 86_420);
}

/// The shutdown set before mig was closed or crashed: Windows still holds it, so it has to be
/// shown and be possible to call off. (Windows drops it when the computer restarts.)
pub(super) fn waiting_shutdown() -> Option<Instant> {
    let saved = reg::get_string("ShutdownAt")?;
    let (at, set) = saved.split_once(',')?;
    let left = still_waiting(at.parse().ok()?, set.parse().ok()?, ai::unix_now(), widgets::uptime().as_secs() as i64)?;
    Some(Instant::now() + Duration::from_secs(left))
}

/// Seconds left of a shutdown due `at`, asked for at `set`, if Windows has run since then.
fn still_waiting(at: i64, set: i64, now: i64, uptime: i64) -> Option<u64> {
    (at > now && set <= now && now - uptime <= set).then(|| (at - now) as u64)
}

#[test]
fn a_waiting_shutdown_is_found_again() {
    assert_eq!(still_waiting(1600, 1000, 1100, 5000), Some(500));
    assert_eq!(still_waiting(1600, 1000, 1700, 5000), None); // past
    assert_eq!(still_waiting(1600, 1000, 1100, 50), None); // restarted since
}

/// How long the computer has been asleep since it started.
pub(super) fn slept() -> Duration {
    let mut awake = 0u64; // 100 ns units
    let _ = unsafe { windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut awake) };
    widgets::uptime().saturating_sub(Duration::from_nanos(awake * 100))
}

/// Woken with `left` seconds to the shutdown: how many to ask Windows for again (at least the
/// minute in which it can be called off), or 0 to call it off when its time went by asleep.
fn after_sleep(left: u64) -> u32 {
    if left == 0 { 0 } else { left.max(60) as u32 }
}

#[test]
fn a_shutdown_after_sleep() {
    assert_eq!((after_sleep(0), after_sleep(5), after_sleep(900)), (0, 60, 900));
}

impl App {
    /// The timer: seconds left and whether this is a focus round.
    pub(super) fn timer_left(&self) -> Option<(u64, bool)> {
        self.timer.map(|(end, _, focus)| (end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64, focus))
    }

    /// Shut the computer down in `minutes` (Windows' own `shutdown`, which warns before and can
    /// be called off); 0 calls off the one mig set. Any shutdown already waiting is replaced.
    pub(super) fn shutdown_in(&mut self, minutes: u32) {
        self.shutdown_after(minutes * 60, format!("{} {minutes} {}", tr("In", "Sau"), tr("min", "phút")));
    }

    /// Shut down when the clock next says so (minutes from midnight).
    pub(super) fn shutdown_at_clock(&mut self, at: u32) {
        self.shutdown_after(secs_until(at), at_text(at));
    }

    /// Stop the music in so many minutes (0: call that off), or when the clock says so.
    pub(super) fn music_off_in(&mut self, minutes: u32) {
        self.music_off_after(minutes * 60, format!("{} {minutes} {}", tr("In", "Sau"), tr("min", "phút")));
    }

    pub(super) fn music_off_at(&mut self, at: u32) {
        self.music_off_after(secs_until(at), at_text(at));
    }

    fn music_off_after(&mut self, secs: u32, when: String) {
        let on = secs > 0;
        self.music_off = on.then(|| Instant::now() + Duration::from_secs(secs as u64));
        self.show(Act::Info { icon: IC_NOTE, label: tr("Stop music", "Dừng nhạc").into(), state: if on { when } else { tr("Called off", "Đã huỷ").into() }, on });
        self.dirty = true;
    }

    /// The time for the music to stop has come.
    pub(super) fn step_music_off(&mut self) {
        if self.music_off.is_some_and(|t| Instant::now() >= t) {
            self.music_off = None;
            let _ = self.cmd.send(MediaCmd::Pause);
            noise::set(0);
            self.show(Act::Info { icon: IC_NOTE, label: tr("Music stopped", "Đã dừng nhạc").into(), state: tr("Time's up", "Hết giờ").into(), on: true });
            self.dirty = true;
        }
    }

    fn shutdown_after(&mut self, secs: u32, when: String) {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let run = |args: &[&str]| std::process::Command::new("shutdown.exe").args(args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        // one waiting shutdown at a time: drop the old one (fails quietly if there is none)
        let _ = run(&["/a"]);
        let (state, on) = if secs == 0 {
            self.shutdown_at = None;
            (tr("Called off", "Đã huỷ").to_string(), false)
        } else if run(&["/s", "/t", &secs.to_string(), "/c", "mig"]) {
            self.shutdown_at = Some(Instant::now() + Duration::from_secs(secs as u64));
            reg::set_bool("ShutdownUsed", true);
            (when, true)
        } else {
            self.shutdown_at = None;
            (tr("Windows refused", "Windows không cho phép").to_string(), false)
        };
        self.shutdown_slept = slept();
        let now = ai::unix_now();
        reg::set_string("ShutdownAt", &if self.shutdown_at.is_some() { format!("{},{now}", now + secs as i64) } else { String::new() });
        self.show(Act::Info { icon: '\u{E7E8}', label: tr("Shut down", "Tắt máy").into(), state, on });
        self.dirty = true;
    }

    /// The timer button: start a focus round of the chosen length, or stop the one running.
    pub(super) fn toggle_timer(&mut self) {
        self.pomodoro=0;
        let len = Duration::from_secs(self.timer_len.0.max(1) as u64 * 60);
        self.timer = match self.timer {
            Some(_) => None,
            None => Some((Instant::now() + len, len, true)),
        };
    }

    /// Seconds until the shutdown mig set, while one waits.
    pub(super) fn shutdown_left(&self) -> Option<u64> {
        self.shutdown_at.map(|t| t.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64)
    }

    /// A minute before the shutdown, the island asks (a click calls it off) until it happens.
    pub(super) fn step_shutdown(&mut self) {
        let Some(left) = self.shutdown_left() else { return };
        // Windows' own count may stand still while the computer sleeps, this one does not:
        // after a sleep, set it again (or it would shut down later, with no warning)
        if slept().saturating_sub(self.shutdown_slept) > Duration::from_secs(2) {
            let secs = after_sleep(left);
            return self.shutdown_after(secs, format!("{} {} {}", tr("In", "Sau"), secs.div_ceil(60), tr("min", "phút")));
        }
        if left == 0 {
            self.shutdown_at = None;
            self.shutdown_ask = false;
            return;
        }
        // a video or voice note still recording is saved while there is time (cut off, the file
        // would not play)
        if left <= 10 {
            if record::since().is_some() { record::stop_from_key(); }
            if voice::since().is_some() { voice::stop(); }
        }
        if left <= 60 && !self.shutdown_ask {
            self.show(Act::Info {
                icon: '\u{E7E8}',
                label: format!("{} {left}s", tr("Shutting down in", "Tắt máy sau")),
                state: tr("Click to cancel", "Bấm để huỷ").into(),
                on: false,
            });
            if let Some((_, u)) = self.act.as_mut() {
                *u = Instant::now() + Duration::from_secs(left + 5);
            }
            self.shutdown_ask = matches!(self.act, Some((Act::Info { .. }, _)));
        } else if self.shutdown_ask {
            // keep the seconds counting down
            if let Some((Act::Info { label, .. }, _)) = self.act.as_mut() {
                let l = format!("{} {left}s", tr("Shutting down in", "Tắt máy sau"));
                if *label != l {
                    *label = l;
                    self.dirty = true;
                }
            }
        }
    }

    /// A focus round ends in the chosen break (or the timer just stops); the break ends the timer.
    pub(super) fn step_timer(&mut self) {
        let Some((end, _, focus)) = self.timer else { return };
        if Instant::now() < end {
            return;
        }
        if self.pomodoro>0 {
            let next=pomodoro_step(self.pomodoro,focus);
            self.timer=next.map(|(round,focus,seconds)| {
                self.pomodoro=round;
                let len=Duration::from_secs(seconds);
                (Instant::now()+len,len,focus)
            });
            if next.is_none() { self.pomodoro=0; }
            let state=match next {
                Some((round,true,_)) => format!("{} {round}/4",tr("Focus","Tập trung")),
                Some(_) => tr("5 min break","Nghỉ 5 phút").into(),
                None => tr("4 rounds complete","Xong 4 vòng").into(),
            };
            self.show(Act::Info { icon: remind::IC_ALARM, label:"Pomodoro".into(), state, on:true });
            return;
        }
        let rest = self.timer_len.1;
        if focus && rest == 0 {
            self.timer = None;
            self.show(Act::Info { icon: '\u{E916}', label: tr("Timer", "Hẹn giờ").into(), state: tr("Time's up", "Hết giờ").into(), on: true });
        } else if focus {
            let len = Duration::from_secs(rest as u64 * 60);
            self.timer = Some((Instant::now() + len, len, false));
            self.show(Act::Info {
                icon: '\u{E916}',
                label: tr("Time's up", "Hết giờ").into(),
                state: format!("{} {rest} {}", tr("Break", "Nghỉ"), tr("min", "phút")),
                on: true,
            });
        } else {
            self.timer = None;
            self.show(Act::Info {
                icon: '\u{E916}',
                label: tr("Break over", "Hết giờ nghỉ").into(),
                state: tr("Back to it", "Quay lại nào").into(),
                on: true,
            });
        }
    }
}
