<div align="center">

<img src="docs/images/banner.png" alt="Rusty Island: a Dynamic Island for Windows" width="100%">

<br>

<a href="https://github.com/GogoChad/rusty-island/releases/latest"><img src="https://img.shields.io/github/v/release/GogoChad/rusty-island?style=for-the-badge&label=release&color=7c5cff&labelColor=1b1530" alt="Latest release"></a>
<a href="https://github.com/GogoChad/rusty-island/releases"><img src="https://img.shields.io/github/downloads/GogoChad/rusty-island/total?style=for-the-badge&label=downloads&color=7c5cff&labelColor=1b1530" alt="Downloads"></a>
<img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=for-the-badge&logo=windows11&logoColor=white&labelColor=1b1530" alt="Windows 10 and 11">
<img src="https://img.shields.io/badge/Rust-native-CE422B?style=for-the-badge&logo=rust&logoColor=white&labelColor=1b1530" alt="Written in Rust">

<h3>The notch your PC never had: music, lyrics, meetings and privacy at the top of your screen.</h3>

<a href="https://github.com/GogoChad/rusty-island/releases/latest/download/ilot-setup-x64.exe"><img src="https://img.shields.io/badge/Download%20for%20Windows-ilot--setup--x64.exe-7c5cff?style=for-the-badge&logo=windows11&logoColor=white" alt="Download for Windows" height="42"></a>

<sub>Free · 2.7 MB installer · no admin rights · English & French</sub>

<br><br>

**[Features](#-features)** · **[Install](#-install)** · **[Shortcuts](#%EF%B8%8F-gestures--shortcuts)** · **[Privacy](#-privacy)** · **[Build](#%EF%B8%8F-build-from-source)** · **[Changelog](CHANGELOG.md)** · **[Français](README.fr.md)**

</div>

<br>

## ✨ Why Rusty Island

Rusty Island is a small black capsule that sits at the top of your screen. Hover it and it opens into a panel with what you're listening to, the lyrics, your next meeting, a timer and the apps using your camera. Move away and it folds back.

<table>
<tr>
<td width="33%" valign="top">

**🪶 Light**<br>
<sub>One 1.3 MB native executable. No Electron, no web view, no background service.</sub>

</td>
<td width="33%" valign="top">

**🎞️ Smooth**<br>
<sub>Drawn on the GPU with Direct2D. Every frame is timed to your display's refresh, at 60, 120 or 144 Hz, and moved by real spring physics.</sub>

</td>
<td width="33%" valign="top">

**🔒 Private**<br>
<sub>Everything stays on your PC. It can stay out of screen shares and recordings, and it hides private text during calls.</sub>

</td>
</tr>
</table>

<br>

## 🎵 Features

### Now playing, done right

<img src="docs/images/home.png" alt="The open island playing a song" width="100%">

- Works with **any app in the Windows media controls**: Spotify, browsers (YouTube, SoundCloud…) and most players.
- **The cover keeps its real shape**: square for albums, 16:9 for videos. Black bars of YouTube thumbnails are removed and Shorts are cropped, never squeezed.
- **A seek bar you can drag.** It glides with playback and grows a knob under the pointer, and the right side shows the time left.
- The music bars **follow the real audio level**, and the clean title hides the `#hashtags` video sites add.
- Quick timers, CPU / RAM / GPU, weather and a dock that opens every page.

### Live lyrics that flow

<img src="docs/images/lyrics.png" alt="Synced lyrics page" width="100%">

- **Synced lyrics** from [LRCLIB](https://lrclib.net), filled **word by word** when the lyrics have word timing.
- A **spring cascade** that follows the song, and an ambient glow taken from the cover.
- **Romanization** for Japanese (including kanji, read offline by Windows), Korean and Russian / Ukrainian.
- Click a line to jump there, right-click to copy it, and nudge the timing ±0.5 s per song.

### Small when it should be

<img src="docs/images/compact.png" alt="The closed island showing a timer, and a new song preview" width="100%">

The closed island shows the time and a running timer. It drops down briefly for a new song, volume and brightness, low battery, charger, screenshots, network changes and upcoming meetings. It stays out of the way in full-screen apps, presentations and calls.

### Your day, at a glance

<img src="docs/images/calendar.png" alt="Calendar page with meetings" width="100%">

- Meetings from the **Windows calendar** (your Outlook, Google or iCloud accounts) or a **private iCal link**. It reads recurring events, exceptions and time zones.
- A countdown 10 minutes before, then a **Join** button for Teams, Meet, Zoom, Webex and others.
- **Reminders in plain words**: *"call mom in 20 min"*, *"dentist tomorrow 9:30"*, *"gym at 5pm"*. Snooze them from the notification.

### Camera & microphone, under control

<img src="docs/images/privacy.png" alt="Privacy page" width="100%">

- See **which app is using your camera or mic**, and for how long.
- **Turn the camera off** (`Ctrl+Alt+K`) or **mute every microphone** (`Ctrl+Alt+M`) in one keystroke.
- A live **mirror** to check yourself before a call. Nothing is recorded.

<table>
<tr>
<td width="50%" valign="top">

### A real tray menu

<img src="docs/images/menu.png" alt="Tray menu" width="100%">

Right-click the tray icon to get toggles, **volume and screen brightness** sliders (external monitors through DDC/CI), page shortcuts and the display picker.

</td>
<td width="50%" valign="top">

### Light, dark, yours

<img src="docs/images/light.png" alt="Light theme" width="100%">

Three themes, three animation speeds and a *Reduce motion* mode. Battery saver makes it lighter still, and the interface comes in English and French.

<br>

**Also inside:** Weather (Open-Meteo), Notes, Clipboard history, a **Shelf** to park dragged files, a file & link converter (FFmpeg / yt-dlp), System stats, Bluetooth headphone battery, a second clock, and one-click Chat with Claude, Gemini or DeepSeek.

</td>
</tr>
</table>

<details>
<summary><b>More screenshots</b></summary>
<br>
<img src="docs/images/music.png" alt="Music page" width="100%">
<img src="docs/images/weather.png" alt="Weather page" width="100%">
</details>

<br>

## 📦 Install

1. Download **[`ilot-setup-x64.exe`](https://github.com/GogoChad/rusty-island/releases/latest/download/ilot-setup-x64.exe)** from the latest release.
2. Run it. It installs for your user only, without admin rights.
3. The island appears at the top of your main screen. Hover it.

> [!NOTE]
> The installer isn't code-signed yet. If Windows SmartScreen shows *"Windows protected your PC"*, click **More info → Run anyway**.

**Updates:** Rusty Island checks GitHub once a week (or on demand from the tray menu). It installs a new version only after you agree, and checks its SHA-256 fingerprint first.

**Requirements:** Windows 10 or 11, 64-bit. For the converter, optionally install `yt-dlp` and FFmpeg (`winget install yt-dlp.yt-dlp`).

<br>

## ⌨️ Gestures & shortcuts

| Do this | To |
|---|---|
| Hover the island | Open it |
| Scroll on it | Change the volume |
| Drag the closed island | Move it · flick it up to hide it |
| Drop files on it | Keep them on the Shelf, or convert them |
| Right-click a page | Go back Home |
| Right-click the tray icon | Open the menu |

| Shortcut | Action |
|---|---|
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>I</kbd> | Show / hide the island |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>M</kbd> | Mute / unmute every microphone |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>K</kbd> | Turn the camera off / on |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd> | New note |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>O</kbd> | Keyboard control (Tab, arrows, Enter, Esc) |

<sub>The modifier can be changed to Ctrl+Shift or Win+Alt, or turned off, in Settings › More.</sub>

<br>

## 🔒 Privacy

Your notes, reminders, clipboard and settings are stored **only on your PC**. The island talks to the internet only for these:

| Service | Why | What is sent |
|---|---|---|
| [LRCLIB](https://lrclib.net) | Lyrics | Title, artist, duration of the current song |
| [Open-Meteo](https://open-meteo.com) | Weather | The city you chose |
| GitHub | Weekly update check | Nothing personal |
| Your iCal link | Meetings (optional) | Nothing: it is only downloaded |

The built-in diagnostic and log never contain titles, texts, file or network names.

<br>

## 🛠️ Build from source

```powershell
git clone https://github.com/GogoChad/rusty-island
cd rusty-island
cargo build --release --locked
```

The app is `target\release\ilot.exe`. Run it with `--diagnose` for a read-only health report of this PC, saved to `%APPDATA%\rusty-island-diagnostic.txt`.

<details>
<summary><b>Installer, signing, Microsoft Store</b></summary>
<br>

**Installer** (Inno Setup 6):

```powershell
winget install JRSoftware.InnoSetup
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DAppVersion=0.12.0 installer\ilot.iss
```

**Releases:** bump `version` in `Cargo.toml` and push a matching tag (`v0.12.0`). GitHub Actions builds the app and the installer, then attaches them to the release. Add the `SIGN_CERT_PFX_BASE64` and `SIGN_CERT_PASSWORD` secrets to sign both.

**Microsoft Store:** `installer\msix\build-msix.ps1` packs `ilot-x64.msix` with your Partner Center identity (`-IdentityName`, `-Publisher`, `-PublisherName`). The Store signs it. When packaged, start-up goes through a Windows startup task and updates go through the Store.

</details>

<details>
<summary><b>How it's built</b></summary>
<br>

| | |
|---|---|
| Rendering | Direct2D + DirectWrite on a DXGI swap chain shown by DirectComposition, with a CPU fallback |
| Motion | Damped springs solved in closed form, frames timed to the compositor clock |
| Media | Windows media session API (SMTC), audio endpoint peak meter |
| Lyrics | LRC / enhanced LRC parser, Windows Japanese reading API for kanji |
| Calendar | `AppointmentStore` + an iCalendar parser with recurrence rules |
| Privacy | Camera activity monitor, audio sessions, `SetWindowDisplayAffinity` |
| Bindings | [`windows-rs`](https://github.com/microsoft/windows-rs) |

</details>

<br>

<div align="center">

**[Changelog](CHANGELOG.md)** · **[Manual test checklist](TESTS.md)** · **[Report a bug](https://github.com/GogoChad/rusty-island/issues)**

<sub>Made with 🦀 Rust and Direct2D. Lyrics by LRCLIB, weather by Open-Meteo.</sub>

</div>
