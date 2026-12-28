//! Hover descriptions for controls without an island illustration.
use super::*;
use crate::studio::Action::*;

pub(crate) fn describe(hit: Hit) -> String {
    if let Hit::Hint(s) = hit {
        return describe(Hit::Set(s));
    }
    let s = match hit {
        Hit::Set(s) => s,
        _ => {
            return match hit {
                Hit::EyeTune(i) => [
                    tr("Red intensity", "Độ đậm màu đỏ"),
                    tr("Green intensity", "Độ đậm màu xanh lá"),
                    tr("Blue intensity", "Độ đậm màu xanh dương"),
                ][i.min(2) as usize],
                Hit::EyeShape(i) => [
                    tr("Adjust eye width", "Kéo để chỉnh độ rộng của mắt"),
                    tr("Adjust eye height", "Kéo để chỉnh độ cao của mắt"),
                    tr("Round the corners", "Kéo để bo tròn các góc mắt"),
                    tr(
                        "Move the eyes closer or apart",
                        "Kéo để chỉnh khoảng cách giữa hai mắt",
                    ),
                ][i.min(3) as usize],
                Hit::ThemeTune(2) => tr(
                    "Adjust background brightness",
                    "Kéo để chỉnh độ sáng của nền",
                ),
                Hit::ThemeTune(_) => tr(
                    "Choose a color for this end of the gradient",
                    "Chọn màu cho một đầu của dải màu nền",
                ),
                Hit::RecVol(true) => tr(
                    "Set microphone volume in recordings",
                    "Chỉnh âm lượng mic trong bản ghi",
                ),
                Hit::RecVol(false) => tr(
                    "Adjust system audio in recordings",
                    "Chỉnh âm lượng máy trong bản ghi",
                ),
                Hit::RecFolder => tr("Open the recording folder", "Mở thư mục lưu video đã quay"),
                Hit::UpdateCheck => tr(
                    "Check for a newer version of mig",
                    "Kiểm tra phiên bản mig mới",
                ),
                Hit::Update => tr("Install the available update", "Cài phiên bản mig mới"),
                Hit::Report => tr("Copy a bug report (version, Windows, screen, crash log) and open GitHub to paste it",
                    "Chép thông tin lỗi (phiên bản, Windows, màn hình, nhật ký lỗi) rồi mở GitHub để dán vào"),
                Hit::Desk(1)=>tr("Edit and convert text on this PC","Chỉnh và chuyển đổi văn bản ngay trên máy"),
                Hit::Desk(2)=>tr("View actions and recover local copies for 48 hours","Xem thao tác và khôi phục bản sao trên máy trong 48 giờ"),
                Hit::TextTool(0)=>tr("Send the selection or whole text to Google Translate. Ctrl+Z undoes the translation.","Dịch phần đã chọn hoặc cả ô bằng Google Dịch. Nhấn Ctrl+Z để hoàn tác."),
                Hit::TextTool(21)=>tr("Choose the source language","Chọn ngôn ngữ gốc"),
                Hit::TextTool(22)=>tr("Choose the target language","Chọn ngôn ngữ muốn dịch sang"),
                Hit::TextTool(23)=>tr("Swap languages","Đảo chiều dịch"),
                Hit::TextTool(24)=>tr("Fix text typed with the wrong Russian or English keyboard layout","Sửa chữ gõ nhầm bàn phím Nga hoặc Anh"),
                Hit::TextTool(1)=>tr("Write Russian letters in Latin script","Phiên âm chữ Nga sang chữ Latin"),
                Hit::TextTool(19)=>tr("Pause or resume history. Expired copies are still removed.","Tạm dừng hoặc tiếp tục ghi lịch sử. Bản sao hết hạn vẫn được dọn."),
                Hit::TextTool(20)=>tr("Back to text","Trở về văn bản"),
                Hit::TextTool(op @ 0..=16)=>super::text_tool_name(op),
                Hit::WidgetChip(_) => tr("Drag to move this widget page", "Kéo để đổi vị trí trang Widget"),
                Hit::Extra(0) => tr("Hide mig in supported captures. Pause notifications, phone screenshots and clipboard sharing.", "Ẩn mig khi phần mềm quay hỗ trợ. Tạm ngừng thông báo, ảnh màn hình và gửi clipboard."),
                Hit::Extra(1) => tr("Uses the local clock. Choosing a theme turns this off.", "Theo giờ máy. Tự tắt khi bạn chọn giao diện."),
                Hit::Extra(2) => tr("Uses calendar notes containing birthday, Christmas and New Year dates.", "Dùng ghi chú có chữ sinh nhật, ngày Giáng sinh và Tết."),
                Hit::Extra(3) => tr("Check less often while still and free text caches after one minute", "Giảm lần kiểm tra khi nghỉ, giải phóng bộ nhớ đệm chữ sau một phút"),
                Hit::Extra(4) => tr("Alert at 20% on supported phones", "Báo khi pin còn 20% trên điện thoại hỗ trợ"),
                Hit::Extra(10) => tr("Cycle the corner radius of the open island","Bấm để đổi độ bo góc của bảng mig khi mở"),
                Hit::Extra(11) => tr("Change motion speed. Windows reduced motion takes priority.","Đổi tốc độ hiệu ứng. Ưu tiên tuỳ chọn giảm chuyển động của Windows."),
                Hit::Extra(13) => tr("Each tab-bar icon in its own color. Off: all white.","Mỗi icon trên thanh tab một màu. Tắt thì tất cả màu trắng."),
                Hit::Extra(14) => tr("Put every icon back in its set's color","Trả mọi icon về màu của bộ đang chọn"),
                Hit::Extra(TAB_SET_HIT..) => tr("Use these colors for all the icons", "Dùng bộ màu này cho mọi icon"),
                Hit::Extra(20..=39) => tr("Click for the next color. Back to its own color after a round.","Bấm để đổi sang màu kế tiếp. Hết một vòng thì về màu ban đầu."),
                Hit::Extra(12) => tr("Some sharing apps have no detectable indicator. Use manual privacy for sensitive calls.","Có ứng dụng không báo đang chia sẻ. Bật riêng tư thủ công khi cần giữ kín."),
                Hit::Extra(5) => tr("Save a local text file without crash logs or account details", "Lưu tệp trên máy, bỏ nhật ký lỗi và thông tin tài khoản"),
                Hit::Extra(6) => tr("Ring connected pages that allowed sound for eight seconds", "Đổ chuông 8 giây trên các máy đang kết nối đã cho phép"),
                Hit::Extra(7) => tr("Stop phone connections until you turn them back on", "Tắt kết nối điện thoại đến khi bạn bật lại"),
                Hit::Extra(8) => tr("All phones must scan the new QR code", "Tất cả điện thoại sẽ phải quét lại mã QR"),
                Hit::Extra(9) => tr("Show or hide the last ten files in this session", "Ẩn hoặc hiện 10 tệp gần nhất trong phiên này"),
                Hit::Disconnect(_) => tr("End this session without changing the pairing code", "Ngắt phiên này và giữ nguyên mã ghép đôi"),
                Hit::UpdateManual => tr("Download the installer from GitHub", "Tải bộ cài từ GitHub"),
                Hit::CtrlChip(_) | Hit::TabChip(_) => tr(
                    "Drag to reorder. Click to hide or show.",
                    "Kéo để đổi vị trí. Bấm để ẩn hoặc hiện.",
                ),
                Hit::SetSearch => tr(
                    "Search settings with Ctrl+F",
                    "Tìm nhanh một cài đặt bằng Ctrl+F",
                ),
                Hit::SetSearchClear => tr("Clear the search", "Xóa từ khóa tìm kiếm"),
                Hit::SetResult(..) => tr("Jump to this setting", "Mở trang và cuộn đến mục này"),
                Hit::GreetingReplay => tr("Play greeting", "Xem lời chào"),
                Hit::Calendar(None) => tr("Today", "Về hôm nay"),
                Hit::Calendar(Some(_)) => tr("Select date", "Chọn ngày"),
                Hit::CalendarPin(_) => tr("Set countdown widget", "Ghim vào widget đếm ngược"),
                Hit::CalendarRepeat(_) => tr("Once, every year (birthday) or every lunar year", "Một lần, hằng năm (sinh nhật) hoặc hằng năm theo âm lịch (giỗ)"),
                Hit::WEdit(crate::calendar::EDIT) => tr("Enter to save, clear to remove", "Enter để lưu, xóa hết chữ để bỏ tên"),
                Hit::AlarmDay(_) => tr("Choose repeat days", "Chọn ngày lặp"),
                Hit::AlarmTone(_) => tr("Choose a sound", "Chọn tiếng chuông"),
                Hit::AlarmStill(false) => tr("The words run across the screen", "Chữ chạy ngang màn hình khi reo"),
                Hit::AlarmStill(true) => tr("The words stand in the middle of the screen", "Chữ hiện lên và đứng yên giữa màn hình khi reo"),
                Hit::AlarmDelay(_) => tr("Snooze length", "Thời gian báo lại"),
                Hit::LoveAside(crate::together::WIPE) => tr("Delete the love count (asks for the password)", "Xoá đếm ngày yêu (hỏi mật khẩu trước)"),
                Hit::LovePic(_) => tr("Choose a picture", "Chọn ảnh"),
                Hit::LoveCall => tr("What you two call each other", "Đổi cách xưng hô: anh – em, vợ – chồng…"),
                Hit::LovePhoto => tr("A picture of the count to post: saved in Screenshots, and copied", "Ảnh kỷ niệm để đăng: lưu ở Ảnh chụp màn hình và copy sẵn"),
                Hit::LoveShot(crate::love_pic::PICK) => tr("Send a picture, or a drawing in letters that move", "Gửi ảnh, hoặc hình chữ biết chuyển động"),
                Hit::LoveShot(crate::love_pic::SAVE) => tr("Into Downloads\\mig", "Lưu vào thư mục Downloads\\mig"),
                Hit::LoveTouch(what @ crate::love::KISS..=crate::love::MISS) => {
                    let all = crate::love::touches((0, 0, 0)).1[what as usize - 1];
                    return format!("{all} {}", tr("so far", "lần tới giờ"));
                }
                Hit::LoveTouch(crate::love::WORDS) => tr("Sweet words to copy and send", "Lời yêu để chép và gửi"),
                Hit::LoveTouch(crate::love::SONG) => tr("Send the song that plays now", "Gửi bài đang phát cho người ấy"),
                Hit::LoveMoods(true) => tr("How you feel today: your love sees it beside your name", "Tâm trạng hôm nay: người ấy thấy cạnh tên bạn"),
                Hit::LoveMood(mood) => crate::love::mood_name(mood).map_or("", |m| m.1),
                Hit::LoveTouch(crate::love::IDEA) => tr("Something to do together, something to eat, a question", "Rủ đi chơi, chọn món ăn, hỏi nhau một câu"),
                Hit::LoveTouch(crate::love::EAT) => tr("Can't decide what to eat? mig picks", "Không biết ăn gì? Để mig chọn"),
                Hit::LoveTouch(crate::love::ASK) => tr("A question to know each other better", "Một câu hỏi để hiểu nhau hơn"),
                Hit::LoveTouch(crate::love::OWN) => tr("Write it in your own words", "Tự viết một câu gửi người ấy"),
                Hit::LoveLog(_) => tr("What went between you two", "Xem lại tin nhắn của hai người"),
                Hit::LoveWipeDays => tr("There is no way back", "Không lấy lại được"),
                Hit::LoveSaid(_) => tr("Read it whole, reply", "Đọc cả tin, trả lời"),
                Hit::LoveUnit => tr("Click: in weeks, months, hours", "Bấm để đổi ra tuần, tháng, giờ"),
                Hit::LoveDays(true) => tr("First kiss, birthdays, the wedding…", "Nụ hôn đầu, sinh nhật, ngày cưới…"),
                Hit::WEdit(crate::love::NEW_DAY) => tr("Pick the day in the calendar, or type it too: First kiss 20/3/2023", "Chọn ngày trên lịch, hoặc gõ luôn: Nụ hôn đầu 20/3/2023"),
                Hit::LoveMode(1) => tr("Count the days single", "Đếm ngày độc thân"),
                Hit::LoveMode(_) => tr("Count the days together", "Đếm ngày bên nhau"),
                Hit::WEdit(crate::love::BOND) => tr("Lovers, married, or your own words", "Người yêu, vợ chồng, hoặc tự gõ; chỉnh cách xưng hô"),
                Hit::WEdit(crate::love::CALL_ME | crate::love::CALL_YOU) => tr("What you two call each other", "Gõ cách xưng hô của riêng hai người"),
                Hit::LoveDayDel(_) => tr("Remove this day", "Xoá ngày này"),
                Hit::LoveLink(true) => tr("Join with your love: a kiss here shows on their phone or computer", "Nối với người ấy: hôn bên này, điện thoại hay máy bên kia hiện lên"),
                Hit::LovePin => tr("The count stays beside the clock on the closed island", "Số ngày nằm cạnh đồng hồ khi island thu gọn"),
                Hit::Noise(_) => tr("Plays until you turn it off, or until “stop music in…” does", "Phát đến khi bạn tắt, hoặc đến giờ hẹn dừng nhạc"),
                Hit::Pomodoro => tr("Four 25-minute rounds with 5-minute breaks", "4 vòng tập trung 25 phút, nghỉ 5 phút giữa các vòng"),
                Hit::AlarmStep(true) => tr("Move alarm later", "Chỉnh báo thức muộn hơn"),
                Hit::AlarmStep(false) => tr("Move alarm earlier", "Chỉnh báo thức sớm hơn"),
                Hit::AlarmAdd => tr("Add alarm (up to 5)", "Thêm báo thức (tối đa 5)"),
                Hit::AlarmDel => tr("Delete the selected alarm", "Xoá báo thức đang chọn"),
                Hit::AlarmSlot(_) => tr("Select an alarm to edit", "Chọn báo thức để chỉnh giờ và tên"),
                Hit::AlarmToggle => tr(
                    "Enable or disable the daily alarm",
                    "Bật hoặc tắt báo thức hằng ngày",
                ),
                Hit::AlarmLabel => tr("Edit the alarm message", "Đặt lời nhắc khi báo thức reo"),
                Hit::Break(0) => tr("Stop break reminders", "Tắt nhắc nghỉ mắt"),
                Hit::Break(_) => tr(
                    "Choose the interval between breaks",
                    "Chọn khoảng thời gian giữa hai lần nhắc nghỉ mắt",
                ),
                Hit::Nudge(0, 0) => tr("Stop water reminders", "Tắt nhắc uống nước"),
                Hit::Nudge(_, 0) => tr("Stop stand-up reminders", "Tắt nhắc đứng dậy"),
                Hit::Nudge(0, _) => tr("Minutes of use between water reminders (time away counts as a break)", "Số phút dùng máy giữa hai lần nhắc uống nước (rời máy tính là nghỉ)"),
                Hit::Nudge(..) => tr("Minutes of use between stand-up reminders (time away counts as a break)", "Số phút dùng máy giữa hai lần nhắc đứng dậy (rời máy tính là nghỉ)"),
                Hit::Phone => tr(
                    "Allow your phone to control mig",
                    "Bật hoặc tắt điều khiển từ điện thoại",
                ),
                Hit::PhoneRelay => tr(
                    "For 4G, wait for the green dot before pairing",
                    "Dùng 4G thì chờ chấm xanh rồi quét mã QR",
                ),
                Hit::PhoneKey => tr("Replace the pairing code", "Tạo mã ghép nối mới"),
                Hit::WEdit(N_ALARM) => tr("Enter the alarm time", "Nhập giờ báo thức"),
                Hit::WEdit(_) => tr(
                    "Click to edit. Press Enter to save.",
                    "Bấm để nhập giá trị. Nhấn Enter để lưu.",
                ),
                Hit::WPin(_) => tr("Pin or unpin this widget", "Ghim hoặc bỏ ghim tiện ích"),
                Hit::WWatch(true) => tr("Reset stopwatch", "Đặt lại đồng hồ bấm giờ"),
                Hit::WWatch(false) => tr("Start or pause stopwatch", "Chạy hoặc tạm dừng đồng hồ"),
                Hit::WWater(_) => tr(
                    "Adjust today's glass count",
                    "Chỉnh số cốc nước đã uống hôm nay",
                ),
                Hit::WCopyIp => tr("Copy IP address", "Sao chép địa chỉ IP"),
                Hit::WUsageDays(_) => tr(
                    "Choose a reporting period",
                    "Chọn khoảng thời gian thống kê",
                ),
                Hit::WUsageReport => tr("View the usage report", "Xem báo cáo sử dụng"),
                Hit::AppLimit(_) => tr("Click to set how long you want to use it a day", "Bấm để đặt mỗi ngày dùng tối đa bao lâu"),
                Hit::WEndApp(_) => tr(
                    "Close this app. Save your work first.",
                    "Đóng ứng dụng này. Hãy lưu công việc trước.",
                ),
                Hit::WAppSort(_) => {
                    tr("Change application sort order", "Đổi cách sắp xếp ứng dụng")
                }
                _ => "",
            }
            .into();
        }
    };
    match s {
        Setting::Studio(action) => match action {
            Modes => tr("Calm down by itself while you play, work or watch a film", "Tự dịu lại khi bạn chơi game, làm việc hoặc xem phim"),
            ModeCalm(_) => tr("No music wave, effects or spinning disc in this mode", "Tắt sóng nhạc, hiệu ứng và đĩa quay ở chế độ này"),
            ModeQuiet(_) => tr("Notifications go to the history without popping up; alarms still ring", "Thông báo chỉ vào Lịch sử, không bật lên; báo thức vẫn kêu"),
            Saver(0) => tr("Save power while the laptop runs on its battery", "Tự tiết kiệm khi laptop chạy bằng pin"),
            Saver(1) => tr("Fewer frames, effects and readings all the time", "Luôn giảm khung hình, hiệu ứng và số lần đọc"),
            Saver(_) => tr("Full effects on battery too", "Giữ đủ hiệu ứng cả khi dùng pin"),
            Vinyl => tr(
                "Spin album art during playback. A cover is required.",
                "Đĩa xoay khi phát nhạc và dừng khi tạm dừng. Cần bài có ảnh bìa.",
            ),
            Slide => tr(
                "Previous and next slide the cover in opposite directions.",
                "Bấm bài trước hoặc bài sau để bìa trượt theo hai hướng khác nhau.",
            ),
            Pin(0) => tr(
                "Keep this style and color on the left eye.",
                "Gán kiểu và màu đang chọn cho mắt trái.",
            ),
            Pin(1) => tr(
                "Keep this style and color on the right eye.",
                "Gán kiểu và màu đang chọn cho mắt phải.",
            ),
            Pin(_) => tr(
                "Use the current style for both eyes.",
                "Bỏ gán riêng và dùng kiểu hiện tại cho cả hai mắt.",
            ),
            Mode(0) => tr(
                "Keep the selected eye colors.",
                "Giữ màu đã chọn cho từng mắt.",
            ),
            Mode(1) => tr(
                "Blend the eye color into pink.",
                "Chuyển dần từ màu mắt sang hồng.",
            ),
            Mode(2) => tr(
                "Cycle slowly through the spectrum.",
                "Mắt đổi màu chậm theo vòng màu RGB.",
            ),
            Mode(_) => tr(
                "Match the current album art.",
                "Lấy màu từ ảnh bìa bài đang phát.",
            ),
            Save(i) => {
                return format!(
                    "{} {i}.",
                    tr(
                        "Save both eyes and blink settings in slot",
                        "Lưu cả hai mắt và cách chớp vào mẫu"
                    )
                );
            }
            Recall(i) => {
                return format!(
                    "{} {i}.",
                    tr(
                        "Restore eye preset",
                        "Dùng lại kiểu mắt và cách chớp của mẫu"
                    )
                );
            }
            Share(true) => tr(
                "Export eyes, theme and music effects to a file.",
                "Lưu mắt, chủ đề và hiệu ứng nhạc vào file chia sẻ.",
            ),
            Share(false) => tr(
                "Apply a shared look and restart mig.",
                "Áp dụng giao diện từ file rồi mở lại mig.",
            ),
            History => tr(
                "See up to 30 recent notifications from this session.",
                "Xem tối đa 30 thông báo trong lần chạy này.",
            ),
            Clear => tr(
                "Clear the notification list in mig.",
                "Xóa lịch sử thông báo trong mig.",
            ),
            Profile(true) => tr(
                "Remember theme, position and effect for this app.",
                "Lưu chủ đề, vị trí và hiệu ứng khi chuyển sang ứng dụng này.",
            ),
            Profile(false) => tr(
                "Restore the default look for this app.",
                "Gỡ giao diện riêng của ứng dụng này.",
            ),
        },
        Setting::Page(p) => setwin::page_about(p),
        Setting::DiscordLyrics => tr("Friends see the line being sung under your name. Discord takes one about every 4 seconds, so a fast song skips some.", "Bạn bè thấy câu đang hát ngay dưới tên bạn. Discord chỉ nhận khoảng 4 giây một câu, nên bài hát nhanh sẽ bỏ qua vài câu."),
        Setting::DiscordBadge => tr("Friends see \u{201C}Playing mig\u{201D}. It steps aside while a game runs.", "Bạn bè sẽ thấy “Đang chơi mig”. Tự ẩn khi có game đang chạy."),
        Setting::DiscordSrc(i) => crate::discord::SOURCES.get(i as usize).map_or("", |s| tr(s.4, s.5)),
        Setting::SettingsBack => tr("Close settings", "Đóng Cài đặt"),
        Setting::SettingsMin => tr("Minimize settings", "Thu nhỏ cửa sổ Cài đặt"),
        Setting::SetSize(_) => tr(
            "Resize the settings window",
            "Đổi kích thước cửa sổ Cài đặt",
        ),
        Setting::SetBg(0) => tr(
            "Use an opaque background",
            "Dùng nền đặc cho cửa sổ Cài đặt",
        ),
        Setting::SetBg(2)=>tr("Match the Windows taskbar where supported","Đồng bộ kính mờ với taskbar nếu Windows hỗ trợ"),
        Setting::SetBg(_) => tr(
            "Frost the Island and Settings",
            "Dùng kính mờ cho Island và Cài đặt",
        ),
        Setting::SetGlass(_) => tr("Change glass opacity", "Chỉnh độ đậm của nền kính mờ"),
        Setting::FsLineApp(_) => tr(
            "Toggle the thin line for this app",
            "Bật hoặc tắt chế độ vạch nhỏ cho ứng dụng này",
        ),
        Setting::PanelWide(true) => tr(
            "Show tools and pinned apps on Home",
            "Mở rộng trang Chính để hiện công cụ và ứng dụng ghim",
        ),
        Setting::PanelWide(false) => tr("Use the compact Home panel", "Thu gọn bảng ở trang Chính"),
        Setting::BackdropPick => tr("Choose your own background picture", "Chọn ảnh nền từ máy"),
        Setting::BackdropOwn(_) => tr("Use this image as the background", "Dùng ảnh này làm nền"),
        Setting::BackdropDel(_) => tr("Remove this background from mig", "Gỡ ảnh nền này khỏi mig"),
        Setting::ShowPowerMode => tr(
            "Show the Windows power selector in Controls. Hiding it leaves the current power mode unchanged.",
            "Ba mức Tiết kiệm, Cân bằng và Hiệu năng áp dụng cho cả máy. Ẩn hàng này vẫn giữ nguyên chế độ nguồn.",
        ),
        Setting::Hotkey(crate::keys::HK_RECORD) => tr("Press once to record the screen, again to stop. Uses your capture area setting.", "Nhấn để quay theo vùng đã cài đặt. Nhấn lại để dừng và lưu video."),
        Setting::Hotkey(crate::keys::HK_PAUSE) => tr("While the screen is recorded: pause, press again to go on", "Khi đang quay màn hình: nhấn để tạm dừng, nhấn lại để quay tiếp"),
        Setting::Hotkey(crate::keys::HK_AWAKE) => tr("The computer won't fall asleep (its screen still can). Press again for longer, later to turn it off.", "Máy không tự ngủ (màn hình vẫn có thể tắt). Nhấn tiếp để giữ lâu hơn, để một lúc rồi nhấn để tắt."),
        Setting::Hotkey(crate::keys::HK_EJECT) => tr("Take the USB drive out safely", "Ngắt ổ USB để rút ra an toàn"),
        Setting::Hotkey(crate::keys::HK_ONTOP) => tr("The window you are working in stays above the others. Press again to let it go.", "Cửa sổ đang dùng luôn nằm trên các cửa sổ khác. Nhấn lần nữa để bỏ ghim."),
        Setting::Hotkey(crate::keys::HK_WIFI) => tr("A QR code others scan to join the Wi-Fi you are on", "Hiện mã QR để người khác quét là vào Wi-Fi bạn đang dùng"),
        Setting::Hotkey(crate::keys::HK_VOICE) => tr("Press once to record the microphone, again to save.", "Nhấn để ghi âm từ mic. Nhấn lại để dừng và lưu bản ghi."),
        Setting::ControlsReset => tr(
            "Restore the original control buttons and order",
            "Khôi phục các nút điều khiển và thứ tự ban đầu",
        ),
        Setting::PhoneAsk => tr(
            "Confirm each incoming file before saving",
            "Hỏi trước khi lưu file từ điện thoại",
        ),
        Setting::OcrGet => tr(
            "Download text recognition support",
            "Tải công cụ nhận dạng chữ trên màn hình",
        ),
        Setting::WGal(i) if crate::widgets::pinnable(i) => tr(
            "Pin or unpin on the chosen side",
            "Ghim hoặc bỏ ghim ở cạnh đang chọn",
        ),
        Setting::WShow(_) | Setting::WGal(_) => tr(
            "Show or hide this widget",
            "Ẩn hoặc hiện tiện ích trong tab Widget",
        ),
        Setting::WSide(_) => tr(
            "Select which side to pin widgets to",
            "Chọn bên để ghim tiện ích",
        ),
        Setting::WPinMode(_) => tr(
            "Switch between number and icon",
            "Đổi giữa số và biểu tượng",
        ),
        Setting::WCity(..) => tr("Choose a city for the clock", "Chọn thành phố cho đồng hồ"),
        Setting::WTab => tr("Show or hide the Widget tab", "Ẩn hoặc hiện tab Widget"),
        Setting::WaterGoal(_) => tr(
            "Daily water goal in glasses",
            "Đặt số cốc nước muốn uống mỗi ngày",
        ),
        Setting::PingTarget(_) => tr(
            "Choose the host used to measure latency",
            "Chọn máy chủ để đo độ trễ mạng",
        ),
        Setting::PingAlert(_) => tr(
            "Choose when to warn about high latency",
            "Chọn ngưỡng cảnh báo mạng chậm",
        ),
        Setting::LyricExtra(0) => tr(
            "Choose what appears beside lyrics",
            "Chọn thông tin hiện cạnh lời bài hát",
        ),
        Setting::LyricExtra(1) => tr(
            "Show the time beside lyrics",
            "Hiện đồng hồ cạnh lời bài hát",
        ),
        Setting::LyricExtra(2) => tr(
            "Show weather beside lyrics",
            "Hiện thời tiết cạnh lời bài hát",
        ),
        Setting::LyricExtra(_) => tr(
            "Keep eyes visible beside lyrics",
            "Giữ đôi mắt bên cạnh lời bài hát",
        ),
        Setting::Menu(210) => tr("Choose an action to bind", "Chọn thao tác để gán phím"),
        Setting::Menu(51) => tr("Choose the ping destination", "Chọn máy chủ đo độ trễ"),
        Setting::Menu(52) => tr("Set a latency alert", "Chọn ngưỡng cảnh báo độ trễ"),
        Setting::Menu(53..=60) => tr("Choose a clock city", "Chọn thành phố cho đồng hồ"),
        Setting::Menu(_) => tr("View available options", "Xem các lựa chọn"),
        _ => return preview_text(s),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_controls_have_help() {
        for hit in (0..13).map(Hit::Extra).chain([Hit::WidgetChip(0), Hit::Disconnect(0)]) {
            assert!(!describe(hit).is_empty(), "{hit:?}");
        }
    }

    #[test]
    fn studio_controls_have_help() {
        for action in [
            Vinyl,
            Slide,
            Save(1),
            Recall(2),
            Pin(0),
            Pin(1),
            Pin(2),
            Mode(0),
            Mode(1),
            Mode(2),
            Mode(3),
            Modes,
            ModeCalm(0),
            ModeQuiet(2),
            Saver(0),
            Saver(1),
            Saver(2),
            Profile(true),
            Profile(false),
            Share(true),
            Share(false),
            History,
            Clear,
        ] {
            assert!(
                !describe(Hit::Set(Setting::Studio(action))).is_empty(),
                "{action:?}"
            );
        }
        for hit in [
            Hit::Set(Setting::DiscordBadge),
            Hit::Set(Setting::DiscordLyrics),
            Hit::Set(Setting::DiscordSrc(0)),
            Hit::Set(Setting::DiscordSrc(6)),
            Hit::EyeShape(3),
            Hit::EyeTune(0),
            Hit::TabChip(0),
            Hit::SetSearch,
            Hit::AlarmLabel,
            Hit::Phone,
            Hit::RecFolder,
            Hit::WEdit(N_ALARM),
        ] {
            assert!(!describe(hit).is_empty(), "{hit:?}");
        }
    }
}
