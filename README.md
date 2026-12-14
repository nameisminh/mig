# mig

> Bản **v0.17.0**. Xem tổng quan đầy đủ (cách dùng, kiến trúc, giới hạn) trong [OVERVIEW.md](OVERVIEW.md), và các thay đổi qua từng bản trong [CHANGELOG.md](CHANGELOG.md).

> ⚠️ **Hiện mới hỗ trợ Windows 11.** Windows 10 chưa được hỗ trợ (xem phần [Yêu cầu](#yêu-cầu)).

**mig** là một "Dynamic Island" kiểu iPhone cho **Windows**, viết bằng Rust. Nằm ở giữa mép trên màn hình, nhẹ (~40 MB RAM, gần như không tốn CPU khi nghỉ). Giao diện có **tiếng Anh và tiếng Việt** (đổi ở nút bánh răng ⚙ trong island, hoặc menu khay → Ngôn ngữ).

## Tính năng

- **Thu gọn:** ở mép trên, island là một notch đen dính liền mép màn hình (hai góc trên cong lõm vào mép). Lúc nghỉ hiện đôi mắt phát sáng (chớp mắt, liếc theo chuột, cười "^ ^" sau mỗi thông báo) cạnh đồng hồ; khi đang phát nhạc thì hiện bìa, dòng lời bài hát (viên thuốc co giãn theo độ dài từng dòng), giờ và thời tiết, mép dưới thành viền chất lỏng màu bìa album chảy theo chuột và gợn theo nhạc; mở ra thì tab Chính thành trình phát rộng hai cột, lời bài hát cuộn bên phải, không có lời thì hiện đồng hồ và sóng nhạc. Đổi kiểu mắt (viên nhộng, tròn, vuông, tắt) và màu trong menu khay → Mắt. Mắt nhắm ngủ khi bạn rời máy hoặc khuya, lim dim khi pin yếu, sáng xanh khi đang sạc.
- **Trên viên thuốc:** bấm vào để mở bảng (hoặc chọn "Rê chuột" trong Cài đặt để chỉ cần đưa chuột lên là mở); cuộn chuột để chỉnh âm lượng, giữ Shift khi cuộn để chuyển bài; kéo island ra khỏi mép để mở bảng.
- **Bấm vào:** nở thành bảng có một hàng biểu tượng, mỗi trang một biểu tượng, và nút bánh răng ⚙ ở cuối; chấm nhỏ dưới biểu tượng cho biết đang ở trang nào. Mọi trang cao bằng nhau nên chuyển trang không bị giật. Khi mở, nền bảng là kính mờ nhìn xuyên ra màn hình phía sau (tắt được ở menu khay). Ẩn hoặc kéo đổi chỗ tab trong Cài đặt → Giao diện. Bấm lần nữa vào chỗ trống hoặc bấm ra ngoài thì thu lại.
  - 🏠 **Chính:** giờ, ngày, % pin, bài đang phát kèm ảnh bìa album, thanh âm lượng cạnh nút nhạc, **lời bài hát chạy theo nhạc**, thanh tiến độ (kéo hoặc bấm để tua bài), nút lùi / tiến 10 giây và ⏮ ⏯ ⏭.
  - ☀️ **Thời tiết + lịch:** nhiệt độ, trời, cao/thấp trong ngày, lịch tháng (tuần bắt đầu từ thứ hai).
  - 🎚️ **Điều khiển nhanh:** thanh âm lượng, thanh độ sáng màn hình (màn rời có DDC/CI), tắt mic, chế độ tối, chụp màn hình (lưu vào Pictures\Screenshots và copy luôn), quay màn hình có tiếng (trình quay riêng, ra MP4 trong Videos\mig; cả màn hình hoặc chọn vùng, 15–60 fps, tiếng máy và mic bật tắt, chỉnh âm riêng; bấm island để dừng), **copy chữ trên màn hình** (Ctrl + Alt + T ở bất cứ đâu rồi kéo chọn vùng; đọc tiếng Việt có dấu đầy đủ và tiếng Anh bằng Tesseract đi kèm, chạy trên máy, không cần mạng), hẹn giờ (mặc định 25 phút rồi nghỉ 5 phút, chỉnh được 1–90 phút và thời gian nghỉ, viên thuốc đếm ngược).
  - 📋 **Lịch sử clipboard:** 7 mục copy gần nhất, cả chữ lẫn ảnh (kèm hình nhỏ), mỗi loại một vạch màu. Bấm để copy lại, **nhấn giữ để dán thẳng** vào app đang mở, **kéo ra** thả vào app khác, bấm icon ghim để giữ mục đó trên cùng (tối đa 5, chữ đã ghim được lưu lại khi tắt máy). Mục chưa ghim chỉ nằm trong RAM; bỏ qua nội dung mà trình quản lý mật khẩu đánh dấu riêng tư.
  - 📁 **Kệ file:** kéo file thả vào island để cất, sau đó kéo ra chỗ khác (Explorer, Discord, trình duyệt…). Không cần mở island: kéo file tới island (hoặc viên thuốc có mắt trong taskbar), island tự nở ra thành các ô **Cất vào Kệ file**, **Gửi điện thoại** và **Đổi định dạng** (chỉ hiện khi toàn là ảnh, hoặc toàn là video / nhạc). Ô nằm dưới con trỏ sẽ sáng màu và phóng to; thả vào ô nào thì island làm việc đó rồi tự thu lại. Thả ở chỗ khác gần island (khoảng 90 px quanh nó) thì file vào Kệ file. Khi bảng đang mở, thả file vào bảng thì file vào Kệ file như trước. Ở thanh dưới của Kệ file có nút **Thêm file** (chọn file từ máy, không cần kéo thả) và nút **Gửi điện thoại** (chọn file rồi gửi thẳng sang mig trên điện thoại; chưa kết nối điện thoại thì island chỉ cách kết nối, file chờ sẵn trên kệ). Rê chuột lên một file trên kệ sẽ có nút xanh hình điện thoại để gửi riêng file đó. Nút "Xoá hết" dọn kệ một lần. Ảnh trên kệ có nút **Đổi** để **đổi định dạng** sang PNG / JPG / WEBP / TIFF / BMP và thu nhỏ (file mới nằm cạnh file gốc); nhạc và video đổi được sang MP4 / MP3 / M4A / WAV / FLAC, PDF sang ảnh PNG / JPG từng trang hoặc sang chữ; chuột phải vào ảnh trong Explorer → "Đổi định dạng với mig" cũng mở được.
  - 📱 **Điện thoại làm remote:** bật lên, quét mã QR bằng camera điện thoại (chung Wi-Fi, hoặc mọi mạng qua relay có sẵn). Trang điện thoại chia 3 tab: **Chuột** (bàn di chuột, ô gõ chữ gõ được tiếng Việt, phím tắt), **Nhạc** (bài đang phát trên máy, nút nhạc/âm lượng) và **File** (gửi file lên máy, **tải các file trên kệ**, xem clipboard máy tính để chép sang điện thoại). Tắt sẵn; mỗi lần bật tạo một mã khoá ngẫu nhiên mới. Lần đầu bật Windows Firewall sẽ hỏi, chọn cho phép mạng riêng (Private).
  - ⚙️ **Cài đặt:** kích thước island và chữ (80–150 %, mặc định 115 %), đổi ngôn ngữ (English / Tiếng Việt), vị trí (mép trên / taskbar, trái / giữa / phải), khoá vị trí, bật tắt thông báo, khởi động cùng Windows, hiện khi chụp / quay màn hình; trang **Quay** chọn vùng quay, fps và nguồn tiếng; trang **Giao diện** có 9 chủ đề màu (Cổ điển, Đêm xanh, Tím nho, Rừng, Hoàng hôn, Sáng, Đại dương, Than chì, Anh đào) và chủ đề **Tự chỉnh** (kéo chọn màu bên trái, màu bên phải và độ sáng, từ tối sâu tới sáng nhạt); nền bảng chuyển màu từ hai bên, áp cho cả bảng mọc lên từ taskbar và cửa sổ Cài đặt; mỗi chủ đề là một thẻ xem trước island theo màu đó, màu nhấn và tông nền chọn riêng, 4 kiểu dáng (Notch, Đảo nổi, Thẻ, Viền sáng); trang **Mắt** chọn kiểu mắt, màu mắt, tính cách và notch gọn khi nghỉ (chỉ còn đôi mắt); trang **Nút** đổi phím tắt, chọn bấm / bấm chuột giữa / bấm chuột phải vào island làm gì (mở bảng, phát / dừng nhạc, chụp màn hình, Copy chữ…) và ẩn / sắp xếp nút ở tab Điều khiển. Trang Chung có nút **Xuất / Nhập** cài đặt ra file để mang sang máy khác; gõ tên một cài đặt vào ô Hỏi nhanh để mở thẳng tới nó. Tất cả ngay trong island không cần mở menu khay. Bấm vào icon tab để chuyển trang (chế độ Rê chuột thì chỉ cần đưa chuột lên icon). Cửa sổ Cài đặt có nút lùi ở góc trái để về lại bảng của island; trang Chung xếp công tắc 2 cột nên vừa một màn.
  - 🔍 **Hỏi nhanh:** gõ rồi Enter. Trả lời ngay giờ, ngày, phép tính ("(3+4)^2 * 15%", "15% của 200") đổi tiền ("100 usd", "50k vnd sang yên") và **dịch Anh ↔ Việt** ("dịch hello"; chỉ gõ "dịch" thì dịch chữ trong clipboard, bản dịch tự vào clipboard); câu khác thì mở tìm kiếm Google trong trình duyệt. Bấm **Ctrl + Alt + M** ở bất cứ đâu để mở thẳng tab này (đổi được ở Cài đặt → Nút).
  - ✅ **Nhắc việc:** báo thức hằng ngày (tắt sẵn; bấm vào tên để đặt tên, chỉnh giờ bằng − / +, mỗi lần 5 phút; khi tới giờ thì kêu chuông nhỏ và lời nhắc chạy ngang trên island, bấm island để tắt), nhắc nghỉ mắt sau 30 / 45 / 60 phút dùng máy liền (tắt sẵn), và danh sách việc cần làm (gõ rồi Enter, bấm để đánh dấu xong, × để xoá; lưu lại khi tắt máy). Rê chuột lên một việc có nút **ghim** (việc hiện trên island khi đóng) và nút **chuông** nhắc lại sau 15 phút, 1 giờ hoặc 3 giờ; đến giờ chỉ hiện một thông báo ngắn, không đổ chuông.
  - 🧩 **Widget:** nhiều trang lật qua lại.
    - **Hiệu năng:** ô CPU, RAM, GPU, Ổ đĩa và Mạng kèm biểu đồ, giống Task Manager, và danh sách app đang chạy với cột CPU / Bộ nhớ (bấm để sắp xếp). Nút × tắt app: mig xin app đóng trước, 3 giây sau còn chạy mới buộc tắt.
    - **Thời gian dùng:** máy bật bao lâu, bạn dùng bao lâu, mỗi app mở bao lâu, xem theo hôm nay / 7 ngày / 30 ngày kèm biểu đồ từng ngày. Rời bàn phím và chuột quá 5 phút thì không tính là đang dùng. Dữ liệu chỉ nằm trên máy (`%APPDATA%\mig\usage.json`, giữ 31 ngày). Nút "Xuất file tổng kết" ghi bản tổng kết ra file chữ.
    - Đếm ngược, giờ thế giới, ghi chú, pin thiết bị Bluetooth, tiện ích (nước uống, bấm giờ, ổ đĩa, IP), mức dùng AI và ping, tuần / mặt trăng / pin, và mặt trời mọc lặn.
- **Báo bản mới:** island tự kiểm tra bản mới trên GitHub và báo một lần; trang Cài đặt hiện nút "Tải bản vX".
- **Đang gọi (mic đang được dùng):** island hiện nút mic, bấm để tắt/bật mic, kèm đồng hồ đếm thời gian.
- **Tự giãn ra khi có hoạt động:**
  - 🔊 Chỉnh âm lượng (hoặc tắt tiếng)
  - 🎧 Đổi thiết bị phát âm thanh, ví dụ khi tai nghe Bluetooth kết nối
  - 💾 Cắm / rút USB
  - ⚡ Cắm / rút sạc (laptop)
  - ⇪ Bật / tắt Caps Lock, đổi ngôn ngữ bàn phím
  - 🔔 Thông báo mới của Windows (Discord, Messenger, Mail…) kèm icon app; bấm để mở app, nút chuông để tắt riêng app đó, chế độ Ẩn nội dung, nhiều tin liền nhau gộp thành một thẻ có số đếm.
  - ⬇️ Tiến độ tải file của trình duyệt và chép file của Explorer ngay trên island; tải xong bấm để mở thư mục. Cắm tai nghe Bluetooth là báo pin.
  - V/E của bộ gõ [MingKey](https://github.com/nameisminh/mingkey) (khi MingKey gửi tín hiệu `MingKey.Mode`)
- **Chế độ taskbar:** đặt island vào khoảng trống của taskbar ở đáy màn hình. Trên taskbar tối, island trong suốt nên trông như in thẳng lên taskbar, bảng mở mọc thẳng lên từ taskbar thành một khối liền. Khi phát nhạc, viên thuốc hiện ảnh bìa và dòng lời bài hát đang hát, dài ngắn vừa đúng từng dòng. Taskbar sáng thì chữ và icon chuyển sang màu tối. Thông báo giãn sang ngang ngay trong taskbar (có vạch đếm ngược mảnh), và tự trượt sang chỗ trống nếu sắp đè lên nút Start, icon app hay khay hệ thống. Bảng mở cũng tự tránh icon. Chuyển qua lại với mép trên bằng nút **Taskbar** / **Dynamic** trong tab Điều khiển nhanh (nút ghi chế độ sẽ chuyển sang, island co lại, trượt ra khỏi mép này rồi bật ra ở mép kia) hoặc menu khay → "Đặt island trong taskbar". Mỗi chế độ nhớ vị trí riêng.
- **Kéo island sang ngang:** nhấn giữ viên thuốc rồi kéo sang trái/phải để nó không che tab trình duyệt. Vị trí được nhớ; kéo lại gần giữa thì nó tự hít vào chính giữa. Hoặc chọn nhanh Trái / Giữa / Phải trong Cài đặt; bật "Khoá vị trí" để không lỡ tay kéo lệch.
- **Không lọt vào ảnh chụp / quay / chia sẻ màn hình:** mặc định island bị loại khỏi ảnh chụp màn hình, video quay và buổi chia sẻ màn hình (Windows 10 2004 trở lên). Muốn quay lại island thì bật menu khay → "Hiện trong ảnh chụp và quay màn hình".
- **Hiện bài đang nghe lên Discord:** hồ sơ Discord hiện "Đang nghe" với tên bài, ca sĩ, ảnh bìa và thanh thời gian. Bấm vào tên bài hoặc ảnh bìa để mở đúng video trên YouTube. Cần mở Discord trên máy. Bật tắt ở Cài đặt → Nhạc hoặc menu khay.
- **Nhạc:** ở Cài đặt → Giao diện có sóng nhạc ở mép island (Tắt / Ít / Vừa / Nhiều), **hiệu ứng nhạc** theo nhịp bài hát (ánh nền, cực quang, cột EQ, lấp lánh) với màu theo ảnh bìa hoặc theo chủ đề, **nền island** chọn thẳng từ lưới ảnh thu nhỏ (màu ảnh bìa, ảnh bìa mờ, năm dải màu vẽ sẵn: Hoàng hôn, Đại dương, Ngọc lục bảo, Tinh vân, Cực quang, hoặc tới 6 ảnh của bạn: mig giữ bản sao trong %APPDATA%\mig\backgrounds, rê chuột vào ảnh rồi bấm × để bỏ; sóng nhạc phủ cùng nền); ở Cài đặt → Nhạc có **chỉ hiện nhạc từ app nghe nhạc** (bật sẵn: video Facebook / TikTok trong trình duyệt không chiếm island). Trong bảng nhạc rộng, bấm vào một dòng lời để tua tới câu đó. Lời chạy kiểu karaoke: phần đã hát sáng dần theo nhạc. Kéo island xa khỏi mép rồi thả để chuyển giữa mép trên và thanh tác vụ.
- **Chấm báo micro (cam) / camera (xanh)** khi có app đang dùng, giống iPhone.
- **Pin thiết bị Bluetooth:** tab Chính hiện pin của tai nghe, chuột, bàn phím Bluetooth đang kết nối (máy yếu nhất đứng đầu). Dưới 20 % thì island nhắc một lần.
- **Chọn màn hình:** dùng nhiều màn hình thì chọn island nằm trên màn hình nào trong menu khay → Màn hình. Độ sáng và tự ẩn toàn màn hình theo đúng màn hình đó.
- **Tự ẩn khi chơi game:** island ẩn khi bạn chơi game toàn màn hình (nhận game theo danh sách game của Windows Game Bar và thư viện Steam). Game chạy dạng cửa sổ thì island vẫn hiện, trừ khi bạn tắt "Hiện khi game ở dạng cửa sổ" (xem bên dưới). Alt+Tab ra ngoài là island hiện lại.
- **Khi chơi game hoặc có app toàn màn hình** (xem phim, trình chiếu): island tự ẩn để không che game. Có 3 tuỳ chọn, nằm ở Cài đặt → Chung → "Game & toàn màn hình" và ở menu khay → "Game & toàn màn hình":
  - **Hiện khi game ở dạng cửa sổ** (mặc định bật): game chạy trong cửa sổ, không phủ kín màn hình, thì island vẫn hiện như bình thường. Tắt đi thì cứ mở game là island ẩn, kể cả khi game ở dạng cửa sổ. Game chuyển sang toàn màn hình thì island vẫn ẩn.
  - **Hiện kiểu dynamic khi toàn màn hình** (mặc định tắt): lúc game hoặc video toàn màn hình, island vẫn ẩn, nhưng có gì mới (thông báo, chỉnh âm lượng, báo thức, tải xong file…) thì nó trượt xuống hiện một lát rồi tự ẩn lại, giống Dynamic Island trên iPhone. Bấm chuột lúc đó vẫn vào game, không bị island chặn (trừ báo thức và lời hỏi nhận file từ điện thoại, vì cần bấm để trả lời). Đang quay màn hình hay đang tải file thì không hiện suốt, để khỏi che game. Game chạy kiểu "Fullscreen" độc quyền (exclusive) có thể không cho cửa sổ nào nổi lên trên; khi đó chọn "Borderless" / "Windowed fullscreen" trong cài đặt game.
  - **Luôn hiện trên các app này** (trong menu khay): tick một app thì island luôn hiện trên app đó dù nó toàn màn hình. Danh sách là các app toàn màn hình mở gần đây.
- **Icon khay hệ thống:** bấm trái để ẩn/hiện. Bấm phải để mở menu: Ẩn island, Hiện thông báo, Đặt island trong taskbar, Hiện trong ảnh chụp và quay màn hình, Mắt (kiểu và màu), Khởi động cùng Windows, Game & toàn màn hình, Màn hình (khi có nhiều màn hình), Ngôn ngữ, Thoát.
- **Tự mở lại khi bị lỗi:** island tắt đột ngột thì mig mở lại ngay và ghi lý do vào `%APPDATA%\mig\crash.log`. Vì vậy Task Manager hiện hai mục mig.exe (một cái nhỏ chỉ để trông chừng); muốn chỉ một tiến trình thì tắt "Tự mở lại khi bị lỗi" trong Cài đặt → Chung.
- Nhẹ: khoảng 50 MB RAM, khoảng 1 % CPU khi đang hiện. Animation lò xo chạy theo tần số quét màn hình; khi chạy pin hoặc bật Battery saver thì giảm còn khoảng 60 khung hình mỗi giây. Không cài keyboard hook nên không đụng tới anti-cheat (Vanguard…).

## Quyền riêng tư

Island chỉ gửi dữ liệu ra ngoài cho các việc sau, không có tài khoản hay theo dõi gì:

- **Lời bài hát:** gửi tên bài, ca sĩ, độ dài bài tới [lrclib.net](https://lrclib.net).
- **Đổi tiền (tab Hỏi):** gửi mã tiền tệ gốc (ví dụ USD) tới [open.er-api.com](https://open.er-api.com) để lấy tỷ giá, giữ lại 6 giờ. Số tiền không gửi đi.
- **Tìm kiếm (tab Hỏi):** câu hỏi không trả lời được tại chỗ được mở bằng Google trong trình duyệt, chỉ khi bạn bấm Enter.
- **Thời tiết:** vị trí lấy từ dịch vụ định vị của Windows (nếu bạn bật Settings → Privacy & security → Location); toạ độ được gửi tới [open-meteo.com](https://open-meteo.com) để lấy thời tiết và tới [OpenStreetMap Nominatim](https://nominatim.openstreetmap.org) để biết tên phường / quận. Tắt định vị thì island đoán thành phố theo địa chỉ IP qua [ip-api.com](https://ip-api.com).
- **Remote điện thoại:** chỉ chạy trong mạng nội bộ, không qua máy chủ nào.
- **Dịch (tab Hỏi):** chữ cần dịch được gửi tới Google Dịch (translate.googleapis.com), chỉ khi bạn gõ "dịch …" rồi bấm Enter.
- **Kiểm tra bản mới:** hỏi [api.github.com](https://api.github.com) bản phát hành mới nhất của mig, lúc mở app và mỗi 12 giờ. Không gửi gì về bạn.
- **Discord (khi bật):** tên bài, ca sĩ, ảnh bìa và thời gian được gửi tới ứng dụng Discord trên máy bạn để hiện lên hồ sơ. Để tìm ảnh bìa và video, mig gửi tên bài và ca sĩ tới [iTunes Search](https://itunes.apple.com) và YouTube. Tắt ở Cài đặt → Nhạc thì không gửi gì.
- **Thời gian dùng:** tên các app bạn dùng và thời gian chỉ được lưu trên máy (`%APPDATA%\mig\usage.json`), không gửi đi đâu.

## Cài đặt

1. Tải `mig-Setup.exe` ở trang [Releases](../../releases).
2. Chạy file setup. Không cần quyền admin.
   - File chưa được ký số nên Windows có thể hiện **"Windows protected your PC"**. Bấm **More info → Run anyway**.
3. Tùy chọn trong bộ cài: tự chạy khi mở máy (bật sẵn), tạo shortcut ngoài Desktop.

Gỡ cài đặt: **Settings → Apps → mig → Uninstall** (bản cài trước v0.12.1 có tên "Dynamic Island").

### Dùng điện thoại ở mọi mạng (không cần chung Wi-Fi)

Bật remote điện thoại là dùng được cả khi điện thoại ở mạng khác (4G, Wi-Fi khác), không phải cài đặt gì: mig nối sẵn tới một relay chung trên Cloudflare. Ở tab **Điện thoại**, dòng **Qua internet** hiện chấm xanh "mọi mạng" là xong; quét mã QR bằng điện thoại.

Ở nhà app vẫn đi thẳng qua Wi-Fi cho nhanh, ra ngoài tự chuyển qua relay. Mỗi máy có phòng và mã khoá ngẫu nhiên riêng; relay chỉ chuyển tiếp, máy tính vẫn kiểm tra mã như cũ. Kết nối tới relay là HTTPS, nhưng người giữ relay về lý thuyết đọc được nội dung đi qua nó, nên đừng chia sẻ địa chỉ QR. Gạt **Qua internet** để tắt (chỉ chung Wi-Fi); **Mã mới** để đổi mã.

Muốn dùng relay của riêng bạn (miễn phí, làm một lần): tạo tài khoản [Cloudflare](https://dash.cloudflare.com/sign-up), cài [Node.js](https://nodejs.org), mở terminal trong thư mục `relay` của mã nguồn rồi chạy `npx wrangler login` và `npx wrangler deploy`. Lệnh cuối in ra địa chỉ `https://mig-relay.<tên>.workers.dev`; thoát mig, thêm dòng `RelayUrl=<địa chỉ đó>` vào `%APPDATA%\mig\settings.ini` rồi mở lại.

## Yêu cầu

- Windows 11, 64-bit.
- **Windows 10 hiện chưa được hỗ trợ:** mig chưa được thử trên Windows 10, nên có thể chạy sai hoặc không chạy.

## Build từ mã nguồn

Cần [Rust](https://rustup.rs) và, nếu muốn build bộ cài, [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release
# chạy thử
.\target\release\mig.exe
# build bộ cài -> installer\Output\mig-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

## Cách hoạt động

- Cửa sổ Win32 layered (`UpdateLayeredWindow`): trong suốt theo từng pixel, click xuyên qua vùng trống.
- Vẽ bằng CPU với [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia), chữ vẽ bằng [`ab_glyph`](https://github.com/alexheretic/ab-glyph). Không dùng GPU hay thư viện giao diện.
- Thông tin nhạc lấy từ Global System Media Transport Controls của Windows, qua crate [`windows`](https://github.com/microsoft/windows-rs).

| File | Nội dung |
|---|---|
| `src/main.rs` | Cửa sổ, vòng lặp khung hình, animation, layout |
| `src/draw.rs` | Canvas: hình, chữ |
| `src/sys.rs` | Giờ, pin, nhạc, micro/camera |
| `src/audio.rs` | Âm lượng, thiết bị âm thanh |
| `src/notify.rs` | Thông báo Windows |
| `src/tray.rs` | Icon khay và menu |
| `src/reg.rs` | Cài đặt, khởi động cùng Windows, đọc trạng thái micro/camera |
| `src/events.rs` | Sự kiện từ các luồng nền sang giao diện |
| `src/panel.rs` | Thanh tab và các trang, viên thuốc cuộc gọi |
| `src/i18n.rs` | Chữ tiếng Anh / tiếng Việt |
| `src/keys.rs` | Phím tắt, việc của cú bấm vào island, nút tab Điều khiển |
| `src/lyrics.rs` | Lời bài hát (LRCLIB) |
| `src/weather.rs` | Thời tiết (Open-Meteo), vị trí từ định vị Windows |
| `src/net.rs` | HTTP GET qua WinHTTP |
| `src/clip.rs` | Clipboard |
| `src/convert.rs` | Đổi định dạng ảnh (PNG / JPG / WEBP, thu nhỏ) |
| `src/shelf.rs` | Kệ file: kéo thả vào / ra |
| `src/controls.rs` | Độ sáng, chế độ tối, chụp màn hình |
| `src/record.rs` | Quay màn hình có tiếng, ra MP4 |
| `src/select.rs` | Kéo chọn vùng (quay video, copy chữ) |
| `src/ocr.rs` | Copy chữ trên màn hình (Tesseract tiếng Việt, dự phòng OCR của Windows) |
| `src/remote.rs` | Web server cho điện thoại (trang, WebSocket, tải file) |
| `src/input.rs` | Giả lập chuột / phím (SendInput) |
| `src/bt.rs` | Pin thiết bị Bluetooth |
| `src/monitors.rs` | Chọn màn hình cho island |
| `src/taskbar.rs` | Vị trí các nút trên taskbar (UI Automation) |
| `src/eyes.rs` | Đôi mắt: kiểu, màu, cú chớp, tâm trạng, vẫy tay / nháy mắt / tim |
| `src/wave.rs` | Viền chất lỏng theo chuột và theo nhạc, màu lấy từ bìa album |
| `src/ask.rs` | Hỏi nhanh: phép tính, đổi tiền, dịch, tìm kiếm |
| `src/guard.rs` | Tự mở lại island khi bị lỗi, ghi crash.log |
| `src/remind.rs` | Báo thức, nhắc nghỉ mắt, danh sách việc |
| `src/update.rs` | Kiểm tra bản mới trên GitHub |
| `build.rs` | Gắn icon `assets/mig.ico` vào file exe |
| `assets/mig.ico` | Icon của app (vẽ bằng `mig.exe --write-icon`) |
| `installer/setup.iss` | Script bộ cài Inno Setup |

## Góp ý / báo lỗi

Mở [Issue](../../issues) kèm ảnh chụp màn hình (bật "Hiện trong ảnh chụp và quay màn hình" trong menu khay để island lọt vào ảnh, hoặc chạy với `ISLAND_SNAP=<file.png>` để lưu ảnh của island), phiên bản Windows và độ phân giải / scale màn hình.
