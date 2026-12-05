# Tổng quan — Rust Dynamic Island v0.9.0

Dynamic Island kiểu iPhone cho Windows 10/11, viết bằng Rust. Một notch màu đen dính liền giữa mép trên màn hình (màn hình chính, hoặc màn hình bạn chọn), hai góc trên cong lõm vào mép (`draw::hanging_path`), góc dưới bo 14 khi thu gọn và tròn dần tới 30 khi mở. Lúc nghỉ (không phát nhạc, kể cả nhạc tạm dừng) notch hiện đôi mắt cạnh đồng hồ: mắt dịu dần theo con trỏ chuột, chớp mỗi 2,5–6,5 giây (thỉnh thoảng chớp đôi), cười "^ ^" 1,5 giây sau mỗi hoạt động; khi mắt đang chuyển động vòng lặp chạy 30 khung/giây, còn lại đứng yên. Nó giãn ra khi có hoạt động và mở thành bảng điều khiển nhỏ khi bấm vào.

- **Nhẹ:** khoảng 40 MB RAM, gần như 0% CPU khi nghỉ. Không dùng GPU, không dùng thư viện giao diện.
- **Hai ngôn ngữ:** English và Tiếng Việt. Mặc định theo ngôn ngữ Windows, đổi trong menu khay → Ngôn ngữ.
- **Không cần admin**, không cài keyboard hook, nên không đụng tới anti-cheat (Vanguard…).

---

## 1. Các trạng thái của island

| Trạng thái | Khi nào | Hiện gì |
|---|---|---|
| **Viên thuốc** | Bình thường | Đồng hồ; khi có nhạc thì thêm sóng nhạc; chấm cam (mic) / xanh (camera) khi có app đang dùng |
| **Cuộc gọi** | Có app đang dùng mic | Nút mic (bấm để tắt/bật mic) + thời gian đã gọi |
| **Hoạt động** | Vài giây sau một sự kiện | Âm lượng, đổi loa/tai nghe, cắm/rút USB, cắm/rút sạc, Caps Lock, đổi bàn phím, thông báo Windows, V/E của MingKey, ảnh chụp màn hình, điện thoại kết nối, pin Bluetooth yếu |
| **Bảng 6 tab** | Bấm vào island | Xem mục 2 |
| **Ẩn** | Đang chơi game (toàn màn hình, hoặc game dạng cửa sổ có trong danh sách game của Windows / thư viện Steam), app toàn màn hình khác (phim…), hoặc tự ẩn từ khay | — |

Bấm ra ngoài hoặc bấm vào chỗ trống trong bảng thì island thu lại.

**Chế độ taskbar:** island nằm trong khoảng trống của taskbar ở đáy màn hình. Hoạt động giãn sang ngang ngay trong taskbar, cao bằng viên thuốc, thông báo gọn một dòng, có vạch đếm ngược mảnh ở đáy. Nếu hoạt động rộng ra sẽ đè lên nút của taskbar, cửa sổ island trượt ngang (lò xo `nudge`) vào khoảng trống gần nhất; vị trí các nút (Start, tìm kiếm, app, khay, đồng hồ) đọc bằng UI Automation trên một luồng nền (`taskbar.rs`), quét lại mỗi khi có hoạt động mới. Trên taskbar tối, viên thuốc và hoạt động có nền alpha 1,5/255 (gần như trong suốt nhưng vẫn nhận chuột) nên taskbar thật hiện phía sau. Island đọc một hàng pixel của taskbar (BitBlt, ngay dưới mép trên, cả bề ngang màn hình, mỗi 2 giây; island bị loại khỏi ảnh chụp nên đọc được nền phía sau), lấy trung vị dưới island làm màu chân bảng mở, và 10 px cuối của bảng được phủ màu taskbar theo từng cột 2 px; bảng mở bay lên (lò xo `lift`) sát taskbar, phần dưới kéo dài xuống đáy màn hình, chỗ nối có góc lõm bo 14; thân bảng tô gradient từ màu taskbar sáng thêm 7 % ở trên xuống đúng màu taskbar ở chỗ nối, viền trắng và bóng đen cũng mờ dần về 0 ở chỗ nối. Rê chuột lên island thì có lớp sáng 7 % như nút taskbar. Taskbar sáng thì giữ viên thuốc đen và thẻ nổi cách taskbar 10 px có bóng đổ. Bảng mở cũng trượt tránh nút taskbar như hoạt động. Bật/tắt bằng nút ở tab Điều khiển nhanh (ghi "Taskbar" khi đang ở mép trên, "Dynamic" khi đang ở taskbar) hoặc menu khay; lưu ở registry (`Taskbar`). Khi chuyển, island co thành chấm, trượt ra khỏi mép hiện tại (lò xo `drop`) rồi bật vào từ mép kia. Lần đầu, island đứng ở khoảng 1/4 bề ngang từ trái (chỗ trống bên trái các icon). Island tự đưa mình lên trên taskbar mỗi khi taskbar được bấm.

**Kéo sang ngang:** nhấn giữ island đang thu gọn rồi kéo trái/phải. Mỗi chế độ lưu vị trí riêng ở registry (`IslandX`, `TaskbarX`); kéo gần giữa thì tự hít vào chính giữa.

**Ẩn khỏi ảnh chụp:** island dùng `WDA_EXCLUDEFROMCAPTURE` nên không lọt vào ảnh chụp, video quay hay chia sẻ màn hình.

**Bấm xuyên qua:** giữ Ctrl khi chuột ở trên island (lúc đang thu gọn), island mờ đi và mọi cú bấm đi xuyên xuống cửa sổ phía sau (tab trình duyệt, nút đóng…). Đưa chuột ra khỏi island thì nó hiện lại bình thường.

## 2. Bảng 6 tab

1. **🏠 Chính**
   - Giờ, ngày, % pin (laptop).
   - Pin thiết bị Bluetooth (tai nghe, chuột, bàn phím): máy yếu nhất hiện cạnh ngày, kèm "+N" nếu còn máy khác. Dưới 20 % thì chữ đỏ và island nhắc một lần.
   - Bài đang phát, lời bài hát chạy theo nhạc, thanh tiến độ.
   - Nút ⏮ ⏯ ⏭. Chạy với mọi app phát nhạc có báo cho Windows: Spotify, trình duyệt, YouTube Music…
2. **☀️ Thời tiết + lịch**
   - Nhiệt độ, tình trạng trời, thành phố, cao/thấp trong ngày.
   - Lịch tháng, tuần bắt đầu từ thứ hai, đánh dấu hôm nay.
3. **🎚️ Điều khiển nhanh**
   - Âm lượng: kéo thanh trượt, bấm icon loa để tắt tiếng.
   - Độ sáng màn hình: chỉ với màn rời hỗ trợ DDC/CI.
   - Tắt mic.
   - Chế độ tối/sáng của Windows.
   - Chụp màn hình: lưu PNG vào `Pictures\Screenshots` và copy vào clipboard.
   - Quay màn hình: mở trình quay của Snipping Tool (Win + Shift + R).
   - Taskbar / Dynamic: chuyển island giữa mép trên và taskbar (nút ghi chế độ sẽ chuyển sang).
4. **📋 Clipboard**
   - 7 đoạn chữ copy gần nhất. Bấm một dòng để copy lại.
   - Chỉ giữ trong RAM.
   - Bỏ qua nội dung mà trình quản lý mật khẩu đánh dấu riêng tư.
5. **📁 Kệ file**
   - Thả file vào island để để tạm, rồi kéo ra Explorer, Discord, trình duyệt…
   - Chỉ lưu đường dẫn, tối đa 8 file. Di chuột lên file để hiện nút ✕ xoá.
6. **📱 Điện thoại**
   - Bật lên rồi quét QR bằng camera điện thoại. Điện thoại phải chung Wi-Fi với máy tính.
   - Trang web trên điện thoại có:
     - bàn di chuột: chạm để click, 2 ngón để cuộn;
     - nút chuột phải;
     - ô gõ chữ (gõ được tiếng Việt);
     - phím Enter / Esc / Tab / Alt+Tab / mũi tên;
     - nút nhạc và âm lượng;
     - danh sách file trên kệ để tải về điện thoại.

## 3. Menu khay hệ thống

- **Bấm trái:** ẩn/hiện island.
- **Bấm phải:** mở menu gồm
  - Ẩn island
  - Hiện thông báo
  - Đặt island trong taskbar
  - Màn hình (chỉ hiện khi có nhiều màn hình): chọn island nằm trên màn hình nào
  - Khởi động cùng Windows
  - Ngôn ngữ (English / Tiếng Việt)
  - Thoát

Cài đặt lưu ở `HKCU\Software\RustDynamicIsland`.

## 4. Quyền riêng tư và mạng

| Tính năng | Gửi gì | Tới đâu |
|---|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài | lrclib.net |
| Thời tiết | Địa chỉ IP (để biết thành phố), toạ độ thành phố | ip-api.com, open-meteo.com |
| Remote điện thoại | Không gửi ra Internet | Chỉ trong mạng nội bộ |

Về remote điện thoại:
- Server mặc định tắt. Mỗi lần bật tạo một mã khoá ngẫu nhiên mới; thiếu mã thì bị từ chối (lỗi 403).
- Tắt app hoặc bấm "Tắt" là server dừng.
- Lần đầu bật, Windows Firewall sẽ hỏi: chỉ cho phép mạng **Private**.

Clipboard và kệ file không bao giờ rời khỏi máy, trừ khi bạn tự tải file về điện thoại.

## 5. Giới hạn đã biết

- **Game toàn màn hình độc quyền** (exclusive fullscreen) sẽ che island. Chế độ borderless thì vẫn thấy.
- **Độ sáng** chỉ chỉnh được màn rời có DDC/CI. Màn laptop chưa hỗ trợ.
- **Lời bài hát** chỉ có khi LRCLIB có bản đồng bộ theo thời gian.
- **Chưa ký số:** file cài chưa được ký nên Windows SmartScreen sẽ cảnh báo lần đầu.

## 6. Kiến trúc

```
              ┌───────────── luồng giao diện (main.rs) ─────────────┐
 sys.rs  ───▶ │ vòng lặp khung hình: DwmFlush khi động, 30 fps cho   │
 audio.rs ──▶ │ sóng nhạc, 60 ms khi nghỉ → lò xo → panel.rs vẽ →    │ ──▶ UpdateLayeredWindow
 notify.rs ─▶ │ tiny-skia canvas → DIB BGRA                          │
 lyrics.rs ─▶ │ chuột: hit-rect ghi lại lúc vẽ                       │
 weather.rs ▶ └──────────────────────────────────────────────────────┘
 controls.rs (DDC), bt.rs (SetupAPI), remote.rs (TCP + WebSocket), shelf.rs (OLE drag-drop)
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
  - server remote: `std::net` + `tungstenite`, QR bằng `qrcodegen`.
- **Giao tiếp giữa các luồng:** các luồng gửi sự kiện qua kênh, rồi `PostMessage` đánh thức luồng giao diện.

| File | Nội dung |
|---|---|
| `src/main.rs` | Cửa sổ, vòng lặp, trạng thái, chuột, animation |
| `src/panel.rs` | Vẽ bảng 6 tab, viên thuốc cuộc gọi |
| `src/draw.rs` | Canvas: hình, chữ, icon |
| `src/i18n.rs` | Chữ EN / VI, ngày tháng |
| `src/sys.rs` | Giờ, pin, nhạc, mic/camera |
| `src/audio.rs` | Âm lượng, loa, mic |
| `src/notify.rs` | Thông báo Windows |
| `src/lyrics.rs` | Lời bài hát LRCLIB |
| `src/weather.rs` | Thời tiết Open-Meteo |
| `src/net.rs` | HTTP GET qua WinHTTP |
| `src/clip.rs` | Đọc / ghi clipboard |
| `src/shelf.rs` | Kệ file (kéo thả vào / ra) |
| `src/controls.rs` | Độ sáng, chế độ tối, chụp / quay màn hình |
| `src/remote.rs` | Server + trang web cho điện thoại |
| `src/input.rs` | Giả lập chuột / phím (SendInput) |
| `src/bt.rs` | Pin thiết bị Bluetooth |
| `src/monitors.rs` | Chọn màn hình cho island |
| `src/taskbar.rs` | Vị trí các nút trên taskbar (UI Automation) |
| `src/tray.rs` | Icon khay + menu |
| `src/reg.rs` | Registry: cài đặt, khởi động cùng Windows, mic/camera |
| `src/events.rs` | Sự kiện giữa các luồng, log debug |
| `installer/setup.iss` | Bộ cài Inno Setup |

## 7. Build và debug

```powershell
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss   # -> installer\Output\DynamicIsland-Setup.exe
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
