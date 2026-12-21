//! Inline editor: typing notes, reminders and the weather city in place, with IME support.

use super::*;

impl App {
    pub(super) unsafe fn focus_editor(&mut self) {
        // The island normally never takes focus; while typing it does, so keys reach it.
        let _ = SetForegroundWindow(self.hwnd);
        let _ = SetFocus(self.hwnd);
        // Windows may refuse; the field then says « click to keep typing », and that click activates it.
        self.editor_focus = GetForegroundWindow() == self.hwnd;
    }

    pub(super) fn begin_edit(&mut self, kind: EditKind, initial: &str) {
        let text: Vec<char> = initial.chars().collect();
        self.editor = Some(Editor { kind, cursor: text.len(), text, error: false, typed: Instant::now() });
        self.toast = None;
        unsafe { self.focus_editor(); }
    }

    /// Puts the IME composition (Japanese, Chinese, Korean input) right under the text cursor.
    pub(super) unsafe fn place_ime(&self, hwnd: HWND) {
        use windows::Win32::UI::Input::Ime::*;
        let Some(ed) = &self.editor else { return };
        let caret = self.r.text_width(&ed.text[..ed.cursor].iter().collect::<String>(), &self.r.body);
        let offset = (caret - (EDIT_FIELD.2 - 32.0)).max(0.0);
        let x = EDIT_FIELD.0 + 14.0 + caret - offset;
        let point = POINT { x: (x * self.scale) as i32, y: ((EDIT_FIELD.1 + EDIT_FIELD.3 - 6.0) * self.scale) as i32 };
        let context = ImmGetContext(hwnd);
        if context.is_invalid() { return; }
        let _ = ImmSetCompositionWindow(context, &COMPOSITIONFORM { dwStyle: CFS_POINT, ptCurrentPos: point, rcArea: RECT::default() });
        let _ = ImmSetCandidateWindow(context, &CANDIDATEFORM { dwIndex: 0, dwStyle: CFS_CANDIDATEPOS, ptCurrentPos: point, rcArea: RECT::default() });
        let _ = ImmReleaseContext(hwnd, context);
    }

    pub(super) fn end_edit(&mut self) {
        self.editor = None;
        self.editor_focus = false;
        self.high_surrogate = None;
    }

    pub(super) fn edit_limit(kind: EditKind) -> usize {
        match kind { EditKind::City => 60, EditKind::Reminder(_) => 140, _ => 600 }
    }

    pub(super) fn edit_insert(&mut self, text: &str) {
        let Some(ed) = self.editor.as_mut() else { return };
        let limit = Self::edit_limit(ed.kind);
        for c in text.chars().map(|c| if c == '\n' || c == '\t' { ' ' } else { c }).filter(|c| !c.is_control()) {
            if ed.text.len() >= limit { break; }
            ed.text.insert(ed.cursor, c);
            ed.cursor += 1;
        }
        ed.error = false;
        ed.typed = Instant::now();
    }

    /// Keyboard in the editor. Returns false for keys it does not use.
    pub(super) fn edit_key(&mut self, vk: u16, ctrl: bool) -> bool {
        let Some(ed) = self.editor.as_mut() else { return false };
        let word_start = |t: &[char], mut i: usize| {
            while i > 0 && t[i - 1].is_whitespace() { i -= 1; }
            while i > 0 && !t[i - 1].is_whitespace() { i -= 1; }
            i
        };
        let word_end = |t: &[char], mut i: usize| {
            while i < t.len() && t[i].is_whitespace() { i += 1; }
            while i < t.len() && !t[i].is_whitespace() { i += 1; }
            i
        };
        ed.typed = Instant::now();
        match VIRTUAL_KEY(vk) {
            VK_RETURN => { self.commit_edit(); return true; }
            VK_ESCAPE => { self.end_edit(); return true; }
            VK_BACK => {
                let from = if ctrl { word_start(&ed.text, ed.cursor) } else { ed.cursor.saturating_sub(1) };
                ed.text.drain(from..ed.cursor);
                ed.cursor = from;
            }
            VK_DELETE => {
                let to = if ctrl { word_end(&ed.text, ed.cursor) } else { (ed.cursor + 1).min(ed.text.len()) };
                ed.text.drain(ed.cursor..to);
            }
            VK_LEFT => ed.cursor = if ctrl { word_start(&ed.text, ed.cursor) } else { ed.cursor.saturating_sub(1) },
            VK_RIGHT => ed.cursor = if ctrl { word_end(&ed.text, ed.cursor) } else { (ed.cursor + 1).min(ed.text.len()) },
            VK_HOME => ed.cursor = 0,
            VK_END => ed.cursor = ed.text.len(),
            VK_V if ctrl => {
                if let Some(text) = extra::read_clipboard_now() { self.edit_insert(&text); }
                return true;
            }
            VK_A if ctrl => ed.cursor = ed.text.len(),
            _ => return false,
        }
        ed.error = false;
        true
    }

    pub(super) fn reminder_from_text(&self, text: &str, picked: Option<i64>) -> Option<extra::Reminder> {
        let (today, minute) = sys::local_today();
        let (due, label) = sys::parse_reminder(text, today, minute, picked)?;
        let due = sys::due_unix(&due);
        let now = sys::unix_now();
        if due <= now { return None; }
        let title = if label.is_empty() { if self.english { "Reminder" } else { "Rappel" }.to_owned() } else { label };
        Some(extra::Reminder { due, title, warned: due - now <= 10 * 60 })
    }

    pub(super) fn commit_edit(&mut self) {
        let Some(ed) = self.editor.as_ref() else { return };
        let text = ed.text.iter().collect::<String>().trim().to_owned();
        let en = self.english;
        match ed.kind {
            EditKind::NewNote => {
                if !text.is_empty() {
                    self.notes.insert(0, text);
                    self.selected_note = None;
                    self.list_scroll = 0;
                    extra::save_notes(&self.notes);
                }
            }
            EditKind::EditNote(i) => {
                if i < self.notes.len() && !text.is_empty() {
                    self.notes[i] = text;
                    extra::save_notes(&self.notes);
                }
            }
            EditKind::Reminder(picked) => {
                if text.is_empty() {
                    self.end_edit();
                    return;
                }
                let Some(reminder) = self.reminder_from_text(&text, picked) else {
                    if let Some(ed) = self.editor.as_mut() { ed.error = true; }
                    return;
                };
                let when = sys::when(reminder.due, en);
                self.reminders.push(reminder);
                self.reminders.sort_by_key(|r| r.due);
                extra::save_reminders(&self.reminders);
                self.end_edit();
                self.show_toast(if en { format!("Reminder set · {when}") } else { format!("Rappel créé · {when}") }, Vec::new(), 3);
                return;
            }
            EditKind::City => {
                if !text.is_empty() {
                    extra::save_weather_city(&text);
                    if self.modules & 8 == 0 { self.modules |= 8; extra::save_modules(self.modules); }
                }
            }
            EditKind::Agenda => {
                // Empty removes the link; otherwise an https:// or webcal:// address.
                let lower = text.to_ascii_lowercase();
                if !text.is_empty() && !(lower.starts_with("https://") || lower.starts_with("webcal://")) {
                    if let Some(ed) = self.editor.as_mut() { ed.error = true; }
                    return;
                }
                extra::save_text("agenda-ics", &text);
                self.agenda.refresh();
                self.end_edit();
                let message = match (text.is_empty(), en) {
                    (true, true) => "Calendar link removed",
                    (true, false) => "Lien d’agenda retiré",
                    (false, true) => "Calendar linked · reading it now",
                    (false, false) => "Agenda lié · lecture en cours",
                };
                self.show_toast(message.to_owned(), Vec::new(), 4);
                return;
            }
        }
        self.end_edit();
    }

    /// Character index under the pointer in the editor field.
    pub(super) fn edit_hit_index(&self) -> usize {
        let Some(ed) = &self.editor else { return 0 };
        let inner_w = EDIT_FIELD.2 - 28.0;
        let caret = unsafe { self.r.text_width(&ed.text[..ed.cursor].iter().collect::<String>(), &self.r.body) };
        let offset = (caret - (inner_w - 4.0)).max(0.0);
        let x = self.mouse.0 - EDIT_FIELD.0 - 14.0 + offset;
        let mut best = (0usize, f32::MAX);
        let mut prefix = String::new();
        for i in 0..=ed.text.len() {
            let w = unsafe { self.r.text_width(&prefix, &self.r.body) };
            if (w - x).abs() < best.1 { best = (i, (w - x).abs()); }
            if let Some(c) = ed.text.get(i) { prefix.push(*c); }
        }
        best.0
    }

    pub(super) fn reminder_chips(&self) -> [&'static str; 4] {
        if self.english { ["in 10 min", "in 1 h", "tomorrow 9:00", "18:30"] } else { ["dans 10 min", "dans 1 h", "demain 9h", "18h30"] }
    }

    pub(super) fn click_editor(&mut self) {
        let m = self.mouse;
        let Some(kind) = self.editor.as_ref().map(|e| e.kind) else { return };
        if inside(PAGE_BACK, m) || inside(EDIT_CANCEL, m) {
            self.end_edit();
        } else if inside(EDIT_SAVE, m) {
            self.commit_edit();
        } else if inside(EDIT_FIELD, m) {
            let index = self.edit_hit_index();
            if let Some(ed) = self.editor.as_mut() { ed.cursor = index; ed.typed = Instant::now(); }
            unsafe { self.focus_editor(); }
        } else if matches!(kind, EditKind::Reminder(_)) {
            if let Some(i) = (0..4).find(|i| inside(edit_chip(*i), m)) {
                let chip = self.reminder_chips()[i];
                let needs_space = self.editor.as_ref().is_some_and(|e| e.cursor > 0 && !e.text[e.cursor - 1].is_whitespace());
                if needs_space { self.edit_insert(" "); }
                self.edit_insert(chip);
                unsafe { self.focus_editor(); }
            }
        }
    }

    /// Inline editor: a single field with live feedback, drawn in place of the page.
    pub(super) unsafe fn draw_editor(&self, ed: &Editor, colors: Palette) {
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.96);
        let dim = rgba(colors.foreground, 0.55);
        let (title, subtitle, placeholder) = match ed.kind {
            EditKind::NewNote => (if en { "New note" } else { "Nouvelle note" }, if en { "Enter to save · Esc to cancel" } else { "Entrée pour enregistrer · Échap pour annuler" }, if en { "Write something…" } else { "Écris quelque chose…" }),
            EditKind::EditNote(_) => (if en { "Edit note" } else { "Modifier la note" }, if en { "Enter to save · Esc to cancel" } else { "Entrée pour enregistrer · Échap pour annuler" }, ""),
            EditKind::Reminder(_) => (if en { "New reminder" } else { "Nouveau rappel" }, if en { "What and when, in your own words" } else { "Quoi et quand, avec tes mots" }, if en { "e.g. Call mom in 20 min" } else { "ex. Appeler maman dans 20 min" }),
            EditKind::City => (if en { "Weather city" } else { "Ville météo" }, if en { "Type a city name, then Enter" } else { "Saisis une ville puis Entrée" }, "Paris"),
            EditKind::Agenda => (if en { "Calendar link" } else { "Lien d’agenda" }, if en { "Paste the secret iCal address · empty to remove" } else { "Colle l’adresse iCal secrète · vide pour retirer" }, "https://…/basic.ics"),
        };
        self.draw_page_header(title, subtitle, HDR_R, colors);

        let field = EDIT_FIELD;
        let hovered = self.hover(field);
        r.round(field, 12.0, rgba(colors.foreground, if hovered { 0.09 } else { 0.065 }));
        let border = if ed.error { rgba(0xff6b6b, 0.9) } else if self.editor_focus { rgba(colors.accent, 0.95) } else { rgba(colors.foreground, 0.14) };
        r.outline(field, 12.0, if self.editor_focus || ed.error { 1.5 } else { 1.0 }, border);
        let inner = (field.0 + 14.0, field.1, field.2 - 28.0, field.3);
        let text: String = ed.text.iter().collect();
        let caret = r.text_width(&ed.text[..ed.cursor].iter().collect::<String>(), &r.body);
        let offset = (caret - (inner.2 - 4.0)).max(0.0);
        if text.is_empty() {
            r.text(placeholder, &r.body, inner, rgba(colors.foreground, 0.32), 0);
        } else {
            r.scrolling_text(&text, &r.body, inner, fg, -offset, r.text_width(&text, &r.body));
        }
        let blink = ed.typed.elapsed().as_millis() / 500 % 2 == 0;
        if self.editor_focus && blink {
            r.round((inner.0 + caret - offset, field.1 + 12.0, 1.6, field.3 - 24.0), 0.8, rgba(colors.accent, 1.0));
        }

        // Feedback line: what the reminder will be, or why it cannot be created.
        let line = (OX + 22.0, 128.0, OPEN.0 - 44.0, 24.0);
        match ed.kind {
            EditKind::Reminder(picked) => {
                let parsed = (!text.trim().is_empty()).then(|| self.reminder_from_text(&text, picked)).flatten();
                match parsed {
                    Some(rem) => r.text(&format!("→  {} · {}", rem.title, sys::when(rem.due, en)), &r.small, line, rgba(colors.accent, 1.0), 0),
                    None if ed.error || (!text.trim().is_empty() && ed.typed.elapsed() > Duration::from_millis(900)) => r.text(
                        if en { "Add a time: “in 20 min”, “tomorrow 9:00”, “18:30”, “friday 10am”" } else { "Ajoute une heure : « dans 20 min », « demain 9h », « 18h30 », « vendredi 10h »" },
                        &r.small, line, rgba(0xff8a8a, 1.0), 0),
                    None => r.text(if en { "Tip: the day picked in the calendar is used when you give only a time" } else { "Astuce : le jour choisi dans le calendrier sert si tu ne donnes qu’une heure" }, &r.small, line, dim, 0),
                }
                for (i, chip) in self.reminder_chips().iter().enumerate() {
                    let b = edit_chip(i);
                    let h = self.hover(b);
                    r.round(b, b.3 / 2.0, rgba(colors.foreground, if h { 0.14 } else { 0.06 }));
                    r.text(chip, &r.small, b, rgba(colors.foreground, if h { 1.0 } else { 0.8 }), 1);
                }
            }
            _ if !self.editor_focus => r.text(if en { "Click the field to keep typing" } else { "Clique dans le champ pour continuer" }, &r.small, line, dim, 0),
            EditKind::NewNote | EditKind::EditNote(_) => {
                let n = ed.text.len();
                let limit = Self::edit_limit(ed.kind);
                if n > limit - 100 {
                    r.text(&format!("{n} / {limit}"), &r.small, line, dim, 2);
                }
            }
            EditKind::City => {}
            EditKind::Agenda => {
                let status = *self.agenda.ics.lock().unwrap();
                let (message, color) = match (ed.error, status, en) {
                    (true, _, true) => ("The link must start with https:// or webcal://".to_owned(), rgba(0xff8a8a, 1.0)),
                    (true, _, false) => ("Le lien doit commencer par https:// ou webcal://".to_owned(), rgba(0xff8a8a, 1.0)),
                    (_, calendar::Source::Ok(n), true) => (format!("Linked · {n} meeting(s) in the next 14 days"), rgba(colors.accent, 1.0)),
                    (_, calendar::Source::Ok(n), false) => (format!("Lié · {n} réunion(s) dans les 14 prochains jours"), rgba(colors.accent, 1.0)),
                    (_, calendar::Source::Failed, true) => ("The current link could not be read".to_owned(), rgba(0xff8a8a, 1.0)),
                    (_, calendar::Source::Failed, false) => ("Le lien actuel n’a pas pu être lu".to_owned(), rgba(0xff8a8a, 1.0)),
                    (_, calendar::Source::Off, true) => ("Outlook: Settings › Calendar › Shared calendars › Publish · Google: calendar settings › Secret address".to_owned(), dim),
                    (_, calendar::Source::Off, false) => ("Outlook : Paramètres › Calendriers partagés › Publier · Google : Paramètres › Adresse secrète".to_owned(), dim),
                };
                r.text(&message, &r.small, line, color, 0);
            }
        }
        self.setting_button(EDIT_CANCEL, if en { "Cancel" } else { "Annuler" }, false, colors);
        let save = match ed.kind { EditKind::Reminder(_) => if en { "Create" } else { "Créer" }, _ => if en { "Save" } else { "Enregistrer" } };
        self.setting_button(EDIT_SAVE, save, true, colors);
    }
}
