//! The small pictures that show what a setting does.

use super::*;

/// The setting a hovered control stands for: a choice in a list or a switch is itself, a row
/// with a list shows what it is set to now.
pub(super) fn preview_of(cx: &Ctx, hit: Hit) -> Option<Setting> {
    let Hit::Set(s) = hit else { return None };
    Some(match s {
        Setting::Studio(crate::studio::Action::Vinyl | crate::studio::Action::Slide)=>s,
        Setting::Menu(id) => match id {
            0 => Setting::Lang(i18n::is_vi()),
            1 => Setting::HoverMode(cx.hover_mode),
            2 => Setting::Dock(cx.taskbar),
            3 => Setting::Align(cx.place.0.unwrap_or(1)),
            4 => Setting::NotifMode(cx.notif.0),
            10 => Setting::Skin(crate::theme::skin()),
            11 => Setting::Size(cx.ui.0 as usize),
            12 => Setting::EyeStyle(crate::eyes::style()),
            13 => Setting::EyeMood(crate::eyes::speed(0)),
            14 => Setting::Liquid(cx.liquid),
            15 => Setting::MusicFx(cx.music.fx),
            16 => Setting::FxColor(cx.music.color),
            17 => Setting::Backdrop(cx.music.backdrop),
            18 => Setting::EyeBlink(0, crate::eyes::speed(0)),
            19 => Setting::EyeBlink(1, crate::eyes::speed(1)),
            20 => Setting::RecRegion(cx.rec.1.region),
            21 => Setting::RecFps(cx.rec.1.fps),
            24 => Setting::RecWarn(cx.rec.1.warn),
            22 => Setting::TimerFocus(cx.timer_len.0),
            23 => Setting::TimerBreak(cx.timer_len.1),
            g @ 30..=39 => {
                let g = (g - 30) as usize;
                let now = crate::keys::ACTIONS.iter().position(|act| *act == crate::keys::action(g)).unwrap_or(0);
                Setting::GestureSet(g, now)
            }
            _ => return None,
        },
        Setting::Page(_) | Setting::MenuClose | Setting::ControlsReset | Setting::ShowPowerMode | Setting::PhoneAsk | Setting::BackdropPick | Setting::MirrorBg(_) | Setting::MirrorPick | Setting::MirrorForget | Setting::VCam => return None,
        Setting::Studio(_) | Setting::SettingsReset | Setting::SettingsFolder | Setting::SettingsExport | Setting::SettingsImport | Setting::SettingsBack | Setting::SettingsMin | Setting::OcrGet => return None,
        Setting::Accent(_) | Setting::Tone(_) => return None,
        Setting::ConvFormat(_) | Setting::ConvSize(_) | Setting::ConvQuality(_) => return None,
        // the widget page shows its own pictures
        Setting::WShow(_) | Setting::WGal(_) | Setting::WSide(_) | Setting::WPinMode(_) | Setting::WTab | Setting::WCity(..) => return None,
        Setting::WaterGoal(_) | Setting::PingTarget(_) | Setting::PingAlert(_) => return None,
        s => s,
    })
}

/// One line or two on what a setting does.
pub(super) fn preview_text(s: Setting) -> String {
    use crate::keys;
    let t = |en: &'static str, vi: &'static str| tr(en, vi).to_string();
    match s {
        Setting::DarkLight => t("Light or dark look", "Giao diện sáng hoặc tối"),
        Setting::Lang(true) => t("Vietnamese everywhere in mig", "Chữ trong mig bằng tiếng Việt"),
        Setting::Lang(false) => t("English everywhere in mig", "Chữ trong mig bằng tiếng Anh"),
        Setting::HoverMode(false) => t("Click the island to open it and to switch tabs", "Bấm vào island để mở bảng và đổi tab"),
        Setting::HoverMode(true) => t("Rest the cursor on the island: it opens by itself", "Đưa chuột lên island là bảng tự mở, không cần bấm"),
        Setting::Dock(false) => t("A notch hanging from the top of the screen", "Notch treo ở mép trên màn hình"),
        Setting::Dock(true) => t("A pill inside the taskbar, opening upward", "Viên thuốc nằm trong taskbar, mở lên trên"),
        Setting::Align(0) => t("On the left of the screen", "Ở bên trái màn hình"),
        Setting::Align(2) => t("On the right of the screen", "Ở bên phải màn hình"),
        Setting::Align(_) => t("In the middle of the screen", "Ở giữa màn hình"),
        Setting::Notif => t("App notifications drop down from the island", "Thông báo của các app hiện trên island"),
        Setting::Autostart => t("mig opens by itself when Windows starts", "mig tự mở khi bật máy"),
        Setting::Capture => t("Off: screenshots and recordings leave the island out", "Tắt thì ảnh chụp và video quay màn hình không có island"),
        Setting::DragLock => t("The island stays put: it can't be dragged sideways", "Island đứng yên, không kéo sang ngang được"),
        Setting::HomeWide => t("Home opens wide: music (or recent copies, or the sound), eight tools and your pinned apps", "Trang Chính mở rộng: nhạc (hoặc mục vừa copy, âm lượng), 8 ô công cụ và app ghim"),
        Setting::AutoRestart => t("A small helper opens mig again if it ever crashes", "Một tiến trình nhỏ mở lại mig nếu nó tắt đột ngột"),
        Setting::AutoUpdate => t("When a new version is out, mig installs it by itself while you are away from the computer, then opens again", "Có bản mới thì mig tự cài lúc bạn không dùng máy, rồi tự mở lại"),
        Setting::Tips => t("Now and then the island suggests something mig can do that is still off; click it to turn it on", "Thỉnh thoảng island gợi ý một tính năng bạn chưa bật, bấm vào để bật"),
        Setting::ShelfRemind => t("Files on the shelf you haven't opened after a day, or haven't used for a month: the island says so, once a day at most", "File trong Kệ file để một ngày chưa mở, hoặc một tháng không dùng: island nhắc, nhiều nhất mỗi ngày một lần"),
        Setting::RainWarn => t("Rain likely within an hour and a half: the island says when, once for each rain", "Sắp có mưa trong 90 phút tới thì island báo giờ mưa, mỗi trận một lần"),
        Setting::DiskWarn => t("A disk with under a tenth (and under 20 GB) free: the island says so, with a button to empty its Recycle Bin", "Ổ còn dưới 10% (và dưới 20 GB) thì island báo, kèm nút đổ Thùng rác của ổ đó"),
        Setting::Nap => t(
            "Left alone for a while, the island shrinks to a little pair of eyes peeking over the edge; point at it or click it and it comes back, click again to open it",
            "Không dùng một lúc thì island thu lại thành đôi mắt nhỏ bé ló ra ở mép trên; chỉ chuột hoặc bấm vào là hiện ra, bấm thêm lần nữa mới mở",
        ),
        Setting::FsLine => t(
            "Over a full-screen video, or a browser filling the screen, the island shrinks to a thin line; put the cursor on it and it comes back",
            "Khi xem video toàn màn hình hoặc lướt web phóng to, island thu lại thành một vạch nhỏ; rê chuột lên là mở xuống",
        ),
        Setting::FsLineGame => t(
            "A full-screen game shrinks the island to a thin line too, instead of hiding it. It opens only while the cursor shows: in a game that hides the cursor (aiming), the line stays a line",
            "Game toàn màn hình cũng thu island thành vạch nhỏ thay vì ẩn hẳn. Chỉ mở khi đang thấy con trỏ chuột: game giấu chuột (lúc ngắm bắn) thì kéo chuột lên cũng không mở",
        ),
        Setting::FsWindowed => t(
            "On: a game played in a window (not full screen) leaves the island up. Off: the island hides once the game's window covers its place",
            "Bật: chơi game ở dạng cửa sổ (không toàn màn hình) thì island vẫn hiện. Tắt: cửa sổ game che chỗ của island thì island ẩn",
        ),
        Setting::FsDynamic => t(
            "Over a full-screen game or video the island stays hidden, but drops down for a moment when something happens (a notification, the volume, an alarm), then hides again. Clicks go on to the game",
            "Khi game hoặc video toàn màn hình, island vẫn ẩn, nhưng có gì mới (thông báo, âm lượng, báo thức) thì nó hiện lên một lát rồi tự ẩn lại. Bấm chuột vẫn vào game, không bị island chặn",
        ),
        Setting::RunAsAdmin => t("Works over apps run as admin (Task Manager, some games); Windows asks once. Afterwards mig starts as admin without asking, so only turn it on if you need it", "Dùng được trên app chạy bằng quyền admin (Task Manager, một số game); Windows hỏi một lần. Sau đó mig tự chạy quyền admin không hỏi lại, nên chỉ bật khi cần"),
        Setting::NotifMode(0) => t("App notifications drop down from the island; click one to open its app", "Thông báo hiện trên island, bấm để mở app"),
        Setting::NotifMode(1) => t("Only the app and how many: what they say stays hidden", "Chỉ hiện tên app và số tin, không hiện nội dung"),
        Setting::NotifMode(_) => t("No notifications on the island", "Không hiện thông báo trên island"),

        Setting::SettingsFolder => t("Show settings.ini in File Explorer", "Mở thư mục và chọn tệp settings.ini"),
        Setting::SettingsReset => t("Back up preferences and restart mig after confirmation", "Sao lưu cài đặt và mở lại mig sau khi xác nhận"),
        Setting::SettingsExport => t("Save every setting to a file, to bring to another PC", "Lưu mọi cài đặt ra file để mang sang máy khác"),
        Setting::SettingsImport => t("Take the settings from a saved file (mig starts over)", "Lấy cài đặt từ file đã lưu (mig sẽ mở lại)"),
        Setting::NotifUnmute => t("Apps turned off with the bell button show again", "Các app đã tắt bằng nút chuông sẽ hiện lại"),
        Setting::Theme(i) => format!("{} · {}", tr("Colors", "Màu"), crate::theme::theme_names()[i.min(crate::theme::THEME_COUNT - 1)]),
        Setting::Accent(0) => t("The theme's own accent", "Màu nhấn của chủ đề"),
        Setting::Accent(_) => t("Buttons, sliders and the wave in this color", "Nút, thanh trượt và sóng theo màu này"),
        Setting::Tone(0) => t("The theme's own background", "Nền của chủ đề"),
        Setting::Tone(_) => t("The island and cards in this tone", "Island và thẻ theo tông này"),
        Setting::Skin(i) => match i {
            crate::theme::SKIN_FLOAT => t("A pill floating a little below the edge", "Viên thuốc lơ lửng cách mép một chút"),
            crate::theme::SKIN_TAB => t("A flat tab with small corners", "Thẻ phẳng, góc bo nhỏ"),
            crate::theme::SKIN_GLOW => t("The notch with a thin glowing rim", "Notch có viền sáng mảnh"),
            _ => t("Hangs from the edge, its sides curving into it", "Treo từ mép, hai bên cong liền vào mép"),
        },
        Setting::Size(i) => format!("{} {}%", tr("Everything at", "Island và chữ cỡ"), i),
        Setting::Minimal => t("When idle only the eyes show, in a small notch", "Lúc nghỉ chỉ còn đôi mắt trong notch nhỏ"),
        Setting::MusicOnly => t("Only music shows here: music apps, and Spotify or YouTube Music on the web; a video in a browser tab doesn't", "Chỉ hiện nhạc: app nghe nhạc, Spotify hay YouTube Music trên web; video trong trình duyệt thì không"),
        Setting::Discord => t("Your Discord profile shows the song, its cover and a link to its video (Discord must be open)", "Hồ sơ Discord hiện bài đang nghe, ảnh bìa và link mở video (cần mở Discord)"),
        Setting::ShutdownIn(_) => t("Choose how long to wait before shutdown","Chọn thời gian chờ trước khi tắt máy"),
        Setting::MusicFx(0) => t("No effect, just the song", "Không có hiệu ứng, chỉ có bài hát"),
        Setting::MusicFx(i) => format!("{} · {}", tr("While music plays", "Khi phát nhạc"), crate::fx::names()[i.min(crate::fx::COUNT - 1)]),
        Setting::FxColor(0) => t("The wave and effect take the album art's color", "Sóng và hiệu ứng lấy màu theo ảnh bìa"),
        Setting::FxColor(_) => t("The wave and effect take the theme's color", "Sóng và hiệu ứng lấy màu theo chủ đề"),
        Setting::Backdrop(0) => t("The island's own color", "Island giữ màu của chủ đề"),
        Setting::Backdrop(i) if i == crate::backdrop::OWN => t("A picture of yours behind the island", "Ảnh của bạn làm nền island"),
        Setting::Backdrop(i) => format!("{} · {}", tr("Background", "Nền"), crate::backdrop::names()[i.min(crate::backdrop::COUNT - 1)]),
        Setting::Liquid(0) => t("No wave: the edge stays straight", "Không có sóng, mép island thẳng"),
        Setting::Liquid(1) => t("A few soft waves, barely moving", "Ít sóng, gợn nhẹ"),
        Setting::Liquid(3) => t("Lots of small waves and drips, deep when it's loud", "Nhiều sóng nhỏ và giọt, nhạc to thì gợn sâu"),
        Setting::Liquid(_) => t("While music plays the edge ripples, a drop follows the cursor", "Khi nghe nhạc mép island gợn sóng, giọt chạy theo chuột"),
        Setting::EyeStyle(crate::eyes::OFF) => t("No eyes: the clock shows instead", "Không có mắt, hiện đồng hồ"),
        Setting::EyeStyle(i) => format!("{} · {}", tr("Eyes", "Mắt"), crate::eyes::style_names()[i]),
        Setting::EyeColor(i) => format!("{} · {}", tr("Eye color", "Màu mắt"), crate::eyes::color_names()[i.min(crate::eyes::CUSTOM)]),
        Setting::EyeBlink(0, _) => t("How fast the eyes close and open", "Thời gian mắt nhắm và mở lại"),
        Setting::EyeBlink(_, 3) => t("Keep the eyes open between reactions", "Tắt chớp mắt tự động"),
        Setting::EyeBlink(..) => t("How often the eyes blink", "Khoảng cách giữa hai lần chớp mắt"),
        Setting::EyeBounce => t("A small bounce to the bass while music plays", "Mắt nhún nhẹ theo tiếng bass khi phát nhạc"),
        Setting::EyeMood(0) => t("Calm: slow blinks, the eyes follow lazily", "Điềm tĩnh: chớp chậm, liếc theo thong thả"),
        Setting::EyeMood(2) => t("Lively: quick blinks, the eyes dart after the cursor", "Lanh lợi: chớp nhanh, liếc theo chuột ngay"),
        Setting::EyeMood(_) => t("Blinks and follows the cursor at a normal pace", "Chớp và liếc theo chuột vừa phải"),
        Setting::RecRegion(false) => t("Records the whole screen the island is on", "Quay cả màn hình đang có island"),
        Setting::RecRegion(true) => t("Drag a box first: only that part is recorded", "Kéo một khung trước, chỉ quay phần đó"),
        Setting::RecFps(i) => format!("{} fps · {}", crate::record::FPS[i.min(crate::record::FPS.len() - 1)], tr("smoother video, bigger file", "càng cao video càng mượt, file càng nặng")),
        Setting::RecWarn(0) => t("Records on without a word", "Quay mà không nhắc gì"),
        Setting::RecWarn(m) => format!("{} {m} {}", tr("A card says how long the video is, every", "Hiện thẻ báo video đã dài bao lâu, mỗi"), tr("min", "phút")),
        Setting::TimerFocus(m) => format!("{} {m} {}", tr("Counts down", "Đếm ngược"), tr("min, then tells you", "phút rồi báo")),
        Setting::TimerBreak(0) => t("No break: the timer stops when the time is up", "Không nghỉ: hết giờ là dừng"),
        Setting::TimerBreak(m) => format!("{} {m} {}", tr("Then a", "Sau đó nghỉ"), tr("min break", "phút")),
        Setting::RecSys => t("Records what the computer plays", "Thu tiếng máy đang phát"),
        Setting::RecMic => t("Records your microphone too", "Thu cả tiếng mic"),
        Setting::Hotkey(keys::HK_TEXT) => t("Drag around text on screen to copy it", "Kéo quanh chữ trên màn hình để copy"),
        Setting::Hotkey(slot) => format!("{} · {}", keys::shortcut_name(slot), tr("Click and press a key", "Bấm rồi nhấn phím muốn gán")),
        Setting::HotkeyRemove(_) => t("Remove this shortcut", "Xóa phím tắt này"),
        Setting::GestureSet(g, i) => format!("{} → {}", keys::gesture_name(g), keys::ACTIONS[i.min(keys::ACTIONS.len() - 1)].name()),
        _ => String::new(),
    }
}

/// While a setting is under the cursor, a card beside the panel shows what it does: a small
/// picture of the island (or the screen) with that setting, and a line about it.
pub(super) fn preview_card(c:&mut Canvas,cx:&Ctx,(x,y,w,h):(f32,f32,f32,f32),a:f32) {
    let Some(hover)=cx.hover else{return};
    let hit=if let Hit::Hint(s)=hover{Hit::Set(s)}else{hover};
    let a=a*cx.hv(hover);
    if a<=0. || h<42. {return}
    let set=preview_of(cx,hit);
    let text=hover_help::describe(set.map(Hit::Set).unwrap_or(hit));
    if text.is_empty(){return}
    let scene=set.filter(|s| !matches!(s,Setting::HomeWide|Setting::PanelWide(_)|Setting::SetSize(_)|Setting::SetGlass(_)|Setting::SetBg(_)|Setting::FsLineApp(_)|Setting::Discord|Setting::DiscordSrc(_)|Setting::DiscordBadge|Setting::DiscordLyrics|Setting::LyricExtra(_)|Setting::EyeBlink(..)|Setting::EyeBounce|Setting::BackdropOwn(_)|Setting::BackdropDel(_)|Setting::TimerFocus(_)|Setting::TimerBreak(_)|Setting::ShutdownIn(_)|Setting::WCity(..)|Setting::PingTarget(_)|Setting::PingAlert(_)));
    let lines=wrap(c,&text,11.5,w-20.,if scene.is_some(){4}else{6});
    let height=lines.len() as f32*15.;
    let picture=if height+84.<=h {scene}else{None};
    let ch=height+if picture.is_some(){84.}else{22.};
    let top=y+(h-ch)/2.;
    c.rrect(x,top,w,ch,12.,WHITE,a*0.065);
    if let Some(s)=picture {
        let (sx,sy)=(x+(w-104.)/2.,top+8.);
        c.fill_vgrad(draw::rrect_path(sx,sy,104.,60.,9.),sy,[88,104,150],a,sy+60.,[44,50,78],a);
        preview_scene(c,cx,s,(sx,sy,104.,60.),a);
    }
    let ty=top+ch-height-3.;
    for (i,line) in lines.iter().enumerate(){
        c.text(line,x+w/2.,ty+i as f32*15.,11.5,0.5,0.5,WHITE,a*0.90);
    }
}

/// A tiny notch hanging from `top`, centered on `mx`.
pub(super) fn mini_notch(c: &mut Canvas, mx: f32, top: f32, w: f32, h: f32, col: Rgb, a: f32) {
    c.fill(draw::hanging_path(mx - w / 2.0, top, w, top + h, (h / 2.0).min(7.0), 3.0), col, a);
}

/// Two small eyes.
pub(super) fn mini_eyes(c: &mut Canvas, mx: f32, my: f32, col: Rgb, a: f32) {
    for s in [-1.0, 1.0] {
        c.rrect(mx + s * 4.0 - 1.4, my - 2.6, 2.8, 5.2, 1.4, col, a);
    }
}

/// A cursor arrow with its tip at (x, y).
pub(super) fn mini_cursor(c: &mut Canvas, x: f32, y: f32, a: f32) {
    let pts = [(x, y), (x, y + 13.0), (x + 3.4, y + 9.8), (x + 6.0, y + 15.0), (x + 8.0, y + 14.0), (x + 5.6, y + 9.0), (x + 9.6, y + 9.0)];
    c.poly(&pts, BLACK, a * 0.6);
    let inner = [(x + 1.0, y + 2.4), (x + 1.0, y + 11.0), (x + 3.6, y + 8.4), (x + 6.4, y + 13.4), (x + 7.0, y + 13.1), (x + 4.6, y + 8.1), (x + 7.6, y + 8.1)];
    c.poly(&inner, WHITE, a);
}

pub(super) fn preview_scene(c: &mut Canvas, cx: &Ctx, s: Setting, (x, y, w, h): (f32, f32, f32, f32), a: f32) {
    use crate::theme;
    let mx = x + w / 2.0;
    let eye = crate::theme::eye_color(crate::eyes::rgb(crate::eyes::color()));
    match s {
        Setting::Studio(crate::studio::Action::Vinyl)=>{
            let cy=y+h/2.;
            c.circle(mx,cy,24.,[20,19,32],a);
            for r in [17.,19.,21.,23.] { c.ring(mx,cy,r,0.6,WHITE,a*0.3,1.); }
            c.fill_vgrad(draw::rrect_path(mx-15.,cy-15.,30.,30.,15.),cy-15.,[255,108,159],a,cy+15.,[113,67,246],a);
            c.circle(mx,cy,3.,WHITE,a);
            c.circle(mx,cy,1.7,BLACK,a);
        }
        Setting::Studio(crate::studio::Action::Slide)=>{
            for (dx,col) in [(7.,[231,113,139]),(67.,[135,112,250])]{
                c.rrect(x+dx,y+15.,30.,30.,6.,col,a);
                c.circle(x+dx+15.,y+30.,10.,BLACK,a*0.55);
                c.circle(x+dx+15.,y+30.,3.,col,a);
            }
            c.line(mx-8.,y+30.,mx+8.,y+30.,1.5,WHITE,a);
            for d in [-5.,5.]{c.line(mx+3.,y+30.+d,mx+8.,y+30.,1.5,WHITE,a);}
        }
        Setting::Lang(vi) => {
            mini_notch(c, mx, y, 74.0, 18.0, BLACK, a);
            c.text(if vi { "Xin chào" } else { "Hello" }, mx, y + 9.0, 10.0, 0.5, 0.5, WHITE, a);
        }
        Setting::HoverMode(hover) => {
            if hover {
                // resting on it: it has opened
                c.fill(draw::hanging_path(mx - 38.0, y, 76.0, y + 40.0, 10.0, 3.0), BLACK, a);
                for i in 0..3 {
                    c.rrect(mx - 28.0, y + 10.0 + i as f32 * 8.0, 40.0 - i as f32 * 8.0, 3.0, 1.5, WHITE, a * 0.35);
                }
                mini_cursor(c, mx + 14.0, y + 22.0, a);
            } else {
                mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
                mini_eyes(c, mx, y + 7.0, eye, a);
                c.circle(mx + 4.0, y + 18.0, 7.0, WHITE, a * 0.25);
                c.circle(mx + 4.0, y + 18.0, 4.0, WHITE, a * 0.35);
                mini_cursor(c, mx + 4.0, y + 18.0, a);
            }
        }
        Setting::Dock(false) => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
        }
        Setting::Dock(true) => {
            c.rrect(x, y + h - 11.0, w, 11.0, 0.0, [24, 26, 34], a);
            c.rrect(x + 8.0, y + h - 11.0, w - 16.0, 0.5, 0.0, WHITE, a * 0.1);
            for i in 0..4 {
                c.rrect(mx + 6.0 + i as f32 * 8.0, y + h - 8.0, 5.0, 5.0, 1.0, WHITE, a * 0.4);
            }
            c.rrect(mx - 40.0, y + h - 9.0, 36.0, 7.0, 3.5, BLACK, a);
            mini_eyes(c, mx - 22.0, y + h - 5.5, eye, a * 0.9);
        }
        Setting::Align(i) => {
            let at = match i {
                0 => x + 26.0,
                2 => x + w - 26.0,
                _ => mx,
            };
            mini_notch(c, at, y, 40.0, 13.0, BLACK, a);
            mini_eyes(c, at, y + 6.5, eye, a);
        }
        Setting::Notif | Setting::NotifMode(_) | Setting::NotifUnmute => {
            c.fill(draw::hanging_path(mx - 40.0, y, 80.0, y + 26.0, 10.0, 3.0), BLACK, a);
            c.circle(mx - 26.0, y + 13.0, 6.0, [90, 170, 255], a);
            c.rrect(mx - 16.0, y + 8.0, 44.0, 3.5, 1.7, WHITE, a * 0.8);
            c.rrect(mx - 16.0, y + 15.0, 30.0, 3.0, 1.5, WHITE, a * 0.4);
        }
        Setting::Autostart => {
            mini_notch(c, mx, y, 40.0, 12.0, BLACK, a);
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                c.rrect(mx + dx * 6.0 - 5.0, y + 36.0 + dy * 6.0 - 5.0, 10.0, 10.0, 1.5, [120, 190, 255], a);
            }
        }
        Setting::Capture => {
            mini_notch(c, mx, y + 0.0, 40.0, 12.0, BLACK, a * if cx.settings.2 { 1.0 } else { 0.5 });
            // a viewfinder around the screen
            for (cx_, cy_, dx, dy) in [(x + 6.0, y + 6.0, 1.0, 1.0), (x + w - 6.0, y + 6.0, -1.0, 1.0), (x + 6.0, y + h - 6.0, 1.0, -1.0), (x + w - 6.0, y + h - 6.0, -1.0, -1.0)] {
                c.polyline(&[(cx_, cy_ + 9.0 * dy), (cx_, cy_), (cx_ + 9.0 * dx, cy_)], 1.6, WHITE, a * 0.85);
            }
            c.circle(mx, y + 38.0, 5.0, RED, a);
        }
        Setting::DragLock => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
            ic(c, '\u{E72E}', "L", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::AutoRestart => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E72C}', "R", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::AutoUpdate => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, crate::remind::IC_UPDATE, "U", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Tips => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E82F}', "T", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::ShelfRemind => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E8B7}', "F", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::RainWarn => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, crate::IC_RAIN, "R", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::DiskWarn => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, crate::IC_DISK, "D", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Nap => {
            // the small island: just its two eyes
            c.rrect(mx - 16.0, y, 32.0, 12.0, 6.0, BLACK, a);
            c.circle(mx - 5.0, y + 5.0, 1.8, WHITE, a);
            c.circle(mx + 5.0, y + 5.0, 1.8, WHITE, a);
        }
        Setting::FsLine => {
            // a browser filling the screen, its tabs along the top, the island a line over them
            c.rrect(mx - 40.0, y + 4.0, 80.0, 50.0, 4.0, WHITE, a * 0.2);
            for i in 0..3 {
                c.rrect(mx - 36.0 + i as f32 * 24.0, y + 7.0, 20.0, 6.0, 2.0, WHITE, a * 0.35);
            }
            c.rrect(mx - 9.0, y, 18.0, 3.0, 1.5, WHITE, a * 0.95);
        }
        Setting::FsLineGame => {
            // a game filling the screen (a crosshair in it), the island a line at its top
            c.rrect(mx - 40.0, y + 4.0, 80.0, 50.0, 4.0, WHITE, a * 0.2);
            c.rrect(mx - 6.0, y + 28.5, 12.0, 1.5, 0.75, WHITE, a * 0.6);
            c.rrect(mx - 0.75, y + 23.0, 1.5, 12.0, 0.75, WHITE, a * 0.6);
            c.rrect(mx - 9.0, y, 18.0, 3.0, 1.5, WHITE, a * 0.95);
        }
        Setting::FsWindowed => {
            // a game window on the screen, the island above it
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            c.rrect(mx - 26.0, y + 22.0, 52.0, 30.0, 4.0, WHITE, a * 0.25);
            c.rrect(mx - 26.0, y + 22.0, 52.0, 6.0, 3.0, WHITE, a * 0.45);
            ic(c, '\u{E7FC}', "G", mx, y + 40.0, 14.0, WHITE, a * 0.9);
        }
        Setting::FsDynamic => {
            // the screen filled by a game, the island dropping in with a notification
            c.rrect(x + 6.0, y + 2.0, w - 12.0, h - 8.0, 4.0, WHITE, a * 0.18);
            ic(c, '\u{E7FC}', "G", mx, y + 40.0, 16.0, WHITE, a * 0.5);
            c.fill(draw::hanging_path(mx - 34.0, y + 2.0, 68.0, y + 22.0, 9.0, 3.0), BLACK, a);
            c.circle(mx - 22.0, y + 12.0, 4.5, [90, 170, 255], a);
            c.rrect(mx - 13.0, y + 10.5, 36.0, 3.0, 1.5, WHITE, a * 0.8);
        }
        Setting::RunAsAdmin => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            ic(c, '\u{E7EF}', "A", mx, y + 36.0, 16.0, WHITE, a * 0.9);
        }
        Setting::Theme(i) => {
            let p = &theme::theme_palette(i);
            // dodge the base colors the canvas remaps, like the swatches do
            let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) { [col[0], col[1], col[2] ^ 1] } else { col };
            c.fill_hgrad(draw::hanging_path(mx - 40.0, y, 80.0, y + 46.0, 12.0, 3.0), mx - 40.0, raw(p.sides[0]), mx + 40.0, raw(p.sides[1]), a);
            c.rrect(mx - 30.0, y + 8.0, 60.0, 16.0, 6.0, raw(p.card), a);
            c.rrect(mx - 24.0, y + 14.5, 26.0, 3.0, 1.5, raw(p.fg), a * 0.9);
            c.circle(mx + 20.0, y + 16.0, 4.0, raw(p.accent), a);
            c.rrect(mx - 30.0, y + 30.0, 60.0, 8.0, 4.0, raw(p.card), a);
            c.rrect(mx - 30.0, y + 30.0, 34.0, 8.0, 4.0, raw(p.accent), a);
        }
        Setting::Skin(i) => {
            let (w0, h0) = (64.0, 18.0);
            match i {
                theme::SKIN_FLOAT => c.rrect(mx - w0 / 2.0, y + 5.0, w0, h0, h0 / 2.0, BLACK, a),
                theme::SKIN_TAB => c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 3.0, 0.0), BLACK, a),
                _ => {
                    c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 8.0, 4.0), BLACK, a);
                    if i == theme::SKIN_GLOW {
                        let rim = draw::hanging_path(mx - w0 / 2.0 + 0.5, y, w0 - 1.0, y + h0 - 0.5, 8.0, 4.0);
                        c.stroke_vgrad(rim, 1.3, y + 1.0, GREEN, 0.0, y + h0, GREEN, 0.95);
                    }
                }
            }
            let ey = if i == theme::SKIN_FLOAT { y + 5.0 + h0 / 2.0 } else { y + h0 / 2.0 };
            mini_eyes(c, mx, ey, eye, a);
        }
        Setting::Size(i) => {
            let k = i as f32 / 115.0;
            let (w0, h0) = (48.0 * k, 15.0 * k);
            mini_notch(c, mx, y, w0, h0, BLACK, a);
            mini_eyes(c, mx - w0 * 0.22, y + h0 / 2.0, eye, a);
            c.text("9:41", mx + w0 * 0.2, y + h0 / 2.0, 7.0 * k, 0.5, 0.5, WHITE, a);
        }
        Setting::MusicOnly => {
            // two players: the music app shows, the browser tab is crossed out
            mini_notch(c, mx, y, 84.0, 20.0, BLACK, a);
            c.rrect(mx - 34.0, y + 5.0, 10.0, 10.0, 2.5, cx.accent, a);
            c.text(tr("Music app", "App nhạc"), mx - 20.0, y + 10.0, 8.5, 0.0, 0.5, WHITE, a);
            c.rrect(mx - 40.0, y + 30.0, 80.0, 18.0, 6.0, WHITE, a * 0.2);
            c.text(tr("Browser video", "Video trình duyệt"), mx, y + 39.0, 8.5, 0.5, 0.5, WHITE, a * 0.6);
            c.polyline(&[(mx - 36.0, y + 46.0), (mx + 36.0, y + 32.0)], 1.4, [255, 90, 90], a);
        }
        Setting::MusicFx(i) | Setting::FxColor(i) => {
            let (fxi, col) = match s {
                Setting::MusicFx(_) => (i, if cx.music.color == 1 { crate::theme::map(crate::theme::BASE_ACCENT) } else { cx.accent }),
                _ => (if cx.music.fx == 0 { 1 } else { cx.music.fx }, if i == 1 { crate::theme::map(crate::theme::BASE_ACCENT) } else { cx.accent }),
            };
            let (w0, h0) = (96.0, 34.0);
            let body = draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 12.0, 3.0);
            c.fill(body.clone(), BLACK, a);
            c.rrect(mx - w0 / 2.0 + 12.0, y + 9.0, 14.0, 14.0, 3.0, cx.accent, a * 0.9);
            c.rrect(mx - 12.0, y + 11.0, 36.0, 3.0, 1.5, WHITE, a * 0.7);
            c.rrect(mx - 12.0, y + 18.0, 24.0, 2.5, 1.2, WHITE, a * 0.4);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| (d.as_millis() % 100_000) as f32 / 1000.0);
            let f = crate::fx::Frame { body: body.as_ref(), rect: (mx - w0 / 2.0, y, w0, h0), r: 12.0, edge: y + h0, dir: 1.0, color: col, t, level: 0.6, beat: 0.8, a };
            crate::fx::draw(c, fxi, &f);
        }
        Setting::Backdrop(i) => {
            let (w0, h0) = (100.0, 44.0);
            let body = draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 14.0, 3.0);
            c.fill(body.clone(), BLACK, a);
            let m = cx.info.media.as_ref();
            let key = m.map(|m| format!("{}|{}", m.title, m.artist)).unwrap_or_default();
            if let Some(pm) = crate::backdrop::get(i, m.and_then(|m| m.cover.as_deref().map(|v| v.as_slice())), &key, cx.accent, &cx.music.file) {
                c.fill_pixmap(body, &pm, (mx - w0 / 2.0, y, w0, h0), a);
            } else if i == crate::backdrop::OWN {
                // no picture yet: just say so
                c.text(tr("Pick a picture", "Chọn ảnh…"), mx, y + h0 / 2.0, 9.5, 0.5, 0.5, WHITE, a * 0.7);
                return;
            }
            c.rrect(mx - w0 / 2.0 + 14.0, y + 13.0, 16.0, 16.0, 3.0, cx.accent, a);
            c.rrect(mx - 10.0, y + 16.0, 40.0, 3.0, 1.5, WHITE, a * 0.85);
            c.rrect(mx - 10.0, y + 23.0, 26.0, 2.5, 1.2, WHITE, a * 0.55);
        }
        Setting::Minimal => {
            mini_notch(c, mx, y, 28.0, 13.0, BLACK, a);
            mini_eyes(c, mx, y + 6.5, eye, a);
        }
        Setting::Liquid(lv) => {
            let (w0, h0) = (84.0, 16.0);
            let acc = cx.accent;
            let deep = mix_rgb(BLACK, acc, 0.3);
            c.fill(draw::hanging_path(mx - w0 / 2.0, y, w0, y + h0, 8.0, 3.0), BLACK, a);
            let mut pts = vec![(mx - w0 / 2.0 + 8.0, y + h0 - 2.0)];
            for j in 0..=40 {
                let u = j as f32 / 40.0;
                let px = mx - w0 / 2.0 + 8.0 + u * (w0 - 16.0);
                let ends = (u.min(1.0 - u) * 8.0).min(1.0);
                // more waves at higher levels, none when off
                let (k, d) = match lv {
                    0 => (0.0, 0.0),
                    1 => (14.0, 1.2),
                    3 => (52.0, 2.6),
                    _ => (31.0, 1.8),
                };
                let bump = if lv == 0 { 0.0 } else { (d + d * 0.9 * (u * k).sin() + 7.0 * (-((u - 0.6) / 0.07).powi(2)).exp()) * ends };
                pts.push((px, y + h0 + bump.max(0.0)));
            }
            pts.push((mx + w0 / 2.0 - 8.0, y + h0 - 2.0));
            c.poly(&pts, deep, a);
            c.polyline(&pts[1..pts.len() - 1], 1.1, acc, a * 0.9);
            c.rrect(mx - w0 / 2.0 + 8.0, y + 5.0, 10.0, 7.0, 2.0, acc, a * 0.8);
            c.rrect(mx - 14.0, y + 7.5, 30.0, 2.5, 1.2, WHITE, a * 0.7);
        }
        Setting::EyeStyle(i) | Setting::EyeColor(i) => {
            let (style, color) = match s {
                Setting::EyeStyle(_) => (i, crate::eyes::color()),
                _ => (crate::eyes::style(), i),
            };
            c.fill(draw::hanging_path(mx - 34.0, y, 68.0, y + 30.0, 12.0, 3.0), BLACK, a);
            if style == crate::eyes::OFF {
                c.text("9:41", mx, y + 15.0, 11.0, 0.5, 0.5, WHITE, a);
            } else {
                let e = crate::eyes::Eyes { look: (0.0, 0.0), blink: 0.0, mood: crate::eyes::Mood::Normal, charging: false, t: 0.0 };
                crate::eyes::draw_as(c, e, mx, y + 15.0, a, style, color);
            }
        }
        Setting::EyeMood(i) => {
            c.fill(draw::hanging_path(mx - 34.0, y, 68.0, y + 30.0, 12.0, 3.0), BLACK, a);
            // the eyes glance toward a cursor, further the livelier they are
            let look = [0.35, 0.7, 1.0][i.min(2)];
            let e = crate::eyes::Eyes { look: (look, 0.4), blink: 0.0, mood: crate::eyes::Mood::Normal, charging: false, t: 0.0 };
            crate::eyes::draw(c, e, mx, y + 15.0, a);
            mini_cursor(c, mx + 30.0, y + 36.0, a);
        }
        Setting::RecRegion(region) => {
            if region {
                c.rrect(mx - 26.0, y + 14.0, 52.0, 32.0, 2.0, WHITE, a * 0.12);
                let (l, t, r, b) = (mx - 26.0, y + 14.0, mx + 26.0, y + 46.0);
                c.polyline(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.4, RED, a);
            } else {
                let (l, t, r, b) = (x + 3.0, y + 3.0, x + w - 3.0, y + h - 3.0);
                c.polyline(&[(l, t), (r, t), (r, b), (l, b), (l, t)], 1.6, RED, a);
            }
            c.circle(x + 10.0, y + 10.0, 3.0, RED, a);
        }
        Setting::RecFps(i) => {
            let f = crate::record::FPS[i.min(crate::record::FPS.len() - 1)];
            c.text(&format!("{f}"), mx, y + h / 2.0 - 4.0, 22.0, 0.5, 0.5, WHITE, a);
            c.text("fps", mx, y + h / 2.0 + 16.0, 10.0, 0.5, 0.5, WHITE, a * 0.6);
        }
        Setting::RecWarn(m) => {
            c.circle(mx, y + 16.0, 6.0, RED, a * if m == 0 { 0.35 } else { 1.0 });
            let t = if m == 0 { tr("Off", "Tắt").to_string() } else { format!("{m} {}", tr("min", "phút")) };
            c.text(&t, mx, y + 38.0, 14.0, 0.5, 0.5, WHITE, a);
        }
        Setting::RecSys => ic(c, IC_VOL, "V", mx, y + h / 2.0, 22.0, WHITE, a),
        Setting::RecMic => ic(c, '\u{E720}', "M", mx, y + h / 2.0, 22.0, WHITE, a),
        Setting::Hotkey(slot) => {
            let keys = crate::keys::name(cx.hotkeys[slot.min(cx.hotkeys.len() - 1)]);
            let kw = c.text_width(&keys, 11.0) + 16.0;
            c.rrect(mx - kw / 2.0, y + h / 2.0 - 11.0, kw, 22.0, 6.0, WHITE, a * 0.9);
            c.text(&keys, mx, y + h / 2.0, 11.0, 0.5, 0.5, BLACK, a);
        }
        Setting::GestureSet(g, _) => {
            mini_notch(c, mx, y, 46.0, 14.0, BLACK, a);
            mini_eyes(c, mx, y + 7.0, eye, a);
            // which button: the mouse, with that button lit
            let (bx, by) = (mx, y + 36.0);
            c.rrect(bx - 8.0, by - 11.0, 16.0, 22.0, 8.0, WHITE, a * 0.85);
            let lit = match g {
                0 => (bx - 7.0, 6.0),
                1 => (bx - 1.5, 3.0),
                _ => (bx + 1.0, 6.0),
            };
            c.rrect(lit.0, by - 10.0, lit.1, 8.0, 2.0, crate::theme::BASE_ACCENT, a);
            c.rrect(bx - 0.4, by - 11.0, 0.8, 9.0, 0.4, BLACK, a * 0.4);
        }
        _ => {}
    }
}
