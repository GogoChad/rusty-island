//! Icône de notification, plein écran, démarrage auto et conversion locale (yt-dlp / ffmpeg).
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Job = Arc<Mutex<(bool, Option<String>)>>; // (en cours, message de fin)
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(0x0800_0000); // pas de fenêtre console
    c
}

pub fn autostart() -> bool {
    hidden("reg").args(["query", RUN, "/v", "Ilot"]).output().is_ok_and(|o| o.status.success())
}

pub fn set_autostart(on: bool) {
    let mut c = hidden("reg");
    if on {
        let exe = std::env::current_exe().unwrap_or_default();
        c.args(["add", RUN, "/v", "Ilot", "/d", &format!("\"{}\"", exe.display()), "/f"]);
    } else {
        c.args(["delete", RUN, "/v", "Ilot", "/f"]);
    }
    let _ = c.output();
}

fn cfg() -> std::path::PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot.cfg")
}

fn quiet_cfg() -> std::path::PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-quiet.cfg")
}

fn screen_cfg() -> std::path::PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-screen.cfg")
}

fn language_cfg() -> std::path::PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-language.cfg")
}

fn theme_cfg() -> std::path::PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-theme.cfg")
}

pub fn load_dynamic() -> bool {
    std::fs::read_to_string(cfg()).map_or(true, |s| s != "0")
}
pub fn save_dynamic(on: bool) {
    let _ = std::fs::write(cfg(), if on { "1" } else { "0" });
}

pub fn load_quiet() -> bool {
    std::fs::read_to_string(quiet_cfg()).is_ok_and(|s| s.trim() == "1")
}

pub fn save_quiet(on: bool) {
    let _ = std::fs::write(quiet_cfg(), if on { "1" } else { "0" });
}

pub fn load_screen() -> String {
    std::fs::read_to_string(screen_cfg()).unwrap_or_default().trim().to_string()
}

pub fn save_screen(device: &str) {
    let _ = std::fs::write(screen_cfg(), device);
}

pub fn load_english() -> bool {
    std::fs::read_to_string(language_cfg()).is_ok_and(|s| s.trim() == "en")
}

pub fn save_english(english: bool) {
    let _ = std::fs::write(language_cfg(), if english { "en" } else { "fr" });
}

pub fn load_theme() -> u8 {
    std::fs::read_to_string(theme_cfg()).ok().and_then(|s| s.trim().parse::<u8>().ok()).filter(|n| *n <= 2).unwrap_or(0)
}

pub fn save_theme(theme: u8) {
    let _ = std::fs::write(theme_cfg(), theme.to_string());
}

#[derive(Clone, Debug)]
pub struct Display {
    pub device: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub primary: bool,
}

/// Moniteurs Windows, avec l’écran principal en premier.
pub fn displays() -> Vec<Display> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        let out = &mut *(data.0 as *mut Vec<Display>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(monitor, &mut info.monitorInfo).as_bool() {
            let len = info.szDevice.iter().position(|c| *c == 0).unwrap_or(info.szDevice.len());
            let r = info.monitorInfo.rcMonitor;
            out.push(Display {
                device: String::from_utf16_lossy(&info.szDevice[..len]),
                left: r.left,
                top: r.top,
                width: r.right - r.left,
                primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            });
        }
        BOOL(1)
    }

    let mut out: Vec<Display> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(collect), LPARAM(&mut out as *mut _ as isize));
    }
    out.sort_by(|a, b| b.primary.cmp(&a.primary).then_with(|| a.device.cmp(&b.device)));
    out
}

/// Vrai si la fenêtre active (sans barre de titre) couvre tout son écran.
pub unsafe fn fullscreen() -> bool {
    let w = GetForegroundWindow();
    let mut class = [0u16; 32];
    let n = GetClassNameW(w, &mut class) as usize;
    let name = String::from_utf16_lossy(&class[..n]);
    if name == "Progman" || name == "WorkerW" || name == "IlotWindow" {
        return false;
    }
    let mut r = RECT::default();
    let mut m = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if GetWindowRect(w, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(w, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
        return false;
    }
    let s = m.rcMonitor;
    GetWindowLongW(w, GWL_STYLE) as u32 & WS_CAPTION.0 != WS_CAPTION.0
        && r.left <= s.left && r.top <= s.top && r.right >= s.right && r.bottom >= s.bottom
}

/// Lien YouTube présent dans le presse-papiers.
pub unsafe fn clipboard_link() -> Option<String> {
    OpenClipboard(None).ok()?;
    let text = GetClipboardData(13).ok().and_then(|h| {
        let mem = HGLOBAL(h.0);
        let p = GlobalLock(mem) as *const u16;
        if p.is_null() {
            return None;
        }
        let s = PCWSTR(p).to_string().ok();
        let _ = GlobalUnlock(mem);
        s
    });
    let _ = CloseClipboard();
    let s = text?.trim().to_string();
    ["https://www.youtube.com/", "https://youtube.com/", "https://youtu.be/", "https://music.youtube.com/"]
        .iter()
        .any(|p| s.starts_with(p))
        .then_some(s)
}

pub fn formats(src: &str) -> &'static [&'static str] {
    let ext = src.rsplit('.').next().unwrap_or("").to_lowercase();
    if src.starts_with("https://") {
        &["mp3", "mp4", "wav"]
    } else if ["png", "jpg", "jpeg", "webp", "bmp"].contains(&ext.as_str()) {
        &["png", "jpg", "webp"]
    } else {
        &["mp3", "mp4", "wav", "gif"]
    }
}

/// Outil posé à côté de l'exe, sinon cherché dans le PATH.
fn tool(name: &str) -> std::path::PathBuf {
    let local = std::env::current_exe().ok().map(|e| e.with_file_name(format!("{name}.exe")));
    local.filter(|p| p.exists()).unwrap_or_else(|| name.into())
}

pub fn convert(src: String, fmt: &'static str, job: Job, english: bool) {
    if std::mem::replace(&mut job.lock().unwrap().0, true) {
        return;
    }
    std::thread::spawn(move || {
        let mut c;
        if src.starts_with("https://") {
            c = hidden(tool("yt-dlp"));
            let downloads = Path::new(&std::env::var("USERPROFILE").unwrap_or_default()).join("Downloads");
            c.arg("--no-playlist").arg("-P").arg(downloads).args(["-o", "%(title)s.%(ext)s"]);
            if fmt == "mp4" {
                c.args(["-f", "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/b", "--merge-output-format", "mp4"]);
            } else {
                c.args(["-x", "--audio-format", fmt]);
            }
            c.arg("--").arg(&src);
        } else {
            let p = Path::new(&src);
            let stem = p.file_stem().unwrap_or_default().to_string_lossy();
            c = hidden(tool("ffmpeg"));
            c.arg("-n").arg("-i").arg(p).arg(p.with_file_name(format!("{stem}_converti.{fmt}")));
        }
        let is_url = src.starts_with("https://");
        let message = match c.output() {
            Ok(o) if o.status.success() => {
                if english { format!("{} conversion complete", fmt.to_uppercase()) } else { format!("Conversion {} terminée", fmt.to_uppercase()) }
            }
            Ok(o) => {
                let raw = String::from_utf8_lossy(&o.stderr);
                let raw = if raw.trim().is_empty() { String::from_utf8_lossy(&o.stdout) } else { raw };
                if english {
                    format!("Failed: {}", conversion_reason(&raw, o.status.code(), true))
                } else {
                    format!("Échec : {}", conversion_reason(&raw, o.status.code(), false))
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                if english {
                    if is_url { "Missing tool: install yt-dlp".into() } else { "Missing tool: install FFmpeg".into() }
                } else if is_url {
                    "Outil manquant : installe yt-dlp".into()
                } else {
                    "Outil manquant : installe FFmpeg".into()
                }
            }
            Err(e) => {
                if english { format!("Could not start conversion: {e}") } else { format!("Impossible de lancer la conversion : {e}") }
            }
        };
        *job.lock().unwrap() = (false, Some(message));
    });
}

fn conversion_reason(raw: &str, code: Option<i32>, english: bool) -> String {
    let lower = raw.to_lowercase();
    if lower.contains("could not create process with command") || lower.contains("failed to create process") {
        return if english {
            "yt-dlp could not start a helper process; update yt-dlp and check FFmpeg".into()
        } else {
            "yt-dlp ne peut pas lancer un outil auxiliaire ; mets-le à jour et vérifie FFmpeg".into()
        };
    }
    if lower.contains("file exists") || lower.contains("already exists") || lower.contains("overwrite") {
        return if english { "the output file already exists" } else { "le fichier de sortie existe déjà" }.into();
    }
    if lower.contains("permission denied") || lower.contains("access is denied") {
        return if english { "access to the destination folder was denied" } else { "accès refusé au dossier de destination" }.into();
    }
    if lower.contains("no such file or directory") || lower.contains("error opening input file") {
        return if english { "the source file could not be found or opened" } else { "fichier source introuvable ou inaccessible" }.into();
    }
    if lower.contains("ffmpeg is not installed") || lower.contains("ffmpeg not found") {
        return if english { "FFmpeg is required for this conversion" } else { "FFmpeg est requis pour cette conversion" }.into();
    }
    if lower.contains("http error 403") || lower.contains("video unavailable") || lower.contains("sign in to confirm") {
        return if english { "YouTube rejected the download; update yt-dlp" } else { "YouTube a refusé le téléchargement ; mets yt-dlp à jour" }.into();
    }
    if lower.contains("requested format is not available") {
        return if english { "this format is not available for this media" } else { "ce format n’est pas disponible pour ce média" }.into();
    }

    let detail = raw
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with("[download]"))
        .last()
        .unwrap_or("")
        .trim_start_matches("ERROR: ")
        .trim_start_matches("Error: ");
    if !detail.is_empty() {
        let compact: String = detail.chars().take(78).collect();
        return if detail.chars().count() > 78 { format!("{compact}…") } else { compact };
    }
    if english {
        format!("the process stopped (code {})", code.map_or_else(|| "unknown".into(), |n| n.to_string()))
    } else {
        format!("le programme s’est arrêté (code {})", code.map_or_else(|| "inconnu".into(), |n| n.to_string()))
    }
}

/// Lance le vérificateur de mises à jour livré avec l’installateur.
pub fn check_updates(english: bool) -> std::io::Result<()> {
    let app_path = std::env::current_exe()?;
    let script = app_path.with_file_name("CheckForUpdates.ps1");
    if !script.exists() {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "script de mise à jour absent"));
    }
    hidden("powershell.exe")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
        .arg(script)
        .args(["-Repository", "GogoChad/rusty-island", "-CurrentVersion", env!("CARGO_PKG_VERSION")])
        .arg("-AppPath")
        .arg(app_path)
        .arg("-English")
        .arg(if english { "true" } else { "false" })
        .spawn()
        .map(|_| ())
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

/// Petite icône près de l'horloge : une encoche violette.
pub unsafe fn add_tray(hwnd: HWND) {
    let mut px = [0u8; 32 * 32 * 4];
    for y in 8..22 {
        for x in 3..29 {
            if !(y > 17 && (x < 7 || x > 24)) {
                px[(y * 32 + x) * 4..][..4].copy_from_slice(&[255, 124, 139, 255]);
            }
        }
    }
    let mask = [0u8; 128];
    let mut d = icon_data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_APP;
    d.hIcon = CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), px.as_ptr()).unwrap_or_default();
    for (i, c) in "Îlot".encode_utf16().enumerate() {
        d.szTip[i] = c;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &d);
}

pub unsafe fn remove_tray(hwnd: HWND) {
    let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
}

fn append_menu_label(menu: HMENU, flags: MENU_ITEM_FLAGS, id: usize, label: &str) -> windows::core::Result<()> {
    let wide: Vec<u16> = label.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { AppendMenuW(menu, flags, id, PCWSTR(wide.as_ptr())) }
}

pub unsafe fn menu(hwnd: HWND, checks: [bool; 4], displays: &[Display], selected_screen: &str, english: bool) -> i32 {
    let Ok(m) = CreatePopupMenu() else { return 0 };
    let labels = if english {
        [
            w!("Hide in full screen / presentations"),
            w!("Keep open"),
            w!("Run at Windows startup"),
            w!("Quiet mode (hide previews)"),
        ]
    } else {
        [
            w!("Masquer en plein écran / présentation"),
            w!("Épingler ouvert"),
            w!("Lancer au démarrage de Windows"),
            w!("Mode discret (masquer les aperçus)"),
        ]
    };
    for (i, label) in labels.into_iter().enumerate() {
        let _ = AppendMenuW(m, if checks[i] { MF_CHECKED } else { MF_UNCHECKED }, i + 1, label);
    }
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
    if let Ok(screen_menu) = CreatePopupMenu() {
        for (i, display) in displays.iter().enumerate() {
            let short_name = display.device.rsplit("DISPLAY").next().unwrap_or(&display.device);
            let label = if english && display.primary {
                format!("Main display ({short_name})")
            } else if english {
                format!("Display {} ({short_name})", i + 1)
            } else if display.primary {
                format!("Écran principal ({short_name})")
            } else {
                format!("Écran {} ({short_name})", i + 1)
            };
            let flags = if display.device == selected_screen { MF_CHECKED } else { MF_UNCHECKED };
            let _ = append_menu_label(screen_menu, MF_STRING | flags, 100 + i, &label);
        }
        let screen_label = if english { w!("Choose display") } else { w!("Choisir l’écran") };
        let _ = AppendMenuW(m, MF_POPUP, screen_menu.0 as usize, screen_label);
    }
    let update_label = if english { w!("Check for updates") } else { w!("Vérifier les mises à jour") };
    let settings_label = if english { w!("Settings…") } else { w!("Réglages…") };
    let show_label = if english { w!("Show / hide") } else { w!("Afficher / masquer") };
    let quit_label = if english { w!("Quit Îlot") } else { w!("Quitter Îlot") };
    let _ = AppendMenuW(m, MF_STRING, 7, update_label);
    let _ = AppendMenuW(m, MF_STRING, 10, settings_label);
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(m, MF_STRING, 8, show_label);
    let _ = AppendMenuW(m, MF_STRING, 9, quit_label);
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let _ = SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(m, TPM_RETURNCMD, p.x, p.y, 0, hwnd, None).0;
    let _ = DestroyMenu(m);
    id
}
