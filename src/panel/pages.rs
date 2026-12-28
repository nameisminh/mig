//! The pages of Settings.

use super::*;

/// Settings, "General" page: language, how the island opens, where it sits; then the switches.
pub(super) fn general_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let vi = i18n::is_vi();
    let (_, autostart, capture) = cx.settings;
    let right = x + w - IN;
    let mut menu = None;

    if let Some(reason) = crate::update::problem() {
        card(c,x,ry,w,&[ROW_H],a);
        let mid = ry + ROW_H/2.;
        let busy = crate::update::status().0 || crate::update::busy();
        let label = if busy { tr("Checking…", "Đang kiểm tra…") } else { reason };
        c.text(&c.fit(label,12.,w-260.),x+IN,mid,12.,0.,0.5,[255,160,145],a);
        button(c,cx,tr("Manual download","Tải thủ công"),right-218.,mid-15.,120.,30.,Hit::UpdateManual,false,a,hits);
        if !busy { button(c,cx,tr("Retry","Thử lại"),right-90.,mid-15.,90.,30.,Hit::UpdateCheck,true,a,hits); }
        ry += ROW_H+GAP;
    } else if let Some(v) = &cx.update {
        let h = 64.0;
        let mid = ry + h / 2.0;
        c.rrect(x, ry, w, h, 14.0, GREEN, a * 0.16);
        c.rrect(x + 1.0, ry + 1.0, w - 2.0, h - 2.0, 13.0, BLACK, a * 0.35);
        c.rrect(x, ry, w, h, 14.0, GREEN, a * 0.08);
        c.circle(x + IN + 16.0, mid, 16.0, GREEN, a);
        ic(c, crate::remind::IC_UPDATE, "^", x + IN + 16.0, mid, 15.0, BLACK, a);
        let tx = x + IN + 42.0;
        home::bold(c, &format!("{} v{v}", tr("New version", "Có bản mới")), tx, mid - 9.0, 14.0, 0.0, 0.5, WHITE, a);
        let sub = if crate::update::auto_on() {
            tr("After 3 idle minutes with Settings closed", "Tự cài sau 3 phút không dùng máy khi đã đóng Cài đặt")
        } else {
            tr("You are on", "Bạn đang dùng")
        };
        let sub = if crate::update::auto_on() { sub.to_string() } else { format!("{sub} v{}", env!("CARGO_PKG_VERSION")) };
        let hit = Hit::Update;
        let busy = crate::update::busy();
        let t = if busy { tr("Downloading…", "Đang tải…") } else { tr("Update now", "Cập nhật ngay") };
        let k = 1.0 + (bump(cx, hit) - 1.0) * 0.3;
        let (bw, bh) = ((c.text_width(t, 12.5) + 32.0) * k, 32.0 * k);
        let bx = x + w - IN - bw;
        let sub = c.fit(&sub, 11.5, bx - tx - 12.0);
        c.text(&sub, tx, mid + 10.0, 11.5, 0.0, 0.5, WHITE, a * 0.6);
        let hov = cx.hv(hit);
        c.rrect(bx, mid - bh / 2.0, bw, bh, bh / 2.0, GREEN, a * mix(0.88, 1.0, hov));
        home::bold(c, t, bx + bw / 2.0, mid, 12.5 * k, 0.5, 0.5, BLACK, a);
        if !busy { hits.add(bx - 4.0, mid - 20.0, bw + 8.0, 40.0, hit); }
        ry += h + GAP;
    } else {
        // no newer one known: this version, when GitHub was last asked, and a button to ask now
        let (checking, last) = crate::update::status();
        card(c, x, ry, w, &[ROW_H], a);
        let mid = ry + ROW_H / 2.0;
        c.text(&format!("mig v{}", env!("CARGO_PKG_VERSION")), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
        let state = match (checking, &last) {
            (true, _) => tr("Checking for a newer version…", "Đang kiểm tra bản mới…").to_string(),
            (false, Some((at, true))) => format!("{} · {} {at}", tr("Up to date", "Đang là bản mới nhất"), tr("checked at", "kiểm tra lúc")),
            (false, Some((at, false))) => format!("{} {at}", tr("Could not reach GitHub at", "Không kết nối được GitHub lúc")),
            (false, None) => tr("Not checked yet", "Chưa kiểm tra").to_string(),
        };
        c.text(&state, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
        let hit = Hit::UpdateCheck;
        let t = if checking { tr("Checking…", "Đang kiểm tra…") } else { tr("Check for updates", "Kiểm tra cập nhật") };
        let (bw, bh) = (c.text_width(t, 12.5) + 28.0, 30.0);
        let bx = right - bw;
        c.rrect(bx, mid - bh / 2.0, bw, bh, bh / 2.0, WHITE, a * mix(0.10, 0.18, cx.hv(hit)));
        c.text(t, bx + bw / 2.0, mid, 12.5, 0.5, 0.5, WHITE, a * if checking { 0.55 } else { 0.95 });
        if !checking {
            hits.add(bx - 4.0, mid - 18.0, bw + 8.0, 36.0, hit);
        }
        let report = tr("Report a problem", "Báo lỗi");
        let rw = c.text_width(report, 12.5) + 28.0;
        let rx = bx - 10.0 - rw;
        c.rrect(rx, mid - bh / 2.0, rw, bh, bh / 2.0, WHITE, a * mix(0.06, 0.14, cx.hv(Hit::Report)));
        c.text(report, rx + rw / 2.0, mid, 12.5, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(rx - 4.0, mid - 18.0, rw + 8.0, 36.0, Hit::Report);
        ry += ROW_H + GAP;
    }

    card(c, x, ry, w, &[ROW_H; 5], a);
    let langs = [("English", Setting::Lang(false)), ("Tiếng Việt", Setting::Lang(true))];
    menu = pick_row(c, cx, 0, tr("Language", "Ngôn ngữ"), (x, ry, w), &langs, Setting::Lang(vi), "", a, hits).or(menu);
    ry += ROW_H;
    // how the island opens and tabs switch: a click, or resting the cursor on it
    let modes = [(tr("Click", "Bấm"), Setting::HoverMode(false)), (tr("Hover", "Rê chuột"), Setting::HoverMode(true))];
    menu = pick_row(c, cx, 1, tr("Open by", "Mở bằng"), (x, ry, w), &modes, Setting::HoverMode(cx.hover_mode), "", a, hits).or(menu);
    ry += ROW_H;
    let dock = [(tr("Top edge", "Mép trên"), Setting::Dock(false)), ("Taskbar", Setting::Dock(true))];
    menu = pick_row(c, cx, 2, tr("Position", "Vị trí"), (x, ry, w), &dock, Setting::Dock(cx.taskbar), "", a, hits).or(menu);
    ry += ROW_H;
    let sides = [(tr("Left", "Trái"), Setting::Align(0)), (tr("Middle", "Giữa"), Setting::Align(1)), (tr("Right", "Phải"), Setting::Align(2))];
    let side = cx.place.0.map_or(Setting::Align(9), Setting::Align);
    menu = pick_row(c, cx, 3, tr("Placed at", "Đặt ở"), (x, ry, w), &sides, side, tr("Where you dragged it", "Chỗ đã kéo tới"), a, hits).or(menu);
    ry += ROW_H;
    // notifications: shown, only the app (privacy), or off; plus a way back for apps turned off
    let unmute = format!("{} ({})", tr("Turn muted apps back on", "Bật lại app đã tắt"), cx.notif.1);
    let mut modes = vec![
        (tr("Shown", "Hiện"), Setting::NotifMode(0)),
        (tr("Hide text", "Ẩn nội dung"), Setting::NotifMode(1)),
        (tr("Off", "Tắt"), Setting::NotifMode(2)),
    ];
    if cx.notif.1 > 0 {
        modes.push((unmute.as_str(), Setting::NotifUnmute));
    }
    menu = pick_row(c, cx, 4, tr("Notifications", "Thông báo"), (x, ry, w), &modes, Setting::NotifMode(cx.notif.0), "", a, hits).or(menu);
    ry += ROW_H + GAP;
    // how big the settings panel is, %: − / + by tens, a click on it to type any (Ctrl + wheel
    // over the panel too)
    let glass = crate::setwin::bg() == crate::setwin::BG_GLASS;
    card(c, x, ry, w, &vec![ROW_H; if glass { 3 } else { 2 }], a);
    let bgs = [(tr("Solid", "Đặc"), Setting::SetBg(0)), (tr("Frosted glass", "Kính mờ"), Setting::SetBg(1)), (tr("Glass + taskbar", "Kính mờ + taskbar"), Setting::SetBg(2))];
    menu = pick_row(c, cx, 71, tr("Island & settings", "Island và Cài đặt"), (x, ry, w), &bgs, Setting::SetBg(if glass && crate::reg::get_bool("ShellGlass",false){2}else{crate::setwin::bg()}), "", a, hits).or(menu);
    ry += ROW_H;
    if glass {
        // how much of the panel's color lies over the blur: low, the desktop glows through
        let now = crate::setwin::glass() as u32;
        let tens: Vec<u32> = (crate::setwin::GLASS_MIN as u32..=crate::setwin::GLASS_MAX as u32).step_by(10).collect();
        let (dec, inc) = steps(now, &tens);
        num_row(c, cx, tr("Glass strength", "Độ đậm kính mờ"), (x, ry, w), N_GLASS, &format!("{now} %"), dec.map(|n| Setting::SetGlass(n as u8)), inc.map(|n| Setting::SetGlass(n as u8)), a, hits);
        ry += ROW_H;
    }
    let now = crate::setwin::size() as u32;
    let tens: Vec<u32> = (crate::setwin::SIZE_MIN as u32..=crate::setwin::SIZE_MAX as u32).step_by(10).collect();
    let (dec, inc) = steps(now, &tens);
    num_row(c, cx, tr("Settings size", "Cỡ bảng Cài đặt"), (x, ry, w), N_SETSIZE, &format!("{now} %"), dec.map(|n| Setting::SetSize(n as u8)), inc.map(|n| Setting::SetSize(n as u8)), a, hits);
    ry += ROW_H + GAP;

    // the switches, two to a row (the whole page fits the window, no scrolling)
    let toggles = [
        (tr("Update automatically", "Tự cập nhật"), crate::update::auto_on(), Setting::AutoUpdate),
        (tr("Start with Windows", "Mở cùng Windows"), autostart, Setting::Autostart),
        (tr("Over windowed games", "Hiện trên game cửa sổ"), crate::fs_windowed(), Setting::FsWindowed),
        (tr("Dynamic in full screen", "Dynamic khi toàn màn hình"), crate::fs_dynamic(), Setting::FsDynamic),
        (tr("Shrink when not in use", "Tự thu nhỏ khi không dùng"), crate::nap_on(), Setting::Nap),
        (tr("Thin line in full screen & browsers", "Vạch nhỏ khi toàn màn hình, lướt web"), crate::fs_line_on(), Setting::FsLine),
        (tr("Thin line over games too", "Vạch nhỏ cả khi chơi game"), crate::fs_line_game(), Setting::FsLineGame),
        (tr("Visible in captures", "Hiện trong ảnh chụp"), capture, Setting::Capture),
        (tr("Lock position", "Khoá vị trí"), cx.place.1, Setting::DragLock),
        (tr("Reopen after a crash", "Tự mở lại khi lỗi"), crate::guard::enabled(), Setting::AutoRestart),
        (tr("Run as administrator", "Chạy quyền admin"), crate::admin::wanted(), Setting::RunAsAdmin),
        (tr("Suggest features", "Gợi ý tính năng"), crate::tips::enabled(), Setting::Tips),
        (tr("Shelf reminders", "Nhắc file trong Kệ"), crate::shelf::remind_on(), Setting::ShelfRemind),
        (tr("Warn when a disk is full", "Báo ổ đĩa sắp đầy"), crate::drives::warn_on(), Setting::DiskWarn),
        (tr("Warn before it rains", "Báo sắp mưa"), crate::weather::rain_on(), Setting::RainWarn),
    ];
    // one switch a row, its help under its name
    let rows = toggles.len();
    let heights = vec![ROW_H; rows];
    card(c, x, ry, w, &heights, a);
    for (i, (text, on, set)) in toggles.iter().enumerate() {
        let cy0 = ry + i as f32 * ROW_H;
        // the whole row flips the switch
        row_hover(c, x, cy0, w, ROW_H, cx.hv(Hit::Set(*set)), a);
        hits.add(x, cy0, w, ROW_H, Hit::Set(*set));
        row_label(c, text, x, cy0, a);
        switch(c, cx, right, cy0 + ROW_H / 2.0, *on, *set, a, hits);
    }
    ry += rows as f32 * ROW_H;

    ry += 12.0;
    let options = [
        (tr("Screen sharing privacy", "Riêng tư khi chia sẻ màn hình"),
         tr("Hide mig in supported apps and pause notifications and clipboard sharing.", "Ẩn mig nếu ứng dụng quay hỗ trợ. Tạm ngừng thông báo và gửi clipboard.")),
        (tr("Scheduled theme", "Đổi giao diện theo giờ"),
         tr("Light from 7 am to 7 pm. Choosing a theme manually disables the schedule.", "Dùng nền sáng từ 7h đến 19h. Chọn giao diện thủ công sẽ tắt lịch này.")),
        (tr("Birthday and holiday greetings", "Chào sinh nhật và ngày lễ"),
         tr("Add “birthday” to a calendar note. Christmas and New Year are automatic.", "Ghi “sinh nhật” vào lịch để mig chào đúng ngày. Tết và Giáng sinh có sẵn.")),
        (tr("Save power when idle", "Tiết kiệm điện khi nghỉ"),
         tr("Check less often and free cached text after a minute with panels closed.", "Giảm tần suất kiểm tra và giải phóng bộ nhớ đệm chữ sau một phút đóng bảng.")),
        (tr("Low phone battery alert", "Báo pin điện thoại yếu"),
         tr("Alert at 20% or less if the connected phone shares its battery level.", "Báo khi pin còn 20% trở xuống nếu điện thoại đang kết nối có gửi mức pin.")),
        (tr("Auto-hide notifications while presenting","Tự ẩn thông báo khi trình chiếu"),
         tr("Uses presentation mode, mig recordings and known sharing titles.","Nhận diện chế độ trình chiếu, quay bằng mig và một số tiêu đề chia sẻ.")),
    ];
    for (id,(label,hint)) in options.iter().enumerate() {
        let hit=Hit::Extra(if id==5{12}else{id as u8});
        card(c,x,ry,w,&[ROW_H],a);
        row_hover(c,x,ry,w,ROW_H,cx.hv(hit),a);
        let mid = ry + ROW_H / 2.0;
        c.text(label,x+IN+4.0,mid-8.0,13.5,0.0,0.5,WHITE,a*0.95);
        let hint = c.fit(hint,11.5,w-118.0);
        c.text(&hint,x+IN+4.0,mid+9.0,11.5,0.0,0.5,WHITE,a*0.60);
        toggle(c,cx,right,ry+ROW_H/2.0,crate::extras::on(id as u8),hit,a,hits);
        hits.add(x,ry,w,ROW_H,hit);
        ry+=ROW_H;
    }
    button(c,cx,tr("Save diagnostic report","Lưu báo cáo chẩn đoán"),x,ry+6.0,205.0,30.0,Hit::Extra(5),false,a,hits);
    let hint = tr("Saved on this PC. Nothing is sent automatically.", "Chỉ lưu trên máy. Bạn tự quyết định có gửi tệp hay không.");
    c.text(hint,x+219.0,ry+21.0,11.5,0.0,0.5,WHITE,a*0.6);
    ry+=46.0;
    // the thin line, app by app (the browsers and players seen lately): lit = line on
    let apps = crate::fs_line_apps();
    if crate::fs_line_on() && !apps.is_empty() {
        let label = tr("Thin line for", "Vạch nhỏ cho app");
        card(c, x, ry, w, &[ROW_H], a);
        row_label(c, label, x, ry, a);
        let mid = ry + ROW_H / 2.0;
        let mut bx = right + 6.0;
        let left_end = x + IN + label_w(c, label) + 20.0;
        for (i, (name, _, on)) in apps.iter().enumerate().rev() {
            let bw = c.text_width(name, 12.0) + 22.0;
            if bx - bw < left_end {
                break;
            }
            bx -= bw;
            let hit = Hit::Set(Setting::FsLineApp(i));
            let hv = cx.hv(hit);
            let accent = crate::theme::BASE_ACCENT;
            if *on {
                c.rrect(bx, mid - 13.0, bw, 26.0, 13.0, accent, a * mix(0.22, 0.32, hv));
            } else {
                c.rrect(bx, mid - 13.0, bw, 26.0, 13.0, WHITE, a * mix(0.06, 0.12, hv));
            }
            c.text(name, bx + bw / 2.0, mid, 12.0, 0.5, 0.5, WHITE, a * if *on { 1.0 } else { 0.45 });
            hits.add(bx, mid - 15.0, bw, 30.0, hit);
            bx -= 6.0;
        }
        ry += ROW_H;
    }

    ry=studio_ui::rows(c,cx,(x,ry,w),a,hits,0);
    // the version (or the update), and the settings to / from a file on the right
    card(c, x, ry, w, &[ROW_H], a);
    let mid_v = ry + ROW_H / 2.0;
    let ver = format!("v{}", env!("CARGO_PKG_VERSION"));
    c.text(&ver, x + IN, mid_v, 12.0, 0.0, 0.5, WHITE, a * 0.5);
    let mut bx = right;
    for (label, set) in [(tr("Import", "Nhập"), Setting::SettingsImport), (tr("Export", "Xuất"), Setting::SettingsExport)] {
        let bw = c.text_width(label, 11.0) + 20.0;
        bx -= bw;
        let hit = Hit::Set(set);
        c.rrect(bx, mid_v - 10.0, bw, 20.0, 10.0, WHITE, a * mix(0.10, 0.20, cx.hv(hit)));
        c.text(label, bx + bw / 2.0, mid_v, 11.0, 0.5, 0.5, WHITE, a * 0.85);
        hits.add(bx, mid_v - 12.0, bw, 24.0, hit);
        bx -= 6.0;
    }
    ry += ROW_H + GAP;
    card(c, x, ry, w, &[ROW_H; 2], a);
    for (set, title, action, color) in [
        (Setting::SettingsFolder, tr("Settings file", "Tệp cài đặt"), tr("Open folder", "Mở thư mục"), WHITE),
        (Setting::SettingsReset, tr("Restore defaults", "Khôi phục mặc định"), tr("Reset…", "Đặt lại…"), RED),
    ] {
        let hit = Hit::Set(set);
        let mid = ry + ROW_H / 2.;
        let bw = c.text_width(action, 12.) + 28.;
        row_label(c, title, x, ry, a);
        if set == Setting::SettingsFolder {
            c.text("settings.ini", x + IN + label_w(c, title) + 12., mid, 12., 0., 0.5, WHITE, a * 0.58);
        }
        c.rrect(right-bw, mid-14., bw, 28., 8., color, a * mix(0.10, 0.19, cx.hv(hit)));
        c.text(action, right-bw/2., mid, 12., 0.5, 0.5, color, a);
        hits.add(x, ry, w, ROW_H, hit);
        ry += ROW_H;
    }
    menu
}

/// Settings, "Screen" page: recording (area, frame rate, the two sound sources with their
/// volumes), then where videos go and copying text off the screen.
pub(super) fn rec_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let p = cx.rec.1;
    let right = x + w - IN;
    let mut menu = None;

    card(c, x, ry, w, &[ROW_H; 3], a);
    let areas = [(tr("Whole screen", "Cả màn hình"), Setting::RecRegion(false)), (tr("Pick a region", "Chọn vùng"), Setting::RecRegion(true))];
    menu = pick_row(c, cx, 20, tr("Area", "Vùng quay"), (x, ry, w), &areas, Setting::RecRegion(p.region), "", a, hits).or(menu);
    ry += ROW_H;
    let names: Vec<String> = crate::record::FPS.iter().map(|f| format!("{f} fps")).collect();
    let rates: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (n.as_str(), Setting::RecFps(i))).collect();
    menu = pick_row(c, cx, 21, tr("Frame rate", "Khung hình"), (x, ry, w), &rates, Setting::RecFps(p.fps), "", a, hits).or(menu);
    ry += ROW_H;
    let names: Vec<String> = crate::record::WARN.iter().map(|m| if *m == 0 { tr("Off", "Tắt").into() } else { format!("{} {m} {}", tr("Every", "Mỗi"), tr("min", "phút")) }).collect();
    let every: Vec<(&str, Setting)> = names.iter().zip(crate::record::WARN).map(|(n, m)| (n.as_str(), Setting::RecWarn(m))).collect();
    menu = pick_row(c, cx, 24, tr("Remind me it's recording", "Nhắc khi quay lâu"), (x, ry, w), &every, Setting::RecWarn(p.warn), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    // each sound source on one row: its name, its volume, its switch
    card(c, x, ry, w, &[ROW_H; 2], a);
    for (name, on, set, vol, mic) in [
        (tr("Computer sound", "Tiếng máy"), p.sys, Setting::RecSys, p.sys_vol, false),
        (tr("Microphone", "Mic"), p.mic, Setting::RecMic, p.mic_vol, true),
    ] {
        row_label(c, name, x, ry, a);
        let al = if on { 1.0 } else { 0.4 };
        let mid = ry + ROW_H / 2.0;
        // the volume between the name (and its help) and the switch with its "On"
        let sx = x + IN + 4.0 + label_w(c, name) + 28.0;
        let sw = (right - 84.0 - 48.0 - sx).max(60.0);
        slider(c, cx, sx, mid, sw, vol, Hit::RecVol(mic), a * al, hits);
        num_field(c, cx, if mic { N_MIC } else { N_SYS }, &pct(vol), (right - 84.0, mid), 1.0, 11.5, 0.6 * al, a, hits);
        switch(c, cx, right, mid, on, set, a, hits);
        ry += ROW_H;
    }
    ry += GAP;

    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Saved to Videos\\mig", "Lưu vào Videos\\mig"), x, ry, a);
    let t = tr("Open folder", "Mở thư mục");
    let bw = c.text_width(t, 11.0) + 22.0;
    button_small(c, cx, t, right - bw, ry + ROW_H / 2.0 - 10.0, bw, Hit::RecFolder, a, hits);
    ry += ROW_H;
    // copy text (OCR), on this PC: the bundled Tesseract keeps Vietnamese accents, Windows' own OCR does not
    // (Vietnamese with its accents needs Tesseract, fetched once on demand: not in the installer)
    let vi = crate::ocr::has_vietnamese();
    let mid = ry + ROW_H / 2.0;
    c.text(tr("Copy text", "Copy chữ"), x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let note = if vi {
        tr("Reads the text on screen, on this PC", "Đọc chữ trên màn hình, ngay trên máy")
    } else {
        tr("Without the Vietnamese pack, accents are dropped", "Chưa có gói tiếng Việt thì chữ sẽ mất dấu")
    };
    c.text(note, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.5);
    let keys = crate::keys::name(cx.hotkeys[crate::keys::HK_TEXT]);
    c.text(&keys, right, mid, 12.0, 1.0, 0.5, WHITE, a * 0.6);
    if !vi {
        let kw = c.text_width(&keys, 12.0) + 14.0;
        let t = match crate::ocr::getting() {
            Some(p) => format!("{} {p}%", tr("Downloading", "Đang tải")),
            None if crate::ocr::get_failed() => tr("Retry download", "Tải lại").to_string(),
            None => tr("Get Vietnamese (21 MB)", "Tải tiếng Việt (21 MB)").to_string(),
        };
        let bw = c.text_width(&t, 11.0) + 22.0;
        button_small(c, cx, &t, right - kw - bw, mid - 10.0, bw, Hit::Set(Setting::OcrGet), a, hits);
        if crate::ocr::getting().is_some() {
            motion_keep();
        }
    }
    ry += ROW_H;
    let _ = ry;
    menu
}

/// Controls-tab buttons by keys::CONTROLS id: icon (fallback letter) for the customize row.
pub(super) const CTRL_ICONS: [(char, &str); crate::keys::CONTROLS] = [
    (IC_VOL, "V"),
    (IC_SUN, "B"),
    (IC_MIC, "M"),
    (IC_MOON, "D"),
    (IC_CAMERA, "S"),
    (IC_RECORD, "R"),
    (IC_TASKBAR, "T"),
    (IC_TIMER, "P"),
    (IC_OCR, "A"),
    (IC_MIC, "W"),
    (IC_WIFI, "N"),
    (IC_BT, "B"),
    (IC_EQ, "E"),
    (IC_POWER, "O"),
    (crate::IC_AWAKE, "K"),
    (crate::IC_USB, "U"),
    (IC_PIN, "G"),
];

pub(super) fn ctrl_name(id: u8) -> &'static str {
    match id {
        0 => tr("Volume", "Âm lượng"),
        1 => tr("Brightness", "Độ sáng"),
        2 => tr("Mute mic", "Tắt mic"),
        3 => tr("Dark mode", "Chế độ tối"),
        4 => tr("Screenshot", "Chụp màn hình"),
        5 => tr("Record screen", "Quay màn hình"),
        6 => tr("Top edge / taskbar", "Mép trên / taskbar"),
        7 => tr("Timer", "Hẹn giờ"),
        8 => tr("Copy text", "Copy chữ"),
        10 => "Wi-Fi",
        11 => "Bluetooth",
        12 => tr("Volume per app", "Âm lượng từng app"),
        13 => tr("Shutdown timer", "Hẹn giờ tắt máy"),
        14 => tr("Keep awake", "Giữ máy không ngủ"),
        15 => tr("Eject USB", "Rút USB"),
        16 => tr("Keep window on top", "Ghim cửa sổ lên trên"),
        _ => tr("Voice note", "Ghi âm"),
    }
}

/// A row of icon chips in a card: tap one to hide / show it, drag it to move it.
pub(super) fn chip_row(c: &mut Canvas, cx: &Ctx, (x, ry, w): (f32, f32, f32), icons: &[(char, &str, u32, Hit)], held: Option<Hit>, a: f32, hits: &mut Hits) {
    let n = icons.len() as f32;
    let step = ((w - 2.0 * IN + 4.0) / n).min(42.0);
    let cw = step - 4.0;
    let mid = ry + 20.0;
    let x0 = x + w - IN - step * n + 2.0;
    for (i, (code, fb, off, hit)) in icons.iter().enumerate() {
        let dx = x0 + step * i as f32 + cw / 2.0;
        let off = *off != 0;
        let bg = if held == Some(*hit) { 0.3 } else if cx.hover == Some(*hit) { 0.18 } else if off { 0.03 } else { 0.1 };
        c.rrect(dx - cw / 2.0, mid - 14.0, cw, 28.0, 9.0, WHITE, a * bg);
        // a tab-bar button in its color
        let col = if let Hit::TabChip(p) = hit { page_color(*p) } else { WHITE };
        ic(c, *code, fb, dx, mid, 14.0, col, a * if off { 0.3 } else { 0.9 });
        if off {
            // struck through: hidden
            c.poly(&[(dx - 10.0, mid + 8.5), (dx + 8.5, mid - 10.0), (dx + 10.0, mid - 8.5), (dx - 8.5, mid + 10.0)], WHITE, a * 0.5);
        }
        hits.add(dx - cw / 2.0 - 2.0, mid - 16.0, cw + 4.0, 32.0, *hit);
    }
}

/// Settings, "Buttons" page: what clicks on the closed island do, and which
/// buttons the Controls tab shows.
pub(super) fn buttons_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::keys;
    let right = x + w - IN;
    let mut menu = None;

    // ---- clicks on the closed island; one click always opens the panel (keys::ACTIONS)
    caption(c, tr("Clicks on the island (closed)", "Bấm vào island (khi thu gọn)"), x, ry, a);
    ry += 18.0;
    card(c, x, ry, w, &[ROW_H; keys::GESTURES], a);
    let names: Vec<&str> = keys::ACTIONS.iter().map(|act| act.name()).collect();
    for g in 0..keys::GESTURES {
        let items: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::GestureSet(g, i))).collect();
        let now = keys::ACTIONS.iter().position(|act| *act == keys::action(g)).unwrap_or(0);
        if let Some(mut m) = pick_row(c, cx, 30 + g as u8, keys::gesture_name(g), (x, ry, w), &items, Setting::GestureSet(g, now), "", a, hits) {
            // the only click that opens the panel keeps doing so
            let others_open = (0..keys::GESTURES).any(|o| o != g && keys::action(o) == keys::Action::Open);
            for (i, it) in m.items.iter_mut().enumerate() {
                it.2 = others_open || keys::ACTIONS[i] == keys::Action::Open;
            }
            menu = Some(m);
        }
        ry += ROW_H;
    }
    ry += GAP;

    // ---- Controls tab buttons
    let (order, hidden, dragging) = cx.ctrls;
    let head = match cx.hover {
        Some(Hit::CtrlChip(id)) => ctrl_name(id),
        _ => tr("Controls tab · tap to hide, drag to move", "Tab Điều khiển · bấm để ẩn, kéo để đổi chỗ"),
    };
    caption(c, head, x, ry, a);
    let t = tr("Reset", "Mặc định");
    let tw = c.text_width(t, 11.0);
    let hov = cx.hv(Hit::Set(Setting::ControlsReset));
    c.text(t, right, ry + 6.0, 11.0, 1.0, 0.5, crate::theme::BASE_ACCENT, a * mix(0.75, 1.0, hov));
    hits.add(right - tw - 6.0, ry - 4.0, tw + 12.0, 20.0, Hit::Set(Setting::ControlsReset));
    ry += 18.0;
    card(c, x, ry, w, &[40.0], a);
    let chips: Vec<(char, &str, u32, Hit)> = order
        .iter()
        .map(|id| {
            let (code, fb) = CTRL_ICONS[*id as usize];
            (code, fb, hidden & (1 << id), Hit::CtrlChip(*id))
        })
        .collect();
    chip_row(c, cx, (x, ry, w), &chips, dragging.map(Hit::CtrlChip), a, hits);
    ry += 40.0 + GAP;
    card(c, x, ry, w, &[ROW_H], a);
    row_label(c, tr("Show Windows power modes", "Hiện chế độ nguồn Windows"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2., crate::reg::get_bool("ShowPowerMode", true), Setting::ShowPowerMode, a, hits);
    menu
}

/// A small rounded text button.
pub(super) fn button_small(c: &mut Canvas, cx: &Ctx, label: &str, x: f32, y: f32, w: f32, hit: Hit, a: f32, hits: &mut Hits) {
    let hov = cx.hv(hit);
    let k = 1.0 + (bump(cx, hit) - 1.0) * 0.35;
    let (bw, bh) = (w * k, 20.0 * k);
    let (fl, _, _) = flash(cx, hit);
    c.rrect(x + (w - bw) / 2.0, y + 10.0 - bh / 2.0, bw, bh, bh / 2.0, WHITE, a * (mix(0.1, 0.2, hov) + fl));
    c.text(label, x + w / 2.0, y + 10.0, 11.0 * k, 0.5, 0.5, WHITE, a * 0.85);
    hits.add(x, y - 4.0, w, 28.0, hit);
}

/// Settings, "Look" page: theme, shape, size; the eyes; the tab bar.
pub(super) fn look_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::theme;
    let right = x + w - IN;
    let mut menu = None;
    // swatches show the real colors, so dodge the base colors the canvas would remap
    let raw = |col: Rgb| if [theme::BASE_BG, theme::BASE_FG, theme::BASE_CARD, theme::BASE_ACCENT].contains(&col) {
        [col[0], col[1], col[2] ^ 1]
    } else {
        col
    };
    // a ring around the chosen swatch, a faint one under the cursor
    let ring = |c: &mut Canvas, dx: f32, mid: f32, r: f32, on: bool, hov: f32| {
        if on {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.9);
            c.circle(dx, mid, r + 1.5, BLACK, a);
        } else if hov > 0.0 {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.25 * hov);
        }
    };

    // ---- colors: the theme, then the accent and the background tone on top of it
    let sw = ROW_H + 6.0;
    // a card per theme, each a small picture of the open island in its colors (the chosen one
    // ringed); a click puts it on at once, so the whole window shows it too
    let cols = 3usize;
    let rows = theme::THEME_COUNT.div_ceil(cols);
    let (tg, tw) = (10.0, (w - 2.0 * IN + 6.0 - 2.0 * 10.0) / 3.0);
    let tcard = 92.0;
    let gh = 30.0 + rows as f32 * (tcard + tg);
    c.rrect(x, ry, w, gh, 14.0, WHITE, a * 0.06);
    c.text(tr("Theme", "Chủ đề"), x + IN + 4.0, ry + 16.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    for i in 0..theme::THEME_COUNT {
        let p = &theme::theme_palette(i);
        let (col, row) = (i % cols, i / cols);
        let (tx, ty) = (x + IN - 3.0 + col as f32 * (tw + tg), ry + 30.0 + row as f32 * (tcard + tg));
        let set = Setting::Theme(i);
        let on = theme::theme() == i;
        let hov = cx.hv(Hit::Set(set));
        if on {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, tcard - 14.0, 14.0, raw(p.accent), a);
        } else if hov > 0.0 {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, tcard - 14.0, 14.0, WHITE, a * 0.25 * hov);
        }
        let ph = tcard - 20.0;
        // its colors running in from both sides, as on the open island
        c.fill_hgrad(draw::rrect_path(tx, ty, tw, ph, 11.0), tx, raw(p.sides[0]), tx + tw, raw(p.sides[1]), a);
        // the island's tab bar: a row of dots, the first in the accent
        for k in 0..5 {
            let dx = tx + tw / 2.0 + (k as f32 - 2.0) * 11.0;
            c.circle(dx, ty + 10.0, 2.6, if k == 0 { raw(p.accent) } else { raw(p.fg) }, a * if k == 0 { 1.0 } else { 0.35 });
        }
        // a music card: a cover, two lines, a seek bar
        c.rrect(tx + 7.0, ty + 19.0, tw - 14.0, 28.0, 7.0, raw(p.card), a);
        c.rrect(tx + 11.0, ty + 23.0, 20.0, 20.0, 5.0, raw(p.accent), a * 0.85);
        c.rrect(tx + 36.0, ty + 26.0, (tw - 56.0).max(10.0), 4.0, 2.0, raw(p.fg), a * 0.9);
        c.rrect(tx + 36.0, ty + 35.0, ((tw - 56.0) * 0.6).max(6.0), 3.5, 1.75, raw(p.fg), a * 0.45);
        c.rrect(tx + 7.0, ty + 54.0, tw - 14.0, 4.0, 2.0, raw(p.fg), a * 0.18);
        c.rrect(tx + 7.0, ty + 54.0, (tw - 14.0) * 0.55, 4.0, 2.0, raw(p.accent), a);
        c.text(theme::theme_names()[i], tx + tw / 2.0, ty + ph + 10.0, 11.0, 0.5, 0.5, WHITE, a * if on { 0.95 } else { 0.6 });
        hits.add(tx - 3.0, ty - 3.0, tw + 6.0, tcard, Hit::Set(set));
    }
    ry += gh + GAP;
    // the custom theme: the color on each side and how light, on sliders (shown when it is on)
    if theme::theme() == theme::CUSTOM {
        let rh = 40.0;
        card(c, x, ry, w, &[rh, rh, rh], a);
        let tune = theme::custom_tune();
        let labels = [tr("Left color", "Màu bên trái"), tr("Right color", "Màu bên phải"), tr("Lightness", "Độ sáng")];
        let (bx, bw) = (x + 130.0, w - 130.0 - IN - 6.0);
        for (i, label) in labels.iter().enumerate() {
            let mid = ry + rh / 2.0;
            row_label(c, label, x, mid - ROW_H / 2.0, a);
            let hit = Hit::ThemeTune(i as u8);
            let hov = cx.hv(hit);
            let th = mix(8.0, 10.0, hov);
            let bar = draw::rrect_path(bx, mid - th / 2.0, bw, th, th / 2.0);
            if i < 2 {
                // the color wheel, laid out flat
                for k in 0..6 {
                    let (h0, h1) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
                    let seg = draw::rrect_path(bx + bw * h0 - 0.5, mid - th / 2.0, bw / 6.0 + 1.0, th, 0.0);
                    if seg.is_some() {
                        c.fill_hgrad(seg, bx + bw * h0, raw(theme::hsv(h0, 0.75, 0.95)), bx + bw * h1, raw(theme::hsv(h1, 0.75, 0.95)), a);
                    }
                }
                // round ends over the flat strip
                c.circle(bx, mid, th / 2.0, raw(theme::hsv(0.0, 0.75, 0.95)), a);
                c.circle(bx + bw, mid, th / 2.0, raw(theme::hsv(1.0, 0.75, 0.95)), a);
            } else {
                // dark to pale, in the left hue
                c.fill_hgrad(bar, bx, raw(theme::hsv(tune[0], 0.6, 0.12)), bx + bw, raw(theme::hsv(tune[0], 0.08, 0.98)), a);
            }
            let kx = bx + bw * tune[i];
            let knob = if i < 2 { theme::hsv(tune[i], 0.75, 0.95) } else { theme::theme_palette(theme::CUSTOM).bg };
            c.circle(kx, mid, 9.0, raw([255, 255, 254]), a);
            c.circle(kx, mid, 7.0, raw(knob), a);
            hits.add(bx - 6.0, mid - 14.0, bw + 12.0, 28.0, hit);
            ry += rh;
        }
        ry += GAP;
    }
    card(c, x, ry, w, &[sw, sw], a);
    // the accent: the theme's own first (a ring with its color inside), then fixed colors
    row_label(c, tr("Accent", "Màu nhấn"), x, ry + 3.0, a);
    let mid = ry + sw / 2.0;
    let n = theme::ACCENTS.len();
    let own = theme::theme_palette(theme::theme()).accent;
    for i in 0..n {
        let dx = right - 8.0 - (n - 1 - i) as f32 * 23.0;
        let set = Setting::Accent(i);
        ring(c, dx, mid, 7.0, theme::accent() == i, cx.hv(Hit::Set(set)));
        if i == 0 {
            c.circle(dx, mid, 7.0, WHITE, a * 0.25);
            c.circle(dx, mid, 5.5, BLACK, a);
            c.circle(dx, mid, 3.0, raw(own), a);
        } else {
            c.circle(dx, mid, 7.0, raw(theme::ACCENTS[i]), a);
        }
        hits.add(dx - 11.5, mid - 12.0, 23.0, 24.0, Hit::Set(set));
    }
    ry += sw;
    // the background tone (dark themes): the theme's own first, then fixed tones
    let light = theme::theme_palette(theme::theme()).light;
    row_label(c, tr("Background", "Tông nền"), x, ry + 3.0, a * if light { 0.5 } else { 1.0 });
    let mid = ry + sw / 2.0;
    let n = theme::TONES.len();
    let own = theme::theme_palette(theme::theme());
    for i in 0..n {
        let dx = right - 8.0 - (n - 1 - i) as f32 * 23.0;
        let set = Setting::Tone(i);
        let (bg, cardc) = if i == 0 { (own.bg, own.card) } else { theme::TONES[i] };
        ring(c, dx, mid, 7.0, theme::tone() == i && !light, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 7.0, WHITE, a * 0.22);
        c.circle(dx, mid, 6.0, raw(bg), a * if light && i > 0 { 0.4 } else { 1.0 });
        c.circle(dx, mid, 3.0, raw(cardc), a * if light && i > 0 { 0.4 } else { 1.0 });
        if !light {
            hits.add(dx - 11.5, mid - 12.0, 23.0, 24.0, Hit::Set(set));
        }
    }
    ry += sw + GAP;

    // ---- shape and size
    card(c, x, ry, w, &[ROW_H, ROW_H, ROW_H], a);
    let names = theme::skin_names();
    let skins: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::Skin(i))).collect();
    menu = pick_row(c, cx, 10, tr("Shape", "Kiểu dáng"), (x, ry, w), &skins, Setting::Skin(theme::skin()), "", a, hits).or(menu);
    ry += ROW_H;
    // the size: − 115% +, in steps of SIZE_STEP
    let pct = cx.ui.0;
    let dec = (pct > SIZE_MIN).then(|| Setting::Size(pct.saturating_sub(SIZE_STEP).max(SIZE_MIN) as usize));
    let inc = (pct < SIZE_MAX).then(|| Setting::Size((pct + SIZE_STEP).min(SIZE_MAX) as usize));
    num_row(c, cx, tr("Size", "Kích thước"), (x, ry, w), N_SIZE, &format!("{pct}%"), dec, inc, a, hits);
    ry += ROW_H;
    // the open panel: the same size on every tab, compact or wide
    let widths = [(tr("Compact", "Gọn"), Setting::PanelWide(false)), (tr("Wide", "Rộng"), Setting::PanelWide(true))];
    menu = pick_row(c, cx, 22, tr("Panel", "Cỡ bảng"), (x, ry, w), &widths, Setting::PanelWide(cx.music.home_wide), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    // The sample uses the actual palette and panel radius, including the taskbar variant.
    let radius=crate::extras::radius(if cx.taskbar{22.}else{30.});
    let speed=crate::extras::speed();
    card(c,x,ry,w,&[70.],a);
    let base=crate::theme::palette();
    c.rrect(x+12.,ry+9.,114.,52.,(radius*0.64).min(26.),base.bg,a);
    c.circle(x+34.,ry+35.,6.,base.accent,a);
    c.rrect(x+48.,ry+28.,58.,4.,2.,base.fg,a*0.86);
    c.rrect(x+48.,ry+39.,38.,3.,1.5,base.fg,a*0.42);
    let bw=(w-156.)/2.;
    let corner=if radius==12.{tr("Small","Nhỏ")}else if radius==34.{tr("Large","Lớn")}else{tr("Default","Mặc định")};
    let label=format!("{} · {corner}",tr("Corners","Bo góc"));
    button(c,cx,&label,x+134.,ry+16.,bw,38.,Hit::Extra(10),false,a,hits);
    let label=format!("{} · {:.0}%",tr("Motion","Chuyển động"),speed*100.);
    button(c,cx,&label,x+142.+bw,ry+16.,bw,38.,Hit::Extra(11),false,a,hits);
    ry+=70.+GAP;
    // ---- the tab bar: tap a button to hide / show it, drag it to move it
    let (colored, set, _) = tab_colors();
    icon_sets::placed(&page_list(cx.page_order, cx.hidden_pages));
    // the sets, two groups of cells
    let (set_cols, set_h) = (if w < 440.0 { 3 } else { 4 }, 38.0);
    let group_h = 22.0 + icon_sets::CALM.div_ceil(set_cols) as f32 * (set_h + 6.0);
    let sets_h = 2.0 * group_h + 8.0;
    let rows = [40.0, 40.0, sets_h, 34.0];
    card(c, x, ry, w, &rows[..if colored { 4 } else { 2 }], a);
    let label = match cx.hover {
        Some(Hit::TabChip(p)) => page_name(p),
        _ => tr("Tab bar", "Thanh tab"),
    };
    c.text(label, x + IN + 4.0, ry + 20.0, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    let chips: Vec<_> = cx.page_order.iter().map(|&p| {
        let (code, fb) = page_icon(p);
        (code, fb, cx.hidden_pages & (1 << p), Hit::TabChip(p))
    }).collect();
    chip_row(c, cx, (x+98., ry, w-98.), &chips, cx.dragging_chip.map(Hit::TabChip), a, hits);
    // ---- the icons' colors: on / off, back to the defaults, and a dot under each icon (a
    // click gives it the next color)
    let mid = ry + 60.0;
    c.text(tr("Colored icons", "Icon màu"), x + IN + 4.0, mid, 13.0, 0.0, 0.5, WHITE, a * 0.95);
    toggle(c, cx, x + w - IN, mid, colored, Hit::Extra(13), a, hits);
    if colored {
        let bw = c.text_width(tr("Default", "Mặc định"), 11.5) + 22.0;
        button(c, cx, tr("Default", "Mặc định"), x + w - IN - 96.0 - bw, mid - 14.0, bw, 28.0, Hit::Extra(14), false, a, hits);
        let cw = (w - 2.0 * IN + 6.0) / set_cols as f32;
        for i in 0..icon_sets::COUNT {
            let (group, k) = (i / icon_sets::CALM, i % icon_sets::CALM);
            let gy = ry + 84.0 + group as f32 * group_h;
            if k == 0 {
                c.text(if group == 0 { tr("Easy on the eyes", "Dễ nhìn") } else { tr("Colorful", "Màu mè") }, x + IN + 4.0, gy + 10.0, 11.0, 0.0, 0.5, WHITE, a * 0.5);
            }
            let (cx0, cy0) = (x + IN - 3.0 + (k % set_cols) as f32 * cw, gy + 22.0 + (k / set_cols) as f32 * (set_h + 6.0));
            let hit = Hit::Extra(TAB_SET_HIT + i as u8);
            let on = i == set;
            if on {
                c.rrect(cx0 + 1.0, cy0 - 2.0, cw - 2.0, set_h + 4.0, 11.0, cx.accent, a * 0.9);
                c.rrect(cx0 + 2.5, cy0 - 0.5, cw - 5.0, set_h + 1.0, 9.5, BLACK, a);
            }
            c.rrect(cx0 + 3.0, cy0, cw - 6.0, set_h, 9.0, WHITE, a * (if on { 0.12 } else { 0.05 } + 0.05 * cx.hv(hit)));
            for (d, col) in icon_sets::sample(i).into_iter().enumerate() {
                c.circle(cx0 + cw / 2.0 + (d as f32 - 2.5) * 13.0, cy0 + 12.0, 4.5, raw(col), a);
            }
            c.text(icon_sets::name(i), cx0 + cw / 2.0, cy0 + 27.0, 11.0, 0.5, 0.5, WHITE, a * if on { 1.0 } else { 0.75 });
            hits.add(cx0 + 3.0, cy0, cw - 6.0, set_h, hit);
        }
        let mid = ry + 97.0 + sets_h;
        let n = chips.len() as f32;
        let step = ((w - 98.0 - 2.0 * IN + 4.0) / n).min(42.0);
        let x0 = x + w - IN - step * n + 2.0;
        for (i, &p) in cx.page_order.iter().enumerate() {
            let dx = x0 + step * i as f32 + (step - 4.0) / 2.0;
            let hit = Hit::Extra(TAB_COLOR_HIT + p);
            let r = 7.0 + 1.5 * cx.hv(hit);
            c.circle(dx, mid, r + 2.0, WHITE, a * 0.12 * cx.hv(hit));
            c.circle(dx, mid, r, page_color(p), a * if cx.hidden_pages & (1 << p) != 0 { 0.35 } else { 1.0 });
            hits.add(dx - 11.0, mid - 13.0, 22.0, 26.0, hit);
        }
        c.text(tr("Click a dot to recolor", "Bấm chấm để đổi màu"), x + IN + 4.0, mid, 11.0, 0.0, 0.5, WHITE, a * 0.5);
    }
    ry += if colored { 114.0 + sets_h } else { 80.0 } + GAP;
    // ---- the island with music: wave, effect, color, background pictures
    menu = music_look(c, cx, (x, ry, w), a, hits).or(menu);
    menu
}


/// Settings → Eyes: compact when idle, the style, color and personality of the eyes.
pub(super) fn eyes_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::{eyes, theme};
    let right = x + w - IN;
    let mut menu = None;
    let ring = |c: &mut Canvas, dx: f32, mid: f32, r: f32, on: bool, hov: f32| {
        if on {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.9);
            c.circle(dx, mid, r + 1.5, BLACK, a);
        } else if hov > 0.0 {
            c.circle(dx, mid, r + 3.0, WHITE, a * 0.25 * hov);
        }
    };
    let eh = 46.0;
    let designing = eyes::style() == eyes::DESIGN;
    let editor_h = if designing { 124.0 } else { 108.0 };
    let preview = eyes::Eyes { look: (0.0, 0.0), blink: 0.0, mood: eyes::Mood::Normal, charging: false, t: 0.0 };
    let names = eyes::style_names();
    let cell = w / eyes::STYLES as f32;
    for (slot, style) in eyes::ORDER.into_iter().enumerate() {
        let mid = x + (slot as f32 + 0.5) * cell;
        let hit = Hit::Set(Setting::EyeStyle(style));
        let active = eyes::style() == style;
        c.rrect(mid - cell / 2.0 + 1.5, ry + 2.0, cell - 3.0, 56.0, 8.0, WHITE, a * (if active { 0.16 } else { 0.055 } + 0.055 * cx.hv(hit)));
        if style == eyes::OFF {
            c.text("9:41", mid, ry + 19.0, 11.0, 0.5, 0.5, WHITE, a * 0.7);
        } else {
            eyes::draw_as(c, preview, mid, ry + 19.0, a, style, eyes::color());
        }
        c.text(names[style], mid, ry + 39.0, 11.5, 0.5, 0.5, WHITE, a * if active { 1.0 } else { 0.78 });
        if active {
            c.rrect(mid - 9.0, ry + 51.0, 18.0, 3.0, 1.5, theme::BASE_ACCENT, a);
        }
        hits.add(mid - cell / 2.0, ry, cell, 60.0, hit);
    }
    ry += 60.0;
    card(c, x, ry, w, &[eh, editor_h], a);
    c.text(tr("Color", "Màu mắt"), x + IN + 4.0, ry + eh / 2.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let mid = ry + eh / 2.0;
    let n = eyes::COLORS.len();
    for (i, col) in eyes::COLORS.iter().enumerate() {
        let dx = right - 135.0 - (n - 1 - i) as f32 * 28.0;
        let set = Setting::EyeColor(i);
        ring(c, dx, mid, 7.5, eyes::color() == i, cx.hv(Hit::Set(set)));
        c.circle(dx, mid, 7.5, theme::eye_color(*col), a);
        hits.add(dx - 13.0, mid - 13.0, 26.0, 26.0, Hit::Set(set));
    }
    let custom = Hit::Set(Setting::EyeColor(eyes::CUSTOM));
    let rgb = eyes::rgb(eyes::CUSTOM);
    let selected = eyes::color() == eyes::CUSTOM;
    c.rrect(right - 111.0, mid - 15.0, 116.0, 30.0, 7.0, WHITE, a * (if selected { 0.13 } else { 0.05 } + 0.05 * cx.hv(custom)));
    ring(c, right - 94.0, mid, 7.5, selected, cx.hv(custom));
    c.circle(right - 94.0, mid, 7.5, rgb, a);
    c.text(tr("Custom", "Tùy chỉnh"), right - 43.0, mid, 12.5, 0.5, 0.5, WHITE, a);
    hits.add(right - 111.0, mid - 16.0, 116.0, 32.0, custom);
    ry += eh;
    let [r, g, b] = rgb;
    let (px, py, hex_x, hex_y) = if designing {
        let labels = [tr("Width", "Chiều rộng"), tr("Height", "Chiều cao"), tr("Rounding", "Bo góc"), tr("Spacing", "Khoảng cách")];
        let values = eyes::shape();
        let (bx, bw) = (x + 108.0, w * 0.5 - 166.0);
        for (i, name) in labels.iter().enumerate() {
            let hit = Hit::EyeShape(i as u8);
            let mid = ry + 20.0 + 28.0 * i as f32;
            let fill = bw * values[i] as f32 / 100.0;
            c.text(name, x + IN + 4.0, mid, 12.0, 0.0, 0.5, WHITE, a * 0.9);
            c.rrect(bx, mid - 2.5, bw, 5.0, 2.5, WHITE, a * 0.16);
            c.rrect(bx, mid - 2.5, fill, 5.0, 2.5, theme::BASE_ACCENT, a);
            c.circle(bx + fill, mid, 6.5 + cx.hv(hit), WHITE, a);
            c.text(&format!("{}%", values[i]), bx + bw + 43.0, mid, 11.5, 1.0, 0.5, WHITE, a * 0.75);
            hits.add(bx - 6.0, mid - 13.0, bw + 12.0, 26.0, hit);
        }
        let center = x + w * 0.5;
        c.rect(center, ry + 14.0, 1.0, 96.0, WHITE, a * 0.12);
        (center + 101.0, ry + 20.0, center + 181.0, ry + 20.0)
    } else {
        (x + 66.0, ry + 39.0, x + 66.0, ry + 76.0)
    };
    let ph = if designing { 24.0 } else { 36.0 };
    c.rrect(px - 36.0, py - ph / 2.0, 72.0, ph, ph / 2.0, BLACK, a);
    eyes::draw_as(c, preview, px, py, a, if eyes::off() { 0 } else { eyes::style() }, eyes::CUSTOM);
    c.text(&format!("#{r:02X}{g:02X}{b:02X}"), hex_x, hex_y, 12.5, 0.5, 0.5, WHITE, a * 0.85);
    hits.add(px - 36.0, py - ph / 2.0, 72.0, ph, custom);
    for (i, label) in ["R", "G", "B"].iter().enumerate() {
        let hit = Hit::EyeTune(i as u8);
        let mid = ry + if designing { 48.0 + 28.0 * i as f32 } else { 22.0 + 32.0 * i as f32 };
        let bx = if designing { x + w * 0.5 + 51.0 } else { x + 164.0 };
        let bw = right - bx - 46.0;
        let mut lo = rgb;
        let mut hi = rgb;
        lo[i] = 0;
        hi[i] = 255;
        c.text(label, bx - 24.0, mid, 12.5, 0.5, 0.5, WHITE, a * 0.8);
        c.text(&rgb[i].to_string(), right, mid, 12.5, 1.0, 0.5, WHITE, a * 0.9);
        c.fill_hgrad(draw::rrect_path(bx, mid - 4.0, bw, 8.0, 4.0), bx, lo, bx + bw, hi, a);
        let knob = bx + bw * rgb[i] as f32 / 255.0;
        c.circle(knob, mid, 8.0 + cx.hv(hit), WHITE, a);
        c.circle(knob, mid, 5.5, rgb, a);
        hits.add(bx - 6.0, mid - 14.0, bw + 12.0, 28.0, hit);
    }
    ry += editor_h + GAP;
    card(c, x, ry, w, &[ROW_H; 4], a);
    let moods = [
        (tr("Calm", "Điềm tĩnh"), Setting::EyeMood(0)),
        (tr("Normal", "Bình thường"), Setting::EyeMood(1)),
        (tr("Lively", "Lanh lợi"), Setting::EyeMood(2)),
    ];
    let s = eyes::speed(0);
    let preset = eyes::speed(2) == s && (!eyes::blinking() || eyes::speed(1) == s);
    let now = if preset { Setting::EyeMood(s) } else { Setting::EyeMood(9) };
    menu = pick_row(c, cx, 13, tr("Personality", "Tính cách"), (x, ry, w), &moods, now, tr("Custom", "Tuỳ chỉnh"), a, hits).or(menu);
    ry += ROW_H;
    let speeds = [
        (tr("Slow", "Chậm"), Setting::EyeBlink(0, 0)),
        (tr("Normal", "Vừa"), Setting::EyeBlink(0, 1)),
        (tr("Fast", "Nhanh"), Setting::EyeBlink(0, 2)),
    ];
    menu = pick_row(c, cx, 18, tr("Blink speed", "Tốc độ chớp mắt"), (x, ry, w), &speeds, Setting::EyeBlink(0, s), "", a, hits).or(menu);
    ry += ROW_H;
    let rates = [
        (tr("Rarely", "Thưa"), Setting::EyeBlink(1, 0)),
        (tr("Normal", "Vừa"), Setting::EyeBlink(1, 1)),
        (tr("Often", "Thường xuyên"), Setting::EyeBlink(1, 2)),
        (tr("Never", "Không chớp"), Setting::EyeBlink(1, 3)),
    ];
    menu = pick_row(c, cx, 19, tr("Blink frequency", "Tần suất chớp mắt"), (x, ry, w), &rates, Setting::EyeBlink(1, eyes::speed(1)), "", a, hits).or(menu);
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::EyeBounce)), a);
    row_label(c, tr("Bounce to the bass", "Nhún theo nhịp bass"), x, ry, a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::EyeBounce));
    switch(c, cx, right, ry + ROW_H / 2.0, eyes::bounce(), Setting::EyeBounce, a, hits);
    ry += ROW_H + GAP;

    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::Minimal)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::Minimal));
    row_label(c, tr("Only the eyes when idle", "Chỉ hiện mắt khi nghỉ"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, cx.ui.1, Setting::Minimal, a, hits);
    studio_ui::rows(c,cx,(x,ry+ROW_H+GAP,w),a,hits,2);
    menu
}

/// Look → the island with music: its wave, effect and their color, then the background as a
/// grid of small pictures (a click puts one on; the last tile is the user's own picture).
pub(super) fn music_look(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let mut menu = None;
    let m = &cx.music;
    card(c, x, ry, w, &[ROW_H; 3], a);
    let waves = [
        (tr("Off", "Tắt"), Setting::Liquid(0)),
        (tr("A little", "Ít"), Setting::Liquid(1)),
        (tr("Normal", "Vừa"), Setting::Liquid(2)),
        (tr("A lot", "Nhiều"), Setting::Liquid(3)),
    ];
    menu = pick_row(c, cx, 14, tr("Music wave", "Sóng nhạc"), (x, ry, w), &waves, Setting::Liquid(cx.liquid), "", a, hits).or(menu);
    ry += ROW_H;
    let names = crate::fx::names();
    let effects: Vec<(&str, Setting)> = names.iter().enumerate().map(|(i, n)| (*n, Setting::MusicFx(i))).collect();
    menu = pick_row(c, cx, 15, tr("Music effect", "Hiệu ứng nhạc"), (x, ry, w), &effects, Setting::MusicFx(m.fx), "", a, hits).or(menu);
    ry += ROW_H;
    let colors = [(tr("Album art", "Ảnh bìa"), Setting::FxColor(0)), (tr("Theme", "Chủ đề"), Setting::FxColor(1))];
    menu = pick_row(c, cx, 16, tr("Color", "Màu"), (x, ry, w), &colors, Setting::FxColor(m.color), "", a, hits).or(menu);
    ry += ROW_H + GAP;

    ry=studio_ui::rows(c,cx,(x,ry,w),a,hits,1);
    // the background: every picture side by side, the user's own after the built-in ones and a
    // "+" to add one more; the chosen one ringed in the accent
    use crate::backdrop::{OWN, OWN_MAX};
    #[derive(Clone, Copy)]
    enum Tile {
        Built(usize),
        Own(usize),
        Add,
    }
    let names = crate::backdrop::names();
    let mut tiles: Vec<Tile> = (0..OWN).map(Tile::Built).collect();
    tiles.extend((0..m.files.len()).map(Tile::Own));
    if m.files.len() < OWN_MAX {
        tiles.push(Tile::Add);
    }
    let n = tiles.len();
    let cols = 5usize;
    let rows = n.div_ceil(cols);
    let tg = 10.0;
    let tw = (w - 2.0 * IN + 6.0 - (cols as f32 - 1.0) * tg) / cols as f32;
    let th = (tw * 0.6).round();
    let cell = th + 24.0;
    let gh = 30.0 + rows as f32 * (cell + 4.0) + 6.0;
    c.rrect(x, ry, w, gh, 14.0, WHITE, a * 0.06);
    c.text(tr("Background", "Nền"), x + IN + 4.0, ry + 16.0, 13.5, 0.0, 0.5, WHITE, a * 0.95);
    let kept = format!("{}/{OWN_MAX}", m.files.len());
    c.text(&format!("{} {kept}", tr("Your pictures", "Ảnh của bạn")), right, ry + 16.0, 11.0, 1.0, 0.5, WHITE, a * 0.45);
    let media = cx.info.media.as_ref();
    let key = media.map(|m| format!("{}|{}", m.title, m.artist)).unwrap_or_default();
    let cover = media.and_then(|m| m.cover.as_deref().map(|v| v.as_slice()));
    for (k, tile) in tiles.iter().enumerate() {
        let (col, row) = (k % cols, k / cols);
        let (tx, ty) = (x + IN - 3.0 + col as f32 * (tw + tg), ry + 30.0 + row as f32 * (cell + 4.0));
        let (set, on, name) = match *tile {
            Tile::Built(i) => (Setting::Backdrop(i), m.backdrop == i, names[i].to_string()),
            Tile::Own(j) => (Setting::BackdropOwn(j), m.backdrop == OWN && m.file == m.files[j], format!("{} {}", tr("Picture", "Ảnh"), j + 1)),
            Tile::Add => (Setting::BackdropPick, false, tr("Add picture", "Thêm ảnh").to_string()),
        };
        let hov = cx.hv(Hit::Set(set)).max(match *tile {
            Tile::Own(j) => cx.hv(Hit::Set(Setting::BackdropDel(j))),
            _ => 0.0,
        });
        if on {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, th + 6.0, 12.0, cx.accent, a);
        } else if hov > 0.0 {
            c.rrect(tx - 3.0, ty - 3.0, tw + 6.0, th + 6.0, 12.0, WHITE, a * 0.25 * hov);
        }
        let Some(shape) = draw::rrect_path(tx, ty, tw, th, 9.0) else { continue };
        let pm = match *tile {
            Tile::Built(i) => crate::backdrop::get(i, cover, &key, cx.accent, &m.file),
            Tile::Own(j) => crate::backdrop::get(OWN, None, "", cx.accent, &m.files[j]),
            Tile::Add => None,
        };
        match (&pm, *tile) {
            (Some(pm), _) => {
                c.fill(Some(shape.clone()), BLACK, a);
                c.fill_pixmap(Some(shape), pm, (tx, ty, tw, th), a);
            }
            (None, Tile::Add) => {
                // a plus that opens the picker; the picture picked is kept here
                c.rrect(tx, ty, tw, th, 9.0, WHITE, a * mix(0.08, 0.14, hov));
                ic(c, '\u{E710}', "+", tx + tw / 2.0, ty + th / 2.0, 14.0, WHITE, a * 0.7);
            }
            _ => c.fill(Some(shape), BLACK, a),
        }
        // a hint of the island on it: a cover and two lines
        if pm.is_some() || matches!(tile, Tile::Built(0)) {
            let s = th / 60.0;
            c.rrect(tx + 8.0 * s, ty + 9.0 * s, 14.0 * s, 14.0 * s, 3.0 * s, cx.accent, a * 0.9);
            c.rrect(tx + 27.0 * s, ty + 11.0 * s, (tw - 40.0 * s).max(8.0) * 0.8, 3.0 * s, 1.5 * s, WHITE, a * 0.85);
            c.rrect(tx + 27.0 * s, ty + 18.0 * s, (tw - 40.0 * s).max(8.0) * 0.5, 2.5 * s, 1.2 * s, WHITE, a * 0.5);
        }
        let label = c.fit(&name, 11.0, tw + 4.0);
        c.text(&label, tx + tw / 2.0, ty + th + 12.0, 11.0, 0.5, 0.5, WHITE, a * if on { 0.95 } else { 0.6 });
        hits.add(tx - 3.0, ty - 3.0, tw + 6.0, cell, Hit::Set(set));
        // the user's pictures: a small × in the corner, on hover, takes one off
        if let Tile::Own(j) = *tile {
            let del = Setting::BackdropDel(j);
            if hov > 0.0 {
                let (dx, dy, dr) = (tx + tw - 9.0, ty + 9.0, 8.0);
                c.circle(dx, dy, dr + 1.0, BLACK, a * 0.55 * hov);
                c.circle(dx, dy, dr, WHITE, a * mix(0.18, 0.32, cx.hv(Hit::Set(del))) * hov);
                ic(c, '\u{E711}', "×", dx, dy, 8.0, WHITE, a * hov);
            }
            hits.add(tx + tw - 19.0, ty - 1.0, 20.0, 20.0, Hit::Set(del));
        }
    }
    menu
}

/// Settings → Music: what rides beside the lyric, which players count, Discord, the wide panel.
pub(super) fn music_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    let right = x + w - IN;
    let menu = None;
    let m = &cx.music;

    // while a song plays: what rides beside the lyric, and which players count
    card(c, x, ry, w, &[ROW_H; 2], a);
    row_label(c, tr("Beside the lyric", "Hiện cạnh lời hát"), x, ry, a);
    hits.add(x,ry,w,ROW_H,Hit::Hint(Setting::LyricExtra(0)));
    let chips = [(tr("Time", "Giờ"), 1u8), (tr("Weather", "Thời tiết"), 2), (tr("Eyes", "Mắt"), 4)];
    let mut cx_r = right;
    for (name, bit) in chips.iter().rev() {
        let on = m.extras & bit != 0;
        let set = Setting::LyricExtra(*bit);
        let cw = c.text_width(name, 11.5) + 22.0;
        let (bx, by, bh) = (cx_r - cw, ry + ROW_H / 2.0 - 11.0, 22.0);
        let hov = cx.hv(Hit::Set(set));
        c.rrect(bx, by, cw, bh, bh / 2.0, WHITE, a * if on { 0.92 } else { mix(0.08, 0.16, hov) });
        c.text(name, bx + cw / 2.0, by + bh / 2.0, 11.5, 0.5, 0.5, if on { BLACK } else { WHITE }, a * if on { 1.0 } else { 0.7 });
        hits.add(bx, by - 4.0, cw, bh + 8.0, Hit::Set(set));
        cx_r = bx - 6.0;
    }
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::MusicOnly)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::MusicOnly));
    row_label(c, tr("Music apps only", "Chỉ app nghe nhạc"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, m.only, Setting::MusicOnly, a, hits);
    ry += ROW_H + GAP;

    // the Home page: wide with tools and pinned apps, or the compact card
    card(c, x, ry, w, &[ROW_H], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::HomeWide)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::HomeWide));
    row_label(c, tr("Wide panel (Home: tools, pinned apps)", "Bảng rộng (trang Chính có công cụ, app ghim)"), x, ry, a);
    switch(c, cx, right, ry + ROW_H / 2.0, m.home_wide, Setting::HomeWide, a, hits);

    menu
}

/// Settings → Discord: Discord itself (and how it answers), then a switch for each player or site.
pub(super) fn discord_page(c: &mut Canvas, cx: &Ctx, (x, mut ry, w): (f32, f32, f32), a: f32, hits: &mut Hits) -> Option<Menu> {
    use crate::discord::{SOURCES, badge_on, lyrics_on, on, source_on, status};
    let right = x + w - IN;
    // a row's name, and under it a smaller line
    let two = |c: &mut Canvas, ry: f32, name: &str, sub: &str, k: f32| {
        let mid = ry + ROW_H / 2.0;
        c.text(name, x + IN + 4.0, mid - 8.0, 13.5, 0.0, 0.5, WHITE, a * 0.95 * k);
        let sub = c.fit(sub, 11.5, w - 2.0 * IN - 62.0);
        c.text(&sub, x + IN + 4.0, mid + 9.0, 11.5, 0.0, 0.5, WHITE, a * 0.7 * k);
    };
    // (with Discord off, the rest waits for it)
    let k = if on() { 1.0 } else { 0.5 };
    card(c, x, ry, w, &[ROW_H; 3], a);
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::Discord)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::Discord));
    two(c, ry, tr("Show on Discord", "Hiện lên Discord"), &status(), 1.0);
    switch(c, cx, right, ry + ROW_H / 2.0, on(), Setting::Discord, a, hits);
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::DiscordLyrics)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::DiscordLyrics));
    two(c, ry, tr("Lyrics under your name", "Lời bài hát dưới tên bạn"), tr("The line being sung, as the song goes on", "Câu đang hát, chạy theo bài"), k);
    switch(c, cx, right, ry + ROW_H / 2.0, lyrics_on(), Setting::DiscordLyrics, a, hits);
    ry += ROW_H;
    row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(Setting::DiscordBadge)), a);
    hits.add(x, ry, w, ROW_H, Hit::Set(Setting::DiscordBadge));
    two(c, ry, tr("mig's icon in voice channels", "Icon mig trong phòng thoại"), tr("Friends see “Playing mig”; hidden while a game runs", "Bạn bè thấy “Đang chơi mig”; tự ẩn khi có game chạy"), k);
    switch(c, cx, right, ry + ROW_H / 2.0, badge_on(), Setting::DiscordBadge, a, hits);
    ry += ROW_H + GAP;

    caption(c, tr("What to show", "Hiện những gì"), x, ry, a);
    ry += 18.0;
    card(c, x, ry, w, &[ROW_H; SOURCES.len()], a);
    for (i, (_, _, en, vi, about_en, about_vi)) in SOURCES.iter().enumerate() {
        let set = Setting::DiscordSrc(i as u8);
        row_hover(c, x, ry, w, ROW_H, cx.hv(Hit::Set(set)), a);
        hits.add(x, ry, w, ROW_H, Hit::Set(set));
        // videos are not followed at all with "Music apps only"
        let sub = if i >= 3 && cx.music.only {
            tr("Turn off Music apps only (Music) to detect videos", "Tắt “Chỉ app nghe nhạc” (mục Nhạc) để nhận video")
        } else {
            tr(about_en, about_vi)
        };
        two(c, ry, tr(en, vi), sub, k);
        switch(c, cx, right, ry + ROW_H / 2.0, source_on(i), set, a, hits);
        ry += ROW_H;
    }
    None
}
