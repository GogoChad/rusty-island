# Rusty Island: UI audit and changes

## What was wrong

### Elements drawn on top of each other
| Page | Problem |
|---|---|
| Music | The seek bar and its time labels (y 92–103) were drawn **across the album art and the title/artist text**. Prev/play/next (y 110–150) sat on top of the artist and lyric lines. Prev/next were also drawn twice, so the hover overlay stacked. |
| Timer | The Start/Reset/25 min buttons (y 158–190, centred) were drawn **over the progress ring** and over the state label. |
| Home | The CPU/RAM/GPU/weather text ran **underneath the running-timer pill**. |
| Home | The System hit zone covered the Stop pill, so **clicking ✕ opened System and the timer never stopped**. |
| Settings › Modules | The first row (y 54) overlapped the subtitle (y 53–73). The Weather city button covered that row's on/off dot. Rows were 19 px tall. |
| Weather, Clipboard, Notes | The header buttons (city, Clear, Add) **overlapped the × close button**. |
| Weather | The hourly tiles packed three lines of text into 12–16 px boxes, so the glyphs collided. |

### Usability gaps
- Six of the ten pages (Music, Weather, Timer, Notes, Clipboard, Chat) could only be reached from the tray menu. Home had no navigation.
- Notes: once a note was selected, **Add edited it instead of adding a new one**, and nothing could deselect it, so you couldn't add a second note.
- Clipboard and Notes showed only 6 rows with no scrolling, even though the clipboard keeps 30 entries. Copying an entry back created a duplicate.
- A dropped file's converter could never be dismissed.
- No reminder could be cancelled, and the calendar didn't show which days had reminders.
- The timer button always read "Start / pause", whatever the state. "Do Not Disturb" didn't show which duration was active. The cycle counter also appeared outside Pomodoro.
- Text that didn't fit was cut mid-glyph. There was no hand cursor, so it was hard to tell what was clickable.
- The light theme had no edge, so the island blended into white windows.
- Module names were English-only in French mode, and "Hardware Monitor" actually controlled the battery level.

## What changed

**Layout system.** Every interactive rectangle is now a named constant (or a `const fn`) in one block at the top of `main.rs`. Drawing and hit-testing read the same values, so they can't drift apart. Page headers share one helper: a 22 px title, a subtitle bounded by the header actions, and a consistent icon close button. Header actions always stop before the close button.

**Home**
- The bottom row is now a **page dock** with 10 icons (Music, Lyrics, Weather, Timer, Notes, Clipboard, Calendar, System, Chat, Settings). The hovered page's name appears below it.
- The timer chips turn into a pill showing the remaining time and a ✕ while a timer runs.
- Telemetry and weather are separate, right-aligned chips. Clicking them opens System or Weather.
- A dropped file replaces the dock with the converter, which now has a close button. Format buttons are disabled while a conversion runs.
- The seek bar uses the extrapolated position, so it moves smoothly instead of jumping every 500 ms. It thickens and shows a knob on hover.

**Pages**
- **Music:** artwork on the left, with title, artist, lyric, seek bar and controls in one right-hand column. Nothing overlaps.
- **Timer:** ring on the left; mode selector, controls and Do Not Disturb on the right. The main button reads Start, Pause or Resume. The third button is *+5 min* (Countdown) or *Skip phase* (Pomodoro). DND shows "n min left" and highlights the active duration.
- **Notes:** separate New, Edit and Delete buttons. Clicking a selected note deselects it. The wheel scrolls the list, with a scrollbar.
- **Clipboard:** scrollable, with a "Copy" hint on hover and a "Copied" flash. Re-copied text moves to the top instead of duplicating.
- **Calendar:** dots on days with reminders, a Today button, and the wheel changes month. The footer shows the next reminder (or the selected day's) as "today 18:30" or "tomorrow 09:00", with a ✕ to cancel it.
- **Weather:** cleaner cards and taller hourly tiles. Shows a hint when the module is off.
- **System:** card values fit. "Off" means the module is disabled; "N/A" means no counter is available.
- **Settings:** General/Modules tabs. Language, theme and animation speed are segmented controls. Modules is a 2 × 5 grid of real toggle switches with localized names and hints.
- **Peek:** artwork, then title and artist on two lines, with the equalizer, all vertically centred.

**Polish**
- Segoe Fluent Icons (falls back to MDL2 Assets on Windows 10) for the dock and icon buttons.
- Ellipsis trimming on all UI fonts.
- Hand cursor over anything clickable.
- Consistent hover states.
- A 1 px edge on the light-theme island and tray menu.
- Friendlier empty states.

## Files touched
- `src/render.rs`: new `h1`, `tiny` and icon fonts, ellipsis trimming, `outline`, `glyph`, `notch_outline`.
- `src/main.rs`: layout constants, all page drawing and click handling, the dock, hand cursor, wheel scrolling, clipboard de-duplication.
- `src/sys.rs`: local-time helpers for reminders, plus a unit test.
- `src/extra.rs`: the note dialog title now says "Edit note" when editing.

`cargo test --release`: 8 passed. `cargo build --release`: no warnings.

## 0.8.0: quality-of-life update

### Typing and feedback
- The PowerShell input boxes (about one second to appear, and a foreign look) are replaced by an editor drawn inside the island: one field, live preview, Save and Cancel buttons, Enter, Esc, Ctrl+V, Ctrl+arrows and Ctrl+Backspace, and IME placement at the caret. The island takes keyboard focus only while the editor is open (`WM_MOUSEACTIVATE` returns `MA_ACTIVATE` then), and the draft survives if the panel closes.
- Reminders are parsed in Rust (`sys::parse_reminder`, unit-tested) instead of a PowerShell regex. The parser understands relative times, `18h30` and `5pm`, today, tomorrow and weekdays in English and French, and the day picked in the calendar. The field shows what the reminder will be, or why it can't be created.
- A bottom "toast" offers Undo (deleted note, cancelled reminder, cleared clipboard, ignored app) and Snooze (+5 min, +1 h) for reminders. On Home it takes the dock's row instead of covering it.

### Less noise
- Previews now appear only for a new song, at most once per 2 minutes per song. They are skipped in full screen, during presentations, while the camera or microphone is on, and while the panel is open.
- Quiet hours and "silent during calls" join quiet mode and Do Not Disturb; the camera and mic watcher also runs for "silent during calls".
- Ignored media apps: the media thread skips sessions from muted apps (`SourceAppUserModelId`) and picks another session, preferring one that is playing.

### Navigation
- A settings choice reopens on Home or on the last page, which is remembered across restarts. Right-click on a page goes back to Home. On Home, right-clicking the title copies the song.
- Closing waits 250 to 700 ms depending on the animation speed, and never closes while typing or converting.
- New Settings tabs: General (with a fourth animation choice, "Reduced"), Comfort, and Modules.

### Smaller touches
- The remaining time shows as text in the closed island. Hovering the system or weather chip expands it in place to show details, without covering the player controls.
- Export and import settings as JSON. Import restarts the app. Only expected file names are ever written.
- Three-step tour on first run, a "what's new" peek after an update, and hiding the island is remembered.

### Lyrics in other scripts
- Kanji are romanized with Windows' built-in `JapanesePhoneticAnalyzer` on a dedicated STA thread; it refuses MTA. Particles are spaced, は and へ are read "wa" and "e", and っ stays correct across words. The analyzer only answers when Japanese is added in Windows. Otherwise the app detects it and the `Aa` button offers to open the language settings.
- Rendering fixes:
  - Width measurement now uses the same font as drawing (kanji-only lines in Japanese songs were measured with the Chinese font).
  - Japanese and Chinese UI text gets the right locale, so Japanese songs get Japanese glyph forms.
  - Text is no longer clipped vertically, because the taller fallback fonts used to lose their tops.
  - The small lyric fonts now trim with "…".
  - Mojibake repair now also covers Cyrillic and Korean.

### Not verified
- Live interaction (focus, typing, IME, file dialogs) was not exercised in the real window. All screens were rendered offscreen and checked.
- The kanji reading path could not run on this PC (no Japanese installed). Its formatting is unit-tested with sample readings.

## 0.9.0: smoothness

### What limited it
- Every frame was drawn by Direct2D into a memory bitmap and handed whole to `UpdateLayeredWindow`: about 2 MB copied per frame at 150 % scaling, and the main cause of dropped frames on 120/144 Hz screens.
- Animations stepped by the wall-clock time since the previous frame (capped at 50 ms). Small scheduling delays became visible jitter. The first frame after a pause also jumped by 50 ms, because the clock was stale.
- Springs were integrated with fixed steps, and snapped to rest at 0.05 units. For the lyric scroll that is 5 % of a line, so a visible jump at the end of every scroll.

### What changed
- **Renderer** (`render.rs`): Direct3D 11 device (hardware, else WARP) → `ID2D1DeviceContext` → flip-model swap chain for composition (premultiplied alpha, one frame of latency) → DirectComposition visual. The window uses `WS_EX_NOREDIRECTIONBITMAP`. Because that window no longer hit-tests by pixel alpha, a window region that follows the island keeps clicks passing through everywhere else. A reset GPU is rebuilt on the next tick. The CPU path remains for the tray menu, as a fallback, and with `RUSTY_CPU=1`.
- **Frame clock**: `DwmGetCompositionTimingInfo` gives the next vblank. Each frame is computed for the refresh it will be shown on, so steps are whole refresh periods. Present waits for the refresh instead of `DwmFlush`.
- **Springs**: exact closed-form solution (under-damped, critical and over-damped), set by response and damping like SwiftUI. Results are identical at any frame rate, which is unit-tested. Values from 0 to 1 settle at 0.0005. The island's width leads its height by 35 ms when opening, and the order reverses when closing. Opening bounces about 2 %, closing doesn't bounce.
- **Content layer**: the open panel is drawn into its own bitmap, then composited with opacity, scale (0.94 to 1), a Gaussian blur that fades out, and a gradient opacity mask that reveals rows from top to bottom. On a page change the previous layer is kept and slides out while the new one slides in. The direction follows navigation depth: Home, then a page, then the editor.
- **Shared elements**: the album art flies from the preview to its place on Home, and the timer flies from the closed island to its chip.
- **Micro-interactions**:
  - press-to-scale on buttons, chips, dock icons and transport controls;
  - one dock highlight that glides between icons;
  - rolling digits for the clock and timers (the common prefix stays fixed);
  - the toast pops in with a light bounce;
  - the music bars follow `IAudioMeterInformation` peaks from the default output, falling back to the old procedural bars.

### Verified
- `cargo test`: 16 passed, including the 4 new spring tests.
- Offscreen GPU renders:
  - every page in both themes;
  - mid-animation frames: opening, page slide, art flight, toast pop, dock glide, press, rolling clock;
  - the same set on the CPU fallback.
- Window region: 308×44 for the closed island, 380×56 for the preview, 704×288 for the open panel with its shadow.
- Not checked live: the motion on a real display. The test machine was running a full-screen app, so the island stayed hidden as designed.

## 0.10.0: privacy

### Found
- The camera/mic dots relied on the `LastUsedTimeStart/Stop` values of the CapabilityAccessManager registry log, read by a PowerShell process started every 3 s. On recent Windows 11 builds (this test PC: 26300) those values are no longer written: the log moved to a database only the system can read. `reg query` finds the keys, but no usage entries in them. On those builds the dots could not light up.

### What changed
- **Usage sources** (`privacy.rs`), merged into one list:
  - `MFCreateSensorActivityMonitor`: Windows' own camera activity reports, with the process ids streaming each camera. Event-driven.
  - Active audio sessions (`IAudioSessionManager2`) on every capture endpoint, polled once a second.
  - The registry log, still read for builds that write it. Registry change notifications wake the watcher.
  - Process ids become app names through the image path and a small name table.
  - Start times come from when the island first saw each use, so they are counted from the island's start.
  - No process is spawned.
- **Camera off for apps**: writes `Value = Deny` to the HKCU `webcam` consent key, the same switch as Settings › Privacy › Camera. "Turn on" writes `Allow`.
- **Camera device off/on**: Rusty Island restarts itself elevated with `--camera-device off|on` (UAC prompt). The elevated copy uses SetupDi with `DIF_PROPERTYCHANGE` and `DICS_FLAG_GLOBAL`, as Device Manager does, then exits.
  - It covers the Camera class, plus Imaging-class devices driven by `usbvideo` (scanners are excluded).
  - Infrared cameras are skipped so Windows Hello keeps working.
- **Mute everything**: `IAudioEndpointVolume::SetMute` on every active capture endpoint. The ids it muted are remembered, so unmuting restores only those (plus the default device).
- **Mirror**: `MediaCapture` + `MediaFrameReader` (BGRA, CPU memory).
  - It tries exclusive control first, then shared read-only when a call app holds the camera.
  - Frames are centre-cropped to 16:9, scaled to 480 × 270 and flipped.
  - They are kept in memory only, and the capture stops when the page closes.
- **Alerts**:
  - An app that newly starts using the camera or mic brings down a preview with its name; when the panel is open, a toast with "See" instead.
  - Rusty Island's own mirror never alerts.
  - Calls already running at start-up don't alert either.
- **Private text in calls**: during a call by another app, clipboard and note rows become bars and reminder titles are hidden. A click reveals them until the call ends.
- **Invisible in screen shares**: `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`.
- **Closed island**: green dot = in use, red dot = microphone muted, crossed camera = camera switched off.
- **Shortcuts**:
  - Ctrl+Alt+M toggles mic mute (it overrides Word's "insert comment" while the island runs).
  - Ctrl+Alt+K toggles the camera for apps.
  - Ctrl+Alt+I still hides the island.

### Verified
- `cargo test`: 21 passed, including 5 new tests for app names, usage ordering, tracking, IR filtering and mirror scaling.
- A read-only run against this PC's real state: the camera monitor, microphone sessions, device enumeration and default-mic mute state all answered. Counts only were recorded.
- `--camera-device on` run as a harmless no-op (cameras already on): the device enumeration exits 0.
- The app ran live: it stays up, the window is created, and `SetWindowDisplayAffinity` returns success with the option on.
- Offscreen renders with made-up data:
  - the page in both themes and both languages;
  - the off, device-off and muted states;
  - the mirror and its error state;
  - masked clipboard and notes;
  - the closed-island marks and the alert preview.

### Not verified (they change real settings, or need a camera in front of someone)
- Apps actually being blocked after "Turn off".
- The UAC device switch.
- Muting with a real call.
- The mirror on a real camera.
- An alert raised by a real app.
- Invisibility in a real screen share.


## 0.11 — reliability, comfort, signals

### Fixed
- **Exit code 2170 on close.** The app object was left in thread-local storage when the process ended, so its Direct2D/COM objects were released during Windows' shutdown of the thread. It is now dropped explicitly after the message loop. A live run of a renamed copy closes with code 0 and logs "closed".
- **"Check for updates" in the tray never worked.** The script took `-English` as `[bool]`, which `powershell -File` cannot convert from text, so it failed before doing anything. It is now a switch. The script was also saved without a BOM, so Windows PowerShell 5.1 showed broken accents ("Ã "); it is now UTF-8 with BOM.
- **Time zones.** Windows returns zone keys with garbage after the terminating NUL; keys are now cut at the first NUL (found by the new zone test).

### Structure
- `main.rs` went from about 5,000 to 2,900 lines: drawing helpers, Home, Settings, Privacy, the other pages, the text editor, toasts and the tray menu now live in their own files (`ui`, `home`, `settings`, `privacy_page`, `pages`, `editor`, `toast`, `tray`). Only whole methods were moved; nothing was rewritten.
- New: `log` (events only, rotates at 256 KB, panic hook), `diag` (`ilot.exe --diagnose`, read-only), `watch` (one thread for volume, brightness, power, screenshots, network, headphones), `shelf`, `hotkeys`, `zones`, `update`, `more` (Settings › More, shelf page, OSD, keyboard control).

### Honest limits
- Screen readers: keyboard control announces the page through the window title; there is no UI Automation tree, so a screen reader cannot list the buttons.
- The meeting countdown uses the island's own reminders, not Outlook or Teams calendars.
- The portable copy only checks the version and opens the release page; downloading and installing is done by the installed copy's updater, after the user agrees, with a SHA-256 check.
- Brightness is only readable on laptop panels; the Wi-Fi name is the network profile name; Bluetooth battery only for devices that report it to Windows.
- Updates need published releases in `GogoChad/rusty-island` (or another repository set in the `update-repo` setting).

### Checked here
- `cargo test --release`: 27 passed, 2 ignored (read-only checks against live hardware, both passing when run).
- `ilot.exe --diagnose` on this PC: 16 of 16 checks OK after moving keyboard control from Ctrl+Alt+Space (taken by another app) to Ctrl+Alt+O.
- Offscreen renders of every new screen, in French and English.

### Not verified (need real hardware or change real settings)
- See [TESTS.md](TESTS.md): drag-out of shelf files, brightness and battery alerts on a laptop, follow-the-mouse on two screens, headphone battery, the updater installing a real release, signing with a real certificate.

## 0.12 — tray menu, brightness, calendar, logo, Store package

### New
- `menu.rs`: the tray menu redrawn as a control centre: toggle tiles, volume and brightness sliders (press and drag), an icon list, Hide and Quit. It fades and scales in over 170 ms, and its window height fits each page.
- `light.rs`: brightness of laptop panels (WMI `WmiSetBrightness`) and external monitors (DDC/CI, `SetMonitorBrightness`), applied on the watch thread. Only the latest slider value is sent, because DDC/CI is slow.
- `calendar.rs`: meetings from the Windows calendar (`AppointmentStore`, read-only) and from a pasted iCalendar link. It handles folding, escapes, DTSTART/DTEND/DURATION, TZID with Windows or IANA names, and DAILY/WEEKLY/MONTHLY/YEARLY rules with INTERVAL, COUNT, UNTIL, BYDAY (also ordinals such as 2TU), BYMONTHDAY, EXDATE and RECURRENCE-ID. All-day and cancelled events are skipped, and video links are detected. Only the start, end, title and link are kept, in memory.
- `build.rs`: writes a `.res` file (icon group plus version information) with no external tool, and passes it to the MSVC linker.
- `installer\msix`: AppxManifest with the startup task, the `appointments` and `webcam` capabilities, and `runFullTrust` plus `allowElevation`. `build-msix.ps1` generates the Store logos and packs the package with makeappx. When packaged, start-up goes through `StartupTask` and updates through the Store.

### Fixed during this work
- A first version loaded the tray icon with `LoadIconMetric`, which only exists in Common Controls 6. The exe asks for no such manifest, so it would not have started (0xC0000139). It now uses `LoadImageW` at the tray icon size for the window's DPI.

### Checked here
- `cargo test --release`: 33 passed, 3 ignored (read-only checks against live hardware).
- `makeappx pack` accepts the manifest (package created, not installed).
- `ilot.exe --diagnose`: 17 of 17 checks pass. The Windows calendar is readable. Neither monitor exposes a DDC/CI channel (`GetPhysicalMonitorsFromHMONITOR` returns 0x80070490 for both, also outside the sandbox), so the brightness slider shows "not adjustable" on this PC.
- A copy with renamed window classes was run for real. It reads the Windows calendar, its tray menu opens at 336 × 480 and resizes to 456 px for the page grid with the bottom edge kept, Escape closes it, and the process exits with code 0.
- Offscreen renders: the menu (dark and light, opening frame, hover, drag, pages, displays, no DDC/CI), the calendar with meetings, the link editor, the Join toast and Settings › More.

### Not verified
- Dragging the sliders on real hardware: it would change this PC's volume and brightness.
- A real meeting toast, an iCal link from a real account, and a Store submission.
### Player pass (still 0.12)
- The cover was drawn by scaling the bitmap to the frame, so a 16:9 thumbnail was squeezed into the 64 px square. `Renderer::decode_cover` now keeps a copy at most 512 px wide or tall (Fant filter) and finds the picture inside black bars (`content_box`: only non-square images, even bars, a video-shaped result; unit-tested). `image_fill` draws it aspect-fill, with high-quality cubic sampling on the GPU. The Home frame widens to the picture's shape (1:1 to 16:9) on a spring, and covers cross-fade over 350 ms.
- Seek bar: the shown fraction is a spring that follows `pos()`, which smooths the ±0.5 s corrections browsers send. Hover emphasis is a spring (thickness, knob, labels). Pressing starts a drag with capture, and the seek is sent on release and held for 1.5 s until the player reports it.
- Titles: trailing hashtags are hidden (`clean_title`, unit-tested). Marquee text fades at its edges through a layer with a gradient opacity brush.
- Checked: 36 tests pass; offscreen renders (letterboxed video, Shorts pillarbox, album, hover, drag, mid-change, Music page); and a renamed live copy opened its panel on the GPU path and exited with code 0.