//! CPU, RAM, batterie et heure locale.
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Default)]
pub struct Stats {
    pub cpu: f32,
    pub ram: f32,
    pub battery: Option<u8>,
    last: (u64, u64),
}

impl Stats {
    pub fn refresh(&mut self) {
        let v = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        unsafe {
            let (mut i, mut k, mut u) = Default::default();
            if GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).is_ok() {
                let (idle, total) = (v(i), v(k) + v(u));
                let (di, dt) = (idle.saturating_sub(self.last.0), total.saturating_sub(self.last.1));
                if dt > 0 {
                    self.cpu = 1.0 - (di as f32 / dt as f32).min(1.0);
                }
                self.last = (idle, total);
            }
            let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut m).is_ok() {
                self.ram = m.dwMemoryLoad as f32 / 100.0;
            }
            let mut p = SYSTEM_POWER_STATUS::default();
            self.battery = (GetSystemPowerStatus(&mut p).is_ok() && p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0)
                .then_some(p.BatteryLifePercent);
        }
    }
}

pub fn clock(english: bool) -> (String, String) {
    let t = unsafe { GetLocalTime() };
    const DAYS_FR: [&str; 7] = ["Dimanche", "Lundi", "Mardi", "Mercredi", "Jeudi", "Vendredi", "Samedi"];
    const MONTHS_FR: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    const DAYS_EN: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (days, months) = if english { (&DAYS_EN, &MONTHS_EN) } else { (&DAYS_FR, &MONTHS_FR) };
    let date = if english {
        format!("{}, {} {}", days[t.wDayOfWeek as usize % 7], months[(t.wMonth as usize + 11) % 12], t.wDay)
    } else {
        format!("{} {} {}", days[t.wDayOfWeek as usize % 7], t.wDay, months[(t.wMonth as usize + 11) % 12])
    };
    (format!("{:02}:{:02}", t.wHour, t.wMinute), date)
}
