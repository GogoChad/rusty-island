//! Home: now playing, clock, telemetry chips, the dock and the file converter.

use super::*;

impl App {
    /// Home telemetry chips, right-aligned on the timer row: (system text, rect) and (weather text, rect).
    pub(super) fn home_metrics(&self) -> (Option<(String, Rect)>, Option<(String, Rect)>) {
        let en = self.english;
        let mut metrics = Vec::new();
        if self.modules & 1 != 0 { metrics.push(format!("CPU {:.0}%", self.stats.cpu * 100.0)); }
        if self.modules & 2 != 0 { metrics.push(format!("RAM {:.0}%", self.stats.ram * 100.0)); }
        if self.modules & 4 != 0 {
            metrics.push(self.gpu_usage.lock().unwrap().map_or_else(|| if en { "GPU n/a".to_owned() } else { "GPU n/d".to_owned() }, |v| format!("GPU {v:.0}%")));
        }
        if self.modules & 128 != 0 {
            if let Some(b) = self.stats.battery { metrics.push(format!("{} {b}%", if en { "Battery" } else { "Batterie" })); }
        }
        let weather = (self.modules & 8 != 0).then(|| self.weather.lock().unwrap().as_ref().map_or_else(
            || if en { "Weather…".to_owned() } else { "Météo…".to_owned() },
            |w| if w.temperature.is_empty() { format!("{} · {}", w.city, w.condition) } else { format!("{} · {}°C", w.city, w.temperature) },
        ));
        // Same inner padding as draw_home (14 px each side), plus a little slack for rounding.
        let pad = 15.0;
        let mut x = OX + OPEN.0 - 20.0;
        let left_limit = OX + 230.0;
        let weather = weather.map(|text| {
            let w = (unsafe { self.r.text_width(&text, &self.r.small) } + pad * 2.0).min(180.0);
            x -= w;
            let rect = (x, ROW_Y, w, 26.0);
            x -= 8.0;
            (text, rect)
        });
        let system = (!metrics.is_empty()).then(|| {
            let text = metrics.join("  ·  ");
            let w = (unsafe { self.r.text_width(&text, &self.r.small) } + pad * 2.0).min(x - left_limit);
            x -= w;
            (text, (x, ROW_Y, w, 26.0))
        }).filter(|(_, rect)| rect.2 > 40.0);
        (system, weather)
    }

    pub(super) unsafe fn draw_home(&self, colors: Palette, a: f32) {
        let r = &self.r;
        let en = self.english;
        let white = rgba(colors.foreground, 1.0);
        let dim = rgba(colors.foreground, 0.56);
        let accent = colors.accent;
        let (time, date) = sys::clock(en);

        // Now playing (the art may be flying in from the preview).
        let flying = self.flight_progress(self.h.x.max(1.0)).map(|(k, _)| k);
        if flying != Some(1) {
            self.art(self.art_rect(), 14.0);
        }
        let (title, artist) = self.track.as_ref().map_or_else(
            || if en { ("Nothing playing", "Start playing some music") } else { ("Aucune lecture", "Lance un morceau") },
            |t| (clean_title(&t.title), t.artist.as_str()),
        );
        let (title_box, lyric_box) = (self.title_box(), self.lyric_box());
        if self.reduced() {
            r.text(title, &r.body, title_box, white, 0);
        } else {
            r.scrolling_text(title, &r.body, title_box, white, self.marquee_offset(), self.title_width);
        }
        if self.modules & 16 != 0 {
            let lyric_hover = self.hover(lyric_box);
            let tone = if lyric_hover { 1.0 } else { 0.92 };
            let line_color = |tone: f32| if self.lyric_dim { rgba(colors.foreground, 0.56 * tone) } else { rgba(accent, tone) };
            let progress = if self.reduced() { 1.0 } else { (self.lyric_changed.elapsed().as_secs_f32() / 0.32).clamp(0.0, 1.0) };
            if progress < 1.0 && !self.previous_lyric.is_empty() {
                r.alpha.set(a * (1.0 - progress));
                let old_font = r.lyric_format(&self.previous_lyric);
                r.text(&self.previous_lyric, old_font, (lyric_box.0, lyric_box.1 - progress * 5.0, lyric_box.2, lyric_box.3), line_color(tone), 0);
            }
            r.alpha.set(a * progress);
            let lyric_font = r.lyric_format(&self.lyric_line);
            if self.reduced() {
                r.text(&self.lyric_line, lyric_font, lyric_box, line_color(tone), 0);
            } else {
                r.scrolling_text(&self.lyric_line, lyric_font, (lyric_box.0, lyric_box.1 + (1.0 - progress) * 5.0, lyric_box.2, lyric_box.3), line_color(tone), self.lyric_offset(lyric_box.2), self.lyric_width);
            }
            r.alpha.set(a);
        } else {
            r.text(artist, &r.small, lyric_box, dim, 0);
        }

        // Clock (→ System) and date (→ Calendar).
        let time_hit = self.time_hit_rect();
        if self.hover(time_hit) { r.round(time_hit, 12.0, rgba(colors.foreground, 0.07)); }
        self.rolling_text(0, &time, &r.big, self.time_text_rect(), white, 2);
        if let Some(zone) = zones::label(self.second_zone, en) {
            let t = self.time_text_rect();
            r.text(&zone, &r.tiny, (t.0 - 182.0, t.1 + 13.0, 170.0, 16.0), dim, 2);
        }        let date_hit = self.date_hit_rect();
        if self.hover(date_hit) { r.round(date_hit, 8.0, rgba(colors.foreground, 0.07)); }
        let date_label = if self.modules & 64 != 0 { date.as_str() } else if en { "Calendar" } else { "Calendrier" };
        r.text(date_label, &r.small, self.date_text_rect(), if self.modules & 64 != 0 { dim } else { rgba(accent, 0.96) }, 2);

        self.progress(PROGRESS, SEEK_HIT, colors);
        self.transport(PREV, PLAY, NEXT, colors);
        self.equalizer(OX + OPEN.0 - 46.0, PLAY.1 + PLAY.3 / 2.0, accent);
        r.round((OX + 20.0, 160.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.08));

        // Timer row: quick chips, or the running timer with a cancel affordance.
        if let Some((end, _)) = self.timer {
            let left = end.saturating_duration_since(Instant::now()).as_secs() + 1;
            let hovered = self.hover(STOP);
            self.pressable(STOP, || {
                r.round(STOP, STOP.3 / 2.0, rgba(accent, if hovered { 0.34 } else { 0.22 }));
                r.glyph(glyph::TIMER, (STOP.0 + 8.0, STOP.1, 20.0, STOP.3), false, white);
                if flying != Some(2) {
                    self.rolling_text(1, &mmss(left), &r.small, (STOP.0 + 30.0, STOP.1, 56.0, STOP.3), white, 0);
                }
                r.glyph(glyph::CLOSE, (STOP.0 + STOP.2 - 30.0, STOP.1, 22.0, STOP.3), false, rgba(colors.foreground, if hovered { 1.0 } else { 0.6 }));
            });
        } else {
            for (b, min) in CHIPS {
                let hovered = self.hover(b);
                self.pressable(b, || {
                    r.round(b, b.3 / 2.0, rgba(colors.foreground, if hovered { 0.15 } else { 0.07 }));
                    r.text(&format!("{min} min"), &r.small, b, rgba(colors.foreground, if hovered { 1.0 } else { 0.85 }), 1);
                });
            }
        }
        let (system, weather) = self.home_metrics();
        let weather_hot = weather.as_ref().is_some_and(|(_, b)| self.hover(*b));
        let system_hot = !weather_hot && system.as_ref().is_some_and(|(_, b)| self.hover(*b));
        // Hovering a chip shows its details inside the chip, which grows to the left over empty space
        // (and over the system chip for weather), never over the player controls.
        let left_limit = OX + 222.0;
        for (k, (text, rect)) in [system, weather].into_iter().enumerate().filter_map(|(k, m)| m.map(|m| (k, m))) {
            let hovered = if k == 0 { system_hot } else { weather_hot };
            if k == 0 && weather_hot {
                continue;
            }
            let (label, chip) = if hovered {
                let detail = if k == 0 { self.system_details() } else { self.weather_details() };
                let right = rect.0 + rect.2;
                let w = (r.text_width(&detail, &r.small) + 28.0).max(rect.2).min(right - left_limit);
                (detail, (right - w, rect.1, w, rect.3))
            } else {
                (text, rect)
            };
            r.round(chip, chip.3 / 2.0, rgba(colors.foreground, if hovered { 0.12 } else { 0.045 }));
            if hovered { r.outline(chip, chip.3 / 2.0, 1.0, rgba(colors.accent, 0.5)); }
            r.text(&label, &r.small, (chip.0 + 14.0, chip.1, chip.2 - 28.0, chip.3), if hovered { white } else { dim }, 1);
        }

        // Bottom: the converter when a file was dropped, otherwise the page dock.
        if let Some(source) = &self.source {
            let name = source.rsplit('\\').next().unwrap_or(source);
            let running = self.job.lock().unwrap().0;
            let (label, color) = if running {
                (if en { format!("Converting {name}…") } else { format!("Conversion de {name}…") }, rgba(accent, 1.0))
            } else if self.done && !self.note.is_empty() {
                (self.note.clone(), white)
            } else {
                (if en { format!("Convert {name} to:") } else { format!("Convertir {name} en :") }, dim)
            };
            r.text(&label, &r.small, (OX + 20.0, CONV_CLOSE.1, CONV_CLOSE.0 - OX - 28.0, CONV_CLOSE.3), color, 0);
            self.icon_button(CONV_CLOSE, glyph::CLOSE, colors);
            for (i, f) in extra::formats(source).iter().enumerate() {
                let b = conv(i);
                let hovered = !running && self.hover(b);
                r.round(b, b.3 / 2.0, rgba(accent, if running { 0.1 } else if hovered { 0.55 } else { 0.25 }));
                r.text(&f.to_uppercase(), &r.small, b, rgba(colors.foreground, if running { 0.4 } else { 1.0 }), 1);
            }
        } else if self.toast_layout().is_some() {
            // The toast is drawn in this row; the dock comes back when it goes.
        } else {
            let mut caption: Option<&str> = None;
            for i in 0..DOCK.len() {
                let b = dock_rect(i);
                self.pressable(b, || r.round(b, 11.0, rgba(colors.foreground, 0.06)));
            }
            // One highlight glides from icon to icon instead of each icon lighting up on its own.
            let pill = self.dock_on.x.clamp(0.0, 1.0);
            if pill > 0.002 {
                let b = (self.dock_x.x, DOCK_Y, DOCK_SIZE, DOCK_SIZE);
                self.pressable(b, || r.round(b, 11.0, rgba(colors.foreground, 0.1 * pill)));
            }
            for (i, (target, g)) in DOCK.iter().enumerate() {
                let b = dock_rect(i);
                let hovered = self.hover(b);
                self.pressable(b, || r.glyph(g, b, false, if hovered { rgba(accent, 1.0) } else { rgba(colors.foreground, 0.78) }));
                if hovered {
                    caption = Some(match target {
                        Dock::Page(page) => self.page_name(*page),
                        Dock::Settings => if en { "Settings" } else { "Réglages" },
                    });
                }
            }
            let caption_rect = (OX + 20.0, DOCK_Y + DOCK_SIZE + 3.0, OPEN.0 - 40.0, 16.0);
            if let Some(label) = caption {
                r.text(label, &r.tiny, caption_rect, dim, 1);
            } else if self.done && self.peek.is_some() && !self.note.is_empty() {
                // A notification that arrived while the panel was open.
                r.text(&self.note, &r.tiny, caption_rect, rgba(accent, 1.0), 1);
            }
        }
    }

    pub(super) fn system_details(&self) -> String {
        let en = self.english;
        let s = &self.stats;
        let mut parts = vec![format!("CPU {:.0}%", s.cpu * 100.0)];
        if s.ram_gb.1 > 0.0 {
            parts.push(format!("RAM {:.1} / {:.0} {}", s.ram_gb.0, s.ram_gb.1, if en { "GB" } else { "Go" }));
        }
        if let Some(gpu) = *self.gpu_usage.lock().unwrap() {
            parts.push(format!("GPU {gpu:.0}%"));
        }
        if let Some(b) = s.battery {
            let state = if s.charging { if en { " · charging" } else { " · en charge" } } else { "" };
            parts.push(format!("{} {b}%{state}", if en { "Battery" } else { "Batterie" }));
        }
        parts.join("  ·  ")
    }

    pub(super) fn weather_details(&self) -> String {
        let en = self.english;
        let Some(w) = self.weather.lock().unwrap().clone() else { return String::new() };
        let mut parts = Vec::new();
        let head = if w.temperature.is_empty() { w.city.clone() } else { format!("{} {}°C", w.city, w.temperature) };
        if !head.trim().is_empty() { parts.push(head); }
        if !w.condition.is_empty() { parts.push(w.condition.clone()); }
        if !w.humidity.is_empty() { parts.push(format!("{} {}%", if en { "Humidity" } else { "Humidité" }, w.humidity)); }
        if !w.wind_speed.is_empty() { parts.push(format!("{} {} {} km/h", if en { "Wind" } else { "Vent" }, w.wind_direction, w.wind_speed)); }
        if let Some(h) = w.hourly.first() {
            parts.push(if en { format!("Rain {}% at {}", h.precipitation, h.time) } else { format!("Pluie {} % à {}", h.precipitation, h.time) });
        }
        parts.join("  ·  ")
    }

    pub(super) fn click_home(&mut self) {
        let m = self.mouse;
        if self.modules & 16 != 0 && inside(self.lyric_box(), m) {
            self.go(ContentPage::Lyrics);
            return;
        }
        if inside(self.date_hit_rect(), m) {
            self.go(ContentPage::Calendar);
            return;
        }
        if inside(self.time_hit_rect(), m) {
            self.go(ContentPage::System);
            return;
        }
        let (system, weather) = self.home_metrics();
        if system.is_some_and(|(_, b)| inside(b, m)) {
            self.go(ContentPage::System);
            return;
        }
        if weather.is_some_and(|(_, b)| inside(b, m)) {
            self.go(ContentPage::Weather);
            return;
        }
        for (b, cmd) in [(PREV, Cmd::Prev), (PLAY, Cmd::Toggle), (NEXT, Cmd::Next)] {
            if inside(b, m) {
                let _ = self.tx.send(cmd);
                return;
            }
        }
        if inside(SEEK_HIT, m) && self.track.as_ref().is_some_and(|t| t.duration > 0.0) {
            let _ = self.tx.send(Cmd::Seek(((m.0 - PROGRESS.0) / PROGRESS.2).clamp(0.0, 1.0)));
            return;
        }
        if self.timer.is_some() {
            if inside(STOP, m) {
                self.timer = None;
                self.timer_paused = None;
            }
        } else if let Some((_, min)) = CHIPS.iter().find(|(b, _)| inside(*b, m)) {
            self.timer_mode = TimerMode::Countdown;
            self.timer = Some((Instant::now() + Duration::from_secs(min * 60), min * 60));
            self.timer_paused = None;
            return;
        }
        if let Some(s) = self.source.clone() {
            if inside(CONV_CLOSE, m) {
                self.source = None;
                self.done = false;
                self.note.clear();
                return;
            }
            if !self.job.lock().unwrap().0 {
                for (i, f) in extra::formats(&s).iter().enumerate() {
                    if inside(conv(i), m) {
                        extra::convert(s.clone(), f, self.download_dir.clone(), self.job.clone(), self.english);
                    }
                }
            }
        } else if let Some(i) = (0..DOCK.len()).find(|i| inside(dock_rect(*i), m)).filter(|_| self.toast_layout().is_none()) {
            match DOCK[i].0 {
                Dock::Page(page) => self.go(page),
                Dock::Settings => {
                    self.settings_open = true;
                    self.settings_tab = 0;
                }
            }
        }
    }
}
