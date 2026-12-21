//! Settings: General, Comfort and Modules tabs (More is in more.rs).

use super::*;

impl App {
    pub(super) unsafe fn draw_settings(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.95);
        let dim = rgba(colors.foreground, 0.56);
        let width = SET_TABS[0].0 - OX - 28.0;
        r.text(if en { "Settings" } else { "Réglages" }, &r.h1, (OX + 20.0, 13.0, width, 32.0), fg, 0);
        let subtitle = match self.settings_tab {
            3 => if en { "Shortcuts, alerts and tools" } else { "Raccourcis, alertes et outils" },
            2 => if en { "Choose what Rusty Island shows" } else { "Choisis ce que Rusty Island affiche" },
            1 => if en { "Quiet hours, backup and more" } else { "Heures calmes, sauvegarde…" },
            _ => if en { "Make Rusty Island feel like yours" } else { "Personnalise ton Rusty Island" },
        };
        r.text(subtitle, &r.small, (OX + 20.0, 44.0, width, 18.0), dim, 0);
        self.segmented(&SET_TABS, &if en { ["General", "Comfort", "Modules", "More"] } else { ["Général", "Confort", "Modules", "Plus"] }, self.settings_tab, colors);
        self.setting_button(SETTINGS_DONE, if en { "Done" } else { "Terminé" }, true, colors);
        if self.settings_tab == 3 {
            self.draw_more_settings(colors);
            return;
        }

        if self.settings_tab == 2 {
            let names = if en {
                ["CPU", "Memory", "GPU", "Weather", "Live lyrics", "Idle clock", "Date on Home", "Battery", "Camera & mic", "Game mode"]
            } else {
                ["Processeur", "Mémoire", "GPU", "Météo", "Paroles en direct", "Horloge au repos", "Date sur l’accueil", "Batterie", "Caméra et micro", "Mode jeu"]
            };
            let hints = if en {
                ["CPU load on Home", "RAM use on Home", "GPU load and history", "Open-Meteo · city", "Synced lyrics (LRCLIB)", "Clock in the closed island", "Date under the clock", "Battery level on Home", "Privacy indicators", "Stay visible in full screen"]
            } else {
                ["Charge CPU sur l’accueil", "Mémoire utilisée", "Charge et historique GPU", "Open-Meteo · ville", "Paroles synchronisées (LRCLIB)", "Horloge dans l’encoche fermée", "Date sous l’heure", "Niveau de batterie", "Voyants caméra et micro", "Visible en plein écran"]
            };
            for i in 0..names.len() {
                let c = module_cell(i);
                let on = self.modules & (1u16 << i) != 0;
                let hovered = self.hover(c);
                r.round(c, 10.0, rgba(colors.foreground, if hovered { 0.09 } else { 0.045 }));
                let text_w = if i == 3 { WEATHER_CITY_BUTTON.0 - c.0 - 20.0 } else { c.2 - 70.0 };
                r.text(names[i], &r.small, (c.0 + 12.0, c.1 + 2.0, text_w, 17.0), fg, 0);
                r.text(hints[i], &r.tiny, (c.0 + 12.0, c.1 + 17.0, text_w, 15.0), dim, 0);
                if i == 3 {
                    self.setting_button(WEATHER_CITY_BUTTON, &extra::load_weather_city(), false, colors);
                }
                self.switch(c.0 + c.2 - 46.0, c.1 + 7.5, on, colors);
            }
            return;
        }

        if self.settings_tab == 1 {
            let labels = if en {
                ["Open on", "Quiet hours", "Silent during calls", "Ignored apps", "Backup"]
            } else {
                ["À l’ouverture", "Heures calmes", "Silence pendant les appels", "Applis ignorées", "Sauvegarde"]
            };
            for (k, y) in B_ROWS.iter().enumerate() {
                r.text(labels[k], &r.body, (OX + 20.0, *y, 220.0, 30.0), fg, 0);
                if k + 1 < B_ROWS.len() {
                    r.round((OX + 20.0, y + 33.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.07));
                }
            }
            self.segmented(&REOPEN, &if en { ["Home", "Last page"] } else { ["Accueil", "Dernière page"] }, usize::from(!self.reopen_home), colors);
            self.segmented(&QUIET_HOURS, &if en { ["Off", "22:00 – 7:00", "23:00 – 8:00"] } else { ["Non", "22 h – 7 h", "23 h – 8 h"] }, self.quiet_hours.min(2) as usize, colors);
            let call_hint = if en { "No previews while the camera or mic is on" } else { "Pas d’aperçus quand caméra ou micro sont actifs" };
            let hovered = self.hover(CALL_ROW);
            r.text(call_hint, &r.tiny, (OX + 250.0, CALL_ROW.1, OPEN.0 - 320.0, 30.0), if hovered { fg } else { dim }, 2);
            self.switch(OX + OPEN.0 - 20.0 - 34.0, CALL_ROW.1 + 6.0, self.call_quiet, colors);
            let muted = extra::muted_apps();
            let names = if muted.is_empty() {
                if en { "None · use “Ignore” on the Music page".to_owned() } else { "Aucune · bouton « Ignorer » de la page Musique".to_owned() }
            } else {
                muted.iter().map(|m| extra::app_name(m)).collect::<Vec<_>>().join(", ")
            };
            let names_right = if muted.is_empty() { OX + OPEN.0 - 20.0 } else { IGNORED_RESET.0 - 10.0 };
            r.text(&names, &r.small, (OX + 200.0, B_ROWS[3], names_right - OX - 200.0, 30.0), dim, 2);
            if !muted.is_empty() {
                self.setting_button(IGNORED_RESET, if en { "Reset" } else { "Rétablir" }, false, colors);
            }
            self.setting_button(EXPORT_BTN, if en { "Export…" } else { "Exporter…" }, false, colors);
            self.setting_button(IMPORT_BTN, if en { "Import…" } else { "Importer…" }, false, colors);
            self.setting_button(TOUR_BTN, if en { "Replay tour" } else { "Revoir le tour" }, false, colors);
            return;
        }

        let labels = if en { ["Language", "Theme", "Animations", "Downloads"] } else { ["Langue", "Thème", "Animations", "Téléchargements"] };
        for (k, y) in SET_ROWS.iter().enumerate() {
            r.text(labels[k], &r.body, (OX + 20.0, *y, 170.0, 30.0), fg, 0);
            if k + 1 < SET_ROWS.len() {
                r.round((OX + 20.0, y + 38.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.08));
            }
        }
        self.segmented(&LANGS, &["Français", "English"], usize::from(self.english), colors);
        self.segmented(&THEMES, &if en { ["Dark", "Light", "Midnight"] } else { ["Sombre", "Clair", "Nuit bleue"] }, self.theme.min(2) as usize, colors);
        let speed = SPEED_ORDER.iter().position(|s| *s == self.animation_speed).unwrap_or(2);
        self.segmented(&SPEEDS, &if en { ["Reduced", "Relaxed", "Normal", "Snappy"] } else { ["Réduites", "Douces", "Normales", "Rapides"] }, speed, colors);
        let folder = self.download_dir.to_string_lossy();
        let folder = if folder.chars().count() > 44 {
            let tail: String = folder.chars().rev().take(42).collect::<Vec<_>>().into_iter().rev().collect();
            format!("…{tail}")
        } else {
            folder.into_owned()
        };
        r.round(DOWNLOAD_PATH, DOWNLOAD_PATH.3 / 2.0, rgba(colors.foreground, 0.06));
        r.text(&folder, &r.small, (DOWNLOAD_PATH.0 + 12.0, DOWNLOAD_PATH.1, DOWNLOAD_PATH.2 - 24.0, DOWNLOAD_PATH.3), dim, 0);
        self.setting_button(DOWNLOAD_BUTTON, if en { "Choose…" } else { "Choisir…" }, false, colors);
    }

    pub(super) fn click_settings(&mut self, hwnd: HWND) {
        let m = self.mouse;
        let en = self.english;
        if inside(SETTINGS_DONE, m) {
            self.settings_open = false;
            self.settings_tab = 0;
            return;
        }
        if let Some(i) = SET_TABS.iter().position(|b| inside(*b, m)) {
            self.settings_tab = i;
            return;
        }
        match self.settings_tab {
            3 => self.click_more_settings(hwnd),
            2 => {
                if inside(WEATHER_CITY_BUTTON, m) {
                    self.begin_edit(EditKind::City, &extra::load_weather_city());
                } else if let Some(i) = (0..10).find(|i| inside(module_cell(*i), m)) {
                    self.modules ^= 1u16 << i;
                    extra::save_modules(self.modules);
                }
            }
            1 => {
                if let Some(i) = REOPEN.iter().position(|b| inside(*b, m)) {
                    self.reopen_home = i == 0;
                    extra::save_flag("reopen-home", self.reopen_home);
                } else if let Some(i) = QUIET_HOURS.iter().position(|b| inside(*b, m)) {
                    self.quiet_hours = i as u8;
                    extra::save_text("quiet-hours", &i.to_string());
                } else if inside(CALL_ROW, m) {
                    self.call_quiet = !self.call_quiet;
                    extra::save_flag("call-quiet", self.call_quiet);
                } else if inside(IGNORED_RESET, m) && !extra::muted_apps().is_empty() {
                    let before = extra::muted_apps();
                    extra::save_muted_apps(&[]);
                    self.offer_undo(if en { "All apps are shown again".to_owned() } else { "Toutes les applis sont de nouveau affichées".to_owned() }, Undo::Muted(before));
                } else if inside(EXPORT_BTN, m) {
                    if let Some(path) = unsafe { extra::choose_backup_file(hwnd, en, true) } {
                        let text = match extra::export_settings(&path) {
                            Ok(n) if en => format!("Saved {n} files to {}", path.file_name().unwrap_or_default().to_string_lossy()),
                            Ok(n) => format!("{n} fichiers enregistrés dans {}", path.file_name().unwrap_or_default().to_string_lossy()),
                            Err(e) if en => format!("Export failed: {e}"),
                            Err(e) => format!("Échec de l’export : {e}"),
                        };
                        self.show_toast(text, Vec::new(), 4);
                    }
                } else if inside(IMPORT_BTN, m) {
                    if let Some(path) = unsafe { extra::choose_backup_file(hwnd, en, false) } {
                        match extra::import_settings(&path) {
                            Ok(_) => {
                                // The new instance closes this one and starts with the imported settings.
                                extra::restart();
                            }
                            Err(e) => self.show_toast(if en { format!("Import failed: {e}") } else { format!("Échec de l’import : {e}") }, Vec::new(), 4),
                        }
                    }
                } else if inside(TOUR_BTN, m) {
                    self.peek_queue.clear();
                    self.start_tour();
                    self.settings_open = false;
                    self.settings_tab = 0;
                    self.open = false;
                }
            }
            _ => {
                if let Some(i) = LANGS.iter().position(|b| inside(*b, m)) {
                    self.english = i == 1;
                    extra::save_english(self.english);
                } else if let Some(i) = THEMES.iter().position(|b| inside(*b, m)) {
                    self.theme = i as u8;
                    extra::save_theme(self.theme);
                } else if let Some(i) = SPEEDS.iter().position(|b| inside(*b, m)) {
                    self.animation_speed = SPEED_ORDER[i];
                    extra::save_animation_speed(self.animation_speed);
                } else if inside(DOWNLOAD_BUTTON, m) {
                    if let Some(path) = unsafe { extra::choose_download_dir(hwnd, self.english) } {
                        self.download_dir = path;
                        extra::save_download_dir(&self.download_dir);
                    }
                }
            }
        }
    }
}
