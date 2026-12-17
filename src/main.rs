#![windows_subsystem = "windows"]
//! Îlot : une Dynamic Island légère pour Windows.
mod extra;
mod media;
mod render;
mod sys;

use media::{Cmd, Shared, Track};
use render::{rgba, Rect, Renderer};
use std::cell::RefCell;
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::Debug::MessageBeep;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const WIN_W: f32 = 760.0;
const WIN_H: f32 = 280.0;
const CX: f32 = WIN_W / 2.0;
const NOTCH: (f32, f32) = (180.0, 8.0);
const PEEK: (f32, f32) = (340.0, 44.0);
const OPEN: (f32, f32) = (640.0, 270.0);
const OX: f32 = (WIN_W - OPEN.0) / 2.0;
const ACCENT: u32 = 0x8b7cff;
const TICK: usize = 1;
const T_OPEN: usize = 2;
const T_CLOSE: usize = 3;
const PREV: Rect = (CX - 66.0, 112.0, 36.0, 36.0);
const PLAY: Rect = (CX - 20.0, 110.0, 40.0, 40.0);
const NEXT: Rect = (CX + 30.0, 112.0, 36.0, 36.0);
const CHIPS: [(Rect, u64); 3] = [((OX + 20.0, 166.0, 50.0, 26.0), 5), ((OX + 76.0, 166.0, 50.0, 26.0), 15), ((OX + 132.0, 166.0, 50.0, 26.0), 25)];
const STOP: Rect = (CX - 36.0, 166.0, 72.0, 26.0);
const TITLE_BOX: Rect = (OX + 98.0, 24.0, 360.0, 24.0);
const SETTINGS_BUTTON: Rect = (OX + OPEN.0 - 40.0, 18.0, 24.0, 24.0);
const LANG_FR: Rect = (OX + 20.0, 108.0, 112.0, 34.0);
const LANG_EN: Rect = (OX + 144.0, 108.0, 112.0, 34.0);
const THEME_DARK: Rect = (OX + 20.0, 180.0, 128.0, 36.0);
const THEME_LIGHT: Rect = (OX + 160.0, 180.0, 128.0, 36.0);
const THEME_MIDNIGHT: Rect = (OX + 300.0, 180.0, 148.0, 36.0);
const SETTINGS_DONE: Rect = (OX + OPEN.0 - 112.0, 222.0, 92.0, 30.0);

#[derive(Clone, Copy)]
struct Palette {
    background: u32,
    foreground: u32,
    accent: u32,
}

fn palette(theme: u8) -> Palette {
    match theme {
        1 => Palette { background: 0xf5f5f7, foreground: 0x1c1c1e, accent: 0x007aff },
        2 => Palette { background: 0x101624, foreground: 0xf2f5ff, accent: 0x64d2ff },
        _ => Palette { background: 0x080809, foreground: 0xffffff, accent: ACCENT },
    }
}

/// Ressort amorti, intégré par pas de 2 ms : même mouvement à 60 comme à 240 Hz.
struct Spring {
    x: f32,
    v: f32,
    target: f32,
}

impl Spring {
    fn new(x: f32) -> Self {
        Self { x, v: 0.0, target: x }
    }
    fn step(&mut self, dt: f32, k: f32, c: f32) {
        let n = (dt / 0.002).ceil().max(1.0);
        let h = dt / n;
        for _ in 0..n as u32 {
            self.v += ((self.target - self.x) * k - self.v * c) * h;
            self.x += self.v * h;
        }
        if (self.target - self.x).abs() < 0.05 && self.v.abs() < 1.0 {
            (self.x, self.v) = (self.target, 0.0);
        }
    }
    fn settled(&self) -> bool {
        self.x == self.target && self.v == 0.0
    }
}

struct App {
    r: Renderer,
    scale: f32,
    w: Spring,
    h: Spring,
    spring: (f32, f32),
    open: bool,
    tracking: bool,
    mouse: (f32, f32),
    peek: Option<Instant>,
    done: bool,
    note: String,
    dynamic: bool,
    quiet: bool,
    screen: String,
    settings_open: bool,
    english: bool,
    theme: u8,
    pinned: bool,
    source: Option<String>,
    dropped: bool,
    job: extra::Job,
    /// Le contenu d'aperçu reste visible pendant sa fermeture, mais pas après le grand panneau.
    peeking: bool,
    visible: bool,
    hidden_by_user: bool,
    media: Shared,
    tx: Sender<Cmd>,
    track: Option<Track>,
    title_width: f32,
    cover: Option<(u64, ID2D1Bitmap, u32)>,
    stats: sys::Stats,
    timer: Option<(Instant, u64)>,
    last_frame: Instant,
    phase: f32,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn mmss(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

fn inside((x, y, w, h): Rect, (px, py): (f32, f32)) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

fn conv(i: usize) -> Rect {
    (OX + 20.0 + i as f32 * 66.0, 218.0, 60.0, 24.0)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl App {
    fn playing(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.playing)
    }

    fn marquee_offset(&self) -> f32 {
        let overflow = (self.title_width - TITLE_BOX.2).max(0.0);
        if overflow < 1.0 {
            return 0.0;
        }
        let speed = 28.0;
        let pause = 0.9;
        let travel = overflow / speed;
        let t = self.phase % (2.0 * (pause + travel));
        if t < pause {
            0.0
        } else if t < pause + travel {
            -speed * (t - pause)
        } else if t < 2.0 * pause + travel {
            -overflow
        } else {
            -overflow + speed * (t - 2.0 * pause - travel)
        }
    }

    fn retarget(&mut self) {
        let (w, h) = if self.open { OPEN } else if self.peek.is_some() { PEEK } else { NOTCH };
        if h != self.h.target {
            if h > NOTCH.1 {
                self.peeking = h == PEEK.1;
            }
            // Rebond à l'ouverture, fermeture nette sans rebond.
            self.spring = if h > self.h.target { (230.0, 23.0) } else { (330.0, 36.0) };
            if self.h.settled() {
                self.last_frame = Instant::now();
            }
            (self.w.target, self.h.target) = (w, h);
        }
    }

    fn animating(&self) -> bool {
        let scrolling_title = self.open && !self.settings_open && self.title_width > TITLE_BOX.2;
        self.visible && (!self.w.settled() || !self.h.settled() || scrolling_title || (self.playing() && (self.open || self.peek.is_some())))
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        self.stats.refresh();
        let before = self.track.as_ref().map(|t| (t.title.clone(), t.playing));
        let before_title = self.track.as_ref().map(|t| t.title.clone());
        self.track = self.media.lock().unwrap().clone();
        if before_title.as_deref() != self.track.as_ref().map(|t| t.title.as_str()) {
            self.title_width = self.track.as_ref().map_or(0.0, |t| self.r.text_width(&t.title, &self.r.body));
        }
        let now = Instant::now();
        // Aperçu bref quand un morceau démarre ou change.
        if self.playing() && before != self.track.as_ref().map(|t| (t.title.clone(), t.playing)) {
            if !self.quiet {
                self.peek = Some(now + Duration::from_millis(3200));
            }
            self.done = false;
        }
        match &self.track {
            Some(t) if !t.cover.is_empty() => {
                if self.cover.as_ref().map(|c| c.0) != Some(t.cover_id) {
                    self.cover = self.r.decode(&t.cover).ok().map(|(b, a)| (t.cover_id, b, a));
                }
            }
            _ => self.cover = None,
        }
        if self.peek.is_some_and(|e| now >= e) {
            self.peek = None;
        }
        if self.timer.is_some_and(|(e, _)| now >= e) {
            self.timer = None;
            self.done = true;
            self.note = if self.english { "Timer finished" } else { "Minuteur terminé" }.into();
            if !self.quiet {
                self.peek = Some(now + Duration::from_secs(6));
                let _ = MessageBeep(MB_ICONASTERISK);
            }
        }
        let message = self.job.lock().unwrap().1.take();
        if let Some(m) = message {
            self.note = m;
            self.done = true;
            if !self.quiet {
                self.peek = Some(now + Duration::from_secs(5));
            }
        }
        let busy = self.dynamic
            && (extra::fullscreen()
                || SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE));
        let show = !busy && !self.hidden_by_user;
        if show != self.visible {
            self.visible = show;
            let _ = ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if show {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.retarget();
        self.draw(hwnd);
    }

    unsafe fn frame(&mut self, hwnd: HWND) {
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.05);
        self.last_frame = Instant::now();
        self.phase += dt;
        let (k, c) = self.spring;
        self.w.step(dt, k, c);
        self.h.step(dt, k, c);
        self.draw(hwnd);
    }

    unsafe fn art(&self, r: Rect, radius: f32) {
        match &self.cover {
            Some((_, b, _)) => self.r.image(b, r, radius),
            None => self.r.round(r, radius, rgba(palette(self.theme).foreground, 0.1)),
        }
    }

    unsafe fn setting_button(&self, b: Rect, label: &str, selected: bool, colors: Palette) {
        let hovered = inside(b, self.mouse);
        let fill = if selected { rgba(colors.accent, 1.0) } else { rgba(colors.foreground, if hovered { 0.14 } else { 0.07 }) };
        let text = if selected { rgba(0xffffff, 1.0) } else { rgba(colors.foreground, 1.0) };
        self.r.round(b, b.3 / 2.0, fill);
        self.r.text(label, &self.r.small, b, text, 1);
    }

    unsafe fn settings_icon(&self, b: Rect, colors: Palette) {
        if inside(b, self.mouse) {
            self.r.round(b, 14.0, rgba(colors.foreground, 0.1));
        }
        for (i, knob) in [10.0, 16.0, 12.0].into_iter().enumerate() {
            let y = b.1 + 7.0 + i as f32 * 6.0;
            self.r.round((b.0 + 5.0, y, 18.0, 2.0), 1.0, rgba(colors.foreground, 0.65));
            self.r.round((b.0 + knob, y - 2.0, 6.0, 6.0), 3.0, rgba(colors.accent, 1.0));
        }
    }

    unsafe fn draw_settings(&self, colors: Palette) {
        let r = &self.r;
        let fg = rgba(colors.foreground, 1.0);
        let dim = rgba(colors.foreground, 0.56);
        r.text(if self.english { "Settings" } else { "Réglages" }, &r.big, (OX + 20.0, 19.0, 300.0, 38.0), fg, 0);
        r.text(
            if self.english { "A calmer, more personal Îlot." } else { "Un Îlot plus personnel, tout simplement." },
            &r.small,
            (OX + 20.0, 53.0, 420.0, 20.0),
            dim,
            0,
        );
        r.round((OX + 20.0, 82.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.1));
        r.text(if self.english { "Language" } else { "Langue" }, &r.body, (OX + 20.0, 83.0, 220.0, 20.0), fg, 0);
        self.setting_button(LANG_FR, "Français", !self.english, colors);
        self.setting_button(LANG_EN, "English", self.english, colors);
        r.round((OX + 20.0, 153.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.1));
        r.text(if self.english { "Appearance" } else { "Apparence" }, &r.body, (OX + 20.0, 154.0, 240.0, 20.0), fg, 0);
        self.setting_button(THEME_DARK, if self.english { "Dark" } else { "Sombre" }, self.theme == 0, colors);
        self.setting_button(THEME_LIGHT, if self.english { "Light" } else { "Clair" }, self.theme == 1, colors);
        self.setting_button(THEME_MIDNIGHT, if self.english { "Midnight" } else { "Nuit bleue" }, self.theme == 2, colors);
        r.text(
            if self.english { "Changes are saved automatically." } else { "Les changements sont enregistrés automatiquement." },
            &r.small,
            (OX + 20.0, 226.0, 410.0, 20.0),
            dim,
            0,
        );
        self.setting_button(SETTINGS_DONE, if self.english { "Done" } else { "Terminé" }, true, colors);
    }

    unsafe fn equalizer(&self, x: f32, cy: f32, color: u32) {
        for i in 0..5 {
            let f = i as f32;
            let a = (self.phase * (5.3 + f * 1.1) + f * 2.1).sin() * (self.phase * 2.3 + f).cos();
            let h = if self.playing() { 4.0 + 13.0 * a.abs() } else { 3.0 };
            self.r.round((x + f * 4.5, cy - h / 2.0, 2.6, h), 1.3, rgba(color, 1.0));
        }
    }

    unsafe fn icons(&self) {
        let r = &self.r;
        let colors = palette(self.theme);
        let (white, black) = (rgba(colors.foreground, 1.0), rgba(colors.background, 1.0));
        for (b, dir) in [(PREV, -1.0f32), (NEXT, 1.0)] {
            if inside(b, self.mouse) {
                r.round(b, 18.0, rgba(colors.foreground, 0.12));
            }
            let (x, y) = (b.0 + 18.0, b.1 + 18.0);
            r.triangle((x - 7.0 * dir, y - 7.0), (x + 4.0 * dir, y), (x - 7.0 * dir, y + 7.0), white);
            r.round((x + 5.0 * dir - 1.5, y - 7.0, 3.0, 14.0), 1.5, white);
        }
        let grow = if inside(PLAY, self.mouse) { 1.5 } else { 0.0 };
        r.round((PLAY.0 - grow, PLAY.1 - grow, PLAY.2 + grow * 2.0, PLAY.3 + grow * 2.0), 22.0, white);
        let (x, y) = (PLAY.0 + 20.0, PLAY.1 + 20.0);
        if self.playing() {
            r.round((x - 6.0, y - 7.0, 4.0, 14.0), 1.5, black);
            r.round((x + 2.0, y - 7.0, 4.0, 14.0), 1.5, black);
        } else {
            r.triangle((x - 4.0, y - 8.0), (x + 8.0, y), (x - 4.0, y + 8.0), black);
        }
    }

    unsafe fn draw(&self, hwnd: HWND) {
        let (w, h) = (self.w.x.max(NOTCH.0 * 0.8), self.h.x.max(2.0));
        let r = &self.r;
        let colors = palette(self.theme);
        let white = rgba(colors.foreground, 1.0);
        let dim = rgba(colors.foreground, 0.56);
        let accent = if self.theme == 0 { self.cover.as_ref().map_or(colors.accent, |c| c.2) } else { colors.accent };
        let openness = ((h - PEEK.1) / (OPEN.1 - PEEK.1)).clamp(0.0, 1.0);
        let left = self.timer.map(|(e, total)| (e.saturating_duration_since(Instant::now()).as_secs() + 1, total));
        let progress_width = OPEN.0 - 124.0;
        let progress_x = OX + 62.0;

        r.rt.BeginDraw();
        r.rt.Clear(Some(&rgba(0, 0.0)));
        r.alpha.set(1.0);
        for i in 1..=6 {
            let s = i as f32 * 2.5;
            r.notch(CX, w + s, h + s, rgba(0, 0.07 * openness));
        }
        r.notch(CX, w, h, rgba(colors.background, 1.0));
        r.clip((CX - w / 2.0, 0.0, w, h));

        // Encoche au repos : un simple trait de couleur (musique ou minuteur).
        r.alpha.set(smooth(1.0 - (h - NOTCH.1) / 10.0));
        if let Some((s, total)) = left {
            let lw = 120.0 * (s as f32 / total as f32).min(1.0);
            r.round((CX - lw / 2.0, 3.0, lw, 2.5), 1.25, rgba(accent, 1.0));
        } else if self.playing() {
            r.round((CX - 18.0, 3.0, 36.0, 2.5), 1.25, rgba(accent, 0.9));
        }

        // Aperçu.
        r.alpha.set(if self.peeking { smooth((h - 18.0) / 24.0) } else { 0.0 });
        let x = CX - PEEK.0 / 2.0;
        let y = (h - PEEK.1) / 2.0;
        if self.done {
            r.text(&self.note, &r.body, (x, y, PEEK.0, PEEK.1), white, 1);
        } else if let Some(t) = &self.track {
            self.art((x + 16.0, y + 8.0, 28.0, 28.0), 8.0);
            r.text(&t.title, &r.small, (x + 54.0, y, 232.0, PEEK.1), white, 1);
            self.equalizer(x + PEEK.0 - 40.0, y + 22.0, accent);
        }

        // Panneau ouvert : fondu et léger glissement.
        let a = smooth(openness * 1.5 - 0.45);
        if a > 0.0 {
            r.alpha.set(a);
            let shift = windows::Foundation::Numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: (a - 1.0) * 10.0 };
            r.rt.SetTransform(&shift);
            if self.settings_open {
                self.draw_settings(colors);
            } else {
                let (time, date) = sys::clock(self.english);
                self.art((OX + 20.0, 16.0, 64.0, 64.0), 14.0);
                let (title, artist) = self.track.as_ref().map_or_else(
                    || if self.english { ("Nothing playing", "Start playing some music") } else { ("Aucune lecture", "Lance un morceau") },
                    |t| (t.title.as_str(), t.artist.as_str()),
                );
                r.scrolling_text(title, &r.body, TITLE_BOX, white, self.marquee_offset(), self.title_width);
                r.text(artist, &r.small, (TITLE_BOX.0, 48.0, TITLE_BOX.2, 20.0), dim, 0);
                r.text(&time, &r.big, (OX + OPEN.0 - 150.0, 18.0, 100.0, 36.0), white, 2);
                r.text(&date, &r.small, (OX + OPEN.0 - 180.0, 54.0, 130.0, 18.0), dim, 2);
                self.settings_icon(SETTINGS_BUTTON, colors);

                let (pos, dur) = self.track.as_ref().map_or((0.0, 0.0), |t| (t.position.min(t.duration), t.duration));
                r.text(&mmss(pos as u64), &r.small, (OX + 20.0, 90.0, 40.0, 16.0), dim, 0);
                r.text(&mmss(dur as u64), &r.small, (OX + OPEN.0 - 60.0, 90.0, 40.0, 16.0), dim, 2);
                r.round((progress_x, 96.0, progress_width, 5.0), 2.5, rgba(colors.foreground, 0.14));
                if dur > 0.0 {
                    r.round((progress_x, 96.0, progress_width * pos / dur, 5.0), 2.5, rgba(accent, 1.0));
                }
                self.icons();
                self.equalizer(OX + OPEN.0 - 48.0, 130.0, accent);
                r.round((OX + 20.0, 157.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.09));
                for (b, min) in CHIPS {
                    r.round(b, 13.0, rgba(colors.foreground, if inside(b, self.mouse) { 0.16 } else { 0.08 }));
                    r.text(&format!("{min} min"), &r.small, b, white, 1);
                }
                if let Some((s, _)) = left {
                    r.round(STOP, 13.0, rgba(accent, 0.3));
                    r.text(&format!("{}  ✕", mmss(s)), &r.small, STOP, white, 1);
                }
                let mut info = format!("CPU {:.0}%  RAM {:.0}%", self.stats.cpu * 100.0, self.stats.ram * 100.0);
                if let Some(b) = self.stats.battery {
                    info = format!("CPU {:.0}  RAM {:.0}  BAT {b}", self.stats.cpu * 100.0, self.stats.ram * 100.0);
                }
                r.text(&info, &r.small, (OX + OPEN.0 - 178.0, 166.0, 158.0, 26.0), dim, 2);
                r.round((OX + 20.0, 196.0, OPEN.0 - 40.0, 1.0), 0.5, rgba(colors.foreground, 0.09));
                match &self.source {
                    Some(s) => {
                        let name = s.rsplit('\\').next().unwrap_or(s);
                        let prefix = if self.english { "Convert: " } else { "Convertir : " };
                        r.text(&format!("{prefix}{name}"), &r.small, (OX + 20.0, 199.0, OPEN.0 - 40.0, 18.0), dim, 0);
                        for (i, f) in extra::formats(s).iter().enumerate() {
                            let b = conv(i);
                            r.round(b, 12.0, rgba(accent, if inside(b, self.mouse) { 0.55 } else { 0.25 }));
                            r.text(&f.to_uppercase(), &r.small, b, white, 1);
                        }
                    }
                    None => r.text(
                        if self.english { "Drop a file on the island or copy a YouTube link" } else { "Glisse un fichier sur l’encoche, ou copie un lien YouTube" },
                        &r.small,
                        (OX + 20.0, 208.0, OPEN.0 - 40.0, 30.0),
                        dim,
                        1,
                    ),
                }
                if self.job.lock().unwrap().0 {
                    r.text(if self.english { "Converting…" } else { "Conversion…" }, &r.small, (OX + OPEN.0 - 130.0, 218.0, 110.0, 24.0), white, 2);
                    r.text(if self.english { "Conversion in progress…" } else { "Conversion en cours…" }, &r.small, (OX + 20.0, 244.0, OPEN.0 - 40.0, 18.0), dim, 0);
                } else if self.done {
                    r.text(&self.note, &r.small, (OX + 20.0, 244.0, OPEN.0 - 40.0, 18.0), white, 0);
                }
            }
            r.rt.SetTransform(&windows::Foundation::Numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 });
        }
        r.rt.PopAxisAlignedClip();
        if r.rt.EndDraw(None, None).is_ok() {
            r.present(hwnd);
        }
    }

    fn click(&mut self) {
        if !self.open {
            self.open = true;
            return;
        }
        if self.settings_open {
            if inside(SETTINGS_DONE, self.mouse) {
                self.settings_open = false;
            } else if inside(LANG_FR, self.mouse) {
                self.english = false;
                extra::save_english(false);
            } else if inside(LANG_EN, self.mouse) {
                self.english = true;
                extra::save_english(true);
            } else if inside(THEME_DARK, self.mouse) {
                self.theme = 0;
                extra::save_theme(self.theme);
            } else if inside(THEME_LIGHT, self.mouse) {
                self.theme = 1;
                extra::save_theme(self.theme);
            } else if inside(THEME_MIDNIGHT, self.mouse) {
                self.theme = 2;
                extra::save_theme(self.theme);
            }
            return;
        }
        if inside(SETTINGS_BUTTON, self.mouse) {
            self.settings_open = true;
            return;
        }
        for (b, cmd) in [(PREV, Cmd::Prev), (PLAY, Cmd::Toggle), (NEXT, Cmd::Next)] {
            if inside(b, self.mouse) {
                let _ = self.tx.send(cmd);
            }
        }
        for (b, min) in CHIPS {
            if inside(b, self.mouse) {
                self.timer = Some((Instant::now() + Duration::from_secs(min * 60), min * 60));
            }
        }
        let progress_width = OPEN.0 - 124.0;
        if inside((OX + 62.0, 90.0, progress_width, 16.0), self.mouse) {
            let _ = self.tx.send(Cmd::Seek((self.mouse.0 - OX - 62.0) / progress_width));
        }
        if let Some(s) = self.source.clone() {
            for (i, f) in extra::formats(&s).iter().enumerate() {
                if inside(conv(i), self.mouse) {
                    extra::convert(s.clone(), f, self.job.clone(), self.english);
                    self.dropped = false;
                }
            }
        }
        if inside(STOP, self.mouse) {
            self.timer = None;
        }
    }
}

fn with_app(f: impl FnOnce(&mut App)) {
    // try_borrow : certains appels Win32 renvoient des messages pendant qu'on dessine.
    APP.with(|a| {
        if let Ok(mut g) = a.try_borrow_mut() {
            if let Some(app) = g.as_mut() {
                f(app)
            }
        }
    });
}

unsafe fn press(key: VIRTUAL_KEY) {
    keybd_event(key.0 as u8, 0, Default::default(), 0);
    keybd_event(key.0 as u8, 0, KEYEVENTF_KEYUP, 0);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => with_app(|a| {
            if wp.0 == TICK {
                return a.tick(hwnd);
            }
            let _ = KillTimer(hwnd, wp.0);
            a.open = wp.0 == T_OPEN || a.pinned;
            if !a.open {
                a.settings_open = false;
            }
            a.dropped &= a.open;
            if wp.0 == T_OPEN && !a.dropped {
                a.source = extra::clipboard_link();
            }
            if a.open {
                a.peek = None;
                a.stats.refresh();
            }
            a.retarget();
        }),
        WM_MOUSEMOVE => with_app(|a| {
            a.mouse = ((lp.0 & 0xffff) as i16 as f32 / a.scale, ((lp.0 >> 16) & 0xffff) as i16 as f32 / a.scale);
            if !a.tracking {
                a.tracking = true;
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let _ = KillTimer(hwnd, T_CLOSE);
                if !a.open {
                    // Court délai : on ne s'ouvre pas quand la souris ne fait que passer.
                    SetTimer(hwnd, T_OPEN, 70, None);
                }
            }
            if a.open && !a.animating() {
                a.draw(hwnd);
            }
        }),
        WM_MOUSELEAVE => with_app(|a| {
            a.tracking = false;
            a.mouse = (-1.0, -1.0);
            let _ = KillTimer(hwnd, T_OPEN);
            SetTimer(hwnd, T_CLOSE, 280, None);
        }),
        WM_LBUTTONUP => with_app(|a| {
            a.click();
            a.retarget();
            a.draw(hwnd);
        }),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_HOTKEY => with_app(|a| {
            a.hidden_by_user = !a.hidden_by_user;
            a.tick(hwnd);
        }),
        WM_MOUSEWHEEL => {
            let key = if (wp.0 >> 16) as i16 > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN };
            press(key);
        }
        WM_MBUTTONUP => press(VK_VOLUME_MUTE),
        WM_DROPFILES => {
            let drop = HDROP(wp.0 as *mut _);
            let mut buf = [0u16; 1024];
            let n = DragQueryFileW(drop, 0, Some(&mut buf)) as usize;
            DragFinish(drop);
            with_app(|a| {
                a.source = Some(String::from_utf16_lossy(&buf[..n]));
                (a.dropped, a.open, a.peek) = (true, true, None);
                a.retarget();
                SetTimer(hwnd, T_CLOSE, 8000, None);
            });
        }
        // Menu : clic droit sur l'îlot ou clic sur l'icône près de l'horloge.
        WM_RBUTTONUP | WM_APP => {
            if msg == WM_APP && lp.0 as u32 != WM_RBUTTONUP && lp.0 as u32 != WM_LBUTTONUP {
                return LRESULT(0);
            }
            let mut checks = [false; 4];
            let mut current_screen = String::new();
            let mut english = false;
            with_app(|a| {
                checks = [a.dynamic, a.pinned, false, a.quiet];
                current_screen = a.screen.clone();
                english = a.english;
            });
            checks[2] = extra::autostart();
            let monitors = extra::displays();
            match extra::menu(hwnd, checks, &monitors, &current_screen, english) {
                1 => with_app(|a| {
                    a.dynamic = !a.dynamic;
                    extra::save_dynamic(a.dynamic);
                    a.tick(hwnd);
                }),
                2 => with_app(|a| {
                    a.pinned = !a.pinned;
                    a.open = a.pinned;
                    a.retarget();
                }),
                3 => extra::set_autostart(!checks[2]),
                4 => with_app(|a| {
                    a.quiet = !a.quiet;
                    extra::save_quiet(a.quiet);
                    if a.quiet && !a.open {
                        a.peek = None;
                    }
                    a.retarget();
                    a.draw(hwnd);
                }),
                7 => {
                    if let Err(e) = extra::check_updates(english) {
                        with_app(|a| {
                            a.note = if a.english { format!("Updates unavailable: {e}") } else { format!("Mises à jour indisponibles : {e}") };
                            a.done = true;
                            if !a.quiet {
                                a.peek = Some(Instant::now() + Duration::from_secs(5));
                            }
                            a.retarget();
                        });
                    }
                }
                8 => with_app(|a| {
                    a.hidden_by_user = !a.hidden_by_user;
                    a.tick(hwnd);
                }),
                9 => {
                    let _ = DestroyWindow(hwnd);
                }
                10 => with_app(|a| {
                    a.open = true;
                    a.settings_open = true;
                    a.peek = None;
                    a.hidden_by_user = false;
                    a.retarget();
                    a.draw(hwnd);
                }),
                id if id >= 100 && (id - 100) < monitors.len() as i32 => {
                    let display = &monitors[(id - 100) as usize];
                    with_app(|a| {
                        a.screen = display.device.clone();
                        extra::save_screen(&a.screen);
                        let width = (WIN_W * a.scale) as i32;
                        let x = display.left + (display.width - width) / 2;
                        let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, display.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                    });
                }
                _ => {}
            }
        }
        WM_DESTROY => {
            extra::remove_tray(hwnd);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn main() -> Result<()> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("IlotWindow");
        // La nouvelle instance remplace l'ancienne.
        if let Ok(old) = FindWindowW(class, None) {
            let _ = PostMessageW(old, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW)?, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let dpi = GetDpiForSystem() as f32;
        let scale = dpi / 96.0;
        let (pw, ph) = ((WIN_W * scale) as i32, (WIN_H * scale) as i32);
        let monitors = extra::displays();
        let saved_screen = extra::load_screen();
        let selected = monitors
            .iter()
            .find(|m| m.device == saved_screen)
            .or_else(|| monitors.iter().find(|m| m.primary))
            .or_else(|| monitors.first());
        let screen = selected.map_or_else(String::new, |m| m.device.clone());
        if !screen.is_empty() {
            extra::save_screen(&screen);
        }
        let (x, y) = selected.map_or(((GetSystemMetrics(SM_CXSCREEN) - pw) / 2, 0), |m| (m.left + (m.width - pw) / 2, m.top));
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class, w!("Ilot"), WS_POPUP, x, y, pw, ph, None, None, instance, None,
        )?;

        let shared: Shared = Default::default();
        let (tx, rx) = channel();
        let s = shared.clone();
        std::thread::spawn(move || media::run(s, rx));

        let app = App {
            r: Renderer::new(pw, ph, dpi)?,
            scale,
            w: Spring::new(NOTCH.0),
            h: Spring::new(NOTCH.1),
            spring: (230.0, 23.0),
            open: false,
            tracking: false,
            mouse: (-1.0, -1.0),
            peek: None,
            done: false,
            note: String::new(),
            dynamic: extra::load_dynamic(),
            quiet: extra::load_quiet(),
            screen,
            settings_open: false,
            english: extra::load_english(),
            theme: extra::load_theme(),
            pinned: false,
            source: None,
            dropped: false,
            job: Default::default(),
            peeking: false,
            visible: true,
            hidden_by_user: false,
            media: shared,
            tx,
            track: None,
            title_width: 0.0,
            cover: None,
            stats: Default::default(),
            timer: None,
            last_frame: Instant::now(),
            phase: 0.0,
        };
        APP.with(|a| *a.borrow_mut() = Some(app));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        DragAcceptFiles(hwnd, true);
        extra::add_tray(hwnd);
        let _ = RegisterHotKey(hwnd, 1, MOD_CONTROL | MOD_ALT, b'I' as u32);
        SetTimer(hwnd, TICK, 500, None);
        with_app(|a| a.tick(hwnd));

        // Pendant une animation : une image par rafraîchissement de l'écran. Sinon : sommeil.
        let mut msg = MSG::default();
        loop {
            let mut animating = false;
            with_app(|a| animating = a.animating());
            if animating {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        return Ok(());
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let start = Instant::now();
                with_app(|a| a.frame(hwnd));
                if DwmFlush().is_err() || start.elapsed() < Duration::from_millis(2) {
                    std::thread::sleep(Duration::from_millis(4));
                }
            } else {
                if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}
