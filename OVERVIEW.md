# Tổng quan — mig v0.14.0

**mig**: Dynamic Island kiểu iPhone cho Windows 10/11, viết bằng Rust (trước v0.12.1 tên là "Rust Dynamic Island"). Một notch màu đen dính liền giữa mép trên màn hình (màn hình chính, hoặc màn hình bạn chọn), hai góc trên cong lõm vào mép (`draw::hanging_path`), góc dưới bo 14 khi thu gọn và tròn dần tới 30 khi mở. Lúc nghỉ (không phát nhạc, kể cả nhạc tạm dừng) notch hiện đôi mắt cạnh đồng hồ: mắt dịu dần theo con trỏ chuột, chớp mỗi 2,5–6,5 giây (thỉnh thoảng chớp đôi), cười "^ ^" 1,5 giây sau mỗi hoạt động. Cú chớp dài 240 ms theo đường cong `eyes::blink_curve` (nhắm trong 38 % đầu, mở chậm hơn, smoothstep hai đầu) và vẽ ở tần số quét màn hình; mắt đứng yên thì vòng lặp nghỉ. Kiểu mắt (viên nhộng, tròn, vuông, tắt) và màu (5 màu) chọn ở menu khay → Mắt, lưu ở registry (`EyeStyle`, `EyeColor`). Tâm trạng: ngủ (nét ngang + "z") khi không chạm máy quá 180 giây hoặc từ 0–5 giờ sáng sau 20 giây; lim dim (nửa chiều cao) khi pin ≤ 20 % và chưa sạc; quầng sáng xanh lá khi đang sạc. Nó giãn ra khi có hoạt động và mở thành bảng điều khiển nhỏ khi bấm vào.

- **Nhẹ:** khoảng 40 MB RAM, gần như 0% CPU khi nghỉ. Không dùng GPU, không dùng thư viện giao diện.
- **Hai ngôn ngữ:** English và Tiếng Việt. Mặc định theo ngôn ngữ Windows, đổi trong menu khay → Ngôn ngữ.
- **Không cần admin**, không cài keyboard hook, nên không đụng tới anti-cheat (Vanguard…).

---

## 1. Các trạng thái của island

| Trạng thái | Khi nào | Hiện gì |
|---|---|---|
| **Viên thuốc** | Bình thường | Đồng hồ (hoặc thời gian Pomodoro còn lại); khi có nhạc thì thêm sóng nhạc; rê chuột 350 ms khi có nhạc thì hiện nút ⏮ ⏯ ⏭ (viên thuốc chỉ rộng ra, không bao giờ hẹp lại, và nút giữ tới khi chuột ra xa quá 8 px); chấm cam (mic) / xanh (camera) khi có app đang dùng |
| **Cuộc gọi** | Có app đang dùng mic | Nút mic (bấm để tắt/bật mic) + thời gian đã gọi |
| **Hoạt động** | Vài giây sau một sự kiện | Âm lượng, đổi loa/tai nghe, cắm/rút USB, cắm/rút sạc, Caps Lock, đổi bàn phím, thông báo Windows, V/E của MingKey, ảnh chụp màn hình, điện thoại kết nối, pin Bluetooth yếu |
| **Bảng 8 tab** | Bấm vào island (hoặc kéo island ra khỏi mép hơn 16 px) | Xem mục 2 |
| **Ẩn** | Đang chơi game (toàn màn hình, hoặc game dạng cửa sổ có trong danh sách game của Windows / thư viện Steam), app toàn màn hình khác (phim…), hoặc tự ẩn từ khay | — |

Bấm ra ngoài hoặc bấm vào chỗ trống trong bảng thì island thu lại.

**Chế độ taskbar:** island nằm trong khoảng trống của taskbar ở đáy màn hình. Hoạt động giãn sang ngang ngay trong taskbar, cao bằng viên thuốc, thông báo gọn một dòng, có vạch đếm ngược mảnh ở đáy. Nếu hoạt động rộng ra sẽ đè lên nút của taskbar, cửa sổ island trượt ngang (lò xo `nudge`) vào khoảng trống gần nhất; vị trí các nút (Start, tìm kiếm, app, khay, đồng hồ) đọc bằng UI Automation trên một luồng nền (`taskbar.rs`), quét lại mỗi khi có hoạt động mới. Trên taskbar tối, viên thuốc và hoạt động có nền alpha 1,5/255 (gần như trong suốt nhưng vẫn nhận chuột) nên taskbar thật hiện phía sau. Island đọc một hàng pixel của taskbar (BitBlt, ngay dưới mép trên, cả bề ngang màn hình, mỗi 2 giây; island bị loại khỏi ảnh chụp nên đọc được nền phía sau), lấy trung vị dưới island làm màu chân bảng mở, và 10 px cuối của bảng được phủ màu taskbar theo từng cột 2 px; bảng mở bay lên (lò xo `lift`) sát taskbar, phần dưới kéo dài xuống đáy màn hình, chỗ nối có góc lõm bo 14; thân bảng tô gradient từ màu taskbar sáng thêm 7 % ở trên xuống đúng màu taskbar ở chỗ nối, viền trắng và bóng đen cũng mờ dần về 0 ở chỗ nối. Rê chuột lên island thì có lớp sáng 7 % như nút taskbar. Khi đang phát nhạc, viên thuốc rộng 300 px, có ảnh bìa (hoặc ô nốt nhạc) và dòng lời bài hát hiện tại (không có lời thì tên bài — ca sĩ). Taskbar sáng thì nội dung xám của viên thuốc được đảo sang tối (`draw::invert_grays`) để đọc được trên nền sáng; bảng mở vẫn là thẻ nổi cách taskbar 10 px có bóng đổ. Bảng mở cũng trượt tránh nút taskbar như hoạt động. Bật/tắt bằng nút ở tab Điều khiển nhanh (ghi "Taskbar" khi đang ở mép trên, "Dynamic" khi đang ở taskbar) hoặc menu khay; lưu ở registry (`Taskbar`). Khi chuyển, island co thành chấm, trượt ra khỏi mép hiện tại (lò xo `drop`) rồi bật vào từ mép kia. Lần đầu, island đứng ở khoảng 1/4 bề ngang từ trái (chỗ trống bên trái các icon). Island tự đưa mình lên trên taskbar mỗi khi taskbar được bấm.

**Kéo sang ngang:** nhấn giữ island đang thu gọn rồi kéo trái/phải. Mỗi chế độ lưu vị trí riêng ở registry (`IslandX`, `TaskbarX`); kéo gần giữa thì tự hít vào chính giữa.

**Rê để chuyển trang:** trong bảng mở, để chuột yên trên một icon tab khoảng 0,26 giây là chuyển sang trang đó.

**Lời bài hát trong viên thuốc:** khi đang phát và có lời đồng bộ, viên thuốc hiện ảnh bìa + dòng lời hiện tại, bề rộng = độ dài dòng + 92 px, trong khoảng 200–360 px, lò xo co giãn theo từng dòng. Ở taskbar, không có lời thì hiện tên bài — ca sĩ; ở mép trên thì về đồng hồ + sóng nhạc.

**Cuộn chuột:** cuộn trên island đang thu gọn để chỉnh âm lượng (2 % mỗi nấc). Giữ Shift khi cuộn để chuyển bài (một bài mỗi nấc đầy, cộng dồn cho touchpad).

**Ẩn khỏi ảnh chụp:** mặc định island dùng `WDA_EXCLUDEFROMCAPTURE` nên không lọt vào ảnh chụp, video quay hay chia sẻ màn hình. Menu khay → "Hiện trong ảnh chụp và quay màn hình" chuyển sang `WDA_NONE` (registry `ShowInCapture`); khi đó island ngừng đọc màu taskbar lúc bảng đang mở, vì ảnh đọc được sẽ chứa chính bảng.

**Chữ:** Segoe UI, ký tự không có trong Segoe UI (biểu tượng, emoji trong tên bài hay thông báo) lấy từ Segoe UI Symbol rồi Segoe UI Emoji (vẽ một màu); bỏ qua ký tự nối ZWJ và bộ chọn biến thể emoji.

**Bấm xuyên qua:** giữ Ctrl khi chuột ở trên island (lúc đang thu gọn), island mờ đi và mọi cú bấm đi xuyên xuống cửa sổ phía sau (tab trình duyệt, nút đóng…). Đưa chuột ra khỏi island thì nó hiện lại bình thường.

## 2. Bảng 8 tab

1. **🏠 Chính**
   - Giờ, ngày, % pin (laptop).
   - Pin thiết bị Bluetooth (tai nghe, chuột, bàn phím): máy yếu nhất hiện cạnh ngày, kèm "+N" nếu còn máy khác. Dưới 20 % thì chữ đỏ và island nhắc một lần.
   - Thanh âm lượng cạnh nút ⏮ ⏯ ⏭ (bấm icon loa để tắt tiếng).
   - Bài đang phát kèm ảnh bìa album (đọc qua `BitmapDecoder`, cắt vuông 96 px, thử lại vài lần nếu app đặt ảnh muộn), lời bài hát chạy theo nhạc, thanh tiến độ.
   - Nút ⏮ ⏯ ⏭. Chạy với mọi app phát nhạc có báo cho Windows: Spotify, trình duyệt, YouTube Music…
2. **☀️ Thời tiết + lịch**
   - Nhiệt độ, tình trạng trời, nơi bạn ở, cao/thấp trong ngày.
   - Vị trí: `Geolocator` của Windows (chấp nhận bản định vị cũ tối đa 10 phút, chờ tối đa 15 giây), tên phường / quận từ Nominatim (bỏ tiền tố "Phường", "Quận"…; chỉ hỏi lại khi máy dời quá ~1 km). Định vị tắt hoặc không có kết quả thì dùng ip-api.com.
   - Lịch tháng, tuần bắt đầu từ thứ hai, đánh dấu hôm nay.
3. **🎚️ Điều khiển nhanh**
   - Âm lượng: kéo thanh trượt, bấm icon loa để tắt tiếng.
   - Độ sáng màn hình: chỉ với màn rời hỗ trợ DDC/CI.
   - Tắt mic.
   - Chế độ tối/sáng của Windows.
   - Chụp màn hình: lưu PNG vào `Pictures\Screenshots` và copy vào clipboard.
   - Quay màn hình: mở trình quay của Snipping Tool (Win + Shift + R).
   - Pomodoro: 25 phút tập trung rồi 5 phút nghỉ, viên thuốc đếm ngược, island báo khi hết mỗi phiên. Bấm lần nữa để dừng.
   - Taskbar / Dynamic: chuyển island giữa mép trên và taskbar (nút ghi chế độ sẽ chuyển sang).
4. **📋 Clipboard**
   - 7 mục gần nhất (`clip::MAX_ITEMS`), chữ hoặc ảnh. Ảnh đọc từ `CF_DIB`, giữ tối đa 2 ảnh chưa ghim trong RAM, hình nhỏ 48 px cắt vuông giữa. Vạch màu: chữ xanh dương, ảnh xanh lá, ghim hồng.
   - Bấm một dòng để copy lại. Nhấn giữ: sau 0,18 giây dòng đầy dần, tới 0,65 giây thì copy, thu island và gửi Ctrl+V vào app đang ở trước.
   - Ghim: tối đa 5, luôn nằm trên cùng, không bị "Xoá hết". Chữ đã ghim lưu ở registry `ClipPins` (ngăn cách bằng U+001E); ảnh ghim chỉ giữ tới khi tắt app.
   - Mục chưa ghim chỉ nằm trong RAM.
   - Bỏ qua nội dung mà trình quản lý mật khẩu đánh dấu riêng tư.
5. **📁 Kệ file**
   - Thả file vào island để để tạm, rồi kéo ra Explorer, Discord, trình duyệt…
   - Chỉ lưu đường dẫn, tối đa 8 file. Di chuột lên file để hiện nút ✕ xoá, nút "Xoá hết" để dọn cả kệ.
6. **📱 Điện thoại**
   - Bật lên rồi quét QR bằng camera điện thoại. Điện thoại phải chung Wi-Fi với máy tính.
   - Trang web trên điện thoại có:
     - bàn di chuột: chạm để click, 2 ngón để cuộn;
     - nút chuột phải;
     - ô gõ chữ (gõ được tiếng Việt);
     - phím Enter / Esc / Tab / Alt+Tab / mũi tên;
     - nút nhạc và âm lượng;
     - danh sách file trên kệ để tải về điện thoại.
7. **🔍 Hỏi nhanh**
   - Bấm vào ô rồi gõ, Enter để hỏi, Esc để thôi. Lúc gõ island tạm nhận bàn phím (bỏ `WS_EX_NOACTIVATE`).
   - Trả lời tại chỗ: giờ, ngày; phép tính (+ - * / ^ %, ngoặc, "của", "x", "÷", dấu phẩy thập phân hoặc phân cách hàng nghìn); đổi tiền (USD, VND, EUR, JPY, KRW, CNY, GBP, THB, SGD, AUD, TWD, hậu tố k / tr).
   - Câu khác: mở tìm kiếm Google trong trình duyệt.
8. **✅ Nhắc việc** (`remind.rs`)
   - Báo thức hằng ngày: mặc định bật lúc 23:00 với nhãn "Đánh răng" (registry `AlarmOn`, `AlarmTime` tính bằng phút sau nửa đêm). Nút − / + đổi 5 phút một lần. Đúng phút đó island hiện hoạt động Báo thức và phát `%WINDIR%\Media\Alarm01.wav` lặp lại (`PlaySoundW`); bấm island để tắt, tự dừng sau 60 giây. Mỗi ngày chỉ kêu một lần.
   - Nhắc nghỉ mắt: Tắt / 30 / 45 / 60 phút (`BreakEvery`). Đếm thời gian dùng máy liền; rời máy quá 5 phút (`idle_secs`) thì đếm lại.
   - Việc cần làm: tối đa 30 việc, lưu ở `Todos` (mỗi dòng "1\t" hoặc "0\t" rồi chữ). Việc chưa xong đứng trước.
9. **⚙️ Cài đặt** (nút bánh răng cuối thanh tab)
   - Kích thước: 100 / 115 / 130 / 150 % (mặc định 115 %, registry `UiScale`). Nhân thẳng vào tỉ lệ DPI của canvas nên mọi thứ (chữ, bảng, viên thuốc) to lên, đổi là áp dụng ngay. Ở chế độ taskbar, tỉ lệ bị giới hạn để viên thuốc vẫn nằm gọn trong taskbar (taskbar 48 px thì tối đa khoảng 123 %).
   - Notch gọn khi nghỉ (registry `Minimal`): lúc nghỉ viên thuốc chỉ rộng 72 px với đôi mắt, không có đồng hồ.
   - Ngôn ngữ: English / Tiếng Việt.
   - Vị trí: mép trên / taskbar (có animation chuyển như nút ở tab Điều khiển nhanh). Trái / Giữa / Phải đặt độ lệch bằng −¼, 0, +¼ bề ngang màn hình, island trượt tới bằng lò xo `nudge`. "Khoá vị trí" (`DragLock`) chặn kéo ngang, vẫn kéo xuống để mở được.
   - Công tắc: hiện thông báo, khởi động cùng Windows, hiện khi chụp / quay màn hình.
   - Kiểu mắt (viên nhộng, tròn, vuông, tắt) và 5 màu mắt.
   - Phiên bản: số bản đang chạy, hoặc nút xanh "Tải bản vX" khi `update.rs` thấy bản mới.
   - Trang này và menu khay cùng gọi `apply_setting`, nên đổi ở đâu cũng giống nhau. Chọn màn hình vẫn ở menu khay.

## 3. Menu khay hệ thống

- **Bấm trái:** ẩn/hiện island.
- **Bấm phải:** mở menu gồm
  - Ẩn island
  - Hiện thông báo
  - Đặt island trong taskbar
  - Hiện trong ảnh chụp và quay màn hình
  - Khởi động cùng Windows
  - Màn hình (chỉ hiện khi có nhiều màn hình): chọn island nằm trên màn hình nào
  - Mắt: kiểu (viên nhộng, tròn, vuông, tắt) và màu
  - Ngôn ngữ (English / Tiếng Việt)
  - Thoát

Hầu hết các mục này cũng có trong trang **Cài đặt** (nút bánh răng trong island), kèm thêm kích thước, vị trí Trái / Giữa / Phải, khoá vị trí và notch gọn. Riêng chọn màn hình chỉ có ở menu khay.

Cài đặt lưu ở `HKCU\Software\RustDynamicIsland` (giữ tên khoá cũ để không mất cài đặt). Mục khởi động cùng Windows tên `mig` trong khoá Run; lần chạy đầu sau khi đổi tên, app chuyển mục cũ `Dynamic Island` sang tên mới.

## 4. Quyền riêng tư và mạng

| Tính năng | Gửi gì | Tới đâu |
|---|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài | lrclib.net |
| Đổi tiền (Hỏi nhanh) | Mã tiền tệ gốc, không gửi số tiền; tỷ giá giữ 6 giờ | open.er-api.com |
| Tìm kiếm (Hỏi nhanh) | Câu hỏi bạn gõ, chỉ khi bấm Enter và không trả lời được tại chỗ | Google, mở trong trình duyệt |
| Thời tiết | Toạ độ từ định vị Windows (làm tròn 4 chữ số); khi tắt định vị: địa chỉ IP, toạ độ thành phố | open-meteo.com, nominatim.openstreetmap.org (tên phường / quận); ip-api.com khi tắt định vị |
| Remote điện thoại | Không gửi ra Internet | Chỉ trong mạng nội bộ |
| Kiểm tra bản mới | Không gửi gì về bạn; lúc mở app và mỗi 12 giờ | api.github.com |

Về remote điện thoại:
- Server mặc định tắt. Mỗi lần bật tạo một mã khoá ngẫu nhiên mới; thiếu mã thì bị từ chối (lỗi 403).
- Tắt app hoặc bấm "Tắt" là server dừng.
- Lần đầu bật, Windows Firewall sẽ hỏi: chỉ cho phép mạng **Private**.

Chữ đã ghim trong clipboard được lưu ở registry của máy (HKCU). Clipboard và kệ file không bao giờ rời khỏi máy, trừ khi bạn tự tải file về điện thoại.

## 5. Giới hạn đã biết

- **Nhận diện game** dựa vào cửa sổ toàn màn hình, danh sách game của Windows và thư viện Steam. Game dạng cửa sổ không có trong hai danh sách đó thì island vẫn hiện.
- **Độ sáng** chỉ chỉnh được màn rời có DDC/CI. Màn laptop chưa hỗ trợ.
- **Lời bài hát** chỉ có khi LRCLIB có bản đồng bộ theo thời gian.
- **Chưa ký số:** file cài chưa được ký nên Windows SmartScreen sẽ cảnh báo lần đầu.

## 6. Kiến trúc

```
              ┌───────────── luồng giao diện (main.rs) ─────────────┐
 sys.rs  ───▶ │ vòng lặp khung hình: DwmFlush khi động, 30 fps cho   │
 audio.rs ──▶ │ sóng nhạc, 60 ms khi nghỉ → lò xo → panel.rs vẽ →    │ ──▶ UpdateLayeredWindow
 notify.rs ─▶ │ tiny-skia canvas → DIB BGRA; eyes.rs vẽ đôi mắt       │
 lyrics.rs ─▶ │ chuột: hit-rect ghi lại lúc vẽ                       │
 weather.rs ▶ │ ask.rs (Hỏi nhanh), remind.rs (báo thức, nhắc việc)  │
 taskbar.rs ▶ └──────────────────────────────────────────────────────┘
 controls.rs (DDC), bt.rs (SetupAPI), monitors.rs (chọn màn hình), update.rs (GitHub),
 remote.rs (TCP + WebSocket), shelf.rs (OLE drag-drop)
```

- **Cửa sổ:** Win32 layered window (`WS_EX_LAYERED | TOPMOST | TOOLWINDOW | NOACTIVATE`). Alpha theo từng pixel, vùng trong suốt click xuyên qua được.
- **Vẽ:** bằng CPU với `tiny-skia`. Chữ dùng `ab_glyph` với font Segoe UI; icon lấy từ font Segoe Fluent Icons của Windows.
- **Animation:** lò xo (độ cứng 380, giảm chấn 30), chia bước cố định 1/480 s. Nội dung cũ mờ đi rồi nội dung mới hiện lên.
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
- **Giao tiếp giữa các luồng:** các luồng gửi sự kiện qua kênh, rồi `PostMessage` đánh thức luồng giao diện.

| File | Nội dung |
|---|---|
| `src/main.rs` | Cửa sổ, vòng lặp, trạng thái, chuột, animation |
| `src/panel.rs` | Vẽ bảng 8 tab, trang Cài đặt, Hỏi nhanh, Nhắc việc, viên thuốc cuộc gọi |
| `src/draw.rs` | Canvas: hình, chữ, icon |
| `src/i18n.rs` | Chữ EN / VI, ngày tháng |
| `src/sys.rs` | Giờ, pin, nhạc, mic/camera |
| `src/audio.rs` | Âm lượng, loa, mic |
| `src/notify.rs` | Thông báo Windows |
| `src/lyrics.rs` | Lời bài hát LRCLIB |
| `src/weather.rs` | Thời tiết Open-Meteo, định vị Windows + Nominatim |
| `src/net.rs` | HTTP GET qua WinHTTP |
| `src/clip.rs` | Đọc / ghi clipboard |
| `src/shelf.rs` | Kệ file (kéo thả vào / ra) |
| `src/controls.rs` | Độ sáng, chế độ tối, chụp / quay màn hình |
| `src/remote.rs` | Server + trang web cho điện thoại |
| `src/input.rs` | Giả lập chuột / phím (SendInput) |
| `src/bt.rs` | Pin thiết bị Bluetooth |
| `src/monitors.rs` | Chọn màn hình cho island |
| `src/taskbar.rs` | Vị trí các nút trên taskbar (UI Automation) |
| `src/eyes.rs` | Đôi mắt: kiểu, màu, đường cong chớp, tâm trạng |
| `src/ask.rs` | Hỏi nhanh: phép tính, đổi tiền, tìm kiếm web |
| `src/remind.rs` | Báo thức, nhắc nghỉ mắt, việc cần làm |
| `src/update.rs` | Kiểm tra bản mới (GitHub releases) |
| `build.rs` | Gắn `assets/mig.ico` vào exe bằng rc.exe |
| `src/tray.rs` | Icon khay + menu |
| `src/reg.rs` | Registry: cài đặt, khởi động cùng Windows, mic/camera |
| `src/events.rs` | Sự kiện giữa các luồng, log debug |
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
| `ISLAND_SNAP=<file.png>` | Lưu ảnh những gì island đang hiện |

## 8. Lịch sử phiên bản

Chi tiết từng bản nằm trong [CHANGELOG.md](CHANGELOG.md).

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
