//! 0.11 additions on the island: Settings › More, the file shelf, system alerts (volume and brightness,
//! battery, screenshots, network), battery saver, following the mouse across screens, and keyboard control.

use super::*;

// ── Settings › More ──────────────────────────────────────────────────────────────
pub(super) const MORE_ROWS: [f32; 6] = [70.0, 102.0, 134.0, 166.0, 198.0, 230.0];
const fn seg_s(y: f32, n: usize, i: usize, w: f32) -> Rect {
    (OX + OPEN.0 - 20.0 - w * n as f32 + w * i as f32, y + 4.0, w, 24.0)
}
/// Buttons laid out right to left from the panel edge: widths, gap 6.
const fn right_row(y: f32, widths: &[f32], i: usize) -> Rect {
    let mut x = OX + OPEN.0 - 20.0;
    let mut k = widths.len();
    while k > i {
        k -= 1;
        x -= widths[k];
        if k > i {
            x -= 6.0;
        }
    }
    (x, y + 4.0, widths[i], 24.0)
}
pub(super) const HOTKEY_SETS: [Rect; 4] = [seg_s(MORE_ROWS[0], 4, 0, 80.0), seg_s(MORE_ROWS[0], 4, 1, 80.0), seg_s(MORE_ROWS[0], 4, 2, 80.0), seg_s(MORE_ROWS[0], 4, 3, 80.0)];
pub(super) const POWER: [Rect; 3] = [seg_s(MORE_ROWS[1], 3, 0, 120.0), seg_s(MORE_ROWS[1], 3, 1, 120.0), seg_s(MORE_ROWS[1], 3, 2, 120.0)];
pub(super) const PLACE: [Rect; 2] = [seg_s(MORE_ROWS[2], 2, 0, 130.0), seg_s(MORE_ROWS[2], 2, 1, 130.0)];
const ALERT_W: [f32; 4] = [112.0, 84.0, 124.0, 84.0];
pub(super) const ALERTS: [Rect; 4] = [right_row(MORE_ROWS[3], &ALERT_W, 0), right_row(MORE_ROWS[3], &ALERT_W, 1), right_row(MORE_ROWS[3], &ALERT_W, 2), right_row(MORE_ROWS[3], &ALERT_W, 3)];
const EXTRA_W: [f32; 3] = [156.0, 128.0, 128.0];
pub(super) const EXTRAS: [Rect; 3] = [right_row(MORE_ROWS[4], &EXTRA_W, 0), right_row(MORE_ROWS[4], &EXTRA_W, 1), right_row(MORE_ROWS[4], &EXTRA_W, 2)];
const TOOL_W: [f32; 3] = [104.0, 88.0, 132.0];
pub(super) const TOOLS: [Rect; 3] = [right_row(MORE_ROWS[5], &TOOL_W, 0), right_row(MORE_ROWS[5], &TOOL_W, 1), right_row(MORE_ROWS[5], &TOOL_W, 2)];

// ── Shelf ────────────────────────────────────────────────────────────────────────
pub(super) const SHELF_CLEAR: Rect = (HDR_R - 84.0, 18.0, 84.0, 28.0);
pub(super) const SHELF_COPY: Rect = (SHELF_CLEAR.0 - 8.0 - 112.0, 18.0, 112.0, 28.0);
/// Row buttons, from the right: 0 remove, 1 open.
pub(super) const fn shelf_button(row: usize, k: usize) -> Rect {
    let r = list_row(row);
    (r.0 + r.2 - 32.0 - k as f32 * 32.0, r.1 + 2.0, 28.0, r.3 - 4.0)
}

/// Peek shown for volume / brightness: (kind 0 volume, 1 brightness), level 0–1, muted, until.
#[derive(Clone, Copy)]
pub(super) struct Osd {
    pub kind: u8,
    pub level: f32,
    pub muted: bool,
    pub until: Instant,
}

impl App {
    // ── Settings › More ──────────────────────────────────────────────────────────

    pub(super) unsafe fn draw_more_settings(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.95);
        let dim = rgba(colors.foreground, 0.56);
        let labels = if en {
            ["Shortcuts", "Power saving", "Position", "Alerts", "Extras", "Tools"]
        } else {
            ["Raccourcis", "Économie d’énergie", "Position", "Alertes", "En plus", "Outils"]
        };
        for (k, y) in MORE_ROWS.iter().enumerate() {
            r.text(labels[k], &r.body, (OX + 20.0, *y + 1.0, 200.0, 30.0), fg, 0);
            if k + 1 < MORE_ROWS.len() {
                r.round((OX + 20.0, y + 31.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.06));
            }
        }
        let sets: Vec<&str> = (0..4).map(|i| hotkeys::set_label(i, en)).collect();
        self.segmented(&HOTKEY_SETS, &sets, self.hotkey_set, colors);
        let keys = "+ I, M, K, N, O";
        let hint_x = OX + 128.0;
        r.text(keys, &r.tiny, (hint_x, MORE_ROWS[0] + 2.0, HOTKEY_SETS[0].0 - hint_x - 10.0, 30.0), dim, 2);
        self.segmented(&POWER, &if en { ["With saver", "Always", "Never"] } else { ["Avec l’économiseur", "Toujours", "Jamais"] }, self.power_mode as usize, colors);
        let saving_now = if self.power_saving { if en { "on now" } else { "actif" } } else { "" };
        r.text(saving_now, &r.tiny, (OX + 190.0, MORE_ROWS[1] + 2.0, POWER[0].0 - OX - 200.0, 30.0), rgba(colors.accent, 1.0), 2);
        self.segmented(&PLACE, &if en { ["Chosen screen", "Follows the mouse"] } else { ["Écran choisi", "Suit la souris"] }, usize::from(self.follow_mouse), colors);
        let alerts = if en { ["Volume, light", "Battery", "Screenshots", "Network"] } else { ["Volume, lumière", "Batterie", "Captures d’écran", "Réseau"] };
        for (i, b) in ALERTS.iter().enumerate() {
            self.setting_button(*b, alerts[i], self.alerts & (1 << i) != 0, colors);
        }
        let zone = if self.second_zone == 0 {
            if en { "Second clock: off".to_owned() } else { "2e horloge : non".to_owned() }
        } else if en {
            format!("Second clock: {}", zones::city(self.second_zone, en))
        } else {
            format!("2e horloge : {}", zones::city(self.second_zone, en))
        };
        self.setting_button(EXTRAS[0], &zone, self.second_zone != 0, colors);
        self.setting_button(EXTRAS[1], if en { "Camera history" } else { "Historique caméra" }, self.keep_history, colors);
        self.setting_button(EXTRAS[2], if en { "Windows calendar" } else { "Agenda Windows" }, self.agenda_windows, colors);
        let status = match self.update.lock().unwrap().clone() {
            Some(update::Outcome::Checking) => if en { "Checking…".to_owned() } else { "Vérification…".to_owned() },
            Some(update::Outcome::UpToDate(v)) => if en { format!("{v} · up to date") } else { format!("{v} · à jour") },
            Some(update::Outcome::Newer { version, .. }) => if en { format!("{version} available") } else { format!("{version} disponible") },
            Some(update::Outcome::NoRelease) => if en { "No release published".to_owned() } else { "Aucune version publiée".to_owned() },
            Some(update::Outcome::Offline) => if en { "Offline".to_owned() } else { "Hors ligne".to_owned() },
            None => format!("v{}", env!("CARGO_PKG_VERSION")),
        };
        r.text(&status, &r.tiny, (OX + 100.0, MORE_ROWS[5] + 2.0, TOOLS[0].0 - OX - 110.0, 30.0), dim, 2);
        let tools = if en { ["Diagnostic", "Log", "Check updates"] } else { ["Diagnostic", "Journal", "Mises à jour"] };
        for (i, b) in TOOLS.iter().enumerate() {
            self.setting_button(*b, tools[i], false, colors);
        }
    }

    pub(super) fn click_more_settings(&mut self, hwnd: HWND) {
        let m = self.mouse;
        let en = self.english;
        if let Some(i) = HOTKEY_SETS.iter().position(|b| inside(*b, m)) {
            self.hotkey_set = i;
            hotkeys::save(i);
            let taken = unsafe { hotkeys::register(hwnd, i) };
            if !taken.is_empty() {
                let names: Vec<String> = taken.iter().map(|id| hotkeys::label(i, *id, en)).collect();
                log::warn(&format!("shortcuts already used by another app: {}", names.join(", ")));
                self.show_toast(if en { format!("Used by another app: {}", names.join(", ")) } else { format!("Déjà pris par une autre appli : {}", names.join(", ")) }, Vec::new(), 6);
            }
        } else if let Some(i) = POWER.iter().position(|b| inside(*b, m)) {
            self.power_mode = i as u8;
            extra::save_text("power-mode", &i.to_string());
        } else if let Some(i) = PLACE.iter().position(|b| inside(*b, m)) {
            self.follow_mouse = i == 1;
            extra::save_flag("follow-mouse", self.follow_mouse);
        } else if let Some(i) = ALERTS.iter().position(|b| inside(*b, m)) {
            self.alerts ^= 1 << i;
            extra::save_text("alerts", &self.alerts.to_string());
        } else if inside(EXTRAS[0], m) {
            self.second_zone = (self.second_zone + 1) % zones::CITIES.len();
            zones::save(self.second_zone);
        } else if inside(EXTRAS[1], m) {
            self.keep_history = !self.keep_history;
            extra::save_flag("privacy-keep", self.keep_history);
            privacy::KEEP_HISTORY.store(self.keep_history, Ordering::Relaxed);
            if !self.keep_history {
                privacy::forget_history();
            }
        } else if inside(EXTRAS[2], m) {
            self.agenda_windows = !self.agenda_windows;
            extra::save_flag("agenda-windows", self.agenda_windows);
            self.agenda.refresh();
        } else if inside(TOOLS[0], m) {
            self.run_diagnostic();
        } else if inside(TOOLS[1], m) {
            open_in_notepad(&log::path());
        } else if inside(TOOLS[2], m) {
            // Installed copy: the installer's updater (asks, downloads, checks the SHA-256, installs).
            // Portable copy: a version check only; a newer release opens its page.
            if extra::check_updates(en).is_ok() {
                self.show_toast(if en { "Looking for updates · a window will tell you".to_owned() } else { "Recherche de mise à jour · une fenêtre va s’ouvrir".to_owned() }, Vec::new(), 5);
            } else {
                update::check(self.update.clone(), hwnd.0 as isize);
                self.update_told = false;
            }
        }
    }

    fn run_diagnostic(&mut self) {
        let en = self.english;
        self.show_toast(if en { "Running the diagnostic…".to_owned() } else { "Diagnostic en cours…".to_owned() }, Vec::new(), 6);
        if let Ok(exe) = std::env::current_exe() {
            std::thread::spawn(move || {
                let ok = std::process::Command::new(exe).arg("--diagnose").status().is_ok();
                if ok {
                    open_in_notepad(&diag::path());
                }
            });
        }
    }

    // ── Shelf ────────────────────────────────────────────────────────────────────

    pub(super) unsafe fn draw_shelf(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let n = self.shelf.len();
        let subtitle = if n == 0 {
            if en { "Drop files on the island to keep them here".to_owned() } else { "Dépose des fichiers sur l’îlot pour les garder ici".to_owned() }
        } else if en {
            format!("{n} file{} · drag one out to drop it anywhere", if n > 1 { "s" } else { "" })
        } else {
            format!("{n} fichier{} · fais-en glisser un pour le déposer ailleurs", if n > 1 { "s" } else { "" })
        };
        self.draw_page_header(if en { "Shelf" } else { "Étagère" }, &subtitle, if n > 0 { SHELF_COPY.0 - 8.0 } else { HDR_R }, colors);
        if n == 0 {
            let text = if en { "Files stay where they are: the shelf only remembers them." } else { "Les fichiers restent à leur place : l’étagère s’en souvient." };
            self.empty_state(glyph::SHELF, text, (OX + 20.0, 80.0, OPEN.0 - 40.0, 150.0), colors);
            return;
        }
        self.setting_button(SHELF_COPY, if en { "Copy all" } else { "Tout copier" }, false, colors);
        self.setting_button(SHELF_CLEAR, if en { "Clear" } else { "Vider" }, false, colors);
        let scroll = self.list_scroll.min(n.saturating_sub(LIST_ROWS));
        for (row, path) in self.shelf.iter().skip(scroll).take(LIST_ROWS).enumerate() {
            let rect = list_row(row);
            let hovered = self.hover(rect);
            let missing = !path.exists();
            r.round(rect, 9.0, rgba(colors.foreground, if hovered { 0.1 } else { 0.045 }));
            let icon = if path.is_dir() { glyph::FOLDER } else { glyph::FILE };
            r.glyph(icon, (rect.0 + 6.0, rect.1, 26.0, rect.3), false, rgba(colors.accent, if missing { 0.35 } else { 0.9 }));
            let details = shelf::details(path, en);
            let details_w = 190.0;
            let right = if hovered { shelf_button(row, 1).0 - 8.0 } else { rect.0 + rect.2 - 12.0 };
            r.text(&shelf::name(path), &r.small, (rect.0 + 36.0, rect.1, right - details_w - rect.0 - 44.0, rect.3), rgba(colors.foreground, if missing { 0.45 } else { 0.9 }), 0);
            r.text(&details, &r.tiny, (right - details_w, rect.1, details_w, rect.3), rgba(colors.foreground, 0.5), 2);
            if hovered {
                self.icon_button(shelf_button(row, 1), glyph::OPEN, colors);
                self.icon_button(shelf_button(row, 0), glyph::CLOSE, colors);
            }
        }
        self.list_scrollbar(n, colors);
    }

    /// Row of the shelf under the pointer (not on its buttons), for dragging a file out.
    pub(super) fn shelf_row_at(&self, p: (f32, f32)) -> Option<usize> {
        if !self.open || self.settings_open || self.editor.is_some() || self.page != ContentPage::Shelf {
            return None;
        }
        let scroll = self.list_scroll.min(self.shelf.len().saturating_sub(LIST_ROWS));
        (0..LIST_ROWS.min(self.shelf.len().saturating_sub(scroll)))
            .find(|i| inside(list_row(*i), p) && !inside(shelf_button(*i, 0), p) && !inside(shelf_button(*i, 1), p))
            .map(|i| scroll + i)
    }

    pub(super) fn click_shelf(&mut self) {
        let m = self.mouse;
        let en = self.english;
        if self.shelf.is_empty() {
            return;
        }
        if inside(SHELF_CLEAR, m) {
            let items = std::mem::take(&mut self.shelf);
            shelf::save(&self.shelf);
            self.offer_undo(if en { "Shelf cleared".to_owned() } else { "Étagère vidée".to_owned() }, Undo::Shelf(items));
            return;
        }
        if inside(SHELF_COPY, m) {
            let ok = unsafe { shelf::copy(&self.shelf) };
            let text = match (ok, en) {
                (true, true) => "Copied · paste them in a folder, a chat or an e-mail",
                (true, false) => "Copiés · colle-les dans un dossier, un chat ou un e-mail",
                (false, true) => "These files are no longer there",
                (false, false) => "Ces fichiers ne sont plus là",
            };
            self.show_toast(text.to_owned(), Vec::new(), 4);
            return;
        }
        let scroll = self.list_scroll.min(self.shelf.len().saturating_sub(LIST_ROWS));
        for row in 0..LIST_ROWS.min(self.shelf.len().saturating_sub(scroll)) {
            let i = scroll + row;
            if inside(shelf_button(row, 1), m) {
                open_path(&self.shelf[i]);
                return;
            }
            if inside(shelf_button(row, 0), m) {
                let before = self.shelf.clone();
                let name = shelf::name(&self.shelf.remove(i));
                shelf::save(&self.shelf);
                self.offer_undo(if en { format!("“{name}” removed") } else { format!("« {name} » retiré") }, Undo::Shelf(before));
                return;
            }
        }
    }

    /// Files dropped on the island: kept on the shelf. A single file that can be converted also offers
    /// the converter (on Home), as before; otherwise the shelf opens.
    pub(super) fn drop_files(&mut self, files: Vec<PathBuf>) {
        let en = self.english;
        let added = shelf::add(&mut self.shelf, &files);
        shelf::save(&self.shelf);
        let single = files.len() == 1 && !files[0].is_dir();
        let convertible = single && !extra::formats(&files[0].to_string_lossy()).is_empty();
        self.open_panel();
        self.peek = None;
        if convertible && self.page != ContentPage::Shelf {
            self.source = Some(files[0].to_string_lossy().into_owned());
            self.done = false;
            self.note.clear();
            self.go(ContentPage::Home);
        } else {
            self.settings_open = false;
            self.go(ContentPage::Shelf);
            let text = match (added, en) {
                (0, true) => "Already on the shelf".to_owned(),
                (0, false) => "Déjà sur l’étagère".to_owned(),
                (n, true) => format!("{n} added to the shelf"),
                (n, false) => format!("{n} ajouté{} à l’étagère", if n > 1 { "s" } else { "" }),
            };
            self.show_toast(text, Vec::new(), 3);
        }
    }

    // ── System signals ───────────────────────────────────────────────────────────

    pub(super) unsafe fn update_signals(&mut self, hwnd: HWND, now: Instant, hushed: bool) {
        let en = self.english;
        let info = self.signals.info.lock().unwrap().clone();
        let saving = match self.power_mode { 1 => true, 2 => false, _ => info.saver };
        if saving != self.power_saving {
            self.power_saving = saving;
            privacy::SLOW.store(saving, Ordering::Relaxed);
            log::info(if saving { "power saving on" } else { "power saving off" });
            if saving {
                self.meter = None;
            }
        }
        let events: Vec<watch::Event> = self.signals.events.lock().unwrap().drain(..).collect();
        // The tray menu shows volume and brightness itself.
        let menu_open = self.menu_visible();
        for e in events {
            match e {
                watch::Event::Volume { level, muted } if self.alerts & 1 != 0 && !hushed && !self.open && !menu_open => {
                    self.show_osd(Osd { kind: 0, level, muted, until: now + Duration::from_millis(1400) });
                }
                watch::Event::Brightness(b) if self.alerts & 1 != 0 && !hushed && !self.open && !menu_open => {
                    self.show_osd(Osd { kind: 1, level: b as f32 / 100.0, muted: false, until: now + Duration::from_millis(1400) });
                }
                watch::Event::BatteryLow(level) if self.alerts & 2 != 0 => {
                    let _ = MessageBeep(MB_ICONASTERISK);
                    self.signal_note(if en { format!("Battery low · {level}% · plug in the charger") } else { format!("Batterie faible · {level} % · branche le chargeur") }, 6);
                }
                watch::Event::Charger(on) if self.alerts & 2 != 0 && !hushed => {
                    let level = self.stats.battery.map(|b| format!(" · {b}%")).unwrap_or_default();
                    self.signal_note(match (on, en) {
                        (true, true) => format!("Charging{level}"),
                        (true, false) => format!("En charge{level}"),
                        (false, true) => format!("On battery{level}"),
                        (false, false) => format!("Sur batterie{level}"),
                    }, 3);
                }
                watch::Event::Screenshot(path) if self.alerts & 4 != 0 => {
                    self.last_shot = Some(path);
                    let text = if en { "Screenshot saved" } else { "Capture d’écran enregistrée" };
                    if self.open {
                        let actions = vec![(if en { "Open" } else { "Ouvrir" }.to_owned(), ToastAction::OpenScreenshot), (if en { "Shelf" } else { "Étagère" }.to_owned(), ToastAction::ShelveScreenshot)];
                        self.show_toast(text.to_owned(), actions, 6);
                    } else if !hushed {
                        self.note = text.to_owned();
                        self.note_hint = if en { "Click to open it".into() } else { "Clique pour l’ouvrir".into() };
                        self.done = true;
                        self.peek = Some(now + Duration::from_secs(4));
                        self.shot_peek = self.peek;
                    }
                }
                watch::Event::Network(net) if self.alerts & 8 != 0 && !hushed => {
                    let text = match (&net, en) {
                        (None, true) => "Offline".to_owned(),
                        (None, false) => "Hors ligne".to_owned(),
                        (Some(n), _) => net_label(n, en),
                    };
                    self.signal_note(text, 3);
                }
                _ => {}
            }
        }
        if self.osd.is_some_and(|o| now >= o.until) {
            self.osd = None;
        }
        let outcome = self.update.lock().unwrap().clone();
        if let (Some(update::Outcome::Newer { version, .. }), false) = (outcome, self.update_told) {
            self.update_told = true;
            let installed = std::env::current_exe().is_ok_and(|e| e.with_file_name("CheckForUpdates.ps1").exists());
            let label = match (installed, en) { (true, true) => "Install", (true, false) => "Installer", (false, true) => "See", (false, false) => "Voir" };
            let actions = vec![(label.to_owned(), ToastAction::OpenUpdate)];
            self.show_toast(if en { format!("Rusty Island {version} is available") } else { format!("Rusty Island {version} est disponible") }, actions, 10);
        }
        self.follow_cursor(hwnd);
    }

    /// Volume / brightness level in the closed island's preview (the panel, when open, leaves it to Windows).
    fn show_osd(&mut self, o: Osd) {
        self.osd = Some(o);
        self.note.clear();
        self.note_hint.clear();
        self.done = true;
        self.peek = Some(o.until);
    }

    /// Short message: a toast when the panel is open, a preview otherwise.
    fn signal_note(&mut self, text: String, secs: u64) {
        if self.open {
            self.show_toast(text, Vec::new(), secs);
        } else {
            self.note = text;
            self.note_hint.clear();
            self.done = true;
            self.peek = Some(Instant::now() + Duration::from_secs(secs));
        }
    }

    /// "Follows the mouse": the closed island moves to the screen the pointer is on.
    unsafe fn follow_cursor(&mut self, hwnd: HWND) {
        if !self.follow_mouse || self.open || self.dragging || !self.visible || self.peek.is_some() {
            return;
        }
        let mut cursor = POINT::default();
        if GetCursorPos(&mut cursor).is_err() {
            return;
        }
        let target = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        if target == MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST) {
            return;
        }
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let mut rect = RECT::default();
        if GetMonitorInfoW(target, &mut info).as_bool() && GetWindowRect(hwnd, &mut rect).is_ok() {
            let m = info.rcMonitor;
            let width = rect.right - rect.left;
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, m.left + (m.right - m.left - width) / 2, m.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
            // Same size rules as a DPI change (the new screen may use another scale).
            self.reposition_for_dpi(hwnd, GetDpiForWindow(hwnd));
        }
    }

    /// Volume / brightness bar in the preview area.
    pub(super) unsafe fn draw_osd(&self, o: Osd, x: f32, y: f32, colors: Palette) {
        let r = &self.r;
        let g = match (o.kind, o.muted || o.level <= 0.001) {
            (1, _) => glyph::BRIGHTNESS,
            (_, true) => glyph::MUTE,
            _ => glyph::VOLUME,
        };
        r.glyph(g, (x + 18.0, y + 14.0, 28.0, 28.0), false, rgba(colors.foreground, 0.9));
        let bar = (x + 56.0, y + PEEK.1 / 2.0 - 3.0, PEEK.0 - 120.0, 6.0);
        r.round(bar, 3.0, rgba(colors.foreground, 0.16));
        let level = if o.muted { 0.0 } else { o.level.clamp(0.0, 1.0) };
        if level > 0.0 {
            r.round((bar.0, bar.1, (bar.2 * level).max(6.0), bar.3), 3.0, rgba(colors.accent, 1.0));
        }
        let pct = format!("{:.0}", level * 100.0);
        r.text(&pct, &r.small, (x + PEEK.0 - 58.0, y, 40.0, PEEK.1), rgba(colors.foreground, 0.85), 2);
    }

    // ── Keyboard control ─────────────────────────────────────────────────────────

    /// Ctrl+Alt+O: the island opens and takes the keyboard (Tab / arrows to move, Enter to press, Esc to go back).
    pub(super) unsafe fn start_keyboard(&mut self) {
        self.open_panel();
        self.peek = None;
        self.keyboard = true;
        self.focus = 0;
        let _ = SetForegroundWindow(self.hwnd);
        let _ = SetFocus(self.hwnd);
        self.announce();
    }

    pub(super) fn stop_keyboard(&mut self) {
        self.keyboard = false;
    }

    /// Window title = where the keyboard is, so screen readers say something useful on focus changes.
    pub(super) fn announce(&self) {
        let where_ = if self.settings_open { if self.english { "Settings" } else { "Réglages" } } else { self.page_name(self.page) };
        let title = format!("Rusty Island · {where_}");
        unsafe {
            let _ = SetWindowTextW(self.hwnd, &HSTRING::from(title));
        }
    }

    /// Handles a key while the island has the keyboard; false = not ours.
    pub(super) fn keyboard_key(&mut self, hwnd: HWND, vk: u16, shift: bool) -> bool {
        if !self.keyboard || self.editor.is_some() {
            return false;
        }
        let count = self.targets.borrow().len();
        match VIRTUAL_KEY(vk) {
            VK_TAB | VK_RIGHT | VK_DOWN | VK_LEFT | VK_UP => {
                if count > 0 {
                    let back = shift || matches!(VIRTUAL_KEY(vk), VK_LEFT | VK_UP);
                    self.focus = if back { (self.focus + count - 1) % count } else { (self.focus + 1) % count };
                }
            }
            VK_RETURN | VK_SPACE => {
                let target = self.targets.borrow().get(self.focus.min(count.saturating_sub(1))).copied();
                if let Some(b) = target {
                    let before = (self.page, self.settings_open, self.settings_tab);
                    self.mouse = (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
                    self.click(hwnd);
                    if before != (self.page, self.settings_open, self.settings_tab) {
                        self.focus = 0;
                        self.announce();
                    }
                }
            }
            VK_ESCAPE | VK_BACK => {
                if self.settings_open {
                    self.settings_open = false;
                    self.settings_tab = 0;
                } else if self.page != ContentPage::Home {
                    self.go(ContentPage::Home);
                } else {
                    self.keyboard = false;
                    self.open = false;
                }
                self.focus = 0;
                self.announce();
            }
            _ => return false,
        }
        self.mouse = (-1.0, -1.0);
        self.retarget();
        true
    }

    /// Focus ring around the control the keyboard is on.
    pub(super) unsafe fn draw_focus(&self, colors: Palette) {
        if !self.keyboard || !self.open {
            return;
        }
        let targets = self.targets.borrow();
        if let Some(b) = targets.get(self.focus.min(targets.len().saturating_sub(1))) {
            let ring = (b.0 - 3.0, b.1 - 3.0, b.2 + 6.0, b.3 + 6.0);
            self.r.outline(ring, (ring.3 / 2.0).min(12.0), 2.0, rgba(colors.accent, 1.0));
        }
    }

    // ── Meeting countdown ────────────────────────────────────────────────────────

    /// Seconds left before the next reminder or meeting, when it is within 10 minutes.
    pub(super) fn upcoming(&self) -> Option<u64> {
        let now = sys::unix_now();
        let reminder = self.reminders.iter().map(|r| r.due - now).filter(|d| (1..=600).contains(d)).min();
        let meeting = self.agenda.next_within(now, 600, 0).map(|m| m.start - now).filter(|d| *d >= 1);
        reminder.into_iter().chain(meeting).min().map(|d| d as u64)
    }
}

pub(super) fn net_label(n: &watch::Net, en: bool) -> String {
    let kind = match (n.kind, en) {
        (watch::NetKind::WiFi, _) => "Wi-Fi",
        (watch::NetKind::Ethernet, _) => "Ethernet",
        (watch::NetKind::Cellular, true) => "Mobile",
        (watch::NetKind::Cellular, false) => "Mobile",
        (watch::NetKind::Other, true) => "Connected",
        (watch::NetKind::Other, false) => "Connecté",
    };
    let mut s = kind.to_owned();
    if !n.name.is_empty() {
        s.push_str(" · ");
        s.push_str(&n.name);
    }
    if n.vpn {
        s.push_str(if en { " · VPN on" } else { " · VPN actif" });
    }
    s
}

pub(super) fn open_path(p: &std::path::Path) {
    unsafe {
        let _ = windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), &HSTRING::from(p.as_os_str()), None, None, SW_SHOWNORMAL);
    }
}

pub(super) fn open_in_notepad(p: &std::path::Path) {
    if !p.exists() {
        let _ = std::fs::write(p, "");
    }
    let _ = std::process::Command::new("notepad.exe").arg(p).spawn();
}
