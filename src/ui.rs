//! Shared controls: buttons, segmented controls, switches, headers, empty states, progress bars.

use super::*;

impl App {
    pub(super) unsafe fn setting_button(&self, b: Rect, label: &str, selected: bool, colors: Palette) {
        let hovered = self.hover(b);
        let fill = if selected {
            rgba(colors.accent, if hovered { 0.86 } else { 1.0 })
        } else {
            rgba(colors.foreground, if hovered { 0.14 } else { 0.07 })
        };
        let text = if selected { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, 0.92) };
        self.pressable(b, || {
            self.r.round(b, b.3 / 2.0, fill);
            self.r.text(label, &self.r.small, (b.0 + 8.0, b.1, b.2 - 16.0, b.3), text, 1);
        });
    }

    pub(super) unsafe fn icon_button(&self, b: Rect, g: &str, colors: Palette) {
        let hovered = self.hover(b);
        self.pressable(b, || {
            self.r.round(b, b.3 / 2.0, rgba(colors.foreground, if hovered { 0.15 } else { 0.07 }));
            self.r.glyph(g, b, false, rgba(colors.foreground, if hovered { 1.0 } else { 0.78 }));
        });
    }

    /// Segmented control: one shared track, the chosen option filled with the accent colour.
    pub(super) unsafe fn segmented(&self, rects: &[Rect], labels: &[&str], selected: usize, colors: Palette) {
        let r = &self.r;
        let (first, last) = (rects[0], rects[rects.len() - 1]);
        let track = (first.0 - 3.0, first.1 - 3.0, last.0 + last.2 - first.0 + 6.0, first.3 + 6.0);
        r.round(track, track.3 / 2.0, rgba(colors.foreground, 0.06));
        for (i, (rect, label)) in rects.iter().zip(labels).enumerate() {
            let hovered = self.hover(*rect);
            if i == selected {
                r.round(*rect, rect.3 / 2.0, rgba(colors.accent, 1.0));
            } else if hovered {
                r.round(*rect, rect.3 / 2.0, rgba(colors.foreground, 0.09));
            }
            let color = if i == selected { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, if hovered { 0.95 } else { 0.68 }) };
            r.text(label, &r.small, (rect.0 + 6.0, rect.1, rect.2 - 12.0, rect.3), color, 1);
        }
    }

    pub(super) unsafe fn switch(&self, x: f32, y: f32, on: bool, colors: Palette) {
        let r = &self.r;
        r.round((x, y, 34.0, 18.0), 9.0, rgba(if on { colors.accent } else { colors.foreground }, if on { 1.0 } else { 0.16 }));
        r.round((x + if on { 18.0 } else { 2.0 }, y + 2.0, 14.0, 14.0), 7.0, rgba(if on { 0xffffff } else { colors.foreground }, if on { 1.0 } else { 0.65 }));
    }

    /// Page title + subtitle on the left (never wider than `right`), close button on the right.
    pub(super) unsafe fn draw_page_header(&self, title: &str, subtitle: &str, right: f32, colors: Palette) {
        let r = &self.r;
        let width = (right - OX - 28.0).max(40.0);
        r.text(title, &r.h1, (OX + 20.0, 13.0, width, 32.0), rgba(colors.foreground, 0.96), 0);
        if !subtitle.is_empty() {
            r.text(subtitle, &r.small, (OX + 20.0, 44.0, width, 18.0), rgba(colors.foreground, 0.55), 0);
        }
        self.icon_button(PAGE_BACK, glyph::CLOSE, colors);
    }

    pub(super) unsafe fn empty_state(&self, g: &str, message: &str, area: Rect, colors: Palette) {
        let r = &self.r;
        let cy = area.1 + area.3 / 2.0;
        r.round((area.0 + area.2 / 2.0 - 22.0, cy - 50.0, 44.0, 44.0), 22.0, rgba(colors.accent, 0.14));
        r.glyph(g, (area.0 + area.2 / 2.0 - 22.0, cy - 50.0, 44.0, 44.0), true, rgba(colors.accent, 1.0));
        r.text(message, &r.small, (area.0, cy + 2.0, area.2, 22.0), rgba(colors.foreground, 0.6), 1);
    }

    /// Elapsed / remaining labels and the seek bar. Everything about it is animated: the bar glides with playback
    /// and over seeks, thickens smoothly under the pointer, a knob grows out of the playhead, a faint preview
    /// shows where a click would land, and the knob follows a drag (the labels show the time being chosen).
    pub(super) unsafe fn progress(&self, bar: Rect, hit: Rect, colors: Palette) {
        let r = &self.r;
        let dur = self.track.as_ref().map_or(0.0, |t| t.duration);
        let e = smooth(self.seek_hover.x.clamp(0.0, 1.0));
        let scrubbing = self.scrub.is_some();
        let frac = if dur > 0.0 { self.bar.x.clamp(0.0, 1.0) } else { 0.0 };
        let shown = if scrubbing { frac * dur } else { self.pos().min(dur.max(0.0)) };
        let label = rgba(colors.foreground, 0.55 + 0.4 * e);
        r.text(&mmss(shown as u64), &r.tiny, (bar.0 - 46.0, bar.1 - 8.0, 40.0, 20.0), label, 2);
        // The right label counts down (like every media player), so it moves while the left one does.
        let right = if dur > 0.0 { format!("-{}", mmss((dur - shown).max(0.0).round() as u64)) } else { "--:--".to_owned() };
        r.text(&right, &r.tiny, (bar.0 + bar.2 + 6.0, bar.1 - 8.0, 40.0, 20.0), label, 0);
        let _ = self.hover(hit) && dur > 0.0;
        let thick = 4.0 + 3.0 * e;
        let cy = bar.1 + bar.3 / 2.0;
        let y = cy - thick / 2.0;
        r.round((bar.0, y, bar.2, thick), thick / 2.0, rgba(colors.foreground, 0.12 + 0.05 * e));
        if dur <= 0.0 {
            return;
        }
        let played = bar.2 * frac;
        // Where a click would land: a light fill between the playhead and the pointer.
        if !scrubbing && e > 0.01 && inside(hit, self.mouse) {
            let x = self.mouse.0.clamp(bar.0, bar.0 + bar.2);
            let (a, b) = if x > bar.0 + played { (bar.0 + played, x) } else { (x, bar.0 + played) };
            r.round((a, y, b - a, thick), thick / 2.0, rgba(colors.foreground, 0.16 * e));
        }
        if played > 0.5 {
            r.round((bar.0, y, played.max(thick), thick), thick / 2.0, rgba(colors.accent, 1.0));
        }
        let knob = 5.0 * e + if scrubbing { 1.5 } else { 0.0 };
        if knob > 0.2 {
            let head = bar.0 + played;
            r.round((head - knob - 4.0, cy - knob - 4.0, (knob + 4.0) * 2.0, (knob + 4.0) * 2.0), knob + 4.0, rgba(colors.accent, 0.22 * e));
            r.round((head - knob, cy - knob, knob * 2.0, knob * 2.0), knob, rgba(0xffffff, e.max(0.0)));
        }
    }

    /// Previous / play-pause / next, drawn as solid shapes.
    pub(super) unsafe fn transport(&self, prev: Rect, play: Rect, next: Rect, colors: Palette) {
        let r = &self.r;
        let (fg, bg) = (rgba(colors.foreground, 1.0), rgba(colors.background, 1.0));
        for (b, dir) in [(prev, -1.0f32), (next, 1.0)] {
            let hovered = self.hover(b);
            self.pressable(b, || {
                if hovered {
                    r.round(b, b.3 / 2.0, rgba(colors.foreground, 0.12));
                }
                let color = rgba(colors.foreground, if hovered { 1.0 } else { 0.85 });
                let (x, y) = (b.0 + b.2 / 2.0, b.1 + b.3 / 2.0);
                r.triangle((x - 6.0 * dir, y - 7.0), (x + 5.0 * dir, y), (x - 6.0 * dir, y + 7.0), color);
                r.round((x + 6.0 * dir - 1.5, y - 7.0, 3.0, 14.0), 1.5, color);
            });
        }
        let grow = if self.hover(play) { 2.0 } else { 0.0 };
        self.pressable(play, || {
            r.round((play.0 - grow, play.1 - grow, play.2 + grow * 2.0, play.3 + grow * 2.0), play.3 / 2.0 + grow, fg);
            let (x, y) = (play.0 + play.2 / 2.0, play.1 + play.3 / 2.0);
            if self.playing() {
                r.round((x - 6.0, y - 7.0, 4.0, 14.0), 1.5, bg);
                r.round((x + 2.0, y - 7.0, 4.0, 14.0), 1.5, bg);
            } else {
                r.triangle((x - 4.0, y - 8.0), (x + 8.0, y), (x - 4.0, y + 8.0), bg);
            }
        });
    }

    pub(super) unsafe fn equalizer(&self, x: f32, cy: f32, color: u32) {
        for i in 0..5 {
            let f = i as f32;
            let h = if !self.playing() {
                3.0
            } else if self.meter.is_some() {
                3.0 + 14.0 * self.levels[i].clamp(0.0, 1.0).powf(0.7)
            } else {
                let a = (self.phase * (5.3 + f * 1.1) + f * 2.1).sin() * (self.phase * 2.3 + f).cos();
                4.0 + 13.0 * a.abs()
            };
            self.r.round((x + f * 4.5, cy - h / 2.0, 2.6, h), 1.3, rgba(color, 1.0));
        }
    }

    /// Scrollbar for the shared list area.
    pub(super) unsafe fn list_scrollbar(&self, len: usize, colors: Palette) {
        if len <= LIST_ROWS { return; }
        let track = (OX + OPEN.0 - 14.0, LIST_AREA.1, 3.0, LIST_AREA.3 - 4.0);
        self.r.round(track, 1.5, rgba(colors.foreground, 0.08));
        let h = (track.3 * LIST_ROWS as f32 / len as f32).max(18.0);
        let y = track.1 + (track.3 - h) * self.list_scroll as f32 / (len - LIST_ROWS) as f32;
        self.r.round((track.0, y, track.2, h), 1.5, rgba(colors.foreground, 0.4));
    }
}
