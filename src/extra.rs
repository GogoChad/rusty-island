//! Icône de notification, plein écran, démarrage auto et conversion locale (yt-dlp / ffmpeg).
use std::os::windows::process::CommandExt;
use std::env;
use std::fs;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

static MODULES: AtomicU16 = AtomicU16::new(1 | 2 | 32);
static ENGLISH: AtomicBool = AtomicBool::new(false);
static CITY: Mutex<Option<String>> = Mutex::new(None);
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Job = Arc<Mutex<(bool, Option<String>)>>; // (en cours, message de fin)
#[derive(Clone, Debug)]
pub struct Reminder { pub due: i64, pub title: String, pub warned: bool }

#[derive(Clone, Debug, Default)]
pub struct WeatherHour { pub time: String, pub temperature: String, pub precipitation: String, pub condition: String }

#[derive(Clone, Debug, Default)]
pub struct Weather {
    pub city: String,
    pub temperature: String,
    pub condition: String,
    pub humidity: String,
    pub wind_speed: String,
    pub wind_direction: String,
    pub pressure: String,
    pub uv: String,
    pub precipitation: String,
    pub hourly: Vec<WeatherHour>,
}
const RUN: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn hidden(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(0x0800_0000); // pas de fenêtre console
    c
}

/// Installed from an MSIX package (Microsoft Store): Windows then handles start-up and updates.
pub fn packaged() -> bool {
    static PACKAGED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *PACKAGED.get_or_init(|| windows::ApplicationModel::Package::Current().is_ok())
}

/// The package's start-up task (declared in installer\msix\AppxManifest.xml).
fn startup_task() -> Option<windows::ApplicationModel::StartupTask> {
    windows::ApplicationModel::StartupTask::GetAsync(&HSTRING::from("RustyIslandStartup")).ok()?.get().ok()
}

pub fn autostart() -> bool {
    if packaged() {
        use windows::ApplicationModel::StartupTaskState;
        return startup_task().and_then(|t| t.State().ok()).is_some_and(|s| s == StartupTaskState::Enabled || s == StartupTaskState::EnabledByPolicy);
    }
    ["Rusty Island", "Ilot"].iter().any(|name| hidden("reg").args(["query", RUN, "/v", name]).output().is_ok_and(|o| o.status.success()))
}

pub fn set_autostart(on: bool) {
    if packaged() {
        // Windows may ask the user; never on the window's thread.
        std::thread::spawn(move || {
            if let Some(task) = startup_task() {
                if on {
                    let _ = task.RequestEnableAsync().and_then(|op| op.get());
                } else {
                    let _ = task.Disable();
                }
            }
        });
        return;
    }
    let _ = hidden("reg").args(["delete", RUN, "/v", "Ilot", "/f"]).output();
    let mut c = hidden("reg");
    if on {
        let exe = std::env::current_exe().unwrap_or_default();
        c.args(["add", RUN, "/v", "Rusty Island", "/d", &format!("\"{}\"", exe.display()), "/f"]);
    } else {
        c.args(["delete", RUN, "/v", "Rusty Island", "/f"]);
    }
    let _ = c.output();
}

/// Aggregates Windows per-engine GPU utilization counters when the driver exposes them.
pub fn gpu_usage() -> Option<f32> {
    let script = r#"$ErrorActionPreference='Stop'; [Threading.Thread]::CurrentThread.CurrentCulture=[Globalization.CultureInfo]::InvariantCulture; $c=Get-Counter '\GPU Engine(*)\Utilization Percentage' -ErrorAction Stop; $v=($c.CounterSamples | Measure-Object -Property CookedValue -Maximum).Maximum; [Console]::WriteLine([math]::Min(100,[math]::Max(0,[math]::Round($v,0))))"#;
    let output = hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).output().ok()?;
    String::from_utf8_lossy(&output.stdout).trim().parse::<f32>().ok()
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

fn download_dir_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-download-folder.cfg")
}

fn animation_speed_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("ilot-animation-speed.cfg")
}

fn modules_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-modules.cfg")
}

pub fn load_modules() -> u16 {
    let v = fs::read_to_string(modules_cfg()).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(1 | 2 | 32);
    MODULES.store(v, Ordering::Relaxed);
    v
}

/// Valeur en mémoire (pour les threads) : aucun accès disque.
pub fn modules() -> u16 {
    MODULES.load(Ordering::Relaxed)
}

pub fn english_now() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn save_modules(flags: u16) {
    MODULES.store(flags, Ordering::Relaxed);
    let _ = fs::write(modules_cfg(), flags.to_string());
}

fn reminders_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-reminders.txt")
}

fn notes_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-notes.txt")
}

pub fn load_notes() -> Vec<String> {
    fs::read_to_string(notes_cfg()).unwrap_or_default().lines()
        .filter_map(|line| String::from_utf8(decode_base64(line.trim())?).ok())
        .filter(|note| !note.trim().is_empty()).collect()
}

pub fn save_notes(notes: &[String]) {
    let data = notes.iter().map(|note| base64_encode(note.as_bytes())).collect::<Vec<_>>().join("\n");
    let _ = fs::write(notes_cfg(), data);
}

/// Contenu texte du presse-papiers s'il a changé. Respecte les formats d'exclusion des gestionnaires de mots de passe.
pub fn clipboard_text() -> Option<String> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    unsafe {
        let seq = GetClipboardSequenceNumber();
        if seq == SEQ.load(Ordering::Relaxed) { return None; }
        OpenClipboard(None).ok()?;
        let hidden_by_owner = IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"))).is_ok()
            || clipboard_dword(RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"))) == Some(0);
        let result = if hidden_by_owner { None } else {
            GetClipboardData(13).ok().and_then(|handle| {
                let memory = HGLOBAL(handle.0);
                let pointer = GlobalLock(memory) as *const u16;
                if pointer.is_null() { return None; }
                let value = PCWSTR(pointer).to_string().ok();
                let _ = GlobalUnlock(memory);
                value
            })
        };
        let _ = CloseClipboard();
        SEQ.store(seq, Ordering::Relaxed);
        result.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
    }
}

unsafe fn clipboard_dword(format: u32) -> Option<u32> {
    IsClipboardFormatAvailable(format).ok()?;
    let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
    let pointer = GlobalLock(memory) as *const u32;
    if pointer.is_null() { return None; }
    let value = *pointer;
    let _ = GlobalUnlock(memory);
    Some(value)
}

/// Texte actuel du presse-papiers (pour coller dans un champ), sans toucher à l'historique.
pub fn read_clipboard_now() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let value = GetClipboardData(13).ok().and_then(|handle| {
            let memory = HGLOBAL(handle.0);
            let pointer = GlobalLock(memory) as *const u16;
            if pointer.is_null() { return None; }
            let value = PCWSTR(pointer).to_string().ok();
            let _ = GlobalUnlock(memory);
            value
        });
        let _ = CloseClipboard();
        value
    }
}

/// Lecture japonaise d'une ligne avec l'analyseur intégré à Windows (le même que l'IME) :
/// (texte affiché, lecture en hiragana, début de groupe) pour chaque mot. Hors ligne.
pub fn japanese_reading(text: &str) -> Option<Vec<(String, String, bool)>> {
    use windows::Globalization::JapanesePhoneticAnalyzer;
    // The analyzer is a single-threaded (STA) class: call it from `romanize_lines`' STA thread.
    let mut out = Vec::new();
    // L'analyseur accepte au plus 100 caractères par appel : on coupe sur les espaces.
    let mut chunk = String::new();
    let mut chunks = Vec::new();
    for word in text.split_inclusive(char::is_whitespace) {
        if chunk.chars().count() + word.chars().count() > 90 && !chunk.is_empty() {
            chunks.push(std::mem::take(&mut chunk));
        }
        chunk.push_str(word);
    }
    if !chunk.is_empty() { chunks.push(chunk); }
    for part in chunks {
        let part: String = part.chars().take(99).collect();
        let words = JapanesePhoneticAnalyzer::GetWords(&HSTRING::from(part)).ok()?;
        for i in 0..words.Size().ok()? {
            let w = words.GetAt(i).ok()?;
            out.push((w.DisplayText().ok()?.to_string(), w.YomiText().ok()?.to_string(), w.IsPhraseStart().unwrap_or(false)));
        }
    }
    // Without the Japanese language installed in Windows the analyzer answers with nothing.
    (!out.is_empty() || text.trim().is_empty()).then_some(out)
}

/// Opens Windows' language settings, where Japanese can be added.
pub fn open_language_settings() {
    unsafe { ShellExecuteW(None, w!("open"), w!("ms-settings:regionlanguage"), None, None, SW_SHOWNORMAL); }
}

/// Romanise toutes les lignes d'un morceau sur un thread STA dédié (l'analyseur japonais de Windows
/// refuse les threads MTA comme celui qui télécharge les paroles).
/// The second value is true when some kanji lines could not be read because Windows has no Japanese.
pub fn romanize_lines(lines: Vec<String>, song_has_kana: bool) -> (Vec<Option<String>>, bool) {
    let fallback = (lines.iter().map(|l| crate::lyrics::romanize(l)).collect::<Vec<_>>(), false);
    std::thread::spawn(move || {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let needs = lines.iter().any(|l| crate::lyrics::needs_reading(l, song_has_kana));
        let missing = needs && japanese_reading("日本").is_none();
        (lines.iter().map(|l| romanize_line(l, song_has_kana)).collect::<Vec<_>>(), missing)
    }).join().unwrap_or(fallback)
}

/// Romanisation d'une ligne : lecture Windows pour le japonais avec kanji, table locale sinon.
pub fn romanize_line(text: &str, song_has_kana: bool) -> Option<String> {
    if crate::lyrics::needs_reading(text, song_has_kana) {
        if let Some(r) = japanese_reading(text).and_then(|w| crate::lyrics::romanize_reading(&w)) {
            return Some(r);
        }
    }
    crate::lyrics::romanize(text)
}

static MUTED: Mutex<Option<Vec<String>>> = Mutex::new(None);

fn muted_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-muted-apps.txt")
}

/// Applications dont Rusty Island ignore la lecture (identifiants SMTC).
pub fn muted_apps() -> Vec<String> {
    MUTED.lock().unwrap().get_or_insert_with(|| {
        fs::read_to_string(muted_cfg()).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect()
    }).clone()
}

pub fn save_muted_apps(apps: &[String]) {
    *MUTED.lock().unwrap() = Some(apps.to_vec());
    let _ = fs::write(muted_cfg(), apps.join("\n"));
}

/// Nom lisible d'une application à partir de son identifiant SMTC.
pub fn app_name(id: &str) -> String {
    let low = id.to_lowercase();
    const KNOWN: [(&str, &str); 14] = [
        ("spotify", "Spotify"), ("msedge", "Edge"), ("chrome", "Chrome"), ("firefox", "Firefox"), ("zunemusic", "Media Player"),
        ("vlc", "VLC"), ("opera", "Opera"), ("brave", "Brave"), ("deezer", "Deezer"), ("applemusic", "Apple Music"),
        ("tidal", "TIDAL"), ("discord", "Discord"), ("youtube", "YouTube Music"), ("foobar", "foobar2000"),
    ];
    if let Some((_, name)) = KNOWN.iter().find(|(k, _)| low.contains(k)) { return (*name).to_owned(); }
    let stem = id.rsplit(['!', '\\', '/']).next().unwrap_or(id);
    let stem = stem.strip_suffix(".exe").or_else(|| stem.strip_suffix(".EXE")).unwrap_or(stem);
    let mut c = stem.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

pub fn load_text(name: &str) -> String {
    fs::read_to_string(flag_cfg(name)).unwrap_or_default().trim().to_owned()
}

pub fn save_text(name: &str, value: &str) {
    let _ = fs::write(flag_cfg(name), value);
}

/// Fichiers de réglages de Rusty Island dans %APPDATA% (tout ce qu'une sauvegarde doit contenir).
fn settings_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    fs::read_dir(&dir).map(|entries| entries.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| {
        let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        is_settings_name(&name)
    }).collect()).unwrap_or_default()
}

fn is_settings_name(name: &str) -> bool {
    let name = name.to_lowercase();
    !name.contains(['/', '\\', ':']) && (name.starts_with("ilot") || name.starts_with("rusty-island-"))
        && (name.ends_with(".cfg") || name.ends_with(".txt"))
}

/// Écrit tous les réglages, notes et rappels dans un seul fichier JSON.
pub fn export_settings(path: &Path) -> std::io::Result<usize> {
    use windows::Data::Json::{JsonObject, JsonValue};
    let to_io = |e: windows::core::Error| std::io::Error::other(e.message());
    let files = JsonObject::new().map_err(to_io)?;
    let list = settings_files();
    for p in &list {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = fs::read_to_string(p).unwrap_or_default();
        files.SetNamedValue(&HSTRING::from(name), &JsonValue::CreateStringValue(&HSTRING::from(text)).map_err(to_io)?).map_err(to_io)?;
    }
    let root = JsonObject::new().map_err(to_io)?;
    root.SetNamedValue(h!("app"), &JsonValue::CreateStringValue(h!("Rusty Island")).map_err(to_io)?).map_err(to_io)?;
    root.SetNamedValue(h!("version"), &JsonValue::CreateStringValue(&HSTRING::from(env!("CARGO_PKG_VERSION"))).map_err(to_io)?).map_err(to_io)?;
    root.SetNamedValue(h!("files"), &files).map_err(to_io)?;
    fs::write(path, root.Stringify().map_err(to_io)?.to_string())?;
    Ok(list.len())
}

/// Restaure une sauvegarde créée par `export_settings`. Seuls les noms de fichiers attendus sont écrits.
pub fn import_settings(path: &Path) -> std::io::Result<usize> {
    use windows::Data::Json::{JsonObject, JsonValueType};
    let bad = || std::io::Error::new(std::io::ErrorKind::InvalidData, "not a Rusty Island backup");
    let text = fs::read_to_string(path)?;
    let root = JsonObject::Parse(&HSTRING::from(text.trim_start_matches('\u{feff}'))).map_err(|_| bad())?;
    let files = root.GetNamedObject(h!("files")).map_err(|_| bad())?;
    let dir = PathBuf::from(std::env::var("APPDATA").unwrap_or_default());
    let mut count = 0;
    let it = files.First().map_err(|_| bad())?;
    while it.HasCurrent().unwrap_or(false) {
        if let Ok(pair) = it.Current() {
            let name = pair.Key().map(|k| k.to_string()).unwrap_or_default();
            if let Ok(value) = pair.Value() {
                if is_settings_name(&name) && value.ValueType().ok() == Some(JsonValueType::String) {
                    if let Ok(content) = value.GetString() {
                        fs::write(dir.join(&name), content.to_string())?;
                        count += 1;
                    }
                }
            }
        }
        if !it.MoveNext().unwrap_or(false) { break; }
    }
    if count == 0 { return Err(bad()); }
    Ok(count)
}

/// Relance Rusty Island (la nouvelle instance ferme l'ancienne) pour appliquer des réglages importés.
pub fn restart() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = Command::new(exe).spawn();
    }
}

/// Sélecteur de fichier de sauvegarde (.json), en enregistrement ou en ouverture.
pub unsafe fn choose_backup_file(owner: HWND, english: bool, save: bool) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    let filter = [COMDLG_FILTERSPEC { pszName: w!("Rusty Island backup (*.json)"), pszSpec: w!("*.json") }];
    let item = if save {
        let dialog: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetFileTypes(&filter).ok()?;
        dialog.SetDefaultExtension(w!("json")).ok()?;
        dialog.SetFileName(w!("rusty-island-settings.json")).ok()?;
        dialog.SetTitle(if english { w!("Export settings") } else { w!("Exporter les réglages") }).ok()?;
        dialog.Show(owner).ok()?;
        dialog.GetResult().ok()?
    } else {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        dialog.SetFileTypes(&filter).ok()?;
        dialog.SetTitle(if english { w!("Import settings") } else { w!("Importer des réglages") }).ok()?;
        dialog.Show(owner).ok()?;
        dialog.GetResult().ok()?
    };
    let wide = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = wide.to_string().ok();
    CoTaskMemFree(Some(wide.0 as *const _));
    path.map(PathBuf::from)
}

pub fn write_clipboard_text(text: &str) {
    unsafe {
        if OpenClipboard(None).is_err() { return; }
        let _ = EmptyClipboard();
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        if let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2) {
            let pointer = GlobalLock(memory) as *mut u16;
            if !pointer.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), pointer, wide.len());
                let _ = GlobalUnlock(memory);
                if SetClipboardData(13, HANDLE(memory.0)).is_err() { let _ = GlobalFree(memory); }
            }
        }
        let _ = CloseClipboard();
    }
}

pub fn open_chat_provider(provider: usize) {
    let url = match provider {
        0 => "https://claude.ai/",
        1 => "https://gemini.google.com/",
        _ => "https://chat.deepseek.com/",
    };
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL); }
}

pub fn load_reminders() -> Vec<Reminder> {
    fs::read_to_string(reminders_cfg()).unwrap_or_default().lines().filter_map(|line| {
        let mut p = line.splitn(3, '|');
        let due = p.next()?.parse().ok()?;
        let warned = p.next()? == "1";
        let title = String::from_utf8(decode_base64(p.next()?)?).ok()?;
        Some(Reminder { due, title, warned })
    }).collect()
}

pub fn save_reminders(reminders: &[Reminder]) {
    let contents = reminders.iter().map(|r| format!("{}|{}|{}", r.due, u8::from(r.warned), base64_encode(r.title.as_bytes()))).collect::<Vec<_>>().join("\n");
    let _ = fs::write(reminders_cfg(), contents);
}

fn base64_encode(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let a=chunk[0] as u32; let b=chunk.get(1).copied().unwrap_or(0) as u32; let c=chunk.get(2).copied().unwrap_or(0) as u32;
        let n=(a<<16)|(b<<8)|c;
        for i in 0..4 { out.push(if i>chunk.len(){'='}else{TABLE[((n>>(18-6*i))&63) as usize] as char}); }
    }
    out
}

fn weather_city_cfg() -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-weather-city.cfg")
}

pub fn load_weather_city() -> String {
    CITY.lock().unwrap().get_or_insert_with(|| {
        fs::read_to_string(weather_city_cfg()).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Paris".into())
    }).clone()
}

pub fn save_weather_city(city: &str) {
    *CITY.lock().unwrap() = Some(city.trim().to_owned());
    let _ = fs::write(weather_city_cfg(), city.trim());
}

/// Open-Meteo geocoding + current and hourly data. Runs outside the UI thread.
pub fn fetch_weather(city: &str, english: bool) -> Option<Weather> {
    let script = r#"$ErrorActionPreference='Stop'; [Threading.Thread]::CurrentThread.CurrentCulture=[Globalization.CultureInfo]::InvariantCulture; $q=[uri]::EscapeDataString($env:RUSTY_CITY); $g=Invoke-RestMethod -TimeoutSec 12 -Uri ('https://geocoding-api.open-meteo.com/v1/search?name='+$q+'&count=1&language=en&format=json'); if(!$g.results){exit 2}; $p=$g.results[0]; $lat=([double]$p.latitude).ToString([Globalization.CultureInfo]::InvariantCulture); $lon=([double]$p.longitude).ToString([Globalization.CultureInfo]::InvariantCulture); $uri='https://api.open-meteo.com/v1/forecast?latitude='+$lat+'&longitude='+$lon+'&current=temperature_2m,relative_humidity_2m,precipitation,weather_code,pressure_msl,wind_speed_10m,wind_direction_10m,uv_index&hourly=temperature_2m,precipitation_probability,weather_code&forecast_days=2&timezone=auto'; $w=Invoke-RestMethod -TimeoutSec 12 -Uri $uri; $en=@{0='Clear';1='Mostly clear';2='Partly cloudy';3='Cloudy';45='Fog';48='Fog';51='Drizzle';53='Drizzle';55='Drizzle';61='Rain';63='Rain';65='Heavy rain';71='Snow';73='Snow';75='Snow';80='Showers';81='Showers';82='Heavy showers';56='Freezing drizzle';57='Freezing drizzle';66='Freezing rain';67='Freezing rain';77='Snow grains';85='Snow showers';86='Snow showers';95='Thunderstorm';96='Thunderstorm';99='Thunderstorm'}; $fr=@{0='Dégagé';1='Peu nuageux';2='Nuageux';3='Couvert';45='Brouillard';48='Brouillard';51='Bruine';53='Bruine';55='Bruine';61='Pluie';63='Pluie';65='Forte pluie';71='Neige';73='Neige';75='Neige';80='Averses';81='Averses';82='Fortes averses';56='Bruine verglaçante';57='Bruine verglaçante';66='Pluie verglaçante';67='Pluie verglaçante';77='Grains de neige';85='Averses de neige';86='Averses de neige';95='Orage';96='Orage';99='Orage'}; $desc=if($env:RUSTY_EN -eq '1'){$en}else{$fr}; $c=[int]$w.current.weather_code; $d=$desc[$c]; if(!$d){$d=if($env:RUSTY_EN -eq '1'){'Variable'}else{'Variable'}}; $dirs=if($env:RUSTY_EN -eq '1'){@('N','NE','E','SE','S','SW','W','NW')}else{@('N','NE','E','SE','S','SO','O','NO')}; $wind=$dirs[[int](([double]$w.current.wind_direction_10m+22.5)/45)%8]; $hours=@(); $now=[datetime]::Parse([string]$w.current.time); for($i=0;$i -lt $w.hourly.time.Count -and $hours.Count -lt 6;$i++){ $time=[datetime]::Parse([string]$w.hourly.time[$i]); if($time -ge $now){$hc=[int]$w.hourly.weather_code[$i]; $hd=$desc[$hc]; if(!$hd){$hd=''}; $hours+=('{0}^{1}^{2}^{3}' -f $time.ToString('HH:mm'),[math]::Round($w.hourly.temperature_2m[$i]),[int]$w.hourly.precipitation_probability[$i],$hd)} }; $fields=@($p.name,[math]::Round($w.current.temperature_2m),$d,[int]$w.current.relative_humidity_2m,[math]::Round($w.current.wind_speed_10m),$wind,[math]::Round($w.current.pressure_msl),[math]::Round($w.current.uv_index,1),[math]::Round($w.current.precipitation),($hours -join '~')); [Console]::WriteLine([Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes(($fields -join '|'))))"#;
    let output = hidden("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .env("RUSTY_CITY", city)
        .env("RUSTY_EN", if english { "1" } else { "0" })
        .output().ok()?;
    let encoded = String::from_utf8_lossy(&output.stdout);
    let bytes = decode_base64(encoded.trim())?;
    let decoded = String::from_utf8(bytes).ok()?;
    let mut fields = decoded.splitn(10, '|');
    let mut data = Weather {
        city: fields.next()?.to_owned(),
        temperature: fields.next()?.to_owned(),
        condition: fields.next()?.to_owned(),
        humidity: fields.next()?.to_owned(),
        wind_speed: fields.next()?.to_owned(),
        wind_direction: fields.next()?.to_owned(),
        pressure: fields.next()?.to_owned(),
        uv: fields.next()?.to_owned(),
        precipitation: fields.next()?.to_owned(),
        ..Weather::default()
    };
    data.hourly = fields.next().unwrap_or_default().split('~').filter_map(|row| {
        if row.is_empty() { return None; }
        let mut parts = row.splitn(4, '^');
        Some(WeatherHour { time: parts.next()?.to_owned(), temperature: parts.next()?.to_owned(), precipitation: parts.next()?.to_owned(), condition: parts.next()?.to_owned() })
    }).collect();
    Some(data)
}

fn cache_path(title: &str, artist: &str) -> Option<PathBuf> {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in artist.bytes().chain([0]).chain(title.bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    Some(Path::new(&env::var("LOCALAPPDATA").ok()?).join("Rusty Island").join("lyrics").join(format!("{h:016x}.lrc")))
}

fn urlenc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Requête HTTPS native (WinRT) : plus de PowerShell caché.
pub fn http_get(url: &str) -> Option<String> {
    use windows::{Foundation::Uri, Web::Http::HttpClient};
    let client = HttpClient::new().ok()?;
    let ua = concat!("RustyIsland/", env!("CARGO_PKG_VERSION"), " (https://github.com/GogoChad/rusty-island)");
    let _ = client.DefaultRequestHeaders().and_then(|h| h.UserAgent()).and_then(|u| u.ParseAdd(&HSTRING::from(ua)));
    let text = client.GetStringAsync(&Uri::CreateUri(&HSTRING::from(url)).ok()?).ok()?.get().ok()?;
    Some(text.to_string())
}

fn json_text(o: &windows::Data::Json::JsonObject, key: &str) -> Option<String> {
    use windows::Data::Json::JsonValueType;
    let v = o.GetNamedValue(&HSTRING::from(key)).ok()?;
    if v.ValueType().ok()? != JsonValueType::String { return None; }
    v.GetString().ok().map(|s| s.to_string()).filter(|s| !s.trim().is_empty())
}

/// Paroles LRCLIB (synchronisées de préférence), avec cache disque. Marche pour toutes les langues.
/// Une tentative auprès de LRCLIB : paroles synchronisées si possible, sinon texte brut.
fn lrclib(title: &str, artist: &str, duration: f32) -> Option<String> {
    use windows::Data::Json::{JsonArray, JsonObject};
    let d = duration.round() as i32;
    let base = "https://lrclib.net/api/";
    let (mut found, mut plain) = (None, None);
    let url = format!("{base}get?track_name={}&artist_name={}{}", urlenc(title), urlenc(artist), if d > 0 { format!("&duration={d}") } else { String::new() });
    if let Some(o) = http_get(&url).and_then(|b| JsonObject::Parse(&HSTRING::from(b)).ok()) {
        found = json_text(&o, "syncedLyrics");
        plain = json_text(&o, "plainLyrics");
    }
    if found.is_none() {
        let q = urlenc(&format!("{artist} {title}"));
        if let Some(arr) = http_get(&format!("{base}search?q={q}")).and_then(|b| JsonArray::Parse(&HSTRING::from(b)).ok()) {
            let mut best = f32::MIN;
            for i in 0..arr.Size().unwrap_or(0) {
                let Some(o) = arr.GetAt(i).ok().and_then(|v| v.GetObject().ok()) else { continue };
                let gap = o.GetNamedNumber(&HSTRING::from("duration")).map_or(0.0, |n| (n as f32 - duration).abs());
                if d > 0 && gap > 5.0 { continue; }
                if let Some(s) = json_text(&o, "syncedLyrics") {
                    if -gap > best { best = -gap; found = Some(s); }
                } else if plain.is_none() {
                    plain = json_text(&o, "plainLyrics");
                }
            }
        }
    }
    found.or(plain)
}

/// Cherche les paroles : cache local, puis LRCLIB avec le titre brut, le titre nettoyé
/// (« feat. », « Remastered »…) et le premier artiste. Les paroles synchronisées priment.
pub fn fetch_lyrics(title: &str, artist: &str, duration: f32) -> Option<String> {
    let cache = cache_path(title, artist);
    if let Some(s) = cache.as_ref().and_then(|p| fs::read_to_string(p).ok()).filter(|s| !s.trim().is_empty()) {
        return Some(s);
    }
    unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
    let (clean, first) = (crate::lyrics::clean_title(title), crate::lyrics::first_artist(artist));
    let mut tries = vec![(title.to_owned(), artist.to_owned())];
    for t in [(clean.clone(), artist.to_owned()), (clean, first.clone()), (title.to_owned(), first)] {
        if !tries.contains(&t) { tries.push(t); }
    }
    let mut plain = None;
    let mut text = None;
    for (t, a) in &tries {
        let Some(s) = lrclib(t, a, duration) else { continue };
        if crate::lyrics::parse(&s, 0.0).synced { text = Some(s); break; }
        plain.get_or_insert(s);
    }
    let text = text.or(plain)?;
    if let Some(p) = cache {
        if let Some(dir) = p.parent() { let _ = fs::create_dir_all(dir); }
        let _ = fs::write(p, &text);
    }
    Some(text)
}

/// Décalage de synchro mémorisé par morceau, à côté du cache des paroles.
pub fn load_lyr_offset(title: &str, artist: &str) -> f32 {
    cache_path(title, artist)
        .and_then(|p| fs::read_to_string(p.with_extension("off")).ok())
        .and_then(|s| s.trim().parse::<f32>().ok())
        .filter(|v| v.abs() <= 30.0)
        .unwrap_or(0.0)
}

pub fn save_lyr_offset(title: &str, artist: &str, value: f32) {
    let Some(p) = cache_path(title, artist).map(|p| p.with_extension("off")) else { return };
    if value.abs() < 0.01 { let _ = fs::remove_file(p); return; }
    if let Some(dir) = p.parent() { let _ = fs::create_dir_all(dir); }
    let _ = fs::write(p, format!("{value:.2}"));
}

fn flag_cfg(name: &str) -> PathBuf {
    Path::new(&std::env::var("APPDATA").unwrap_or_default()).join(format!("rusty-island-{name}.cfg"))
}

pub fn load_flag(name: &str, default: bool) -> bool {
    fs::read_to_string(flag_cfg(name)).ok().map_or(default, |s| s.trim() == "1")
}

pub fn save_flag(name: &str, on: bool) {
    let _ = fs::write(flag_cfg(name), if on { "1" } else { "0" });
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in input.bytes().filter(|c| !c.is_ascii_whitespace()) {
        if c == b'=' { break; }
        let value = match c { b'A'..=b'Z'=>c-b'A',b'a'..=b'z'=>c-b'a'+26,b'0'..=b'9'=>c-b'0'+52,b'+'=>62,b'/'=>63,_=>return None };
        acc=(acc<<6)|value as u32; bits+=6;
        if bits>=8 { bits-=8; out.push((acc>>bits) as u8); }
    }
    Some(out)
}

pub fn default_download_dir() -> PathBuf {
    Path::new(&env::var("USERPROFILE").unwrap_or_default()).join("Downloads")
}

pub fn load_download_dir() -> PathBuf {
    fs::read_to_string(download_dir_cfg())
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_download_dir)
}

pub fn save_download_dir(path: &Path) {
    let _ = fs::write(download_dir_cfg(), path.to_string_lossy().as_bytes());
}

pub fn load_animation_speed() -> u8 {
    fs::read_to_string(animation_speed_cfg())
        .ok()
        .and_then(|s| s.trim().parse::<u8>().ok())
        .filter(|n| *n <= 3)
        .unwrap_or(1)
}

pub fn save_animation_speed(speed: u8) {
    let _ = fs::write(animation_speed_cfg(), speed.to_string());
}

/// Affiche le sélecteur moderne de dossiers de Windows.
pub unsafe fn choose_download_dir(owner: HWND, english: bool) -> Option<PathBuf> {
    let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
    let options = dialog.GetOptions().ok()?;
    dialog
        .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR)
        .ok()?;
    if english {
        dialog.SetTitle(w!("Choose download folder")).ok()?;
    } else {
        dialog.SetTitle(w!("Choisir le dossier de téléchargement")).ok()?;
    }
    dialog.Show(owner).ok()?;
    let item = dialog.GetResult().ok()?;
    let wide = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
    let path = wide.to_string().ok();
    CoTaskMemFree(Some(wide.0 as *const _));
    path.map(PathBuf::from)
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
    let v = std::fs::read_to_string(language_cfg()).is_ok_and(|s| s.trim() == "en");
    ENGLISH.store(v, Ordering::Relaxed);
    v
}

pub fn save_english(english: bool) {
    ENGLISH.store(english, Ordering::Relaxed);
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
    if name == "Progman" || name == "WorkerW" || name == "Rusty IslandWindow" {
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

fn scoop_tool(name: &str) -> Option<PathBuf> {
    let root = Path::new(&env::var("USERPROFILE").ok()?).join("scoop").join("apps").join(name);
    let mut candidates: Vec<(String, PathBuf)> = fs::read_dir(root)
        .ok()?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let version = entry.file_name().to_string_lossy().into_owned();
            if version.eq_ignore_ascii_case("current") || !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let exe = entry.path().join(format!("{name}.exe"));
            exe.is_file().then_some((version, exe))
        })
        .collect();
    candidates.sort_by(|a, b| a.0.cmp(&b.0));
    candidates.pop().map(|(_, path)| path)
}

fn winget_tool(name: &str) -> Option<PathBuf> {
    let package_prefix = match name {
        "yt-dlp" => "yt-dlp.yt-dlp_",
        _ => return None,
    };
    let root = Path::new(&env::var("LOCALAPPDATA").ok()?).join("Microsoft").join("WinGet").join("Packages");
    fs::read_dir(root)
        .ok()?
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(package_prefix))
        .map(|entry| entry.path().join(format!("{name}.exe")))
        .find(|path| path.is_file())
}

fn canonical_path(path: impl AsRef<Path>) -> Option<PathBuf> {
    let resolved = fs::canonicalize(path).ok()?;
    let text = resolved.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        return Some(PathBuf::from(format!(r"\\{unc}")));
    }
    if let Some(plain) = text.strip_prefix(r"\\?\") {
        return Some(PathBuf::from(plain));
    }
    Some(resolved)
}

/// Prefer a real executable over Scoop's `current` junction and command shims.
fn tool(name: &str) -> PathBuf {
    let local = env::current_exe().ok().map(|e| e.with_file_name(format!("{name}.exe")));
    local
        .filter(|p| p.is_file())
        .or_else(|| if name == "yt-dlp" { scoop_tool(name) } else { None })
        .or_else(|| winget_tool(name))
        .or_else(|| {
            env::var_os("PATH").and_then(|path| {
                env::split_paths(&path).find_map(|dir| {
                    let resolved = canonical_path(dir)?;
                    let candidate = resolved.join(format!("{name}.exe"));
                    candidate.is_file().then_some(candidate)
                })
            })
        })
        .unwrap_or_else(|| name.into())
}

/// Resolve junctions in PATH before giving it to child tools (Windows 11 can reject them).
fn child_path(extra: &[PathBuf]) -> OsString {
    let mut paths = Vec::new();
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            if let Some(resolved) = canonical_path(dir) {
                if !paths.contains(&resolved) {
                    paths.push(resolved);
                }
            }
        }
    }
    for path in extra {
        if let Some(dir) = path.parent() {
            if let Some(resolved) = canonical_path(dir) {
                if !paths.contains(&resolved) {
                    paths.push(resolved);
                }
            }
        }
    }
    env::join_paths(paths).unwrap_or_else(|_| env::var_os("PATH").unwrap_or_default())
}

pub fn convert(src: String, fmt: &'static str, destination: PathBuf, job: Job, english: bool) {
    if std::mem::replace(&mut job.lock().unwrap().0, true) {
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = fs::create_dir_all(&destination) {
            let message = if english {
                format!("Cannot use the download folder: {e}")
            } else {
                format!("Impossible d’utiliser le dossier de téléchargement : {e}")
            };
            *job.lock().unwrap() = (false, Some(message));
            return;
        }
        let mut c;
        let ffmpeg = tool("ffmpeg");
        if src.starts_with("https://") {
            let yt_dlp = tool("yt-dlp");
            c = hidden(&yt_dlp);
            c.env("PATH", child_path(&[yt_dlp.clone(), ffmpeg.clone()]));
            c.arg("--no-playlist").arg("-P").arg(&destination).args(["-o", "%(title)s.%(ext)s"]);
            if ffmpeg.is_absolute() {
                c.arg("--ffmpeg-location").arg(&ffmpeg);
            }
            if fmt == "mp4" {
                c.args(["-f", "bv*[ext=mp4]+ba[ext=m4a]/b[ext=mp4]/b", "--merge-output-format", "mp4"]);
            } else {
                c.args(["-x", "--audio-format", fmt]);
            }
            c.arg("--").arg(&src);
        } else {
            let p = Path::new(&src);
            let stem = p.file_stem().unwrap_or_default().to_string_lossy();
            let output = destination.join(format!("{stem}_converti.{fmt}"));
            c = hidden(&ffmpeg);
            c.env("PATH", child_path(std::slice::from_ref(&ffmpeg)));
            c.arg("-n").arg("-i").arg(p).arg(output);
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
    if packaged() {
        // The Microsoft Store updates the app: open its Downloads and updates page.
        let _ = english;
        hidden("explorer.exe").arg("ms-windows-store://downloadsandupdates").spawn()?;
        return Ok(());
    }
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
        .args(if english { &["-English"][..] } else { &[][..] })
        .spawn()
        .map(|_| ())
}

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW { cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32, hWnd: hwnd, uID: 1, ..Default::default() }
}

/// Icône Rusty Island fournie par le logo et embarquée dans le binaire.
pub unsafe fn add_tray(hwnd: HWND) {
    let px: &[u8; 32 * 32 * 4] = include_bytes!("../assets/rusty-island-tray.bgra");
    let mask = [0u8; 128];
    let mut d = icon_data(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_APP;
    // The exe's own icon at the tray's size for this screen (sharp at 125 %, 150 %, 200 %); the old 32 px picture otherwise.
    let instance = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
    // (LoadImageW, not LoadIconMetric: that one needs Common Controls 6 and would stop the exe from starting.)
    let dpi = windows::Win32::UI::HiDpi::GetDpiForWindow(hwnd).max(96);
    let side = windows::Win32::UI::HiDpi::GetSystemMetricsForDpi(SM_CXSMICON, dpi);
    d.hIcon = LoadImageW(instance, PCWSTR(1 as _), IMAGE_ICON, side, side, LR_DEFAULTCOLOR)
        .map(|h| HICON(h.0))
        .or_else(|_| CreateIcon(None, 32, 32, 1, 32, mask.as_ptr(), px.as_ptr()))
        .unwrap_or_default();
    for (i, c) in "Rusty Island".encode_utf16().enumerate() {
        d.szTip[i] = c;
    }
    let _ = Shell_NotifyIconW(NIM_ADD, &d);
}

pub unsafe fn remove_tray(hwnd: HWND) {
    let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_reads_japanese() {
        let lines = vec!["君の名は".to_owned(), "東京へ行った 紅蓮華".to_owned(), "Привет, мир".to_owned(), "hello".to_owned()];
        let (out, missing) = romanize_lines(lines, true);
        println!("{out:?} missing={missing}");
        if !missing {
            assert_eq!(out[0].as_deref(), Some("kimi no na wa"));
            assert!(out[1].as_deref().is_some_and(|r| r.starts_with("toukyou e itta")));
        }
        assert_eq!(out[2].as_deref(), Some("Privet, mir"));
        assert_eq!(out[3], None);
    }
    #[test]
    fn names_apps_and_backups() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"), "Spotify");
        assert_eq!(app_name("MSEdge"), "Edge");
        assert_eq!(app_name("foo.exe"), "Foo");
        assert!(is_settings_name("rusty-island-notes.txt") && is_settings_name("ilot-theme.cfg"));
        assert!(!is_settings_name("..\\evil.cfg") && !is_settings_name("other.cfg"));
    }
}
