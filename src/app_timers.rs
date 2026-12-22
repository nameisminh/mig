//! The focus timer and the timed shutdown.

use super::*;

impl App {
    /// The timer: seconds left and whether this is a focus round.
    pub(super) fn timer_left(&self) -> Option<(u64, bool)> {
        self.timer.map(|(end, _, focus)| (end.saturating_duration_since(Instant::now()).as_secs_f32().ceil() as u64, focus))
    }

    /// Shut the computer down in `minutes` (Windows' own `shutdown`, which warns before and can
    /// be called off); 0 calls off the one mig set. Any shutdown already waiting is replaced.
    pub(super) fn shutdown_in(&mut self, minutes: u32) {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        let run = |args: &[&str]| std::process::Command::new("shutdown.exe").args(args).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        // one waiting shutdown at a time: drop the old one (fails quietly if there is none)
        let _ = run(&["/a"]);
        let (state, on) = if minutes == 0 {
            self.shutdown_at = None;
            (tr("Called off", "Đã huỷ").to_string(), false)
        } else if run(&["/s", "/t", &(minutes * 60).to_string(), "/c", "mig"]) {
            self.shutdown_at = Some(Instant::now() + Duration::from_secs(minutes as u64 * 60));
            reg::set_bool("ShutdownUsed", true);
            (format!("{} {minutes} {}", tr("In", "Sau"), tr("min", "phút")), true)
        } else {
            self.shutdown_at = None;
            (tr("Windows refused", "Windows không cho phép").to_string(), false)
        };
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
        if left == 0 {
            self.shutdown_at = None;
            return;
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
