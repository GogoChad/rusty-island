//! The tray icon's right-click menu, drawn like a control centre: the logo and state at the top, four
//! toggle tiles, volume and brightness sliders, a list of actions, then Hide and Quit. It opens with a short
//! fade and scale from the corner nearest the cursor.

use super::*;

pub(super) const MENU_W: f32 = 336.0;
pub(super) const MENU_H: f32 = 480.0;
/// Opening animation length.
pub(super) const MENU_OPEN_MS: f32 = 170.0;

const PAD: f32 = 16.0;
const TILE_W: f32 = (MENU_W - PAD * 2.0 - 10.0) / 2.0;
const TILE_H: f32 = 52.0;
const fn tile(i: usize) -> Rect {
    (PAD + (i % 2) as f32 * (TILE_W + 10.0), 68.0 + (i / 2) as f32 * (TILE_H + 8.0), TILE_W, TILE_H)
}
const SLIDERS: Rect = (PAD, 188.0, MENU_W - PAD * 2.0, 84.0);
const fn slider_row(k: usize) -> Rect {
    (SLIDERS.0 + 6.0, SLIDERS.1 + 6.0 + k as f32 * 36.0, SLIDERS.2 - 12.0, 36.0)
}
const TRACK_X: f32 = SLIDERS.0 + 52.0;
const TRACK_W: f32 = SLIDERS.2 - 52.0 - 56.0;
const fn list_item(i: usize) -> Rect {
    (10.0, 284.0 + i as f32 * 34.0, MENU_W - 20.0, 32.0)
}
const FOOTER_Y: f32 = 430.0;
const FOOT_W: f32 = (MENU_W - PAD * 2.0 - 10.0) / 2.0;
const fn footer(i: usize) -> Rect {
    (PAD + i as f32 * (FOOT_W + 10.0), FOOTER_Y, FOOT_W, 34.0)
}
const BACK: Rect = (10.0, 12.0, 160.0, 40.0);
const fn page_cell(i: usize) -> Rect {
    let w = (MENU_W - PAD * 2.0 - 16.0) / 3.0;
    (PAD + (i % 3) as f32 * (w + 8.0), 64.0 + (i / 3) as f32 * 96.0, w, 88.0)
}
const fn display_row(i: usize) -> Rect {
    (10.0, 64.0 + i as f32 * 46.0, MENU_W - 20.0, 42.0)
}

/// Pages the menu can open, in grid order.
pub(super) const MENU_PAGES: [(ContentPage, &str); 12] = [
    (ContentPage::Home, "\u{E80F}"),
    (ContentPage::Music, glyph::MUSIC),
    (ContentPage::Lyrics, glyph::LYRICS),
    (ContentPage::Weather, glyph::WEATHER),
    (ContentPage::Timer, glyph::TIMER),
    (ContentPage::Notes, glyph::NOTES),
    (ContentPage::Clipboard, glyph::CLIPBOARD),
    (ContentPage::Shelf, glyph::SHELF),
    (ContentPage::Calendar, glyph::CALENDAR),
    (ContentPage::System, glyph::SYSTEM),
    (ContentPage::Privacy, glyph::SHIELD),
    (ContentPage::Chat, glyph::CHAT),
];

/// Hover ids beyond the root items 0–9.
const HOVER_SLIDER: usize = 10;
const HOVER_MUTE: usize = 12;

impl MenuHit {
    /// Which element to highlight while the pointer is over it.
    pub(super) fn hover_index(self) -> usize {
        match self {
            MenuHit::Root(i) | MenuHit::Display(i) => i,
            MenuHit::Page(page) => MENU_PAGES.iter().position(|(p, _)| *p == page).unwrap_or(0),
            MenuHit::Slider(k) => HOVER_SLIDER + k as usize,
            MenuHit::Mute => HOVER_MUTE,
            MenuHit::Back => usize::MAX,
        }
    }
}

/// Level 0–1 for a pointer x over a slider track.
pub(super) fn slider_level(x: f32) -> f32 {
    ((x - TRACK_X) / TRACK_W).clamp(0.0, 1.0)
}

impl TrayMenu {
    /// Height of the current page: the window fits it.
    pub(super) fn page_height(&self) -> f32 {
        match self.page {
            MenuPage::Root => MENU_H,
            MenuPage::Pages => page_cell(MENU_PAGES.len() - 1).1 + 88.0 + 16.0,
            MenuPage::Displays => display_row(self.displays.len().clamp(1, 8) - 1).1 + 42.0 + 16.0,
        }
    }

    pub(super) fn hit(&self, point: (f32, f32)) -> Option<MenuHit> {
        match self.page {
            MenuPage::Root => {
                if let Some(i) = (0..4).find(|i| inside(tile(*i), point)) {
                    return Some(MenuHit::Root(i));
                }
                for k in 0..2 {
                    let row = slider_row(k);
                    if inside(row, point) {
                        if point.0 < TRACK_X - 6.0 {
                            return (k == 0).then_some(MenuHit::Mute);
                        }
                        return Some(MenuHit::Slider(k as u8));
                    }
                }
                if let Some(i) = (0..4).find(|i| inside(list_item(*i), point)) {
                    return Some(MenuHit::Root(4 + i));
                }
                (0..2).find(|i| inside(footer(*i), point)).map(|i| MenuHit::Root(8 + i))
            }
            MenuPage::Pages => {
                if inside(BACK, point) {
                    return Some(MenuHit::Back);
                }
                (0..MENU_PAGES.len()).find(|i| inside(page_cell(*i), point)).map(|i| MenuHit::Page(MENU_PAGES[i].0))
            }
            MenuPage::Displays => {
                if inside(BACK, point) {
                    return Some(MenuHit::Back);
                }
                (0..self.displays.len().min(8)).find(|i| inside(display_row(*i), point)).map(MenuHit::Display)
            }
        }
    }

    unsafe fn header_back(&self, title: &str, colors: Palette) {
        let r = &self.renderer;
        let hovered = self.hover == Some(usize::MAX);
        r.round((14.0, 16.0, 32.0, 32.0), 16.0, rgba(colors.foreground, if hovered { 0.14 } else { 0.07 }));
        r.glyph(glyph::LEFT, (14.0, 16.0, 32.0, 32.0), false, rgba(colors.foreground, 0.9));
        r.text(title, &r.body, (56.0, 14.0, MENU_W - 70.0, 36.0), rgba(colors.foreground, 0.96), 0);
    }

    pub(super) unsafe fn draw(&self, app: &App) {
        let r = &self.renderer;
        let colors = palette(app.theme);
        let en = app.english;
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.55);
        let light_theme = app.theme == 1;
        r.rt.BeginDraw();
        r.rt.Clear(Some(&rgba(0, 0.0)));
        // Opening: fade in and grow from the corner nearest the cursor.
        let t = smooth(self.shown.elapsed().as_secs_f32() * 1000.0 / MENU_OPEN_MS);
        r.alpha.set(t);
        let anchor = (MENU_W - 24.0, if self.below { 12.0 } else { self.height - 12.0 });
        let previous = r.push_scale(anchor.0, anchor.1, 0.94 + 0.06 * t);

        let card = (4.0, 4.0, MENU_W - 8.0, self.height - 8.0);
        for i in 1..=8 {
            r.round((card.0, card.1 + i as f32, card.2, card.3), 22.0, rgba(0x000000, 0.02));
        }
        r.round(card, 22.0, rgba(colors.background, 1.0));
        r.outline(card, 22.0, 1.0, rgba(if light_theme { 0x000000 } else { 0xffffff }, if light_theme { 0.12 } else { 0.09 }));

        match self.page {
            MenuPage::Root => self.draw_root(app, colors),
            MenuPage::Pages => {
                self.header_back(if en { "Open a page" } else { "Ouvrir une page" }, colors);
                let names = if en {
                    ["Home", "Music", "Lyrics", "Weather", "Timer", "Notes", "Clipboard", "Shelf", "Calendar", "System", "Privacy", "Chat"]
                } else {
                    ["Accueil", "Musique", "Paroles", "Météo", "Minuteur", "Notes", "Presse-papiers", "Étagère", "Calendrier", "Système", "Confidentialité", "Chat"]
                };
                for (i, (page, g)) in MENU_PAGES.iter().enumerate() {
                    let c = page_cell(i);
                    let hovered = self.hover == Some(i);
                    let current = app.open && app.page == *page;
                    r.round(c, 16.0, if hovered { rgba(colors.accent, 0.16) } else { rgba(colors.foreground, 0.05) });
                    let disc = (c.0 + c.2 / 2.0 - 20.0, c.1 + 12.0, 40.0, 40.0);
                    r.round(disc, 20.0, if current { rgba(colors.accent, 1.0) } else { rgba(colors.foreground, 0.08) });
                    r.glyph(g, disc, true, if current { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, 0.9) });
                    r.text(names[i], &r.small, (c.0 + 4.0, c.1 + 58.0, c.2 - 8.0, 22.0), fg, 1);
                }
            }
            MenuPage::Displays => {
                self.header_back(if en { "Choose display" } else { "Choisir l’écran" }, colors);
                for (i, display) in self.displays.iter().take(8).enumerate() {
                    let row = display_row(i);
                    let hovered = self.hover == Some(i);
                    let selected = display.device == app.screen;
                    r.round(row, 12.0, if hovered { rgba(colors.accent, 0.14) } else { rgba(colors.foreground, 0.04) });
                    r.glyph("\u{E7F4}", (row.0 + 10.0, row.1 + 5.0, 32.0, 32.0), false, if selected { rgba(colors.accent, 1.0) } else { dim });
                    let name = match (display.primary, en) {
                        (true, true) => "Main display".to_owned(),
                        (true, false) => "Écran principal".to_owned(),
                        (false, true) => format!("Display {}", i + 1),
                        (false, false) => format!("Écran {}", i + 1),
                    };
                    r.text(&name, &r.small, (row.0 + 50.0, row.1 + 4.0, row.2 - 100.0, 18.0), fg, 0);
                    let short = display.device.rsplit('\\').next().unwrap_or(&display.device);
                    r.text(&format!("{short} · {} px", display.width), &r.tiny, (row.0 + 50.0, row.1 + 21.0, row.2 - 100.0, 16.0), dim, 0);
                    if selected {
                        r.glyph("\u{E73E}", (row.0 + row.2 - 40.0, row.1 + 5.0, 32.0, 32.0), false, rgba(colors.accent, 1.0));
                    }
                }
            }
        }
        r.set_transform(&previous);
        r.alpha.set(1.0);
        r.finish(self.hwnd);
    }

    unsafe fn draw_root(&self, app: &App, colors: Palette) {
        let r = &self.renderer;
        let en = app.english;
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.55);

        // Header: logo, name, state.
        if let Some(logo) = &self.logo {
            r.image(logo, (PAD, 14.0, 40.0, 40.0), 11.0);
        } else {
            r.round((PAD, 14.0, 40.0, 40.0), 11.0, rgba(colors.accent, 1.0));
            r.text("R", &r.body, (PAD, 14.0, 40.0, 40.0), rgba(0xffffff, 1.0), 1);
        }
        r.text("Rusty Island", &r.body, (66.0, 13.0, MENU_W - 80.0, 22.0), fg, 0);
        let state = match (app.hidden_by_user, app.quiet, en) {
            (true, _, true) => "hidden",
            (true, _, false) => "masqué",
            (false, true, true) => "quiet",
            (false, true, false) => "discret",
            (false, false, true) => "on screen",
            (false, false, false) => "à l’écran",
        };
        r.text(&format!("v{} · {state}", env!("CARGO_PKG_VERSION")), &r.tiny, (66.0, 35.0, MENU_W - 80.0, 16.0), dim, 0);

        // Toggle tiles.
        let tiles: [(&str, &str, &str, &str, bool); 4] = if en {
            [
                ("\u{E740}", "Full screen", "Hides", "Stays visible", app.dynamic),
                ("\u{E718}", "Keep open", "Always open", "Off", app.pinned),
                ("\u{E7E8}", "Startup", "With Windows", "Manual", app.startup),
                (glyph::MOON, "Quiet", "No previews", "Off", app.quiet),
            ]
        } else {
            [
                ("\u{E740}", "Plein écran", "Se cache", "Reste visible", app.dynamic),
                ("\u{E718}", "Épingler", "Toujours ouvert", "Désactivé", app.pinned),
                ("\u{E7E8}", "Démarrage", "Avec Windows", "Manuel", app.startup),
                (glyph::MOON, "Discret", "Aperçus masqués", "Désactivé", app.quiet),
            ]
        };
        for (i, (g, name, on, off, value)) in tiles.iter().enumerate() {
            let b = tile(i);
            let hovered = self.hover == Some(i);
            r.round(b, 16.0, rgba(colors.foreground, if hovered { 0.1 } else { 0.055 }));
            let disc = (b.0 + 10.0, b.1 + 10.0, 32.0, 32.0);
            r.round(disc, 16.0, if *value { rgba(colors.accent, 1.0) } else { rgba(colors.foreground, 0.1) });
            r.glyph(g, disc, false, if *value { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, 0.8) });
            r.text(name, &r.small, (b.0 + 50.0, b.1 + 8.0, b.2 - 56.0, 18.0), fg, 0);
            r.text(if *value { on } else { off }, &r.tiny, (b.0 + 50.0, b.1 + 27.0, b.2 - 56.0, 16.0), if *value { rgba(colors.accent, 1.0) } else { dim }, 0);
        }

        // Volume and brightness.
        let info = app.signals.info.lock().unwrap().clone();
        r.round(SLIDERS, 16.0, rgba(colors.foreground, 0.055));
        let rows: [(&str, Option<f32>, bool); 2] = [
            (
                if info.volume.is_some_and(|(_, m)| m) { glyph::MUTE } else { glyph::VOLUME },
                info.volume.map(|(l, m)| if m { 0.0 } else { l }),
                true,
            ),
            (glyph::BRIGHTNESS, info.light.map(|l| l as f32 / 100.0), info.light_kind != light::Kind::None),
        ];
        for (k, (g, level, usable)) in rows.iter().enumerate() {
            let row = slider_row(k);
            let cy = row.1 + row.3 / 2.0;
            let icon = (row.0 + 4.0, cy - 15.0, 30.0, 30.0);
            if k == 0 && self.hover == Some(HOVER_MUTE) {
                r.round(icon, 15.0, rgba(colors.foreground, 0.1));
            }
            r.glyph(g, icon, false, if *usable { rgba(colors.foreground, 0.88) } else { dim });
            let track = (TRACK_X, cy - 4.0, TRACK_W, 8.0);
            let active = *usable && level.is_some();
            let hovered = self.hover == Some(HOVER_SLIDER + k) || app.menu_drag == Some(k as u8);
            if let (true, Some(level)) = (active, level) {
                r.round(track, 4.0, rgba(colors.foreground, 0.12));
                let w = (TRACK_W * level).max(8.0);
                r.round((track.0, track.1, w, track.3), 4.0, rgba(colors.accent, 1.0));
                let knob = if hovered { 9.0 } else { 7.0 };
                r.round((track.0 + w - knob, cy - knob, knob * 2.0, knob * 2.0), knob, rgba(0xffffff, 1.0));
                r.text(&format!("{:.0}", level * 100.0), &r.tiny, (TRACK_X + TRACK_W + 8.0, row.1, 40.0, row.3), dim, 2);
            } else {
                let why = match (k, en) {
                    (0, true) => "No output",
                    (0, false) => "Aucune sortie",
                    (_, true) => "Screens not adjustable from Windows",
                    (_, false) => "Écrans non réglables depuis Windows",
                };
                r.text(why, &r.tiny, (TRACK_X, row.1, TRACK_W + 48.0, row.3), dim, 0);
            }
        }

        // Actions.
        let screen_name = self
            .displays
            .iter()
            .position(|d| d.device == app.screen)
            .map(|i| match (self.displays[i].primary, en) {
                (true, true) => "Main".to_owned(),
                (true, false) => "Principal".to_owned(),
                (false, true) => format!("Display {}", i + 1),
                (false, false) => format!("Écran {}", i + 1),
            })
            .unwrap_or_default();
        let items: [(&str, &str, String, bool); 4] = if en {
            [
                ("\u{E8A9}", "Open a page", String::new(), true),
                ("\u{E7F4}", "Display", screen_name, true),
                (glyph::SETTINGS, "Modules & settings", String::new(), false),
                ("\u{E895}", "Check for updates", String::new(), false),
            ]
        } else {
            [
                ("\u{E8A9}", "Ouvrir une page", String::new(), true),
                ("\u{E7F4}", "Écran", screen_name, true),
                (glyph::SETTINGS, "Modules et réglages", String::new(), false),
                ("\u{E895}", "Vérifier les mises à jour", String::new(), false),
            ]
        };
        for (i, (g, label, detail, arrow)) in items.iter().enumerate() {
            let row = list_item(i);
            if self.hover == Some(4 + i) {
                r.round(row, 10.0, rgba(colors.accent, 0.14));
            }
            r.glyph(g, (row.0 + 8.0, row.1 + 2.0, 28.0, 28.0), false, rgba(colors.foreground, 0.75));
            r.text(label, &r.small, (row.0 + 44.0, row.1, row.2 - 130.0, row.3), fg, 0);
            if !detail.is_empty() {
                r.text(detail, &r.tiny, (row.0 + row.2 - 130.0, row.1, 100.0, row.3), dim, 2);
            }
            if *arrow {
                r.glyph(glyph::RIGHT, (row.0 + row.2 - 30.0, row.1 + 4.0, 24.0, 24.0), false, dim);
            }
        }

        // Hide and Quit.
        r.round((PAD + 4.0, FOOTER_Y - 9.0, MENU_W - PAD * 2.0 - 8.0, 1.0), 0.5, rgba(colors.foreground, 0.08));
        let hide = match (app.hidden_by_user, en) {
            (true, true) => "Show island",
            (true, false) => "Afficher l’îlot",
            (false, true) => "Hide island",
            (false, false) => "Masquer l’îlot",
        };
        let feet = [(if app.hidden_by_user { "\u{E7B3}" } else { "\u{ED1A}" }, hide, rgba(colors.foreground, 0.92)), ("\u{E7E8}", if en { "Quit" } else { "Quitter" }, rgba(0xff6b6b, 1.0))];
        for (i, (g, label, color)) in feet.iter().enumerate() {
            let b = footer(i);
            let hovered = self.hover == Some(8 + i);
            let fill = if i == 1 && hovered { rgba(0xff6b6b, 0.16) } else { rgba(colors.foreground, if hovered { 0.1 } else { 0.055 }) };
            r.round(b, 12.0, fill);
            let w = r.text_width(label, &r.small) + 26.0;
            let x = b.0 + (b.2 - w) / 2.0;
            r.glyph(g, (x - 4.0, b.1 + 5.0, 24.0, 24.0), false, *color);
            r.text(label, &r.small, (x + 24.0, b.1, w, b.3), *color, 0);
        }
    }
}
