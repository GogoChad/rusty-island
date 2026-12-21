//! Privacy page: camera and microphone cards, recent activity, options, the mirror, and the live updates behind them.

use super::*;

impl App {
    /// Status green / red, darker on the light theme so text stays readable.
    pub(super) fn tone(&self, c: u32) -> u32 {
        match (self.theme, c) {
            (1, GREEN) => 0x16864a,
            (1, RED) => 0xd70015,
            _ => c,
        }
    }

    pub(super) unsafe fn privacy_icon(&self, b: Rect, g: &str, tone: Option<u32>, off: bool, colors: Palette) {
        let r = &self.r;
        let c = tone.map_or(colors.foreground, |t| self.tone(t));
        r.round(b, b.3 / 2.0, rgba(c, if tone.is_some() { 0.16 } else { 0.07 }));
        r.glyph(g, b, false, rgba(c, if tone.is_some() { 1.0 } else { 0.8 }));
        if off {
            let (from, to) = ((b.0 + 8.0, b.1 + b.3 - 8.0), (b.0 + b.2 - 8.0, b.1 + 8.0));
            r.line(from, to, 4.0, rgba(colors.background, 1.0));
            r.line(from, to, 1.6, rgba(c, 1.0));
        }
    }

    /// One bar in place of private text: it shows that something is there, never what.
    pub(super) unsafe fn redacted(&self, text: &str, rect: Rect, colors: Palette) {
        let w = self.r.text_width(text, &self.r.small).clamp(36.0, rect.2.max(36.0));
        self.r.round((rect.0, rect.1 + rect.3 / 2.0 - 4.5, w, 9.0), 4.5, rgba(colors.foreground, 0.16));
    }

    pub(super) fn since(&self, minutes: u64) -> String {
        match minutes {
            0 => if self.english { "just now".to_owned() } else { "à l’instant".to_owned() },
            m if m < 60 => format!("{m} min"),
            m => format!("{} h {:02}", m / 60, m % 60),
        }
    }

    pub(super) unsafe fn draw_privacy(&self, colors: Palette) {
        if self.mirror.is_some() {
            self.draw_mirror(colors);
            return;
        }
        use privacy::Kind;
        let r = &self.r;
        let en = self.english;
        let fg = rgba(colors.foreground, 0.95);
        let dim = rgba(colors.foreground, 0.56);
        let s = self.privacy_now();
        let now = privacy::filetime_now();
        let hard = s.devices.hard_off();
        let (cams, mics) = (s.users(Kind::Camera), s.users(Kind::Mic));
        let subtitle = match (cams.first(), mics.first()) {
            (Some(u), _) => if en { format!("{} is using your camera", u.app) } else { format!("{} utilise ta caméra", u.app) },
            (None, Some(u)) => if en { format!("{} is using your microphone", u.app) } else { format!("{} utilise ton micro", u.app) },
            _ => if en { "Nothing is using your camera or microphone".to_owned() } else { "Rien n’utilise ta caméra ni ton micro".to_owned() },
        };
        self.draw_page_header(if en { "Privacy" } else { "Confidentialité" }, &subtitle, HDR_R, colors);
        let who = |list: &[&privacy::Use]| -> String {
            let more = if list.len() > 1 { format!(" + {}", list.len() - 1) } else { String::new() };
            format!("{}{more} · {}", list[0].app, self.since(privacy::minutes(list[0].start, now)))
        };
        let m = self.mouse;
        for c in PRIV_CARDS {
            r.round(c, 14.0, rgba(colors.foreground, 0.05));
        }

        // Camera
        let c = PRIV_CARDS[0];
        let (tone, mut status) = if hard {
            (Some(RED), if en { "Off at device level" } else { "Désactivée (appareil)" }.to_owned())
        } else if s.camera_blocked {
            (Some(RED), if en { "Off for every app" } else { "Coupée pour toutes les applis" }.to_owned())
        } else if !cams.is_empty() {
            (Some(GREEN), who(&cams))
        } else if s.devices.total == 0 {
            (None, if en { "No camera found" } else { "Aucune caméra trouvée" }.to_owned())
        } else {
            (None, if en { "Not in use" } else { "Inutilisée" }.to_owned())
        };
        let mut status_color = tone.map_or(dim, |t| rgba(self.tone(t), 1.0));
        let hint = if inside(CAM_SOFT, m) {
            Some(if en { "Blocks apps the next time they open it" } else { "Bloque les applis à leur prochaine ouverture" })
        } else if inside(CAM_HARD, m) {
            Some(if en { "Device level · needs admin approval" } else { "Niveau appareil · accord admin requis" })
        } else if inside(CAM_MIRROR, m) {
            Some(if en { "See yourself · nothing is recorded" } else { "Vois-toi · rien n’est enregistré" })
        } else {
            None
        };
        if let Some(h) = hint {
            status = h.to_owned();
            status_color = rgba(colors.foreground, 0.75);
        }
        self.privacy_icon((c.0 + 14.0, c.1 + 12.0, 30.0, 30.0), glyph::CAMERA, tone, hard || s.camera_blocked, colors);
        r.text(if en { "Camera" } else { "Caméra" }, &r.body, (c.0 + 54.0, c.1 + 8.0, c.2 - 150.0, 22.0), fg, 0);
        r.text("Ctrl+Alt+K", &r.tiny, (c.0 + c.2 - 96.0, c.1 + 10.0, 82.0, 18.0), dim, 2);
        r.text(&status, &r.small, (c.0 + 54.0, c.1 + 29.0, c.2 - 66.0, 18.0), status_color, 0);
        let soft = if s.camera_blocked { if en { "Turn on" } else { "Activer" } } else if en { "Turn off" } else { "Couper" };
        self.setting_button(CAM_SOFT, soft, s.camera_blocked && !hard, colors);
        let device = if self.device_busy {
            if en { "Waiting…" } else { "Patiente…" }
        } else if hard {
            if en { "Device on" } else { "Réactiver" }
        } else if en {
            "Device off"
        } else {
            "Désactiver"
        };
        self.setting_button(CAM_HARD, device, hard && !self.device_busy, colors);
        self.setting_button(CAM_MIRROR, if en { "Mirror" } else { "Miroir" }, false, colors);

        // Microphone
        let c = PRIV_CARDS[1];
        let (tone, mut status) = if self.mic_muted {
            (Some(RED), if en { "Muted for every app" } else { "Coupé pour toutes les applis" }.to_owned())
        } else if !mics.is_empty() {
            (Some(GREEN), who(&mics))
        } else {
            (None, if en { "Not in use" } else { "Inutilisé" }.to_owned())
        };
        let mut status_color = tone.map_or(dim, |t| rgba(self.tone(t), 1.0));
        if inside(MIC_MUTE, m) {
            status = if en { "Every microphone at once" } else { "Tous les micros d’un coup" }.to_owned();
            status_color = rgba(colors.foreground, 0.75);
        }
        self.privacy_icon((c.0 + 14.0, c.1 + 12.0, 30.0, 30.0), glyph::MIC, tone, self.mic_muted, colors);
        r.text("Microphone", &r.body, (c.0 + 54.0, c.1 + 8.0, c.2 - 150.0, 22.0), fg, 0);
        r.text("Ctrl+Alt+M", &r.tiny, (c.0 + c.2 - 96.0, c.1 + 10.0, 82.0, 18.0), dim, 2);
        r.text(&status, &r.small, (c.0 + 54.0, c.1 + 29.0, c.2 - 66.0, 18.0), status_color, 0);
        let mute = if self.mic_muted { if en { "Unmute" } else { "Réactiver" } } else if en { "Mute" } else { "Couper" };
        self.setting_button(MIC_MUTE, mute, self.mic_muted, colors);

        // Recent activity
        r.text(if en { "Recent activity" } else { "Activité récente" }, &r.tiny, (OX + 20.0, 166.0, 356.0, 16.0), dim, 0);
        r.text("Options", &r.tiny, (OX + 392.0, 166.0, 228.0, 16.0), dim, 0);
        // One row per app: a call using both shows "Camera · Mic" once.
        let mut recent: Vec<(&privacy::Use, Vec<Kind>)> = Vec::new();
        for u in s.recent(now, 8) {
            match recent.iter_mut().find(|(v, _)| v.app == u.app && v.active() == u.active()) {
                Some(row) if !row.1.contains(&u.kind) => row.1.push(u.kind),
                Some(_) => {}
                None => recent.push((u, vec![u.kind])),
            }
        }
        recent.truncate(3);
        if recent.is_empty() {
            let none = if en { "No app has used them today" } else { "Aucune appli ne les a utilisés aujourd’hui" };
            r.text(none, &r.small, (OX + 20.0, PRIV_ROW_Y, 356.0, 22.0), dim, 0);
        }
        for (i, (u, kinds)) in recent.iter().enumerate() {
            let row = (OX + 20.0, PRIV_ROW_Y + i as f32 * 24.0, 356.0, 22.0);
            r.round(row, 8.0, rgba(colors.foreground, 0.035));
            let live = u.active();
            r.round((row.0 + 10.0, row.1 + 8.0, 6.0, 6.0), 3.0, if live { rgba(self.tone(GREEN), 1.0) } else { rgba(colors.foreground, 0.25) });
            r.text(&u.app, &r.small, (row.0 + 24.0, row.1, 146.0, row.3), fg, 0);
            let kind = kinds
                .iter()
                .map(|k| match (k, en) {
                    (Kind::Camera, true) => "Camera",
                    (Kind::Camera, false) => "Caméra",
                    (Kind::Mic, _) => "Micro",
                })
                .collect::<Vec<_>>()
                .join(" · ");
            r.text(&kind, &r.tiny, (row.0 + 174.0, row.1, 92.0, row.3), dim, 0);
            let when = if live {
                let t = self.since(privacy::minutes(u.start, now));
                if en { format!("in use · {t}") } else { format!("actif · {t}") }
            } else {
                let ago = privacy::minutes(u.stop, now);
                let t = self.since(ago);
                if ago == 0 { t } else if en { format!("{t} ago") } else { format!("il y a {t}") }
            };
            r.text(&when, &r.tiny, (row.0 + 262.0, row.1, 84.0, row.3), if live { rgba(self.tone(GREEN), 1.0) } else { dim }, 2);
        }

        // Options
        let labels = if en {
            ["Alert when they turn on", "Hide private text in calls", "Invisible in screen shares"]
        } else {
            ["Alerte à l’activation", "Masquer le privé en appel", "Invisible au partage d’écran"]
        };
        for (i, (label, on)) in labels.iter().zip([self.privacy_alerts, self.privacy_redact, self.privacy_capture]).enumerate() {
            let b = priv_toggle(i);
            let hovered = self.hover(b);
            if hovered {
                r.round(b, 8.0, rgba(colors.foreground, 0.06));
            }
            r.text(label, &r.small, (b.0 + 8.0, b.1, b.2 - 56.0, b.3), if hovered { fg } else { rgba(colors.foreground, 0.85) }, 0);
            self.switch(b.0 + b.2 - 42.0, b.1 + 2.0, on, colors);
        }
    }

    pub(super) unsafe fn draw_mirror(&self, colors: Palette) {
        let Some(mirror) = &self.mirror else { return };
        let r = &self.r;
        let en = self.english;
        let subtitle = if en { "Only on this screen · nothing is recorded" } else { "Seulement à l’écran · rien n’est enregistré" };
        self.draw_page_header(if en { "Mirror" } else { "Miroir" }, subtitle, MIRROR_DONE.0 - 8.0, colors);
        self.setting_button(MIRROR_DONE, if en { "Done" } else { "Terminé" }, true, colors);
        let state = {
            let shared = mirror.shared.lock().unwrap();
            if let Some((id, px)) = &shared.frame {
                let mut cache = self.mirror_bitmap.borrow_mut();
                if cache.as_ref().map(|c| c.0) != Some(*id) {
                    let (w, h) = (privacy::MIRROR_W as u32, privacy::MIRROR_H as u32);
                    let reused = cache.as_ref().is_some_and(|(_, b)| b.CopyFromMemory(None, px.as_ptr() as *const _, w * 4).is_ok());
                    if reused {
                        if let Some(c) = cache.as_mut() {
                            c.0 = *id;
                        }
                    } else {
                        *cache = r.bitmap_bgra(w, h, px).ok().map(|b| (*id, b));
                    }
                }
            }
            shared.state
        };
        let view = MIRROR_VIEW;
        match self.mirror_bitmap.borrow().as_ref() {
            Some((_, b)) => {
                r.image(b, view, 16.0);
                r.round((view.0 + 12.0, view.1 + 12.0, 56.0, 20.0), 10.0, rgba(0x000000, 0.45));
                r.round((view.0 + 20.0, view.1 + 19.0, 6.0, 6.0), 3.0, rgba(GREEN, 1.0));
                r.text(if en { "Live" } else { "Direct" }, &r.tiny, (view.0 + 31.0, view.1 + 12.0, 36.0, 20.0), rgba(0xffffff, 0.95), 0);
            }
            None => {
                r.round(view, 16.0, rgba(colors.foreground, 0.06));
                let message = match (state, en) {
                    (privacy::MirrorState::Blocked, true) => "The camera is turned off for apps",
                    (privacy::MirrorState::Blocked, false) => "La caméra est coupée pour les applis",
                    (privacy::MirrorState::NoCamera, true) => "No camera found",
                    (privacy::MirrorState::NoCamera, false) => "Aucune caméra trouvée",
                    (privacy::MirrorState::Busy, true) => "Another app is using the camera",
                    (privacy::MirrorState::Busy, false) => "Une autre appli utilise la caméra",
                    (privacy::MirrorState::Failed, true) => "The camera could not start",
                    (privacy::MirrorState::Failed, false) => "Impossible de démarrer la caméra",
                    (_, true) => "Starting the camera…",
                    (_, false) => "Démarrage de la caméra…",
                };
                r.glyph(glyph::CAMERA, (view.0 + view.2 / 2.0 - 20.0, view.1 + view.3 / 2.0 - 34.0, 40.0, 40.0), true, rgba(colors.foreground, 0.4));
                r.text(message, &r.small, (view.0, view.1 + view.3 / 2.0 + 8.0, view.2, 20.0), rgba(colors.foreground, 0.6), 1);
            }
        }
    }

    /// Short feedback: a toast when the panel is open, a preview line otherwise.
    pub(super) fn privacy_note(&mut self, text: String) {
        if self.open {
            self.show_toast(text, Vec::new(), 3);
        } else {
            self.note = text;
            self.note_hint.clear();
            self.done = true;
            self.peek = Some(Instant::now() + Duration::from_millis(2600));
        }
    }

    /// Keeps the island out of screen shares, recordings and screenshots.
    pub(super) fn apply_capture(&self) {
        unsafe {
            let _ = SetWindowDisplayAffinity(self.hwnd, if self.privacy_capture { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }

    pub(super) fn toggle_mic(&mut self) {
        let en = self.english;
        let mute = !self.mic_muted;
        let changed = privacy::set_mics_muted(mute, &self.mics_ours);
        if mute {
            self.mics_ours = changed;
        } else {
            self.mics_ours.clear();
        }
        if self.mic.is_none() {
            self.mic = privacy::default_mic();
        }
        let state = unsafe { self.mic.as_ref().and_then(|m| m.GetMute().ok()) }.map(|b| b.as_bool());
        self.mic_muted = state.unwrap_or(false);
        let text = match state {
            None => if en { "No microphone found" } else { "Aucun micro trouvé" },
            Some(true) => if en { "Microphone muted · every app" } else { "Micro coupé · toutes les applis" },
            Some(false) => if en { "Microphone on" } else { "Micro réactivé" },
        };
        self.privacy_note(text.to_owned());
    }

    pub(super) fn toggle_camera(&mut self) {
        let en = self.english;
        let s = self.privacy_now();
        if s.devices.hard_off() {
            self.privacy_note(if en { "Camera is off at device level · see Privacy" } else { "Caméra désactivée (appareil) · voir Confidentialité" }.to_owned());
            return;
        }
        let block = !s.camera_blocked;
        if !privacy::set_camera_blocked(block) {
            self.privacy_note(if en { "Windows refused the change" } else { "Windows a refusé le changement" }.to_owned());
            return;
        }
        self.privacy.lock().unwrap().camera_blocked = block;
        if block {
            self.mirror = None;
        }
        let user = s.users(privacy::Kind::Camera).first().map(|u| u.app.clone());
        let text = match (block, user) {
            (true, Some(app)) => if en { format!("Camera off · {app} may keep it until it closes it") } else { format!("Caméra coupée · {app} peut la garder jusqu’à sa fermeture") },
            (true, None) => if en { "Camera off for every app".to_owned() } else { "Caméra coupée pour toutes les applis".to_owned() },
            (false, _) => if en { "Camera on".to_owned() } else { "Caméra réactivée".to_owned() },
        };
        self.privacy_note(text);
    }

    pub(super) fn toggle_camera_device(&mut self) {
        if self.device_busy {
            return;
        }
        let en = self.english;
        let s = self.privacy_now();
        if s.devices.total == 0 {
            self.privacy_note(if en { "No camera found" } else { "Aucune caméra trouvée" }.to_owned());
            return;
        }
        let enable = s.devices.hard_off();
        if !enable {
            self.mirror = None;
        }
        self.device_busy = true;
        privacy::switch_devices(enable, self.privacy.clone(), self.device_outcome.clone(), self.hwnd.0 as isize);
        self.privacy_note(if en { "Approve the change in the Windows prompt" } else { "Valide le changement dans la fenêtre Windows" }.to_owned());
    }

    pub(super) fn start_mirror(&mut self) {
        let s = self.privacy_now();
        if s.camera_blocked || s.devices.hard_off() {
            let text = if self.english { "Turn the camera on first" } else { "Active d’abord la caméra" };
            self.show_toast(text.to_owned(), Vec::new(), 3);
            return;
        }
        *self.mirror_bitmap.borrow_mut() = None;
        self.mirror = Some(privacy::Mirror::start(self.hwnd.0 as isize));
    }

    pub(super) fn close_mirror(&mut self) {
        self.mirror = None;
        *self.mirror_bitmap.borrow_mut() = None;
    }

    pub(super) fn click_privacy(&mut self) {
        let m = self.mouse;
        if self.mirror.is_some() {
            if inside(MIRROR_DONE, m) {
                self.close_mirror();
            }
            return;
        }
        if inside(CAM_SOFT, m) {
            self.toggle_camera();
        } else if inside(CAM_HARD, m) {
            self.toggle_camera_device();
        } else if inside(CAM_MIRROR, m) {
            self.start_mirror();
        } else if inside(MIC_MUTE, m) {
            self.toggle_mic();
        } else if let Some(i) = (0..3).find(|i| inside(priv_toggle(*i), m)) {
            match i {
                0 => {
                    self.privacy_alerts = !self.privacy_alerts;
                    extra::save_flag("privacy-alerts", self.privacy_alerts);
                }
                1 => {
                    self.privacy_redact = !self.privacy_redact;
                    extra::save_flag("privacy-redact", self.privacy_redact);
                }
                _ => {
                    self.privacy_capture = !self.privacy_capture;
                    extra::save_flag("privacy-capture", self.privacy_capture);
                    self.apply_capture();
                }
            }
        }
    }

    /// Mute state, the end of the mirror, the result of a device switch, and an alert for each app that
    /// just started using the camera or microphone.
    pub(super) unsafe fn update_privacy(&mut self) {
        let now = Instant::now();
        if (self.mic.is_none() && self.mic_checked.elapsed() > Duration::from_secs(3)) || self.mic_checked.elapsed() > Duration::from_secs(20) {
            self.mic_checked = now;
            self.mic = privacy::default_mic();
        }
        self.mic_muted = self.mic.as_ref().and_then(|m| m.GetMute().ok()).is_some_and(|b| b.as_bool());
        if self.mirror.is_some() && (!self.open || self.page != ContentPage::Privacy || self.settings_open || self.editor.is_some()) {
            self.close_mirror();
        }
        let en = self.english;
        let outcome = self.device_outcome.lock().unwrap().take();
        if let Some(outcome) = outcome {
            self.device_busy = false;
            let off = self.privacy.lock().unwrap().devices.hard_off();
            let text = match outcome {
                privacy::DeviceOutcome::Done if off => if en { "Camera turned off at device level" } else { "Caméra désactivée (appareil)" },
                privacy::DeviceOutcome::Done => if en { "Camera turned back on" } else { "Caméra réactivée" },
                privacy::DeviceOutcome::Cancelled => if en { "Cancelled" } else { "Annulé" },
                privacy::DeviceOutcome::NoCamera => if en { "No camera found" } else { "Aucune caméra trouvée" },
                privacy::DeviceOutcome::Failed => if en { "Windows refused the change" } else { "Windows a refusé le changement" },
            };
            self.privacy_note(text.to_owned());
        }
        let status = self.privacy_now();
        if !self.in_call() {
            self.revealed = false;
        }
        let fresh: Vec<privacy::Use> = status
            .uses
            .iter()
            .filter(|u| u.active() && !u.own && !self.privacy_seen.uses.iter().any(|p| p.kind == u.kind && p.key == u.key && p.active()))
            .cloned()
            .collect();
        if let (true, Some(first)) = (self.privacy_alerts && now >= self.alerts_from, fresh.first()) {
            let app = first.app.clone();
            let uses = |kind: privacy::Kind| status.users(kind).iter().any(|u| u.app == app);
            let what = match (uses(privacy::Kind::Camera), uses(privacy::Kind::Mic), en) {
                (true, true, true) => "camera and microphone on",
                (true, true, false) => "caméra et micro activés",
                (true, false, true) => "camera on",
                (true, false, false) => "caméra activée",
                (false, _, true) => "microphone on",
                (false, _, false) => "micro activé",
            };
            let text = format!("{app} · {what}");
            if self.open {
                self.show_toast(text, vec![(if en { "See" } else { "Voir" }.to_owned(), ToastAction::OpenPrivacy)], 5);
            } else {
                self.note = text;
                self.note_hint.clear();
                self.done = true;
                self.peek = Some(now + Duration::from_secs(4));
            }
        }
        self.privacy_seen = status;
    }
}
