//! System signals for the island, gathered on one background thread: volume and brightness changes,
//! battery level and charger, new screenshots, network and VPN, Bluetooth headphone battery, battery saver.
//! Changes are queued as events and the window is woken with WM_WATCH; everything is read-only.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPROPKEY, DEVPROPTYPE, DEVPROP_TYPE_BYTE, DEVPKEY_Device_FriendlyName};
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::NetworkManagement::IpHelper::{GetAdaptersAddresses, GAA_FLAG_INCLUDE_GATEWAYS, IP_ADAPTER_ADDRESSES_LH};
use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager, NLM_ENUM_NETWORK_CONNECTED};
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Wmi::{IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY};
use windows::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Screenshots, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub const WM_WATCH: u32 = WM_APP + 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum NetKind {
    #[default]
    Ethernet,
    WiFi,
    Cellular,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Net {
    pub kind: NetKind,
    /// Network profile name (the Wi-Fi name for Wi-Fi), empty when Windows has none.
    pub name: String,
    pub vpn: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Volume { level: f32, muted: bool },
    Brightness(u8),
    BatteryLow(u8),
    Charger(bool),
    Screenshot(PathBuf),
    /// None: offline.
    Network(Option<Net>),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info {
    pub network: Option<Net>,
    /// Bluetooth devices that report a battery level: (name, percent).
    pub headphones: Vec<(String, u8)>,
    /// Windows' battery saver is on.
    pub saver: bool,
    /// Screen brightness in percent, when a screen reports it, and which screens the slider changes.
    pub light: Option<u8>,
    pub light_kind: crate::light::Kind,
    /// Output volume 0–1 and mute, for the tray menu slider.
    pub volume: Option<(f32, bool)>,
}

#[derive(Default)]
pub struct Watch {
    pub events: Mutex<VecDeque<Event>>,
    pub info: Mutex<Info>,
    /// Brightness asked for by the slider, applied by the watch thread (DDC/CI is slow).
    pub set_light: Mutex<Option<u8>>,
}

impl Watch {
    /// Asks for a new brightness; only the latest request is applied.
    pub fn request_light(&self, level: u8) {
        *self.set_light.lock().unwrap() = Some(level.min(100));
        self.info.lock().unwrap().light = Some(level.min(100));
    }
}

/// Mutes or unmutes the default speakers.
pub unsafe fn set_mute(muted: bool) {
    let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
    if let Some((_, ep)) = default_speakers(&e) {
        let _ = ep.SetMute(muted, std::ptr::null());
    }
}

/// Sets the output volume (0–1) of the default speakers; unmutes when raised above zero.
pub unsafe fn set_volume(level: f32) {
    let Ok(e) = CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) else { return };
    if let Some((_, ep)) = default_speakers(&e) {
        let _ = ep.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null());
        if level > 0.0 {
            let _ = ep.SetMute(false, std::ptr::null());
        }
    }
}

impl Watch {
    fn push(&self, hwnd: isize, e: Event) {
        let mut q = self.events.lock().unwrap();
        // Only the latest volume / brightness level matters.
        if matches!(e, Event::Volume { .. }) {
            q.retain(|x| !matches!(x, Event::Volume { .. }));
        }
        if matches!(e, Event::Brightness(_)) {
            q.retain(|x| !matches!(x, Event::Brightness(_)));
        }
        q.push_back(e);
        drop(q);
        unsafe {
            let _ = PostMessageW(HWND(hwnd as *mut c_void), WM_WATCH, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn start(hwnd: isize) -> Arc<Watch> {
    let watch: Arc<Watch> = Default::default();
    let w = watch.clone();
    let _ = std::thread::Builder::new().name("watch".into()).spawn(move || unsafe { run(w, hwnd) });
    watch
}

// ── Volume ─────────────────────────────────────────────────────────────────────

struct Volume {
    endpoint: Option<(String, IAudioEndpointVolume)>,
    checked: Instant,
    last: Option<(String, f32, bool)>,
}

pub(crate) unsafe fn default_speakers(e: &IMMDeviceEnumerator) -> Option<(String, IAudioEndpointVolume)> {
    let device = e.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
    let id = device.GetId().ok().map(|p| {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s
    })?;
    Some((id, device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).ok()?))
}

impl Volume {
    /// Some((level, muted)) when it changed on the same output device.
    unsafe fn poll(&mut self, e: &IMMDeviceEnumerator) -> Option<(f32, bool)> {
        if self.endpoint.is_none() || self.checked.elapsed() > Duration::from_secs(3) {
            self.endpoint = default_speakers(e);
            self.checked = Instant::now();
        }
        let (id, ep) = self.endpoint.as_ref()?;
        let level = ep.GetMasterVolumeLevelScalar().ok()?;
        let muted = ep.GetMute().ok()?.as_bool();
        let now = (id.clone(), (level * 100.0).round() / 100.0, muted);
        let changed = match &self.last {
            Some((last_id, l, m)) => last_id == &now.0 && ((l - now.1).abs() > 0.005 || *m != now.2),
            None => false,
        };
        self.last = Some(now);
        changed.then_some((level, muted))
    }
}

// ── Brightness: laptop panels through WMI (external monitors: see light.rs) ──────────────

pub(crate) unsafe fn wmi() -> Option<IWbemServices> {
    let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).ok()?;
    let server = locator.ConnectServer(&BSTR::from("ROOT\\WMI"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None).ok()?;
    let _ = CoSetProxyBlanket(&server, 10, 0, PCWSTR::null(), RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE);
    Some(server)
}

pub(crate) unsafe fn brightness(server: &IWbemServices) -> Option<u8> {
    let rows = server
        .ExecQuery(&BSTR::from("WQL"), &BSTR::from("SELECT CurrentBrightness FROM WmiMonitorBrightness"), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)
        .ok()?;
    let mut row = [None; 1];
    let mut n = 0u32;
    if rows.Next(1000, &mut row, &mut n).is_err() || n == 0 {
        return None;
    }
    let obj = row[0].take()?;
    let mut v = VARIANT::default();
    obj.Get(w!("CurrentBrightness"), 0, &mut v, None, None).ok()?;
    i32::try_from(&v).ok().map(|b| b.clamp(0, 100) as u8)
}

// ── Screenshots ────────────────────────────────────────────────────────────────

pub fn screenshots_folder() -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const c_void));
        s.map(PathBuf::from)
    }
}

/// Newest image in the folder and its modification time.
fn newest_image(dir: &PathBuf) -> Option<(SystemTime, PathBuf)> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n.ends_with(".png") || n.ends_with(".jpg") || n.ends_with(".jpeg")
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t)
}

// ── Network ────────────────────────────────────────────────────────────────────

pub fn looks_like_vpn(description: &str, if_type: u32) -> bool {
    let d = description.to_lowercase();
    const NAMES: [&str; 14] = [
        "vpn", "wireguard", "wintun", "tap-windows", "openvpn", "nordlynx", "tailscale", "zerotier", "fortinet", "anyconnect",
        "globalprotect", "pangp", "proton", "mullvad",
    ];
    if_type == 23 || NAMES.iter().any(|n| d.contains(n))
}

pub(crate) unsafe fn network(nlm: Option<&INetworkListManager>) -> Option<Net> {
    let mut size = 32 * 1024u32;
    let mut buf = vec![0u8; size as usize];
    let mut status = GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
    if status == ERROR_BUFFER_OVERFLOW.0 {
        buf = vec![0u8; size as usize];
        status = GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
    }
    if status != 0 {
        return None;
    }
    let mut kind = None;
    let mut vpn = false;
    let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
    while let Some(a) = p.as_ref() {
        // Up (1) and with a default gateway: an adapter that reaches the network.
        if a.OperStatus.0 == 1 {
            let description = a.Description.to_string().unwrap_or_default();
            let routed = !a.FirstGatewayAddress.is_null();
            if looks_like_vpn(&description, a.IfType) {
                vpn = true;
            } else if routed && kind.is_none() {
                kind = Some(match a.IfType {
                    71 => NetKind::WiFi,
                    6 => NetKind::Ethernet,
                    243 | 244 => NetKind::Cellular,
                    _ => NetKind::Other,
                });
            }
        }
        p = a.Next;
    }
    let kind = kind?;
    let mut name = String::new();
    if let Some(nets) = nlm.and_then(|m| m.GetNetworks(NLM_ENUM_NETWORK_CONNECTED).ok()) {
        let mut one = [None; 1];
        if nets.Next(&mut one, None).is_ok() {
            if let Some(n) = one[0].take() {
                name = n.GetName().map(|b| b.to_string()).unwrap_or_default();
            }
        }
    }
    Some(Net { kind, name, vpn })
}

// ── Bluetooth headphones ─────────────────────────────────────────────────────────

/// Battery level property that Windows fills for Bluetooth hands-free and LE audio devices.
const BATTERY: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5), pid: 2 };

pub(crate) unsafe fn headphones() -> Vec<(String, u8)> {
    let mut out: Vec<(String, u8)> = Vec::new();
    let Ok(set) = SetupDiGetClassDevsW(None, PCWSTR::null(), HWND::default(), DIGCF_ALLCLASSES | DIGCF_PRESENT) else { return out };
    let mut i = 0;
    loop {
        let mut data = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        if SetupDiEnumDeviceInfo(set, i, &mut data).is_err() {
            break;
        }
        i += 1;
        let mut ty = DEVPROPTYPE(0);
        let mut level = [0u8; 1];
        if SetupDiGetDevicePropertyW(set, &data, &BATTERY, &mut ty, Some(&mut level), None, 0).is_err() || ty != DEVPROP_TYPE_BYTE {
            continue;
        }
        let mut name = [0u8; 512];
        let mut nty = DEVPROPTYPE(0);
        let mut size = 0u32;
        let label = if SetupDiGetDevicePropertyW(set, &data, &DEVPKEY_Device_FriendlyName, &mut nty, Some(&mut name), Some(&mut size), 0).is_ok() {
            let wide: Vec<u16> = name[..size as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
            clean_name(&String::from_utf16_lossy(&wide))
        } else {
            continue;
        };
        if level[0] <= 100 && !out.iter().any(|(n, _)| *n == label) {
            out.push((label, level[0]));
        }
    }
    let _ = SetupDiDestroyDeviceInfoList(set);
    out
}

/// "WH-1000XM4 Hands-Free AG" → "WH-1000XM4".
pub fn clean_name(name: &str) -> String {
    let mut s = name.trim().to_owned();
    for tail in [" Hands-Free AG Audio", " Hands-Free AG", " Hands-Free", " Avrcp Transport", " Stereo", " LE"] {
        if let Some(stripped) = s.strip_suffix(tail) {
            s = stripped.trim().to_owned();
        }
    }
    s
}

// ── The loop ─────────────────────────────────────────────────────────────────────

unsafe fn run(w: Arc<Watch>, hwnd: isize) {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    let audio: Option<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
    let nlm: Option<INetworkListManager> = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok();
    let mut volume = Volume { endpoint: None, checked: Instant::now(), last: None };
    let mut screens = crate::light::Light::open();
    let mut screens_opened = Instant::now();
    let mut light: Option<u8> = None;
    let mut charger: Option<bool> = None;
    let mut warned = (false, false);
    let shots = screenshots_folder();
    let mut newest_shot = shots.as_ref().and_then(newest_image).map(|(t, _)| t);
    let mut net: Option<Option<Net>> = None;
    let mut round: u64 = 0;
    loop {
        if let Some(e) = &audio {
            if let Some((level, muted)) = volume.poll(e) {
                w.push(hwnd, Event::Volume { level, muted });
            }
        }
        // Brightness: a level asked for by the slider first; then a read, about once a second on a laptop
        // and every 5 s over DDC/CI (each read is a message to the monitor). The screen list is refreshed
        // every 2 minutes, for monitors plugged in or out.
        let asked = w.set_light.lock().unwrap().take();
        if let Some(level) = asked {
            if !screens.set(level) {
                crate::log::warn("brightness: no screen accepted the new level");
            }
            light = Some(level);
        }
        let every = if matches!(screens.kind(), crate::light::Kind::Laptop | crate::light::Kind::Both) { 7 } else { 33 };
        if asked.is_none() && round % every == 0 && screens.kind() != crate::light::Kind::None {
            if let Some(b) = screens.read() {
                if light.is_some_and(|l| l != b) {
                    w.push(hwnd, Event::Brightness(b));
                }
                light = Some(b);
            }
        }
        if screens_opened.elapsed() > Duration::from_secs(120) && w.set_light.lock().unwrap().is_none() {
            drop(screens);
            screens = crate::light::Light::open();
            screens_opened = Instant::now();
        }
        {
            let mut info = w.info.lock().unwrap();
            info.light_kind = screens.kind();
            if info.light_kind == crate::light::Kind::None { info.light = None } else if asked.is_none() { info.light = light; }
            info.volume = volume.last.as_ref().map(|(_, l, m)| (*l, *m));
        }
        if round % 13 == 0 {
            let mut p = SYSTEM_POWER_STATUS::default();
            if GetSystemPowerStatus(&mut p).is_ok() {
                let has_battery = p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100;
                let plugged = p.ACLineStatus == 1;
                if has_battery {
                    if charger.is_some_and(|c| c != plugged) {
                        w.push(hwnd, Event::Charger(plugged));
                    }
                    charger = Some(plugged);
                    let level = p.BatteryLifePercent;
                    if plugged || level > 25 {
                        warned = (false, false);
                    } else if level <= 10 && !warned.1 {
                        warned = (true, true);
                        w.push(hwnd, Event::BatteryLow(level));
                    } else if level <= 20 && !warned.0 {
                        warned.0 = true;
                        w.push(hwnd, Event::BatteryLow(level));
                    }
                }
                let saver = p.SystemStatusFlag == 1;
                w.info.lock().unwrap().saver = saver;
            }
        }
        if round % 10 == 0 {
            if let Some(dir) = &shots {
                if let Some((t, path)) = newest_image(dir) {
                    if newest_shot.is_some_and(|n| t > n) || (newest_shot.is_none() && round > 0) {
                        w.push(hwnd, Event::Screenshot(path));
                    }
                    newest_shot = Some(t);
                }
            }
        }
        if round % 20 == 0 {
            let now = network(nlm.as_ref());
            if net.as_ref().is_some_and(|n| *n != now) {
                w.push(hwnd, Event::Network(now.clone()));
            }
            w.info.lock().unwrap().network = now.clone();
            net = Some(now);
        }
        if round % 400 == 0 {
            let list = headphones();
            w.info.lock().unwrap().headphones = list;
        }
        round = round.wrapping_add(1);
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_vpn_adapters_and_cleans_device_names() {
        assert!(looks_like_vpn("WireGuard Tunnel", 53));
        assert!(looks_like_vpn("TAP-Windows Adapter V9", 6));
        assert!(looks_like_vpn("Anything", 23));
        assert!(!looks_like_vpn("Intel(R) Wi-Fi 6E AX211 160MHz", 71));
        assert_eq!(clean_name("WH-1000XM4 Hands-Free AG"), "WH-1000XM4");
        assert_eq!(clean_name("Galaxy Buds2 Pro"), "Galaxy Buds2 Pro");
    }

    #[test]
    #[ignore]
    fn reads_signals_without_changing_anything() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let nlm: Option<INetworkListManager> = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok();
            let n = network(nlm.as_ref());
            println!(
                "network: {:?} (vpn {:?}, named {:?}) · headphones with battery: {} · brightness readable: {} · screenshots folder found: {}",
                n.as_ref().map(|n| n.kind),
                n.as_ref().map(|n| n.vpn),
                n.as_ref().map(|n| !n.name.is_empty()),
                headphones().len(),
                wmi().as_ref().and_then(|s| brightness(s)).is_some(),
                screenshots_folder().is_some_and(|p| p.exists()),
            );
        }
    }
}
