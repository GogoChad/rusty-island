//! Second time zone on Home, using Windows' own time-zone database (daylight saving included).

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::GetSystemTime;
use windows::Win32::System::Time::{EnumDynamicTimeZoneInformation, SystemTimeToTzSpecificLocalTimeEx, TzSpecificLocalTimeToSystemTimeEx, DYNAMIC_TIME_ZONE_INFORMATION};

/// (Windows zone id, English city, French city). Index 0 = off.
pub const CITIES: [(&str, &str, &str); 13] = [
    ("", "Off", "Non"),
    ("Eastern Standard Time", "New York", "New York"),
    ("Pacific Standard Time", "Los Angeles", "Los Angeles"),
    ("Central Standard Time", "Chicago", "Chicago"),
    ("GMT Standard Time", "London", "Londres"),
    ("Romance Standard Time", "Paris", "Paris"),
    ("Arabian Standard Time", "Dubai", "Dubaï"),
    ("India Standard Time", "Mumbai", "Bombay"),
    ("China Standard Time", "Beijing", "Pékin"),
    ("Tokyo Standard Time", "Tokyo", "Tokyo"),
    ("AUS Eastern Standard Time", "Sydney", "Sydney"),
    ("E. South America Standard Time", "São Paulo", "São Paulo"),
    ("Eastern Standard Time (Mexico)", "Cancún", "Cancún"),
];

pub fn load() -> usize {
    crate::extra::load_text("second-zone").parse::<usize>().ok().filter(|i| *i < CITIES.len()).unwrap_or(0)
}

pub fn save(i: usize) {
    crate::extra::save_text("second-zone", &i.to_string());
}

pub fn city(i: usize, en: bool) -> &'static str {
    let c = CITIES[i.min(CITIES.len() - 1)];
    if en { c.1 } else { c.2 }
}

fn find(id: &str) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    // An entry Windows cannot read returns an error of its own: skip it; 259 means the list is over.
    for i in 0..1000 {
        let mut z = DYNAMIC_TIME_ZONE_INFORMATION::default();
        match unsafe { EnumDynamicTimeZoneInformation(i, &mut z) } {
            0 => {}
            259 => return None,
            _ => continue,
        }
        // The name ends at the first NUL; the rest of the buffer is leftover memory.
        let len = z.TimeZoneKeyName.iter().position(|c| *c == 0).unwrap_or(z.TimeZoneKeyName.len());
        if String::from_utf16_lossy(&z.TimeZoneKeyName[..len]) == id {
            return Some(z);
        }
    }
    None
}

thread_local!(static FOUND: std::cell::RefCell<Vec<(String, Option<DYNAMIC_TIME_ZONE_INFORMATION>)>> = const { std::cell::RefCell::new(Vec::new()) });

/// `find`, remembered per thread (an agenda asks for the same zone many times).
fn find_cached(id: &str) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    FOUND.with(|f| {
        if let Some((_, z)) = f.borrow().iter().find(|(k, _)| k == id) {
            return *z;
        }
        let z = find(id);
        f.borrow_mut().push((id.to_owned(), z));
        z
    })
}

/// Offset east of UTC, in seconds, of a Windows zone ("Romance Standard Time") at a wall-clock time given as
/// seconds since 1970 read as local time there. An empty id is the PC's own zone. None for an unknown id.
pub fn offset_at(id: &str, naive: i64) -> Option<i64> {
    let zone = if id.is_empty() { None } else { Some(find_cached(id)?) };
    let (y, m, d) = crate::calendar::civil_from_days(naive.div_euclid(86_400));
    let secs = naive.rem_euclid(86_400);
    let local = SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDay: d as u16, wHour: (secs / 3600) as u16, wMinute: ((secs / 60) % 60) as u16, wSecond: (secs % 60) as u16, ..Default::default() };
    let mut utc = SYSTEMTIME::default();
    unsafe { TzSpecificLocalTimeToSystemTimeEx(zone.as_ref().map(|z| z as *const _), &local, &mut utc).ok()? };
    let utc_unix = crate::calendar::days_from_civil(utc.wYear as i64, utc.wMonth as u32, utc.wDay as u32) * 86_400
        + utc.wHour as i64 * 3600 + utc.wMinute as i64 * 60 + utc.wSecond as i64;
    Some(naive - utc_unix)
}
/// Local time in the zone: (hour, minute, day offset from here: -1, 0 or +1).
pub fn time(i: usize) -> Option<(u16, u16, i32)> {
    let id = CITIES.get(i)?.0;
    if id.is_empty() {
        return None;
    }
    let zone = find(id)?;
    unsafe {
        let utc = GetSystemTime();
        let mut there = SYSTEMTIME::default();
        SystemTimeToTzSpecificLocalTimeEx(Some(&zone), &utc, &mut there).ok()?;
        let mut here = SYSTEMTIME::default();
        SystemTimeToTzSpecificLocalTimeEx(None, &utc, &mut here).ok()?;
        let day = |t: &SYSTEMTIME| t.wYear as i32 * 400 + t.wMonth as i32 * 32 + t.wDay as i32;
        Some((there.wHour, there.wMinute, (day(&there) - day(&here)).signum()))
    }
}

/// "Tokyo 18:42", "New York 3:42 AM -1" (the day mark only when it is not the same day).
pub fn label(i: usize, en: bool) -> Option<String> {
    let (h, m, day) = time(i)?;
    let clock = if en {
        let h12 = if h % 12 == 0 { 12 } else { h % 12 };
        format!("{h12}:{m:02} {}", if h < 12 { "AM" } else { "PM" })
    } else {
        format!("{h}:{m:02}")
    };
    let mark = match day {
        1 => if en { " · tomorrow" } else { " · demain" },
        -1 => if en { " · yesterday" } else { " · hier" },
        _ => "",
    };
    Some(format!("{} {clock}{mark}", city(i, en)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_city_exists_in_windows() {
        for (i, (id, ..)) in CITIES.iter().enumerate().skip(1) {
            assert!(find(id).is_some(), "missing zone {id}");
            assert!(label(i, true).is_some());
        }
        assert!(label(0, true).is_none());
    }

    #[test]
    fn knows_offsets_with_daylight_saving() {
        let jan = crate::calendar::days_from_civil(2026, 1, 15) * 86_400 + 12 * 3600;
        let jul = crate::calendar::days_from_civil(2026, 7, 15) * 86_400 + 12 * 3600;
        assert_eq!(offset_at("Romance Standard Time", jan), Some(3600));
        assert_eq!(offset_at("Romance Standard Time", jul), Some(7200));
        assert_eq!(offset_at("Tokyo Standard Time", jul), Some(9 * 3600));
        assert_eq!(offset_at("Not a zone", jul), None);
        assert!(offset_at("", jul).is_some());
    }
}
