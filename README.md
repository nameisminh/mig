# mig

<p align="right"><b>English</b> · <a href="#tieng-viet">Tiếng Việt</a></p>

**A Dynamic Island for Windows 11.** Written in Rust and drawn on the CPU: the installer is about **5 MB**, it uses about 50 MB of RAM and almost no CPU when idle. In **English and Vietnamese**.

<p align="center">
  <img src="docs/screenshots/island-music.png" width="820" alt="mig playing music: album art, lyrics and a wave-shaped seek bar">
</p>

<p align="center">
  <a href="../../releases/latest"><b>⬇ Download mig-Setup.exe</b></a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="OVERVIEW.md">Full overview (Vietnamese)</a>
</p>

---

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/island-search.png" alt="Search"><p align="center"><b>Search</b> · apps, files, settings and mig's own actions</p></td>
    <td width="50%"><img src="docs/screenshots/island-ai.png" alt="AI and social sites"><p align="center"><b>AI and social</b> · click a tile to open the site</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-clipboard.png" alt="Clipboard"><p align="center"><b>Clipboard</b> · recent copies, search and filters</p></td>
    <td><img src="docs/screenshots/island-controls.png" alt="Quick controls"><p align="center"><b>Quick controls</b> · sound, recording, Wi-Fi, shutdown timer</p></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/island-love.png" width="820" alt="The Love days page">
  <br><sub>Love days: how long you two have been together, the days to come, and a kiss that shows on their phone or computer</sub>
</p>

<p align="center">
  <img src="docs/screenshots/island-nap.png" width="420" alt="The island shrunk to a pair of eyes">
  <br><sub>Left alone for a while, the island shrinks to a small pair of eyes peeking from the top edge. Point at it or click to bring it back.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/settings-general.png" width="820" alt="The Settings window">
  <br><sub>A Windows 11 style Settings window with a frosted-glass background: opens in the middle of the screen, can be moved anywhere and minimized to the taskbar</sub>
</p>

## What's in mig

**On the closed island**
- Glowing eyes that blink, follow the mouse and fall asleep when you step away. With music playing it shows the cover, **lyrics in time with the song**, the time and the weather.
- **Shrinks when not in use:** the island becomes a small pill with just the eyes at the top edge. Point at it or click to bring it back; click again to open the panel.
- An orange dot when an app uses the microphone, a green one for the camera.
- Notifications, volume, alarms, finished downloads… show for a moment, then fold away.
- **A thin line over full-screen apps and browsing:** the island becomes a thin line at the edge and opens when you point at it. On or off per app.

**Click the island: a row of tabs**
- 🏠 **Home:** a wide music player, karaoke lyrics (**full screen** too), seek on the wave, pinned apps.
- 📅 **Today:** events, to-dos and recent notifications in one place.
- ☀️ **Weather and calendar:** pick any city, the next 4 days, your Google or Outlook events (iCal link) with a **Join** button for online meetings, birthdays that come back every year.
- 💞 **Love days, single days:** with someone or single, one at a time; lovers, married or your own word for what you are, with names, pictures, your own days to remember (picked on a calendar) and the number beside the clock. Join with your love: a kiss clicked here shows on their phone (in the mig app or a browser) and their computers. Send them a picture, what a Python file draws in letters (a flower that opens, a butterfly: it moves on their side, with no Python there) or the song that is playing, and let them see your mood today. Write your own words or take one of mig's: something sweet, a date, what to eat, a question. Each of you has an account of your own, the same on all your devices, with a recovery code for a forgotten password, or a code from the one you are joined with.
- 🎚️ **Quick controls** (hide or move any button right there): volume, brightness, mute the mic, screenshots and **screen recording with sound** (MP4, **pause** and go on, with a reminder when it runs long), **copy text from the screen** (OCR, including Vietnamese), timer, **cut a recording** shorter, **shut the computer down** after a while or at a set time, **stop the music** on a timer, **keep it awake**, **keep a window on top**, **eject USB drives** safely, share your Wi-Fi as a **QR code**. **Volume of each app** and a quick switch between speakers and headphones.
- ✂️ **Capture & annotate** (Alt+Shift+A): arrows, numbers, blur, pin on the screen, or **scroll and capture a whole page**. **Color picker** (Alt+Shift+C).
- 📋 **Clipboard:** recent copies, search, filter by text, link, picture or file, pins, drag them out into other apps.
- 📁 **File shelf:** drop files on the island to keep them, drag them out elsewhere, **convert** images / video / audio / PDF, **shrink a video** to fit in 10 / 25 / 50 MB or a picture under 1 MB / 200 KB, **preview** Word, Excel and PowerPoint files without Office.
- 📱 **Phone as a remote:** scan a QR code and go; mouse, keyboard, music and volume, send files both ways, lock the PC. Works even on different networks.
- 🔎 **Quick ask** (Alt+Space): find apps, files, settings and mig's own actions; calculations, currency, translation, web search, dates and the lunar calendar (`days until christmas`), a new password, **snippets** (texts you use often, copied by name) and **reminders in a sentence**, once or repeating: `remind me 20m tea`.
- 🤖 **AI and social:** ChatGPT, Claude, Gemini, Perplexity, Copilot, Grok, DeepSeek… plus Facebook, Messenger, Instagram, TikTok, YouTube, X, Threads, Zalo, Discord, Telegram, Reddit… one tile with an icon each, click to open.
- ⏰ **Reminders:** up to 5 alarms, Pomodoro, eye-break reminders, a to-do list, rain on its way, **background sounds** (rain, sea, brown noise).
- 🧩 **Widgets:** CPU, RAM, GPU, network, ping, running apps with icons, countdowns, world clocks, water… Drag the cards to reorder them.
- 📊 **Stats:** today, 7 or 30 days, a chart by day, top apps with icons and background time, a **daily limit** for any app.
- ♿ **Screen readers** (Narrator, NVDA) read the panel, press its buttons and hear the cards.

**Look**
- A Windows 11 style Settings window, **frosted glass** by default (switch to solid in Settings → General).
- 11 themes, including **Custom**: pick the two side colors and brightness for a left-to-right gradient.
- **16 color sets for the tab icons**: calm ones (Pastel, Ocean, Coffee…) and loud ones (Rainbow, Neon, Cyber…), or a color of your own for each icon.
- The island's background can take the album art's color, a blurred cover, a preset gradient or **up to 6 of your own pictures**.
- Music effects on the beat: glow, aurora, EQ bars, sparkles.
- Sits at the top edge of the screen or **inside the taskbar**; drag it left / right; choose the screen.

**More**
- Shows what you're listening to on **Discord**.
- **Modes** for gaming, working and watching films: fewer effects, quiet notifications (off by default). Battery saver for laptops.
- Battery of Bluetooth headphones, mice and keyboards.
- Hides during full-screen games; stays out of screenshots, recordings and screen sharing.
- No keyboard hook, so it stays clear of anti-cheat.

## Install

1. Download `mig-Setup.exe` from [Releases](../../releases/latest).
2. Run it. No admin rights needed.
   - The file isn't code-signed yet, so Windows may show **"Windows protected your PC"**. Click **More info → Run anyway**.
3. The installer lets you choose: start with Windows (on by default), a Desktop shortcut.

**Uninstall:** open mig's folder (`%LOCALAPPDATA%\Programs\mig`) and run **Uninstall mig**, or go to **Settings → Apps → mig → Uninstall**.

**Copying Vietnamese text:** the Vietnamese OCR pack (Tesseract, about 21 MB) isn't in the installer, to keep it small. mig downloads it the first time you copy text, or click **Download Vietnamese** in Settings → Screen recording.

### Use your phone on any network (no shared Wi-Fi needed)

The phone remote works even when the phone is on another network (4G, other Wi-Fi), with nothing to install: mig connects to a shared relay on Cloudflare. On the **Phone** tab, when the **Over the internet** row shows a green "any network" dot, scan the QR code with your phone.

At home the app still goes straight over Wi-Fi; away it switches to the relay by itself. Each PC has its own random room and key. The relay only passes traffic along, and the PC still checks the key. The link to the relay is HTTPS, but in principle whoever runs the relay could read what passes through it, so don't share the QR address. Turn **Over the internet** off to use only the same Wi-Fi; click **New code** to change the key.

To run your own relay (free, one-time):
1. Create a [Cloudflare](https://dash.cloudflare.com/sign-up) account and install [Node.js](https://nodejs.org).
2. Open a terminal in the source's `relay` folder and run `npx wrangler login`, then `npx wrangler deploy`.
3. The last command prints an address `https://mig-relay.<name>.workers.dev`. Quit mig, add the line `RelayUrl=<that address>` to `%APPDATA%\mig\settings.ini`, then start it again.

## Privacy

mig has no tracking, and needs no account (only joining two love pages has one). Data only leaves your PC for these:

| When | What is sent, and where |
|---|---|
| Lyrics | Song title, artist and length to [lrclib.net](https://lrclib.net) |
| Weather | Coordinates (from Windows location, if on) to [open-meteo.com](https://open-meteo.com) and [Nominatim](https://nominatim.openstreetmap.org). With location off, the city is guessed from your IP via [ip-api.com](https://ip-api.com). If you pick a city yourself: the name you type and that city's coordinates to open-meteo.com, your location is not used |
| Currency (Ask tab) | The source currency code to [open.er-api.com](https://open.er-api.com); the amount isn't sent |
| Translate, search (Ask tab) | The text to translate to Google Translate; searches open in Google, only when you press Enter |
| Calendar (when you add an iCal link) | Reads the link from the calendar's own server, every 15 minutes |
| AI tab | The AI and social sites' domains to Google's favicon service, once, for their icons |
| Copying Vietnamese text | The Tesseract pack from GitHub, once |
| The first .py file for your love (when you press Fetch, then run) | Nothing about you: Python is fetched from python.org and numpy from pypi.org, once. The file runs on your computer; only the letters it draws go to your love, encrypted |
| Remote over the internet | Remote traffic goes through the relay (see above) |
| The Android app, once per start, unless you chose a language | Nothing but the request itself, to mig's love server on Cloudflare, which answers with the country of your network: Vietnamese in Vietnam, English elsewhere |
| Love days (only once you make an account to join with someone) | The name you typed on the page, the day, your days to remember, kisses, words and the pictures you send, to mig's love server on Cloudflare, which keeps the last 200 of them (and the last 20 pictures) so that your phone and your computers all get them. Everything is encrypted between the two of you: the server has neither your password nor the keys, only a one-way code of your account name. The one you are joined with can set a new password for you (that is how they help when you forget it), until you part. Deleting the account there removes it from the server, along with what you two sent. In a browser the page itself comes from that server, so in principle whoever runs it could change it; mig and the Android app have it built in. The two pictures beside your names are not sent |
| Phone notifications (when you turn them on in the mig app) | App name, sender, the notification's text and the reply you type, straight from the phone to the PC **on the same Wi-Fi**; never through the relay |
| Update check | Asks [api.github.com](https://api.github.com) for the latest version, at start and every 12 hours |
| Discord (when on) | Title, artist and cover to Discord on your PC; title and artist to [iTunes Search](https://itunes.apple.com) and YouTube to find the cover and video |
| The Song button in Love days (when you press Send) | Title and artist to YouTube to find the video; then to your love, encrypted |

**Screen time** (app names and times) stays on your PC in `%APPDATA%\mig\usage.json` and is never sent.

## Requirements

- Windows 11, 64-bit.
- Windows 10 isn't supported yet: mig hasn't been tested there, so it may misbehave or not run.

## Build from source

You need [Rust](https://rustup.rs). For the installer, also [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo build --release
.\target\release\mig.exe
# installer -> installer\Output\mig-Setup.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss
```

**How it works:**
- One layered Win32 window (`UpdateLayeredWindow`), transparent per pixel.
- Drawn on the CPU with [`tiny-skia`](https://github.com/RazrFalcon/tiny-skia); text with [`ab_glyph`](https://github.com/alexheretic/ab-glyph). No GPU, no UI framework.
- Music comes from Windows' Media Transport Controls, through the [`windows`](https://github.com/microsoft/windows-rs) crate.

A file-by-file map of the source is in [OVERVIEW.md](OVERVIEW.md) (Vietnamese).

## Feedback / bugs

Open an [Issue](../../issues) with:
- a screenshot (turn on "Visible in captures" in Settings → General so the island appears in it);
- your Windows version;
- your screen resolution and scale.

---

<a name="tieng-viet"></a>

# mig (Tiếng Việt)

<p align="right"><a href="#mig">English</a> · <b>Tiếng Việt</b></p>

**Một "Dynamic Island" kiểu iPhone cho Windows 11.** Viết bằng Rust, vẽ bằng CPU, file cài chỉ khoảng **5 MB**, khoảng 50 MB RAM và gần như không tốn CPU lúc nghỉ. Giao diện **tiếng Việt và tiếng Anh**.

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
    <td width="50%"><img src="docs/screenshots/island-search.png" alt="Hỏi nhanh"><p align="center"><b>Hỏi nhanh</b> · tìm app, file, cài đặt và hành động của mig</p></td>
    <td width="50%"><img src="docs/screenshots/island-ai.png" alt="AI và mạng xã hội"><p align="center"><b>AI và mạng xã hội</b> · bấm một ô là mở trang</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-clipboard.png" alt="Clipboard"><p align="center"><b>Clipboard</b> · mục vừa copy, tìm và lọc theo loại</p></td>
    <td><img src="docs/screenshots/island-controls.png" alt="Điều khiển nhanh"><p align="center"><b>Điều khiển nhanh</b> · âm thanh, quay màn hình, Wi-Fi, hẹn giờ tắt máy</p></td>
  </tr>
</table>

<p align="center">
  <img src="docs/screenshots/island-love.png" width="820" alt="Trang Ngày yêu">
  <br><sub>Ngày yêu: hai người bên nhau bao lâu, ngày nào sắp tới, và cái hôn hiện sang điện thoại hay máy tính của người ấy</sub>
</p>

<p align="center">
  <img src="docs/screenshots/island-nap.png" width="420" alt="Island thu nhỏ thành đôi mắt">
  <br><sub>Không dùng một lúc, island thu lại thành đôi mắt nhỏ ló ra ở mép trên. Chỉ chuột hoặc bấm là hiện lại.</sub>
</p>

<p align="center">
  <img src="docs/screenshots/settings-general.png" width="820" alt="Cửa sổ Cài đặt">
  <br><sub>Cửa sổ Cài đặt kiểu Windows 11, nền kính mờ: mở giữa màn hình, kéo đi đâu cũng được, thu nhỏ xuống taskbar</sub>
</p>

<details>
<summary>Thêm ảnh: trang Giao diện với 11 chủ đề</summary>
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
- 🏠 **Chính:** trình phát nhạc rộng, lời bài hát karaoke (có cả **toàn màn hình**), tua bằng thanh sóng, app ghim.
- 📅 **Hôm nay:** sự kiện, việc cần làm và thông báo gần đây ở cùng một chỗ.
- ☀️ **Thời tiết và lịch:** chọn thành phố bất kỳ, dự báo 4 ngày tới, sự kiện từ Google hoặc Outlook (link iCal) kèm nút **Vào họp**, sinh nhật và **giỗ theo âm lịch** nhắc hằng năm.
- 💞 **Ngày yêu, ngày độc thân:** Có tình yêu hoặc Độc thân, mỗi lúc một kiểu; hai người là Người yêu, Vợ chồng hay tự gõ, có tên, ảnh, các ngày quan trọng của hai người (chọn trên lịch) và số ngày nằm cạnh đồng hồ. Nối với người ấy: bấm hôn ở đây là hiện trên điện thoại (trong app mig hoặc trình duyệt) và máy tính bên kia. Gửi được ảnh, hình chữ chuyển động từ file .py (hoa nở, con bướm… bên kia không cần Python), bài đang nghe, và cho người ấy thấy tâm trạng hôm nay của bạn. Tự viết tin, hoặc lấy câu có sẵn: lời yêu, rủ hẹn hò, ăn gì, hỏi nhau. Mỗi người một tài khoản, dùng chung cho mọi máy của mình, quên mật khẩu thì có mã khôi phục, hoặc nhờ người ấy lấy mã giúp.
- 🎚️ **Điều khiển nhanh** (ẩn hoặc đổi chỗ nút ngay tại đó): âm lượng, độ sáng, tắt mic, chụp và **quay màn hình có tiếng** (MP4, **tạm dừng** được, có nhắc khi quay lâu), **copy chữ trên màn hình** (OCR, đọc được tiếng Việt có dấu), hẹn giờ, **cắt ngắn video** vừa quay, **tắt máy** sau một lúc hoặc đúng giờ đã chọn, **hẹn giờ dừng nhạc**, **giữ máy không ngủ**, **ghim cửa sổ** lên trên cùng, **rút USB** an toàn, chia sẻ Wi-Fi bằng **mã QR**. **Âm lượng từng app** và đổi nhanh loa, tai nghe.
- ✂️ **Chụp & chú thích** (Alt+Shift+A): mũi tên, số bước, làm mờ, ghim lên màn hình, hoặc **chụp cuộn cả trang dài**. **Hút màu** (Alt+Shift+C).
- 📋 **Clipboard:** các mục copy gần đây, tìm, lọc theo chữ, link, ảnh hoặc file, ghim, kéo ra thả vào app khác.
- 📁 **Kệ file:** kéo file thả vào island để cất, kéo ra chỗ khác, **đổi định dạng** ảnh / video / nhạc / PDF, **nén video** vừa 10 / 25 / 50 MB hoặc ảnh dưới 1 MB / 200 KB, **xem trước** file Word, Excel, PowerPoint không cần Office.
- 📱 **Điện thoại làm remote:** quét QR là dùng; chuột, bàn phím, nhạc và âm lượng, gửi file hai chiều, khoá máy. Chạy được cả khi khác mạng.
- 🔎 **Hỏi nhanh** (Alt+Space): tìm app, file, cài đặt và hành động của mig; phép tính, đổi tiền, dịch, tìm trên web, ngày tháng và âm lịch (`bao nhiêu ngày đến tết`), tạo mật khẩu, **mẫu câu** (đoạn chữ hay dùng, gõ tên là copy) và **nhắc việc bằng một câu**, một lần hoặc lặp lại: `nhắc 20p lấy đồ`.
- 🤖 **AI và mạng xã hội:** ChatGPT, Claude, Gemini, Perplexity, Copilot, Grok, DeepSeek… cùng Facebook, Messenger, Instagram, TikTok, YouTube, X, Threads, Zalo, Discord, Telegram, Reddit… mỗi trang một ô có icon, bấm là mở.
- ⏰ **Nhắc việc:** tới 5 báo thức, Pomodoro, nhắc nghỉ mắt, danh sách việc, báo sắp mưa, **tiếng nền** (mưa, sóng biển, ồn nâu).
- 🧩 **Widget:** CPU, RAM, GPU, mạng, ping, app đang chạy kèm icon, đếm ngược, giờ thế giới, uống nước… Kéo thẻ để đổi chỗ.
- 📊 **Thống kê:** hôm nay, 7 ngày hoặc 30 ngày, biểu đồ theo ngày, app dùng nhiều nhất kèm icon và thời gian chạy nền, **giới hạn giờ dùng** từng app.
- ♿ **Trình đọc màn hình** (Narrator, NVDA) đọc được bảng, bấm được nút và nghe được các thẻ.

**Giao diện**
- Cửa sổ Cài đặt kiểu Windows 11, **nền kính mờ** mặc định (đổi sang nền đặc trong Cài đặt → Chung).
- 11 chủ đề, trong đó có **Tự chỉnh**: chọn màu hai bên và độ sáng, nền chuyển màu từ trái sang phải.
- **16 bộ màu cho icon trên thanh tab**: bộ dịu mắt (Pastel, Biển, Cà phê…), bộ màu mè (Cầu vồng, Neon, Cyber…), hoặc tự chọn màu từng icon.
- Nền island lấy màu ảnh bìa, ảnh bìa mờ, dải màu vẽ sẵn hoặc **tới 6 ảnh của bạn**.
- Hiệu ứng nhạc theo nhịp: ánh nền, cực quang, cột EQ, lấp lánh.
- Đặt ở mép trên màn hình hoặc **nằm trong taskbar**; kéo sang trái / phải; chọn màn hình.

**Khác**
- Hiện bài đang nghe lên **Discord**.
- **Chế độ** chơi game, làm việc, xem phim: bớt hiệu ứng, im thông báo (mặc định tắt). Tiết kiệm pin cho laptop.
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

mig không theo dõi và không cần tài khoản (chỉ khi nối Ngày yêu với người ấy mới có). Dữ liệu chỉ ra ngoài cho các việc sau:

| Khi nào | Gửi gì, tới đâu |
|---|---|
| Lời bài hát | Tên bài, ca sĩ, độ dài bài tới [lrclib.net](https://lrclib.net) |
| Thời tiết | Toạ độ (từ định vị Windows, nếu bạn bật) tới [open-meteo.com](https://open-meteo.com) và [Nominatim](https://nominatim.openstreetmap.org). Tắt định vị thì đoán thành phố theo IP qua [ip-api.com](https://ip-api.com). Tự chọn thành phố thì gửi tên bạn gõ và toạ độ thành phố đó tới open-meteo.com, không dùng vị trí của bạn |
| Đổi tiền (tab Hỏi) | Mã tiền tệ gốc tới [open.er-api.com](https://open.er-api.com); số tiền không gửi đi |
| Dịch, tìm kiếm (tab Hỏi) | Chữ cần dịch tới Google Dịch, câu tìm kiếm mở bằng Google, chỉ khi bạn bấm Enter |
| Lịch (khi bạn thêm link iCal) | Đọc link từ chính máy chủ lịch đó, mỗi 15 phút |
| Tab AI | Tên miền các trang AI và mạng xã hội tới dịch vụ favicon của Google, một lần, để lấy icon |
| Copy chữ tiếng Việt | Tải gói Tesseract từ GitHub, một lần |
| File .py đầu tiên gửi người ấy (khi bạn bấm Tải rồi chạy) | Không gửi gì về bạn: tải Python từ python.org và numpy từ pypi.org, một lần. File chạy trên máy bạn, chỉ hình chữ nó vẽ được gửi cho người ấy, đã mã hoá |
| Remote qua internet | Lưu lượng remote đi qua relay (xem trên) |
| App Android, mỗi lần mở, nếu bạn chưa chọn ngôn ngữ | Chỉ một lượt hỏi tới máy chủ Ngày yêu của mig trên Cloudflare, máy chủ trả lời mạng của bạn ở nước nào: ở Việt Nam thì app dùng tiếng Việt, nơi khác tiếng Anh |
| Ngày yêu (chỉ khi bạn tạo tài khoản để nối với người ấy) | Tên bạn ghi trên trang, ngày yêu, các ngày quan trọng, cái hôn, lời yêu và ảnh bạn gửi, tới máy chủ Ngày yêu của mig trên Cloudflare. Máy chủ giữ 200 tin gần nhất (và 20 ảnh gần nhất) để điện thoại và các máy tính của bạn đều nhận được. Mọi thứ được mã hoá giữa hai người: máy chủ không có mật khẩu hay khoá, chỉ có mã băm một chiều của tên đăng nhập. Trong lúc đang nối, người ấy đặt lại được mật khẩu của bạn (để giúp khi bạn quên); ngắt kết nối thì hết. Xoá tài khoản thì máy chủ xoá luôn tài khoản và các tin hai người đã gửi. Mở bằng trình duyệt thì trang đến từ máy chủ đó, nên về lý thuyết người giữ máy chủ có thể sửa trang; trong mig và app Android thì trang có sẵn. Hai ảnh đại diện cạnh tên không gửi đi |
| Thông báo điện thoại (khi bạn bật trong app mig) | Tên app, người gửi, nội dung thông báo và câu trả lời bạn gõ, đi thẳng từ điện thoại tới máy tính **trong cùng Wi-Fi**; không bao giờ qua relay |
| Kiểm tra bản mới | Hỏi [api.github.com](https://api.github.com) bản mới nhất, lúc mở app và mỗi 12 giờ |
| Discord (khi bật) | Tên bài, ca sĩ, ảnh bìa tới Discord trên máy bạn; tên bài và ca sĩ tới [iTunes Search](https://itunes.apple.com) và YouTube để tìm ảnh bìa và video |
| Nút Gửi bài ở Ngày yêu (khi bạn bấm Gửi) | Tên bài và ca sĩ tới YouTube để tìm video; rồi tới người ấy, đã mã hoá |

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
