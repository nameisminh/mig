# mig

<p align="right"><b>English</b> · <a href="#tieng-viet">Tiếng Việt</a></p>

**A Dynamic Island for Windows 11.** Music with synced lyrics, quick controls, a clipboard, a file shelf, your phone as a remote and more, in one small island at the top of the screen or inside the taskbar.

Written in Rust and drawn on the CPU: the installer is **under 8 MB**, with about 50 MB of RAM and almost no CPU when idle. Free, no ads, no tracking, in **English and Vietnamese**.

<p align="center">
  <img src="docs/screenshots/island-music.png" width="820" alt="mig playing music: album art, lyrics and a wave-shaped seek bar">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Download for Windows (mig-Setup.exe)</b></a> ·
  <a href="../../releases/latest"><b>Android app (mig.apk)</b></a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="OVERVIEW.md">Full overview</a> (both in Vietnamese)
</p>

---

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/island-search.png" alt="Quick ask"><p align="center"><b>Quick ask</b> · apps, files, settings and mig's own actions</p></td>
    <td width="50%"><img src="docs/screenshots/island-controls.png" alt="Quick controls"><p align="center"><b>Quick controls</b> · sound, recording, Wi-Fi, shutdown timer</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-clipboard.png" alt="Clipboard"><p align="center"><b>Clipboard</b> · recent copies, search and filters</p></td>
    <td><img src="docs/screenshots/island-ai.png" alt="AI and social"><p align="center"><b>AI and social</b> · click a tile to open the site</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-love.png" alt="Love days"><p align="center"><b>Love days</b> · the days together, and a kiss that shows on their phone or PC</p></td>
    <td><img src="docs/screenshots/settings-general.png" alt="Settings"><p align="center"><b>Settings</b> · Windows 11 style, on frosted glass</p></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/island-nap.png" width="420" alt="Left alone for a while, the island shrinks to a pair of eyes. Point at it to bring it back.">
  <br><sub>Left alone for a while, the island shrinks to a pair of eyes. Point at it to bring it back.</sub>
</p>

## Features

### The island
- Eyes that blink, follow the mouse and fall asleep when you step away, beside the clock and the weather.
- With music on: the cover and **the line being sung**.
- Notifications, volume, alarms and finished downloads show for a moment, then fold away. An orange dot when an app uses the microphone, a green one for the camera.
- Hides during full-screen games. Over other full-screen apps and browsers it can be a thin line at the edge.

### Music
- Works with the players that report to Windows: Spotify, YouTube Music, browsers…
- **Synced lyrics**, on the island, karaoke style or full screen. Out of step? Press **Sync** just as the next line starts, and mig remembers it for that song.
- Seek on the wave, volume for each app, a timer to stop the music, effects on the beat.
- **Discord:** what you're listening to, and, if you turn them on, the line being sung under your name and mig's icon in voice channels. No token, no sign-in.

### Everyday tools
- **Quick ask** (Alt+Space): apps, files, settings, sums, currency, translation, dates, snippets, and reminders in a sentence such as `remind me 20m tea`.
- **Quick controls:** volume, brightness, mute the mic, switch speakers, share Wi-Fi as a QR code, eject USB drives, keep the PC awake, keep a window on top, shut down on a timer.
- **Clipboard:** search, filter, pin and drag recent copies into other apps.
- **File shelf:** drop files on the island and drag them out elsewhere. Convert images, video, audio and PDF, shrink a video or picture to a size, preview Word, Excel and PowerPoint without Office.
- **AI and social:** ChatGPT, Claude, Gemini, Messenger, TikTok, YouTube, Zalo and more, one click each.

### Screen
- **Record the screen** with sound (MP4), pause and go on, then cut it shorter.
- **Capture & annotate** (Alt+Shift+A): arrows, numbers, blur, pin on the screen, or scroll and capture a whole page.
- **Copy text from the screen**, Vietnamese included. **Color picker** (Alt+Shift+C).

### Your day
- **Today:** events, to-dos and recent notifications in one place.
- **Weather and calendar:** any city, the next 4 days, rain on its way, Google or Outlook events (iCal link) with a **Join** button for online meetings.
- **Reminders:** up to 5 alarms, Pomodoro, eye breaks, water, background sounds (rain, sea, brown noise).
- **Stats:** time in each app over 1, 7 or 30 days, with a daily limit if you want one.
- **Widgets:** CPU, RAM, GPU, network, ping, countdowns, world clocks.

### Love days
- Count the days together, or the single ones, with your own days to remember and the number beside the clock.
- **Join with your love**, on phones and computers: send a kiss, a message, a picture, the song that is playing or a drawing in letters that moves, and see each other's mood.
- Each of you has an account for all your devices, with a recovery code. What you send is encrypted between the two of you.

### Your phone
- **Phone as a remote:** scan a QR code and use it as a mouse, keyboard and music remote, send files both ways, lock the PC. Works on [any network](#any-network).
- The **Android app** adds phone notifications on the PC, with replies typed there (same Wi-Fi).

### Looks
- 11 themes (one you make yourself), frosted glass, 16 color sets for the icons, or a color of your own for each.
- The background can follow the album art or show up to 6 of your own pictures.
- Drag to reorder pages, buttons and widgets, and hide the ones you don't use.
- Screen readers (Narrator, NVDA) can read and use the panel.

## Install

**Windows 11, 64-bit.** Windows 10 isn't supported yet: mig hasn't been tested there.

1. Download `mig-Setup.exe` from [Releases](../../releases/latest) and run it. No admin rights needed.
2. The file isn't code-signed yet, so Windows may show **"Windows protected your PC"**: click **More info → Run anyway**.

mig checks for new versions by itself. To remove it, go to Windows **Settings → Apps → mig → Uninstall**.

**Android 7 or newer** (optional): download `mig.apk` from the same page, open it on the phone and allow the install. Then scan the QR code on mig's **Phone** tab. Without the app, the remote also runs in the phone's browser.

## Good to know

- **Lyrics or time off in Aeri (ytm-rs)?** Turn on Stream Deck in Aeri: mig then reads the exact second from it.
- **mig in your screenshots:** it shows in screenshots, recordings and screen sharing. To keep it out, turn off **Visible in captures** in Settings → General.
- **Vietnamese text from the screen:** the reader (Tesseract, about 21 MB) is not in the installer; mig downloads it the first time you need it.
- **Games:** mig installs no keyboard hook.

<a name="any-network"></a>

### The phone on any network

At home the remote goes straight over Wi-Fi. Away (4G, another Wi-Fi) it goes through a shared relay on Cloudflare, with nothing to set up: when **Over the internet** on the **Phone** tab says **Connected · 4G ready**, scan the QR code.

Each PC has its own random room and key. The link is HTTPS, but in principle whoever runs the relay could read what passes through it, so **don't share the QR address**. Turn **Over the internet** off to use only the same Wi-Fi; click **New code** to change the key.

<details>
<summary>Run your own relay (free, one-time)</summary>

1. Create a [Cloudflare](https://dash.cloudflare.com/sign-up) account and install [Node.js](https://nodejs.org).
2. Open a terminal in the source's `relay` folder and run `npx wrangler login`, then `npx wrangler deploy`.
3. The last command prints an address `https://mig-relay.<name>.workers.dev`. Quit mig, add the line `RelayUrl=<that address>` to `%APPDATA%\mig\settings.ini`, then start it again.

</details>

## Privacy

mig has no tracking, and needs no account (only joining two love pages has one). Data only leaves your PC for these:

| When | What is sent, and where |
|---|---|
| Lyrics | Song title, artist and length to [lrclib.net](https://lrclib.net); when it has none, title and artist to NetEase Music (music.163.com) and QQ Music (y.qq.com), in China |
| Weather | Coordinates (from Windows location, if on) to [open-meteo.com](https://open-meteo.com) and [Nominatim](https://nominatim.openstreetmap.org). With location off, the city is guessed from your IP via [ip-api.com](https://ip-api.com). If you pick a city yourself: the name you type and that city's coordinates to open-meteo.com, your location is not used |
| Currency (Ask tab) | The source currency code to [open.er-api.com](https://open.er-api.com); the amount isn't sent |
| Translate, search (Ask tab) | The text to translate to Google Translate; searches open in Google, only when you press Enter |
| Calendar (when you add an iCal link) | Reads the link from the calendar's own server, every 15 minutes |
| AI tab | The AI and social sites' domains to Google's favicon service, once, for their icons |
| Copying Vietnamese text | The Tesseract pack from GitHub, once |
| Remote over the internet | Remote traffic goes through the relay (see above) |
| The Android app, once per start, unless you chose a language | Nothing but the request itself, to mig's love server on Cloudflare, which answers with the country of your network: Vietnamese in Vietnam, English elsewhere |
| Love days (only once you make an account to join with someone) | The name you typed on the page, the day, your days to remember, kisses, words and the pictures you send, to mig's love server on Cloudflare, which keeps the last 200 of them (and the last 20 pictures) so that your phone and your computers all get them. Everything is encrypted between the two of you: the server has neither your password nor the keys, only a one-way code of your account name. The one you are joined with can set a new password for you (that is how they help when you forget it), until you part. Deleting the account there removes it from the server, along with what you two sent. In a browser the page itself comes from that server, so in principle whoever runs it could change it; mig and the Android app have it built in. The two pictures beside your names are not sent |
| Phone notifications (when you turn them on in the mig app) | App name, sender, the notification's text and the reply you type, straight from the phone to the PC **on the same Wi-Fi**; never through the relay |
| Update check | Asks [api.github.com](https://api.github.com) for the latest version, at start and every 12 hours |
| Discord (when on) | Title, artist and cover to Discord on your PC; title and artist to [iTunes Search](https://itunes.apple.com) and YouTube to find the cover and video |
| The Song button in Love days (when you press Send) | Title and artist to YouTube to find the video; then to your love, encrypted |

**Screen time** (app names and times) stays on your PC in `%APPDATA%\mig\usage.json` and is never sent.

## Build from source

You need [Rust](https://rustup.rs), and [Inno Setup 6](https://jrsoftware.org/isinfo.php) for the installer.

```powershell
cargo build --release
.\target\release\mig.exe
# installer -> installer\Output\mig-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

mig is one layered Win32 window, drawn on the CPU with [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia) and [`ab_glyph`](https://github.com/alexheretic/ab-glyph), with no UI framework. A map of the source is in [OVERVIEW.md](OVERVIEW.md) (Vietnamese).

## Feedback

Open an [Issue](../../issues) with a screenshot, your Windows version, and your screen's resolution and scale.

---

<a name="tieng-viet"></a>

# mig (Tiếng Việt)

<p align="right"><a href="#mig">English</a> · <b>Tiếng Việt</b></p>

**Dynamic Island cho Windows 11.** Nhạc có lời chạy theo, điều khiển nhanh, clipboard, kệ file, điện thoại làm remote và nhiều thứ khác, gói trong một island nhỏ ở mép trên màn hình hoặc nằm trong taskbar.

Viết bằng Rust, vẽ bằng CPU: file cài **chưa tới 8 MB**, khoảng 50 MB RAM và gần như không tốn CPU lúc nghỉ. Miễn phí, không quảng cáo, không theo dõi, có **tiếng Việt và tiếng Anh**.

<p align="center">
  <img src="docs/screenshots/island-music.png" width="820" alt="mig đang phát nhạc: ảnh bìa, lời bài hát, thanh tua dạng sóng">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Tải cho Windows (mig-Setup.exe)</b></a> ·
  <a href="../../releases/latest"><b>App Android (mig.apk)</b></a> ·
  <a href="CHANGELOG.md">Có gì mới</a> ·
  <a href="OVERVIEW.md">Tổng quan đầy đủ</a>
</p>

---

## Ảnh chụp

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/island-search.png" alt="Hỏi nhanh"><p align="center"><b>Hỏi nhanh</b> · tìm app, file, cài đặt và hành động của mig</p></td>
    <td width="50%"><img src="docs/screenshots/island-controls.png" alt="Điều khiển nhanh"><p align="center"><b>Điều khiển nhanh</b> · âm thanh, quay màn hình, Wi-Fi, hẹn giờ tắt máy</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-clipboard.png" alt="Clipboard"><p align="center"><b>Clipboard</b> · mục vừa copy, tìm và lọc theo loại</p></td>
    <td><img src="docs/screenshots/island-ai.png" alt="AI và mạng xã hội"><p align="center"><b>AI và mạng xã hội</b> · bấm một ô là mở trang</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-love.png" alt="Ngày yêu"><p align="center"><b>Ngày yêu</b> · số ngày bên nhau, và cái hôn hiện sang máy người ấy</p></td>
    <td><img src="docs/screenshots/settings-general.png" alt="Cài đặt"><p align="center"><b>Cài đặt</b> · kiểu Windows 11, nền kính mờ</p></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/island-nap.png" width="420" alt="Không dùng một lúc, island thu lại thành đôi mắt. Chỉ chuột vào là hiện lại.">
  <br><sub>Không dùng một lúc, island thu lại thành đôi mắt. Chỉ chuột vào là hiện lại.</sub>
</p>

## Tính năng

### Trên island
- Đôi mắt biết chớp, liếc theo chuột, ngủ khi bạn rời máy, nằm cạnh giờ và thời tiết.
- Đang phát nhạc thì hiện ảnh bìa và **câu đang hát**.
- Thông báo, âm lượng, báo thức, file tải xong hiện lên một lát rồi thu lại. Chấm cam khi có app dùng micro, chấm xanh khi dùng camera.
- Tự ẩn khi chơi game toàn màn hình. Với app toàn màn hình khác và trình duyệt, island có thể thu thành một vạch mảnh ở mép.

### Nhạc
- Chạy với các trình phát có báo cho Windows: Spotify, YouTube Music, trình duyệt…
- **Lời chạy theo bài** trên island, kiểu karaoke hoặc toàn màn hình. Lời bị lệch thì bấm **Khớp lời** đúng lúc ca sĩ vào câu tiếp theo, mig nhớ luôn cho bài đó.
- Tua trên thanh sóng, âm lượng từng app, hẹn giờ dừng nhạc, hiệu ứng theo nhịp.
- **Discord:** hiện bài đang nghe; bật thêm thì có câu đang hát dưới tên bạn và icon mig trong phòng thoại. Không cần token, không cần đăng nhập.

### Dùng hằng ngày
- **Hỏi nhanh** (Alt+Space): tìm app, file, cài đặt, tính toán, đổi tiền, dịch, ngày tháng và âm lịch, mẫu câu, và nhắc việc bằng một câu như `nhắc 20p lấy đồ`.
- **Điều khiển nhanh:** âm lượng, độ sáng, tắt mic, đổi loa, chia sẻ Wi-Fi bằng mã QR, rút USB an toàn, giữ máy không ngủ, ghim cửa sổ lên trên, hẹn giờ tắt máy.
- **Clipboard:** tìm, lọc, ghim các mục vừa copy và kéo sang app khác.
- **Kệ file:** thả file vào island rồi kéo ra chỗ khác. Đổi định dạng ảnh, video, nhạc, PDF, nén video hay ảnh vừa dung lượng, xem trước Word, Excel, PowerPoint không cần Office.
- **AI và mạng xã hội:** ChatGPT, Claude, Gemini, Messenger, TikTok, YouTube, Zalo… mỗi trang một cú bấm.

### Màn hình
- **Quay màn hình** có tiếng (MP4), tạm dừng rồi quay tiếp, quay xong cắt ngắn được.
- **Chụp & chú thích** (Alt+Shift+A): mũi tên, số bước, làm mờ, ghim lên màn hình, hoặc chụp cuộn cả trang dài.
- **Copy chữ trên màn hình**, đọc được tiếng Việt có dấu. **Hút màu** (Alt+Shift+C).

### Trong ngày
- **Hôm nay:** sự kiện, việc cần làm và thông báo gần đây ở cùng một chỗ.
- **Thời tiết và lịch:** thành phố bất kỳ, 4 ngày tới, báo sắp mưa, sự kiện Google hoặc Outlook (link iCal) kèm nút **Vào họp**, sinh nhật và giỗ theo âm lịch.
- **Nhắc việc:** tới 5 báo thức, Pomodoro, nghỉ mắt, uống nước, tiếng nền (mưa, sóng biển, ồn nâu).
- **Thống kê:** thời gian dùng từng app trong 1, 7 hoặc 30 ngày, đặt được giới hạn mỗi ngày.
- **Widget:** CPU, RAM, GPU, mạng, ping, đếm ngược, giờ thế giới.

### Ngày yêu
- Đếm ngày bên nhau hoặc ngày độc thân, có các ngày quan trọng của riêng bạn và số ngày nằm cạnh đồng hồ.
- **Nối với người ấy** trên điện thoại và máy tính: gửi cái hôn, tin nhắn, ảnh, bài đang nghe hoặc hình bằng chữ biết chuyển động, và thấy tâm trạng của nhau.
- Mỗi người một tài khoản dùng cho mọi máy của mình, có mã khôi phục. Những gì gửi đi được mã hoá giữa hai người.

### Điện thoại
- **Điện thoại làm remote:** quét QR là dùng làm chuột, bàn phím, điều khiển nhạc, gửi file hai chiều, khoá máy. Chạy được ở [mọi mạng](#moi-mang).
- **App Android** có thêm thông báo điện thoại hiện trên máy tính và trả lời ngay tại đó (cùng Wi-Fi).

### Giao diện
- 11 chủ đề (có một chủ đề tự chỉnh), nền kính mờ, 16 bộ màu cho icon, hoặc tự chọn màu từng icon.
- Nền đổi theo ảnh bìa hoặc dùng tới 6 ảnh của bạn.
- Kéo để sắp xếp trang, nút và widget, ẩn những thứ không dùng.
- Trình đọc màn hình (Narrator, NVDA) đọc và bấm được trong bảng.

## Cài đặt

**Windows 11, 64-bit.** Windows 10 chưa được hỗ trợ vì mig chưa được thử trên đó.

1. Tải `mig-Setup.exe` ở trang [Releases](../../releases/latest) rồi chạy. Không cần quyền admin.
2. File chưa được ký số nên Windows có thể hiện **"Windows protected your PC"**: bấm **More info → Run anyway**.

mig tự kiểm tra bản mới. Muốn gỡ thì vào **Settings → Apps → mig → Uninstall** của Windows.

**Android 7 trở lên** (không bắt buộc): tải `mig.apk` ở cùng trang đó, mở trên điện thoại và cho phép cài. Rồi quét mã QR ở tab **Điện thoại** của mig. Không cài app thì vẫn dùng remote được bằng trình duyệt của điện thoại.

## Nên biết

- **Lời hay giây bị lệch khi nghe bằng Aeri (ytm-rs)?** Bật Stream Deck trong Aeri, mig sẽ lấy đúng giây từ đó.
- **mig trong ảnh chụp:** mig có hiện trong ảnh chụp, video quay và lúc chia sẻ màn hình. Không muốn thì tắt **Hiện trong ảnh chụp** ở Cài đặt → Chung.
- **Copy chữ tiếng Việt trên màn hình:** bộ đọc chữ (Tesseract, khoảng 21 MB) không nằm trong file cài; mig tự tải lần đầu bạn cần.
- **Game:** mig không cài keyboard hook.

<a name="moi-mang"></a>

### Dùng điện thoại ở mọi mạng

Ở nhà, remote đi thẳng qua Wi-Fi. Ra ngoài (4G, Wi-Fi khác) thì đi qua một relay chung trên Cloudflare, không phải cài gì thêm: khi dòng **Qua internet** ở tab **Điện thoại** hiện **Đã kết nối · sẵn sàng cho 4G** thì quét mã QR.

Mỗi máy có phòng và mã khoá ngẫu nhiên riêng. Kết nối là HTTPS, nhưng về lý thuyết người giữ relay đọc được nội dung đi qua nó, nên **đừng chia sẻ địa chỉ QR**. Tắt **Qua internet** để chỉ dùng chung Wi-Fi; bấm **Mã mới** để đổi mã.

<details>
<summary>Dùng relay của riêng bạn (miễn phí, làm một lần)</summary>

1. Tạo tài khoản [Cloudflare](https://dash.cloudflare.com/sign-up) và cài [Node.js](https://nodejs.org).
2. Mở terminal trong thư mục `relay` của mã nguồn, chạy `npx wrangler login` rồi `npx wrangler deploy`.
3. Lệnh cuối in ra địa chỉ `https://mig-relay.<tên>.workers.dev`. Thoát mig, thêm dòng `RelayUrl=<địa chỉ đó>` vào `%APPDATA%\mig\settings.ini` rồi mở lại.

</details>

## Quyền riêng tư

mig không theo dõi và không cần tài khoản (chỉ khi nối Ngày yêu với người ấy mới có). Dữ liệu chỉ ra ngoài cho các việc sau:

| Khi nào | Gửi gì, tới đâu |
|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài tới [lrclib.net](https://lrclib.net); nếu ở đó không có thì gửi tên bài và ca sĩ tới NetEase Music (music.163.com) và QQ Music (y.qq.com) ở Trung Quốc |
| Thời tiết | Toạ độ (từ định vị Windows, nếu bạn bật) tới [open-meteo.com](https://open-meteo.com) và [Nominatim](https://nominatim.openstreetmap.org). Tắt định vị thì đoán thành phố theo IP qua [ip-api.com](https://ip-api.com). Tự chọn thành phố thì gửi tên bạn gõ và toạ độ thành phố đó tới open-meteo.com, không dùng vị trí của bạn |
| Đổi tiền (tab Hỏi) | Mã tiền tệ gốc tới [open.er-api.com](https://open.er-api.com); số tiền không gửi đi |
| Dịch, tìm kiếm (tab Hỏi) | Chữ cần dịch tới Google Dịch, câu tìm kiếm mở bằng Google, chỉ khi bạn bấm Enter |
| Lịch (khi bạn thêm link iCal) | Đọc link từ chính máy chủ lịch đó, mỗi 15 phút |
| Tab AI | Tên miền các trang AI và mạng xã hội tới dịch vụ favicon của Google, một lần, để lấy icon |
| Copy chữ tiếng Việt | Tải gói Tesseract từ GitHub, một lần |
| Remote qua internet | Lưu lượng remote đi qua relay (xem trên) |
| App Android, mỗi lần mở, nếu bạn chưa chọn ngôn ngữ | Chỉ một lượt hỏi tới máy chủ Ngày yêu của mig trên Cloudflare, máy chủ trả lời mạng của bạn ở nước nào: ở Việt Nam thì app dùng tiếng Việt, nơi khác tiếng Anh |
| Ngày yêu (chỉ khi bạn tạo tài khoản để nối với người ấy) | Tên bạn ghi trên trang, ngày yêu, các ngày quan trọng, cái hôn, lời yêu và ảnh bạn gửi, tới máy chủ Ngày yêu của mig trên Cloudflare. Máy chủ giữ 200 tin gần nhất (và 20 ảnh gần nhất) để điện thoại và các máy tính của bạn đều nhận được. Mọi thứ được mã hoá giữa hai người: máy chủ không có mật khẩu hay khoá, chỉ có mã băm một chiều của tên đăng nhập. Trong lúc đang nối, người ấy đặt lại được mật khẩu của bạn (để giúp khi bạn quên); ngắt kết nối thì hết. Xoá tài khoản thì máy chủ xoá luôn tài khoản và các tin hai người đã gửi. Mở bằng trình duyệt thì trang đến từ máy chủ đó, nên về lý thuyết người giữ máy chủ có thể sửa trang; trong mig và app Android thì trang có sẵn. Hai ảnh đại diện cạnh tên không gửi đi |
| Thông báo điện thoại (khi bạn bật trong app mig) | Tên app, người gửi, nội dung thông báo và câu trả lời bạn gõ, đi thẳng từ điện thoại tới máy tính **trong cùng Wi-Fi**; không bao giờ qua relay |
| Kiểm tra bản mới | Hỏi [api.github.com](https://api.github.com) bản mới nhất, lúc mở app và mỗi 12 giờ |
| Discord (khi bật) | Tên bài, ca sĩ, ảnh bìa tới Discord trên máy bạn; tên bài và ca sĩ tới [iTunes Search](https://itunes.apple.com) và YouTube để tìm ảnh bìa và video |
| Nút Gửi bài ở Ngày yêu (khi bạn bấm Gửi) | Tên bài và ca sĩ tới YouTube để tìm video; rồi tới người ấy, đã mã hoá |

**Thống kê thời gian dùng** (tên app và thời gian) chỉ lưu trên máy bạn, trong `%APPDATA%\mig\usage.json`, không gửi đi đâu.

## Build từ mã nguồn

Cần [Rust](https://rustup.rs), và [Inno Setup 6](https://jrsoftware.org/isinfo.php) nếu muốn build bộ cài.

```powershell
cargo build --release
.\target\release\mig.exe
# bộ cài -> installer\Output\mig-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

mig là một cửa sổ Win32 layered, vẽ bằng CPU với [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia) và [`ab_glyph`](https://github.com/alexheretic/ab-glyph), không dùng thư viện giao diện. Bản đồ mã nguồn có trong [OVERVIEW.md](OVERVIEW.md).

## Góp ý

Mở [Issue](../../issues) kèm ảnh chụp màn hình, phiên bản Windows, độ phân giải và mức scale màn hình.
