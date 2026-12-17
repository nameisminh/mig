# mig

<p align="right"><b>Tiếng Việt</b> · <a href="README.en.md">English</a></p>

**Một "Dynamic Island" kiểu iPhone cho Windows 11.** Viết bằng Rust, vẽ bằng CPU, file cài chỉ khoảng **4 MB**, khoảng 50 MB RAM và gần như không tốn CPU lúc nghỉ. Giao diện **tiếng Việt và tiếng Anh**.

<p align="center">
  <img src="docs/screenshots/island-music.png" width="820" alt="mig đang phát nhạc: ảnh bìa, lời bài hát, thanh tua dạng sóng">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Tải mig-Setup.exe</b></a> ·
  <a href="CHANGELOG.md">Những gì mới</a> ·
  <a href="OVERVIEW.md">Tổng quan đầy đủ</a>
</p>

---

## Ảnh chụp

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/island-stats.png" alt="Thống kê thời gian dùng"><p align="center"><b>Thống kê</b> · thời gian dùng từng app, có icon thật</p></td>
    <td width="50%"><img src="docs/screenshots/island-ai.png" alt="AI và mạng xã hội"><p align="center"><b>AI và mạng xã hội</b> · bấm một ô là mở trang</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-widgets.png" alt="Widget Hiệu năng"><p align="center"><b>Widget</b> · CPU, RAM, GPU, ổ đĩa, mạng và app đang chạy</p></td>
    <td><img src="docs/screenshots/island-controls.png" alt="Điều khiển nhanh"><p align="center"><b>Điều khiển nhanh</b> · âm lượng, độ sáng, quay màn hình, copy chữ</p></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/island-nap.png" width="420" alt="Island thu nhỏ thành đôi mắt">
  <br><sub>Không dùng một lúc, island thu lại thành đôi mắt nhỏ ló ra ở mép trên. Chỉ chuột hoặc bấm là hiện lại.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/settings-general.png" width="820" alt="Cửa sổ Cài đặt">
  <br><sub>Cửa sổ Cài đặt kiểu Windows 11, nền kính mờ: mở giữa màn hình, kéo đi đâu cũng được, thu nhỏ xuống taskbar</sub>
</p>

<details>
<summary>Thêm ảnh: trang Giao diện với 10 chủ đề</summary>
<p align="center"><img src="docs/screenshots/settings-look.png" width="820" alt="Trang Giao diện"></p>
</details>

## Có gì trong mig

**Trên island thu gọn**
- Đôi mắt phát sáng chớp, liếc theo chuột, ngủ khi bạn rời máy; đang phát nhạc thì hiện bìa, **lời bài hát chạy theo nhạc**, giờ và thời tiết.
- **Tự thu nhỏ khi không dùng:** island co lại thành một viên nhỏ chỉ có đôi mắt ở mép trên. Chỉ chuột hoặc bấm vào là hiện ra, bấm thêm lần nữa mới mở bảng.
- Chấm cam khi có app dùng micro, chấm xanh khi dùng camera.
- Thông báo, âm lượng, báo thức, file tải xong… hiện lên một lát rồi thu lại.
- **Vạch nhỏ khi toàn màn hình hoặc lướt web:** island thu thành một vạch mảnh ở mép, rê chuột lên mới mở xuống. Bật/tắt riêng cho từng app.

**Bấm vào island: một hàng tab**
- 🏠 **Chính:** trình phát nhạc rộng, lời bài hát karaoke, tua bằng thanh sóng, app ghim.
- ☀️ **Thời tiết và lịch.**
- 🎚️ **Điều khiển nhanh:** âm lượng, độ sáng, tắt mic, chụp và **quay màn hình có tiếng** (MP4), **copy chữ trên màn hình** (OCR, đọc được tiếng Việt có dấu), hẹn giờ.
- 📋 **Clipboard:** các mục copy gần đây, ghim, kéo ra thả vào app khác.
- 📁 **Kệ file:** kéo file thả vào island để cất, kéo ra chỗ khác, **đổi định dạng** ảnh / video / nhạc / PDF.
- 📱 **Điện thoại làm remote:** quét QR là dùng; chuột, bàn phím, nhạc, gửi file hai chiều. Chạy được cả khi khác mạng.
- 🔎 **Hỏi nhanh:** phép tính, đổi tiền, dịch, tìm kiếm.
- 🤖 **AI và mạng xã hội:** ChatGPT, Claude, Gemini, Perplexity, Copilot, Grok, DeepSeek… cùng Facebook, Messenger, Instagram, TikTok, YouTube, X, Threads, Zalo, Discord, Telegram, Reddit… mỗi trang một ô có icon, bấm là mở.
- ⏰ **Nhắc việc:** tới 5 báo thức, Pomodoro, nhắc nghỉ mắt, danh sách việc.
- 🧩 **Widget:** CPU, RAM, GPU, mạng, ping, app đang chạy kèm icon, đếm ngược, giờ thế giới, uống nước…
- 📊 **Thống kê:** hôm nay, 7 ngày hoặc 30 ngày, biểu đồ theo ngày, app dùng nhiều nhất kèm icon và thời gian chạy nền.

**Giao diện**
- Cửa sổ Cài đặt kiểu Windows 11, **nền kính mờ** mặc định (đổi sang nền đặc trong Cài đặt → Chung).
- 10 chủ đề, trong đó có **Tự chỉnh**: chọn màu hai bên và độ sáng, nền chuyển màu từ trái sang phải.
- Nền island lấy màu ảnh bìa, ảnh bìa mờ, dải màu vẽ sẵn hoặc **tới 6 ảnh của bạn**.
- Hiệu ứng nhạc theo nhịp: ánh nền, cực quang, cột EQ, lấp lánh.
- Đặt ở mép trên màn hình hoặc **nằm trong taskbar**; kéo sang trái / phải; chọn màn hình.

**Khác**
- Hiện bài đang nghe lên **Discord**.
- Pin tai nghe, chuột, bàn phím Bluetooth.
- Tự ẩn khi chơi game toàn màn hình; không lọt vào ảnh chụp, video quay hay buổi chia sẻ màn hình.
- Không cài keyboard hook, nên không đụng tới anti-cheat.

## Cài đặt

1. Tải `mig-Setup.exe` ở trang [Releases](../../releases/latest).
2. Chạy file setup. Không cần quyền admin.
   - File chưa được ký số nên Windows có thể hiện **"Windows protected your PC"**. Bấm **More info → Run anyway**.
3. Bộ cài cho chọn: tự chạy khi mở máy (bật sẵn), tạo shortcut ngoài Desktop.

**Gỡ cài đặt:** mở thư mục cài mig (`%LOCALAPPDATA%\Programs\mig`) rồi chạy **Uninstall mig**, hoặc vào **Settings → Apps → mig → Uninstall**.

**Copy chữ tiếng Việt có dấu:** gói đọc chữ tiếng Việt (Tesseract, khoảng 21 MB) không nằm trong file cài, để file cài nhỏ. mig tự tải gói này lần đầu bạn copy chữ, hoặc bạn bấm **Tải tiếng Việt** trong Cài đặt → Quay màn hình.

### Dùng điện thoại ở mọi mạng (không cần chung Wi-Fi)

Bật remote điện thoại là dùng được cả khi điện thoại ở mạng khác (4G, Wi-Fi khác), không phải cài gì: mig nối sẵn tới một relay chung trên Cloudflare. Ở tab **Điện thoại**, dòng **Qua internet** hiện chấm xanh "mọi mạng" là xong; quét mã QR bằng điện thoại.

Ở nhà, app vẫn đi thẳng qua Wi-Fi cho nhanh; ra ngoài thì tự chuyển qua relay. Mỗi máy có phòng và mã khoá ngẫu nhiên riêng. Relay chỉ chuyển tiếp, máy tính vẫn kiểm tra mã như cũ. Kết nối tới relay là HTTPS, nhưng về lý thuyết người giữ relay đọc được nội dung đi qua nó, nên đừng chia sẻ địa chỉ QR. Gạt **Qua internet** để tắt (chỉ dùng chung Wi-Fi); bấm **Mã mới** để đổi mã.

Muốn dùng relay của riêng bạn (miễn phí, làm một lần):
1. Tạo tài khoản [Cloudflare](https://dash.cloudflare.com/sign-up) và cài [Node.js](https://nodejs.org).
2. Mở terminal trong thư mục `relay` của mã nguồn, chạy `npx wrangler login` rồi `npx wrangler deploy`.
3. Lệnh cuối in ra địa chỉ `https://mig-relay.<tên>.workers.dev`. Thoát mig, thêm dòng `RelayUrl=<địa chỉ đó>` vào `%APPDATA%\mig\settings.ini` rồi mở lại.

## Quyền riêng tư

mig không có tài khoản, không theo dõi. Dữ liệu chỉ ra ngoài cho các việc sau:

| Khi nào | Gửi gì, tới đâu |
|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài tới [lrclib.net](https://lrclib.net) |
| Thời tiết | Toạ độ (từ định vị Windows, nếu bạn bật) tới [open-meteo.com](https://open-meteo.com) và [Nominatim](https://nominatim.openstreetmap.org). Tắt định vị thì đoán thành phố theo IP qua [ip-api.com](https://ip-api.com) |
| Đổi tiền (tab Hỏi) | Mã tiền tệ gốc tới [open.er-api.com](https://open.er-api.com); số tiền không gửi đi |
| Dịch, tìm kiếm (tab Hỏi) | Chữ cần dịch tới Google Dịch, câu tìm kiếm mở bằng Google, chỉ khi bạn bấm Enter |
| Tab AI | Tên miền các trang AI và mạng xã hội tới dịch vụ favicon của Google, một lần, để lấy icon |
| Copy chữ tiếng Việt | Tải gói Tesseract từ GitHub, một lần |
| Remote qua internet | Lưu lượng remote đi qua relay (xem trên) |
| Thông báo điện thoại (khi bạn bật trong app mig) | Tên app, người gửi, nội dung thông báo và câu trả lời bạn gõ, đi thẳng từ điện thoại tới máy tính **trong cùng Wi-Fi**; không bao giờ qua relay |
| Kiểm tra bản mới | Hỏi [api.github.com](https://api.github.com) bản mới nhất, lúc mở app và mỗi 12 giờ |
| Discord (khi bật) | Tên bài, ca sĩ, ảnh bìa tới Discord trên máy bạn; tên bài và ca sĩ tới [iTunes Search](https://itunes.apple.com) và YouTube để tìm ảnh bìa và video |

**Thống kê thời gian dùng** (tên app và thời gian) chỉ lưu trên máy bạn, trong `%APPDATA%\mig\usage.json`, không gửi đi đâu.

## Yêu cầu

- Windows 11, 64-bit.
- Windows 10 chưa được hỗ trợ: mig chưa được thử trên đó, nên có thể chạy sai hoặc không chạy.

## Build từ mã nguồn

Cần [Rust](https://rustup.rs). Muốn build bộ cài thì cần thêm [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release
.\target\release\mig.exe
# bộ cài -> installer\Output\mig-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

**Cách hoạt động:**
- Một cửa sổ Win32 layered (`UpdateLayeredWindow`), trong suốt theo từng pixel.
- Vẽ bằng CPU với [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia); chữ vẽ bằng [`ab_glyph`](https://github.com/alexheretic/ab-glyph). Không dùng GPU hay thư viện giao diện.
- Nhạc lấy từ Media Transport Controls của Windows, qua crate [`windows`](https://github.com/microsoft/windows-rs).

Bản đồ mã nguồn từng file có trong [OVERVIEW.md](OVERVIEW.md).

## Góp ý / báo lỗi

Mở [Issue](../../issues) kèm:
- ảnh chụp màn hình (bật "Hiện trong ảnh chụp" trong Cài đặt → Chung để island lọt vào ảnh);
- phiên bản Windows;
- độ phân giải và mức scale màn hình.
