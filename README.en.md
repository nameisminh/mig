# mig

<p align="right"><a href="README.md">Tiếng Việt</a> · <b>English</b></p>

**A Dynamic Island for Windows 11.** Written in Rust and drawn on the CPU: the installer is about **4 MB**, it uses about 50 MB of RAM and almost no CPU when idle. In **English and Vietnamese**.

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
    <td width="50%"><img src="docs/screenshots/island-stats.png" alt="Screen time"><p align="center"><b>Stats</b> · time spent in each app, with real icons</p></td>
    <td width="50%"><img src="docs/screenshots/island-ai.png" alt="AI and social sites"><p align="center"><b>AI and social</b> · click a tile to open the site</p></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/island-widgets.png" alt="Performance widget"><p align="center"><b>Widgets</b> · CPU, RAM, GPU, disks, network and running apps</p></td>
    <td><img src="docs/screenshots/island-controls.png" alt="Quick controls"><p align="center"><b>Quick controls</b> · volume, brightness, screen recording, copy text</p></td>
  </tr>
</table>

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
- 🏠 **Home:** a wide music player, karaoke lyrics, seek on the wave, pinned apps.
- ☀️ **Weather and calendar.**
- 🎚️ **Quick controls:** volume, brightness, mute the mic, screenshots and **screen recording with sound** (MP4), **copy text from the screen** (OCR, including Vietnamese), timer.
- 📋 **Clipboard:** recent copies, pins, drag them out into other apps.
- 📁 **File shelf:** drop files on the island to keep them, drag them out elsewhere, **convert** images / video / audio / PDF.
- 📱 **Phone as a remote:** scan a QR code and go; mouse, keyboard, music, send files both ways. Works even on different networks.
- 🔎 **Quick ask:** calculations, currency, translation, search.
- 🤖 **AI and social:** ChatGPT, Claude, Gemini, Perplexity, Copilot, Grok, DeepSeek… plus Facebook, Messenger, Instagram, TikTok, YouTube, X, Threads, Zalo, Discord, Telegram, Reddit… one tile with an icon each, click to open.
- ⏰ **Reminders:** up to 5 alarms, Pomodoro, eye-break reminders, a to-do list.
- 🧩 **Widgets:** CPU, RAM, GPU, network, ping, running apps with icons, countdowns, world clocks, water…
- 📊 **Stats:** today, 7 or 30 days, a chart by day, top apps with icons and background time.

**Look**
- A Windows 11 style Settings window, **frosted glass** by default (switch to solid in Settings → General).
- 10 themes, including **Custom**: pick the two side colors and brightness for a left-to-right gradient.
- The island's background can take the album art's color, a blurred cover, a preset gradient or **up to 6 of your own pictures**.
- Music effects on the beat: glow, aurora, EQ bars, sparkles.
- Sits at the top edge of the screen or **inside the taskbar**; drag it left / right; choose the screen.

**More**
- Shows what you're listening to on **Discord**.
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

mig has no accounts and no tracking. Data only leaves your PC for these:

| When | What is sent, and where |
|---|---|
| Lyrics | Song title, artist and length to [lrclib.net](https://lrclib.net) |
| Weather | Coordinates (from Windows location, if on) to [open-meteo.com](https://open-meteo.com) and [Nominatim](https://nominatim.openstreetmap.org). With location off, the city is guessed from your IP via [ip-api.com](https://ip-api.com) |
| Currency (Ask tab) | The source currency code to [open.er-api.com](https://open.er-api.com); the amount isn't sent |
| Translate, search (Ask tab) | The text to translate to Google Translate; searches open in Google, only when you press Enter |
| AI tab | The AI and social sites' domains to Google's favicon service, once, for their icons |
| Copying Vietnamese text | The Tesseract pack from GitHub, once |
| Remote over the internet | Remote traffic goes through the relay (see above) |
| Phone notifications (when you turn them on in the mig app) | App name, sender, the notification's text and the reply you type, straight from the phone to the PC **on the same Wi-Fi**; never through the relay |
| Update check | Asks [api.github.com](https://api.github.com) for the latest version, at start and every 12 hours |
| Discord (when on) | Title, artist and cover to Discord on your PC; title and artist to [iTunes Search](https://itunes.apple.com) and YouTube to find the cover and video |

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
- a screenshot (turn on "Show in screenshots" in Settings → General so the island appears in it);
- your Windows version;
- your screen resolution and scale.
