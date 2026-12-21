# Changelog

All notable changes to Rusty Island. Versions before 0.7 are in the git history.

## Unreleased

- The second glow of the lyrics page uses a neighbouring hue of the cover. Before, warm covers got a green halo.

## 0.12 — December 2026

**Tray menu** · Right-click the tray icon for a control-centre menu: toggle tiles (full screen, keep open, startup, quiet), **volume** and **brightness** sliders (click the speaker to mute), page shortcuts and the display picker. It opens with a short fade, and its height fits each page.

**Brightness** · External monitors through DDC/CI, laptop panels through WMI. A screen that doesn't answer shows *"Screens not adjustable from Windows"*. To fix it, turn on DDC/CI in the monitor's own menu and connect it straight to the graphics card.

**Meetings** · The Windows calendar and a private iCal link (Outlook, Google, iCloud) are read every 5 minutes, read-only. A countdown appears 10 minutes before a meeting, then a **Join** button for Teams, Meet, Zoom, Webex, Whereby, Jitsi, Skype and GoTo. Recurring events, exceptions and Windows / IANA time zones are supported.

**Player** · The cover keeps its real shape (square or 16:9), black bars of video thumbnails are removed, and Shorts are cropped instead of squeezed. Covers cross-fade. The seek bar glides, grows a knob under the pointer, can be **dragged**, and shows the time left. Trailing `#hashtags` are hidden, and long titles fade at the edges. Without lyrics, the second line shows the artist.

**App** · `ilot.exe` carries its icon and version information. An MSIX package for the Microsoft Store is included.

## 0.11

- **Shelf**: drop files on the island to keep them, then drag them out to a folder, mail or chat.
- **System alerts**: volume and brightness, low battery, charger, saved screenshot, network and VPN changes.
- **System page**: current network and Bluetooth headphone battery.
- Meeting countdown on the closed island, a **second clock**, a quick note (`Ctrl+Alt+N`) and **keyboard control** (`Ctrl+Alt+O`).
- Configurable shortcut modifier, a **battery saver** mode, and the island can follow the mouse across screens.
- Built-in **diagnostic** and error log, weekly update checks with SHA-256 verification, and optional code signing.

## 0.10 — Privacy

- A **Privacy** page that shows which apps use the camera or microphone, and since when.
- Alerts when an app turns them on, camera and microphone **kill switches**, and a device-level camera switch.
- A live **mirror**, private text hidden during calls, and an option to keep the island out of screen shares.

## 0.9 — Motion

- GPU rendering with Direct2D, a DXGI swap chain and DirectComposition, with a CPU fallback.
- Frames timed to the display's refresh, and closed-form spring animations.
- Shared-element transitions, page slides, a rolling clock, and music bars driven by the real audio level.

## 0.8 — Comfort

- **Inline editing** of notes, reminders and the weather city, with IME support.
- Natural-language reminders, **Undo**, snooze, quiet hours, and silence during calls.
- Ignored apps, settings backup, a first-run tour, and better CJK and Cyrillic display.

## 0.7 — Lyrics

- A full-page lyrics view with word-by-word fill, a spring cascade and an ambient glow.
- Romanization for Japanese, Korean and Cyrillic, plus a per-song timing offset.
- More robust lyrics search, and support for many writing systems.
