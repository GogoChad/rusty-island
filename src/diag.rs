//! `ilot.exe --diagnose`: checks, read-only, every Windows feature the island relies on and writes a plain
//! report (`%APPDATA%\rusty-island-diagnostic.txt`) that can be read or attached to a bug report.
//! It records yes/no and counts only: no app names, titles, network names or file names.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS};

pub fn path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-diagnostic.txt")
}

fn build() -> u32 {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let mut buf = [0u16; 32];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        let ok = RegGetValueW(
            HKEY_LOCAL_MACHINE,
            windows::core::w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
            windows::core::w!("CurrentBuildNumber"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
        .is_ok();
        if !ok {
            return 0;
        }
    }
    String::from_utf16_lossy(&buf).trim_end_matches('\0').trim().parse().unwrap_or(0)
}

struct Report {
    text: String,
    failed: usize,
}

impl Report {
    fn check(&mut self, name: &str, result: Result<String, String>) {
        let (mark, detail) = match result {
            Ok(d) => ("OK  ", d),
            Err(d) => {
                self.failed += 1;
                ("FAIL", d)
            }
        };
        let _ = writeln!(self.text, "[{mark}] {name:<34} {detail}");
    }
}

fn yes(ok: bool, good: &str, bad: &str) -> Result<String, String> {
    if ok { Ok(good.to_owned()) } else { Err(bad.to_owned()) }
}

/// Runs every check and writes the report; returns the number of failed checks.
pub fn run() -> usize {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let started = Instant::now();
    let mut r = Report { text: String::new(), failed: 0 };
    let b = build();
    let _ = writeln!(r.text, "Rusty Island {} · diagnostic · Windows build {b}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(r.text, "Read-only checks: nothing was changed on this PC.\n");

    r.check("Drawing (Direct2D, DirectWrite)", unsafe { crate::render::Renderer::new(200, 60, 96.0) }.map(|_| "ready".to_owned()).map_err(|e| e.message()));
    r.check("Graphics card (Direct3D 11)", unsafe {
        use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_HARDWARE;
        use windows::Win32::Graphics::Direct3D11::{D3D11CreateDevice, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION};
        let mut device = None;
        D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, None, D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, None)
            .map(|_| "GPU drawing available".to_owned())
            .map_err(|e| format!("CPU drawing will be used ({})", e.message()))
    });
    r.check("Now playing (media sessions)", {
        use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
        Manager::RequestAsync()
            .and_then(|op| op.get())
            .and_then(|m| m.GetSessions())
            .and_then(|s| s.Size())
            .map(|n| format!("{n} session(s)"))
            .map_err(|e| e.message())
    });
    let (cams, mics) = crate::privacy::sample_live(Duration::from_millis(800));
    r.check("Camera activity monitor", Ok(format!("{cams} app(s) using a camera now")));
    r.check("Microphone sessions", Ok(format!("{mics} app(s) recording now")));
    let devices = crate::privacy::camera_devices();
    r.check("Cameras (Device Manager)", yes(devices.total > 0, &format!("{} found, {} disabled", devices.total, devices.disabled), "no camera found"));
    r.check("Camera switch for apps", Ok(if crate::privacy::camera_blocked() { "currently OFF".into() } else { "currently on".into() }));
    r.check("Default microphone", match crate::privacy::default_mic().map(|m| unsafe { m.GetMute() }) {
        Some(Ok(m)) => Ok(if m.as_bool() { "found, muted".into() } else { "found".into() }),
        Some(Err(e)) => Err(e.message()),
        None => Err("none".into()),
    });
    r.check("Invisible in screen shares", yes(b >= 19041, "supported", "needs Windows 10 2004 or later"));
    unsafe {
        let audio: Option<windows::Win32::Media::Audio::IMMDeviceEnumerator> = CoCreateInstance(&windows::Win32::Media::Audio::MMDeviceEnumerator, None, CLSCTX_ALL).ok();
        r.check("Volume of the speakers", yes(audio.as_ref().and_then(|e| crate::watch::default_speakers(e)).is_some(), "readable", "no output device"));
        let light = crate::light::Light::open();
        let level = light.read();
        r.check("Screen brightness", match (light.kind(), level) {
            (crate::light::Kind::None, _) => Ok(format!("no screen can be set from Windows ({})", crate::light::why_not().unwrap_or_default())),
            (kind, Some(level)) => Ok(format!("{kind:?} screen(s) · {level} %")),
            (kind, None) => Err(format!("{kind:?} screen(s) found but the level could not be read")),
        });
        drop(light);
        let agenda = windows_calendar_count();
        r.check("Windows calendar", agenda.map(|n| format!("readable · {n} calendar(s)")).ok_or_else(|| "not readable (Privacy › Calendar in Windows settings)".to_owned()));
        let nlm: Option<windows::Win32::Networking::NetworkListManager::INetworkListManager> =
            CoCreateInstance(&windows::Win32::Networking::NetworkListManager::NetworkListManager, None, CLSCTX_ALL).ok();
        r.check("Network", Ok(match crate::watch::network(nlm.as_ref()) {
            Some(n) => format!("{:?}{}", n.kind, if n.vpn { ", VPN on" } else { "" }),
            None => "offline".into(),
        }));
        r.check("Bluetooth battery levels", Ok(format!("{} device(s) report one", crate::watch::headphones().len())));
    }
    r.check("Screenshots folder", yes(crate::watch::screenshots_folder().is_some_and(|p| p.exists()), "found", "not created yet (made on the first Win+PrtScn)"));
    let set = crate::hotkeys::load();
    let mut taken = Vec::new();
    if set < 3 {
        for (id, key, name, _) in crate::hotkeys::ACTIONS {
            let ok = unsafe { RegisterHotKey(HWND::default(), 100 + id, HOT_KEY_MODIFIERS(crate::hotkeys::SETS[set].0), key) }.is_ok();
            if ok {
                unsafe {
                    let _ = UnregisterHotKey(HWND::default(), 100 + id);
                }
            } else {
                taken.push(name);
            }
        }
    }
    let running = unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Rusty IslandWindow"), None) }.is_ok();
    r.check("Shortcuts", if set >= 3 {
        Ok("turned off".into())
    } else if taken.is_empty() {
        Ok(format!("{} free", crate::hotkeys::set_label(set, true)))
    } else if running {
        Ok(format!("held by the running island: {}", taken.join(", ")))
    } else {
        Err(format!("used by another app: {}", taken.join(", ")))
    });
    let probe = std::path::PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-write-test.tmp");
    let writable = std::fs::write(&probe, b"ok").is_ok();
    let _ = std::fs::remove_file(&probe);
    r.check("Settings folder", yes(writable, "writable", "cannot write to %APPDATA%"));

    let _ = writeln!(r.text, "\n{} check(s) failed · {:.1} s", r.failed, started.elapsed().as_secs_f32());
    let _ = writeln!(r.text, "\nLast lines of the log (%APPDATA%\\rusty-island-log.txt):");
    for line in crate::log::tail(20) {
        let _ = writeln!(r.text, "  {line}");
    }
    let _ = std::fs::write(path(), &r.text);
    crate::log::info(&format!("diagnostic: {} failed", r.failed));
    r.failed
}

/// How many calendars Windows lets the island read (none of their contents).
fn windows_calendar_count() -> Option<usize> {
    use windows::ApplicationModel::Appointments::*;
    let store = AppointmentManager::RequestStoreAsync(AppointmentStoreAccessType::AllCalendarsReadOnly).ok()?.get().ok()?;
    Some(store.FindAppointmentCalendarsAsync().ok()?.get().ok()?.Size().ok()? as usize)
}
