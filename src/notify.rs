//! New Windows toast notifications (Discord, Messenger, Mail…) via UserNotificationListener.
//! Looked for once a second; only notifications that appear after start-up are shown.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::events::{Event, emit};
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

/// The app logo shown beside a notification, this many px on each side.
pub const ICON_PX: u32 = 64;

/// Each app's logo, read once (None: it has none, or it could not be read).
type Icons = HashMap<String, Option<Arc<Vec<u8>>>>;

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
    let mut icons = Icons::new();
    let mut first = true;
    loop {
        // off: Windows is not asked at all (what comes meanwhile is old once this is on again)
        if !enabled.load(Ordering::Relaxed) {
            first = true;
            std::thread::sleep(Duration::from_secs(1));
            continue;
        }
        if let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|op| op.join()) {
            let mut now = HashSet::new();
            for n in list {
                let Ok(id) = n.Id() else { continue };
                now.insert(id);
                if !first && !seen.contains(&id) {
                    if let Some(e) = describe(&n, &mut icons) {
                        emit(e);
                    }
                }
            }
            seen = now;
            first = false;
        }
        // (each look is ~10 ms of work for Windows: fewer on battery, or with nobody at the computer)
        std::thread::sleep(Duration::from_secs(if crate::sys::power_saving() || crate::sys::idle_secs() > 60 { 3 } else { 1 }));
    }
}

fn describe(n: &UserNotification, icons: &mut Icons) -> Option<Event> {
    let info = n.AppInfo().ok()?.DisplayInfo().ok()?;
    let app = info.DisplayName().ok()?.to_string_lossy();
    let aumid = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|h| h.to_string_lossy()).unwrap_or_default();
    let icon = icons
        .entry(app.clone())
        .or_insert_with(|| crate::peek::app_icon(&aumid, ICON_PX).or_else(|| logo(&info).ok().flatten()).map(Arc::new))
        .clone();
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
    Some(Event::Notification { app, title, body, icon, aumid })
}

/// The app's logo as Windows has it (the Start menu / Settings icon), scaled to ICON_PX.
fn logo(info: &windows::ApplicationModel::AppDisplayInfo) -> windows::core::Result<Option<Vec<u8>>> {
    use windows::Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
        ColorManagementMode, ExifOrientationMode,
    };
    let size = windows::Foundation::Size { Width: ICON_PX as f32, Height: ICON_PX as f32 };
    let stream = info.GetLogo(size)?.OpenReadAsync()?.join()?;
    let dec = BitmapDecoder::CreateAsync(&stream)?.join()?;
    if dec.PixelWidth()? == 0 || dec.PixelHeight()? == 0 {
        return Ok(None);
    }
    let t = BitmapTransform::new()?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    t.SetScaledWidth(ICON_PX)?;
    t.SetScaledHeight(ICON_PX)?;
    let data = dec
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Rgba8,
            BitmapAlphaMode::Premultiplied,
            &t,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()?;
    let px = data.DetachPixelData()?.to_vec();
    // a logo that is all see-through is no logo
    let ok = px.len() == (ICON_PX * ICON_PX * 4) as usize && px.chunks(4).any(|p| p[3] > 0);
    Ok(ok.then_some(px))
}
