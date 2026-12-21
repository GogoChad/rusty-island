//! Camera and microphone privacy: which apps use them, switching the camera off for apps or at device level,
//! muting every microphone, and a live camera mirror.
//!
//! Who uses what comes from three sources, merged: Windows' camera activity monitor (which processes stream a
//! camera), the active audio sessions of every microphone, and the usage log in the registry (written by older
//! Windows builds; newer ones keep it in a database only the system can read).
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::core::*;
use windows::core::implement;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    eCapture, eConsole, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::Media::MediaFoundation::{
    IMFSensorActivitiesReport, IMFSensorActivitiesReportCallback, IMFSensorActivitiesReportCallback_Impl, MFCreateSensorActivityMonitor, MFStartup,
    MFSTARTUP_LITE, MF_VERSION,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcessId, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, SetEvent, WaitForSingleObject, INFINITE,
    PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_HIDE, WM_APP};

/// Posted to the island when something changed, so alerts and indicators appear at once.
pub const WM_PRIVACY: u32 = WM_APP + 7;
const STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Camera, Mic }

/// One app's last use of the camera or microphone, as Windows records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub kind: Kind,
    pub key: String,
    pub app: String,
    /// FILETIME (100 ns since 1601) of the last start and stop.
    pub start: u64,
    pub stop: u64,
    /// Rusty Island itself (the mirror).
    pub own: bool,
}

impl Use {
    pub fn active(&self) -> bool {
        self.start > self.stop
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Devices { pub total: usize, pub disabled: usize }

impl Devices {
    pub fn hard_off(&self) -> bool {
        self.total > 0 && self.disabled == self.total
    }
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Status {
    /// Active uses first (newest start first), then past ones (newest stop first).
    pub uses: Vec<Use>,
    /// "Let apps access your camera" is off.
    pub camera_blocked: bool,
    pub devices: Devices,
}

impl Status {
    pub fn live(&self, kind: Kind) -> bool {
        self.uses.iter().any(|u| u.kind == kind && u.active())
    }
    /// In use by another app than Rusty Island (its mirror does not count as a call).
    pub fn live_others(&self, kind: Kind) -> bool {
        self.uses.iter().any(|u| u.kind == kind && u.active() && !u.own)
    }
    pub fn users(&self, kind: Kind) -> Vec<&Use> {
        self.uses.iter().filter(|u| u.kind == kind && u.active() && !u.own).collect()
    }
    /// The latest uses by other apps within a day.
    pub fn recent(&self, now: u64, n: usize) -> Vec<&Use> {
        let day = 24 * 3600 * 10_000_000u64;
        self.uses.iter().filter(|u| !u.own && (u.active() || now.saturating_sub(u.stop) < day)).take(n).collect()
    }
}

pub fn filetime_now() -> u64 {
    unsafe {
        let t = GetSystemTimeAsFileTime();
        (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
    }
}

/// Whole minutes between two FILETIMEs.
pub fn minutes(from: u64, to: u64) -> u64 {
    to.saturating_sub(from) / 600_000_000
}

/// Readable app name from a ConsentStore key: a package family ("MSTeams_8wekyb3d8bbwe")
/// or a desktop program path with '#' for '\' ("C:#Program Files#Zoom#bin#Zoom.exe").
pub fn friendly(key: &str) -> String {
    let raw = if key.contains('#') {
        let file = key.rsplit('#').next().unwrap_or(key);
        file.rsplit_once('.').map_or(file, |(stem, _)| stem)
    } else {
        let family = key.split('_').next().unwrap_or(key);
        family.rsplit('.').next().unwrap_or(family)
    };
    const KNOWN: [(&str, &str); 30] = [
        ("msteams", "Teams"), ("ms-teams", "Teams"), ("teams", "Teams"), ("microsoftteams", "Teams"), ("zoom", "Zoom"),
        ("windowscamera", "Camera"), ("skypeapp", "Skype"), ("skype", "Skype"), ("lync", "Skype for Business"), ("obs64", "OBS Studio"),
        ("obs32", "OBS Studio"), ("discord", "Discord"), ("slack", "Slack"), ("whatsapp", "WhatsApp"), ("whatsappdesktop", "WhatsApp"),
        ("webex", "Webex"), ("ciscocollabhost", "Webex"), ("chrome", "Chrome"), ("msedge", "Edge"), ("msedgewebview2", "Edge WebView"),
        ("firefox", "Firefox"), ("brave", "Brave"), ("opera", "Opera"), ("windowssoundrecorder", "Sound Recorder"), ("clipchamp", "Clipchamp"),
        ("signal", "Signal"), ("telegram", "Telegram"), ("ilot", "Rusty Island"), ("xboxgamingoverlay", "Game Bar"), ("gamebar", "Game Bar"),
    ];
    let low = raw.to_lowercase();
    if let Some((_, name)) = KNOWN.iter().find(|(k, _)| *k == low) {
        return (*name).to_owned();
    }
    // "WindowsSoundRecorder" → "Windows Sound Recorder"
    let mut out = String::new();
    let mut prev_lower = false;
    for c in raw.chars() {
        if c.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_lowercase();
        out.push(if c == '-' || c == '_' { ' ' } else { c });
    }
    let mut chars = out.chars();
    chars.next().map_or_else(|| key.to_owned(), |f| f.to_uppercase().chain(chars).collect())
}

struct Key(HKEY);

impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

unsafe fn open(parent: HKEY, path: &str, access: REG_SAM_FLAGS) -> Option<Key> {
    let mut key = HKEY::default();
    RegOpenKeyExW(parent, &HSTRING::from(path), 0, access, &mut key).is_ok().then_some(Key(key))
}

unsafe fn subkeys(key: &Key) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = [0u16; 512];
    for i in 0.. {
        let mut len = buf.len() as u32;
        if RegEnumKeyExW(key.0, i, PWSTR(buf.as_mut_ptr()), &mut len, None, PWSTR::null(), None, None).is_err() {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    out
}

unsafe fn qword(key: &Key, sub: &str, name: PCWSTR) -> u64 {
    let mut value = 0u64;
    let mut size = 8u32;
    let ok = RegGetValueW(key.0, &HSTRING::from(sub), name, RRF_RT_QWORD, None, Some(&mut value as *mut u64 as *mut c_void), Some(&mut size)).is_ok();
    if ok { value } else { 0 }
}

unsafe fn text(parent: HKEY, path: &str, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 64];
    let mut size = (buf.len() * 2) as u32;
    RegGetValueW(parent, &HSTRING::from(path), name, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut size))
        .is_ok()
        .then(|| String::from_utf16_lossy(&buf[..(size as usize / 2).saturating_sub(1)]))
}

fn own_key() -> String {
    std::env::current_exe().map(|p| p.to_string_lossy().replace('\\', "#")).unwrap_or_default()
}

unsafe fn scan(own: &str) -> Vec<Use> {
    let mut out: Vec<Use> = Vec::new();
    for (kind, store) in [(Kind::Camera, "webcam"), (Kind::Mic, "microphone")] {
        for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
            let Some(root) = open(hive, &format!("{STORE}\\{store}"), KEY_READ) else { continue };
            let mut add = |parent: &Key, name: &str| {
                let start = qword(parent, name, w!("LastUsedTimeStart"));
                if start == 0 || out.iter().any(|u| u.kind == kind && u.key.eq_ignore_ascii_case(name)) {
                    return;
                }
                let stop = qword(parent, name, w!("LastUsedTimeStop"));
                out.push(Use { kind, key: name.to_owned(), app: friendly(name), start, stop, own: name.eq_ignore_ascii_case(own) });
            };
            for name in subkeys(&root) {
                if name.eq_ignore_ascii_case("NonPackaged") {
                    if let Some(desktop) = open(root.0, "NonPackaged", KEY_READ) {
                        for exe in subkeys(&desktop) {
                            add(&desktop, &exe);
                        }
                    }
                } else {
                    add(&root, &name);
                }
            }
        }
    }
    out.sort_by(|a, b| b.active().cmp(&a.active()).then(if a.active() { b.start.cmp(&a.start) } else { b.stop.cmp(&a.stop) }));
    out
}

/// Live users right now, read once (diagnostics): camera monitor reports arrive asynchronously, so this
/// waits up to `wait` for the first one.
#[allow(dead_code)]
pub fn sample_live(wait: Duration) -> (usize, usize) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        let cameras: Arc<Mutex<Vec<u32>>> = Default::default();
        let event = CreateEventW(None, false, false, PCWSTR::null()).unwrap_or_default();
        let callback: IMFSensorActivitiesReportCallback = CameraActivity { pids: cameras.clone(), wake: event.0 as isize }.into();
        let monitor = MFCreateSensorActivityMonitor(&callback).and_then(|m| m.Start().map(|_| m));
        if monitor.is_ok() {
            WaitForSingleObject(event, wait.as_millis() as u32);
        }
        let mics = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL).map(|e| mic_pids(&e).len()).unwrap_or(0);
        if let Ok(m) = monitor {
            let _ = m.Stop();
        }
        let n = cameras.lock().unwrap().len();
        (n, mics)
    }
}

/// Current state, read once (start-up).
pub fn snapshot() -> Status {
    Status { uses: unsafe { scan(&own_key()) }, camera_blocked: camera_blocked(), devices: camera_devices() }
}

pub fn camera_blocked() -> bool {
    unsafe { text(HKEY_CURRENT_USER, &format!("{STORE}\\webcam"), w!("Value")).is_some_and(|v| v.eq_ignore_ascii_case("Deny")) }
}

/// Windows' "Let apps access your camera". Off blocks every app the next time it opens the camera.
pub fn set_camera_blocked(block: bool) -> bool {
    unsafe {
        let mut key = HKEY::default();
        let path = HSTRING::from(format!("{STORE}\\webcam"));
        if RegCreateKeyExW(HKEY_CURRENT_USER, &path, 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut key, None).is_err() {
            crate::log::warn("camera consent key could not be opened");
            return false;
        }
        let key = Key(key);
        let wide: Vec<u16> = if block { "Deny" } else { "Allow" }.encode_utf16().chain(Some(0)).collect();
        let bytes = std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2);
        let ok = RegSetValueExW(key.0, w!("Value"), 0, REG_SZ, Some(bytes)).is_ok();
        crate::log::info(&format!("camera for apps: {} ({})", if block { "off" } else { "on" }, if ok { "done" } else { "refused" }));
        ok
    }
}

/// Receives Windows' camera activity reports: the processes streaming from a camera right now.
#[implement(IMFSensorActivitiesReportCallback)]
struct CameraActivity {
    pids: Arc<Mutex<Vec<u32>>>,
    wake: isize,
}

impl IMFSensorActivitiesReportCallback_Impl for CameraActivity_Impl {
    fn OnActivitiesReport(&self, report: Option<&IMFSensorActivitiesReport>) -> Result<()> {
        let mut pids = Vec::new();
        if let Some(report) = report {
            unsafe {
                for i in 0..report.GetCount()? {
                    let Ok(sensor) = report.GetActivityReport(i) else { continue };
                    // Audio endpoints may report here too: only cameras count.
                    let mut link = [0u16; 512];
                    let mut written = 0u32;
                    if sensor.GetSymbolicLink(&mut link, &mut written).is_ok() {
                        let link = String::from_utf16_lossy(&link[..(written as usize).min(link.len())]).to_lowercase();
                        if link.contains("2eef81be") || link.contains("6994ad04") || link.contains("e6327cad") {
                            continue;
                        }
                    }
                    for j in 0..sensor.GetProcessCount().unwrap_or(0) {
                        let Ok(p) = sensor.GetProcessActivity(j) else { continue };
                        if p.GetStreamingState().is_ok_and(|s| s.as_bool()) {
                            if let Ok(pid) = p.GetProcessId() {
                                if pid != 0 && !pids.contains(&pid) {
                                    pids.push(pid);
                                }
                            }
                        }
                    }
                }
            }
        }
        let changed = {
            let mut current = self.pids.lock().unwrap();
            let changed = *current != pids;
            *current = pids;
            changed
        };
        if changed {
            unsafe {
                let _ = SetEvent(HANDLE(self.wake as *mut c_void));
            }
        }
        Ok(())
    }
}

/// Full path of a process, as a usage-log style key ('#' for '\').
unsafe fn process_key(pid: u32) -> String {
    let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return "Unknown app".to_owned() };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = CloseHandle(h);
    if ok { String::from_utf16_lossy(&buf[..len as usize]).replace('\\', "#") } else { "Unknown app".to_owned() }
}

/// Processes recording from any microphone right now (active capture sessions).
unsafe fn mic_pids(e: &IMMDeviceEnumerator) -> Vec<u32> {
    let mut out = Vec::new();
    let Ok(list) = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return out };
    for i in 0..list.GetCount().unwrap_or(0) {
        let Ok(device) = list.Item(i) else { continue };
        let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
        let Ok(sessions) = manager.GetSessionEnumerator() else { continue };
        for j in 0..sessions.GetCount().unwrap_or(0) {
            let Ok(session) = sessions.GetSession(j) else { continue };
            if session.GetState().ok() != Some(AudioSessionStateActive) {
                continue;
            }
            if let Ok(pid) = session.cast::<IAudioSessionControl2>().and_then(|s| s.GetProcessId()) {
                if pid != 0 && !out.contains(&pid) {
                    out.push(pid);
                }
            }
        }
    }
    out
}

/// Keep the live history in a file so "Recent activity" survives a restart (Settings › More).
pub static KEEP_HISTORY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Battery saver: microphones are checked every 3 s instead of every second.
pub static SLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static FORGET: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn history_file() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-privacy-history.txt")
}

/// Deletes the saved history (the watcher also drops what it has in memory).
pub fn forget_history() {
    let _ = std::fs::remove_file(history_file());
    FORGET.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// "camera|Teams|start|stop" per line; app names only, entries older than a week are dropped.
pub fn encode_history(history: &[Use]) -> String {
    history
        .iter()
        .filter(|u| !u.own)
        .map(|u| format!("{}|{}|{}|{}", if u.kind == Kind::Camera { "camera" } else { "mic" }, u.app.replace('|', " "), u.start, u.stop))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn decode_history(text: &str, now: u64) -> Vec<Use> {
    const WEEK: u64 = 7 * 24 * 3600 * 10_000_000;
    text.lines()
        .filter_map(|l| {
            let mut p = l.split('|');
            let kind = match p.next()? { "camera" => Kind::Camera, "mic" => Kind::Mic, _ => return None };
            let app = p.next()?.to_owned();
            let start: u64 = p.next()?.parse().ok()?;
            let stop: u64 = p.next()?.parse().ok()?;
            // A use still "active" in the file ended when the island stopped: close it at its start.
            let stop = if stop <= start { start + 1 } else { stop };
            (now.saturating_sub(stop) < WEEK && !app.is_empty()).then(|| Use { kind, key: app.clone(), app, start, stop, own: false })
        })
        .collect()
}

/// Keeps one entry per (kind, app) seen live during this session: start when first seen, stop when gone.
fn track(history: &mut Vec<Use>, live: &[(Kind, String, bool)], now: u64) {
    for (kind, key, own) in live {
        let app = friendly(key);
        match history.iter_mut().find(|u| u.kind == *kind && u.app == app) {
            Some(u) if !u.active() => {
                u.start = now;
                u.stop = 0;
            }
            Some(_) => {}
            None => history.push(Use { kind: *kind, key: key.clone(), app, start: now, stop: 0, own: *own }),
        }
    }
    for u in history.iter_mut().filter(|u| u.active()) {
        if !live.iter().any(|(k, key, _)| *k == u.kind && friendly(key) == u.app) {
            u.stop = now.max(u.start + 1);
        }
    }
}

/// Live uses first, then the registry log for apps not seen live; same order as `scan`.
fn merge(history: &[Use], log: Vec<Use>) -> Vec<Use> {
    let mut uses = history.to_vec();
    for u in log {
        if !uses.iter().any(|v| v.kind == u.kind && v.app == u.app) {
            uses.push(u);
        }
    }
    uses.sort_by(|a, b| b.active().cmp(&a.active()).then(if a.active() { b.start.cmp(&a.start) } else { b.stop.cmp(&a.stop) }));
    uses
}

/// Watches camera and microphone use and posts WM_PRIVACY to `hwnd` on every change: at once for cameras
/// (Windows reports them) and the registry log, within a second for microphones.
pub fn watch(status: Arc<Mutex<Status>>, hwnd: isize) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = MFStartup(MF_VERSION, MFSTARTUP_LITE);
        let own = own_key();
        let me = GetCurrentProcessId();
        let event = CreateEventW(None, false, false, PCWSTR::null()).ok();
        let cameras: Arc<Mutex<Vec<u32>>> = Default::default();
        let _monitor = event.and_then(|e| {
            let callback: IMFSensorActivitiesReportCallback = CameraActivity { pids: cameras.clone(), wake: e.0 as isize }.into();
            let monitor = MFCreateSensorActivityMonitor(&callback).ok()?;
            monitor.Start().ok()?;
            Some(monitor)
        });
        let audio: Option<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
        let keys: Vec<Key> = ["webcam", "microphone"]
            .iter()
            .filter_map(|k| open(HKEY_CURRENT_USER, &format!("{STORE}\\{k}"), KEY_READ | KEY_NOTIFY))
            .collect();
        let mut history: Vec<Use> = if KEEP_HISTORY.load(std::sync::atomic::Ordering::Relaxed) {
            decode_history(&std::fs::read_to_string(history_file()).unwrap_or_default(), filetime_now())
        } else {
            Vec::new()
        };
        let mut saved = encode_history(&history);
        let mut round = 0u32;
        loop {
            if FORGET.swap(false, std::sync::atomic::Ordering::Relaxed) {
                history.retain(|u| u.active());
            }
            if let Some(e) = event {
                for k in &keys {
                    let _ = RegNotifyChangeKeyValue(k.0, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET, e, true);
                }
            }
            let mut live: Vec<(Kind, String, bool)> = Vec::new();
            let camera_pids = cameras.lock().unwrap().clone();
            for pid in camera_pids {
                live.push((Kind::Camera, process_key(pid), pid == me));
            }
            if let Some(e) = &audio {
                for pid in mic_pids(e) {
                    live.push((Kind::Mic, process_key(pid), pid == me));
                }
            }
            track(&mut history, &live, filetime_now());
            if KEEP_HISTORY.load(std::sync::atomic::Ordering::Relaxed) {
                let text = encode_history(&history);
                if text != saved {
                    let _ = std::fs::write(history_file(), &text);
                    saved = text;
                }
            }            let devices = if round % 10 == 0 { Some(camera_devices()) } else { None };
            round = round.wrapping_add(1);
            let uses = merge(&history, scan(&own));
            let blocked = camera_blocked();
            let changed = {
                let mut s = status.lock().unwrap();
                let next = Status { uses, camera_blocked: blocked, devices: devices.unwrap_or(s.devices) };
                let changed = *s != next;
                *s = next;
                changed
            };
            if changed {
                let _ = PostMessageW(HWND(hwnd as *mut c_void), WM_PRIVACY, WPARAM(0), LPARAM(0));
            }
            match event {
                Some(e) => {
                    WaitForSingleObject(e, if SLOW.load(std::sync::atomic::Ordering::Relaxed) { 3000 } else { 1000 });
                }
                None => std::thread::sleep(Duration::from_secs(1)),
            }
        }
    }
}
// ── Microphone ───────────────────────────────────────────────────────────────

unsafe fn device_id(d: &windows::Win32::Media::Audio::IMMDevice) -> String {
    match d.GetId() {
        Ok(p) => {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as *const c_void));
            s
        }
        Err(_) => String::new(),
    }
}

/// Volume control of the default microphone, to read its mute state.
pub fn default_mic() -> Option<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        e.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok()
    }
}

/// Mutes every active microphone, or unmutes the default one plus those listed in `ours` (the ones this app
/// muted, so a microphone the user had muted on purpose stays muted). Returns the ids that changed.
pub fn set_mics_muted(mute: bool, ours: &[String]) -> Vec<String> {
    let mut changed = Vec::new();
    unsafe {
        let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return changed };
        let default = e.GetDefaultAudioEndpoint(eCapture, eConsole).ok().map(|d| device_id(&d)).unwrap_or_default();
        let Ok(list) = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) else { return changed };
        for i in 0..list.GetCount().unwrap_or(0) {
            let Ok(d) = list.Item(i) else { continue };
            let id = device_id(&d);
            let Ok(v) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { continue };
            let muted = v.GetMute().map(|b| b.as_bool()).unwrap_or(false);
            let wanted = mute || id == default || ours.contains(&id);
            if muted != mute && wanted && v.SetMute(mute, std::ptr::null()).is_ok() {
                changed.push(id);
            }
        }
    }
    changed
}

// ── Camera devices (Device Manager level) ────────────────────────────────────

const CAMERA_CLASS: GUID = GUID::from_u128(0xca3e7ab9_b4c3_4ae6_8251_579ef933890f);
const IMAGE_CLASS: GUID = GUID::from_u128(0x6bdd1fc6_810f_11d0_bec7_08002be2092f);

unsafe fn property(set: HDEVINFO, d: &SP_DEVINFO_DATA, p: SETUP_DI_REGISTRY_PROPERTY) -> String {
    let mut buf = [0u8; 512];
    if SetupDiGetDeviceRegistryPropertyW(set, d, p, None, Some(&mut buf), None).is_err() {
        return String::new();
    }
    let wide: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    String::from_utf16_lossy(&wide)
}

/// Infrared cameras (Windows Hello face sign-in) are left alone.
pub fn is_infrared(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("infrared") || low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ir")
}

/// Calls `f` for each webcam: the Camera class, plus USB video devices still filed under Imaging (not scanners).
unsafe fn each_camera(mut f: impl FnMut(HDEVINFO, &SP_DEVINFO_DATA, bool)) {
    for (class, image) in [(CAMERA_CLASS, false), (IMAGE_CLASS, true)] {
        let Ok(set) = SetupDiGetClassDevsW(Some(&class), PCWSTR::null(), HWND::default(), DIGCF_PRESENT) else { continue };
        for i in 0.. {
            let mut d = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut d).is_err() {
                break;
            }
            if image && !property(set, &d, SETUP_DI_REGISTRY_PROPERTY(4)).eq_ignore_ascii_case("usbvideo") {
                continue; // SPDRP_SERVICE: only the USB video class driver
            }
            let mut name = property(set, &d, SPDRP_FRIENDLYNAME);
            if name.is_empty() {
                name = property(set, &d, SPDRP_DEVICEDESC);
            }
            if is_infrared(&name) {
                continue;
            }
            let (mut status, mut problem) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
            let disabled = CM_Get_DevNode_Status(&mut status, &mut problem, d.DevInst, 0) == CR_SUCCESS && problem == CM_PROB_DISABLED;
            f(set, &d, disabled);
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
}

pub fn camera_devices() -> Devices {
    let mut out = Devices::default();
    unsafe {
        each_camera(|_, _, disabled| {
            out.total += 1;
            out.disabled += usize::from(disabled);
        });
    }
    out
}

/// Runs in the elevated copy started with `--camera-device on|off`. Exit code: 0 done, 2 failed, 3 no camera.
pub fn device_helper(enable: bool) -> i32 {
    let (mut found, mut failed) = (0, 0);
    unsafe {
        each_camera(|set, d, disabled| {
            found += 1;
            if disabled != enable {
                return;
            }
            let params = SP_PROPCHANGE_PARAMS {
                ClassInstallHeader: SP_CLASSINSTALL_HEADER { cbSize: std::mem::size_of::<SP_CLASSINSTALL_HEADER>() as u32, InstallFunction: DIF_PROPERTYCHANGE },
                StateChange: if enable { DICS_ENABLE } else { DICS_DISABLE },
                Scope: DICS_FLAG_GLOBAL,
                HwProfile: 0,
            };
            let ok = SetupDiSetClassInstallParamsW(set, Some(d), Some(&params.ClassInstallHeader), std::mem::size_of::<SP_PROPCHANGE_PARAMS>() as u32).is_ok()
                && SetupDiCallClassInstaller(DIF_PROPERTYCHANGE, set, Some(d)).is_ok();
            failed += i32::from(!ok);
        });
    }
    if found == 0 { 3 } else if failed > 0 { 2 } else { 0 }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceOutcome { Done, Cancelled, Failed, NoCamera }

/// Turns every camera off (or back on) in Device Manager through an elevated copy of Rusty Island:
/// Windows asks for administrator approval. Runs in the background; posts WM_PRIVACY when finished.
pub fn switch_devices(enable: bool, status: Arc<Mutex<Status>>, outcome: Arc<Mutex<Option<DeviceOutcome>>>, hwnd: isize) {
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let exe = HSTRING::from(std::env::current_exe().unwrap_or_default().as_os_str());
        let args = HSTRING::from(if enable { "--camera-device on" } else { "--camera-device off" });
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: w!("runas"),
            lpFile: PCWSTR(exe.as_ptr()),
            lpParameters: PCWSTR(args.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        let result = match ShellExecuteExW(&mut info) {
            Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => DeviceOutcome::Cancelled,
            Err(_) => DeviceOutcome::Failed,
            Ok(()) if info.hProcess.is_invalid() => DeviceOutcome::Failed,
            Ok(()) => {
                WaitForSingleObject(info.hProcess, INFINITE);
                let mut code = 2u32;
                let _ = GetExitCodeProcess(info.hProcess, &mut code);
                let _ = CloseHandle(info.hProcess);
                match code { 0 => DeviceOutcome::Done, 3 => DeviceOutcome::NoCamera, _ => DeviceOutcome::Failed }
            }
        };
        status.lock().unwrap().devices = camera_devices();
        crate::log::info(&format!("camera device {}: {:?}", if enable { "on" } else { "off" }, result));
        *outcome.lock().unwrap() = Some(result);
        let _ = PostMessageW(HWND(hwnd as *mut c_void), WM_PRIVACY, WPARAM(0), LPARAM(0));
    });
}

// ── Mirror ───────────────────────────────────────────────────────────────────

pub const MIRROR_W: usize = 480;
pub const MIRROR_H: usize = 270;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MirrorState { Starting, Live, Blocked, NoCamera, Busy, Failed }

pub struct MirrorShared {
    pub state: MirrorState,
    /// Frame number and pixels (premultiplied BGRA, MIRROR_W × MIRROR_H, already flipped like a mirror).
    pub frame: Option<(u64, Vec<u8>)>,
}

/// Live camera preview, shown only on this PC: frames stay in memory and are never saved or sent.
/// Dropping it releases the camera.
pub struct Mirror {
    stop: Arc<AtomicBool>,
    pub shared: Arc<Mutex<MirrorShared>>,
}

impl Mirror {
    pub fn start(hwnd: isize) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(MirrorShared { state: MirrorState::Starting, frame: None }));
        let (s, sh) = (stop.clone(), shared.clone());
        std::thread::spawn(move || {
            let state = run_mirror(&s, &sh, hwnd).err().unwrap_or(MirrorState::Live);
            if state != MirrorState::Live {
                sh.lock().unwrap().state = state;
                unsafe {
                    let _ = PostMessageW(HWND(hwnd as *mut c_void), WM_PRIVACY, WPARAM(0), LPARAM(0));
                }
            }
        });
        Mirror { stop, shared }
    }
}

impl Mirror {
    /// A mirror that shows a fixed picture, without touching the camera (snapshot tooling).
    #[allow(dead_code)]
    pub fn still(state: MirrorState, frame: Option<Vec<u8>>) -> Self {
        let shared = MirrorShared { state, frame: frame.map(|px| (1, px)) };
        Mirror { stop: Arc::new(AtomicBool::new(true)), shared: Arc::new(Mutex::new(shared)) }
    }
}

impl Drop for Mirror {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run_mirror(stop: &AtomicBool, shared: &Mutex<MirrorShared>, hwnd: isize) -> std::result::Result<(), MirrorState> {
    use windows::Media::Capture::Frames::{MediaFrameReaderStartStatus, MediaFrameSource, MediaFrameSourceKind};
    use windows::Media::Capture::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let classify = |e: Error| {
        let code = e.code().0 as u32;
        match code {
            0x8007_0005 => MirrorState::Blocked,                // E_ACCESSDENIED: camera turned off for apps
            0xC00D_3704 | 0xC00D_ABE4 => MirrorState::Busy,     // another app holds it / preempted
            0xC00D_ABE0 | 0x8007_0490 => MirrorState::NoCamera, // no capture device
            _ => MirrorState::Failed,
        }
    };
    let init = |mode: MediaCaptureSharingMode| -> Result<MediaCapture> {
        let capture = MediaCapture::new()?;
        let settings = MediaCaptureInitializationSettings::new()?;
        settings.SetStreamingCaptureMode(StreamingCaptureMode::Video)?;
        settings.SetMemoryPreference(MediaCaptureMemoryPreference::Cpu)?;
        settings.SetSharingMode(mode)?;
        capture.InitializeWithSettingsAsync(&settings)?.get()?;
        Ok(capture)
    };
    // Exclusive first; when a call app already holds the camera, read its stream instead.
    let capture = match init(MediaCaptureSharingMode::ExclusiveControl) {
        Ok(c) => c,
        Err(e) if classify(e.clone()) == MirrorState::Blocked => return Err(MirrorState::Blocked),
        Err(_) => init(MediaCaptureSharingMode::SharedReadOnly).map_err(classify)?,
    };
    let mut best: Option<(u8, MediaFrameSource)> = None;
    let sources = capture.FrameSources().map_err(classify)?;
    let it = sources.First().map_err(classify)?;
    while it.HasCurrent().unwrap_or(false) {
        if let Ok(source) = it.Current().and_then(|p| p.Value()) {
            if let Ok(info) = source.Info() {
                if info.SourceKind().ok() == Some(MediaFrameSourceKind::Color) {
                    let rank = match info.MediaStreamType() {
                        Ok(MediaStreamType::VideoPreview) => 3,
                        Ok(MediaStreamType::VideoRecord) => 2,
                        _ => 1,
                    };
                    if best.as_ref().map_or(true, |(r, _)| rank > *r) {
                        best = Some((rank, source));
                    }
                }
            }
        }
        let _ = it.MoveNext();
    }
    let Some((_, source)) = best else { return Err(MirrorState::NoCamera) };
    let subtype = windows::Media::MediaProperties::MediaEncodingSubtypes::Bgra8().map_err(classify)?;
    let reader = capture.CreateFrameReaderWithSubtypeAsync(&source, &subtype).and_then(|op| op.get()).map_err(classify)?;
    match reader.StartAsync().and_then(|op| op.get()) {
        Ok(MediaFrameReaderStartStatus::Success) => {}
        Ok(MediaFrameReaderStartStatus::DeviceNotAvailable) => return Err(MirrorState::Busy),
        Ok(_) => return Err(MirrorState::Failed),
        Err(e) => return Err(classify(e)),
    }
    let mut id = 0u64;
    while !stop.load(Ordering::Relaxed) {
        if let Ok(frame) = reader.TryAcquireLatestFrame() {
            if let Some(px) = frame_pixels(&frame) {
                id += 1;
                let mut s = shared.lock().unwrap();
                s.frame = Some((id, px));
                if s.state != MirrorState::Live {
                    s.state = MirrorState::Live;
                    unsafe {
                        let _ = PostMessageW(HWND(hwnd as *mut c_void), WM_PRIVACY, WPARAM(0), LPARAM(0));
                    }
                }
            }
            let _ = frame.Close();
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let _ = reader.StopAsync().and_then(|op| op.get());
    let _ = reader.Close();
    let _ = capture.Close();
    Ok(())
}

fn frame_pixels(frame: &windows::Media::Capture::Frames::MediaFrameReference) -> Option<Vec<u8>> {
    use windows::Graphics::Imaging::*;
    use windows::Win32::System::WinRT::IMemoryBufferByteAccess;
    let mut bitmap = frame.VideoMediaFrame().ok()?.SoftwareBitmap().ok()?;
    if bitmap.BitmapPixelFormat().ok()? != BitmapPixelFormat::Bgra8 {
        bitmap = SoftwareBitmap::Convert(&bitmap, BitmapPixelFormat::Bgra8).ok()?;
    }
    let (w, h) = (bitmap.PixelWidth().ok()? as usize, bitmap.PixelHeight().ok()? as usize);
    let buffer = bitmap.LockBuffer(BitmapBufferAccessMode::Read).ok()?;
    let plane = buffer.GetPlaneDescription(0).ok()?;
    let reference = buffer.CreateReference().ok()?;
    let out = {
        let access: IMemoryBufferByteAccess = reference.cast().ok()?;
        let (mut data, mut len) = (std::ptr::null_mut(), 0u32);
        unsafe { access.GetBuffer(&mut data, &mut len).ok()? };
        if data.is_null() {
            return None;
        }
        let src = unsafe { std::slice::from_raw_parts(data as *const u8, len as usize) };
        mirror_scale(src, plane.StartIndex.max(0) as usize, plane.Stride.max(0) as usize, w, h, MIRROR_W, MIRROR_H)
    };
    let _ = reference.Close();
    let _ = buffer.Close();
    let _ = bitmap.Close();
    Some(out)
}

/// Centre-crops a BGRA image to the output's shape, scales it (2 × 2 average) and flips it left to right,
/// like a mirror. Alpha becomes opaque.
pub fn mirror_scale(src: &[u8], start: usize, stride: usize, w: usize, h: usize, ow: usize, oh: usize) -> Vec<u8> {
    let mut out = vec![0u8; ow * oh * 4];
    if w < 2 || h < 2 || stride < w * 4 {
        return out;
    }
    let (cw, ch) = if w * oh > h * ow { (h * ow / oh, h) } else { (w, w * oh / ow) };
    let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
    let at = |x: usize, y: usize, c: usize| -> u32 { src.get(start + y * stride + x * 4 + c).copied().unwrap_or(0) as u32 };
    for y in 0..oh {
        let sy = (y0 + y * ch / oh).min(h - 2);
        for x in 0..ow {
            let sx = (x0 + (ow - 1 - x) * cw / ow).min(w - 2);
            let o = (y * ow + x) * 4;
            for c in 0..3 {
                out[o + c] = ((at(sx, sy, c) + at(sx + 1, sy, c) + at(sx, sy + 1, c) + at(sx + 1, sy + 1, c) + 2) / 4) as u8;
            }
            out[o + 3] = 255;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_packaged_and_desktop_apps() {
        assert_eq!(friendly("MSTeams_8wekyb3d8bbwe"), "Teams");
        assert_eq!(friendly("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Camera");
        assert_eq!(friendly("C:#Users#me#AppData#Roaming#Zoom#bin#Zoom.exe"), "Zoom");
        assert_eq!(friendly("C:#Program Files#Google#Chrome#Application#chrome.exe"), "Chrome");
        assert_eq!(friendly("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe"), "Sound Recorder");
        assert_eq!(friendly("Contoso.PhotoBoothPro_abc123"), "Photo Booth Pro");
        assert_eq!(friendly("C:#Tools#my-recorder.exe"), "My recorder");
    }

    #[test]
    fn usage_status_and_ordering() {
        let u = |kind, key: &str, start, stop, own| Use { kind, key: key.into(), app: friendly(key), start, stop, own };
        let s = Status {
            uses: vec![u(Kind::Camera, "C:#x#ilot.exe", 50, 0, true), u(Kind::Mic, "C:#x#Discord.exe", 40, 0, false), u(Kind::Camera, "MSTeams_x", 10, 20, false)],
            ..Default::default()
        };
        assert!(s.live(Kind::Camera) && !s.live_others(Kind::Camera));
        assert!(s.live_others(Kind::Mic));
        assert_eq!(s.users(Kind::Mic)[0].app, "Discord");
        let recent: Vec<_> = s.recent(30, 5).iter().map(|u| u.app.as_str()).collect();
        assert_eq!(recent, ["Discord", "Teams"]);
        assert_eq!(minutes(0, 600_000_000 * 12 + 5), 12);
    }

    /// Reads this PC's real state (nothing is changed) and prints counts only. Run with --ignored.
    #[test]
    #[ignore]
    fn reads_live_state_without_changing_it() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let s = snapshot();
        let active = s.uses.iter().filter(|u| u.active()).count();
        let mic = default_mic().map(|m| unsafe { m.GetMute() }.map(|b| b.as_bool()));
        println!(
            "uses recorded: {} (camera {}, mic {}), active now: {}, camera blocked: {}, cameras: {} ({} disabled), default mic readable: {:?}",
            s.uses.len(),
            s.uses.iter().filter(|u| u.kind == Kind::Camera).count(),
            s.uses.iter().filter(|u| u.kind == Kind::Mic).count(),
            active,
            s.camera_blocked,
            s.devices.total,
            s.devices.disabled,
            mic.as_ref().map(|r| r.is_ok())
        );
        let (cams, mics) = sample_live(Duration::from_millis(1500));
        println!("live now: {cams} process(es) streaming a camera, {mics} process(es) recording a microphone");
        assert!(s.uses.iter().all(|u| !u.app.is_empty()));
    }

    #[test]
    fn saved_history_round_trips_and_expires() {
        let now = 200 * 24 * 3600 * 10_000_000u64;
        let day = 24 * 3600 * 10_000_000u64;
        let h = vec![
            Use { kind: Kind::Camera, key: "x".into(), app: "Teams".into(), start: now - day, stop: now - day + 50, own: false },
            Use { kind: Kind::Mic, key: "y".into(), app: "Zoom".into(), start: now - 9 * day, stop: now - 9 * day + 5, own: false },
            Use { kind: Kind::Mic, key: "z".into(), app: "Rusty Island".into(), start: now, stop: 0, own: true },
            Use { kind: Kind::Mic, key: "d".into(), app: "Discord".into(), start: now - 10, stop: 0, own: false },
        ];
        let back = decode_history(&encode_history(&h), now);
        let names: Vec<&str> = back.iter().map(|u| u.app.as_str()).collect();
        assert_eq!(names, ["Teams", "Discord"]);
        assert!(back.iter().all(|u| !u.active()));
    }

    #[test]
    fn tracks_live_use_start_stop_and_restart() {
        let mut h = Vec::new();
        let teams = (Kind::Camera, "C:#x#ms-teams.exe".to_owned(), false);
        track(&mut h, &[teams.clone()], 100);
        assert_eq!((h.len(), h[0].start, h[0].active()), (1, 100, true));
        track(&mut h, &[teams.clone()], 200);
        assert_eq!(h[0].start, 100);
        track(&mut h, &[], 300);
        assert_eq!((h[0].stop, h[0].active()), (300, false));
        track(&mut h, &[teams], 400);
        assert_eq!((h.len(), h[0].start, h[0].active()), (1, 400, true));
        let log = vec![Use { kind: Kind::Camera, key: "MSTeams_x".into(), app: "Teams".into(), start: 1, stop: 2, own: false }, Use { kind: Kind::Mic, key: "C:#x#zoom.exe".into(), app: "Zoom".into(), start: 1, stop: 50, own: false }];
        let merged = merge(&h, log);
        assert_eq!(merged.iter().map(|u| u.app.as_str()).collect::<Vec<_>>(), ["Teams", "Zoom"]);
    }

    #[test]
    fn leaves_infrared_cameras_alone() {
        assert!(is_infrared("Integrated IR Camera"));
        assert!(is_infrared("Windows Hello Infrared Sensor"));
        assert!(!is_infrared("HD Webcam"));
        assert!(!is_infrared("Logitech BRIO Stream"));
    }

    #[test]
    fn mirror_scale_crops_flips_and_averages() {
        // 4 × 2 source, wider than the 1:1 output: the centre 2 × 2 is kept, then flipped.
        let mut src = Vec::new();
        for _y in 0..2 {
            for x in 0..4u8 {
                src.extend_from_slice(&[x * 10, 0, 0, 0]);
            }
        }
        let out = mirror_scale(&src, 0, 16, 4, 2, 2, 2);
        // Left output pixel comes from the right of the crop (x = 2, averaged with x = 3 at the edge clamp).
        assert_eq!(out[3], 255);
        assert!(out[0] > out[4], "mirrored: {} then {}", out[0], out[4]);
        assert_eq!(out.len(), 16);
    }
}
