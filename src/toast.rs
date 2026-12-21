//! The bottom snackbar: confirmations, undo, snooze and quick actions.

use super::*;

impl App {
    pub(super) fn show_toast(&mut self, text: String, actions: Vec<(String, ToastAction)>, secs: u64) {
        self.toast = Some(Toast { text, actions, until: Instant::now() + Duration::from_secs(secs), born: Instant::now() });
    }

    /// Confirmation with an "Undo" button, kept for 6 seconds.
    pub(super) fn offer_undo(&mut self, text: String, undo: Undo) {
        self.undo = Some(undo);
        let label = if self.english { "Undo" } else { "Annuler" }.to_owned();
        self.show_toast(text, vec![(label, ToastAction::Undo)], 6);
    }

    /// Toast card and its buttons.
    pub(super) fn toast_layout(&self) -> Option<(Rect, Vec<(Rect, ToastAction)>)> {
        let t = self.toast.as_ref().filter(|t| t.until > Instant::now())?;
        let r = &self.r;
        let labels: Vec<f32> = t.actions.iter().map(|(l, _)| unsafe { r.text_width(l, &r.small) } + 24.0).collect();
        let buttons: f32 = labels.iter().map(|w| w + 6.0).sum();
        let text_w = unsafe { r.text_width(&t.text, &r.small) }.min(OPEN.0 - 80.0 - buttons);
        let w = 16.0 + text_w + if buttons > 0.0 { 14.0 + buttons - 6.0 + 4.0 } else { 16.0 };
        let on_home = self.page == ContentPage::Home && !self.settings_open && self.source.is_none();
        let y = if on_home { DOCK_Y + (DOCK_SIZE - TOAST_H) / 2.0 } else { TOAST_Y };
        let card = (CX - w / 2.0, y, w, TOAST_H);
        let mut x = card.0 + 16.0 + text_w + 14.0;
        let rects = t.actions.iter().zip(&labels).map(|((_, action), bw)| {
            let b = (x, card.1 + 4.0, *bw, TOAST_H - 8.0);
            x += bw + 6.0;
            (b, *action)
        }).collect();
        Some((card, rects))
    }

    pub(super) fn click_toast(&mut self) -> bool {
        let Some((card, buttons)) = self.toast_layout() else { return false };
        if !inside(card, self.mouse) {
            return false;
        }
        let Some(action) = buttons.iter().find(|(b, _)| inside(*b, self.mouse)).map(|(_, a)| *a) else { return true };
        let en = self.english;
        self.toast = None;
        match action {
            ToastAction::Undo => match self.undo.take() {
                Some(Undo::Note(i, text)) => {
                    let i = i.min(self.notes.len());
                    self.notes.insert(i, text);
                    self.selected_note = Some(i);
                    extra::save_notes(&self.notes);
                }
                Some(Undo::Reminder(reminder)) => {
                    self.reminders.push(reminder);
                    self.reminders.sort_by_key(|r| r.due);
                    extra::save_reminders(&self.reminders);
                }
                Some(Undo::Clipboard(items)) => *self.clipboard.lock().unwrap() = items,
                Some(Undo::Muted(apps)) => extra::save_muted_apps(&apps),
                Some(Undo::Shelf(items)) => {
                    self.shelf = items;
                    shelf::save(&self.shelf);
                }
                None => {}
            },
            ToastAction::Snooze(secs) => {
                if let Some(reminder) = self.fired.take() {
                    let due = sys::unix_now() + secs;
                    self.reminders.push(extra::Reminder { due, title: reminder.title, warned: true });
                    self.reminders.sort_by_key(|r| r.due);
                    extra::save_reminders(&self.reminders);
                    let when = sys::when(due, en);
                    self.show_toast(if en { format!("Snoozed until {when}") } else { format!("Reporté à {when}") }, Vec::new(), 3);
                }
            }
            ToastAction::Dismiss => self.fired = None,
            ToastAction::LanguageSettings => extra::open_language_settings(),
            ToastAction::OpenPrivacy => {
                self.settings_open = false;
                self.go(ContentPage::Privacy);
            }
            ToastAction::OpenScreenshot => {
                if let Some(p) = &self.last_shot { more::open_path(p); }
            }
            ToastAction::ShelveScreenshot => {
                if let Some(p) = self.last_shot.clone() {
                    shelf::add(&mut self.shelf, &[p]);
                    shelf::save(&self.shelf);
                    self.settings_open = false;
                    self.go(ContentPage::Shelf);
                }
            }
            ToastAction::OpenUpdate => {
                let outcome = self.update.lock().unwrap().clone();
                if extra::check_updates(en).is_err() {
                    if let Some(update::Outcome::Newer { url, .. }) = outcome {
                        more::open_path(std::path::Path::new(&url));
                    }
                }
            }
            ToastAction::JoinMeeting => {
                if let Some(link) = self.meeting_link.take() {
                    more::open_path(std::path::Path::new(&link));
                }
            }
        }
        true
    }

    pub(super) unsafe fn draw_toast(&self, colors: Palette) {
        let Some((card, buttons)) = self.toast_layout() else { return };
        let Some(t) = &self.toast else { return };
        let r = &self.r;
        // Pops in: grows from 86 % with a small bounce while it fades in.
        let age = t.born.elapsed().as_secs_f32();
        let (pop, fade) = if self.reduced() { (1.0, 1.0) } else { (spring_curve(age, 0.34, 0.68), (age / 0.14).min(1.0)) };
        let base = r.alpha.get();
        r.alpha.set(base * fade);
        let old = r.push_scale(card.0 + card.2 / 2.0, card.1 + card.3 / 2.0, 0.86 + 0.14 * pop);
        for i in 1..=4 {
            r.round((card.0 - 1.0, card.1 + i as f32, card.2 + 2.0, card.3), card.3 / 2.0, rgba(0x000000, 0.07));
        }
        r.round(card, card.3 / 2.0, rgba(colors.background, 1.0));
        r.round(card, card.3 / 2.0, rgba(colors.accent, 0.16));
        r.outline(card, card.3 / 2.0, 1.0, rgba(colors.accent, 0.45));
        let text_right = buttons.first().map_or(card.0 + card.2 - 16.0, |(b, _)| b.0 - 14.0);
        r.text(&t.text, &r.small, (card.0 + 16.0, card.1, text_right - card.0 - 16.0, card.3), rgba(colors.foreground, 0.96), 0);
        for (i, ((b, _), (label, _))) in buttons.iter().zip(&t.actions).enumerate() {
            let hovered = self.hover(*b);
            let primary = i == 0;
            self.pressable(*b, || {
                r.round(*b, b.3 / 2.0, if primary { rgba(colors.accent, if hovered { 0.85 } else { 1.0 }) } else { rgba(colors.foreground, if hovered { 0.16 } else { 0.08 }) });
                r.text(label, &r.small, *b, if primary { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, 0.9) }, 1);
            });
        }
        r.set_transform(&old);
        r.alpha.set(base);
    }
}
