//! New Windows toast notifications (Discord, Messenger, Mail…) via UserNotificationListener.
//! Polled once a second; only notifications that appear after start-up are shown.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::events::{Event, emit};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

pub fn spawn(enabled: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let _ = run(enabled);
    });
}

fn run(enabled: Arc<AtomicBool>) -> windows::core::Result<()> {
    let l = UserNotificationListener::Current()?;
    if l.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed
        && l.RequestAccessAsync()?.join()? != UserNotificationListenerAccessStatus::Allowed
    {
        return Ok(()); // user denied access in Windows privacy settings
    }
    let mut seen: HashSet<u32> = HashSet::new();
    let mut first = true;
    loop {
        if let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()) {
            let mut now = HashSet::new();
            for n in list {
                let Ok(id) = n.Id() else { continue };
                now.insert(id);
                if !first && !seen.contains(&id) && enabled.load(Ordering::Relaxed) {
                    if let Some(e) = describe(&n) {
                        emit(e);
                    }
                }
            }
            seen = now;
            first = false;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn describe(n: &UserNotification) -> Option<Event> {
    let app = n.AppInfo().ok()?.DisplayInfo().ok()?.DisplayName().ok()?.to_string_lossy();
    let generic = KnownNotificationBindings::ToastGeneric().ok()?;
    let binding = n.Notification().ok()?.Visual().ok()?.GetBinding(&generic).ok()?;
    let texts: Vec<String> = binding
        .GetTextElements()
        .ok()?
        .into_iter()
        .filter_map(|t| t.Text().ok())
        .map(|h| h.to_string_lossy())
        .filter(|s| !s.trim().is_empty())
        .collect();
    let title = texts.first().cloned().unwrap_or_else(|| app.clone());
    let body = texts.get(1..).map(|r| r.join(" · ")).unwrap_or_default();
    Some(Event::Notification { app, title, body })
}
