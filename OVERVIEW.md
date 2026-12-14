# Tổng quan — mig v0.25.19

**mig**: Dynamic Island kiểu iPhone cho Windows 10/11, viết bằng Rust (trước v0.12.1 tên là "Rust Dynamic Island"). Một notch màu đen dính liền giữa mép trên màn hình (màn hình chính, hoặc màn hình bạn chọn), hai góc trên cong lõm vào mép (`draw::hanging_path`), góc dưới bo 14 khi thu gọn và tròn dần tới 30 khi mở. Viên thuốc lúc thu gọn luôn có đôi mắt (lúc nghỉ cạnh đồng hồ, lúc phát nhạc cạnh đồng hồ hoặc giữa lời bài hát và sóng nhạc ở taskbar, lúc dùng mic, lúc hẹn giờ): mắt dịu dần theo con trỏ chuột, chớp theo nhịp (thỉnh thoảng chớp đôi), cười "^ ^" 1,5 giây sau mỗi hoạt động. Cú chớp theo đường cong `eyes::blink_curve` (nhắm trong 38 % đầu, mở chậm hơn, smoothstep hai đầu) và vẽ ở tần số quét màn hình; mắt đứng yên thì vòng lặp nghỉ. Ba tốc độ ở Cài đặt → Giao diện: tốc độ chớp 380 / 240 / 150 ms (`EyeBlinkSpeed`), hay chớp 5–12 / 2,5–6,5 / 1,2–3,5 giây (`EyeBlinkOften`), nhìn theo chuột 4 / 12 / 28 mỗi giây (`EyeFollow`). Kiểu mắt (nhộng, tròn, vuông, **mèo**, tắt) và màu (5 màu) lưu trong file cài đặt (`EyeKind`, `EyeColor`); `EyeKind` thay `EyeStyle` cũ (3 = tắt thành 4). Mắt mèo: hình hạnh nhân (`eyes::almond`, khoé ngoài xếch lên), con ngươi dọc màu đen đảo theo chuột. Tâm trạng: ngủ (nét ngang + "z") khi không chạm máy quá 180 giây hoặc từ 0–5 giờ sáng sau 20 giây; lim dim (nửa chiều cao) khi pin ≤ 20 % và chưa sạc; quầng sáng xanh lá khi đang sạc. Nó giãn ra khi có hoạt động và mở thành bảng điều khiển nhỏ khi bấm vào.

- **Nhẹ:** khoảng 40 MB RAM, gần như 0% CPU khi nghỉ. Không dùng GPU, không dùng thư viện giao diện.
- **Hai ngôn ngữ:** English và Tiếng Việt. Mặc định theo ngôn ngữ Windows, đổi trong menu khay → Ngôn ngữ.
- **Không cần admin**, không cài keyboard hook, nên không đụng tới anti-cheat (Vanguard…).

---

## 1. Các trạng thái của island

| Trạng thái | Khi nào | Hiện gì |
|---|---|---|
| **Viên thuốc** | Bình thường | Đồng hồ (hoặc thời gian Pomodoro còn lại); khi có nhạc thì thêm sóng nhạc; rê chuột không hiện nút gì trên viên thuốc (từ v0.15.0 bỏ nút ⏮ ⏯ ⏭); mở bảng bằng cách bấm, hoặc rê chuột nếu chọn "Rê chuột" trong Cài đặt (`HoverMode`); chấm cam (mic) / xanh (camera) khi có app đang dùng |
| **Cuộc gọi** | Có app đang dùng mic | Nút mic (bấm để tắt/bật mic) + thời gian đã gọi |
| **Hoạt động** | Vài giây sau một sự kiện | Âm lượng, đổi loa/tai nghe, cắm/rút USB, cắm/rút sạc, Caps Lock, đổi bàn phím, thông báo Windows, V/E của MingKey, ảnh chụp màn hình, điện thoại kết nối, pin Bluetooth yếu |
| **Bảng 6 nút tab** | Bấm vào island (hoặc kéo island ra khỏi mép hơn 16 px) | Xem mục 2 |
| **Ẩn** | Đang chơi game toàn màn hình (game dạng cửa sổ chỉ ẩn khi tắt `FsWindowed`; bật `FsDynamic` thì hiện một lát khi có tin mới), app toàn màn hình khác (phim…), hoặc tự ẩn từ khay | — |

Bấm ra ngoài hoặc bấm vào chỗ trống trong bảng thì island thu lại.

**Chế độ taskbar:** island nằm trong khoảng trống của taskbar ở đáy màn hình. Hoạt động giãn sang ngang ngay trong taskbar, cao bằng viên thuốc, thông báo gọn một dòng, có vạch đếm ngược mảnh ở đáy. Nếu hoạt động rộng ra sẽ đè lên nút của taskbar, cửa sổ island trượt ngang (lò xo `nudge`) vào khoảng trống gần nhất; vị trí các nút (Start, tìm kiếm, app, khay, đồng hồ) đọc bằng UI Automation trên một luồng nền (`taskbar.rs`), quét lại mỗi khi có hoạt động mới. Trên taskbar tối, viên thuốc và hoạt động có nền alpha 1,5/255 (gần như trong suốt nhưng vẫn nhận chuột) nên taskbar thật hiện phía sau. Island đọc một hàng pixel của taskbar (BitBlt, ngay dưới mép trên, cả bề ngang màn hình, mỗi 2 giây; island bị loại khỏi ảnh chụp nên đọc được nền phía sau), lấy trung vị dưới island làm màu chân bảng mở, và 10 px cuối của bảng được phủ màu taskbar theo từng cột 2 px; bảng mở bay lên (lò xo `lift`) sát taskbar, phần dưới kéo dài xuống đáy màn hình, chỗ nối có góc lõm bo 14; thân bảng tô gradient từ màu taskbar sáng thêm 7 % ở trên xuống đúng màu taskbar ở chỗ nối, viền trắng và bóng đen cũng mờ dần về 0 ở chỗ nối. Rê chuột lên island không có lớp sáng (từ v0.15.0); mở bảng theo tuỳ chọn Bấm / Rê chuột. Khi đang phát nhạc, viên thuốc rộng 300 px, có ảnh bìa (hoặc ô nốt nhạc) và dòng lời bài hát hiện tại (không có lời thì tên bài — ca sĩ). Taskbar sáng thì nội dung xám của viên thuốc được đảo sang tối (`draw::invert_grays`) để đọc được trên nền sáng; bảng mở vẫn là thẻ nổi cách taskbar 10 px có bóng đổ. Taskbar trong suốt hoặc làm mờ (TranslucentTB…) cũng dùng thẻ nổi (`tb_clear`, từ v0.15.0): hàng pixel taskbar được so với hàng desktop ngay phía trên, nếu quá nửa giống nhau hoặc hàng taskbar không đều một màu (dưới 80 % điểm gần trung vị) thì coi là hình nền lộ qua (`see_through`); viên thuốc lúc đóng vẫn trong suốt. Bảng mở cũng trượt tránh nút taskbar như hoạt động. Bật/tắt bằng nút ở tab Điều khiển nhanh (ghi "Taskbar" khi đang ở mép trên, "Dynamic" khi đang ở taskbar) hoặc menu khay; lưu trong file cài đặt (`Taskbar`). Khi chuyển, island co thành chấm, trượt ra khỏi mép hiện tại (lò xo `drop`) rồi bật vào từ mép kia. Lần đầu, island đứng ở khoảng 1/4 bề ngang từ trái (chỗ trống bên trái các icon). Island tự đưa mình lên trên taskbar mỗi khi taskbar được bấm.

**Kéo sang ngang:** nhấn giữ island đang thu gọn rồi kéo trái/phải. Mỗi chế độ lưu vị trí riêng ở registry (`IslandX`, `TaskbarX`); kéo gần giữa thì tự hít vào chính giữa.

**Mở bảng, đổi tab:** Cài đặt → Chung chọn **Bấm** (mặc định) hoặc **Rê chuột** (`HoverMode`). Bấm: bấm island để mở, bấm icon tab để đổi trang. Rê chuột: để chuột yên 350 ms trên island là mở, mở kiểu này mà chưa bấm vào thì chuột rời đi 450 ms là thu lại; để chuột yên 260 ms trên icon tab là đổi trang (`step_hover_open`). Cả mép trên lẫn taskbar.

**Lời bài hát trong viên thuốc:** khi đang phát và có lời đồng bộ, viên thuốc hiện ảnh bìa + dòng lời hiện tại, bề rộng = độ dài dòng + 92 px, trong khoảng 200–360 px, lò xo co giãn theo từng dòng. Ở taskbar, không có lời thì hiện tên bài — ca sĩ; ở mép trên thì về đồng hồ + sóng nhạc.

**Cuộn chuột:** cuộn trên island đang thu gọn để chỉnh âm lượng (2 % mỗi nấc). Giữ Shift khi cuộn để chuyển bài (một bài mỗi nấc đầy, cộng dồn cho touchpad).

**Ẩn khỏi ảnh chụp:** mặc định island dùng `WDA_EXCLUDEFROMCAPTURE` nên không lọt vào ảnh chụp, video quay hay chia sẻ màn hình. Menu khay → "Hiện trong ảnh chụp và quay màn hình" chuyển sang `WDA_NONE` (`ShowInCapture`); khi đó island ngừng đọc màu taskbar lúc bảng đang mở, vì ảnh đọc được sẽ chứa chính bảng.

**Chữ:** Segoe UI, ký tự không có trong Segoe UI (biểu tượng, emoji trong tên bài hay thông báo) lấy từ Segoe UI Symbol rồi Segoe UI Emoji (vẽ một màu); bỏ qua ký tự nối ZWJ và bộ chọn biến thể emoji.

**Bấm xuyên qua:** giữ Ctrl khi chuột ở trên island (lúc đang thu gọn), island mờ đi và mọi cú bấm đi xuyên xuống cửa sổ phía sau (tab trình duyệt, nút đóng…). Đưa chuột ra khỏi island thì nó hiện lại bình thường.

## 2. Bảng tab

Thanh tab có 5 nhóm và nút bánh răng: Chính + Thời tiết, Điều khiển nhanh, Clipboard + Kệ file, Điện thoại, Hỏi nhanh + Nhắc việc (`panel::G_PAGES`). Nhóm có hai trang thì có chữ chuyển trang ở đầu bảng (`text_tabs`: trang đang xem sáng, có gạch màu nhấn bên dưới) (bảng cao thêm 28 px, 340 × 358); mỗi nhóm nhớ trang xem lần cuối. Cài đặt → Giao diện → Thanh tab: bấm để ẩn / hiện một nhóm (`TabHidden`, mỗi nhóm một bit), kéo để đổi chỗ (`TabOrder`, ví dụ "0,2,1,3,4"). Bánh răng luôn ở cuối. Lớp sáng khi rê chuột trên mọi nút hiện dần trong 90 ms và tắt dần trong 160 ms (`hover_fx`, `Ctx::hv`).

Các trang:

1. **🏠 Chính**
   - Giờ, ngày, % pin (laptop).
   - Pin thiết bị Bluetooth (tai nghe, chuột, bàn phím): máy yếu nhất hiện cạnh ngày, kèm "+N" nếu còn máy khác. Dưới 20 % thì chữ đỏ và island nhắc một lần.
   - Thanh âm lượng cạnh nút ⏮ ⏯ ⏭ (bấm icon loa để tắt tiếng).
   - Bài đang phát kèm ảnh bìa album (đọc qua `BitmapDecoder`, cắt vuông 96 px, thử lại vài lần nếu app đặt ảnh muộn), lời bài hát chạy theo nhạc, thanh tiến độ.
   - Nút lùi 10 giây, ⏮ ⏯ ⏭, tiến 10 giây. Chạy với mọi app phát nhạc có báo cho Windows: Spotify, trình duyệt, YouTube Music…
2. **☀️ Thời tiết + lịch**
   - Nhiệt độ, tình trạng trời, nơi bạn ở, cao/thấp trong ngày.
   - Vị trí: `Geolocator` của Windows (chấp nhận bản định vị cũ tối đa 10 phút, chờ tối đa 15 giây), tên phường / quận từ Nominatim (bỏ tiền tố "Phường", "Quận"…; chỉ hỏi lại khi máy dời quá ~1 km). Định vị tắt hoặc không có kết quả thì dùng ip-api.com.
   - Lịch tháng, tuần bắt đầu từ thứ hai, đánh dấu hôm nay.
   - Gương camera (`T_MIRROR`, nhóm Điều khiển; `camera.rs`): Media Foundation source reader của camera đầu tiên (`MFEnumDeviceSources`, `MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING` → RGB32), thu nhỏ còn cạnh dài 480 px và lật ngang trên luồng riêng; luồng chạy khi `camera::view()` còn được gọi trong 1,5 giây gần nhất (chỉ lúc trang Gương đang mở), mỗi khung gửi `Event::Redraw`. Trang cắt khung cho vừa (giữa ảnh).
   - Bấm ảnh bìa ở trang Chính rộng (`Hit::MusicBig`, `MusicPrefs::big`): bảng về `MUSIC_WIDE` với `music_wide`; nút lưới ở góc cạnh chip trình phát đưa về `HOME_WIDE`.
   - Trang Mặt trời (`T_SUN`, `panel/sun.rs`, nhóm Chính + Thời tiết): giờ mọc / lặn từ open-meteo (`daily=sunrise,sunset`, `Weather::sun` tính bằng phút sau nửa đêm), giữa trưa = trung bình hai giờ đó, giờ vàng = 60 phút trước khi lặn. Vòng cung là sin từ mọc tới lặn, phần đã đi tô vàng → cam; đếm ngược tới mốc tiếp theo (sau khi lặn là giờ mọc ngày mai, lấy bằng giờ mọc hôm nay).
   - Nút ‹ › hai bên bảng (`Hit::PageStep`) và hàng chấm ở đáy: danh sách trang `panel::page_list` (mọi trang của các nhóm đang hiện, theo thứ tự thanh tab), dùng chung với lăn chuột (`App::step_page`); ẩn khi có tấm xem trước hay bảng chuyển đổi.
   - Trang Chính kiểu rộng (`home_wide` trong `panel/home.rs`, bảng `HOME_WIDE` 500 × 362, bật / tắt ở Cài đặt → Nhạc, `HomeWide`): chip chọn cột trái (`HomeLeft`: 0 nhạc, 1 vừa copy, 2 âm lượng); 8 ô `home::TOOLS` (`App::home_tool`): Chụp vùng và Lấy màu dùng lớp chọn vùng `select.rs` (`Purpose::Shot`, `Purpose::Color`: một cú bấm, lớp phủ mờ hơn; màu đọc bằng `GetPixel` sau 120 ms, mã #RRGGBB vào clipboard), Mã QR mở tấm xem trước của đoạn chữ vừa copy kèm QR, Chữ trơn ghi lại chữ trong clipboard không định dạng. Hàng app ghim: `pins.rs` (đường dẫn trong `HomePins`, mỗi dòng một app; icon lấy bằng `IShellItemImageFactory` trên luồng nền); "+" mở hộp chọn .exe / .lnk (`pick_file`).
3. **🎚️ Điều khiển nhanh** (hai trang: Điều khiển, Lối tắt)
   - Bố cục kiểu trung tâm điều khiển điện thoại (`controls_tab`): âm lượng và độ sáng là hai thanh dọc 54 px bên trái (`tall_slider`, tô từ dưới lên; `App::slide` đọc trục dọc khi hit cao hơn rộng; 34 px dưới cùng là nút tắt tiếng), các nút còn lại là ô 2 hoặc 3 cột có tên và trạng thái. Ô Wi-Fi và Bluetooth (`quick.rs`: `Windows.Devices.Radios`, trạng thái đọc trên luồng nền, nhớ 3 giây). Hàng Chế độ nguồn ở đáy (`PowerGetEffectiveOverlayScheme` / `PowerSetActiveOverlayScheme` trong powrprof.dll, nạp động).
   - Trang Lối tắt (`launch_tab`, `panel::LAUNCH`): nút Chụp, Cắt vùng (`ms-screenclip:`), Quay và 8 ô mở app. Ô Chuyển ảnh mở bảng chuyển đổi với ảnh mới nhất trong clipboard, không có thì hộp chọn file (`pick_picture` + `conv_rx`).
   - Lăn chuột khi bảng mở: chuyển trang qua mọi nhóm đang hiện theo thứ tự thanh tab (`on_wheel`, gom `wheel_acc` đủ 120 mới chuyển; không chạy khi đang ở clipboard, xem trước, bảng chuyển đổi hay cửa sổ Cài đặt).
   - Âm lượng: kéo thanh trượt, bấm icon loa để tắt tiếng.
   - Độ sáng màn hình: chỉ với màn rời hỗ trợ DDC/CI.
   - Tắt mic.
   - Chế độ tối/sáng của Windows.
   - Chụp màn hình: lưu PNG vào `Pictures\Screenshots` và copy vào clipboard.
   - Quay màn hình: trình quay riêng của mig (`record.rs`, từ v0.15.0). Windows Graphics Capture lấy hình màn hình đang chứa island (có con trỏ, không viền vàng), WASAPI thu tiếng máy (loopback) và mic, Media Foundation nén H.264 + AAC ra MP4 trong `Videos\mig`. Cài đặt → **Quay video**: vùng quay (cả màn hình / chọn vùng), fps (15 / 24 / 30 / 60), bật tắt và âm lượng cho tiếng máy và mic (mic mặc định tắt); lưu trong file cài đặt (`RecRegion`, `RecFps`, `RecSystem`, `RecSystemVol`, `RecMic`, `RecMicVol`). Chế độ chọn vùng mở lớp phủ tối (`select.rs`) để kéo khung, Esc hoặc chuột phải là huỷ. Lúc quay, island hiện viên "● Đang quay m:ss" (ưu tiên hơn thông báo khác, trừ báo thức); bấm vào island hoặc nút Quay để dừng. Debug: `ISLAND_REC=<giây>[,x,y,w,h]` quay ngay rồi tự dừng, `ISLAND_REC=pick` mở khung chọn vùng.
   - Các nút hiện theo thứ tự và ẩn / hiện chọn ở Cài đặt → Nút (`ControlOrder`, `ControlHidden`); ẩn hết thì tab ghi cách bật lại.
   - Copy chữ (`ocr.rs`, phím tắt mặc định Ctrl + Alt + T đăng ký bằng `RegisterHotKey`, đổi được): kéo chọn vùng bằng lớp phủ `select.rs` (dùng chung với quay vùng, `select::Purpose::Text`), chụp vùng đó phóng 2× (`StretchBlt` + `CAPTUREBLT`), chuyển xám, đảo nền tối, kéo giãn tương phản, rồi đọc bằng **Tesseract 5** kèm theo (`tesseract\` cạnh mig.exe: `tesseract.exe` + 26 DLL + `tessdata\vie.traineddata` bản tessdata_best; ảnh gửi qua file PGM xám trong %TEMP%, `-l vie --psm 6`, `CREATE_NO_WINDOW`, khoảng 0,3 giây). Gói `vie` đọc được cả tiếng Anh. Không có thư mục đó (hoặc Tesseract lỗi) thì dùng `Windows.Media.Ocr` (engine en-US); Windows không có gói OCR tiếng Việt, nên khi app để tiếng Việt `plain_letters()` bỏ các dấu đọc sai. Kết quả vào clipboard, island báo dòng đầu và "+N dòng" (hoặc "Không thấy chữ nào"). Khi thanh trượt âm lượng / độ sáng mở thì hàng nút thứ 3 ẩn đi.
   - Pomodoro: 25 phút tập trung rồi 5 phút nghỉ, viên thuốc đếm ngược, island báo khi hết mỗi phiên. Bấm lần nữa để dừng.
   - Taskbar / Dynamic: chuyển island giữa mép trên và taskbar (nút ghi chế độ sẽ chuyển sang).
4. **📋 Clipboard**
   - 7 mục gần nhất (`clip::MAX_ITEMS`), chữ hoặc ảnh. Ảnh đọc từ `CF_DIB`, giữ tối đa 2 ảnh chưa ghim trong RAM, hình nhỏ 48 px cắt vuông giữa. Vạch màu: chữ xanh dương, ảnh xanh lá, ghim hồng.
   - Bấm một dòng để copy lại. Nhấn giữ: sau 0,18 giây dòng đầy dần, tới 0,65 giây thì copy, thu island và gửi Ctrl+V vào app đang ở trước.
   - Ghim: tối đa 5, luôn nằm trên cùng, không bị "Xoá hết". Chữ đã ghim lưu trong file cài đặt `ClipPins` (ngăn cách bằng U+001E); ảnh ghim chỉ giữ tới khi tắt app.
   - Mục chưa ghim chỉ nằm trong RAM.
   - Bỏ qua nội dung mà trình quản lý mật khẩu đánh dấu riêng tư.
   - Xem trước (từ v0.16.3): di chuột lên dòng hiện nút con mắt (`Hit::ClipView`), bấm mở tấm xem trước phủ lên bảng (xem `src/peek.rs`).
   - Giữ định dạng và file (từ v0.16.3): copy lại trả đủ HTML / RTF; file copy trong Explorer là một mục (biểu tượng file vàng); mã màu có chấm màu (xem `src/clip.rs`).
   - Từ v0.16.3: giữ 30 mục, cuộn được, ô tìm ở trên (`clip_query`, so khớp bỏ dấu bằng `fold()`). Xem trước chữ có hàng nút `PeekTool`: chữ trơn, HOA, thường, bỏ dấu, nối dòng (copy luôn), QR (`remote::qr`); ảnh có nút đọc chữ (`ocr::start_image`).
5. **📁 Kệ file**
   - Thả file vào island để cất lâu dài, rồi bấm để mở hoặc kéo ra Explorer, Discord, trình duyệt…
   - Đổi định dạng ảnh (từ v0.16.0, xem `src/convert.rs` trong bảng file): nút Đổi trên ảnh, thả toàn ảnh vào island, hoặc Explorer → "Đổi định dạng với mig"; ảnh trong tab Clipboard có nút Lưu.
   - Xem trước (từ v0.16.3): nút con mắt ở góc dưới phải biểu tượng file (`Hit::ShelfView`); file nén hiện cây thư mục bên trong.
   - Kho lâu dài (từ v0.22.0): danh sách lưu ở `%APPDATA%\mig\shelf.tsv` ("thêm \t mở lần cuối \t đường dẫn", mới nhất trước, file đã mất bị bỏ lúc đọc), tối đa 2000 file. File thả vào được chép (luồng riêng, "Đang chép…") vào Documents\mig, trùng tên thì "tên (2).đuôi"; file của chính mig (thư mục cha tên `mig`: video quay màn hình, ghi âm, file từ điện thoại) giữ nguyên chỗ; file chỉ đi qua (gửi sang điện thoại từ menu khay, ảnh đã đổi) dùng `shelf::keep`, không chép.
   - Chip lọc: Tất cả, từng loại có file (Nhạc / Ghi âm / Tài liệu / Ảnh / Video / Khác, `shelf::KIND_*`; ghi âm = file nhạc trong Music\mig), Chưa xem (chưa mở lần nào, chấm màu nhấn cạnh tên), Để lâu (≥ 30 ngày không mở, chữ cam "N ngày chưa dùng"). Hàng chật thì bỏ chip loại ít file nhất. Lưới 4 cột cuộn mượt (`shelf_scroll` / `shelf_shown`, nửa hàng mỗi nấc). Bấm file thì mở bằng app mặc định; mở, xem trước, kéo ra, gửi, đổi đều tính là đã dùng (`shelf::mark_used`).
   - ✕ bỏ file khỏi kho; file trong thư mục của mig vào Thùng rác (`SHFileOperationW` + `FOF_ALLOWUNDO`), file ở chỗ khác giữ nguyên. "Xoá hết" chỉ có ở mục Để lâu. Nút Ghi âm ở thanh dưới (`Hit::Voice`).
   - Nhắc (Cài đặt → Chung → Nhắc file trong Kệ file, `ShelfRemind`): file chưa mở sau 1 ngày, hoặc để lâu; mỗi loại nhiều nhất 20 giờ một lần (`ShelfNudgeNew` / `ShelfNudgeOld`), kiểm tra 10 phút một lần khi island rảnh và người dùng đang ở máy; bấm thì mở kho ở đúng mục.
6. **📱 Điện thoại**
   - Bật lên rồi quét QR bằng camera điện thoại. Điện thoại phải chung Wi-Fi với máy tính.
   - Trang web trên điện thoại có:
     - bàn di chuột: chạm để click, 2 ngón để cuộn;
     - nút chuột phải;
     - ô gõ chữ (gõ được tiếng Việt);
     - phím Enter / Esc / Tab / Alt+Tab / mũi tên;
     - nút nhạc và âm lượng;
     - danh sách file trên kệ để tải về điện thoại;
     - nút "Chọn file…" để gửi file lên máy: lưu vào `Downloads\mig` (không ghi đè, trùng tên thành `x (2).jpg`, tối đa 4 GB), tự lên kệ, island báo "Đã nhận từ điện thoại";
     - trên Android (trình duyệt, không phải app): link tải app mig, khi bộ cài đã đặt `mig.apk` cạnh `mig.exe`.
   - **App Android** (`android/`, Kotlin, chỉ dùng `androidx.core` (zxing cần để xin quyền camera, thiếu là màn quét crash), khoảng 0,26 MB): quét QR một lần (zxing-android-embedded) là nhớ máy. Màn hình chính là trang remote trong WebView (chọn file, tải file qua DownloadManager). Thêm mục **Chia sẻ → Gửi lên máy tính** (`ShareActivity`, `POST /up`, gửi được nhiều file). Quét QR bằng app camera thì Android cũng gợi ý mở bằng mig (cổng 8765–8768).
   - Mã khoá lưu trong file cài đặt (`RemoteKey`) để app không phải ghép lại; **Mã mới** thay mã và ngắt mọi điện thoại. Remote đang bật lúc thoát thì lần sau tự bật lại (`RemoteOn`, thử lại 1 phút chờ có mạng).
   - **Học từ LocalSend:**
     - *Hỏi trước khi nhận* (`RemoteAsk`, mặc định bật): điện thoại gọi `GET /ask?n=&c=&s=` trước, island hiện `Act::Offer` với nút Nhận / Từ chối (60 giây, `remote::answer`); đồng ý thì trả token cho `c` file, `POST /up` phải kèm `&t=<token>` (không có: 401). Từ chối: 409.
     - *Tự tìm lại máy*: island nghe UDP cổng 8765 (nhóm multicast `239.255.77.73` và broadcast), trả lời `mig?` bằng `mig!<cổng>`. App (`Discover.kt`) thử địa chỉ đã lưu, rồi UDP, rồi quét cả dải /24 trên cổng 8765–8768; chỉ nhận máy trả 200 cho `/ping?k=<mã>`.
     - *Chữ / link vào clipboard*: `POST /text` (Chia sẻ chữ trong app) hoặc tin WebSocket `{"t":"clip"}` (nút chép cạnh ô gõ) → `Event::PhoneText`.
     - *Máy gửi sang điện thoại*: nút xanh trên file ở kệ khi có điện thoại kết nối → `remote::push(id)` → WebSocket gửi `{"t":"file"}` → trang tự tải `/f/<id>` và ghi ở đầu trang.
   - App báo bản mới (`Updater.kt`): hỏi `releases/latest` của GitHub tối đa 12 giờ một lần; bản mới có `mig.apk` thì hỏi Cập nhật, tải bằng HttpURLConnection vào `cacheDir/update` (hộp thoại có thanh tiến độ) rồi cài đè qua `PackageInstaller` (Android 12+: `USER_ACTION_NOT_REQUIRED`, cần xác nhận thì `UpdateInstalled` mở màn hình của hệ thống; quyền `REQUEST_INSTALL_PACKAGES`). `versionCode` = 0.15.0 → 1500, phải tăng mỗi bản. Mỗi GitHub Release cần đính kèm `mig.apk`.
7. **🔍 Hỏi nhanh**
   - Bấm vào ô rồi gõ, Enter để hỏi, Esc để thôi. Lúc gõ island tạm nhận bàn phím (bỏ `WS_EX_NOACTIVATE`).
   - Phím tắt **Ctrl + Alt + M** (mặc định, đổi được ở Cài đặt → Nút; `RegisterHotKey`, không phải keyboard hook) mở island ở tab này và đặt sẵn con trỏ vào ô; bấm lần nữa để thu lại. Không có tác dụng khi island đang ẩn vì game. Nếu app khác đã giữ tổ hợp này, mig ghi log và bỏ qua.
   - Trả lời tại chỗ: giờ, ngày; phép tính (+ - * / ^ %, ngoặc, "của", "x", "÷", dấu phẩy thập phân hoặc phân cách hàng nghìn); đổi tiền (USD, VND, EUR, JPY, KRW, CNY, GBP, THB, SGD, AUD, TWD, hậu tố k / tr).
   - Dịch: "dịch …" hoặc "translate …" (`ask::translate_request`, "dịch vụ" không tính vì sau "dịch" phải là cách hoặc dấu hai chấm). Chỉ "dịch" thì lấy chữ trong clipboard. Gọi endpoint công khai `translate.googleapis.com` (`client=gtx`, tự nhận ngôn ngữ nguồn): có dấu tiếng Việt thì dịch sang Anh, không thì sang Việt; nếu Google nhận ra nguồn trùng đích (tiếng Việt không dấu) thì dịch lại sang chiều kia. Tối đa 480 byte. Bản dịch vào clipboard (`take_result` trả cờ copy); câu trả lời dài được ngắt dòng (`panel::wrap`, tối đa 7 dòng) thay chỗ các dòng gợi ý.
   - Câu khác: mở tìm kiếm Google trong trình duyệt.
8. **✅ Nhắc việc** (`remind.rs`)
   - Báo thức hằng ngày: mặc định tắt, 07:00, tên "Báo thức" (`AlarmOn`, `AlarmTime` tính bằng phút sau nửa đêm, `AlarmLabel`). Bấm vào tên để đổi, Enter để lưu, Esc để bỏ. Nút − / + đổi 5 phút một lần. Đúng phút đó island hiện hoạt động Báo thức rộng 370 px, lời nhắc chạy ngang (`Canvas::marquee`, mờ dần ở hai đầu), và cứ 6 giây kêu một tiếng chuông nhỏ (`Windows Notify Calendar.wav`, không có thì `chimes.wav`); bấm island để tắt, tự dừng sau 60 giây. Mỗi ngày chỉ kêu một lần.
   - Nhắc nghỉ mắt: Tắt / 30 / 45 / 60 phút (`BreakEvery`). Đếm thời gian dùng máy liền; rời máy quá 5 phút (`idle_secs`) thì đếm lại.
   - Việc cần làm: tối đa 30 việc, lưu ở `Todos` (mỗi dòng "1\t" hoặc "0\t" rồi chữ). Việc chưa xong đứng trước.
9. **⚙️ Cài đặt**: từ v0.19.0 là **cửa sổ riêng** (nút bánh răng cuối thanh tab, menu khay → Cài đặt, kết quả tìm cài đặt ở Hỏi nhanh, bánh răng ở tab Widget). Island không còn trang Cài đặt.
   - Cửa sổ thường của Windows (`setwin.rs`): thanh tiêu đề tối cùng màu nền chủ đề, có ở taskbar và Alt+Tab, to hơn island 40 % (`ZOOM`), theo DPI từng màn hình. Thanh bên trái 9 trang: Chung, Báo thức (bật, giờ − / +, tên, nhắc nghỉ mắt), Giao diện, Mắt, Nhạc, Nút & phím tắt, Quay màn hình, Widget, Điện thoại (`panel::settings_window`, `panel/setwin.rs`). Trang dài thì lăn chuột để cuộn; Esc đóng cửa sổ. Trong cửa sổ, `pick_row` vẽ lựa chọn thành hàng nút (`pick_buttons`, cờ `BUTTONS`), danh sách quá dài thì thành ‹ giá trị ›. Ô xem trước khi rê lên một lựa chọn nằm bên phải trang.
   - Vẽ bằng chính các hàm trang cũ (`general_page`, `look_page`…) trên canvas riêng của cửa sổ; chuột của cửa sổ đi qua đúng `on_down` / `on_move` / `on_up` của island, chỉ đổi tạm `hits` và `mouse` sang của cửa sổ (`App::with_sw`, cờ `in_sw`), nên kéo chip, thanh trượt, danh sách thả xuống, gõ chữ, đổi phím tắt chạy y như trước. Dữ liệu vẽ dùng chung macro `panel_ctx!`. Đóng cửa sổ là giải phóng canvas của nó.
   - Trang Widget: công tắc hiện tab Widget, thư viện thẻ có hình xem trước trực tiếp (21 thẻ, 4 cột): chọn Trái / Phải rồi bấm thẻ để ghim lên island thu gọn bên đó (bấm lại để bỏ), chip "123" / chấm đổi kiểu số hay biểu tượng, con mắt bật / tắt thẻ trong tab Widget. Dưới là các tuỳ chọn: 3 thành phố giờ thế giới, số cốc nước, ping tới đâu (gõ địa chỉ riêng), báo ping cao.
   - Trang Điện thoại: bật / tắt điều khiển bằng điện thoại, Qua internet, hỏi trước khi nhận file.
   - Kích thước: 100 / 115 / 130 / 150 % (mặc định 115 %, `UiScale`). Nhân thẳng vào tỉ lệ DPI của canvas nên mọi thứ (chữ, bảng, viên thuốc) to lên, đổi là áp dụng ngay. Ở chế độ taskbar, tỉ lệ bị giới hạn để viên thuốc vẫn nằm gọn trong taskbar (taskbar 48 px thì tối đa khoảng 123 %).
   - Notch gọn khi nghỉ (`Minimal`): lúc nghỉ viên thuốc chỉ rộng 72 px với đôi mắt, không có đồng hồ.
   - Ngôn ngữ: English / Tiếng Việt.
   - Vị trí: mép trên / taskbar (có animation chuyển như nút ở tab Điều khiển nhanh). Trái / Giữa / Phải đặt độ lệch bằng −¼, 0, +¼ bề ngang màn hình, island trượt tới bằng lò xo `nudge`. "Khoá vị trí" (`DragLock`) chặn kéo ngang, vẫn kéo xuống để mở được.
   - Công tắc: hiện thông báo, khởi động cùng Windows, hiện khi chụp / quay màn hình.
   - Bố cục (từ v0.16.0): mỗi trang là các thẻ bo góc (`card`, nền trắng 6 %, vạch mảnh giữa các dòng), dòng cao 24 px, nhãn bên trái, nút bên phải. Dòng nhiều lựa chọn là `pick_row`: hiện lựa chọn đang dùng và mũi tên, bấm thì mở danh sách thả xuống (`Setting::Menu(id)`, `App::menu`, vẽ sau cùng bằng `draw_menu` để nằm đè lên các dòng dưới; không đủ chỗ thì mở lên trên hoặc dồn sát đáy). Bấm ra ngoài danh sách (`Setting::MenuClose`), chọn một mục, đổi trang hay đổi tab đều đóng nó. `ISLAND_OPEN=8,<trang>,<id+1>` mở sẵn một danh sách để chụp.
   - Trang chia bốn: **Chung** (ngôn ngữ, mở bảng bằng bấm hay rê chuột, mép trên / taskbar, đặt ở trái / giữa / phải, công tắc, phiên bản) **Giao diện** (chủ đề, kiểu dáng, kích thước, thu gọn khi nghỉ, mắt, màu mắt, tính cách, thanh tab) và **Màn hình** (quay video: vùng, fps, tiếng máy / mic; dòng phím tắt Copy chữ; ghi chú "chữ sẽ mất dấu" chỉ hiện khi thiếu Tesseract) và **Nút** (`keys.rs`):
     - Phím tắt Hỏi nhanh / Copy chữ: bấm vào thì mig lấy bàn phím (như ô Hỏi), gỡ cả hai phím tắt cho tới khi xong, đọc `WM_KEYDOWN` / `WM_SYSKEYDOWN` cùng trạng thái Ctrl / Alt / Shift / Win (`keys::from_press`: phải có Ctrl, Alt hoặc Win, trừ phím F). Esc huỷ, Backspace / Delete tắt. Tổ hợp mới được `RegisterHotKey` thử ngay; trùng phím kia hoặc app khác giữ thì báo đỏ 3 giây, giữ phím cũ. Mất focus là huỷ. Lưu `HotkeyAsk` / `HotkeyText` dạng `mods,vk` (vk 0 = tắt).
     - Bấm vào island khi thu gọn: bấm trái / giữa / phải (`WM_LBUTTONUP` / `WM_MBUTTONUP` / `WM_RBUTTONUP`) mỗi cái chọn một việc trong `keys::ACTIONS` (mở bảng, phát / dừng, bài tiếp, Hỏi nhanh, Copy chữ, chụp màn hình, tắt mic, không làm gì). Chọn trong danh sách thả xuống (`Setting::GestureSet`). Lưu `IslandClick` / `IslandMiddle` / `IslandRight`. Luôn có ít nhất một cú mở bảng: danh sách làm mờ việc làm mất cú cuối cùng và `keys::set_action` từ chối nó, file cài đặt không có cú nào thì bấm trái trở lại Mở bảng. Lúc chờ phím tắt, vòng lặp không thu lại bàn phím dù đang ở tab Cài đặt. Các cú bấm đặc biệt (dừng quay, tắt chuông báo thức, nút nhạc, tắt mic khi gọi) vẫn được ưu tiên.
     - Nút ở tab Điều khiển: hàng chip như Thanh tab (bấm ẩn / hiện, kéo đổi chỗ, `chip_drag` dùng chung), nút Mặc định.
   - Chủ đề (`Theme`, 6 bảng màu trong `theme.rs`): canvas thay đúng các màu gốc (đen → nền, trắng → chữ, `CARD_BG` → thẻ, xanh `GREEN` → màu nhấn) ngay lúc vẽ, nên mọi trang theo chủ đề mà không phải sửa từng lệnh vẽ. Màu lệch một đơn vị (`draw::SHADOW`, mã QR) không bị đổi. Khi island hoà vào taskbar tối thì chỉ màu nhấn đổi (`set_neutral`).
   - Kiểu dáng (`Skin`, chỉ ở mép trên): Notch, Đảo nổi (bo tròn, cách mép 7 px), Thẻ (góc 8 px, không loe), Viền sáng (notch + viền màu nhấn vẽ 3 lớp).
   - Kiểu mắt (nhộng, tròn, vuông, mèo, tắt), 5 màu mắt và dòng Tính cách đặt cùng lúc ba tốc độ (chớp, hay chớp, nhìn theo chuột): Điềm tĩnh = cả ba mức 0, Bình thường = 1, Lanh lợi = 2 (`Setting::EyeMood`); ba mức khác nhau (file cài đặt cũ) thì hiện "Tuỳ chỉnh"; chủ đề Sáng tô đậm màu mắt (`theme::eye_color`).
   - Phiên bản: số bản đang chạy, hoặc nút xanh "Cập nhật lên vX" khi `update.rs` thấy bản mới: bấm là tự tải và cài (xem `update.rs`).
   - Trang này và menu khay cùng gọi `apply_setting`, nên đổi ở đâu cũng giống nhau. Chọn màn hình vẫn ở menu khay.

## 3. Menu khay hệ thống

- **Bấm trái:** ẩn/hiện island.
- **Bấm phải:** mở menu gồm
  - Ẩn island
  - Cài đặt… (mở bảng ở trang Cài đặt, để luôn vào được kể cả khi cú bấm đã đổi việc)
  - Hiện thông báo
  - Đặt island trong taskbar
  - Hiện trong ảnh chụp và quay màn hình
  - Khởi động cùng Windows
  - Màn hình (chỉ hiện khi có nhiều màn hình): chọn island nằm trên màn hình nào
  - Mắt: kiểu (viên nhộng, tròn, vuông, tắt) và màu
  - Ngôn ngữ (English / Tiếng Việt)
  - Thoát

Hầu hết các mục này cũng có trong trang **Cài đặt** (nút bánh răng trong island), kèm thêm kích thước, vị trí Trái / Giữa / Phải, khoá vị trí và notch gọn. Riêng chọn màn hình chỉ có ở menu khay.

Cài đặt lưu ở file `%APPDATA%\mig\settings.ini` (dòng `Tên=giá trị`, `reg.rs`; biến môi trường `ISLAND_SETTINGS` trỏ sang file khác để thử). Lần chạy đầu không có file thì chép mọi giá trị trong `HKCU\Software\RustDynamicIsland` của bản cũ sang; chỉ khi file thật sự chưa có, đọc lỗi (bị khoá…) thì không bao giờ ghi đè. File đọc kiểu lossy UTF-8, bỏ BOM. Bộ cài không chứa cài đặt nào của máy build, người mới cài nhận giá trị mặc định. Mục khởi động cùng Windows tên `mig` trong khoá Run; lần chạy đầu sau khi đổi tên, app chuyển mục cũ `Dynamic Island` sang tên mới.

## 4. Quyền riêng tư và mạng

| Tính năng | Gửi gì | Tới đâu |
|---|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài | lrclib.net |
| Đổi tiền (Hỏi nhanh) | Mã tiền tệ gốc, không gửi số tiền; tỷ giá giữ 6 giờ | open.er-api.com |
| Tìm kiếm (Hỏi nhanh) | Câu hỏi bạn gõ, chỉ khi bấm Enter và không trả lời được tại chỗ | Google, mở trong trình duyệt |
| Thời tiết | Toạ độ từ định vị Windows (làm tròn 4 chữ số); khi tắt định vị: địa chỉ IP, toạ độ thành phố | open-meteo.com, nominatim.openstreetmap.org (tên phường / quận); ip-api.com khi tắt định vị |
| Remote điện thoại | Không gửi ra Internet | Chỉ trong mạng nội bộ |
| Kiểm tra bản mới | Không gửi gì về bạn; lúc mở app và mỗi 12 giờ | api.github.com |
| Dịch (Hỏi nhanh) | Chữ cần dịch, chỉ khi bạn gõ "dịch …" rồi Enter | translate.googleapis.com |

Về remote điện thoại:
- Server mặc định tắt. Mã khoá ngẫu nhiên (96 bit) tạo một lần và giữ trong file cài đặt; thiếu hoặc sai mã thì bị từ chối (lỗi 403). Bấm "Mã mới" để thay mã, mọi điện thoại đã ghép phải quét lại.
- Bấm "Tắt" là server dừng và lần sau không tự bật. Đang bật mà thoát app thì lần mở sau tự bật lại.
- Kết nối là HTTP thường trong mạng nhà (không mã hoá); đừng bật remote ở Wi-Fi công cộng.
- Lần đầu bật, Windows Firewall sẽ hỏi: chỉ cho phép mạng **Private**.

Chữ đã ghim trong clipboard được lưu trong file cài đặt trên máy (`%APPDATA%\mig\settings.ini`). Clipboard và kệ file không bao giờ rời khỏi máy, trừ khi bạn tự tải file về điện thoại.

## 5. Giới hạn đã biết

- **Nhận diện game** dựa vào cửa sổ toàn màn hình, danh sách game của Windows và thư viện Steam. Game dạng cửa sổ: mặc định island vẫn hiện ("Hiện khi game ở dạng cửa sổ", `FsWindowed`); tắt thì game có trong hai danh sách đó ẩn island cả khi chạy cửa sổ.
- **Độ sáng** chỉ chỉnh được màn rời có DDC/CI. Màn laptop chưa hỗ trợ.
- **Lời bài hát** chỉ có khi LRCLIB có bản đồng bộ theo thời gian.
- **Chưa ký số:** file cài chưa được ký nên Windows SmartScreen sẽ cảnh báo lần đầu.

## 6. Kiến trúc

```
              ┌───────────── luồng giao diện (main.rs) ─────────────┐
 sys.rs  ───▶ │ vòng lặp khung hình: DwmFlush khi động (mọi nhịp, kể │
 audio.rs ──▶ │ cả sóng), 60 ms khi nghỉ → lò xo → panel.rs vẽ →    │ ──▶ UpdateLayeredWindow
 notify.rs ─▶ │ tiny-skia canvas → DIB BGRA; eyes.rs vẽ đôi mắt       │
 lyrics.rs ─▶ │ chuột: hit-rect ghi lại lúc vẽ                       │
 weather.rs ▶ │ ask.rs (Hỏi nhanh), remind.rs (báo thức, nhắc việc)  │
 taskbar.rs ▶ └──────────────────────────────────────────────────────┘
 controls.rs (DDC), bt.rs (SetupAPI), monitors.rs (chọn màn hình), update.rs (GitHub),
 remote.rs (TCP + WebSocket), shelf.rs (OLE drag-drop)
```

- **Cửa sổ:** Win32 layered window (`WS_EX_LAYERED | TOPMOST | TOOLWINDOW | NOACTIVATE`). Alpha theo từng pixel, vùng trong suốt click xuyên qua được. Canvas lớn cố định, nhưng mỗi lần `present()` cửa sổ được cắt vừa khít phần có vẽ (`App::crop`, tính ngay trong vòng đổi RGBA → BGRA), để công cụ chụp màn hình như ShareX bắt đúng khung island. Vì vậy gốc canvas trên màn hình là `App::origin()`, không phải `GetWindowRect`; toạ độ chuột trong `WM_MOUSEMOVE` phải cộng `crop`.
- **Vẽ:** bằng CPU với `tiny-skia`. Chữ dùng `ab_glyph` với font Segoe UI; icon lấy từ font Segoe Fluent Icons của Windows.
- **Animation:** lò xo (độ cứng 380, giảm chấn 30), chia bước cố định 1/480 s. Nội dung cũ mờ đi rồi nội dung mới hiện lên.
- **Nhịp khung hình (`vsync.rs`):** `vsync::period()` lấy chu kỳ làm mới từ `DwmGetCompositionTimingInfo` (`qpcRefreshPeriod`, hỏi lại mỗi 2 s, ghi `vsync: … ms` vào log khi đổi). `Clock::next(Wait)` trả (`dt`, `adt`): sau `DwmFlush` bước = số nhịp làm tròn × chu kỳ (phần lệch dồn vào `debt`, kẹp ±1 chu kỳ), nên luồng thức trễ / sớm không làm run chuyển động; sau lúc nghỉ (`Wait::Idle`) bước đầu chỉ một chu kỳ (hết nhảy cóc khung đầu); sau `Wait::Timer` (sóng nhạc lúc tiết kiệm pin) `dt` thật cho mắt / chất lỏng, `adt` ≤ 1 chu kỳ cho lò xo và độ mờ. `Clock::at` là thời điểm khung đang vẽ, dùng cho đổi tab (`tab_at`) và cuộn lời (`lyr_at`). Mức nhịp: `Shape` / `Soft` mọi nhịp (tiết kiệm pin: ≥ 15,5 ms), `Bars` (sóng, chất lỏng, mắt) cũng mọi nhịp (tiết kiệm pin: 50 ms hẹn giờ); không có số Hz nào cố định, tất cả theo `period()` của máy. Cuộn mượt: `vsync::glide` (hằng số thời gian 60 ms) cho tấm xem trước (`peek_shown` theo `peek_scroll`) và cửa sổ Cài đặt (`Win::shown` theo `scroll`).
- **Luồng nền:**
  - nhạc (GSMTC), pin, mic/camera;
  - âm lượng (Core Audio, 20 Hz);
  - thông báo (UserNotificationListener);
  - lời bài hát, thời tiết (WinHTTP + serde_json);
  - độ sáng (DDC/CI);
  - pin Bluetooth (SetupAPI, mỗi phút một lần);
  - vị trí nút taskbar (UI Automation, quét lại khi có hoạt động mới);
  - kiểm tra bản mới (GitHub, lúc mở app và mỗi 12 giờ);
  - server remote: `std::net` + `tungstenite`, QR bằng `qrcodegen`.
- **Tự mở lại (`guard.rs`):** `mig.exe` không có tham số chỉ là tiến trình trông chừng: nó chạy `mig.exe --island` làm tiến trình con trong một Job object (`KILL_ON_JOB_CLOSE`, tắt cái trông chừng là island tắt theo) và chờ. Island thoát với mã 0 (Thoát ở menu khay, hoặc đã có một island khác) thì cái trông chừng thoát theo; mã khác thì sau 1 giây chạy lại, quá 3 lần trong 60 giây thì thôi. Panic được ghi vào `%APPDATA%\mig\crash.log` (giữ khoảng 64 KB gần nhất) rồi thoát ngay với mã 3, không đi qua Windows Error Reporting. Công tắc Cài đặt → Chung "Tự mở lại khi bị lỗi" (`AutoRestart`, mặc định bật) tắt hẳn tiến trình trông chừng: island chạy ngay trong `mig.exe`. Đổi công tắc thì `guard::restart` chạy một mig mới với `--after <pid>` (cờ `CREATE_BREAKAWAY_FROM_JOB`, job cho phép `BREAKAWAY_OK`, nên nó sống sót khi tiến trình trông chừng cũ tắt), island cũ thoát mã 0, mig mới chờ nó đi hẳn (`wait_for_previous`, tối đa 10 giây) rồi mới chạy. Biến debug `ISLAND_FLIP=1` đổi công tắc sau 3 giây để thử đường này.
- **Tiết kiệm pin (`sys::power_saving`, xem lại mỗi 2 giây):** khi chạy pin (`ACLineStatus` 0) hoặc bật Battery saver (`SystemStatusFlag` 1), vòng lặp khung hình gọi thêm `DwmFlush` cho tới khi đủ ~15,5 ms (vẫn khớp vsync, ~60 fps trên màn 120–180 Hz), sóng nhạc 20 fps thay vì 30, lúc nghỉ thức dậy mỗi 120 ms thay vì 60.
- **Giao tiếp giữa các luồng:** các luồng gửi sự kiện qua kênh, rồi `PostMessage` đánh thức luồng giao diện.

| File | Nội dung |
|---|---|
| `src/main.rs` | Cửa sổ, vòng lặp, trạng thái, chuột, animation |
| `src/panel.rs` | Vẽ thanh tab (nhóm, ẩn / sắp xếp), các trang, các trang cài đặt, Hỏi nhanh, Nhắc việc, viên thuốc cuộc gọi |
| `src/panel/setwin.rs` | Vẽ cửa sổ cài đặt: thanh bên, tiêu đề, trang Widget (thư viện thẻ), trang Điện thoại |
| `src/setwin.rs` | Bảng cài đặt: cửa sổ popup không viền, `WS_EX_LAYERED` (`UpdateLayeredWindow`, alpha từng điểm ảnh), đặt cạnh island (trên island khi island ở thấp, dưới khi ở mép trên) trên màn hình của island. Mở thì phình ra từ hình island (`anchor`, `open_k` 0 → 1 dịu theo hằng số 75 ms, khung lerp từ hình island tới cả bảng, bo góc `RADIUS` 26, nội dung hiện dần từ màu đen); đóng thì thu ngược lại rồi mới huỷ. Khi mở hẳn chỉ cắt 4 góc bằng mặt nạ tính một lần |
| `src/settings_app.rs` | Mở / đóng / vẽ bảng cài đặt, chuyển chuột và phím của nó cho các hàm của island. Đóng khi: Esc, bấm ra ngoài (`WM_ACTIVATE` sang cửa sổ của tiến trình khác; hộp thoại của mig thì không), `WM_CLOSE` |
| `src/draw.rs` | Canvas: hình, chữ, icon, đổi màu theo chủ đề |
| `src/theme.rs` | Chủ đề màu và kiểu dáng island |
| `src/i18n.rs` | Chữ EN / VI, ngày tháng |
| `src/pins.rs` | App ghim ở trang Chính rộng, đọc icon app |
| `src/camera.rs` | Gương camera: đọc camera đầu tiên bằng Media Foundation khi trang Gương mở |
| `src/quick.rs` | Wi-Fi / Bluetooth bật tắt, chế độ nguồn Windows |
| `src/keys.rs` | Phím tắt đổi được, việc của từng cú bấm vào island, thứ tự / ẩn nút tab Điều khiển |
| `src/sys.rs` | Giờ, pin, nhạc, mic/camera |
| `src/vcam.rs` | Camera ảo "mig Camera" (Windows 11): công tắc trên trang Gương (`VirtualCam`), `--vcam-install` / `--vcam-remove` chạy bằng quyền admin (chép `mig_vcam.dll` vào `Program Files\mig\vcam`, COM class ở HKLM, `MFCreateVirtualCamera` System + AllUsers), ghi khung vào shared memory, giữ camera bật khi app đang dùng |
| `vcam/` | Crate DLL `mig_vcam.dll`: media source (`IMFActivate`, `IMFMediaSourceEx`, `IMFMediaStream2`, `IKsControl`) mà Frame Server nạp; NV12 1280×720 30 hình/giây; `proto.rs` (dùng chung với mig) là khối shared memory `Global\mig.vcam.1` có seqlock, đổi RGBA → NV12, khung chờ |
| `src/camera_bg.rs` | Nền của Gương camera: `Bg::apply` trên luồng camera (tìm mặt, `person_mask`, `blurred` hoặc ảnh phủ kín khung); chế độ `MirrorBg`, ảnh `MirrorBgFile` trong file cài đặt |
| `src/admin.rs` | Chạy bằng quyền admin: `hand_over()` lúc khởi động (bản thường chạy tác vụ "mig (admin)" hoặc hỏi UAC rồi thoát), `setup_if_asked()` (bản admin với `--admin-setup` tạo tác vụ từ XML), `turn_on` / `turn_off` từ công tắc trong Cài đặt |
| `src/audio.rs` | Âm lượng, loa, mic |
| `src/notify.rs` | Thông báo Windows |
| `src/weather.rs` | Thời tiết Open-Meteo, định vị Windows + Nominatim |
| `src/net.rs` | HTTP GET và tải file (`download`, có tiến độ) qua WinHTTP |
| `src/clip.rs` | Đọc / ghi clipboard; `dib_rgba` lấy cả ảnh trong clipboard để đổi định dạng. Từ v0.16.3: `read()` mở clipboard một lần và lấy theo thứ tự file (CF_HDROP → `Item::files`, đường dẫn mỗi dòng một cái trong `text`), chữ kèm bản có định dạng (`rich`: "HTML Format", "Rich Text Format", mỗi cái tối đa 8 MB; chỉ có HTML thì `html_text` lấy chữ), rồi ảnh; bỏ qua khi có `ExcludeClipboardContentFromMonitorProcessing` hoặc `CanIncludeInClipboardHistory` = 0. `write_item()` trả lại đủ các định dạng (file: DROPFILES + "Preferred DropEffect" = copy). Ghim file lưu với dấu U+001F đầu chuỗi |
| `src/shell_peek.rs` | (module `peek::shell`) Hỏi Windows Shell trên luồng của peek (COM STA): `thumbnail` = `IShellItemImageFactory::GetImage(SIIGBF_THUMBNAILONLY)` (PDF, video, Office…), `list` = duyệt file nén như thư mục (`BHID_EnumItems`, tên `SIGDN_PARENTRELATIVEPARSING`, cỡ `PKEY_Size`), `read` = tìm từng cấp rồi đọc `BHID_Stream`, không được thì `IFileOperation::CopyItem` ra thư mục tạm (`FOF_NO_UI`). Đường dẫn phải dùng `\`, không dùng `/` |
| `src/convert.rs` | Đổi định dạng ảnh và video / nhạc. Ảnh sang PDF: mỗi ảnh nén JPEG rồi đặt vào một trang (PDF 1.4 tự viết, ảnh `DCTDecode`, trang vừa khổ A4 theo chiều ảnh); sang TXT: `ocr::image_text`. Video / nhạc: `Windows.Media.Transcoding.MediaTranscoder` với hồ sơ MP4 (kích thước video giữ tỉ lệ, cạnh ngắn tối đa 1080 / 720 / 480), MP3, M4A; file đích tạo bằng `CreateFileAsync(GenerateUniqueName)`, lỗi thì xoá. Test tay: `MIG_CONV_DIR=… cargo test real_files -- --ignored`. Ảnh: đọc bằng Windows Imaging (xoay theo EXIF, màu sRGB), ghi PNG / JPG bằng Windows, WEBP bằng libwebp (crate `webp`); kích thước Gốc / 50% / 1920 / 1280, chất lượng 92 / 80 / 62; không ghi đè. Bảng chọn là `panel::conv_sheet`, mở từ nút Đổi trên kệ, Lưu ở Clipboard, khi thả toàn ảnh vào island (`shelf::take_dropped`), hoặc từ Explorer: `mig.exe --convert <file>` tìm cửa sổ island (`FindWindowW`, chưa có thì chạy mig rồi chờ tối đa 8 giây) và gửi đường dẫn bằng `WM_COPYDATA`; nhiều file gộp vào một bảng. Mục chuột phải nằm ở `HKCU\Software\Classes\SystemFileAssociations\{image,.webp,.heic,.heif,.avif}\shell\mig.convert` (`reg::register_convert_menu`, ghi lại lúc mở app và khi đổi ngôn ngữ; bản build trong `target\` không ghi; bộ cài xoá khi gỡ) |
| `src/peek.rs` | Xem trước: `clip()` dựng ngay từ mục clipboard; `file()` đọc trên luồng riêng rồi gửi `Peek` qua channel (`App::peek_rx`, nhận trong tick). Ảnh qua `convert::load_rgba` (tối đa 720 px), ZIP tự đọc central directory (cả ZIP64; tên UTF-8 khi có cờ hoặc khi là UTF-8 hợp lệ, không thì bảng mã ANSI), RAR5 tự đọc header (tên UTF-8; header mã hoá thì báo có mật khẩu), các loại nén khác qua `System32\tar.exe -tvf` (tar.exe in tên theo bảng mã ANSI nên tên Unicode có thể vỡ). `files()` bỏ `./`, dựng lại thư mục bị thiếu và sắp thư mục trước. Chữ: UTF-8 / UTF-16 LE / ANSI, tối đa 30.000 ký tự. Tấm vẽ ở `panel::peek_sheet` (chữ xuống dòng một lần mỗi bề rộng bằng `wrap_all`, cuộn bằng bánh xe trong `on_wheel`, `peek_max` do panel đo); Copy / Mở file là `Hit::PeekAct`. Từ v0.16.3: `Body::Color` (mã màu, `panel::color_of`), `Body::Text.code` (tô màu bằng `panel::code_tokens`, dòng xuống hàng được đánh dấu U+0001 trong `wrap_all` để tô theo cả dòng gốc), `Peek.link` (`link_of`: link / mail / số điện thoại → `Hit::PeekLink`), `Peek.path` (file mà Mở file mở). Bấm một dòng của `Body::Files` (`Hit::PeekEntry`) mở file đó: trên đĩa qua `peek::file`, trong file nén qua `peek::entry` (`zip_take` tự giải nén bằng `miniz_oxide`, không thì `shell::read`, cuối cùng `tar.exe -xOf`; ra `%TEMP%\mig-peek`, tối đa 256 MB); sheet cũ vào `App::peek_stack`, `Hit::PeekBack` quay lại. Ảnh: `peek_zoom` 1–8 và `peek_pan` (điểm ảnh ở giữa), panel báo vị trí qua `peek_geom`; cuộn để phóng quanh con trỏ (`peek_zoom_at`), kéo `Hit::PeekImage` để di chuyển, bấm để phóng 2,5× / về vừa |
| `src/shelf.rs` | Kệ file: kho lâu dài (lưu danh sách, chép file vào Documents\mig, loại, đã mở / để lâu, nhắc), kéo thả vào / ra; kéo mục clipboard ra (`drag_clipboard`, dùng `OleGetClipboard`) |
| `src/controls.rs` | Độ sáng, chế độ tối, chụp màn hình |
| `src/lyrics.rs` | Lời bài hát theo thời gian (LRCLIB); hiệu ứng cuộn dòng nằm ở `main.rs` (`lyric_lines`, `LYRIC_ROLL` 0,45 s, ease-out) và `panel.rs` (`LyricView`) |
| `src/record.rs` | Quay màn hình: hình (Graphics Capture), tiếng máy + mic (WASAPI), nén MP4 (Media Foundation) |
| `src/select.rs` | Lớp phủ kéo chọn vùng, dùng chung cho quay vùng và Copy chữ |
| `src/ocr.rs` | Copy chữ: chụp vùng, làm rõ ảnh, đọc bằng Tesseract (tiếng Việt có dấu) hoặc Windows.Media.Ocr. Từ v0.16.3: `start_image(w, h, rgba)` đọc một ảnh đã copy (phóng 2×, nền trắng) trên luồng riêng, kết quả về `Event::TextFound` |
| `third_party/tesseract/` | Không nằm trong git. Bản chạy của Tesseract 5.4 (từ bộ cài UB Mannheim, chỉ giữ `tesseract.exe` và các DLL nó cần, xem bằng `ldd`; `libtesseract-5.dll` và `tesseract.exe` đã cắt phần debug DWARF bằng `node installer/pestrip.js <vào> <ra>`: 101 MB → 3,3 MB, thư mục 128 MB → 33 MB) + `tessdata/vie.traineddata` (tessdata_best). Bộ cài chép cả thư mục vào `{app}\tesseract`; bản build bằng cargo cũng tìm thấy nó ở đây |
| `src/remote.rs` | Server cho điện thoại: WebSocket điều khiển, `/files` và `/f/<id>` (tải file trên kệ), `POST /up?n=<tên>` (nhận file), `/ask`, `/text`, `/ping`, `/mig.apk`; trả lời UDP tìm máy; hàng đợi đẩy file sang điện thoại. Từ v0.16.3: vòng đời một trang điện thoại là `session(&mut dyn Link)`, dùng chung cho WebSocket trên Wi-Fi (`Lan`, tungstenite) và qua relay (`relay::Link`); trang gửi `{"t":"clipsub"}` thì nhận `{"t":"clip","s":…}` mỗi khi clipboard máy đổi (`clip_changed`, gọi trong `App::on_clipboard`, chỉ chữ), `"ping"` → `"pong"`. Gửi file theo mảnh: `POST /up?u=<id>&o=<vị trí>&z=<tổng>&n=&t=` (hàm `piece`, file tạm `.part` trong Downloads\mig, `GET /up?u=<id>` hỏi đã nhận tới đâu, trả `{"o":…,"ok":…}`; 409 khi vị trí lệch). `Info.url` là địa chỉ trong QR (relay khi bật, không thì Wi-Fi), `Info.lan` là ip:port; `refresh()` dựng lại QR. Trả lời HTTP ghi một lần (đầu + thân) để khỏi trễ vì Nagle; 403 đọc hết request trước khi trả để khỏi bị reset |
| `src/remote_page.html` | Trang remote (nhúng bằng `include_str!`; `{{LANG}}`, `{{APK}}` điền lúc phục vụ). Trong app có thêm `window.MigApp` (nút Quét lại, `copy(text)`). Từ v0.16.3: mọi địa chỉ đi qua `U(path)` với tiền tố `B` (rỗng trên Wi-Fi, `/r/<room>` qua relay; `wss` khi trang là https); WebSocket tự nối lại chờ tăng dần tới 10 giây, "ping" mỗi 15 giây, 40 giây không nghe gì thì đóng để nối lại; di chuột gộp lại gửi mỗi 8 ms (Wi-Fi) / 25 ms (internet) và bỏ khi hàng đợi gửi còn đầy; gửi file từng mảnh 16 MB / 4 MB, thử lại tối đa 12 lần rồi hỏi máy đã nhận tới đâu; thẻ "Clipboard máy tính" |
| `src/relay.rs` | Điện thoại qua internet: giữ một WebSocket (WinHTTP, TLS và proxy của Windows) tới relay của người dùng ở `<RelayUrl>/h/<room>?s=<secret>` (`RelayRoom`, `RelaySecret` ngẫu nhiên lưu trong settings; `RelayOn`). Khung `[loại u8][id u32 BE][dữ liệu]`: `OPEN` (đầu HTTP thô) → nối 127.0.0.1:<port> của server điện thoại và gửi trả từng khung 64 KB, tối đa 16 khung chưa được `ACK` (mạng chậm không làm đầy bộ nhớ relay); `WSOPEN` → `remote::session` với `Link` đọc từ channel; `CLOSE` hai chiều. "ping" mỗi 20 giây, chờ nhận tối đa 60 giây, rớt thì nối lại chờ 2 → 30 giây. `phone_url()` = `<RelayUrl>/r/<room>/?k=<key>&l=<ip:port>`. Bật / tắt / dán địa chỉ: chip trong tab Điện thoại (`Hit::PhoneRelay` → `App::toggle_relay`, lần đầu lấy địa chỉ từ clipboard). Test thật: `relay_end_to_end` (ignored, cần `npx wrangler dev --port 8787` trong `relay/`) |
| `relay/` | Cloudflare Worker (`src/index.js`, `wrangler.toml`) người dùng tự deploy (`npx wrangler login`, `npx wrangler deploy`). Một Durable Object mỗi room (SQLite, có trong gói miễn phí), WebSocket hibernation, tự trả "pong" cho "ping" mà không đánh thức. Secret đầu tiên nối vào là chủ room. Request của điện thoại thành khung `OPEN` / `DATA`, câu trả lời stream lại (`FixedLengthStream` khi có Content-Length; thiếu byte thì huỷ chứ không đóng như đủ); máy offline thì trang 503 tự tải lại sau 5 giây |
| `android/` | App Android. Build: `android\gradlew.bat assembleRelease` (JDK 17, Android SDK 35). Khoá ký nằm ngoài repo: `MIG_KEYSTORE` / `MIG_KEYSTORE_PASSWORD` trong `~\.gradle\gradle.properties`; thiếu thì ký bằng khoá debug. Bộ cài lấy `app-release.apk` thành `mig.apk` nếu có |
| `src/input.rs` | Giả lập chuột / phím (SendInput) |
| `src/bt.rs` | Pin thiết bị Bluetooth |
| `src/monitors.rs` | Chọn màn hình cho island |
| `src/taskbar.rs` | Vị trí các nút trên taskbar (UI Automation) |
| `src/eyes.rs` | Đôi mắt: kiểu, màu, đường cong chớp, tâm trạng; biểu cảm `Mood::Wave` (^ ^ + bàn tay vẫy), `Wink`, `Love` (tim đập), `Eyes.t` là thời gian từ lúc bắt đầu biểu cảm |
| `panel.rs` `music_wide` / `lyric_column` | Tab Chính khi có nhạc: island mở rộng `MUSIC_WIDE` 500×200 (thay `SQUARE`; không có hàng chữ Chính / Thời tiết, bấm ô thời tiết là `Hit::Tab(T_WEATHER)`), cửa sổ rộng `WIN_W` 600. Trái: bìa, tên, sóng nhạc (`Ctx.accent`), giờ, thời tiết, thanh tiến trình, nút tua / trước / phát (tròn trắng) / sau. Phải: lời ba tầng (cũ 13 px mờ, đang hát 17 px tối đa 2 dòng, sau 13 px mờ), cuộn theo `LyricView.p`; dưới cùng chữ LRCLIB và âm lượng |
| `panel.rs` `preview_card` | Xem trước cài đặt: `preview_of` đổi ô đang rê (`Hit::Set`) thành `Setting` (dòng có danh sách → giá trị hiện tại theo id dòng), `preview_text` một câu giải thích, `preview_scene` vẽ cảnh nhỏ 104×60 (màn hình giả + notch mini, `mini_notch` / `mini_eyes` / `mini_cursor`, `eyes::draw_as` để vẽ kiểu / màu mắt chưa chọn). Thẻ 120 px nằm bên trái bảng ngang dòng đang rê (bên phải nếu island đặt bên trái), mờ dần theo `hv` |
| Taskbar trong suốt | `tb_card()` chỉ còn đúng với taskbar sáng không trong suốt; TranslucentTB (`tb_clear`) dùng nhánh đứng trên taskbar (`standing_path`, thân màu `CARD_BG`, không có dải màu taskbar `taskbar_band`, không có seam), `tb_standing()` đưa sóng lên mép trên. `WIN_H` 432 để bảng vuông + taskbar + sóng vừa cửa sổ. Debug `ISLAND_OPEN` đọc màu taskbar trước khi mở (lúc mở và hiện khi chụp thì không đọc) |
| Trang Cài đặt → Nhạc | `panel::music_page` (`Setting::Page(4)`; `text_tabs` thu khoảng cách còn 15 khi có 5 trang). Dòng: Sóng nhạc (menu id 14, chuyển từ Giao diện), Hiệu ứng nhạc (15, `MusicFx`), Màu (16, `FxColor`: 0 ảnh bìa, 1 chủ đề), công tắc `MusicOnly` (mặc định bật), Nền island (17, `Backdrop`) và nút Chọn ảnh… (`Setting::BackdropPick` → `pick_picture`, `IFileOpenDialog` trên luồng riêng, đường dẫn về qua channel `pick_rx`, lưu `BackdropFile`). `Ctx.music: MusicPrefs`. Thẻ xem trước vẽ hiệu ứng thật (`fx::draw`) và nền thật (`backdrop::get`) trên notch nhỏ |
| `src/fx.rs` | Hiệu ứng nhạc: 1 viền neon, 2 nhịp thở, 3 cột EQ, 4 cực quang, 5 lấp lánh, 6 nhịp tim, 7 đèn chạy. `Frame` (đường viền island, hộp, mép nhạc + hướng như sóng, màu, `t`, `level`, `beat`). `Meter`: độ to làm mượt + đoán nhịp (đỉnh > 1,35 × trung bình, cách nhau ≥ 0,28 s). Bật cùng điều kiện với sóng (`step_liquid` đặt `fx_on`, trả 1 → 30 fps). Vẽ sau sóng, trước nội dung. Màu: `music_accent` (bìa album hoặc `theme::map(BASE_ACCENT)`), cũng dùng cho sóng và `Ctx.accent`. `cargo test --release bench_cost -- --ignored --nocapture` đo giá từng hiệu ứng |
| `src/backdrop.rs` | Nền island: 1 màu ảnh bìa (`tint`), 2 ảnh bìa mờ (3 lần box blur), 3–7 cảnh vẽ bằng tiny-skia (hoàng hôn, núi đêm, biển chiều, rừng sương, cực quang; gradient, đồi = tổng sin, sao LCG), 8 ảnh của bạn (`convert::load_rgba`, lấy mẫu trung bình vùng, cắt cho vừa). Ảnh nhỏ 200×120 (ảnh của bạn 400×240), làm tối 10–40 %, cache theo khoá trong `thread_local`. `main.rs` ghi lại đường viền thân island (`body`) ở mọi nhánh vẽ rồi tô nền lên (`paint_backdrop`): hình đứng yên 2 khung thì cắt thành sprite (`Canvas::pixmap_sprite`) và chép tay (`Canvas::stamp`, 0,03–0,09 ms thay vì 0,5–2,2 ms). Có nền thì `theme::set_neutral` để chữ trắng |
| Chỉ nhạc từ app nghe nhạc | `sys::MUSIC_ONLY` + `sys::session()`: khi bật, phiên hiện tại của GSMTC chỉ được dùng nếu `SourceAppUserModelId` là app nhạc (`is_music_app`: không chứa chrome / msedge / firefox (id `308046B0AF4A39CB`) / opera / brave / vivaldi…, trừ web app có `_crx_`) và đang phát; không thì lấy app nhạc đang phát đầu tiên trong `GetSessions`, rồi app nhạc đầu tiên. `media`, `send_cmd`, `cover_for` đều dùng `session()` |
| Bấm lời để tua | `lyric_now` ghi `lyr_times` (giờ bắt đầu câu cũ / đang hát / tiếp theo); `LyricView.jump` khi có giờ; `lyric_column` thêm `Hit::LyricJump(-1/0/1)` (khi cuộn xong) có nền sáng khi rê; bấm → `MediaCmd::Seek` |
| Chỉ vẽ các hàng cần | `rows` / `rows_now`: mỗi khung chỉ `Canvas::clear_rows` và `present` các hàng điểm ảnh island chạm tới (mở: cả cửa sổ; taskbar: từ `y - 40`; mép trên: tới `y + h + 40`) gộp với hàng của khung trước (để xoá dấu cũ). `canvas.resize` thì đặt lại toàn bộ |
| Ẩn bài hát | `Hit::MusicHide(bool)`, `HideMusic` trong file cài đặt. Trong `tick`, khi ẩn thì `info.media = None` (viên thuốc, sóng, bảng rộng đều coi như không có nhạc); `music_masked` → `Ctx.music_hidden` để tab Chính hiện "Đang ẩn bài hát" + nút Hiện |
| `src/spectrum.rs` | Cao độ bài hát cho sóng nhạc: luồng riêng nghe âm thanh máy (loopback, dùng `record::Source`), FFT 1024 mẫu → 16 dải 50 Hz–9 kHz theo thang log, nghiêng +4,5 dB/quãng tám, mốc chuẩn tự hạ 3 dB/giây, khoảng 24 dB, lên nhanh xuống chậm. Chỉ chạy khi `want(true)` (sóng đang hiện); `audio::DEVICE_GEN` đổi thì mở lại. Debug: `ISLAND_SPECTRUM=1` + `ISLAND_LOG` ghi các dải |
| `src/wave.rs` | Viền chất lỏng khi phát nhạc: 72 lò xo dọc mép (`Liquid::step`, kéo về đích + kéo theo hàng xóm + giảm chấn, 4 bước con), đích = sóng theo cao độ (`spectrum::bands()`: 16 dải trầm→bổng nội suy trái→phải; chưa có dải thì theo độ to `audio::peak()`) + một giọt Gauss dưới con trỏ (trong 90 px), hai đầu cố định dưới góc bo; `accent()` lấy màu rực nhất của bìa album. `main.rs`: `step_liquid` (Cài đặt → Giao diện → Sóng nhạc: 0 Tắt / 1 Ít / 2 Vừa / 3 Nhiều, `LiquidLevel` trong file cài đặt, mặc định 2, bản cũ có `Liquid=0` thì thành Tắt; `wave::shape(level)` cho độ sâu, mật độ sóng nhỏ và giọt; bật khi nhạc phát, view Pill hoặc Square, mọi tab, cả taskbar; trả 1 = chỉ gợn → `Motion::Bars` 30 fps, 2 = chuột đang kéo giọt → `Motion::Shape`), `liquid_edge` (viên thuốc trong taskbar: mép trên hướng lên, còn lại mép dưới hướng xuống; đổi hướng thì `reset`), vẽ ánh màu + giọt + viền (`Canvas::polyline`) ngay sau thân island. Dải gợn: biên độ 3,4 + 7 × độ to, sóng mịn × sóng rộng + giọt nhọn (`sin^10`) trôi dọc |
| `src/ask.rs` | Hỏi nhanh: phép tính, đổi tiền, dịch (Google), tìm kiếm web |
| `src/remind.rs` | Báo thức, nhắc nghỉ mắt, việc cần làm |
| `src/update.rs` | Kiểm tra bản mới (GitHub releases) và tự cập nhật: `install()` tải `mig-Setup.exe` vào %TEMP% (`Event::Updating(%)` hiện trên island), chạy `/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS /FORCECLOSEAPPLICATIONS` rồi mig tự đóng; dòng `[Run]` có `Check: WizardSilent` trong setup.iss mở lại mig. Lỗi thì mở trang release |
| `build.rs` | Gắn `assets/mig.ico` vào exe bằng rc.exe |
| `src/tray.rs` | Icon khay + menu |
| `src/reg.rs` | Registry: cài đặt, khởi động cùng Windows, mic/camera |
| `src/events.rs` | Sự kiện giữa các luồng, log debug |
| `src/guard.rs` | Tiến trình trông chừng: chạy lại island khi bị lỗi, ghi crash.log |
| `installer/setup.iss` | Bộ cài Inno Setup |

## 7. Build và debug

```powershell
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss   # -> installer\Output\mig-Setup.exe
```

Biến môi trường để debug:

| Biến | Tác dụng |
|---|---|
| `ISLAND_DEMO=1` | Lần lượt hiện mọi loại hoạt động |
| `ISLAND_LOG=<file>` | Ghi log |
| `ISLAND_FRAMELOG=<file>` | Ghi thời gian từng khung hình khi animation |
| `ISLAND_SNAP=<file.png>` | Lưu ảnh những gì island đang hiện; có `{n}` trong tên thì lưu từng khung hình đánh số (xem chuyển động) |
| `ISLAND_PEEK=<file>[|<cuộn px>]` | Mở sẵn tấm xem trước cho file đó; `clip:<file>` thì xem như chữ đã copy, `clip:files:<a>;<b>` như file đã copy; `shelf:<a>;<b>` chỉ đưa file lên kệ. Dùng kèm `ISLAND_OPEN` và `ISLAND_SNAP` |
| `ISLAND_OPEN=<tab>[,<trang>][,<id+1>]` | Mở sẵn bảng ở tab đó lúc chạy (8,1 là Cài đặt → Giao diện; số thứ ba mở danh sách thả xuống của dòng có id đó, ví dụ 8,3,31 là Bấm vào island), dùng kèm `ISLAND_SNAP` |
| `ISLAND_LYRICS_DEMO=1` | Lời bài hát giả, đổi câu mỗi 2 giây (xem hiệu ứng cuộn dòng), câu thứ i có giờ giả 2·i giây để thử bấm lời để tua; không có nhạc đang phát thì giả một bài bìa tím |
| `ISLAND_DEMO_CURSOR=1` | Kèm `ISLAND_LYRICS_DEMO`: một con trỏ giả quét ngang để xem giọt chất lỏng (tốn gấp đôi CPU nên không bật sẵn) |
| `ISLAND_PROF=1` | Ghi vào `ISLAND_LOG` thời gian vẽ (`render`) và chép ra (`present`) trung bình mỗi 120 khung hình |
| `ISLAND_REC=<giây>[,x,y,w,h]` hoặc `ISLAND_REC=pick` | Quay màn hình ngay rồi tự dừng, hoặc mở khung chọn vùng |
| `ISLAND_OCR=x,y,w,h` | Đọc chữ ngay ở vùng đó (toạ độ màn hình), không cần kéo chọn |
| `ISLAND_OCR_DUMP=<file.bmp>` | Lưu ảnh đã làm rõ đưa vào OCR |
| `ISLAND_FLIP=1` | Đổi công tắc "Tự mở lại khi bị lỗi" sau 3 giây, như bấm trong Cài đặt (mig tự khởi động lại) |
| `ISLAND_CRASH=1` | Cố tình gây lỗi sau 3 giây, để thử crash.log và tự mở lại (dùng kèm `ISLAND_SETTINGS` để crash.log nằm chỗ khác) |
| `ISLAND_SW_SNAP=<file.png>`, `ISLAND_SW_SCROLL=<px>` | Lưu mỗi khung của cửa sổ cài đặt ra PNG (không chụp màn hình), cuộn sẵn trang; mở cửa sổ bằng `ISLAND_OPEN=8,<trang>` |
| `ISLAND_SHELF_DIR=<thư mục>` | Chép file thả vào kho vào thư mục này thay cho Documents\mig (để thử) |
| `ISLAND_SHELF_FILTER=<n>` | Mở Kệ file ở mục đó: 0 tất cả, 1–6 một loại, 7 chưa xem, 8 để lâu. Dùng kèm `ISLAND_OPEN=4` |
| `ISLAND_SHELF_NUDGE=new\|old` | Nhắc file chưa xem / để lâu sau 3 giây, bỏ qua giờ giấc và công tắc |
| `ISLAND_TOUR=1` | Mở bảng lần lượt từng tab (2 giây mỗi tab), vẽ lại mọi khung; kèm `ISLAND_PROF` thì ghi thời gian vẽ trung bình / tệ nhất của từng tab |
| `ISLAND_NO_FS=1` | Không ẩn khi có app toàn màn hình phía trước (để chụp khi đang mở video, game) |
| `ISLAND_NO_MOTION=1` | Làm như Windows đã tắt Hiệu ứng hoạt hình (island đổi trạng thái ngay, không chuyển động) |
| `ISLAND_CLIP_SCROLL=<từ>,<tới>` | Sau 4 giây cho danh sách Clipboard trượt từ dòng `<từ>` tới `<tới>` (Clipboard trống thì thêm 14 mục giả), dùng kèm `ISLAND_OPEN=3` và `ISLAND_SNAP` |
| `ISLAND_SETTINGS=<file>` | Dùng file cài đặt khác thay cho `%APPDATA%\mig\settings.ini` (để thử như máy mới cài) |

## 8. Lịch sử phiên bản

Chi tiết từng bản nằm trong [CHANGELOG.md](CHANGELOG.md).

- **v0.20.1**: viền AI chi tiết hơn (`camera_bg::refine`: guided filter dẫn theo ảnh xám đủ cỡ, bán kính ~1% chiều rộng, eps 0.004, rồi thu dải mềm 0.25..0.75; `box_mean` hai lượt trượt; ~7 ms; bỏ `soften` ở đường AI).
- **v0.20.2**: gợi ý tính năng (`tips.rs`: 5 gợi ý, mỗi cái một lần, cách nhau ≥ 24 h, sau 15 phút chạy, chỉ khi island rảnh và người dùng không rời máy; bấm mở `open_settings(page)`; tắt bằng `Setting::Tips`, reg `Tips`/`TipsSeen`/`TipLast`); `num_field` chừa đủ chỗ cho `edit_text` (hết cắt "23:…").
- **v0.20.3**: đếm ngược tắt máy trên pill (`PillOpts.shutdown`, chữ đỏ; `step_shutdown` hỏi huỷ lúc còn 60 s, `shutdown_ask`); lăn chuột trên ô số (`wheel_number`: num_row theo −/+ đã vẽ `panel::row_step`, ô khác theo chữ đang hiện `shown_number` ±5; gom nấc 120); `refine` thành fast guided filter (a, b ở nửa cỡ, ~3.3 ms); mô hình AI cách khung khi `Motion::busy() < 3%` (`ai_last`); thêm 3 gợi ý (`tips::TAB` mở tab island; reg `ShutdownUsed`).
- **v0.20.4**: cỡ bảng chung cho mọi tab (`Setting::PanelWide(bool)`, cùng reg `HomeWide`): rộng → mọi tab `HOME_WIDE`, gọn → `SQUARE` (trang Chính gọn đang phát nhạc vẫn `MUSIC_WIDE`); dòng "Cỡ bảng" ở Giao diện, menu id 22.
- **v0.21.0**: camera ảo "mig Camera" (`vcam.rs` + crate `vcam/`, workspace; `MFCreateVirtualCamera` Windows 11 22000+, DLL đăng ký HKLM qua `mig --vcam-install` chạy UAC; khung Gương sau `Bg::apply` vào shared memory `Global\mig.vcam.1` do DLL tạo (service mới được tạo Global), DLL ghi giờ app lấy khung để mig giữ camera bật (`camera::keep_on`), quá 1,5 s không có khung thì hiện khung chờ; gương bỏ qua chính "mig Camera" khi chọn camera; cạnh dài 640 khi bật; gỡ cài đặt gỡ luôn camera).
- **v0.21.1**: nhịp khung hình theo vsync (`vsync.rs`: `Clock` bước theo số nhịp làm mới, bước đầu sau lúc nghỉ = 1 chu kỳ; `Clock::at` cho `tab_at` / `lyr_at`); `Motion::Soft` hết giới hạn 60 fps, `Motion::Bars` lên mọi nhịp vsync (trước 33 ms hẹn giờ), không cố định Hz nào: theo `vsync::period()` của máy; cửa sổ Cài đặt lúc có chuyển động là `Soft`; cuộn mượt `vsync::glide` cho tấm xem trước và cửa sổ Cài đặt.
- **v0.21.2**: font map một lần cho cả tiến trình (`draw::font_file`: `CreateFileMappingW` + `MapViewOfFile` read-only, `FontRef<'static>`; mọi `Canvas` dùng chung, kể cả font dự phòng emoji ~13 MB), RAM riêng −2,3 MB (21,4 → 18,6 MB private working set, đo 3 lần, cửa sổ Cài đặt mở); `present` đổi BGRA theo u32 (SIMD) và ghi `fresh` khi có pixel đổi, `push` bỏ qua `UpdateLayeredWindow` khi không pixel nào đổi và vị trí / cỡ / độ mờ như cũ (`pushed`); khoá vẽ lại của mắt lượng tử 1/40 (≈ 1/16 px); `ISLAND_PROF` ghi thêm số khung mỗi loại `Motion` mỗi 10 s (`motion_log`).
- **v0.21.3**: phóng ảnh trượt (`peek_zoom_shown` / `peek_pan_shown` theo đích, trượt theo log tỉ lệ, hằng số 60 ms, giữ `peek_anchor` = con trỏ + điểm ảnh dưới nó; `step_peek_zoom`; bắt đầu kéo giữa chừng thì đích = đang hiện; đặt lại zoom thì bỏ anchor); Clipboard cuộn mượt (`clip_shown` f32 trượt tới `clip_scroll` qua `vsync::glide_to`, `clip_find.2` là f32, `Canvas::clip_v` trả lại các dải pixel ngoài danh sách, dòng bị cắt không nhận bấm; debug `ISLAND_CLIP_SCROLL=<từ>,<tới>` sau 4 s, thêm 14 mục giả nếu trống); viền sóng gộp các đoạn cùng độ mờ thành một nét (sóng 0,163 → 0,114 ms); `Canvas::image_wh` đọc ảnh tại chỗ (`PixmapRef::from_bytes`, hết chép bìa mỗi khung). Đo trong `render` lúc phát nhạc (180 Hz, có ảnh nền): thân 0,05, sóng 0,11, hiệu ứng 0,02, nội dung 0,13 ms; nội dung không cache được vì karaoke đổi mỗi khung.
- **v0.21.4–0.21.6**: tìm cài đặt trong cửa sổ Cài đặt (ô tìm, Ctrl+F; chỉ mục là chữ mỗi trang vẽ ra, bắt bằng `Canvas::record`; nhảy tới trang, cuộn tới dòng và làm nó sáng; trang Widget nạp dữ liệu khi đang tìm); ghim Âm lịch lên island (`widgets::pinnable`, ghim lưu theo thẻ `CARDS`).
- **v0.22.0**: Kệ file thành kho lâu dài (`shelf.tsv`, chép vào Documents\mig, chip lọc theo loại / chưa xem / để lâu, lưới cuộn mượt, bấm để mở, ✕ đưa file của mig vào Thùng rác, nút Ghi âm); nhắc file chưa mở sau 1 ngày và file để lâu 30 ngày (`shelf::nudge`, Cài đặt → Chung); debug `ISLAND_SHELF_DIR`, `ISLAND_SHELF_FILTER`, `ISLAND_SHELF_NUDGE`, `ISLAND_NO_FS`.
- **v0.22.1**: nền cửa sổ Cài đặt thành một lần tô đục (3 vầng sáng + chuyển sắc tốn ~20 ms mỗi khung); bóng bảng island 1 lớp (trước 3 / 5); debug `ISLAND_TOUR`, `ISLAND_PROF` theo từng tab.
- **v0.23.0**: Cài đặt mở ra từ island (`setwin.rs` thành popup layered gắn vào island, phình ra / thu lại theo hình island, đóng khi Esc hoặc bấm ra ngoài).
- **v0.23.1–0.23.2**: đóng Cài đặt thì island mở lại đúng tab cũ (`sw_back`), cùng lúc bảng Cài đặt thu vào island; cú bấm đóng không còn bị island coi là bấm ra ngoài (`was_down`).
- **v0.23.3**: kích thước island (`w`, `h`, `lift`) theo đường cong notch cubic-bezier(0.3, 1.25, 0.4, 1) 0,5 s: lò xo `SHAPE_K` 200 / `SHAPE_C` 22, `Spring::aim` đẩy đi ngay 7,5 × quãng còn lại khi đích đổi ≥ 6 px; đổi cạnh vẫn dùng lò xo cũ.
- **v0.24.0**: nội dung xếp ở đích (`lay_to` = `shape_for` kích thước đích) và chỉ hiện trong hình island hiện tại (`Canvas::save_outside` / `restore_outside`), nội dung đang rời đứng ở `lay_was`; `content_a` hiện dần ngay (4/s) không chờ hình gần đủ to. Bảng Cài đặt mở bằng lò xo `SHAPE_K` (`open_v`, `open_to`). `panel::pop`: ô thứ i trồi 8 px + hiện dần, trễ 30 ms mỗi ô (`pop_t` tính từ `pop_at` / `tab_at`). App ghim: phóng to theo `cx.mouse` (tới 1,3×, smoothstep trong 2,2 bước), bấm thì `hop` nảy 0,6 s (`HOP_SECS`) rồi bảng mới thu.
- **v0.25.14**: vùng hứng file (`shelf::make_catcher`, lớp cửa sổ `mig.dropzone`, `WS_EX_LAYERED` alpha 1 nên vẫn nhận `WindowFromPoint`, đăng ký `IDropTarget` gửi `WM_SHELF` về island). `App::step_drop_catch` mỗi khung hình: giữ nút chuột chính (`sys::primary_down`), bắt đầu bấm ngoài vùng và đã kéo > 8 px thì `shelf::catch_zone` đặt cửa sổ lên `island_screen()` nới `DROP_CATCH_PAD` = 90 px (cắt theo màn hình, `catch_rect`), giữ tới khi thả chuột. Kệ file: nút "Thêm file" (`Hit::ShelfPick`, `shelf_pick_rx`) và "Gửi điện thoại" (`Hit::ShelfToPhone`, dùng `send_rx` như menu khay); `Hit::ShelfPhone` luôn hiện, chưa có điện thoại thì đi qua `send_to_phone`. Test `drop_catch_zone_is_hit` (bị bỏ qua mặc định, mở cửa sổ thật).
- **v0.25.15**: trang Hiệu năng (`widgets::PERF_PAGE`, `Disk` qua PDH `\PhysicalDisk(_Total)\Disk Bytes/sec`, `Procs` đọc ToolHelp + `GetProcessTimes` theo app có cửa sổ, `end_app` gửi `WM_CLOSE` rồi `TerminateProcess` sau 3 s; `Hit::WEndApp` mang hash tên app). `usage.rs`: luồng 10 s đếm máy bật / đang dùng (rảnh > 5 phút không tính) / app phía trước theo `FileDescription`, lưu `%APPDATA%\mig\usage.json` 31 ngày, `report()` ghi file tổng kết; trang `USAGE_PAGE`. To-do có `pin` và `at` (`remind::next_remind`), báo bằng `Act::Info`. `discord.rs`: Rich Presence qua `\\.\pipe\discord-ipc-N` (app 1581619401818374228), bìa iTunes hoặc ảnh video YouTube, độ dài lấy từ kết quả tìm YouTube khi trình phát không báo, `details_url`/`state_url`/`large_url`, `status_display_type` 2. Kính mờ chụp ở luồng riêng (`frost`, ~15 ms mỗi lần). Mọi tab cùng chiều cao (`MUSIC_PANEL_H`, thẻ nhạc căn giữa). Quay màn hình: `record::GRACE` 1,5 s, luôn ghi ít nhất một khung, xoá file khi `Finalize` lỗi. Cài đặt: `Setting::SettingsBack`, trang Chung công tắc 2 cột, thẻ chủ đề có xem trước. `ISLAND_SNAP=-` chạy song song mà không lưu ảnh (đo hiệu năng).
- **v0.25.16**: giao diện Sáng: `panel::setwin::backdrop` tô `theme::palette().bg` (kính: alpha ít nhất 0,82) thay cho nền tối cố định; `paint_glass` phủ `theme::glass_tint()` (nền sáng của chủ đề, alpha 0,78) thay cho lớp tối khi chủ đề sáng và không ở chế độ taskbar trung tính. Kéo island sang ngang: `App::slide_to_offset` chỉ đổi `home` rồi `push()` (một `UpdateLayeredWindow`), không gọi `place()` / `SetWindowPos` cỡ đầy đủ mỗi lần chuột nhích (gây lưu hình).
- **v0.25.17**: `theme::Palette::pools` (hai vầng sáng: màu, độ mạnh), vẽ bằng `Canvas::glow_pools` qua `theme::pools()` khi bảng mở (không vẽ trên kính, ảnh nền, hay khi hoà taskbar); 9 chủ đề (thêm Đại dương, Than chì, Anh đào). Cửa sổ Cài đặt tô `palette().bg` khi khác đen. Widget: thanh chuyển trang là một viên thuốc rộng theo số trang. `panel::STEPS`: nút ‹ › của hàng chọn dạng bước cho xem trước lựa chọn đang hiện.
- **v0.25.18**: `relay::SHARED` (relay chung trên Cloudflare) là địa chỉ mặc định; `RelayUrl` trong settings.ini chỉ để dùng relay riêng. Bỏ bước copy địa chỉ khi bật "Qua internet". Hộp chọn file (`pick_file`, `pick_files`, `pick_picture`, `settings_file`) có chủ là `cap_hwnd()` nên nằm trên cửa sổ Cài đặt. Cài đặt đọc được trên chủ đề Sáng/Anh đào khi có ảnh nền (`sw_draw` tắt `theme::NEUTRAL`). Sóng nhạc, Hiệu ứng, Màu, Nền chuyển sang trang Giao diện (`music_look`); Nền là lưới ảnh thu nhỏ bấm được.
- **v0.25.19**: `theme::Palette::sides` (màu trái, phải) thay cho `pools`: bảng mở tô `Canvas::fill_hgrad` từ hai bên; cửa sổ Cài đặt dùng `hgrad_columns` (cột màu đặc, rẻ hơn gradient). Chủ đề thứ 10 `theme::CUSTOM` dựng từ `CustomHueL`, `CustomHueR`, `CustomShade` (`Hit::ThemeTune`); `theme_palette(i)` thay cho `THEMES[i]`. Ở chế độ taskbar, chủ đề khác Cổ điển tô cả bảng mọc lên từ taskbar. Nền: tới 6 ảnh của bạn (`backdrop::own_files`, `keep_own`, `drop_own`), chép vào `%APPDATA%\mig\backgrounds`, `Setting::BackdropOwn` / `BackdropDel`.
- **v0.25.13**: Cài đặt → Chung → "Game & toàn màn hình" và menu khay cùng tên (`tray::CMD_FS_WINDOWED`, `CMD_FS_DYNAMIC`, thay mục "Hiện trên app toàn màn hình"). `FsWindowed` (mặc định bật, `Setting::FsWindowed`): game đã biết chạy cửa sổ không còn ẩn island (`game_up` bỏ qua). `FsDynamic` (mặc định tắt, `Setting::FsDynamic`): `check_fullscreen` chỉ ghi `fs_cover`, `settle_fullscreen` chạy mỗi khung hình, có hoạt động (`pops_over_fullscreen`: mọi `Act` trừ `Rec`, `Voice`, `Progress` chưa xong) hoặc chuông thì `fs_popup` bỏ ẩn tới khi hoạt động hết, không mở bảng, cửa sổ click-through trừ `Alarm` / `Offer`.
- **v0.25.12**: menu khay → "Hiện trên app toàn màn hình" (`tray::CMD_FS_APP`): app toàn màn hình island vừa ẩn vì nó được nhớ (`fs_seen`, tối đa `FS_SEEN_MAX` = 10, registry `FsSeenApps`), app được tick (`fs_show`, `FsShowApps`, đường dẫn exe chữ thường) thì `check_fullscreen` bỏ ẩn. Game đã biết (`is_known_game`) chỉ ẩn island khi cửa sổ trước nhất đang hiện (`foreground_on_screen`: visible, không `IsIconic`, không `DWMWA_CLOAKED`): game thu nhỏ bằng phím Win vẫn là cửa sổ trước nhất sau khi đóng Start, trước đây giữ island ẩn trên desktop.
- **v0.25.11**: `progress::unnamed` nhận ra tên tạm "Unconfirmed 1234" của Chrome / Edge theo dạng (chữ, dấu cách, toàn số, không đuôi file) thay vì chữ tiếng Anh, nên bản dịch ("Chưa xác nhận 638640"…) cũng hiện "Đang tải…" và `finished` tìm file vừa ghi khi tải xong. Test `progress::tests::names`.
- **v0.25.10**: `draw::FALLBACK` thêm Malgun Gothic, Yu Gothic, Microsoft YaHei, Leelawadee UI, Nirmala UI (sau Segoe UI Symbol/Emoji, nạp lúc cần); `system_font` đọc phông đầu của file .ttc. Test `draw::tests::other_scripts` (ISLAND_FONT_PNG lưu ảnh).
- **v0.25.9**: bấm thông báo "Đã cập nhật" mở sheet "Có gì mới" ngay trên island (`App::show_whats_new`, `PeekSrc::Notes`, `peek::Peek::notes`), nội dung lấy từ CHANGELOG.md gói sẵn trong exe (`update::whats_new`: mọi bản sau bản cũ đến bản đang chạy). Debug `ISLAND_WHATS_NEW=<bản cũ>`. Chép/di chuyển trong Explorer nhớ thư mục đích (HelpText của `eltSecondLocation`, `progress::Job`); "Đã chép xong · vào X" bấm mở thư mục đó. Kính mờ của Cài đặt giữ nhoè khi bảng mờ đi, chỉ nhạt nền (`GLASS_DIM`).
- **v0.25.8**: `update::just_updated` so `LastVersion` (registry) với bản đang chạy: lần đầu chạy sau khi lên bản mới, island báo "Đã cập nhật mig" (3 s sau khi mở, 9 s), bấm mở trang release của bản đó (`App::updated_nudge`, `update::this_release`); lần cài đầu tiên không báo. Debug `ISLAND_JUST_UPDATED=1`. Tiến trình Explorer kèm thời gian còn lại (`eltTimeRemaining` khi chỉ có một việc), `progress::time_left` đổi "1 minute and 45 seconds" / "Khoảng 2 phút" thành "còn 1:45".
- **v0.25.7**: cửa sổ tiến trình của Explorer (`OperationStatusWindow`) dùng chung cho chép / di chuyển / xoá: `progress::op_kind` đọc dòng đầu mỗi ô (`eltStartText`) qua UI Automation, `kind_of` phân loại theo từ khoá Anh / Việt thành COPY / MOVE / DELETE / FILES (nhiều loại một lúc hoặc không đọc được: FILES). Mỗi loại có chữ riêng (`op_name`) và biểu tượng riêng trên island.
- **v0.25.6**: trang Cài đặt → Điện thoại chia hai cột: các công tắc bên trái, thẻ "Cách dùng" 5 bước bên phải (`phone_guide`, rộng 38 % trang, 170–260 px, chữ xuống dòng bằng `wrap`); bỏ dòng ghi chú ghép điện thoại cũ ở cuối trang.
- **v0.25.5**: cập nhật: thẻ "Có bản mới" đầu trang Chung (`Hit::Update`, thay nút nhỏ cạnh số phiên bản), bấm vào thông báo trên island cũng cài (`App::update_nudge`). Tự cập nhật (`AutoUpdate`, mặc định bật, `Setting::AutoUpdate`): `step_auto_update` gọi `update::install(true)` khi `update::auto_due()` và người dùng rời máy ≥ `AUTO_UPDATE_IDLE` 180 s, không mở bảng, không game toàn màn hình, không gọi / quay / hẹn giờ / chuông / hẹn tắt máy; lỗi thì không mở trang release và không thử lại bản đó (`AUTO_FAILED`). Kiểm tra mỗi 6 giờ. Lúc mở dọn `mig-Setup-*.exe` cũ trong Temp. Debug: `ISLAND_FAKE_VERSION`, `ISLAND_AUTO_UPDATE_NOW`.
- **v0.25.4**: trang Cài đặt → Widget dùng `glide`/`pill`/`bump`/`flash` (nút Trái/Phải trượt, thẻ ghim sáng dần, huy hiệu T/P nảy, chip icon/số mọc ra, mắt chuyển mờ). Mỗi thẻ vẽ bằng `gallery_card`; thẻ đứng yên (không hover, hiệu ứng đã dừng) được vẽ một lần vào Pixmap riêng (`STILLS`, kèm vùng bấm) rồi chép, vẽ lại khi trạng thái đổi, khi có số liệu, mỗi giây trong 5 s đầu, sau đó mỗi 10 s (`STILL_SECS`). `Canvas::off_v` bỏ qua rrect/circle/ring/text/icon nằm ngoài canvas theo chiều dọc. Trang Widget từ ~8,5–12 ms xuống ~3,5–4 ms một khung. Debug `ISLAND_SW_PROF=<file>` ghi thời gian vẽ từng khung.
- **v0.25.3**: bỏ nền Trong suốt (BG_CLEAR; `SettingsBg`=2 đã lưu đọc thành Đặc). `guard::restart(Some(page))` thêm `--settings <page>` và mig mới mở lại Cài đặt ở trang đó (`guard::settings_page`), để công tắc Tự mở lại khi lỗi / nhập file cài đặt không làm bảng biến mất. `sw_wheel` đọc Ctrl từ MK_CONTROL của WM_MOUSEWHEEL thay vì GetKeyState. `step_hover_open` không mở island khi bảng Cài đặt đang mở.
- **v0.25.2**: bỏ thay đổi của 0.25.1; `band` (màu taskbar từng cột ở đáy bảng) giờ dùng cả khi `tb_clear`, màu được làm mượt trung bình 9 cột (~18 px); `Canvas::taskbar_band` làm tròn hai đầu cột (floor/ceil chồng 1 px gây sọc).
- **v0.25.1**: taskbar trong suốt (`tb_clear`): bảng đứng kéo xuống `WIN_H` (mép màn hình), không chân cong, không dải `CLEAR` dưới `jy`.
- **v0.25.0**: nền bảng Cài đặt `setwin::bg()` (`SettingsBg`: BG_SOLID / BG_GLASS / BG_CLEAR, `Setting::SetBg`). Không đặc: canvas xoá trong suốt, `backdrop` tô alpha `bg_alpha()`, phần trang tràn ra ngoài vùng nội dung được trả lại bằng `save_outside`/`restore_outside` thay vì tô lại nền. Kính mờ: `Win::set_blur` gọi `SetWindowCompositionAttribute` (lấy lúc chạy, accent acrylic 4) + `SetWindowRgn` bo góc, chỉ khi bảng mở yên và không mờ. Mờ khi chuột ra ngoài giờ chỉ nhân alpha nền (`dim_k`, `DIM_ALPHA` 0,25), không còn SourceConstantAlpha.
- **v0.24.5**: cỡ bảng Cài đặt thành % (`setwin::SIZE_MIN` 60 ..= `SIZE_MAX` 160, mặc định 140; giá trị 0–2 cũ đổi sang 100/120/140), dòng − / + `N_SETSIZE` gõ được, Ctrl + lăn ±10 %.
- **v0.24.4**: cỡ bảng Cài đặt `setwin::SIZES` [1,0; 1,2; 1,4] × DPI, chọn bằng `Setting::SetSize` (Chung) hoặc Ctrl + lăn (`sw_wheel`), lưu `SettingsSize`; `Win.sized` khác `setwin::size()` thì `sw_tick` gọi `place()` lại.
- **v0.24.3**: bảng Cài đặt không đóng khi mất focus (bỏ nhánh `WM_ACTIVATE`); `Win.entered` (chuột đã vào bảng) + `Win.dim` 0..1, mờ dần τ 0,09 s khi `sw.mouse` là None, `present()` nhân SourceConstantAlpha với `1 - (1 - DIM_ALPHA)·dim` (`DIM_ALPHA` 0,35). Đóng bằng Esc, bấm island, WM_CLOSE.
- **v0.24.2**: chuyển động của nút trong Cài đặt: `panel::glide` (lò xo SHAPE_K/C + SHAPE_KICK, theo từng cửa sổ `NS_ISLAND`/`NS_SETTINGS`, `motion_frame` đầu mỗi khung, `motion_busy` giữ vẽ tiếp; nút không vẽ ở khung trước thì đặt thẳng). Công tắc (`knob_switch`), viên chọn (`pill`/`along` cho bề rộng khác nhau: segments, pick_buttons, text_tabs, nhắc nghỉ), khung sáng thanh bên, trang mới trượt 14 px + hiện dần 0,3 s (`page_in`), bump cho button/button_small/− +/‹ ›. `pressed` trong Ctx tính bằng `elapsed()`.
- **v0.24.1**: cú bấm thật (thả đúng chỗ nhấn) ghi `pressed` (giờ `Instant::now()`, vì đồng hồ khung có thể cũ sau lúc nghỉ); `panel::bump` phồng 1,25× trong 0,3 s, `panel::flash` lóe + vòng tỏa 10 px trong `PRESS_SECS` 0,5 s (ô Điều khiển, ô công cụ, nút nhạc). `sys::reduce_motion` đọc `SPI_GETCLIENTAREAANIMATION` (đọc lại khi `WM_SETTINGCHANGE`; debug `ISLAND_NO_MOTION=1`): hình snap, không mờ dần, không nảy ô, không `hop`, bảng Cài đặt mở/đóng ngay.
- **v0.20.0**: gương tách người bằng AI (`segment.rs`: MediaPipe Selfie Segmentation, Apache 2.0, 462 KB `assets/models/selfie_segmentation.onnx` nhúng vào exe, chạy bằng Windows ML `AI_MachineLearning`; IR 10 hạ thành 9 khi nạp vì onnxruntime của Windows đọc tới 9; vào 1×3×256×256 RGB 0..1, ra `alphas` 1×1×256×256; ~6 ms/khung; nạp lần đầu ~0,4 s; lỗi thì quay về cách đoán theo mặt). Cửa sổ Cài đặt co lại cho vừa vùng làm việc (không bị taskbar che, `setwin::place`). Hẹn giờ tắt máy (`Setting::ShutdownIn`, `N_SHUTDOWN`, `shutdown.exe /s /t`, `/a` để huỷ; hàng "Tắt máy sau" trong thẻ Hẹn giờ).
- **v0.19.8**: gõ giờ báo thức (`N_ALARM`, `parse_clock`: 7:30, 7.30, 0730, 730 hoặc chỉ giờ; gõ là bật báo thức).
- **v0.19.7**: gõ số cho mọi giá trị số: `panel::num_field` (bấm vào số, gõ, Enter hoặc bấm ra ngoài để giữ, Esc bỏ) dùng chung ô `w_edit`/`w_text` với id `N_*` ≥ 100, áp bằng `apply_number` (widget_app.rs); âm lượng, độ sáng, vị trí bài (m:ss), âm lượng ghi màn hình, độ mờ gương, kích thước; Hẹn giờ / Nghỉ / Nước uống thành hàng − số + (`num_row`, `steps` theo mốc có sẵn) và lưu số phút / số cốc thật (`TIMER_MAX` 600, `WATER_MAX` 40).
- **v0.19.6**: con lăn ở trang Clipboard: cuộn danh sách, tới đầu/cuối rồi thì sang trang (sau nhịp nghỉ 400 ms, `clip_wheel_at`). `mig.exe --quit` (WM_COPYDATA `COPY_QUIT`), cửa sổ island cho WM_COPYDATA qua bộ lọc UIPI (`ChangeWindowMessageFilterEx`) nên --quit và --convert chạy được khi mig là admin.
- **v0.19.5**: nền gương bắt chuyển động (`Motion`: so khung ¼ cỡ, vùng động gần người nghiêng về người; `track`: mặt di chuyển nhanh thì lấy nguyên, đứng yên mới làm mượt, mất mặt thì trượt tiếp theo vận tốc; `Colors` nhớ màu qua các khung; khung động không làm mượt viền; camera `MF_LOW_LATENCY`).
- **v0.19.4**: nền gương bắt người theo màu (`cut_out`: đoán từ mặt rồi chia vùng viền theo màu chắc-là-người / chắc-là-phòng, làm mềm, nối qua các khung), tìm mặt mọi khung, mờ đục chỉnh được (`frosted`, thanh Độ mờ, `MirrorFrost`), trả buffer camera trước khi xử lý.
- **v0.19.3**: nền cho Gương camera: Gốc / Mờ / Ảnh (`camera_bg.rs`: FaceDetector của Windows tìm mặt mỗi 3 khung trên ảnh nửa cỡ, đoán vùng người = đầu + cổ + vai mép mềm, hậu cảnh làm mờ thu 8 lần hoặc ảnh tự chọn).
- **v0.19.2**: công tắc Chạy bằng quyền admin (`admin.rs`: tác vụ "mig (admin)" không trigger, chạy HighestAvailable; bản thường gọi `schtasks /Run` rồi nhường); bản mới chờ tối đa 3 giây cho mutex của bản cũ.
- **v0.19.1**: island mờ dần và trượt vào khi mở / hiện lại, mờ và trượt ra khi ẩn / thoát (`step_appear`, `push`: chỉ đổi độ mờ và vị trí, không vẽ lại); giữ Ctrl mờ dần.
- **v0.15.0**: thanh tab gộp còn 6 nút, ẩn / kéo sắp xếp tab, bỏ nút nhạc khi rê chuột lên viên thuốc, chỉ bấm icon mới chuyển tab, nút tua 10 giây, báo thức nhẹ + chữ chạy ngang, cài đặt chuyển sang file `settings.ini`, hover mờ dần; 6 chủ đề màu, 4 kiểu dáng island, trang Cài đặt chia Chung / Giao diện; phím tắt Ctrl + Alt + M mở Hỏi nhanh từ bất cứ đâu.
- **v0.14.0**: clipboard có ảnh, ghim, nhấn giữ để dán; vị trí trái / giữa / phải và khoá vị trí; bảng mở liền taskbar; animation đổi tab; khung hình nhanh ~2,5 lần (bỏ gradient phủ cả bảng, cache glyph).
- **v0.13.1**: thời tiết theo định vị của Windows (tới phường, xã), IP chỉ còn là dự phòng.
- **v0.13.0**: báo thức đánh răng 23:00, nhắc nghỉ mắt, việc cần làm, tua bài, báo bản mới, icon mig và file `mig.exe`, nhẹ hơn.
- **v0.12.1**: đổi tên app thành mig; bỏ chữ "notch" và "Dynamic" khỏi giao diện.
- **v0.12.0**: chỉnh kích thước 100–150 % (mặc định 115 %), lời bài hát co giãn theo từng dòng, thanh âm lượng ở trang nhạc, rê chuột để chuyển trang, nút Xoá hết ở kệ file, notch gọn khi nghỉ.
- **v0.11.0**: nút bánh răng mở trang Cài đặt ngay trong island (ngôn ngữ, vị trí, thông báo, khởi động cùng Windows, hiện khi quay màn hình, kiểu và màu mắt).
- **v0.10.2**: sửa lỗi viên thuốc tự phóng to thu nhỏ liên tục khi để chuột ở đầu viên thuốc.
- **v0.10.1**: tuỳ chọn cho island hiện trong ảnh chụp / video quay, emoji và biểu tượng trong chữ không còn thành ô vuông.
- **v0.10.0**: tuỳ chỉnh mắt + chớp mượt, mắt có tâm trạng, Hỏi nhanh, Pomodoro, ảnh bìa album, lời bài hát trên taskbar, cuộn chuột chỉnh âm lượng / chuyển bài, nút nhạc khi rê chuột, kéo để mở, hỗ trợ taskbar sáng.
- **v0.9.0**: notch dính mép trên, đôi mắt lúc nghỉ (chớp, nhìn theo chuột, cười), nhạc tạm dừng thì về lúc nghỉ.
- **v0.8.2**: island trong suốt trên taskbar, mép bảng mở lấy màu taskbar theo từng cột.
- **v0.8.1**: bảng mở tan dần vào taskbar (gradient, viền, bóng), sáng lên khi rê chuột.
- **v0.8.0**: hoà vào taskbar: dùng màu taskbar, bảng mở liền với taskbar.
- **v0.7.0**: thông báo ở taskbar giãn ngang và tránh nút taskbar, animation chuyển chế độ, nút Taskbar/Dynamic.
- **v0.6.0**: chế độ taskbar: thông báo và bảng mở thành thẻ nổi phía trên taskbar, có đếm ngược.
- **v0.5.0**: chế độ taskbar, chuyển qua lại với mép trên.
- **v0.4.0**: pin thiết bị Bluetooth, chọn màn hình, bỏ thanh thông số CPU/GPU/RAM.
- **v0.3.0**: tự ẩn khi chơi game, nhận cả game dạng cửa sổ; thanh CPU/GPU thành tuỳ chọn.
- **v0.2.0**: kéo island sang ngang, giữ Ctrl để bấm xuyên qua, ẩn khỏi ảnh chụp, tab Điều khiển nhanh dạng lưới nút, sửa lỗi độ sáng.
- **v0.1.0**:
  - bảng 6 tab: lời bài hát, thời tiết + lịch, điều khiển nhanh, clipboard, kệ file, remote điện thoại;
  - viên thuốc cuộc gọi;
  - thanh thông số khi chơi game;
  - giao diện EN/VI.
- **v0.1.0-alpha.1**: viên thuốc + hình vuông, các hoạt động, icon khay, bộ cài.
