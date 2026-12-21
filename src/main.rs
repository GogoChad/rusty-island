#![windows_subsystem = "windows"]
//! Rusty Island : une Dynamic Island légère pour Windows.
mod extra;
mod lyrics;
mod media;
mod privacy;
mod log;
mod watch;
mod light;
mod calendar;
mod menu;
mod shelf;
mod hotkeys;
mod zones;
mod update;
mod diag;
mod more;
mod ui;
mod home;
mod settings;
mod privacy_page;
mod pages;
mod editor;
mod toast;
mod tray;
mod render;
mod sys;

use media::{Cmd, Shared, Track};
use render::{rgba, Rect, Renderer};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, atomic::{AtomicU32, AtomicU64, Ordering}};
use std::time::{Duration, Instant};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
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
const WM_SHELF_DRAG: u32 = WM_APP + 9;
const WIN_H: f32 = 280.0;
const CX: f32 = WIN_W / 2.0;
const NOTCH: (f32, f32) = (280.0, 44.0);
const PEEK: (f32, f32) = (352.0, 56.0);
const OPEN: (f32, f32) = (640.0, 270.0);
const OX: f32 = (WIN_W - OPEN.0) / 2.0;
const ACCENT: u32 = 0x8b5cf6;
const BRAND_VIOLET: u32 = 0x8b5cf6;
const TICK: usize = 1;
const T_OPEN: usize = 2;
const T_CLOSE: usize = 3;
static TASKBAR_MSG: AtomicU32 = AtomicU32::new(0);

// ── Layout ────────────────────────────────────────────────────────────────────
// Every interactive rectangle lives here, so drawing and hit-testing always agree
// and nothing on a page can overlap something else.

/// Close button shared by every page, and the right edge available to header actions.
const PAGE_BACK: Rect = (OX + OPEN.0 - 48.0, 18.0, 28.0, 28.0);
const HDR_R: f32 = OX + OPEN.0 - 56.0;

// Home
const ART: Rect = (OX + 20.0, 16.0, 64.0, 64.0);
const TITLE_BOX: Rect = (OX + 98.0, 22.0, 360.0, 24.0);
const LYRIC_BOX: Rect = (OX + 98.0, 47.0, 360.0, 22.0);
const PROGRESS: Rect = (OX + 62.0, 96.0, OPEN.0 - 124.0, 5.0);
const SEEK_HIT: Rect = (PROGRESS.0, 86.0, PROGRESS.2, 22.0);
const PREV: Rect = (CX - 70.0, 114.0, 36.0, 36.0);
const PLAY: Rect = (CX - 20.0, 112.0, 40.0, 40.0);
const NEXT: Rect = (CX + 34.0, 114.0, 36.0, 36.0);
const ROW_Y: f32 = 168.0;
const CHIPS: [(Rect, u64); 3] = [
    ((OX + 20.0, ROW_Y, 60.0, 26.0), 5),
    ((OX + 86.0, ROW_Y, 60.0, 26.0), 15),
    ((OX + 152.0, ROW_Y, 60.0, 26.0), 25),
];
/// Replaces the chips while a timer runs: remaining time + cancel.
const STOP: Rect = (OX + 20.0, ROW_Y, 126.0, 26.0);
const DOCK_Y: f32 = 212.0;
const DOCK_SIZE: f32 = 34.0;
const DOCK_GAP: f32 = 10.0;
const CONV_CLOSE: Rect = (OX + OPEN.0 - 48.0, 204.0, 28.0, 24.0);

// Music page: artwork on the left, everything else in one right-hand column.
const M_ART: Rect = (OX + 20.0, 72.0, 116.0, 116.0);
const M_X: f32 = OX + 156.0;
const M_W: f32 = OX + OPEN.0 - 20.0 - M_X;
const M_PROGRESS: Rect = (M_X + 46.0, 155.0, M_W - 92.0, 5.0);
const M_SEEK: Rect = (M_PROGRESS.0, 145.0, M_PROGRESS.2, 24.0);
const M_CX: f32 = M_X + M_W / 2.0;
const M_PREV: Rect = (M_CX - 70.0, 182.0, 36.0, 36.0);
const M_PLAY: Rect = (M_CX - 20.0, 180.0, 40.0, 40.0);
const M_NEXT: Rect = (M_CX + 34.0, 182.0, 36.0, 36.0);

// Settings
/// One option of a right-aligned segmented control.
const fn seg(y: f32, n: usize, i: usize, w: f32) -> Rect {
    (OX + OPEN.0 - 20.0 - w * n as f32 + w * i as f32, y, w, 28.0)
}
const SET_ROWS: [f32; 4] = [76.0, 120.0, 164.0, 208.0];
const LANGS: [Rect; 2] = [seg(SET_ROWS[0] + 1.0, 2, 0, 104.0), seg(SET_ROWS[0] + 1.0, 2, 1, 104.0)];
const THEMES: [Rect; 3] = [seg(SET_ROWS[1] + 1.0, 3, 0, 100.0), seg(SET_ROWS[1] + 1.0, 3, 1, 100.0), seg(SET_ROWS[1] + 1.0, 3, 2, 100.0)];
const SPEEDS: [Rect; 4] = [seg(SET_ROWS[2] + 1.0, 4, 0, 86.0), seg(SET_ROWS[2] + 1.0, 4, 1, 86.0), seg(SET_ROWS[2] + 1.0, 4, 2, 86.0), seg(SET_ROWS[2] + 1.0, 4, 3, 86.0)];
const DOWNLOAD_BUTTON: Rect = (OX + OPEN.0 - 20.0 - 112.0, SET_ROWS[3] + 1.0, 112.0, 28.0);
const DOWNLOAD_PATH: Rect = (OX + 200.0, SET_ROWS[3] + 1.0, DOWNLOAD_BUTTON.0 - 8.0 - OX - 200.0, 28.0);
const SETTINGS_DONE: Rect = (OX + OPEN.0 - 20.0 - 88.0, 18.0, 88.0, 28.0);
const SET_TABS: [Rect; 4] = [
    (SETTINGS_DONE.0 - 14.0 - 336.0, 18.0, 84.0, 28.0),
    (SETTINGS_DONE.0 - 14.0 - 252.0, 18.0, 84.0, 28.0),
    (SETTINGS_DONE.0 - 14.0 - 168.0, 18.0, 84.0, 28.0),
    (SETTINGS_DONE.0 - 14.0 - 84.0, 18.0, 84.0, 28.0),
];
/// Animations: reduced, relaxed, normal, snappy (stored as 3, 0, 1, 2).
const SPEED_ORDER: [u8; 4] = [3, 0, 1, 2];
// Comfort tab: five compact rows.
const B_ROWS: [f32; 5] = [72.0, 108.0, 144.0, 180.0, 216.0];
const REOPEN: [Rect; 2] = [seg(B_ROWS[0] + 1.0, 2, 0, 124.0), seg(B_ROWS[0] + 1.0, 2, 1, 124.0)];
const QUIET_HOURS: [Rect; 3] = [seg(B_ROWS[1] + 1.0, 3, 0, 112.0), seg(B_ROWS[1] + 1.0, 3, 1, 112.0), seg(B_ROWS[1] + 1.0, 3, 2, 112.0)];
const CALL_ROW: Rect = (OX + 20.0, B_ROWS[2], OPEN.0 - 40.0, 30.0);
const IGNORED_RESET: Rect = (OX + OPEN.0 - 20.0 - 96.0, B_ROWS[3] + 1.0, 96.0, 28.0);
const TOUR_BTN: Rect = (OX + OPEN.0 - 20.0 - 112.0, B_ROWS[4] + 1.0, 112.0, 28.0);
const IMPORT_BTN: Rect = (TOUR_BTN.0 - 8.0 - 104.0, B_ROWS[4] + 1.0, 104.0, 28.0);
const EXPORT_BTN: Rect = (IMPORT_BTN.0 - 8.0 - 104.0, B_ROWS[4] + 1.0, 104.0, 28.0);

// Inline editor (notes, reminders, weather city): drawn in place of the page.
const EDIT_FIELD: Rect = (OX + 20.0, 76.0, OPEN.0 - 40.0, 44.0);
const EDIT_SAVE: Rect = (OX + OPEN.0 - 20.0 - 112.0, 226.0, 112.0, 30.0);
const EDIT_CANCEL: Rect = (EDIT_SAVE.0 - 8.0 - 100.0, 226.0, 100.0, 30.0);
const fn edit_chip(i: usize) -> Rect {
    (OX + 20.0 + i as f32 * 128.0, 168.0, 120.0, 28.0)
}
/// Bottom "snackbar" for undo, snooze and confirmations.
const TOAST_Y: f32 = 226.0;
const TOAST_H: f32 = 32.0;
/// Modules: a 2 × 5 grid of toggles instead of ten 19 px rows.
const fn module_cell(i: usize) -> Rect {
    let w = (OPEN.0 - 48.0) / 2.0;
    (OX + 20.0 + (i % 2) as f32 * (w + 8.0), 72.0 + (i / 2) as f32 * 37.0, w, 33.0)
}
const WEATHER_CITY_BUTTON: Rect = {
    let c = module_cell(3);
    (c.0 + c.2 - 56.0 - 104.0, c.1 + 5.0, 104.0, 23.0)
};

// Lyrics header controls (right to left, ending before the close button).
const OFFSET_PLUS: Rect = (HDR_R - 28.0, 18.0, 28.0, 28.0);
const OFFSET_LABEL: Rect = (HDR_R - 84.0, 18.0, 52.0, 28.0);
const OFFSET_MINUS: Rect = (HDR_R - 116.0, 18.0, 28.0, 28.0);
const ROMAN_BTN: Rect = (HDR_R - 168.0, 18.0, 42.0, 28.0);
const LYR_CY: f32 = 168.0;
const LYR_STEP: f32 = 38.0;
const LYR_STEP_ROM: f32 = 58.0;
const LYR_AREA: Rect = (OX + 24.0, 66.0, OPEN.0 - 48.0, 194.0);

// Calendar
const MONTH_NEXT: Rect = (HDR_R - 28.0, 18.0, 28.0, 28.0);
const MONTH_PREV: Rect = (HDR_R - 62.0, 18.0, 28.0, 28.0);
const CAL_TODAY: Rect = (MONTH_PREV.0 - 8.0 - 84.0, 18.0, 84.0, 28.0);
const CAL_CELL_W: f32 = (OPEN.0 - 40.0 - 36.0) / 7.0;
const fn cal_cell(index: usize) -> Rect {
    (OX + 20.0 + (index % 7) as f32 * (CAL_CELL_W + 6.0), 72.0 + (index / 7) as f32 * 26.0, CAL_CELL_W, 22.0)
}
const ADD_REMINDER: Rect = (OX + OPEN.0 - 20.0 - 124.0, 232.0, 124.0, 26.0);
/// "Agenda…": the iCalendar link, left of "+ Reminder".
const AGENDA_LINK: Rect = (ADD_REMINDER.0 - 8.0 - 96.0, 232.0, 96.0, 26.0);

// Timer: ring on the left, controls stacked in a right-hand column.
const T_COL: f32 = OX + 264.0;
const fn tcell(i: usize, y: f32, h: f32) -> Rect {
    (T_COL + i as f32 * 120.0, y, 116.0, h)
}
const TIMER_MODES: [Rect; 3] = [tcell(0, 76.0, 28.0), tcell(1, 76.0, 28.0), tcell(2, 76.0, 28.0)];
const TIMER_CONTROLS: [Rect; 3] = [tcell(0, 122.0, 32.0), tcell(1, 122.0, 32.0), tcell(2, 122.0, 32.0)];
const TIMER_DND: [Rect; 3] = [tcell(0, 198.0, 28.0), tcell(1, 198.0, 28.0), tcell(2, 198.0, 28.0)];
const RING: (f32, f32, f32) = (OX + 132.0, 158.0, 54.0);

// Notes and clipboard share one scrollable list.
const LIST_ROWS: usize = 6;
const fn list_row(i: usize) -> Rect {
    (OX + 20.0, 72.0 + i as f32 * 31.0, OPEN.0 - 40.0, 27.0)
}
const LIST_AREA: Rect = (OX + 20.0, 72.0, OPEN.0 - 40.0, LIST_ROWS as f32 * 31.0);
const CLIPBOARD_CLEAR: Rect = (HDR_R - 96.0, 18.0, 96.0, 28.0);
const NOTES_NEW: Rect = (HDR_R - 96.0, 18.0, 96.0, 28.0);
const NOTES_EDIT: Rect = (NOTES_NEW.0 - 8.0 - 92.0, 18.0, 92.0, 28.0);
const NOTES_DELETE: Rect = (NOTES_EDIT.0 - 8.0 - 104.0, 18.0, 104.0, 28.0);

const WEATHER_CITY: Rect = (HDR_R - 150.0, 18.0, 150.0, 28.0);
const MUSIC_MUTE: Rect = (HDR_R - 150.0, 18.0, 150.0, 28.0);
const CHAT_BUTTONS: [Rect; 3] = [
    (OX + 20.0, 80.0, 188.0, 64.0),
    (OX + 226.0, 80.0, 188.0, 64.0),
    (OX + 432.0, 80.0, 188.0, 64.0),
];

// Privacy: a camera card and a microphone card, recent activity on the left, options on the right.
const PRIV_CARDS: [Rect; 2] = [(OX + 20.0, 66.0, 294.0, 92.0), (OX + 326.0, 66.0, 294.0, 92.0)];
const fn priv_button(card: usize, x: f32, w: f32) -> Rect {
    (PRIV_CARDS[card].0 + x, PRIV_CARDS[card].1 + 56.0, w, 26.0)
}
const CAM_SOFT: Rect = priv_button(0, 14.0, 84.0);
const CAM_HARD: Rect = priv_button(0, 104.0, 96.0);
const CAM_MIRROR: Rect = priv_button(0, 206.0, 74.0);
const MIC_MUTE: Rect = priv_button(1, 14.0, 84.0);
const PRIV_ROW_Y: f32 = 186.0;
const fn priv_toggle(i: usize) -> Rect {
    (OX + 392.0, PRIV_ROW_Y + i as f32 * 24.0, 228.0, 22.0)
}
const MIRROR_DONE: Rect = (HDR_R - 88.0, 18.0, 88.0, 28.0);
const MIRROR_VIEW: Rect = (CX - 166.0, 68.0, 332.0, 187.0);
const GREEN: u32 = 0x35d07f;
const RED: u32 = 0xff453a;

/// Segoe Fluent Icons / MDL2 code points.
mod glyph {
    pub const CLOSE: &str = "\u{E711}";
    pub const MUSIC: &str = "\u{E8D6}";
    pub const LYRICS: &str = "\u{E90B}";
    pub const WEATHER: &str = "\u{E753}";
    pub const TIMER: &str = "\u{E916}";
    pub const NOTES: &str = "\u{E70B}";
    pub const CLIPBOARD: &str = "\u{E77F}";
    pub const CALENDAR: &str = "\u{E787}";
    pub const SYSTEM: &str = "\u{E9D9}";
    pub const CHAT: &str = "\u{E8F2}";
    pub const SETTINGS: &str = "\u{E713}";
    pub const LEFT: &str = "\u{E76B}";
    pub const RIGHT: &str = "\u{E76C}";
    pub const OPEN: &str = "\u{E8A7}";
    pub const MOON: &str = "\u{E708}";
    pub const SHIELD: &str = "\u{EA18}";
    pub const CAMERA: &str = "\u{E722}";
    pub const MIC: &str = "\u{E720}";
    pub const SHELF: &str = "\u{E7B8}";
    pub const FOLDER: &str = "\u{E8B7}";
    pub const FILE: &str = "\u{E7C3}";
    pub const VOLUME: &str = "\u{E767}";
    pub const MUTE: &str = "\u{E74F}";
    pub const BRIGHTNESS: &str = "\u{E706}";
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dock { Page(ContentPage), Settings }

const DOCK: [(Dock, &str); 12] = [
    (Dock::Page(ContentPage::Music), glyph::MUSIC),
    (Dock::Page(ContentPage::Lyrics), glyph::LYRICS),
    (Dock::Page(ContentPage::Weather), glyph::WEATHER),
    (Dock::Page(ContentPage::Timer), glyph::TIMER),
    (Dock::Page(ContentPage::Notes), glyph::NOTES),
    (Dock::Page(ContentPage::Clipboard), glyph::CLIPBOARD),
    (Dock::Page(ContentPage::Shelf), glyph::SHELF),
    (Dock::Page(ContentPage::Calendar), glyph::CALENDAR),
    (Dock::Page(ContentPage::System), glyph::SYSTEM),
    (Dock::Page(ContentPage::Privacy), glyph::SHIELD),
    (Dock::Page(ContentPage::Chat), glyph::CHAT),
    (Dock::Settings, glyph::SETTINGS),
];

const fn dock_rect(i: usize) -> Rect {
    let total = DOCK.len() as f32 * DOCK_SIZE + (DOCK.len() - 1) as f32 * DOCK_GAP;
    (CX - total / 2.0 + i as f32 * (DOCK_SIZE + DOCK_GAP), DOCK_Y, DOCK_SIZE, DOCK_SIZE)
}
use menu::{MENU_H, MENU_W};

#[derive(Clone, Copy)]
struct Palette {
    background: u32,
    foreground: u32,
    accent: u32,
}

fn palette(theme: u8) -> Palette {
    match theme {
        1 => Palette { background: 0xf5f3fa, foreground: 0x1c1a22, accent: 0x8b5cf6 },
        2 => Palette { background: 0x10101a, foreground: 0xf4f0ff, accent: 0xa78bfa },
        _ => Palette { background: 0x080809, foreground: 0xffffff, accent: ACCENT },
    }
}

/// Damped spring, solved exactly (no step-by-step integration): the motion is the same at 60, 144 or 240 Hz
/// and a dropped frame lands exactly where it should. Retargeting keeps the current velocity.
#[derive(Clone, Copy)]
struct Spring {
    x: f32,
    v: f32,
    target: f32,
    /// Distance under which the spring snaps to rest (px for sizes, much smaller for 0…1 values).
    eps: f32,
    /// A target that starts after a short delay (seconds): the island widens, then drops down.
    next: Option<(f32, f32)>,
}

impl Spring {
    fn new(x: f32) -> Self {
        Self { x, v: 0.0, target: x, eps: 0.01, next: None }
    }
    /// For 0…1 values (opacity, progress, line index): rests only when the difference is invisible.
    fn unit(x: f32) -> Self {
        Self { eps: 0.0005, ..Self::new(x) }
    }
    fn goal(&self) -> f32 {
        self.next.map_or(self.target, |(_, t)| t)
    }
    fn retarget_after(&mut self, target: f32, delay: f32) {
        if delay <= 0.0 {
            self.target = target;
            self.next = None;
        } else {
            self.next = Some((delay, target));
        }
    }
    /// Apple-style parameters: `response` ≈ duration of one oscillation (s), `damping` 1 = no bounce, < 1 = bounce.
    fn step_rd(&mut self, dt: f32, response: f32, damping: f32) {
        let w = std::f32::consts::TAU / response.max(0.02);
        self.step(dt, w * w, 2.0 * damping * w);
    }
    fn step(&mut self, dt: f32, k: f32, c: f32) {
        let mut dt = dt;
        if let Some((delay, target)) = self.next {
            if dt < delay {
                self.next = Some((delay - dt, target));
                self.advance(dt, k, c);
                return;
            }
            self.advance(delay, k, c);
            dt -= delay;
            self.target = target;
            self.next = None;
        }
        self.advance(dt, k, c);
    }
    fn advance(&mut self, t: f32, k: f32, c: f32) {
        if t <= 0.0 || k <= 0.0 || (self.x == self.target && self.v == 0.0) {
            return;
        }
        let (t, w0) = (t as f64, (k as f64).sqrt());
        let z = c as f64 / (2.0 * w0);
        let (d, v) = ((self.x - self.target) as f64, self.v as f64);
        let (d1, v1) = if (z - 1.0).abs() < 1e-4 {
            let e = (-w0 * t).exp();
            let b = v + w0 * d;
            ((d + b * t) * e, (v - w0 * b * t) * e)
        } else if z < 1.0 {
            let wd = w0 * (1.0 - z * z).sqrt();
            let e = (-z * w0 * t).exp();
            let b = (v + z * w0 * d) / wd;
            let (sin, cos) = (wd * t).sin_cos();
            let pos = d * cos + b * sin;
            (e * pos, e * (-z * w0 * pos - d * wd * sin + b * wd * cos))
        } else {
            let root = (z * z - 1.0).sqrt();
            let (r1, r2) = (-w0 * (z - root), -w0 * (z + root));
            let c2 = (v - r1 * d) / (r2 - r1);
            let c1 = d - c2;
            let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
            (c1 * e1 + c2 * e2, r1 * c1 * e1 + r2 * c2 * e2)
        };
        self.x = self.target + d1 as f32;
        self.v = v1 as f32;
        if (d1 as f32).abs() < self.eps && self.v.abs() < self.eps * 10.0 {
            (self.x, self.v) = (self.target, 0.0);
        }
    }
    fn snap(&mut self) {
        if let Some((_, t)) = self.next.take() {
            self.target = t;
        }
        (self.x, self.v) = (self.target, 0.0);
    }
    fn settled(&self) -> bool {
        self.next.is_none() && self.x == self.target && self.v == 0.0
    }
}

/// Position of a spring released from 0 towards 1, `t` seconds later (fixed-shape animations).
fn spring_curve(t: f32, response: f32, damping: f32) -> f32 {
    let mut s = Spring::unit(0.0);
    s.target = 1.0;
    s.step_rd(t.max(0.0), response, damping);
    s.x
}

fn qpc() -> (f64, f64) {
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let (mut now, mut freq) = (0i64, 0i64);
    unsafe {
        let _ = QueryPerformanceCounter(&mut now);
        let _ = QueryPerformanceFrequency(&mut freq);
    }
    (now as f64, freq.max(1) as f64)
}

fn now_seconds() -> f64 {
    let (now, freq) = qpc();
    now / freq
}

/// The next screen refresh (seconds, same clock as `now_seconds`) and the refresh period.
/// Animations are computed for the moment the frame is shown, not the moment the code runs.
fn vsync_time() -> (f64, f64) {
    use windows::Win32::Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO};
    let (now, freq) = qpc();
    let mut info = DWM_TIMING_INFO { cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
    if unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut info) }.is_ok() && info.qpcRefreshPeriod > 0 {
        let (period, vblank) = (info.qpcRefreshPeriod as f64, info.qpcVBlank as f64);
        let k = ((now - vblank) / period).ceil().max(1.0);
        ((vblank + k * period) / freq, period / freq)
    } else {
        (now / freq, 1.0 / 60.0)
    }
}

/// Peak meter of the default speakers: the music bars follow what is actually heard.
fn audio_meter() -> Option<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation> {
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        devices.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// A number changing with a roll (old digits slide up, new ones come from below).
struct Roll {
    old: String,
    new: String,
    at: f64,
}

struct App {
    r: Renderer,
    scale: f32,
    w: Spring,
    h: Spring,
    hover: Spring,
    spring: (f32, f32),
    open: bool,
    tracking: bool,
    mouse: (f32, f32),
    dragging: bool,
    drag_moved: bool,
    drag_flicked: bool,
    drag_origin: (i32, i32),
    window_origin: (i32, i32),
    peek: Option<Instant>,
    done: bool,
    note: String,
    dynamic: bool,
    quiet: bool,
    screen: String,
    settings_open: bool,
    english: bool,
    theme: u8,
    download_dir: PathBuf,
    animation_speed: u8,
    modules: u16,
    weather: Arc<Mutex<Option<extra::Weather>>>,
    lyrics: Arc<Mutex<Option<String>>>,
    lyrics_ready: Arc<Mutex<bool>>,
    lyric_generation: Arc<AtomicU64>,
    lyrics_key: Option<(String, String)>,
    lyric_line: String,
    previous_lyric: String,
    lyric_changed: Instant,
    lyric_width: f32,
    lyr: Option<lyrics::Lyrics>,
    lyr_w: Vec<f32>,
    lyr_scroll: Spring,
    lyr_offset: f32,
    lyr_roman: bool,
    lyr_has_rom: bool,
    lyr_rom: Vec<Option<String>>,
    lyr_rom_w: Vec<f32>,
    lyr_slow: Spring,
    lyr_step: Spring,
    lyr_browse: Option<Instant>,
    lyr_copied: Option<(usize, Instant)>,
    glow: [f32; 3],
    /// Camera and microphone use, kept current by the registry watcher.
    privacy: Arc<Mutex<privacy::Status>>,
    /// Status at the previous tick, to notice apps that just started using the camera or microphone.
    privacy_seen: privacy::Status,
    device_outcome: Arc<Mutex<Option<privacy::DeviceOutcome>>>,
    /// The administrator prompt for switching the camera device is open.
    device_busy: bool,
    mic: Option<windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume>,
    mic_checked: Instant,
    mic_muted: bool,
    /// Microphones this app muted: unmuting restores exactly those (and the default one).
    mics_ours: Vec<String>,
    mirror: Option<privacy::Mirror>,
    mirror_bitmap: RefCell<Option<(u64, ID2D1Bitmap)>>,
    privacy_alerts: bool,
    privacy_redact: bool,
    privacy_capture: bool,
    /// Private text shown on purpose for the call in progress.
    revealed: bool,
    /// No alerts before this: calls already running when the island starts are not news.
    alerts_from: Instant,
    gpu_usage: Arc<Mutex<Option<f32>>>,
    gpu_history: std::collections::VecDeque<f32>,
    last_gpu_sample: Instant,
    page: ContentPage,
    calendar_offset: i32,
    selected_day: Option<u16>,
    reminders: Vec<extra::Reminder>,
    startup: bool,
    hwnd: HWND,
    tray_menu: Option<TrayMenu>,
    pinned: bool,
    source: Option<String>,
    job: extra::Job,
    /// Le contenu d'aperçu reste visible pendant sa fermeture, mais pas après le grand panneau.
    peeking: bool,
    visible: bool,
    hidden_by_user: bool,
    game_mode_active: bool,
    media: Shared,
    tx: Sender<Cmd>,
    track: Option<Track>,
    title_width: f32,
    title_scroll_epoch: Instant,
    lyric_scroll_epoch: Instant,
    /// Cover art: (id, bitmap, accent colour, picture area without video bars).
    cover: Option<(u64, ID2D1Bitmap, u32, Rect)>,
    /// The cover being replaced, fading out under the new one since `cover_at`.
    cover_old: Option<(ID2D1Bitmap, Rect)>,
    cover_at: Instant,
    /// Width/height of the art frame: 1 for album covers, up to 16:9 for videos (springs between them).
    art_aspect: Spring,
    /// Seek bar: emphasis under the pointer (0…1), shown fraction (follows playback smoothly), drag in progress.
    seek_hover: Spring,
    bar: Spring,
    scrub: Option<f32>,
    /// Fraction just sought to, shown until the player reports a position near it.
    seek_hold: Option<(f32, Instant)>,
    /// The second line shows the artist (no lyrics for this track), in grey rather than the accent.
    lyric_dim: bool,
    stats: sys::Stats,
    timer: Option<(Instant, u64)>,
    timer_mode: TimerMode,
    timer_paused: Option<(u64, u64)>,
    pomodoro_focus: bool,
    pomodoro_cycles: u32,
    stopwatch_started: Option<Instant>,
    stopwatch_elapsed: Duration,
    dnd_until: Option<Instant>,
    clipboard: Arc<Mutex<Vec<String>>>,
    notes: Vec<String>,
    selected_note: Option<usize>,
    /// Display time (s) of the last animation frame; None after an idle pause.
    frame_at: Option<f64>,
    /// Time of the frame being drawn: the refresh it will be shown at, during animations.
    clock: std::cell::Cell<f64>,
    in_frame: std::cell::Cell<bool>,
    /// Hit-test region of the GPU window (pixels): transparent areas must let clicks through.
    region: std::cell::Cell<(i32, i32, i32, i32)>,
    /// View drawn last (depth, id) and the page transition in progress (start time, direction).
    view: std::cell::Cell<(u8, u32)>,
    transition: std::cell::Cell<Option<(f64, f32)>>,
    /// Shared element while opening: 1 = album art from the preview, 2 = timer from the closed island.
    flight: u8,
    /// Pressed control (scales down while held, springs back on release).
    press: Spring,
    press_at: (f32, f32),
    /// Highlight that glides between dock icons.
    dock_x: Spring,
    dock_on: Spring,
    rolls: RefCell<std::collections::HashMap<u8, Roll>>,
    roll_until: std::cell::Cell<f64>,
    meter: Option<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>,
    meter_checked: Instant,
    peaks: std::collections::VecDeque<f32>,
    levels: [f32; 5],
    phase: f32,
    /// Set while drawing when the pointer is over something clickable (hand cursor).
    hot: std::cell::Cell<bool>,
    /// First visible row of the notes / clipboard lists.
    list_scroll: usize,
    /// Clipboard entry just copied back, for a short confirmation flash.
    clip_copied: Option<(String, Instant)>,
    /// Which Do-Not-Disturb duration is active (index in TIMER_DND).
    dnd_choice: usize,
    /// Settings tab: 0 general, 1 comfort, 2 modules.
    settings_tab: usize,
    /// Text being typed in place (replaces the old PowerShell dialogs).
    editor: Option<Editor>,
    /// The island has keyboard focus for the editor: it stays open until Enter, Esc or a click elsewhere.
    editor_focus: bool,
    /// First half of a UTF-16 surrogate pair received through WM_CHAR.
    high_surrogate: Option<u16>,
    toast: Option<Toast>,
    undo: Option<Undo>,
    /// Reminder that just fired, for the snooze buttons.
    fired: Option<extra::Reminder>,
    reopen_home: bool,
    /// 0 off, 1 22:00–07:00, 2 23:00–08:00.
    quiet_hours: u8,
    /// No previews or reminders while the camera or microphone is in use.
    call_quiet: bool,
    /// Short messages shown one after another while the island is closed (tour, what's new).
    peek_queue: std::collections::VecDeque<(String, u64)>,
    /// Second line under a peek message (e.g. "hover to snooze").
    note_hint: String,
    /// Last track that got a preview, to avoid repeating it when switching apps.
    last_preview: Option<(String, Instant)>,
    /// Romanized lines computed with the lyrics (Windows Japanese reading included).
    lyrics_roman: Arc<Mutex<Option<(Vec<Option<String>>, bool)>>>,
    /// Kanji lines could not be romanized: Windows has no Japanese language installed.
    lyr_reading_missing: bool,
    /// Volume, brightness, battery, screenshots, network, headphones, battery saver.
    signals: Arc<watch::Watch>,
    osd: Option<more::Osd>,
    /// Alerts on: 1 volume and brightness, 2 battery, 4 screenshots, 8 network.
    alerts: u8,
    /// Power saving: 0 with Windows' battery saver, 1 always, 2 never.
    power_mode: u8,
    power_saving: bool,
    follow_mouse: bool,
    hotkey_set: usize,
    second_zone: usize,
    keep_history: bool,
    shelf: Vec<PathBuf>,
    /// Shelf row pressed (index, point): moving far enough drags the file out.
    shelf_press: Option<(usize, (f32, f32))>,
    drag_request: Option<PathBuf>,
    dragging_out: bool,
    update: Arc<Mutex<Option<update::Outcome>>>,
    update_told: bool,
    last_shot: Option<PathBuf>,
    /// Deadline of the "screenshot saved" preview: a click on it opens the picture.
    shot_peek: Option<Instant>,
    /// The island has the keyboard (Ctrl+Alt+O): Tab moves between controls, Enter presses.
    keyboard: bool,
    focus: usize,
    /// Controls drawn in the last frame, in order, for keyboard focus.
    targets: RefCell<Vec<Rect>>,
    /// Meetings from the Windows calendar and the pasted iCalendar link.
    agenda: Arc<calendar::Agenda>,
    agenda_windows: bool,
    /// Meetings already announced: (start, 0 = "in 10 min", 1 = "starting now").
    meeting_seen: Vec<(i64, u8)>,
    /// Link of the meeting whose "starting now" toast is shown.
    meeting_link: Option<String>,
    /// Tray menu slider being dragged: 0 volume, 1 brightness.
    menu_drag: Option<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EditKind { NewNote, EditNote(usize), Reminder(Option<i64>), City, Agenda }

struct Editor {
    kind: EditKind,
    text: Vec<char>,
    cursor: usize,
    error: bool,
    typed: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToastAction { Undo, Snooze(i64), Dismiss, LanguageSettings, OpenPrivacy, OpenScreenshot, ShelveScreenshot, OpenUpdate, JoinMeeting }

struct Toast {
    text: String,
    actions: Vec<(String, ToastAction)>,
    until: Instant,
    born: Instant,
}

enum Undo {
    Note(usize, String),
    Reminder(extra::Reminder),
    Clipboard(Vec<String>),
    Muted(Vec<String>),
    Shelf(Vec<PathBuf>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ContentPage { Lyrics, Home, Music, Weather, Chat, Timer, Clipboard, Notes, Calendar, System, Privacy, Shelf }

impl ContentPage {
    const ALL: [ContentPage; 12] = [
        ContentPage::Lyrics, ContentPage::Home, ContentPage::Music, ContentPage::Weather, ContentPage::Chat,
        ContentPage::Timer, ContentPage::Clipboard, ContentPage::Notes, ContentPage::Calendar, ContentPage::System,
        ContentPage::Privacy, ContentPage::Shelf,
    ];
    fn key(self) -> String {
        format!("{self:?}").to_lowercase()
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.key() == key)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TimerMode { Countdown, Pomodoro, Stopwatch }

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    Root,
    Pages,
    Displays,
}

#[derive(Clone, Copy)]
enum MenuHit {
    Root(usize),
    Back,
    Display(usize),
    Page(ContentPage),
    /// 0 volume, 1 brightness.
    Slider(u8),
    Mute,
}

struct TrayMenu {
    hwnd: HWND,
    renderer: Renderer,
    logo: Option<ID2D1Bitmap>,
    hover: Option<usize>,
    tracking: bool,
    page: MenuPage,
    displays: Vec<extra::Display>,
    /// When it was opened (for the opening animation), and whether it opened below the cursor.
    shown: Instant,
    below: bool,
    /// Height of the window now (it fits the page).
    height: f32,
}

thread_local!(static APP: RefCell<Option<App>> = const { RefCell::new(None) });

fn mmss(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

fn inside((x, y, w, h): Rect, (px, py): (f32, f32)) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

fn conv(i: usize) -> Rect {
    (OX + 20.0 + i as f32 * 68.0, 234.0, 62.0, 26.0)
}

/// Rotates an RGB colour (0…255) around the hue wheel by `degrees`, keeping its brightness (luminance-preserving
/// matrix, as in CSS `hue-rotate`).
fn hue_rotate(c: [f32; 3], degrees: f32) -> [f32; 3] {
    let (s, k) = degrees.to_radians().sin_cos();
    let m = [
        [0.213 + 0.787 * k - 0.213 * s, 0.715 - 0.715 * k - 0.715 * s, 0.072 - 0.072 * k + 0.928 * s],
        [0.213 - 0.213 * k + 0.143 * s, 0.715 + 0.285 * k + 0.140 * s, 0.072 - 0.072 * k - 0.283 * s],
        [0.213 - 0.213 * k - 0.787 * s, 0.715 - 0.715 * k + 0.715 * s, 0.072 + 0.928 * k + 0.072 * s],
    ];
    let mut out = [0.0; 3];
    for (i, row) in m.iter().enumerate() {
        out[i] = (row[0] * c[0] + row[1] * c[1] + row[2] * c[2]).clamp(0.0, 255.0);
    }
    out
}
/// Widest art frame on Home (16:9).
const ART_WIDEST: f32 = 16.0 / 9.0;

/// Shape of the art frame for a picture area: square for album covers and portrait pictures, the picture's own
/// shape for wide ones (up to 16:9).
fn art_shape(crop: Rect) -> f32 {
    if crop.3 <= 0.0 { 1.0 } else { (crop.2 / crop.3).clamp(1.0, ART_WIDEST) }
}

/// Title as shown: the hashtags video sites append ("Clip #shorts #gaming") are left out.
fn clean_title(title: &str) -> &str {
    let mut end = title.trim_end();
    loop {
        let Some(space) = end.rfind(char::is_whitespace) else { break };
        let last = &end[space + 1..];
        let tag = last.len() > 1 && last.starts_with('#') && last[1..].chars().next().is_some_and(char::is_alphabetic);
        if !tag {
            break;
        }
        end = end[..space].trim_end();
    }
    let end = end.trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '|' | '-' | '–' | '—' | '·'));
    if end.is_empty() { title } else { end }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl App {
    /// Position de lecture extrapolée à l'image près (la mesure SMTC n'arrive que toutes les 500 ms).
    fn pos(&self) -> f32 {
        self.track.as_ref().map_or(0.0, |t| {
            let p = t.position + if t.playing { t.at.map_or(0.0, |a| a.elapsed().as_secs_f32()) } else { 0.0 };
            if t.duration > 0.0 { p.min(t.duration) } else { p }
        })
    }

    fn sync_lyric_target(&mut self) {
        self.lyr_step.target = if self.lyr_roman && self.lyr_has_rom { LYR_STEP_ROM } else { LYR_STEP };
        // Après un défilement à la molette, on laisse 3 s avant de reprendre la ligne en cours.
        if let Some(t) = self.lyr_browse {
            if t.elapsed().as_secs_f32() < 3.0 {
                self.lyr_slow.target = self.lyr_scroll.target;
                return;
            }
            self.lyr_browse = None;
        }
        let pos = self.pos() + self.lyr_offset;
        if let Some(i) = self.lyr.as_ref().and_then(|l| l.active(pos)) { self.lyr_scroll.target = i as f32; }
        self.lyr_slow.target = self.lyr_scroll.target;
    }

    fn glow_target(&self) -> [f32; 3] {
        let c = self.cover.as_ref().map_or(ACCENT, |c| c.2);
        [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
    }

    fn glow_busy(&self) -> bool {
        let t = self.glow_target();
        (0..3).any(|k| (t[k] - self.glow[k]).abs() > 0.5)
    }

    fn save_lyr_offset(&self) {
        if let Some(t) = &self.track { extra::save_lyr_offset(&t.title, &t.artist, self.lyr_offset); }
    }

    /// Ordonnée du centre de la ligne `i`. Les lignes suivantes rejoignent la position avec un léger
    /// retard, ce qui donne l'effet de cascade des paroles d'Apple Music / Beautiful Lyrics.
    fn lyr_y(&self, i: usize) -> f32 {
        let (f, s) = (self.lyr_scroll.x, self.lyr_slow.x);
        let w = ((i as f32 - f) / 3.0).clamp(0.0, 1.0);
        LYR_CY + (i as f32 - (f + (s - f) * w)) * self.lyr_step.x
    }

    fn lyr_range(&self, len: usize) -> std::ops::Range<usize> {
        if len == 0 { return 0..0; }
        let span = (130.0 / self.lyr_step.x.max(1.0)).ceil() + 1.0;
        let lo = (self.lyr_scroll.x.min(self.lyr_slow.x) - span).floor().max(0.0) as usize;
        let hi = ((self.lyr_scroll.x.max(self.lyr_slow.x) + span).ceil().max(0.0) as usize).min(len - 1);
        lo..hi + 1
    }

    /// Ligne de paroles sous le curseur.
    fn lyr_hit(&self) -> Option<usize> {
        let ly = self.lyr.as_ref()?;
        if !inside(LYR_AREA, self.mouse) { return None; }
        let half = self.lyr_step.x / 2.0;
        self.lyr_range(ly.lines.len()).find(|&i| (self.lyr_y(i) - self.mouse.1).abs() < half)
    }

    fn playing(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.playing)
    }

    fn time_text_rect(&self) -> Rect {
        let (time, _) = sys::clock(self.english);
        let width = unsafe { self.r.text_width(&time, &self.r.big) }.max(60.0);
        (OX + OPEN.0 - 20.0 - width, 18.0, width, 36.0)
    }

    fn time_hit_rect(&self) -> Rect {
        let b = self.time_text_rect();
        (b.0 - 8.0, b.1 - 4.0, b.2 + 16.0, b.3 + 8.0)
    }

    fn date_text_rect(&self) -> Rect {
        let (_, date) = sys::clock(self.english);
        let label = if self.modules & 64 != 0 { date } else if self.english { "Calendar".to_owned() } else { "Calendrier".to_owned() };
        let width = unsafe { self.r.text_width(&label, &self.r.small) }.max(72.0);
        (OX + OPEN.0 - 20.0 - width, 53.0, width, 18.0)
    }

    fn date_hit_rect(&self) -> Rect {
        let b = self.date_text_rect();
        (b.0 - 7.0, b.1 - 3.0, b.2 + 14.0, b.3 + 6.0)
    }

    /// "Reduce motion": no springs, marquees, cascades or drifting glow.
    fn reduced(&self) -> bool {
        self.animation_speed == 3 || self.power_saving
    }

    fn marquee_offset(&self) -> f32 {
        let overflow = (self.title_width - self.title_box().2).max(0.0);
        if overflow < 1.0 || self.reduced() {
            return 0.0;
        }
        let speed = 28.0;
        let pause = 0.9;
        let travel = overflow / speed;
        let t = self.title_scroll_epoch.elapsed().as_secs_f32() % (2.0 * (pause + travel));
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

    fn lyric_offset(&self, box_width: f32) -> f32 {
        let overflow = (self.lyric_width - box_width).max(0.0);
        if overflow < 1.0 || self.reduced() { return 0.0; }
        let speed = 24.0;
        let pause = 0.8;
        let travel = overflow / speed;
        let t = self.lyric_scroll_epoch.elapsed().as_secs_f32() % (2.0 * (pause + travel));
        if t < pause { 0.0 }
        else if t < pause + travel { -speed * (t - pause) }
        else if t < 2.0 * pause + travel { -overflow }
        else { -overflow + speed * (t - 2.0 * pause - travel) }
    }

    fn retarget(&mut self) {
        let (w, h) = if self.open { OPEN } else if self.peek.is_some() { PEEK } else { NOTCH };
        if h != self.h.goal() || w != self.w.goal() {
            let was_peeking = self.peeking;
            self.peeking = !self.open && self.peek.is_some();
            // (response, damping): opening keeps a light bounce, closing settles without one.
            let (opening, closing) = match self.animation_speed {
                0 => ((0.60, 0.80), (0.48, 1.0)),
                2 => ((0.34, 0.80), (0.28, 1.0)),
                _ => ((0.46, 0.78), (0.38, 1.0)),
            };
            let growing = w > self.w.goal() || h > self.h.goal();
            self.spring = if growing { opening } else { closing };
            if self.h.settled() && self.w.settled() {
                self.frame_at = None;
            }
            // Liquid shape: it widens first then drops down; it folds up first then narrows.
            let lag = if self.reduced() { 0.0 } else if growing { 0.035 } else { 0.04 };
            if growing {
                self.w.retarget_after(w, 0.0);
                self.h.retarget_after(h, lag);
            } else {
                self.h.retarget_after(h, 0.0);
                self.w.retarget_after(w, lag);
            }
            self.flight = 0;
            if self.open && !self.reduced() {
                if was_peeking && self.track.is_some() && !self.done {
                    self.flight = 1;
                } else if self.timer.is_some() && !self.game_mode_active && self.h.x < PEEK.1 - 1.0 {
                    self.flight = 2;
                }
            }
        }
    }

    /// Where the page is in the navigation: (depth, id). Depth decides the slide direction.
    fn view_key(&self) -> (u8, u32) {
        if let Some(ed) = &self.editor {
            return (2, 200 + match ed.kind { EditKind::NewNote => 0, EditKind::EditNote(_) => 1, EditKind::Reminder(_) => 2, EditKind::City => 3, EditKind::Agenda => 4 });
        }
        if self.settings_open {
            return (1, 100 + self.settings_tab as u32);
        }
        if self.page == ContentPage::Privacy && self.mirror.is_some() {
            return (2, 300);
        }
        (u8::from(self.page != ContentPage::Home), ContentPage::ALL.iter().position(|p| *p == self.page).unwrap_or(0) as u32)
    }

    /// Page transition progress (0…1) and direction, while it runs.
    fn transition_progress(&self) -> Option<(f32, f32)> {
        let (start, dir) = self.transition.get()?;
        let p = spring_curve((self.clock.get() - start) as f32, 0.36, 1.0);
        (p < 0.999).then_some((p, dir))
    }

    fn toast_young(&self) -> bool {
        self.open && self.toast.as_ref().is_some_and(|t| t.born.elapsed() < Duration::from_millis(700))
    }

    fn mirror_showing(&self) -> bool {
        self.open && self.mirror.is_some()
    }

    fn privacy_now(&self) -> privacy::Status {
        self.privacy.lock().unwrap().clone()
    }

    /// Another app uses the camera or microphone: most likely a call (the mirror does not count).
    fn in_call(&self) -> bool {
        let s = self.privacy.lock().unwrap();
        s.live_others(privacy::Kind::Camera) || s.live_others(privacy::Kind::Mic)
    }

    /// Clipboard and notes are masked during a call, unless shown on purpose for this call.
    fn redacting(&self) -> bool {
        self.privacy_redact && !self.revealed && self.in_call()
    }

    /// Dock highlight follows the pointer.
    fn update_dock_hover(&mut self) {
        let on_dock = self.open && self.page == ContentPage::Home && !self.settings_open && self.editor.is_none() && self.source.is_none() && self.toast.is_none();
        match (0..DOCK.len()).find(|i| on_dock && inside(dock_rect(*i), self.mouse)) {
            Some(i) => {
                let x = dock_rect(i).0;
                if self.dock_on.x < 0.05 {
                    self.dock_x = Spring::new(x);
                } else {
                    self.dock_x.target = x;
                }
                self.dock_on.target = 1.0;
            }
            None => self.dock_on.target = 0.0,
        }
    }

    fn press_scale(&self, b: Rect) -> f32 {
        if self.press.x > 0.0005 && inside(b, self.press_at) { 1.0 - 0.07 * self.press.x.min(1.2) } else { 1.0 }
    }

    /// Draws `f` scaled down when this control is being pressed.
    unsafe fn pressable(&self, b: Rect, f: impl FnOnce()) {
        let k = self.press_scale(b);
        if k < 1.0 {
            let old = self.r.push_scale(b.0 + b.2 / 2.0, b.1 + b.3 / 2.0, k);
            f();
            self.r.set_transform(&old);
        } else {
            f();
        }
    }

    /// Text whose changing characters roll: the shared prefix stays, the rest slides up and is replaced from below.
    unsafe fn rolling_text(&self, key: u8, text: &str, font: &windows::Win32::Graphics::DirectWrite::IDWriteTextFormat, rect: Rect, color: windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F, align: u8) {
        let r = &self.r;
        let now = self.clock.get();
        let (old, at) = {
            let mut rolls = self.rolls.borrow_mut();
            let roll = rolls.entry(key).or_insert_with(|| Roll { old: String::new(), new: text.to_owned(), at: -10.0 });
            if roll.new != text {
                roll.old = std::mem::replace(&mut roll.new, text.to_owned());
                roll.at = now;
                self.roll_until.set(now + 0.6);
            }
            (roll.old.clone(), roll.at)
        };
        let t = (now - at) as f32;
        if self.reduced() || old.is_empty() || t >= 0.6 {
            r.text(text, font, rect, color, align);
            return;
        }
        let e = spring_curve(t, 0.38, 0.86).min(1.0);
        let prefix: String = text.chars().zip(old.chars()).take_while(|(a, b)| a == b).map(|(a, _)| a).collect();
        let n = prefix.chars().count();
        let suffix = |s: &str| -> String { s.chars().skip(n).collect() };
        let start = |s: &str| -> f32 {
            let w = r.text_width(s, font);
            match align { 0 => rect.0, 1 => rect.0 + (rect.2 - w) / 2.0, _ => rect.0 + rect.2 - w }
        };
        let (x_new, x_old) = (start(text), start(&old));
        let wp = r.text_width(&prefix, font);
        let base = r.alpha.get();
        r.clip((rect.0 - 40.0, rect.1, rect.2 + 80.0, rect.3));
        if !prefix.is_empty() {
            r.text(&prefix, font, (x_new, rect.1, wp + 2.0, rect.3), color, 0);
        }
        let travel = rect.3 * 0.6;
        r.alpha.set(base * (1.0 - e).clamp(0.0, 1.0));
        r.text(&suffix(&old), font, (x_old + wp, rect.1 - travel * e, rect.2 + 40.0, rect.3), color, 0);
        r.alpha.set(base * e.clamp(0.0, 1.0));
        r.text(&suffix(text), font, (x_new + wp, rect.1 + travel * (1.0 - e), rect.2 + 40.0, rect.3), color, 0);
        r.alpha.set(base);
        r.unclip();
    }

    fn animating(&self) -> bool {
        if self.reduced() {
            let springs = !self.w.settled() || !self.h.settled() || !self.hover.settled()
                || !self.lyr_scroll.settled() || !self.lyr_slow.settled() || !self.lyr_step.settled()
                || !self.press.settled() || !self.dock_x.settled() || !self.dock_on.settled()
                || (self.open && (!self.art_aspect.settled() || !self.seek_hover.settled() || !self.bar.settled() || self.scrub.is_some()));
            return self.visible && (springs || self.mirror_showing());
        }
        let motion = !self.press.settled() || !self.dock_x.settled() || !self.dock_on.settled()
            || self.transition_progress().is_some() || now_seconds() < self.roll_until.get() || self.toast_young() || self.mirror_showing();
        if self.visible && motion {
            return true;
        }
        let scrolling_title = self.open && !self.settings_open && self.title_width > self.title_box().2;
        let scrolling_lyric = self.open && !self.settings_open && self.modules & 16 != 0 && self.lyric_width > self.lyric_box().2;
        let player = self.open && (!self.art_aspect.settled() || !self.seek_hover.settled() || !self.bar.settled() || self.scrub.is_some() || self.cover_fading());
        let lyric_transition = self.open && !self.settings_open && self.modules & 16 != 0 && self.lyric_changed.elapsed() < Duration::from_millis(320);
        let copied_flash = self.open && self.page == ContentPage::Clipboard
            && self.clip_copied.as_ref().is_some_and(|(_, at)| at.elapsed() < Duration::from_millis(1300));
        self.visible && (!self.w.settled() || !self.h.settled() || !self.hover.settled() || scrolling_title || scrolling_lyric || lyric_transition || copied_flash || player || (self.playing() && (self.open || self.peek.is_some())) || (self.page == ContentPage::Timer && self.stopwatch_started.is_some()) || (self.page == ContentPage::Lyrics && self.open && (!self.lyr_scroll.settled() || !self.lyr_slow.settled() || !self.lyr_step.settled() || self.glow_busy())))
    }

    /// Quiet mode, Do Not Disturb, quiet hours, or a call in progress.
    fn hushed(&self) -> bool {
        if self.quiet {
            return true;
        }
        let hour = sys::local_hour();
        let night = match self.quiet_hours { 1 => hour >= 22 || hour < 7, 2 => hour >= 23 || hour < 8, _ => false };
        night || (self.call_quiet && self.in_call())
    }

    fn start_tour(&mut self) {
        let steps: [&str; 3] = if self.english {
            ["Welcome! Hover the island to open it", "Scroll on it for volume · right-click for the menu", "The icons at the bottom open every page"]
        } else {
            ["Bienvenue ! Survole l’îlot pour l’ouvrir", "Molette : volume · clic droit : menu", "Les icônes du bas ouvrent chaque page"]
        };
        self.peek_queue.extend(steps.into_iter().map(|s| (s.to_owned(), 5)));
    }

    unsafe fn tick(&mut self, hwnd: HWND) {
        // GPU reset (driver update, sleep): rebuild the device; album art is decoded again.
        if self.r.lost() && self.r.recover(hwnd).is_ok() {
            log::info("graphics device reset, rebuilt");
            self.cover = None;
            *self.mirror_bitmap.borrow_mut() = None;
        }
        self.stats.refresh();
        let notification_state = SHQueryUserNotificationState().ok();
        let full_screen = extra::fullscreen() || notification_state == Some(QUNS_RUNNING_D3D_FULL_SCREEN);
        let presentation = notification_state == Some(QUNS_PRESENTATION_MODE);
        let hushed = self.hushed();
        let before_title = self.track.as_ref().map(|t| t.title.clone());
        self.track = self.media.lock().unwrap().clone();
        let title_changed = before_title.as_deref() != self.track.as_ref().map(|t| t.title.as_str());
        let track_key = self.track.as_ref().map(|t| (t.title.clone(), t.artist.clone()));
        if self.modules & 16 != 0 && track_key != self.lyrics_key {
            self.lyrics_key = track_key.clone();
            let request_id = self.lyric_generation.fetch_add(1, Ordering::Relaxed) + 1;
            let lyrics = self.lyrics.clone();
            let ready = self.lyrics_ready.clone();
            let roman = self.lyrics_roman.clone();
            let generation = self.lyric_generation.clone();
            *lyrics.lock().unwrap() = None;
            *roman.lock().unwrap() = None;
            *ready.lock().unwrap() = false;
            self.lyr = None;
            self.lyr_offset = 0.0;
            self.lyr_rom.clear();
            self.lyr_rom_w.clear();
            self.lyr_has_rom = false;
            self.lyr_reading_missing = false;
            self.lyr_browse = None;
            self.lyr_scroll = Spring::new(0.0);
            self.lyr_slow = Spring::new(0.0);
            if let Some((title, artist)) = track_key {
                let duration = self.track.as_ref().map_or(0.0, |t| t.duration);
                std::thread::spawn(move || {
                    let result = extra::fetch_lyrics(&title, &artist, duration);
                    // Romanization (including the Windows Japanese reading of kanji) runs here, off the UI thread.
                    let lines = result.as_ref().map(|text| {
                        let ly = lyrics::parse(text, duration);
                        extra::romanize_lines(ly.lines.iter().map(|l| l.text.clone()).collect(), ly.has_kana)
                    });
                    if generation.load(Ordering::Relaxed) == request_id {
                        *roman.lock().unwrap() = lines;
                        *lyrics.lock().unwrap() = result;
                        *ready.lock().unwrap() = true;
                    }
                });
            } else {
                *self.lyrics.lock().unwrap() = None;
                *self.lyrics_ready.lock().unwrap() = true;
            }
        }
        // Kanji-only lines and titles of a Japanese song use Japanese glyph shapes.
        let kana = |s: &str| s.chars().any(|c| matches!(c as u32, 0x3040..=0x30ff | 0x31f0..=0x31ff | 0xff66..=0xff9d));
        let japanese = self.lyr.as_ref().is_some_and(|l| l.has_kana) || self.track.as_ref().is_some_and(|t| kana(&t.title) || kana(&t.artist));
        self.r.han_japanese.set(japanese);
        if title_changed {
            self.title_width = self.track.as_ref().map_or(0.0, |t| self.r.text_width(clean_title(&t.title), &self.r.body));
        }
        let now = Instant::now();
        if title_changed {
            self.title_scroll_epoch = now;
            self.lyric_scroll_epoch = now;
        }
        if self.lyr.is_none() && self.modules & 16 != 0 {
            let raw = self.lyrics.lock().unwrap().clone();
            if let Some(text) = raw {
                let ly = lyrics::parse(&text, self.track.as_ref().map_or(0.0, |t| t.duration));
                self.r.han_japanese.set(ly.has_kana || japanese);
                self.lyr_w = ly.lines.iter().map(|l| self.r.text_width(&l.text, &self.r.lyr_fonts[lyrics::display_script(&l.text, ly.has_kana) as usize])).collect();
                let computed = self.lyrics_roman.lock().unwrap().take().filter(|r| r.0.len() == ly.lines.len());
                self.lyr_reading_missing = computed.as_ref().is_some_and(|r| r.1);
                self.lyr_rom = computed.map(|r| r.0).unwrap_or_else(|| ly.lines.iter().map(|l| lyrics::romanize(&l.text)).collect());
                self.lyr_rom_w = self.lyr_rom.iter().map(|o| o.as_ref().map_or(0.0, |t| self.r.text_width(t, &self.r.body))).collect();
                self.lyr_has_rom = self.lyr_rom.iter().any(Option::is_some);
                if let Some(t) = &self.track { self.lyr_offset = extra::load_lyr_offset(&t.title, &t.artist); }
                self.lyr = Some(ly);
            }
        }
        self.sync_lyric_target();
        let next_lyric = if self.modules & 16 != 0 {
            let pos = self.pos() + self.lyr_offset;
            match &self.lyr {
                Some(ly) => ly.active(pos).map(|i| ly.lines[i].text.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| "♪".to_owned()),
                None if self.track.is_none() => if self.english { "Play music to see lyrics".into() } else { "Lance un morceau pour voir les paroles".into() },
                // No lyrics (yet): the artist or channel, as a calm grey line, rather than a status message.
                None if self.track.as_ref().is_some_and(|t| !t.artist.trim().is_empty()) => self.track.as_ref().map(|t| t.artist.clone()).unwrap_or_default(),
                None if !*self.lyrics_ready.lock().unwrap() => if self.english { "Finding lyrics…".into() } else { "Recherche des paroles…".into() },
                None => if self.english { "Lyrics not found for this track".into() } else { "Paroles introuvables pour ce titre".into() },
            }
        } else {
            self.track.as_ref().map_or_else(String::new, |t| t.artist.clone())
        };
        self.lyric_dim = self.modules & 16 != 0 && self.lyr.is_none() && self.track.as_ref().is_some_and(|t| !t.artist.trim().is_empty());
        if next_lyric != self.lyric_line {
            self.previous_lyric = std::mem::replace(&mut self.lyric_line, next_lyric);
            self.lyric_changed = now;
            self.lyric_scroll_epoch = now;
            let lyric_font = self.r.lyric_format(&self.lyric_line);
            self.lyric_width = self.r.text_width(&self.lyric_line, lyric_font);
        }
        if self.last_gpu_sample.elapsed() >= Duration::from_secs(5) {
            if let Some(value) = *self.gpu_usage.lock().unwrap() {
                self.gpu_history.push_back(value.clamp(0.0, 100.0));
                while self.gpu_history.len() > 60 { self.gpu_history.pop_front(); }
            }
            self.last_gpu_sample = now;
        }
        if self.dnd_until.is_some_and(|until| now >= until) {
            self.dnd_until = None;
            self.quiet = false;
            extra::save_quiet(false);
        }
        if self.toast.as_ref().is_some_and(|t| now >= t.until) {
            self.toast = None;
            self.undo = None;
            self.fired = None;
        }
        let unix_now = sys::unix_now();
        if let Some(i) = self.reminders.iter().position(|r| r.due <= unix_now && !hushed) {
            let reminder = self.reminders.remove(i);
            extra::save_reminders(&self.reminders);
            let en = self.english;
            // During a call the title stays private (the screen may be shared).
            let private = self.redacting();
            self.note = match (private, en) {
                (true, true) => "Reminder".to_owned(),
                (true, false) => "Rappel".to_owned(),
                (false, true) => format!("Reminder · {}", reminder.title),
                (false, false) => format!("Rappel · {}", reminder.title),
            };
            self.note_hint = if en { "Hover to snooze".into() } else { "Survole pour reporter".into() };
            self.done = true;
            self.peek = Some(now + Duration::from_secs(10));
            let _ = MessageBeep(MB_ICONASTERISK);
            let actions = vec![("+5 min".to_owned(), ToastAction::Snooze(300)), ("+1 h".to_owned(), ToastAction::Snooze(3600)), ("OK".to_owned(), ToastAction::Dismiss)];
            self.show_toast(if private { self.note.clone() } else { reminder.title.clone() }, actions, 120);
            self.undo = None;
            self.fired = Some(reminder);
        } else if let Some(i) = self.reminders.iter().position(|r| !r.warned && r.due - unix_now <= 10 * 60) {
            self.reminders[i].warned = true;
            extra::save_reminders(&self.reminders);
            let title = if self.redacting() { if self.english { "Reminder" } else { "Rappel" } } else { self.reminders[i].title.as_str() };
            self.note = if self.english { format!("{title} · in 10 min") } else { format!("{title} · dans 10 min") };
            self.note_hint.clear();
            self.done = !hushed;
            if !hushed { self.peek = Some(now + Duration::from_secs(6)); }
        }
        // Meetings from the agenda: a preview 10 minutes before, then a toast with "Join" when they start.
        if let Some(m) = self.agenda.next_within(unix_now, 600, 90) {
            let en = self.english;
            let title = if self.redacting() || m.title.is_empty() { if en { "Meeting".to_owned() } else { "Réunion".to_owned() } } else { m.title.clone() };
            if m.start > unix_now && !self.meeting_seen.contains(&(m.start, 0)) {
                self.meeting_seen.push((m.start, 0));
                let minutes = (m.start - unix_now + 59) / 60;
                self.note = if en { format!("{title} · in {minutes} min") } else { format!("{title} · dans {minutes} min") };
                self.note_hint.clear();
                self.done = !hushed;
                if !hushed { self.peek = Some(now + Duration::from_secs(6)); }
            } else if m.start <= unix_now && !self.meeting_seen.contains(&(m.start, 1)) {
                self.meeting_seen.extend([(m.start, 0), (m.start, 1)]);
                self.meeting_link = m.link.clone();
                self.note = if en { format!("{title} · starting now") } else { format!("{title} · ça commence") };
                self.note_hint = if m.link.is_some() { if en { "Hover to join".into() } else { "Survole pour rejoindre".into() } } else { String::new() };
                self.done = true;
                if !hushed {
                    self.peek = Some(now + Duration::from_secs(10));
                    let _ = MessageBeep(MB_ICONASTERISK);
                }
                let mut actions = Vec::new();
                if m.link.is_some() {
                    actions.push((if en { "Join" } else { "Rejoindre" }.to_owned(), ToastAction::JoinMeeting));
                }
                actions.push(("OK".to_owned(), ToastAction::Dismiss));
                self.show_toast(self.note.clone(), actions, 90);
            }
        }
        self.meeting_seen.retain(|(start, _)| unix_now - start < 86_400);
        // Preview only for a new song (not when the same one resumes), never twice in two minutes,
        // and not over a full-screen app, a presentation or a call.
        if self.playing() && title_changed {
            let key = self.track.as_ref().map(|t| format!("{}\0{}", t.title, t.artist)).unwrap_or_default();
            let repeated = self.last_preview.as_ref().is_some_and(|(k, at)| *k == key && at.elapsed() < Duration::from_secs(120));
            let in_call = self.in_call();
            if !hushed && !repeated && !full_screen && !presentation && !in_call && !self.open {
                self.peek = Some(now + Duration::from_millis(3200));
                self.done = false;
                self.last_preview = Some((key, now));
            }
        }
        match self.track.as_ref().filter(|t| !t.cover.is_empty()).map(|t| (t.cover_id, t.cover.clone())) {
            Some((id, bytes)) => {
                if self.cover.as_ref().map(|c| c.0) != Some(id) {
                    let next = self.r.decode_cover(&bytes).ok().map(|(b, a, crop)| (id, b, a, crop));
                    self.replace_cover(next, now);
                }
            }
            None => if self.cover.is_some() { self.replace_cover(None, now) },
        }
        self.art_aspect.target = self.cover.as_ref().map_or(1.0, |c| art_shape(c.3));
        self.update_signals(hwnd, now, hushed);
        self.update_privacy();
        if self.peek.is_some_and(|e| now >= e) {
            self.peek = None;
            self.note_hint.clear();
        }
        if self.peek.is_none() && !self.open {
            if let Some((text, secs)) = self.peek_queue.pop_front() {
                self.note = text;
                self.note_hint.clear();
                self.done = true;
                self.peek = Some(now + Duration::from_secs(secs));
            }
        }
        if self.timer.is_some_and(|(e, _)| now >= e) {
            self.note_hint.clear();
            if self.timer_mode == TimerMode::Pomodoro {
                if self.pomodoro_focus { self.pomodoro_cycles += 1; }
                self.pomodoro_focus = !self.pomodoro_focus;
                let seconds = if self.pomodoro_focus { 25 * 60 } else { 5 * 60 };
                self.timer = Some((now + Duration::from_secs(seconds), seconds));
                let phase_note = if self.pomodoro_focus {
                    if self.english { "Break complete · focus starts" } else { "Pause terminée · concentration" }
                } else if self.english { "Focus complete · take a break" } else { "Concentration terminée · pause" };
                self.note = phase_note.into();
                self.done = !hushed;
                if !hushed { self.peek = Some(now + Duration::from_secs(6)); let _ = MessageBeep(MB_ICONASTERISK); }
            } else {
                self.timer = None;
                self.timer_paused = None;
                self.done = !hushed;
                self.note = if self.english { "Timer finished" } else { "Minuteur terminé" }.into();
                if !hushed {
                    self.peek = Some(now + Duration::from_secs(6));
                    let _ = MessageBeep(MB_ICONASTERISK);
                }
            }
        }
        let message = self.job.lock().unwrap().1.take();
        if let Some(m) = message {
            self.note = m;
            self.note_hint.clear();
            self.done = true;
            if !hushed {
                self.peek = Some(now + Duration::from_secs(5));
            }
        }
        self.game_mode_active = self.modules & 512 != 0 && full_screen;
        let busy = self.dynamic && (presentation || (full_screen && !self.game_mode_active));
        let show = !busy && !self.hidden_by_user;
        if show != self.visible {
            self.visible = show;
            let _ = ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
        if show {
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        self.retarget();
        if self.visible { self.draw(hwnd); }
    }
    unsafe fn frame(&mut self, hwnd: HWND) {
        // Each frame is computed for the refresh it will be shown at: steps are whole refresh periods,
        // so motion has no jitter; after a pause the first step is one period, never a jump.
        let (vsync, period) = vsync_time();
        let t = match self.frame_at {
            Some(prev) if vsync <= prev + 1e-4 => (prev + period).min(now_seconds() + 2.0 * period),
            _ => vsync,
        };
        let dt = self.frame_at.map_or(period, |prev| (t - prev).clamp(0.0, 0.1)) as f32;
        self.frame_at = Some(t);
        self.clock.set(t);
        self.phase += dt;
        let (response, damping) = self.spring;
        self.w.step_rd(dt, response, damping);
        self.h.step_rd(dt, response, damping);
        if self.flight != 0 && (!self.open || self.h.settled()) {
            self.flight = 0;
        }
        let release = if self.press.target > 0.5 { 0.9 } else { 0.55 };
        self.press.step_rd(dt, 0.2, release);
        self.dock_x.step_rd(dt, 0.26, 0.82);
        self.dock_on.step_rd(dt, 0.2, 1.0);
        self.step_player(dt);
        self.sample_audio(dt);
        let (hover_k, hover_c) = match self.animation_speed {
            0 => (150.0, 25.0),
            2 => (500.0, 48.0),
            _ => (300.0, 34.0),
        };
        self.hover.step(dt, hover_k, hover_c);
        self.sync_lyric_target();
        self.lyr_scroll.step(dt, 160.0, 25.0);
        self.lyr_slow.step(dt, 60.0, 15.0);
        self.lyr_step.step(dt, 200.0, 28.0);
        let target = self.glow_target();
        let a = 1.0 - (-dt * 2.2).exp();
        for k in 0..3 {
            self.glow[k] += (target[k] - self.glow[k]) * a;
            if (target[k] - self.glow[k]).abs() <= 0.5 { self.glow[k] = target[k]; }
        }
        if self.reduced() {
            for s in [&mut self.w, &mut self.h, &mut self.hover, &mut self.lyr_scroll, &mut self.lyr_step, &mut self.press, &mut self.dock_x, &mut self.dock_on] {
                s.snap();
            }
            self.lyr_slow.target = self.lyr_scroll.target;
            (self.lyr_slow.x, self.lyr_slow.v) = (self.lyr_slow.target, 0.0);
            self.glow = target;
        }
        self.in_frame.set(true);
        self.draw(hwnd);
        self.in_frame.set(false);
    }

    /// Music bars: loudness of what is playing, each bar a few frames behind the previous one.
    unsafe fn sample_audio(&mut self, dt: f32) {
        let showing = self.playing() && (self.open || self.peek.is_some()) && !self.power_saving;
        if showing && ((self.meter.is_none() && self.meter_checked.elapsed() > Duration::from_secs(3)) || self.meter_checked.elapsed() > Duration::from_secs(20)) {
            // Also picks up a change of output device.
            self.meter_checked = Instant::now();
            self.meter = audio_meter();
        }
        let peak = if showing { self.meter.as_ref().and_then(|m| m.GetPeakValue().ok()) } else { None };
        if showing && peak.is_none() {
            self.meter = None;
        }
        self.peaks.push_front(peak.unwrap_or(0.0));
        self.peaks.truncate(16);
        const WEIGHT: [f32; 5] = [0.72, 1.0, 0.86, 1.08, 0.78];
        for i in 0..5 {
            let target = (self.peaks.get(i * 3).copied().unwrap_or(0.0) * WEIGHT[i]).min(1.0);
            let rate = if target > self.levels[i] { 32.0 } else { 7.0 };
            self.levels[i] += (target - self.levels[i]) * (1.0 - (-rate * dt).exp());
        }
    }

    /// The art in frame `r`: never stretched (it fills the frame and the overflow is cut evenly), cross-fading
    /// from the previous cover, with a hairline edge so a dark cover does not melt into the black island.
    unsafe fn art(&self, r: Rect, radius: f32) {
        let colors = palette(self.theme);
        let base = self.r.alpha.get();
        let fade = if self.reduced() { 1.0 } else { smooth(self.cover_at.elapsed().as_secs_f32() / 0.35) };
        let placeholder = |alpha: f32| {
            self.r.alpha.set(base * alpha);
            self.r.round(r, radius, rgba(colors.foreground, 0.08));
            self.r.glyph(glyph::MUSIC, r, r.2 >= 48.0, rgba(colors.foreground, 0.32));
        };
        if fade < 1.0 {
            match &self.cover_old {
                Some((b, crop)) => {
                    self.r.alpha.set(base);
                    self.r.image_fill(b, *crop, r, radius);
                }
                None => placeholder(1.0),
            }
        }
        match &self.cover {
            Some((_, b, _, crop)) => {
                self.r.alpha.set(base * fade);
                self.r.image_fill(b, *crop, r, radius);
                self.r.alpha.set(base);
                self.r.outline(r, radius, 1.0, rgba(colors.foreground, 0.1));
            }
            None => placeholder(fade),
        }
        self.r.alpha.set(base);
    }

    /// New cover (or none): the old one stays a moment underneath for the cross-fade.
    fn replace_cover(&mut self, next: Option<(u64, ID2D1Bitmap, u32, Rect)>, now: Instant) {
        let old = std::mem::replace(&mut self.cover, next);
        self.cover_old = old.map(|(_, b, _, crop)| (b, crop));
        self.cover_at = now;
    }

    fn cover_fading(&self) -> bool {
        !self.reduced() && self.cover_at.elapsed() < Duration::from_millis(380)
    }

    /// Home art frame: 64 px tall, as wide as the picture's shape allows (square for albums, 16:9 for videos).
    fn art_rect(&self) -> Rect {
        let k = self.art_aspect.x.clamp(1.0, ART_WIDEST);
        (ART.0, ART.1, ART.3 * k, ART.3)
    }

    fn title_box(&self) -> Rect {
        let shift = self.art_rect().2 - ART.2;
        (TITLE_BOX.0 + shift, TITLE_BOX.1, TITLE_BOX.2 - shift, TITLE_BOX.3)
    }

    fn lyric_box(&self) -> Rect {
        let shift = self.art_rect().2 - ART.2;
        (LYRIC_BOX.0 + shift, LYRIC_BOX.1, LYRIC_BOX.2 - shift, LYRIC_BOX.3)
    }

    /// Music page art: a square slot; a wide picture keeps the slot's width and is centred in it.
    fn music_art_rect(&self) -> Rect {
        let h = M_ART.3 / self.art_aspect.x.clamp(1.0, ART_WIDEST);
        (M_ART.0, M_ART.1 + (M_ART.3 - h) / 2.0, M_ART.2, h)
    }

    /// The seek bar on screen now, if any: (bar, hit area).
    fn seek_bar(&self) -> Option<(Rect, Rect)> {
        if !self.open || self.settings_open || self.editor.is_some() || self.track.as_ref().is_none_or(|t| t.duration <= 0.0) {
            return None;
        }
        match self.page {
            ContentPage::Home => Some((PROGRESS, SEEK_HIT)),
            ContentPage::Music => Some((M_PROGRESS, M_SEEK)),
            _ => None,
        }
    }

    /// Fraction the seek bar should show: the drag, a seek on its way, or the playback position.
    fn bar_goal(&self) -> f32 {
        let dur = self.track.as_ref().map_or(0.0, |t| t.duration);
        if dur <= 0.0 {
            return 0.0;
        }
        let actual = (self.pos() / dur).clamp(0.0, 1.0);
        if let Some(f) = self.scrub {
            return f;
        }
        match self.seek_hold {
            Some((f, at)) if at.elapsed() < Duration::from_millis(1500) && (actual - f).abs() > 0.012 => f,
            _ => actual,
        }
    }

    /// Player springs: the art frame's shape, the seek bar's emphasis and its position. The bar glides over the
    /// small jumps of the reported position (browsers correct it every half second) and over seeks.
    fn step_player(&mut self, dt: f32) {
        self.art_aspect.step_rd(dt, 0.42, 1.0);
        let over = self.scrub.is_some() || self.seek_bar().is_some_and(|(_, hit)| inside(hit, self.mouse));
        self.seek_hover.target = if over { 1.0 } else { 0.0 };
        self.seek_hover.step_rd(dt, 0.24, 1.0);
        self.bar.target = self.bar_goal();
        if !self.open || self.reduced() {
            self.bar.snap();
        } else {
            self.bar.step_rd(dt, if self.scrub.is_some() { 0.1 } else { 0.32 }, 1.0);
        }
        if self.seek_hold.is_some_and(|(_, at)| at.elapsed() >= Duration::from_millis(1500)) {
            self.seek_hold = None;
        }
    }

    /// Fraction of the bar under x (for a drag on the seek bar).
    fn seek_fraction(&self, x: f32) -> Option<f32> {
        self.seek_bar().map(|(bar, _)| ((x - bar.0) / bar.2).clamp(0.0, 1.0))
    }

    /// Hit-test used while drawing: also marks the pointer as "hot" so the cursor becomes a hand.
    fn hover(&self, b: Rect) -> bool {
        if self.keyboard && self.open {
            // Keyboard control: the focused control looks hovered, whatever the mouse does.
            let mut t = self.targets.borrow_mut();
            let i = t.iter().position(|x| *x == b).unwrap_or_else(|| {
                t.push(b);
                t.len() - 1
            });
            return i == self.focus;
        }
        let hit = inside(b, self.mouse);
        if hit {
            self.hot.set(true);
        }
        hit
    }

    fn go(&mut self, page: ContentPage) {
        if page != self.page {
            extra::save_text("last-page", &page.key());
        }
        self.page = page;
        self.list_scroll = 0;
    }

    /// Opens the panel, on Home or on the last page depending on the setting.
    fn open_panel(&mut self) {
        if !self.open {
            if self.reopen_home && self.editor.is_none() {
                self.go(ContentPage::Home);
                self.settings_open = false;
            }
            self.open = true;
        }
    }

    /// The panel must not close: someone is typing, or a conversion is running.
    fn keep_open(&self) -> bool {
        self.editor_focus || (self.source.is_some() && self.job.lock().unwrap().0)
    }

    fn close_delay(&self) -> u32 {
        match self.animation_speed { 0 => 700, 2 => 250, _ => 450 }
    }

    // ── Inline editor ─────────────────────────────────────────────────────────

    // ── Toasts ────────────────────────────────────────────────────────────────

    fn page_name(&self, page: ContentPage) -> &'static str {
        let en = self.english;
        match page {
            ContentPage::Home => if en { "Home" } else { "Accueil" },
            ContentPage::Lyrics => if en { "Lyrics" } else { "Paroles" },
            ContentPage::Music => if en { "Music" } else { "Musique" },
            ContentPage::Weather => if en { "Weather" } else { "Météo" },
            ContentPage::Chat => "Chat",
            ContentPage::Timer => if en { "Timer" } else { "Minuteur" },
            ContentPage::Clipboard => if en { "Clipboard" } else { "Presse-papiers" },
            ContentPage::Notes => "Notes",
            ContentPage::Calendar => if en { "Calendar" } else { "Calendrier" },
            ContentPage::System => if en { "System" } else { "Système" },
            ContentPage::Privacy => if en { "Privacy" } else { "Confidentialité" },
            ContentPage::Shelf => if en { "Shelf" } else { "Étagère" },
        }
    }

    /// Window region = the island's bounds: clicks on the transparent rest of the window reach what is below.
    unsafe fn update_region(&self, hwnd: HWND) {
        let moving = !(self.w.settled() && self.h.settled());
        let (w, h) = (self.w.x.max(self.w.goal()), self.h.x.max(self.h.goal()));
        let ear = (h * 0.5).min(14.0);
        let margin = if h > PEEK.1 + 0.5 { 18.0 } else { 0.0 } + if moving { 24.0 } else { 0.0 };
        let step = if moving { 16.0 } else { 1.0 };
        let s = self.scale;
        let down = |v: f32| ((v * s / step).floor() * step) as i32;
        let up = |v: f32| ((v * s / step).ceil() * step) as i32;
        let rect = (down(CX - w / 2.0 - ear - margin), 0, up(CX + w / 2.0 + ear + margin), up(h + margin));
        if rect != self.region.get() {
            self.region.set(rect);
            SetWindowRgn(hwnd, CreateRectRgn(rect.0, rect.1, rect.2, rect.3), false);
        }
    }

    /// Shared element in flight while the panel opens on Home: (kind, progress 0…1).
    fn flight_progress(&self, h: f32) -> Option<(u8, f32)> {
        if self.flight == 0 || !self.open || self.page != ContentPage::Home || self.settings_open || self.editor.is_some() || self.source.is_some() {
            return None;
        }
        if self.flight == 2 && self.timer.is_none() {
            return None;
        }
        let from = if self.flight == 1 { PEEK.1 } else { NOTCH.1 };
        Some((self.flight, ((h - from) / (OPEN.1 - from)).clamp(0.0, 1.0)))
    }

    /// The album art (or the timer) moves from where it was in the small island to its place in the panel.
    unsafe fn draw_flight(&self, h: f32, colors: Palette) {
        let Some((kind, e)) = self.flight_progress(h) else { return };
        let r = &self.r;
        let lerp = |a: f32, b: f32| a + (b - a) * e;
        r.alpha.set(1.0);
        if kind == 1 {
            let from = (CX - PEEK.0 / 2.0 + 18.0, 13.0, 30.0, 30.0);
            let to = self.art_rect();
            self.art((lerp(from.0, to.0), lerp(from.1, to.1), lerp(from.2, to.2), lerp(from.3, to.3)), lerp(8.0, 14.0));
        } else if let Some((end, _)) = self.timer {
            let text = mmss(end.saturating_duration_since(Instant::now()).as_secs() + 1);
            let tw = r.text_width(&text, &r.small);
            let from = (CX + NOTCH.0 / 2.0 - 84.0 + 58.0 - tw, 8.0, 26.0);
            let to = (STOP.0 + 30.0, STOP.1, STOP.3);
            let mix = |a: u32, b: u32, s: u32| ((a >> s & 255) as f32 * (1.0 - e) + (b >> s & 255) as f32 * e) as u32;
            let color = mix(BRAND_VIOLET, colors.foreground, 16) << 16 | mix(BRAND_VIOLET, colors.foreground, 8) << 8 | mix(BRAND_VIOLET, colors.foreground, 0);
            r.text(&text, &r.small, (lerp(from.0, to.0), lerp(from.1, to.1), tw + 6.0, lerp(from.2, to.2)), rgba(color, 1.0), 0);
        }
    }

    /// The open panel's content (page, settings or editor, and the toast).
    unsafe fn draw_content(&self, colors: Palette, a: f32) {
        if let Some(ed) = &self.editor {
            self.draw_editor(ed, colors);
        } else if self.settings_open {
            self.draw_settings(colors);
        } else {
            match self.page {
                ContentPage::Lyrics => self.draw_lyrics(colors),
                ContentPage::Calendar => self.draw_calendar(colors),
                ContentPage::System => self.draw_system(colors),
                ContentPage::Music => self.draw_music(colors),
                ContentPage::Weather => self.draw_weather(colors),
                ContentPage::Timer => self.draw_timer(colors),
                ContentPage::Clipboard => self.draw_clipboard(colors),
                ContentPage::Notes => self.draw_notes(colors),
                ContentPage::Chat => self.draw_chat(colors),
                ContentPage::Home => self.draw_home(colors, a),
                ContentPage::Privacy => self.draw_privacy(colors),
                ContentPage::Shelf => self.draw_shelf(colors),
            }
        }
        if self.editor.is_none() {
            self.draw_toast(colors);
        }
    }

    unsafe fn draw(&self, hwnd: HWND) {
        if !self.in_frame.get() {
            self.clock.set(now_seconds());
        }
        if self.r.is_gpu() {
            self.update_region(hwnd);
        }
        let (w, h) = (self.w.x.max(2.0), self.h.x.max(1.0));
        let r = &self.r;
        let colors = palette(self.theme);
        let white = rgba(colors.foreground, 1.0);
        let dim = rgba(colors.foreground, 0.56);
        let accent = colors.accent;
        let openness = ((h - PEEK.1) / (OPEN.1 - PEEK.1)).clamp(0.0, 1.0);
        let left = self.timer.map(|(e, total)| (e.saturating_duration_since(Instant::now()).as_secs() + 1, total));
        self.hot.set(false);
        self.targets.borrow_mut().clear();

        r.rt.BeginDraw();
        r.rt.Clear(Some(&rgba(0, 0.0)));
        r.alpha.set(1.0);
        if openness > 0.02 {
            for i in 1..=6 {
                let s = i as f32 * 2.5;
                r.notch(CX, w + s, h + s, rgba(0, 0.07 * openness));
            }
        }
        r.notch(CX, w, h, rgba(colors.background, 1.0));
        if self.theme == 1 {
            // The light island needs an edge, or it melts into bright windows.
            r.notch_outline(CX, w, h, 1.0, rgba(0x000000, 0.12));
        }
        r.clip((CX - w / 2.0, 0.0, w, h));

        // Encoche au repos : un trait violet, qui s’élargit doucement sous le pointeur.
        r.alpha.set(smooth(1.0 - (h - NOTCH.1) / 10.0));
        let hover = self.hover.x.clamp(0.0, 1.0);
        if let Some((s, total)) = left {
            let lw = 120.0 * (s as f32 / total as f32).min(1.0);
            r.round((CX - lw / 2.0 - 4.0, 2.0, lw + 8.0, 5.0), 2.5, rgba(BRAND_VIOLET, 0.14));
            r.round((CX - lw / 2.0, 3.0, lw, 2.5), 1.25, rgba(BRAND_VIOLET, 1.0));
        } else if self.playing() {
            let lw = 34.0 + hover * 12.0;
            r.round((CX - lw / 2.0 - 4.0, 2.0, lw + 8.0, 5.0), 2.5, rgba(BRAND_VIOLET, 0.13));
            r.round((CX - lw / 2.0, 3.0, lw, 2.5), 1.25, rgba(BRAND_VIOLET, 0.9));
        } else if self.modules & 32 != 0 && hover > 0.01 {
            let lw = 8.0 + hover * 24.0;
            r.round((CX - lw / 2.0 - 3.0, 2.0, lw + 6.0, 5.0), 2.5, rgba(BRAND_VIOLET, hover * 0.12));
            r.round((CX - lw / 2.0, 3.0, lw, 2.5), 1.25, rgba(BRAND_VIOLET, hover * 0.9));
        }

        // Idle island: clock and live privacy indicators live inside the notch.
        if !self.open {
            let idle_alpha = (1.0 - smooth((h - NOTCH.1) / (PEEK.1 - NOTCH.1))).clamp(0.0, 1.0);
            if idle_alpha > 0.0 {
                r.alpha.set(idle_alpha);
                // Green dot: in use. Red dot: microphone muted. Crossed camera: camera switched off.
                let s = self.privacy_now();
                let lights = self.modules & 256 != 0;
                let marks: Vec<u32> = [
                    if s.camera_blocked || s.devices.hard_off() { Some(0) } else if lights && s.live(privacy::Kind::Camera) { Some(GREEN) } else { None },
                    if self.mic_muted { Some(RED) } else if lights && s.live(privacy::Kind::Mic) { Some(GREEN) } else { None },
                ].into_iter().flatten().collect();
                let clock = sys::capsule_clock(self.english);
                let show_clock = self.modules & 32 != 0;
                let clock_width = if show_clock { r.text_width(&clock, &r.body).max(1.0) } else { 0.0 };
                let mark_w = |m: u32| if m == 0 { 16.0 } else { 8.0 };
                let dots_width: f32 = marks.iter().map(|m| mark_w(*m) + 4.0).sum::<f32>() - if marks.is_empty() { 0.0 } else { 4.0 };
                let gap = if !marks.is_empty() && show_clock { 12.0 } else { 0.0 };
                let group_width = dots_width + gap + clock_width;
                let mut x = CX - group_width / 2.0;
                for m in &marks {
                    if *m == 0 {
                        let grey = rgba(colors.foreground, 0.62);
                        r.glyph(glyph::CAMERA, (x - 1.0, 11.0, 18.0, 20.0), false, grey);
                        r.line((x + 1.0, 27.0), (x + 15.0, 14.0), 3.2, rgba(colors.background, 1.0));
                        r.line((x + 1.0, 27.0), (x + 15.0, 14.0), 1.4, grey);
                    } else {
                        r.round((x, 17.0, 8.0, 8.0), 4.0, rgba(*m, 0.2));
                        r.round((x + 2.0, 19.0, 4.0, 4.0), 2.0, rgba(*m, 1.0));
                    }
                    x += mark_w(*m) + 4.0;
                }
                if !marks.is_empty() { x -= 4.0; }
                x += gap;
                if show_clock {
                    if self.game_mode_active {
                        r.text(&clock, &r.small, (x, 2.0, clock_width, 18.0), white, 1);
                    } else {
                        self.rolling_text(3, &clock, &r.body, (x, 7.0, clock_width, 28.0), white, 1);
                    }
                }
                if let (Some((s, _)), false) = (left, self.game_mode_active) {
                    self.rolling_text(2, &mmss(s), &r.small, (CX + NOTCH.0 / 2.0 - 84.0, 8.0, 58.0, 26.0), rgba(BRAND_VIOLET, 1.0), 2);
                } else if let (Some(s), false) = (self.upcoming(), self.game_mode_active) {
                    // A reminder within 10 minutes: its countdown, in the accent colour.
                    self.rolling_text(5, &mmss(s), &r.small, (CX + NOTCH.0 / 2.0 - 84.0, 8.0, 58.0, 26.0), rgba(accent, 1.0), 2);
                }
                if self.game_mode_active {
                    let mut live = Vec::new();
                    if self.modules & 1 != 0 { live.push(format!("CPU {:.0}%", self.stats.cpu * 100.0)); }
                    if self.modules & 2 != 0 { live.push(format!("RAM {:.0}%", self.stats.ram * 100.0)); }
                    if self.modules & 4 != 0 {
                        if let Some(gpu) = *self.gpu_usage.lock().unwrap() { live.push(format!("GPU {:.0}%", gpu)); }
                    }
                    r.text(&live.join("  ·  "), &r.small, (CX - 126.0, 23.0, 252.0, 16.0), rgba(colors.accent, 0.96), 1);
                }
                r.alpha.set(1.0);
            }
        }

        // Aperçu : pochette, titre et artiste sur deux lignes, égaliseur à droite.
        r.alpha.set(if self.peeking { smooth((h - 18.0) / 24.0) } else { 0.0 });
        let x = CX - PEEK.0 / 2.0;
        let y = (h - PEEK.1) / 2.0;
        if let Some(o) = self.osd {
            self.draw_osd(o, x, y, colors);
        } else if self.done && !self.note_hint.is_empty() {
            r.text(&self.note, &r.body, (x + 24.0, y + 8.0, PEEK.0 - 48.0, 22.0), white, 1);
            r.text(&self.note_hint, &r.tiny, (x + 24.0, y + 30.0, PEEK.0 - 48.0, 16.0), rgba(accent, 1.0), 1);
        } else if self.done {
            r.text(&self.note, &r.body, (x + 24.0, y, PEEK.0 - 48.0, PEEK.1), white, 1);
        } else if let Some(t) = &self.track {
            self.art((x + 18.0, y + 13.0, 30.0, 30.0), 8.0);
            r.text(clean_title(&t.title), &r.small, (x + 58.0, y + 11.0, PEEK.0 - 116.0, 18.0), white, 0);
            r.text(&t.artist, &r.tiny, (x + 58.0, y + 28.0, PEEK.0 - 116.0, 16.0), dim, 0);
            self.equalizer(x + PEEK.0 - 42.0, y + PEEK.1 / 2.0, accent);
        }

        // Open panel. On the GPU the content is drawn on its own layer, then placed with fade, scale, blur and a
        // top-to-bottom reveal (rows arrive one after the other); a page change slides the old view out.
        let a = smooth(openness * 1.5 - 0.45);
        let gpu = r.is_gpu();
        let key = self.view_key();
        let (old_depth, old_id) = self.view.get();
        if key != (old_depth, old_id) {
            self.view.set(key);
            if gpu && a > 0.85 && !self.reduced() && old_id != u32::MAX {
                let dir = if key.0 != old_depth { (key.0 as f32 - old_depth as f32).signum() } else if key.1 >= old_id { 1.0 } else { -1.0 };
                r.keep_layer();
                self.transition.set(Some((self.clock.get(), dir)));
            } else {
                self.transition.set(None);
            }
        }
        if a > 0.0 {
            let clip = (CX - w / 2.0, 0.0, w, h);
            // Clips belong to the drawing context: none may be pushed while the target changes.
            if gpu {
                r.unclip();
            }
            if gpu && r.begin_layer() {
                r.clip(clip);
                r.alpha.set(1.0);
                self.draw_content(colors, 1.0);
                r.unclip();
                r.end_layer();
                r.clip(clip);
                let motion = !self.reduced();
                let mut layer = render::Composite {
                    opacity: a,
                    scale: if motion { 0.94 + 0.06 * a } else { 1.0 },
                    center: (CX, 12.0),
                    offset: (0.0, 0.0),
                    blur: if motion { (1.0 - a).powf(1.5) * 7.0 } else { 0.0 },
                    reveal: (motion && a < 0.999).then(|| (-40.0 + a * (h + 200.0), 140.0)),
                };
                if let Some((t, dir)) = self.transition_progress() {
                    let out = render::Composite { opacity: a * (1.0 - t * 1.6).max(0.0), offset: (-dir * 30.0 * t, 0.0), blur: 4.0 * t, reveal: None, ..layer };
                    r.composite(true, &out);
                    layer.opacity *= t;
                    layer.offset.0 = dir * 30.0 * (1.0 - t);
                }
                r.composite(false, &layer);
            } else {
                if gpu {
                    r.clip(clip);
                }
                r.alpha.set(a);
                let shift = windows::Foundation::Numerics::Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: (a - 1.0) * 10.0 };
                r.rt.SetTransform(&shift);
                self.draw_content(colors, a);
                r.rt.SetTransform(&render::IDENTITY);
            }
            self.draw_flight(h, colors);
            if a > 0.95 {
                self.draw_focus(colors);
            }
        }
        r.rt.PopAxisAlignedClip();
        if !self.open || a < 0.5 {
            self.hot.set(false);
        }
        r.finish(hwnd);
    }

    fn click(&mut self, hwnd: HWND) {
        if !self.open && self.shot_peek.is_some() && self.shot_peek == self.peek && self.peek.is_some_and(|e| Instant::now() < e) {
            self.shot_peek = None;
            self.peek = None;
            if let Some(p) = &self.last_shot { more::open_path(p); }
            return;
        }
        if !self.open {
            self.open_panel();
            return;
        }
        if self.editor.is_some() {
            self.click_editor();
            return;
        }
        if self.click_toast() {
            return;
        }
        if self.settings_open {
            self.click_settings(hwnd);
            return;
        }
        if self.page != ContentPage::Home && inside(PAGE_BACK, self.mouse) {
            self.go(ContentPage::Home);
            return;
        }
        let m = self.mouse;
        match self.page {
            ContentPage::Home => self.click_home(),
            ContentPage::Lyrics => {
                let synced = self.lyr.as_ref().is_some_and(|l| l.synced && !l.lines.is_empty());
                if synced && inside(OFFSET_MINUS, m) { self.lyr_offset = (self.lyr_offset - 0.5).max(-30.0); self.save_lyr_offset(); }
                else if synced && inside(OFFSET_PLUS, m) { self.lyr_offset = (self.lyr_offset + 0.5).min(30.0); self.save_lyr_offset(); }
                else if (self.lyr_has_rom || self.lyr_reading_missing) && inside(ROMAN_BTN, m) {
                    self.lyr_roman = !self.lyr_roman;
                    extra::save_flag("lyr-roman", self.lyr_roman);
                    if self.lyr_roman && self.lyr_reading_missing {
                        let en = self.english;
                        let text = if en { "Kanji need Japanese installed in Windows" } else { "Les kanji demandent le japonais dans Windows" };
                        let label = if en { "Language settings" } else { "Réglages de langue" };
                        self.show_toast(text.to_owned(), vec![(label.to_owned(), ToastAction::LanguageSettings)], 10);
                    }
                } else if synced {
                    // Clic sur une ligne : on saute à ce moment du morceau.
                    let duration = self.track.as_ref().map_or(0.0, |t| t.duration);
                    if let (Some(i), true) = (self.lyr_hit(), duration > 0.0) {
                        if let Some(ly) = &self.lyr {
                            let _ = self.tx.send(Cmd::Seek(((ly.lines[i].t - self.lyr_offset + 0.05) / duration).clamp(0.0, 1.0)));
                        }
                        self.lyr_browse = None;
                    }
                }
            }
            ContentPage::Music => {
                let app = self.track.as_ref().map(|t| t.app.clone()).filter(|a| !a.is_empty());
                if let (Some(app), true) = (app, inside(MUSIC_MUTE, m)) {
                    let before = extra::muted_apps();
                    if !before.contains(&app) {
                        let mut list = before.clone();
                        list.push(app.clone());
                        extra::save_muted_apps(&list);
                        let name = extra::app_name(&app);
                        self.offer_undo(if self.english { format!("{name} is now ignored") } else { format!("{name} est maintenant ignoré") }, Undo::Muted(before));
                    }
                    return;
                }
                if inside(M_PREV, m) { let _ = self.tx.send(Cmd::Prev); }
                else if inside(M_PLAY, m) { let _ = self.tx.send(Cmd::Toggle); }
                else if inside(M_NEXT, m) { let _ = self.tx.send(Cmd::Next); }
                else if inside(M_SEEK, m) { let _ = self.tx.send(Cmd::Seek(((m.0 - M_PROGRESS.0) / M_PROGRESS.2).clamp(0.0, 1.0))); }
            }
            ContentPage::Weather => {
                if inside(WEATHER_CITY, m) {
                    self.begin_edit(EditKind::City, &extra::load_weather_city());
                }
            }
            ContentPage::Chat => {
                if let Some(index) = CHAT_BUTTONS.iter().position(|rect| inside(*rect, m)) { extra::open_chat_provider(index); }
            }
            ContentPage::Timer => self.click_timer(),
            ContentPage::Clipboard => {
                let len = self.clipboard.lock().unwrap().len();
                if len > 0 && inside(CLIPBOARD_CLEAR, m) {
                    let items = std::mem::take(&mut *self.clipboard.lock().unwrap());
                    self.list_scroll = 0;
                    let n = items.len();
                    self.offer_undo(if self.english { format!("{n} items cleared") } else { format!("{n} éléments effacés") }, Undo::Clipboard(items));
                } else if self.redacting() && inside(LIST_AREA, m) {
                    self.revealed = true;
                } else if let Some(row) = (0..LIST_ROWS).find(|i| inside(list_row(*i), m)) {
                    let index = self.list_scroll.min(len.saturating_sub(LIST_ROWS)) + row;
                    let text = self.clipboard.lock().unwrap().get(index).cloned();
                    if let Some(text) = text {
                        extra::write_clipboard_text(&text);
                        self.clip_copied = Some((text, Instant::now()));
                    }
                }
            }
            ContentPage::Notes => {
                let selected = self.selected_note.filter(|i| *i < self.notes.len());
                if inside(NOTES_NEW, m) {
                    self.begin_edit(EditKind::NewNote, "");
                } else if let (Some(i), true) = (selected, inside(NOTES_EDIT, m)) {
                    let current = self.notes[i].clone();
                    self.begin_edit(EditKind::EditNote(i), &current);
                } else if let (Some(i), true) = (selected, inside(NOTES_DELETE, m)) {
                    let removed = self.notes.remove(i);
                    self.selected_note = None;
                    self.list_scroll = self.list_scroll.min(self.notes.len().saturating_sub(LIST_ROWS));
                    extra::save_notes(&self.notes);
                    self.offer_undo(if self.english { "Note deleted".to_owned() } else { "Note supprimée".to_owned() }, Undo::Note(i, removed));
                } else if self.redacting() && inside(LIST_AREA, m) {
                    self.revealed = true;
                } else if let Some(row) = (0..LIST_ROWS).find(|i| inside(list_row(*i), m)) {
                    let index = self.list_scroll.min(self.notes.len().saturating_sub(LIST_ROWS)) + row;
                    if index < self.notes.len() {
                        self.selected_note = if selected == Some(index) { None } else { Some(index) };
                    }
                }
            }
            ContentPage::Calendar => {
                if inside(MONTH_PREV, m) { self.calendar_offset -= 1; self.selected_day = None; }
                else if inside(MONTH_NEXT, m) { self.calendar_offset += 1; self.selected_day = None; }
                else if self.calendar_offset != 0 && inside(CAL_TODAY, m) { self.calendar_offset = 0; self.selected_day = None; }
                else if inside(AGENDA_LINK, m) {
                    self.begin_edit(EditKind::Agenda, &extra::load_text("agenda-ics"));
                }
                else if inside(ADD_REMINDER, m) {
                    let month = sys::month_view(self.calendar_offset, self.english);
                    let picked = self.selected_day.map(|day| sys::day_number(month.year, month.month, day));
                    self.begin_edit(EditKind::Reminder(picked), "");
                } else if let Some((_, index)) = self.calendar_footer().1.filter(|(b, _)| inside(*b, m)) {
                    let removed = self.reminders.remove(index);
                    extra::save_reminders(&self.reminders);
                    self.offer_undo(if self.english { format!("“{}” cancelled", removed.title) } else { format!("« {} » annulé", removed.title) }, Undo::Reminder(removed));
                } else {
                    let month = sys::month_view(self.calendar_offset, self.english);
                    for day in 1..=month.days {
                        if inside(cal_cell(month.first_weekday as usize + day as usize - 1), m) {
                            self.selected_day = if self.selected_day == Some(day) { None } else { Some(day) };
                            break;
                        }
                    }
                }
            }
            ContentPage::System => {}
            ContentPage::Privacy => self.click_privacy(),
            ContentPage::Shelf => self.click_shelf(),
        }
    }

}

impl App {
    /// Hiding is remembered across restarts ("tray icon only").
    fn set_hidden(&mut self, hidden: bool) {
        self.hidden_by_user = hidden;
        extra::save_flag("hidden", hidden);
    }

    unsafe fn reposition_for_dpi(&mut self, hwnd: HWND, dpi: u32) {
        let dpi = dpi.max(1) as f32;
        let scale = dpi / 96.0;
        let width = (WIN_W * scale).round() as i32;
        let height = (WIN_H * scale).round() as i32;
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            let work = info.rcMonitor;
            let left = work.left + ((work.right - work.left) - width) / 2;
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, left, work.top, width, height, SWP_NOACTIVATE);
        }
        self.scale = scale;
        let _ = self.r.resize(width, height, dpi);
        self.cover = None;
        if let Some(menu) = &mut self.tray_menu {
            let menu_width = (MENU_W * scale).round() as i32;
            let menu_height = (MENU_H * scale).round() as i32;
            let _ = menu.renderer.resize(menu_width, menu_height, dpi);
            let _ = SetWindowPos(menu.hwnd, HWND_TOPMOST, 0, 0, menu_width, menu_height, SWP_NOACTIVATE);
        }
        self.draw(hwnd);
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

fn is_menu_window(hwnd: HWND) -> bool {
    APP.with(|cell| {
        let Ok(app) = cell.try_borrow() else { return false };
        app.as_ref().and_then(|app| app.tray_menu.as_ref()).is_some_and(|menu| menu.hwnd == hwnd)
    })
}

unsafe extern "system" fn menu_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_LBUTTONDOWN => {
            let point = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
            with_app(|app| {
                let point = (point.0 / app.scale, point.1 / app.scale);
                if let Some(MenuHit::Slider(k)) = app.tray_menu.as_ref().and_then(|menu| menu.hit(point)) {
                    app.menu_drag = Some(k);
                    app.menu_slide(point.0);
                }
            });
        }
        WM_TIMER => with_app(|app| {
            let done = app.tray_menu.as_ref().map_or(true, |menu| menu.shown.elapsed().as_secs_f32() * 1000.0 > menu::MENU_OPEN_MS + 40.0);
            if done {
                let _ = KillTimer(hwnd, 1);
            }
            app.draw_tray_menu();
        }),
        WM_MOUSEMOVE => {
            let point = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
            with_app(|app| {
                let point = (point.0 / app.scale, point.1 / app.scale);
                if app.menu_drag.is_some() {
                    app.menu_slide(point.0);
                    return;
                }
                if let Some(menu) = app.tray_menu.as_mut().filter(|menu| menu.hwnd == hwnd) {
                    if !menu.tracking {
                        menu.tracking = true;
                        let mut tracking = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                        let _ = TrackMouseEvent(&mut tracking);
                    }
                }
                app.menu_mouse_move(hwnd, point);
            });
        }
        WM_MOUSELEAVE => with_app(|app| {
            if let Some(menu) = app.tray_menu.as_mut().filter(|menu| menu.hwnd == hwnd) {
                menu.tracking = false;
                menu.hover = None;
            }
            app.draw_tray_menu();
        }),
        WM_LBUTTONUP => {
            let point = ((lp.0 & 0xffff) as i16 as f32, ((lp.0 >> 16) & 0xffff) as i16 as f32);
            with_app(|app| {
                let point = (point.0 / app.scale, point.1 / app.scale);
                if app.menu_drag.take().is_some() {
                    app.draw_tray_menu();
                    return;
                }
                let hit = app.tray_menu.as_ref().and_then(|menu| menu.hit(point));
                app.activate_menu_hit(hit);
            });
        }
        WM_RBUTTONUP => with_app(|app| app.close_tray_menu()),
        WM_KEYDOWN if wp.0 as u32 == VK_ESCAPE.0 as u32 => with_app(|app| app.close_tray_menu()),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_CAPTURECHANGED => with_app(|app| {
            if let Some(menu) = &app.tray_menu {
                let _ = ShowWindow(menu.hwnd, SW_HIDE);
            }
        }),
        WM_DESTROY => return LRESULT(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if is_menu_window(hwnd) {
        return menu_wndproc(hwnd, msg, wp, lp);
    }
    // Explorer a redémarré : on remet l'icône près de l'horloge.
    if msg != 0 && msg == TASKBAR_MSG.load(Ordering::Relaxed) {
        extra::add_tray(hwnd);
        return LRESULT(0);
    }
    match msg {
        WM_DPICHANGED | WM_DISPLAYCHANGE => with_app(|app| app.reposition_for_dpi(hwnd, GetDpiForWindow(hwnd))),
        WM_TIMER => with_app(|a| {
            if wp.0 == TICK {
                return a.tick(hwnd);
            }
            let _ = KillTimer(hwnd, wp.0);
            if wp.0 == T_OPEN || a.pinned || a.keep_open() {
                a.open_panel();
            } else {
                a.open = false;
                a.settings_open = false;
                a.settings_tab = 0;
            }
            a.hover.target = 0.0;
            if a.open {
                a.peek = None;
                a.stats.refresh();
            }
            a.retarget();
        }),
        WM_LBUTTONDOWN => with_app(|a| {
            let point = ((lp.0 & 0xffff) as i16 as f32 / a.scale, ((lp.0 >> 16) & 0xffff) as i16 as f32 / a.scale);
            if a.open {
                if let Some(f) = a.seek_bar().filter(|(_, hit)| inside(*hit, point)).and_then(|_| a.seek_fraction(point.0)) {
                    // Press on the seek bar: the knob follows the pointer, the seek is sent on release.
                    a.scrub = Some(f);
                    a.mouse = point;
                    let _ = SetCapture(hwnd);
                    a.draw(hwnd);
                    return;
                }
                a.press_at = point;
                a.press.target = 1.0;
                a.shelf_press = a.shelf_row_at(point).map(|i| (i, point));
            }
            if !a.open && inside((CX - NOTCH.0 / 2.0, 0.0, NOTCH.0, NOTCH.1), point) {
                let mut cursor = POINT::default();
                let mut rect = RECT::default();
                if GetCursorPos(&mut cursor).is_ok() && GetWindowRect(hwnd, &mut rect).is_ok() {
                    a.dragging = true;
                    a.drag_moved = false;
                    a.drag_flicked = false;
                    a.drag_origin = (cursor.x, cursor.y);
                    a.window_origin = (rect.left, rect.top);
                    let _ = KillTimer(hwnd, T_OPEN);
                    let _ = SetCapture(hwnd);
                }
            }
        }),
        WM_MOUSEMOVE => with_app(|a| {
            a.mouse = ((lp.0 & 0xffff) as i16 as f32 / a.scale, ((lp.0 >> 16) & 0xffff) as i16 as f32 / a.scale);
            if a.scrub.is_some() {
                match a.seek_fraction(a.mouse.0) {
                    Some(f) => a.scrub = Some(f),
                    // The page changed under the drag: drop it.
                    None => { a.scrub = None; if GetCapture() == hwnd { let _ = ReleaseCapture(); } }
                }
                if !a.animating() { a.draw(hwnd); }
                return;
            }
            if let Some((i, p0)) = a.shelf_press {
                if (a.mouse.0 - p0.0).abs() + (a.mouse.1 - p0.1).abs() > 8.0 && GetKeyState(VK_LBUTTON.0 as i32) < 0 {
                    a.shelf_press = None;
                    a.drag_request = a.shelf.get(i).cloned();
                    let _ = PostMessageW(hwnd, WM_SHELF_DRAG, WPARAM(0), LPARAM(0));
                }
            }
            if a.dragging {
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() {
                    let dx = cursor.x - a.drag_origin.0;
                    let dy = cursor.y - a.drag_origin.1;
                    if dx.abs() > 4 || dy.abs() > 4 { a.drag_moved = true; }
                    if a.drag_moved && !a.drag_flicked {
                        if dy < -80 {
                            a.drag_flicked = true;
                            a.set_hidden(true);
                            a.visible = false;
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        } else {
                            let _ = SetWindowPos(hwnd, HWND_TOPMOST, a.window_origin.0 + dx, a.window_origin.1 + dy, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                        }
                    }
                }
                return;
            }
            if !a.tracking {
                a.tracking = true;
                a.hover.target = if a.open { 0.0 } else { 1.0 };
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                let _ = KillTimer(hwnd, T_CLOSE);
                if !a.open {
                    // L’ouverture au survol suit le réglage de vitesse.
                    let delay = match a.animation_speed { 0 => 240, 2 => 85, _ => 150 };
                    SetTimer(hwnd, T_OPEN, delay, None);
                }
            }
            a.update_dock_hover();
            if a.open && !a.animating() {
                a.draw(hwnd);
            }
        }),
        WM_MOUSELEAVE => with_app(|a| {
            if a.dragging || a.scrub.is_some() { return; }
            a.tracking = false;
            a.mouse = (-1.0, -1.0);
            a.hover.target = 0.0;
            a.press.target = 0.0;
            a.update_dock_hover();
            let _ = KillTimer(hwnd, T_OPEN);
            // A short grace period, so brushing past the edge does not close the panel; none while typing.
            if !a.keep_open() {
                SetTimer(hwnd, T_CLOSE, a.close_delay(), None);
            }
        }),
        WM_LBUTTONUP => with_app(|a| {
            a.press.target = 0.0;
            a.shelf_press = None;
            if let Some(f) = a.scrub.take() {
                let _ = a.tx.send(Cmd::Seek(f));
                a.seek_hold = Some((f, Instant::now()));
                if GetCapture() == hwnd { let _ = ReleaseCapture(); }
                // Released outside the island: it closes as if the pointer had just left.
                let mut cursor = POINT::default();
                if GetCursorPos(&mut cursor).is_ok() && WindowFromPoint(cursor) != hwnd {
                    let _ = PostMessageW(hwnd, WM_MOUSELEAVE, WPARAM(0), LPARAM(0));
                }
                a.draw(hwnd);
                return;
            }
            if a.dragging {
                let moved = a.drag_moved;
                let flicked = a.drag_flicked;
                a.dragging = false;
                a.drag_moved = false;
                a.drag_flicked = false;
                if GetCapture() == hwnd { let _ = ReleaseCapture(); }
                if !moved && !flicked { a.click(hwnd); a.retarget(); a.draw(hwnd); }
            } else {
                a.click(hwnd);
                a.retarget();
                a.update_dock_hover();
                a.draw(hwnd);
            }
        }),
        // The island never steals focus, except while the inline editor is open.
        WM_MOUSEACTIVATE => {
            let mut editing = false;
            with_app(|a| editing = (a.editor.is_some() || a.keyboard) && a.open);
            return LRESULT(if editing { MA_ACTIVATE } else { MA_NOACTIVATE } as isize);
        }
        WM_ACTIVATE => {
            let active = (wp.0 & 0xffff) as u32 != WA_INACTIVE;
            with_app(|a| {
                a.editor_focus = active && a.editor.is_some();
                if !active { a.stop_keyboard(); }
                if !active && !a.tracking && !a.pinned {
                    // Clicked elsewhere: the draft stays, the panel closes.
                    SetTimer(hwnd, T_CLOSE, a.close_delay(), None);
                }
                a.draw(hwnd);
            });
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_SETFOCUS => with_app(|a| a.editor_focus = a.editor.is_some()),
        WM_KILLFOCUS => with_app(|a| { a.editor_focus = false; a.draw(hwnd); }),
        WM_KEYDOWN => {
            let mut handled = false;
            let ctrl = GetKeyState(VK_CONTROL.0 as i32) < 0;
            let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
            with_app(|a| {
                if a.editor.is_some() {
                    handled = a.edit_key(wp.0 as u16, ctrl);
                    a.retarget();
                    a.draw(hwnd);
                } else if a.keyboard_key(hwnd, wp.0 as u16, shift) {
                    handled = true;
                    a.draw(hwnd);
                }
            });
            if !handled { return DefWindowProcW(hwnd, msg, wp, lp); }
        }
        WM_CHAR => with_app(|a| {
            if a.editor.is_none() { return; }
            let unit = wp.0 as u16;
            let c = match unit {
                0xd800..=0xdbff => { a.high_surrogate = Some(unit); return; }
                0xdc00..=0xdfff => a.high_surrogate.take().and_then(|hi| char::decode_utf16([hi, unit]).next()?.ok()),
                _ => char::from_u32(unit as u32),
            };
            if let Some(c) = c.filter(|c| !c.is_control()) {
                a.edit_insert(&c.to_string());
                a.draw(hwnd);
            }
        }),
        WM_IME_STARTCOMPOSITION => {
            with_app(|a| a.place_ime(hwnd));
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        // Alt+F4 while typing must not quit the app.
        WM_SYSKEYDOWN if wp.0 as u16 == VK_F4.0 => {}
        // Hand cursor over anything clickable in the open panel.
        WM_SETCURSOR => {
            let mut hand = false;
            with_app(|a| hand = a.open && !a.dragging && a.hot.get());
            if hand && (lp.0 & 0xffff) as u32 == HTCLIENT {
                if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(cursor);
                    return LRESULT(1);
                }
            }
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_HOTKEY => with_app(|a| {
            match wp.0 as i32 {
                hotkeys::MIC => a.toggle_mic(),
                hotkeys::CAMERA => a.toggle_camera(),
                hotkeys::NOTE => {
                    a.open_panel();
                    a.peek = None;
                    a.settings_open = false;
                    a.go(ContentPage::Notes);
                    a.begin_edit(EditKind::NewNote, "");
                }
                hotkeys::KEYBOARD => a.start_keyboard(),
                _ => {
                    let hidden = !a.hidden_by_user;
                    a.set_hidden(hidden);
                }
            }
            a.tick(hwnd);
        }),
        privacy::WM_PRIVACY | watch::WM_WATCH => with_app(|a| a.tick(hwnd)),
        // Drag a shelf file out: DoDragDrop runs its own message loop, so it must run outside with_app.
        WM_SHELF_DRAG => {
            let mut path = None;
            with_app(|a| {
                path = a.drag_request.take();
                a.dragging_out = path.is_some();
                a.press.target = 0.0;
            });
            if let Some(p) = path {
                let dropped = shelf::drag_out(&[p]);
                with_app(|a| {
                    a.dragging_out = false;
                    if dropped {
                        a.show_toast(if a.english { "Dropped".to_owned() } else { "Déposé".to_owned() }, Vec::new(), 2);
                    }
                    a.retarget();
                    a.draw(hwnd);
                });
            }
        }
        WM_MOUSEWHEEL => {
            let delta = (wp.0 >> 16) as i16;
            let mut handled = false;
            // Sur la page des paroles, la molette fait défiler le texte (retour automatique après 3 s).
            with_app(|a| {
                let len = a.lyr.as_ref().map_or(0, |l| l.lines.len());
                if a.page == ContentPage::Lyrics && a.open && !a.settings_open && len > 0 && inside(LYR_AREA, a.mouse) {
                    handled = true;
                    a.lyr_scroll.target = (a.lyr_scroll.target - delta as f32 / 120.0).clamp(0.0, (len - 1) as f32);
                    a.lyr_slow.target = a.lyr_scroll.target;
                    a.lyr_browse = Some(Instant::now());
                    a.retarget();
                    a.draw(hwnd);
                    return;
                }
                if !a.open || a.settings_open { return; }
                // Notes / clipboard: the wheel scrolls the list.
                if matches!(a.page, ContentPage::Notes | ContentPage::Clipboard | ContentPage::Shelf) && inside(LIST_AREA, a.mouse) {
                    let len = match a.page { ContentPage::Notes => a.notes.len(), ContentPage::Shelf => a.shelf.len(), _ => a.clipboard.lock().unwrap().len() };
                    let max = len.saturating_sub(LIST_ROWS);
                    a.list_scroll = if delta > 0 { a.list_scroll.min(max).saturating_sub(1) } else { (a.list_scroll + 1).min(max) };
                    handled = true;
                    a.draw(hwnd);
                } else if a.page == ContentPage::Calendar && a.mouse.1 > 48.0 {
                    // Calendar: the wheel flips months.
                    a.calendar_offset += if delta > 0 { -1 } else { 1 };
                    a.selected_day = None;
                    handled = true;
                    a.draw(hwnd);
                }
            });
            if !handled {
                let key = if delta > 0 { VK_VOLUME_UP } else { VK_VOLUME_DOWN };
                press(key);
            }
        }
        WM_MBUTTONUP => press(VK_VOLUME_MUTE),
        WM_DROPFILES => {
            let drop = HDROP(wp.0 as *mut _);
            let count = DragQueryFileW(drop, u32::MAX, None);
            let mut files = Vec::new();
            for i in 0..count.min(64) {
                let mut buf = [0u16; 1024];
                let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
                if n > 0 { files.push(PathBuf::from(String::from_utf16_lossy(&buf[..n]))); }
            }
            DragFinish(drop);
            with_app(|a| {
                // A file dragged out of the shelf and let go over the island itself: nothing to do.
                if a.dragging_out || files.is_empty() { return; }
                a.drop_files(files);
                a.retarget();
                SetTimer(hwnd, T_CLOSE, 8000, None);
            });
        }
        // Clic droit : menu Rusty Island ; clic gauche sur l’icône : afficher/masquer l’encoche.
        WM_RBUTTONUP => with_app(|app| {
            if app.open && app.editor.is_some() {
                return;
            }
            // Clic droit sur une ligne de paroles : copie la ligne.
            if app.page == ContentPage::Lyrics && app.open && !app.settings_open {
                if let Some(i) = app.lyr_hit() {
                    let text = app.lyr.as_ref().map(|l| l.lines[i].text.clone()).unwrap_or_default();
                    if !text.is_empty() {
                        extra::write_clipboard_text(&text);
                        app.lyr_copied = Some((i, Instant::now()));
                        app.draw(hwnd);
                        return;
                    }
                }
            }
            if app.open {
                if app.settings_open {
                    app.settings_open = false;
                    app.settings_tab = 0;
                    app.draw(hwnd);
                    return;
                }
                if app.page != ContentPage::Home {
                    // Right-click anywhere on a page goes back to Home.
                    app.go(ContentPage::Home);
                    app.draw(hwnd);
                    return;
                }
                let over_song = inside(app.title_box(), app.mouse) || inside(app.art_rect(), app.mouse);
                if let (true, Some(t)) = (over_song, app.track.clone()) {
                    let song = if t.artist.is_empty() { t.title.clone() } else { format!("{} – {}", t.title, t.artist) };
                    extra::write_clipboard_text(&song);
                    let msg = if app.english { format!("Copied “{song}”") } else { format!("Copié : « {song} »") };
                    app.show_toast(msg, Vec::new(), 3);
                    app.draw(hwnd);
                    return;
                }
            }
            if let Err(error) = app.show_tray_menu() {
                app.note = if app.english { format!("Menu unavailable: {error}") } else { format!("Menu indisponible : {error}") };
                app.done = true;
                app.retarget();
                app.draw(hwnd);
            }
        }),
        WM_APP => match lp.0 as u32 {
            WM_RBUTTONUP => with_app(|app| {
                if let Err(error) = app.show_tray_menu() {
                    app.note = if app.english { format!("Menu unavailable: {error}") } else { format!("Menu indisponible : {error}") };
                    app.done = true;
                    app.retarget();
                    app.draw(hwnd);
                }
            }),
            WM_LBUTTONUP => with_app(|app| {
                let hidden = !app.hidden_by_user;
                app.set_hidden(hidden);
                app.tick(hwnd);
            }),
            _ => return LRESULT(0),
        },
        WM_DESTROY => {
            with_app(|app| app.close_tray_menu());
            extra::remove_tray(hwnd);
            PostQuitMessage(0);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn main() -> Result<()> {
    // Elevated helper started by the Privacy page: switches the cameras in Device Manager, then exits.
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 3 && args[1] == "--camera-device" {
        std::process::exit(privacy::device_helper(args[2] == "on"));
    }
    if args.len() == 2 && args[1] == "--diagnose" {
        std::process::exit(diag::run() as i32);
    }
    log::install_panic_hook();
    log::info(&format!("start {}", env!("CARGO_PKG_VERSION")));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Drag and drop out of the shelf, and copying files, need OLE on this thread.
        let _ = windows::Win32::System::Ole::OleInitialize(None);
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("Rusty IslandWindow");
        // La nouvelle instance remplace l'ancienne.
        if let Ok(old) = FindWindowW(class, None) {
            let _ = PostMessageW(old, WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        // The logo built into ilot.exe (build.rs), for the taskbar, Alt+Tab and Task Manager.
        let logo = LoadIconW(instance, PCWSTR(1 as _)).unwrap_or_default();
        let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: logo, lpszClassName: class, ..Default::default() };
        RegisterClassW(&wc);
        let menu_class = w!("Rusty IslandMenuWindow");
        let menu_wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: instance, hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: logo, lpszClassName: menu_class, ..Default::default() };
        RegisterClassW(&menu_wc);
        let initial_dpi = GetDpiForSystem().max(1) as f32;
        let initial_scale = initial_dpi / 96.0;
        let (initial_w, initial_h) = ((WIN_W * initial_scale).round() as i32, (WIN_H * initial_scale).round() as i32);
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
        let (x, y) = selected.map_or(((GetSystemMetrics(SM_CXSCREEN) - initial_w) / 2, 0), |m| (m.left + (m.width - initial_w) / 2, m.top));
        // GPU first: the window has no redirection bitmap and DirectComposition shows the swap chain.
        // Without a usable GPU path, the classic layered window drawn on the CPU.
        let create = |style: WINDOW_EX_STYLE| CreateWindowExW(
            style | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class, w!("Rusty Island"), WS_POPUP, x, y, initial_w, initial_h, None, None, instance, None,
        );
        let place = |hwnd: HWND| {
            let dpi = GetDpiForWindow(hwnd).max(1) as f32;
            let scale = dpi / 96.0;
            let (pw, ph) = ((WIN_W * scale).round() as i32, (WIN_H * scale).round() as i32);
            let (x, y) = selected.map_or(((GetSystemMetrics(SM_CXSCREEN) - pw) / 2, 0), |m| (m.left + (m.width - pw) / 2, m.top));
            let _ = SetWindowPos(hwnd, HWND_TOPMOST, x, y, pw, ph, SWP_NOACTIVATE);
            (dpi, scale, pw, ph)
        };
        let gpu = if std::env::var_os("RUSTY_CPU").is_some() { None } else {
            create(WS_EX_NOREDIRECTIONBITMAP).ok().and_then(|hwnd| {
                let (dpi, scale, pw, ph) = place(hwnd);
                match Renderer::new_gpu(hwnd, pw, ph, dpi) {
                    Ok(r) => Some((hwnd, r, dpi, scale)),
                    Err(e) => { log::warn(&format!("GPU drawing unavailable, using the CPU: {}", e.message())); let _ = DestroyWindow(hwnd); None }
                }
            })
        };
        let (hwnd, renderer, scale) = match gpu {
            Some((hwnd, r, _, scale)) => (hwnd, r, scale),
            None => {
                let hwnd = create(WS_EX_LAYERED)?;
                let (dpi, scale, pw, ph) = place(hwnd);
                (hwnd, Renderer::new(pw, ph, dpi)?, scale)
            }
        };

        let shared: Shared = Default::default();
        let (tx, rx) = channel();
        let s = shared.clone();
        std::thread::spawn(move || media::run(s, rx));

        let modules = extra::load_modules();
        let _ = extra::load_english();
        TASKBAR_MSG.store(RegisterWindowMessageW(w!("TaskbarCreated")), Ordering::Relaxed);
        let weather: Arc<Mutex<Option<extra::Weather>>> = Arc::new(Mutex::new(None));
        let weather_worker = weather.clone();
        std::thread::spawn(move || {
            let mut last_request: Option<(String, bool)> = None;
            let mut last_fetch = Instant::now() - Duration::from_secs(30 * 60);
            loop {
                if extra::modules() & 8 != 0 {
                    let city = extra::load_weather_city();
                    let english = extra::english_now();
                    let key = (city.clone(), english);
                    if last_request.as_ref() != Some(&key) || last_fetch.elapsed() >= Duration::from_secs(20 * 60) {
                        *weather_worker.lock().unwrap() = Some(extra::Weather {
                            city: city.clone(),
                            condition: if english { "Loading…".into() } else { "Chargement…".into() },
                            ..extra::Weather::default()
                        });
                        *weather_worker.lock().unwrap() = Some(extra::fetch_weather(&city, english).unwrap_or_else(|| extra::Weather {
                            city: city.clone(),
                            condition: if english { "Weather unavailable".into() } else { "Météo indisponible".into() },
                            ..extra::Weather::default()
                        }));
                        last_request = Some(key);
                        last_fetch = Instant::now();
                    }
                } else {
                    *weather_worker.lock().unwrap() = None;
                    last_request = None;
                }
                std::thread::sleep(Duration::from_secs(2));
            }
        });
        // Camera and microphone use: Windows signals registry changes, so indicators and alerts are immediate.
        privacy::KEEP_HISTORY.store(extra::load_flag("privacy-keep", false), Ordering::Relaxed);
        let signals = watch::start(hwnd.0 as isize);
        let agenda = calendar::start();
        let privacy_seen_at_start = privacy::snapshot();
        let privacy_status = Arc::new(Mutex::new(privacy_seen_at_start.clone()));
        {
            let status = privacy_status.clone();
            let window = hwnd.0 as isize;
            std::thread::spawn(move || privacy::watch(status, window));
        }
        let gpu_usage: Arc<Mutex<Option<f32>>> = Arc::new(Mutex::new(None));
        let gpu_worker = gpu_usage.clone();
        std::thread::spawn(move || loop {
            *gpu_worker.lock().unwrap() = if extra::modules() & 4 != 0 { extra::gpu_usage() } else { None };
            std::thread::sleep(Duration::from_secs(5));
        });
        let clipboard: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let clipboard_worker = clipboard.clone();
        std::thread::spawn(move || {
            let mut last = String::new();
            loop {
                if let Some(text) = extra::clipboard_text() {
                    if text != last {
                        last = text.clone();
                        let mut history = clipboard_worker.lock().unwrap();
                        // Copying an entry again moves it to the top instead of duplicating it.
                        history.retain(|item| item != &text);
                        history.insert(0, text);
                        history.truncate(30);
                    }
                }
                std::thread::sleep(Duration::from_millis(900));
            }
        });

        // Updates: a version check against GitHub at most once a week, a minute after start (no download).
        let update_state: Arc<Mutex<Option<update::Outcome>>> = Arc::new(Mutex::new(None));
        {
            let today = (sys::unix_now() / 86_400) as i64;
            let last: i64 = extra::load_text("update-last").parse().unwrap_or(0);
            if extra::load_flag("update-auto", true) && !extra::packaged() && today >= last + 7 {
                extra::save_text("update-last", &today.to_string());
                let out = update_state.clone();
                let window = hwnd.0 as isize;
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(60));
                    update::check(out, window);
                });
            }
        }
        let reopen_home = extra::load_flag("reopen-home", false);
        let app = App {
            r: renderer,
            scale,
            w: Spring { x: 8.0, ..Spring::new(NOTCH.0) },
            h: Spring { x: 1.0, ..Spring::new(NOTCH.1) },
            hover: Spring::unit(0.0),
            spring: (0.46, 0.78),
            open: false,
            tracking: false,
            mouse: (-1.0, -1.0),
            dragging: false,
            drag_moved: false,
            drag_flicked: false,
            drag_origin: (0, 0),
            window_origin: (0, 0),
            peek: None,
            done: false,
            note: String::new(),
            dynamic: extra::load_dynamic(),
            quiet: extra::load_quiet(),
            screen,
            settings_open: false,
            english: extra::load_english(),
            theme: extra::load_theme(),
            download_dir: extra::load_download_dir(),
            animation_speed: extra::load_animation_speed(),
            modules,
            weather,
            lyrics: Arc::new(Mutex::new(None)),
            lyrics_ready: Arc::new(Mutex::new(false)),
            lyric_generation: Arc::new(AtomicU64::new(0)),
            lyrics_key: None,
            lyric_line: String::new(),
            previous_lyric: String::new(),
            lyric_changed: Instant::now(),
            lyric_width: 0.0,
            lyr: None,
            lyr_w: Vec::new(),
            lyr_scroll: Spring::unit(0.0),
            lyr_offset: 0.0,
            lyr_roman: extra::load_flag("lyr-roman", false),
            lyr_has_rom: false,
            lyr_rom: Vec::new(),
            lyr_rom_w: Vec::new(),
            lyr_slow: Spring::unit(0.0),
            lyr_step: Spring::new(LYR_STEP),
            lyr_browse: None,
            lyr_copied: None,
            glow: [(ACCENT >> 16 & 255) as f32, (ACCENT >> 8 & 255) as f32, (ACCENT & 255) as f32],
            privacy_seen: privacy_seen_at_start,
            privacy: privacy_status,
            device_outcome: Arc::new(Mutex::new(None)),
            device_busy: false,
            mic: None,
            mic_checked: Instant::now() - Duration::from_secs(60),
            mic_muted: false,
            mics_ours: Vec::new(),
            mirror: None,
            mirror_bitmap: RefCell::new(None),
            privacy_alerts: extra::load_flag("privacy-alerts", true),
            privacy_redact: extra::load_flag("privacy-redact", true),
            privacy_capture: extra::load_flag("privacy-capture", false),
            revealed: false,
            alerts_from: Instant::now() + Duration::from_secs(4),
            gpu_usage,
            gpu_history: std::collections::VecDeque::with_capacity(60),
            last_gpu_sample: Instant::now(),
            page: if reopen_home { ContentPage::Home } else { ContentPage::from_key(&extra::load_text("last-page")).unwrap_or(ContentPage::Home) },
            calendar_offset: 0,
            selected_day: None,
            reminders: extra::load_reminders(),
            startup: extra::autostart(),
            hwnd,
            tray_menu: None,
            pinned: false,
            source: None,
            job: Default::default(),
            peeking: false,
            visible: true,
            hidden_by_user: extra::load_flag("hidden", false),
            game_mode_active: false,
            media: shared,
            tx,
            track: None,
            title_width: 0.0,
            title_scroll_epoch: Instant::now(),
            lyric_scroll_epoch: Instant::now(),
            cover: None,
            cover_old: None,
            cover_at: Instant::now(),
            art_aspect: Spring { eps: 0.001, ..Spring::new(1.0) },
            seek_hover: Spring::unit(0.0),
            bar: Spring::unit(0.0),
            scrub: None,
            seek_hold: None,
            lyric_dim: false,
            stats: Default::default(),
            timer: None,
            timer_mode: TimerMode::Countdown,
            timer_paused: None,
            pomodoro_focus: true,
            pomodoro_cycles: 0,
            stopwatch_started: None,
            stopwatch_elapsed: Duration::ZERO,
            dnd_until: None,
            clipboard,
            notes: extra::load_notes(),
            selected_note: None,
            frame_at: None,
            clock: std::cell::Cell::new(now_seconds()),
            in_frame: std::cell::Cell::new(false),
            region: std::cell::Cell::new((0, 0, 0, 0)),
            view: std::cell::Cell::new((0, u32::MAX)),
            transition: std::cell::Cell::new(None),
            flight: 0,
            press: Spring::unit(0.0),
            press_at: (-1.0, -1.0),
            dock_x: Spring::new(0.0),
            dock_on: Spring::unit(0.0),
            rolls: RefCell::new(Default::default()),
            roll_until: std::cell::Cell::new(0.0),
            meter: None,
            meter_checked: Instant::now() - Duration::from_secs(60),
            peaks: Default::default(),
            levels: [0.0; 5],
            phase: 0.0,
            hot: std::cell::Cell::new(false),
            list_scroll: 0,
            clip_copied: None,
            dnd_choice: 0,
            settings_tab: 0,
            signals: signals.clone(),
            osd: None,
            alerts: extra::load_text("alerts").parse().ok().filter(|a: &u8| *a <= 15).unwrap_or(15),
            power_mode: extra::load_text("power-mode").parse().ok().filter(|m: &u8| *m <= 2).unwrap_or(0),
            power_saving: false,
            follow_mouse: extra::load_flag("follow-mouse", false),
            hotkey_set: hotkeys::load(),
            second_zone: zones::load(),
            keep_history: extra::load_flag("privacy-keep", false),
            shelf: shelf::load(),
            shelf_press: None,
            drag_request: None,
            dragging_out: false,
            update: update_state.clone(),
            update_told: false,
            last_shot: None,
            shot_peek: None,
            keyboard: false,
            focus: 0,
            targets: RefCell::new(Vec::new()),
            agenda: agenda.clone(),
            agenda_windows: extra::load_flag("agenda-windows", true),
            meeting_seen: Vec::new(),
            meeting_link: None,
            menu_drag: None,
            editor: None,
            editor_focus: false,
            high_surrogate: None,
            toast: None,
            undo: None,
            fired: None,
            reopen_home,
            quiet_hours: extra::load_text("quiet-hours").parse().unwrap_or(0).min(2),
            call_quiet: extra::load_flag("call-quiet", false),
            peek_queue: Default::default(),
            note_hint: String::new(),
            last_preview: None,
            lyrics_roman: Arc::new(Mutex::new(None)),
            lyr_reading_missing: false,
        };
        let mut app = app;
        // First run: a three-step tour. After an update: one line about what changed.
        let version = env!("CARGO_PKG_VERSION");
        if !extra::load_flag("tour-done", false) {
            app.start_tour();
            extra::save_flag("tour-done", true);
        } else if extra::load_text("last-version") != version {
            let news = if app.english { "Rusty Island 0.12 · new tray menu, meetings from your calendar" } else { "Rusty Island 0.12 · nouveau menu, réunions de ton agenda" };
            app.peek_queue.push_back((news.to_owned(), 6));
        }
        extra::save_text("last-version", version);
        APP.with(|a| *a.borrow_mut() = Some(app));
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        DragAcceptFiles(hwnd, true);
        extra::add_tray(hwnd);
        let taken = hotkeys::register(hwnd, hotkeys::load());
        if !taken.is_empty() {
            log::warn(&format!("{} shortcut(s) already used by another app", taken.len()));
        }
        with_app(|a| a.apply_capture());
        SetTimer(hwnd, TICK, 500, None);
        with_app(|a| a.tick(hwnd));

        // Pendant une animation : une image par rafraîchissement de l'écran. Sinon : sommeil.
        let mut msg = MSG::default();
        'run: loop {
            let mut animating = false;
            with_app(|a| animating = a.animating());
            if animating {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_QUIT {
                        break 'run;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let start = Instant::now();
                let mut gpu = false;
                with_app(|a| {
                    gpu = a.r.is_gpu();
                    a.frame(hwnd);
                });
                // On the GPU, Present already waited for the refresh. Otherwise (CPU path, or a hidden window whose
                // frames are not shown) wait for the compositor, never spin.
                if (!gpu || start.elapsed() < Duration::from_micros(1500)) && DwmFlush().is_err() {
                    std::thread::sleep(Duration::from_millis(4));
                }
            } else {
                with_app(|a| a.frame_at = None);
                if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    break 'run;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        // Release the island (renderer, camera, COM objects) while Windows' libraries are still loaded:
        // left to the thread's own teardown, it ran after them and the process ended with code 2170.
        APP.with(|a| drop(a.borrow_mut().take()));
        log::info("closed");
    }
    Ok(())
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    /// Reference: tiny-step integration of x'' = -k (x - target) - c x'.
    fn integrate(x: f32, v: f32, target: f32, k: f32, c: f32, t: f32) -> (f32, f32) {
        let (mut x, mut v) = (x as f64, v as f64);
        let n = (t / 1e-5) as usize;
        for _ in 0..n {
            v += (-(k as f64) * (x - target as f64) - c as f64 * v) * 1e-5;
            x += v * 1e-5;
        }
        (x as f32, v as f32)
    }

    #[test]
    fn spring_is_exact_for_every_damping() {
        for (k, c) in [(250.0, 14.0), (250.0, 31.62), (250.0, 60.0)] {
            let mut s = Spring::new(0.0);
            s.target = 100.0;
            s.v = 40.0;
            s.step(0.12, k, c);
            let (x, v) = integrate(0.0, 40.0, 100.0, k, c, 0.12);
            assert!((s.x - x).abs() < 0.05, "k={k} c={c}: {} vs {x}", s.x);
            assert!((s.v - v).abs() < 0.5, "k={k} c={c}: v {} vs {v}", s.v);
        }
    }

    #[test]
    fn spring_does_not_depend_on_frame_rate() {
        let mut one = Spring::new(44.0);
        one.target = 270.0;
        let mut many = one;
        one.step_rd(0.1, 0.46, 0.78);
        for _ in 0..12 {
            many.step_rd(0.1 / 12.0, 0.46, 0.78);
        }
        assert!((one.x - many.x).abs() < 0.01 && (one.v - many.v).abs() < 0.1);
    }

    #[test]
    fn delayed_target_waits_then_moves_and_settles() {
        let mut s = Spring::new(44.0);
        s.retarget_after(270.0, 0.035);
        s.step_rd(0.02, 0.46, 0.78);
        assert_eq!(s.x, 44.0);
        assert_eq!(s.goal(), 270.0);
        s.step_rd(0.05, 0.46, 0.78);
        assert!(s.x > 44.0 && s.target == 270.0);
        for _ in 0..400 {
            s.step_rd(1.0 / 120.0, 0.46, 0.78);
        }
        assert!(s.settled() && s.x == 270.0);
    }

    #[test]
    fn opening_bounces_slightly_and_closing_does_not() {
        let peak = |from: f32, to: f32, damping: f32| {
            let mut s = Spring::new(from);
            s.target = to;
            let mut extreme = from;
            for _ in 0..300 {
                s.step_rd(1.0 / 144.0, 0.46, damping);
                extreme = if to > from { extreme.max(s.x) } else { extreme.min(s.x) };
            }
            extreme
        };
        let over = peak(44.0, 270.0, 0.78) - 270.0;
        assert!(over > 1.0 && over < 12.0, "overshoot {over}");
        assert!(peak(270.0, 44.0, 1.0) >= 44.0 - 0.01);
    }
}

#[cfg(test)]
mod player_tests {
    use super::*;

    #[test]
    fn video_titles_lose_trailing_hashtags() {
        assert_eq!(clean_title("Lightning Round 10 #shorts #kuyakyle #ssbu #nintendo #gaming"), "Lightning Round 10");
        assert_eq!(clean_title("Best moments | #shorts"), "Best moments");
        assert_eq!(clean_title("We're #1"), "We're #1");
        assert_eq!(clean_title("#shorts"), "#shorts");
        assert_eq!(clean_title("Bohemian Rhapsody"), "Bohemian Rhapsody");
        assert_eq!(clean_title("Song #2 #music"), "Song #2");
    }

    #[test]
    fn art_frames_follow_the_picture_shape() {
        assert_eq!(art_shape((0.0, 0.0, 500.0, 500.0)), 1.0);
        assert!((art_shape((0.0, 0.0, 1280.0, 720.0)) - 16.0 / 9.0).abs() < 1e-4);
        assert_eq!(art_shape((0.0, 0.0, 720.0, 1280.0)), 1.0);
        assert!((art_shape((0.0, 0.0, 2560.0, 1080.0)) - 16.0 / 9.0).abs() < 1e-4);
    }

    #[test]
    fn second_glow_is_a_neighbouring_hue() {
        // Orange stays warm (more red or pink), it never turns green.
        let h = hue_rotate([255.0, 140.0, 40.0], -42.0);
        assert!(h[0] > h[1] && h[0] > 150.0, "{h:?}");
        assert_eq!(hue_rotate([120.0, 80.0, 200.0], 0.0).map(f32::round), [120.0, 80.0, 200.0]);
    }
}