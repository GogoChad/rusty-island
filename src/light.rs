//! Screen brightness, for the slider in the tray menu and the brightness alert.
//! Laptop panels go through WMI (what Windows' own slider uses). External monitors go through DDC/CI:
//! the monitor's own brightness setting, the one its buttons change. Most monitors accept it; on some
//! it has to be turned on in the monitor's own menu. Everything stays on the thread that opened it.

use windows::core::*;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness,
    PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Wmi::{IWbemClassObject, IWbemServices, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE};

use crate::watch;

/// Which screens the slider can change.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    None,
    Laptop,
    External,
    Both,
}

struct External {
    handle: HANDLE,
    min: u32,
    max: u32,
}

pub struct Light {
    wmi: Option<IWbemServices>,
    laptop: bool,
    externals: Vec<External>,
    physical: Vec<PHYSICAL_MONITOR>,
}

/// Level in percent from a monitor's own scale.
pub fn percent(current: u32, min: u32, max: u32) -> u8 {
    if max <= min {
        return 0;
    }
    ((current.clamp(min, max) - min) as f32 * 100.0 / (max - min) as f32).round() as u8
}

/// A monitor's own value for a level in percent.
pub fn raw(level: u8, min: u32, max: u32) -> u32 {
    if max <= min {
        return min;
    }
    min + ((max - min) as f32 * level.min(100) as f32 / 100.0).round() as u32
}

impl Light {
    /// Finds the screens whose brightness can be read. DDC/CI asks each monitor (about 50 ms each).
    pub unsafe fn open() -> Light {
        let wmi = watch::wmi();
        let laptop = wmi.as_ref().and_then(|s| watch::brightness(s)).is_some();
        unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
            (*(data.0 as *mut Vec<HMONITOR>)).push(monitor);
            BOOL(1)
        }
        let mut monitors: Vec<HMONITOR> = Vec::new();
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(collect), LPARAM(&mut monitors as *mut _ as isize));
        let mut physical = Vec::new();
        for monitor in monitors {
            let mut count = 0u32;
            if GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).is_err() || count == 0 {
                continue;
            }
            let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
            if GetPhysicalMonitorsFromHMONITOR(monitor, &mut list).is_ok() {
                physical.extend(list);
            }
        }
        let mut externals = Vec::new();
        for p in &physical {
            let (mut min, mut current, mut max) = (0u32, 0u32, 0u32);
            if GetMonitorBrightness(p.hPhysicalMonitor, &mut min, &mut current, &mut max) != 0 && max > min {
                externals.push(External { handle: p.hPhysicalMonitor, min, max });
            }
        }
        Light { wmi, laptop, externals, physical }
    }

    pub fn kind(&self) -> Kind {
        match (self.laptop, !self.externals.is_empty()) {
            (true, true) => Kind::Both,
            (true, false) => Kind::Laptop,
            (false, true) => Kind::External,
            (false, false) => Kind::None,
        }
    }

    /// Current level in percent: the laptop panel when there is one, otherwise the first external monitor.
    pub unsafe fn read(&self) -> Option<u8> {
        if self.laptop {
            if let Some(level) = self.wmi.as_ref().and_then(|s| watch::brightness(s)) {
                return Some(level);
            }
        }
        let e = self.externals.first()?;
        let (mut min, mut current, mut max) = (0u32, 0u32, 0u32);
        (GetMonitorBrightness(e.handle, &mut min, &mut current, &mut max) != 0 && max > min).then(|| percent(current, min, max))
    }

    /// Sets every screen it can to the same level. True when at least one accepted it.
    pub unsafe fn set(&self, level: u8) -> bool {
        let mut ok = false;
        if self.laptop {
            ok |= self.wmi.as_ref().is_some_and(|s| wmi_set(s, level).is_some());
        }
        for e in &self.externals {
            ok |= SetMonitorBrightness(e.handle, raw(level, e.min, e.max)) != 0;
        }
        ok
    }
}

impl Drop for Light {
    fn drop(&mut self) {
        if !self.physical.is_empty() {
            unsafe {
                let _ = DestroyPhysicalMonitors(&self.physical);
            }
        }
    }
}

/// WmiMonitorBrightnessMethods.WmiSetBrightness(Timeout 0, Brightness level) on the laptop panel.
unsafe fn wmi_set(server: &IWbemServices, level: u8) -> Option<()> {
    let rows = server
        .ExecQuery(&BSTR::from("WQL"), &BSTR::from("SELECT * FROM WmiMonitorBrightnessMethods"), WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY, None)
        .ok()?;
    let mut row: [Option<IWbemClassObject>; 1] = [None];
    let mut n = 0u32;
    if rows.Next(1000, &mut row, &mut n).is_err() || n == 0 {
        return None;
    }
    let instance = row[0].take()?;
    let mut path = VARIANT::default();
    instance.Get(w!("__PATH"), 0, &mut path, None, None).ok()?;
    let path = BSTR::try_from(&path).ok()?;
    let mut class: Option<IWbemClassObject> = None;
    server.GetObject(&BSTR::from("WmiMonitorBrightnessMethods"), WBEM_GENERIC_FLAG_TYPE(0), None, Some(&mut class), None).ok()?;
    let mut inputs: Option<IWbemClassObject> = None;
    class?.GetMethod(w!("WmiSetBrightness"), 0, &mut inputs, std::ptr::null_mut()).ok()?;
    let params = inputs?.SpawnInstance(0).ok()?;
    params.Put(w!("Timeout"), 0, &VARIANT::from(0u32), 0).ok()?;
    params.Put(w!("Brightness"), 0, &VARIANT::from(level.min(100)), 0).ok()?;
    server.ExecMethod(&path, &BSTR::from("WmiSetBrightness"), WBEM_GENERIC_FLAG_TYPE(0), None, &params, None, None).ok()?;
    Some(())
}

/// Why external monitors cannot be driven, for the diagnostic: None when at least one answers.
pub unsafe fn why_not() -> Option<String> {
    unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
        (*(data.0 as *mut Vec<HMONITOR>)).push(monitor);
        BOOL(1)
    }
    let mut monitors: Vec<HMONITOR> = Vec::new();
    let _ = EnumDisplayMonitors(HDC::default(), None, Some(collect), LPARAM(&mut monitors as *mut _ as isize));
    let mut reasons = Vec::new();
    for monitor in monitors {
        let mut count = 0u32;
        if let Err(e) = GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) {
            reasons.push(format!("count {:#x}", e.code().0));
            continue;
        }
        let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
        match GetPhysicalMonitorsFromHMONITOR(monitor, &mut list) {
            Err(e) => reasons.push(format!("no DDC/CI channel {:#x}", e.code().0)),
            Ok(()) => {
                let (mut min, mut current, mut max) = (0u32, 0u32, 0u32);
                let answered = list.iter().any(|p| GetMonitorBrightness(p.hPhysicalMonitor, &mut min, &mut current, &mut max) != 0);
                let _ = DestroyPhysicalMonitors(&list);
                if answered {
                    return None;
                }
                reasons.push("monitor does not answer (DDC/CI off in its menu?)".to_owned());
            }
        }
    }
    Some(reasons.join(", "))
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_between_percent_and_monitor_scales() {
        assert_eq!(percent(50, 0, 100), 50);
        assert_eq!(percent(30, 10, 50), 50);
        assert_eq!(percent(200, 0, 100), 100);
        assert_eq!(raw(50, 10, 50), 30);
        assert_eq!(raw(150, 0, 100), 100);
        for level in [0u8, 1, 33, 50, 99, 100] {
            assert_eq!(percent(raw(level, 0, 255), 0, 255), level);
        }
    }

    /// Reads only: which screens answer and their level. Never sets anything.
    #[test]
    #[ignore]
    fn reads_brightness_without_changing_it() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
            let light = Light::open();
            println!("brightness: kind {:?} · level {:?} · {}", light.kind(), light.read(), why_not().unwrap_or_default());
        }
    }
}