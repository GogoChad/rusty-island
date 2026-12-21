//! The other pages: lyrics, calendar, system, music, weather, timer, clipboard, notes, chat.

use super::*;

impl App {
    /// Paroles façon « Beautiful Lyrics » : ligne active grande qui se remplit mot après mot, voisines atténuées,
    /// cascade à ressort, halo d'ambiance tiré de la pochette, romanisation optionnelle.
    pub(super) unsafe fn draw_lyrics(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let base = r.alpha.get();

        // Ambiance : deux halos aux couleurs de la pochette, qui dérivent lentement.
        let g = self.glow;
        let tint = ((g[0] as u32) << 16) | ((g[1] as u32) << 8) | g[2] as u32;
        // The second halo is a neighbouring hue of the cover (not its channels swapped, which turned warm covers green).
        let h = hue_rotate(g, -42.0);
        let tint2 = ((h[0] as u32) << 16) | ((h[1] as u32) << 8) | h[2] as u32;
        let strength = if self.theme == 1 { 0.5 } else { 1.0 };
        let (dx, dy) = ((self.phase * 0.35).sin() * 26.0, (self.phase * 0.27).cos() * 12.0);
        r.glow(OX + 215.0 + dx, 100.0 + dy, 190.0, 150.0, tint, 0.30 * strength);
        r.glow(OX + OPEN.0 - 215.0 - dx, 190.0 - dy, 190.0, 64.0, tint2, 0.20 * strength);

        let (title, artist) = self.track.as_ref().map_or(("", ""), |t| (t.title.as_str(), t.artist.as_str()));
        let approx = self.lyr.as_ref().is_some_and(|l| !l.synced);
        let sub = if title.is_empty() {
            String::new()
        } else {
            format!("{title} · {artist}{}", if approx { if en { " · unsynced" } else { " · non synchronisées" } } else { "" })
        };
        let has_lines = self.lyr.as_ref().is_some_and(|l| !l.lines.is_empty());
        let roman_btn = self.lyr_has_rom || self.lyr_reading_missing;
        let right = if has_lines && roman_btn { ROMAN_BTN.0 - 8.0 } else if has_lines { OFFSET_MINUS.0 - 8.0 } else { HDR_R };
        self.draw_page_header(if en { "Lyrics" } else { "Paroles" }, &sub, right, colors);
        let ly = match &self.lyr {
            Some(ly) if !ly.lines.is_empty() => ly,
            _ => {
                let msg = if self.modules & 16 == 0 { if en { "Turn on Live lyrics in Settings › Modules" } else { "Active les paroles dans Réglages › Modules" } }
                    else if self.track.is_none() { if en { "Play music to see lyrics" } else { "Lance un morceau pour voir les paroles" } }
                    else if !*self.lyrics_ready.lock().unwrap() { if en { "Finding lyrics…" } else { "Recherche des paroles…" } }
                    else if en { "Lyrics not found for this track" } else { "Paroles introuvables pour ce titre" };
                self.empty_state(glyph::LYRICS, msg, (OX + 20.0, 80.0, OPEN.0 - 40.0, 150.0), colors);
                return;
            }
        };
        if ly.synced {
            self.setting_button(OFFSET_MINUS, "−", false, colors);
            self.setting_button(OFFSET_PLUS, "+", false, colors);
            r.text(&format!("{:+.1}s", self.lyr_offset), &r.small, OFFSET_LABEL, rgba(colors.foreground, 0.7), 1);
        }
        if roman_btn { self.setting_button(ROMAN_BTN, "Aa", self.lyr_roman, colors); }

        let pos = self.pos() + self.lyr_offset;
        let active = ly.active(pos);
        let area = LYR_AREA;
        let step = self.lyr_step.x;
        let hot = if ly.synced { self.lyr_hit() } else { None };
        if hot.is_some() { self.hot.set(true); }
        let identity = windows::Foundation::Numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 };
        let dots = |y: f32, progress: f32, fade: f32| {
            for k in 0..3 {
                let lit = smooth(progress * 3.0 - k as f32);
                let breathe = (self.phase * 2.2 - k as f32 * 0.7).sin() * 0.5 + 0.5;
                let size = 7.0 + 2.0 * lit + 2.5 * breathe * lit;
                r.alpha.set(fade * (0.3 + 0.7 * lit));
                r.round((area.0 + 8.0 + k as f32 * 18.0 - size / 2.0, y - size / 2.0, size, size), size / 2.0, rgba(colors.accent, 0.95));
            }
        };
        r.clip(area);
        for i in self.lyr_range(ly.lines.len()) {
            let line = &ly.lines[i];
            let y = self.lyr_y(i);
            let d = (y - LYR_CY) / step;
            let near = d.abs().min(1.0);
            let mut fade = base * (1.0 - 0.72 * near) * (1.0 - ((d.abs() - 2.2) / 1.0).clamp(0.0, 1.0));
            if hot == Some(i) { fade = fade.max(base * 0.62); }
            if fade <= 0.004 { continue; }
            let is_active = active == Some(i);
            r.rt.SetTransform(&identity);
            r.alpha.set(base);
            if hot == Some(i) && !line.text.is_empty() {
                r.round((area.0 - 10.0, y - step / 2.0 + 2.0, area.2 + 20.0, step - 4.0), 12.0, rgba(colors.foreground, 0.075));
            }
            if let Some((c, at)) = self.lyr_copied {
                let t = at.elapsed().as_secs_f32();
                if c == i && t < 0.8 {
                    r.round((area.0 - 10.0, y - step / 2.0 + 2.0, area.2 + 20.0, step - 4.0), 12.0, rgba(colors.accent, 0.28 * (1.0 - t / 0.8)));
                }
            }
            r.alpha.set(fade);
            if line.text.is_empty() {
                if is_active { dots(y, ((pos - line.t) / (line.end - line.t).max(0.5)).clamp(0.0, 1.0), fade); }
                continue;
            }
            let sc = lyrics::display_script(&line.text, ly.has_kana);
            let rtl = matches!(sc, lyrics::Script::Arabic | lyrics::Script::Hebrew);
            let fmt = &r.lyr_fonts[sc as usize];
            let w = self.lyr_w.get(i).copied().unwrap_or(0.0);
            let k = (1.0 - 0.2 * near) * (area.2 / w.max(1.0)).min(1.0);
            let anchor = if rtl { area.0 + area.2 } else { area.0 };
            r.rt.SetTransform(&windows::Foundation::Numerics::Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: anchor * (1.0 - k), M32: y * (1.0 - k) });
            let width = w.max(area.2) + 8.0;
            // Taller than the line: Japanese and Chinese fonts have larger ascents than Segoe UI.
            let rect = (if rtl { anchor - width } else { anchor }, y - 26.0, width, 52.0);
            r.text(&line.text, fmt, rect, rgba(colors.foreground, if is_active { 0.4 } else { 0.62 }), 0);
            if is_active {
                let p = if ly.synced { line.progress(pos) } else { 1.0 };
                let fill = w * p;
                // Bord du remplissage adouci : deux bandes de plus en plus transparentes.
                let band = |from: f32, to: f32, alpha: f32| {
                    if to - from < 0.5 { return; }
                    let x = if rtl { anchor - to } else { anchor + from };
                    r.clip((x, y - 30.0, to - from, 60.0));
                    r.text(&line.text, fmt, rect, rgba(colors.foreground, alpha), 0);
                    r.unclip();
                };
                band(0.0, (fill - 14.0).max(0.0), 1.0);
                band((fill - 14.0).max(0.0), (fill - 7.0).max(0.0), 0.62);
                band((fill - 7.0).max(0.0), fill, 0.3);
            }
            if self.lyr_roman {
                if let Some(Some(rom)) = self.lyr_rom.get(i) {
                    let rw = self.lyr_rom_w.get(i).copied().unwrap_or(0.0);
                    let kr = k * (area.2 / (rw * k).max(1.0)).min(1.0);
                    r.rt.SetTransform(&windows::Foundation::Numerics::Matrix3x2 { M11: kr, M12: 0.0, M21: 0.0, M22: kr, M31: area.0 * (1.0 - kr), M32: y * (1.0 - kr) });
                    r.text(rom, &r.body, (area.0, y + 16.0, rw.max(area.2) + 8.0, 22.0), rgba(colors.foreground, if is_active { 0.8 } else { 0.5 }), 0);
                }
            }
        }
        r.rt.SetTransform(&identity);
        // Avant la première ligne : trois points qui se remplissent.
        if ly.synced && active.is_none() && ly.lines[0].t > 2.0 {
            let y = self.lyr_y(0) - step * 0.85;
            dots(y, (pos / ly.lines[0].t).clamp(0.0, 1.0), base * 0.9);
        }
        r.alpha.set(base);
        r.unclip();
    }

    /// Days of the shown month that have a pending reminder or a meeting.
    pub(super) fn reminder_days(&self, month: &sys::MonthView) -> Vec<u16> {
        let meetings: Vec<i64> = self.agenda.meetings.lock().unwrap().iter().map(|m| m.start).collect();
        self.reminders.iter().map(|r| r.due).chain(meetings).filter_map(|due| {
            let (y, m, d, _, _) = sys::local_parts(due);
            (y == month.year && m == month.month).then_some(d)
        }).collect()
    }

    /// The next meeting (on the selected day, when one is picked), for the calendar footer.
    fn next_meeting(&self, month: &sys::MonthView) -> Option<calendar::Meeting> {
        let now = sys::unix_now();
        self.agenda.meetings.lock().unwrap().iter()
            .filter(|m| m.start > now)
            .filter(|m| self.selected_day.map_or(true, |day| {
                let (y, mo, d, _, _) = sys::local_parts(m.start);
                (y, mo, d) == (month.year, month.month, day)
            }))
            .min_by_key(|m| m.start)
            .cloned()
    }

    /// Calendar footer: text, plus the cancel button and index of the reminder it names.
    pub(super) fn calendar_footer(&self) -> (String, Option<(Rect, usize)>) {
        let en = self.english;
        let now = sys::unix_now();
        let month = sys::month_view(self.calendar_offset, en);
        let pick = self.reminders.iter().enumerate()
            .filter(|(_, item)| item.due > now)
            .filter(|(_, item)| self.selected_day.map_or(true, |day| {
                let (y, m, d, _, _) = sys::local_parts(item.due);
                (y, m, d) == (month.year, month.month, day)
            }))
            .min_by_key(|(_, item)| item.due);
        // A meeting sooner than the next reminder is shown instead (it cannot be cancelled from here).
        if let Some(m) = self.next_meeting(&month).filter(|m| pick.map_or(true, |(_, item)| m.start < item.due)) {
            let title = if self.redacting() || m.title.is_empty() { if en { "Meeting".to_owned() } else { "Réunion".to_owned() } } else { m.title };
            return (format!("{title} · {}", sys::when(m.start, en)), None);
        }
        match pick {
            Some((i, item)) => {
                let text = format!("{} · {}", item.title, sys::when(item.due, en));
                let max = AGENDA_LINK.0 - OX - 70.0;
                let w = unsafe { self.r.text_width(&text, &self.r.small) }.min(max);
                (text, Some(((OX + 20.0 + w + 8.0, ADD_REMINDER.1 + 1.0, 24.0, 24.0), i)))
            }
            None => (match self.selected_day {
                Some(day) if en => format!("Nothing planned on {} {day}", month.title),
                Some(day) => format!("Rien de prévu le {day} {}", month.title.to_lowercase()),
                None if en => "Nothing coming up".to_owned(),
                None => "Rien à venir".to_owned(),
            }, None),
        }
    }

    pub(super) unsafe fn draw_calendar(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.55);
        let month = sys::month_view(self.calendar_offset, en);
        self.draw_page_header(if en { "Calendar" } else { "Calendrier" }, "", OX + 190.0, colors);
        let label_right = if self.calendar_offset != 0 { CAL_TODAY.0 - 10.0 } else { MONTH_PREV.0 - 10.0 };
        r.text(&month.title, &r.body, (OX + 180.0, 18.0, label_right - OX - 180.0, 28.0), rgba(colors.accent, 1.0), 2);
        if self.calendar_offset != 0 {
            self.setting_button(CAL_TODAY, if en { "Today" } else { "Aujourd’hui" }, false, colors);
        }
        self.icon_button(MONTH_PREV, glyph::LEFT, colors);
        self.icon_button(MONTH_NEXT, glyph::RIGHT, colors);
        for col in 0..7 {
            let c = cal_cell(col);
            r.text(month.weekdays[col], &r.tiny, (c.0, 52.0, c.2, 16.0), dim, 1);
        }
        let marked = self.reminder_days(&month);
        for day in 1..=month.days {
            let cell = cal_cell(month.first_weekday as usize + day as usize - 1);
            let today = month.today == Some(day);
            let selected = self.selected_day == Some(day);
            let hovered = self.hover(cell);
            if selected {
                r.round(cell, 8.0, rgba(colors.accent, 1.0));
            } else if today {
                r.round(cell, 8.0, rgba(colors.accent, 0.22));
            } else if hovered {
                r.round(cell, 8.0, rgba(colors.foreground, 0.08));
            }
            r.text(&day.to_string(), &r.small, cell, if selected { rgba(0xffffff, 1.0) } else { fg }, 1);
            if marked.contains(&day) {
                let dot = (cell.0 + cell.2 / 2.0 + 12.0, cell.1 + cell.3 / 2.0 - 2.0, 4.0, 4.0);
                r.round(dot, 2.0, if selected { rgba(0xffffff, 1.0) } else { rgba(colors.accent, 1.0) });
            }
        }
        let (footer, cancel) = self.calendar_footer();
        r.text(&footer, &r.small, (OX + 20.0, ADD_REMINDER.1, AGENDA_LINK.0 - OX - 70.0, ADD_REMINDER.3), dim, 0);
        if let Some((b, _)) = cancel {
            self.icon_button(b, glyph::CLOSE, colors);
        }
        let linked = *self.agenda.ics.lock().unwrap() != calendar::Source::Off;
        self.setting_button(AGENDA_LINK, "Agenda…", linked, colors);
        self.setting_button(ADD_REMINDER, if en { "+ Reminder" } else { "+ Rappel" }, true, colors);
    }

    pub(super) unsafe fn draw_system(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.55);
        self.draw_page_header(if en { "System" } else { "Système" }, if en { "Live hardware activity" } else { "Activité matérielle en direct" }, HDR_R, colors);
        let gpu = *self.gpu_usage.lock().unwrap();
        let cards = [
            ("CPU", self.modules & 1 != 0, Some(self.stats.cpu * 100.0)),
            ("RAM", self.modules & 2 != 0, Some(self.stats.ram * 100.0)),
            ("GPU", self.modules & 4 != 0, gpu),
        ];
        let card_w = (OPEN.0 - 64.0) / 3.0;
        for (i, (name, enabled, value)) in cards.iter().enumerate() {
            let value = value.filter(|_| *enabled);
            let missing = if !enabled { if en { "Off" } else { "Désactivé" } } else if en { "N/A" } else { "n/d" };
            let x = OX + 20.0 + i as f32 * (card_w + 12.0);
            let y = 72.0;
            r.round((x, y, card_w, 68.0), 14.0, rgba(colors.foreground, 0.055));
            r.text(name, &r.tiny, (x + 14.0, y + 7.0, card_w - 28.0, 16.0), dim, 0);
            let value_text = value.map_or_else(|| missing.to_owned(), |v| format!("{v:.0}%"));
            r.text(&value_text, if value.is_some() { &r.big } else { &r.body }, (x + 12.0, y + 22.0, card_w - 24.0, 32.0), if value.is_some() { rgba(colors.accent, 1.0) } else { dim }, 0);
            r.round((x + 14.0, y + 57.0, card_w - 28.0, 4.0), 2.0, rgba(colors.foreground, 0.12));
            if let Some(value) = value {
                r.round((x + 14.0, y + 57.0, (card_w - 28.0) * (value / 100.0).clamp(0.0, 1.0), 4.0), 2.0, rgba(colors.accent, 1.0));
            }
        }
        r.text(if en { "GPU HISTORY · LAST 5 MIN" } else { "HISTORIQUE GPU · 5 DERNIÈRES MIN" }, &r.tiny, (OX + 20.0, 148.0, 360.0, 16.0), dim, 0);
        let graph = (OX + 20.0, 166.0, OPEN.0 - 40.0, 58.0);
        r.round(graph, 13.0, rgba(colors.foreground, 0.045));
        let plot = (graph.0 + 12.0, graph.1 + 8.0, graph.2 - 24.0, graph.3 - 16.0);
        for level in 0..=2 {
            let y = plot.1 + level as f32 * plot.3 / 2.0;
            r.line((plot.0, y), (plot.0 + plot.2, y), 1.0, rgba(colors.foreground, if level == 2 { 0.1 } else { 0.055 }));
        }
        if self.modules & 4 == 0 {
            r.text(if en { "Turn on GPU in Settings › Modules to record its history" } else { "Active GPU dans Réglages › Modules pour l’historique" }, &r.small, graph, dim, 1);
        } else if self.gpu_history.is_empty() {
            let msg = if gpu.is_some() {
                if en { "Collecting GPU samples…" } else { "Collecte des mesures GPU…" }
            } else if en { "GPU counters unavailable on this driver" } else { "Compteurs GPU indisponibles avec ce pilote" };
            r.text(msg, &r.small, graph, dim, 1);
        } else {
            let count = self.gpu_history.len();
            let points: Vec<(f32, f32)> = self.gpu_history.iter().enumerate().map(|(i, value)| {
                let x = plot.0 + if count > 1 { i as f32 * plot.2 / (count - 1) as f32 } else { plot.2 };
                let y = plot.1 + plot.3 * (1.0 - value.clamp(0.0, 100.0) / 100.0);
                (x, y)
            }).collect();
            for pair in points.windows(2) {
                r.line(pair[0], pair[1], 5.0, rgba(colors.accent, 0.15));
                r.line(pair[0], pair[1], 2.0, rgba(colors.accent, 0.92));
            }
            if let Some(&(x, y)) = points.last() {
                r.round((x - 5.0, y - 5.0, 10.0, 10.0), 5.0, rgba(colors.accent, 0.22));
                r.round((x - 2.5, y - 2.5, 5.0, 5.0), 2.5, rgba(colors.accent, 1.0));
            }
        }
        // Network and Bluetooth batteries (camera and microphone moved to the Privacy page).
        let info = self.signals.info.lock().unwrap().clone();
        let half = (OPEN.0 - 52.0) / 2.0;
        let network = info.network.as_ref().map_or_else(|| if en { "Offline".to_owned() } else { "Hors ligne".to_owned() }, |n| more::net_label(n, en));
        let buds = if info.headphones.is_empty() {
            if en { "No Bluetooth battery reported".to_owned() } else { "Aucune batterie Bluetooth".to_owned() }
        } else {
            info.headphones.iter().take(2).map(|(n, b)| format!("{n} {b}%")).collect::<Vec<_>>().join("  ·  ")
        };
        for (i, (label, value, on)) in [(if en { "Network" } else { "Réseau" }, network, info.network.is_some()), (if en { "Headphones" } else { "Écouteurs" }, buds, !info.headphones.is_empty())].into_iter().enumerate() {
            let x = OX + 20.0 + i as f32 * (half + 12.0);
            let y = 232.0;
            r.round((x, y, half, 24.0), 12.0, rgba(colors.foreground, 0.045));
            r.round((x + 10.0, y + 8.5, 7.0, 7.0), 3.5, rgba(if on { colors.accent } else { colors.foreground }, if on { 1.0 } else { 0.24 }));
            r.text(label, &r.tiny, (x + 24.0, y, 80.0, 24.0), dim, 0);
            r.text(&value, &r.small, (x + 100.0, y, half - 110.0, 24.0), if on { fg } else { dim }, 2);
        }
    }

    pub(super) unsafe fn draw_music(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let app = self.track.as_ref().map(|t| extra::app_name(&t.app)).filter(|a| !a.is_empty());
        let subtitle = match &app {
            Some(a) if en => format!("Playing in {a}"),
            Some(a) => format!("Lecture dans {a}"),
            None if en => "Windows media session".to_owned(),
            None => "Lecture multimédia Windows".to_owned(),
        };
        let right = if app.is_some() { MUSIC_MUTE.0 - 8.0 } else { HDR_R };
        self.draw_page_header(if en { "Music" } else { "Musique" }, &subtitle, right, colors);
        if let Some(a) = &app {
            self.setting_button(MUSIC_MUTE, &if en { format!("Ignore {a}") } else { format!("Ignorer {a}") }, false, colors);
        }
        self.art(self.music_art_rect(), 16.0);
        let (title, artist) = self.track.as_ref().map_or_else(
            || if en { ("Nothing playing", "Start playback in any Windows media app") } else { ("Aucune lecture", "Lance un média dans une application Windows") },
            |t| (clean_title(&t.title), t.artist.as_str()),
        );
        r.text(title, &r.body, (M_X, 72.0, M_W, 24.0), rgba(colors.foreground, 1.0), 0);
        r.text(artist, &r.small, (M_X, 96.0, M_W, 18.0), rgba(colors.foreground, 0.55), 0);
        if self.track.is_some() {
            // Without lyrics the line would repeat the artist shown just above.
            let line = if self.modules & 16 != 0 && !self.lyric_dim { self.lyric_line.as_str() } else { "" };
            if !line.is_empty() {
                let lyric_font = r.lyric_format(line);
                if self.reduced() {
                    r.text(line, lyric_font, (M_X, 118.0, M_W, 22.0), rgba(colors.accent, 0.98), 0);
                } else {
                    r.scrolling_text(line, lyric_font, (M_X, 118.0, M_W, 22.0), rgba(colors.accent, 0.98), self.lyric_offset(M_W), self.lyric_width.max(r.text_width(line, lyric_font)));
                }
            }
        }
        self.progress(M_PROGRESS, M_SEEK, colors);
        self.transport(M_PREV, M_PLAY, M_NEXT, colors);
    }

    pub(super) unsafe fn draw_weather(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        self.draw_page_header(if en { "Weather" } else { "Météo" }, "Open-Meteo", WEATHER_CITY.0 - 8.0, colors);
        self.setting_button(WEATHER_CITY, &extra::load_weather_city(), false, colors);
        if self.modules & 8 == 0 {
            self.empty_state(glyph::WEATHER, if en { "Turn on Weather in Settings › Modules" } else { "Active la météo dans Réglages › Modules" }, (OX + 20.0, 80.0, OPEN.0 - 40.0, 150.0), colors);
            return;
        }
        let weather = self.weather.lock().unwrap().clone().unwrap_or_default();
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.56);
        let or_dash = |s: &str| if s.is_empty() { "--".to_owned() } else { s.to_owned() };
        let now = if weather.condition.is_empty() { format!("{}°C", or_dash(&weather.temperature)) } else { format!("{}°C · {}", or_dash(&weather.temperature), weather.condition) };
        let wind = if weather.wind_speed.is_empty() { "--".to_owned() } else { format!("{} {} km/h", weather.wind_direction, weather.wind_speed).trim().to_owned() };
        let entries = [
            (if en { "Now" } else { "Actuellement" }, now),
            (if en { "Humidity" } else { "Humidité" }, format!("{}%", or_dash(&weather.humidity))),
            (if en { "Wind" } else { "Vent" }, wind),
            (if en { "Pressure" } else { "Pression" }, format!("{} hPa", or_dash(&weather.pressure))),
            (if en { "UV index" } else { "Indice UV" }, or_dash(&weather.uv)),
            (if en { "Rain" } else { "Pluie" }, format!("{} mm", or_dash(&weather.precipitation))),
        ];
        let card_w = (OPEN.0 - 64.0) / 3.0;
        for (i, (label, value)) in entries.iter().enumerate() {
            let x = OX + 20.0 + (i % 3) as f32 * (card_w + 12.0);
            let y = 72.0 + (i / 3) as f32 * 58.0;
            r.round((x, y, card_w, 50.0), 12.0, rgba(colors.foreground, 0.055));
            r.text(label, &r.tiny, (x + 12.0, y + 5.0, card_w - 24.0, 16.0), dim, 0);
            r.text(value, &r.body, (x + 12.0, y + 21.0, card_w - 24.0, 24.0), if i == 0 { rgba(colors.accent, 1.0) } else { fg }, 0);
        }
        r.text(if en { "NEXT HOURS" } else { "PROCHAINES HEURES" }, &r.tiny, (OX + 20.0, 188.0, 200.0, 16.0), dim, 0);
        if weather.hourly.is_empty() {
            r.text(if en { "Hourly forecast unavailable" } else { "Prévisions horaires indisponibles" }, &r.small, (OX + 20.0, 208.0, OPEN.0 - 40.0, 48.0), dim, 1);
        } else {
            let gap = 6.0;
            let n = weather.hourly.len() as f32;
            let hour_w = (OPEN.0 - 40.0 - gap * (n - 1.0)) / n;
            for (i, hour) in weather.hourly.iter().enumerate() {
                let x = OX + 20.0 + i as f32 * (hour_w + gap);
                let y = 208.0;
                r.round((x, y, hour_w, 50.0), 10.0, rgba(colors.foreground, 0.05));
                r.text(&hour.time, &r.tiny, (x + 4.0, y + 2.0, hour_w - 8.0, 16.0), dim, 1);
                r.text(&format!("{}°", hour.temperature), &r.body, (x + 4.0, y + 15.0, hour_w - 8.0, 20.0), fg, 1);
                r.text(&format!("{}% · {}", hour.precipitation, hour.condition), &r.tiny, (x + 4.0, y + 33.0, hour_w - 8.0, 16.0), dim, 1);
            }
        }
    }

    pub(super) unsafe fn draw_timer(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        self.draw_page_header(if en { "Timer" } else { "Minuteur" }, if en { "Focus, breaks and stopwatch" } else { "Concentration, pauses et chrono" }, HDR_R, colors);
        let mode = match self.timer_mode { TimerMode::Countdown => 0, TimerMode::Pomodoro => 1, TimerMode::Stopwatch => 2 };
        self.segmented(&TIMER_MODES, &if en { ["Countdown", "Pomodoro", "Stopwatch"] } else { ["Minuteur", "Pomodoro", "Chrono"] }, mode, colors);
        let running = self.timer.is_some() || self.stopwatch_started.is_some();
        let paused = if self.timer_mode == TimerMode::Stopwatch { self.stopwatch_started.is_none() && !self.stopwatch_elapsed.is_zero() } else { self.timer_paused.is_some() };
        let (value, fraction) = match self.timer_mode {
            TimerMode::Stopwatch => {
                let elapsed = self.stopwatch_elapsed + self.stopwatch_started.map_or(Duration::ZERO, |start| start.elapsed());
                (mmss(elapsed.as_secs()), (elapsed.as_secs_f32() % 60.0) / 60.0)
            }
            _ => {
                if let Some((end, total)) = self.timer {
                    let left = end.saturating_duration_since(Instant::now());
                    (mmss(left.as_secs()), 1.0 - left.as_secs_f32() / total.max(1) as f32)
                } else if let Some((remaining, total)) = self.timer_paused {
                    (mmss(remaining), 1.0 - remaining as f32 / total.max(1) as f32)
                } else if self.timer_mode == TimerMode::Pomodoro && !self.pomodoro_focus {
                    (mmss(5 * 60), 0.0)
                } else {
                    (mmss(25 * 60), 0.0)
                }
            }
        };
        let (cx, cy, radius) = RING;
        let n = 60;
        for i in 0..n {
            let angle = std::f32::consts::TAU * i as f32 / n as f32 - std::f32::consts::FRAC_PI_2;
            let (x, y) = (cx + angle.cos() * radius, cy + angle.sin() * radius);
            let lit = (i as f32 + 0.5) / n as f32 <= fraction;
            r.round((x - 2.0, y - 2.0, 4.0, 4.0), 2.0, rgba(colors.accent, if lit { 1.0 } else { 0.18 }));
        }
        self.rolling_text(4, &value, &r.big, (cx - 80.0, cy - 22.0, 160.0, 40.0), rgba(colors.foreground, 1.0), 1);
        let state = match self.timer_mode {
            TimerMode::Pomodoro => {
                let phase = if self.pomodoro_focus { if en { "Focus" } else { "Concentration" } } else if en { "Break" } else { "Pause" };
                format!("{phase} · {} {}", if en { "round" } else { "cycle" }, self.pomodoro_cycles + 1)
            }
            _ if running => if en { "Running".into() } else { "En cours".into() },
            _ if paused => if en { "Paused".into() } else { "En pause".into() },
            _ => if en { "Ready".into() } else { "Prêt".into() },
        };
        r.text(&state, &r.tiny, (cx - 60.0, cy + 16.0, 120.0, 16.0), rgba(colors.foreground, 0.58), 1);

        let primary = if running { if en { "Pause" } else { "Pause" } } else if paused { if en { "Resume" } else { "Reprendre" } } else if en { "Start" } else { "Démarrer" };
        self.setting_button(TIMER_CONTROLS[0], primary, true, colors);
        self.setting_button(TIMER_CONTROLS[1], if en { "Reset" } else { "Réinitialiser" }, false, colors);
        match self.timer_mode {
            TimerMode::Countdown => self.setting_button(TIMER_CONTROLS[2], "+5 min", false, colors),
            TimerMode::Pomodoro => self.setting_button(TIMER_CONTROLS[2], if en { "Skip phase" } else { "Passer" }, false, colors),
            TimerMode::Stopwatch => {}
        }

        let dnd_on = self.dnd_until.is_some();
        let status = match self.dnd_until {
            Some(until) => {
                let minutes = (until.saturating_duration_since(Instant::now()).as_secs() + 59) / 60;
                if en { format!("Do Not Disturb · {minutes} min left") } else { format!("Ne pas déranger · encore {minutes} min") }
            }
            None if self.quiet => if en { "Quiet mode is on".into() } else { "Mode discret activé".into() },
            None => if en { "Do Not Disturb".into() } else { "Ne pas déranger".into() },
        };
        let tint = if dnd_on || self.quiet { rgba(colors.accent, 1.0) } else { rgba(colors.foreground, 0.7) };
        r.glyph(glyph::MOON, (T_COL, 172.0, 18.0, 18.0), false, tint);
        r.text(&status, &r.small, (T_COL + 24.0, 172.0, 330.0, 18.0), tint, 0);
        for (i, rect) in TIMER_DND.iter().enumerate() {
            self.setting_button(*rect, ["30 min", "1 h", "2 h"][i], dnd_on && self.dnd_choice == i, colors);
        }
    }

    pub(super) unsafe fn draw_clipboard(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let items = self.clipboard.lock().unwrap().clone();
        let private = self.redacting() && !items.is_empty();
        let subtitle = if private {
            if en { "Hidden during your call · click to show".to_owned() } else { "Masqué pendant l’appel · clique pour afficher".to_owned() }
        } else if items.is_empty() {
            if en { "Recent text · kept in memory only".to_owned() } else { "Textes récents · gardés en mémoire".to_owned() }
        } else if en {
            format!("{} items · click one to copy it again", items.len())
        } else {
            format!("{} éléments · clique pour recopier", items.len())
        };
        self.draw_page_header(if en { "Clipboard" } else { "Presse-papiers" }, &subtitle, CLIPBOARD_CLEAR.0 - 8.0, colors);
        if items.is_empty() {
            self.empty_state(glyph::CLIPBOARD, if en { "Copy text anywhere to collect it here." } else { "Copie du texte pour le retrouver ici." }, (OX + 20.0, 80.0, OPEN.0 - 40.0, 150.0), colors);
            return;
        }
        self.setting_button(CLIPBOARD_CLEAR, if en { "Clear all" } else { "Tout effacer" }, false, colors);
        let scroll = self.list_scroll.min(items.len().saturating_sub(LIST_ROWS));
        for (row, item) in items.iter().skip(scroll).take(LIST_ROWS).enumerate() {
            let rect = list_row(row);
            let hovered = self.hover(rect);
            let flash = self.clip_copied.as_ref().is_some_and(|(text, at)| text == item && at.elapsed() < Duration::from_millis(1300));
            let fill = if flash { rgba(colors.accent, 0.22) } else if hovered { rgba(colors.foreground, 0.1) } else { rgba(colors.foreground, 0.045) };
            r.round(rect, 9.0, fill);
            let one_line: String = item.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(200).collect();
            let tag = if flash { Some(if en { "Copied" } else { "Copié" }) } else if hovered && private { Some(if en { "Show" } else { "Afficher" }) } else if hovered { Some(if en { "Copy" } else { "Copier" }) } else { None };
            let text_w = rect.2 - 24.0 - if tag.is_some() { 70.0 } else { 0.0 };
            if private {
                self.redacted(&one_line, (rect.0 + 12.0, rect.1, text_w, rect.3), colors);
            } else {
                r.text(&one_line, &r.small, (rect.0 + 12.0, rect.1, text_w, rect.3), rgba(colors.foreground, 0.88), 0);
            }
            if let Some(tag) = tag {
                r.text(tag, &r.tiny, (rect.0 + rect.2 - 78.0, rect.1, 66.0, rect.3), if flash { rgba(colors.accent, 1.0) } else { rgba(colors.foreground, 0.55) }, 2);
            }
        }
        self.list_scrollbar(items.len(), colors);
    }

    pub(super) unsafe fn draw_notes(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let selected = self.selected_note.filter(|i| *i < self.notes.len());
        let private = self.redacting() && !self.notes.is_empty();
        let subtitle = if private {
            if en { "Hidden during your call · click to show" } else { "Masqué pendant l’appel · clique pour afficher" }
        } else if selected.is_some() {
            if en { "Click the note again to deselect it" } else { "Clique à nouveau pour désélectionner" }
        } else if en { "Saved on this device" } else { "Enregistrées sur cet appareil" };
        let right = if selected.is_some() { NOTES_DELETE.0 - 8.0 } else { NOTES_NEW.0 - 8.0 };
        self.draw_page_header("Notes", subtitle, right, colors);
        self.setting_button(NOTES_NEW, if en { "New note" } else { "Nouvelle" }, true, colors);
        if selected.is_some() {
            self.setting_button(NOTES_EDIT, if en { "Edit" } else { "Modifier" }, false, colors);
            self.setting_button(NOTES_DELETE, if en { "Delete" } else { "Supprimer" }, false, colors);
        }
        if self.notes.is_empty() {
            self.empty_state(glyph::NOTES, if en { "Your notes stay on this PC." } else { "Tes notes restent sur ce PC." }, (OX + 20.0, 80.0, OPEN.0 - 40.0, 150.0), colors);
            return;
        }
        let scroll = self.list_scroll.min(self.notes.len().saturating_sub(LIST_ROWS));
        for (row, (index, note)) in self.notes.iter().enumerate().skip(scroll).take(LIST_ROWS).enumerate() {
            let rect = list_row(row);
            let hovered = self.hover(rect);
            let is_selected = selected == Some(index);
            let fill = if is_selected { rgba(colors.accent, 0.2) } else if hovered { rgba(colors.foreground, 0.09) } else { rgba(colors.foreground, 0.045) };
            r.round(rect, 9.0, fill);
            if is_selected {
                r.round((rect.0 + 4.0, rect.1 + 7.0, 3.0, rect.3 - 14.0), 1.5, rgba(colors.accent, 1.0));
            }
            let summary: String = note.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default().chars().take(200).collect();
            if private {
                self.redacted(&summary, (rect.0 + 14.0, rect.1, rect.2 - 28.0, rect.3), colors);
            } else {
                r.text(&summary, &r.small, (rect.0 + 14.0, rect.1, rect.2 - 28.0, rect.3), rgba(colors.foreground, 0.9), 0);
            }
        }
        self.list_scrollbar(self.notes.len(), colors);
    }

    pub(super) unsafe fn draw_chat(&self, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        self.draw_page_header("Chat", if en { "Continue with your existing account" } else { "Utilise ton compte existant" }, HDR_R, colors);
        for (rect, name) in CHAT_BUTTONS.into_iter().zip(["Claude", "Gemini", "DeepSeek"]) {
            let hovered = self.hover(rect);
            r.round(rect, 14.0, rgba(colors.foreground, if hovered { 0.1 } else { 0.055 }));
            r.text(name, &r.body, (rect.0 + 14.0, rect.1 + 10.0, rect.2 - 50.0, 24.0), rgba(colors.foreground, 0.96), 0);
            r.text(if en { "Open in browser" } else { "Ouvrir dans le navigateur" }, &r.small, (rect.0 + 14.0, rect.1 + 34.0, rect.2 - 28.0, 18.0), rgba(colors.foreground, 0.55), 0);
            r.glyph(glyph::OPEN, (rect.0 + rect.2 - 34.0, rect.1 + 10.0, 22.0, 22.0), false, rgba(if hovered { colors.accent } else { colors.foreground }, if hovered { 1.0 } else { 0.5 }));
        }
        r.text(if en { "Sign in once in your browser; Rusty Island never sees your account." } else { "Connecte-toi une fois dans ton navigateur ; Rusty Island ne voit pas ton compte." }, &r.small, (OX + 20.0, 160.0, OPEN.0 - 40.0, 20.0), rgba(colors.foreground, 0.5), 1);
    }

    pub(super) fn click_timer(&mut self) {
        let m = self.mouse;
        let now = Instant::now();
        if let Some(index) = TIMER_MODES.iter().position(|rect| inside(*rect, m)) {
            let mode = [TimerMode::Countdown, TimerMode::Pomodoro, TimerMode::Stopwatch][index];
            if mode != self.timer_mode {
                self.timer_mode = mode;
                self.timer = None;
                self.timer_paused = None;
                self.stopwatch_started = None;
                self.stopwatch_elapsed = Duration::ZERO;
                self.pomodoro_focus = true;
                self.pomodoro_cycles = 0;
            }
            return;
        }
        if inside(TIMER_CONTROLS[0], m) {
            if self.timer_mode == TimerMode::Stopwatch {
                if let Some(started) = self.stopwatch_started.take() { self.stopwatch_elapsed += started.elapsed(); }
                else { self.stopwatch_started = Some(now); }
            } else if let Some((end, total)) = self.timer.take() {
                let remaining = end.saturating_duration_since(now).as_secs().max(1);
                self.timer_paused = Some((remaining, total));
            } else if let Some((remaining, total)) = self.timer_paused.take() {
                self.timer = Some((now + Duration::from_secs(remaining), total));
            } else {
                let seconds = if self.timer_mode == TimerMode::Pomodoro && !self.pomodoro_focus { 5 * 60 } else { 25 * 60 };
                self.timer = Some((now + Duration::from_secs(seconds), seconds));
            }
            return;
        }
        if inside(TIMER_CONTROLS[1], m) {
            self.timer = None;
            self.timer_paused = None;
            self.stopwatch_started = None;
            self.stopwatch_elapsed = Duration::ZERO;
            self.pomodoro_focus = true;
            self.pomodoro_cycles = 0;
            return;
        }
        if inside(TIMER_CONTROLS[2], m) {
            match self.timer_mode {
                TimerMode::Countdown => {
                    let extra_time = Duration::from_secs(5 * 60);
                    if let Some((end, total)) = self.timer {
                        self.timer = Some((end + extra_time, total + 300));
                    } else if let Some((remaining, total)) = self.timer_paused {
                        self.timer_paused = Some((remaining + 300, total + 300));
                    } else {
                        self.timer = Some((now + extra_time, 300));
                    }
                }
                TimerMode::Pomodoro => {
                    if self.timer.is_some() || self.timer_paused.is_some() {
                        // tick() sees the phase as finished and starts the next one.
                        let total = self.timer.map(|t| t.1).or(self.timer_paused.map(|t| t.1)).unwrap_or(1);
                        self.timer = Some((now, total));
                        self.timer_paused = None;
                    } else {
                        self.pomodoro_focus = !self.pomodoro_focus;
                    }
                }
                TimerMode::Stopwatch => {}
            }
            return;
        }
        if let Some(index) = TIMER_DND.iter().position(|rect| inside(*rect, m)) {
            if self.dnd_until.is_some() && self.dnd_choice == index {
                self.dnd_until = None;
                self.quiet = false;
                extra::save_quiet(false);
            } else {
                let minutes = [30u64, 60, 120][index];
                self.quiet = true;
                self.dnd_choice = index;
                self.dnd_until = Some(now + Duration::from_secs(minutes * 60));
                extra::save_quiet(true);
            }
        }
    }
}
