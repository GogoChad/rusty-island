//! CPU, RAM, batterie et heure locale.
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Default)]
pub struct Stats {
    pub cpu: f32,
    pub ram: f32,
    pub battery: Option<u8>,
    pub charging: bool,
    /// Memory in use and installed, in GiB.
    pub ram_gb: (f32, f32),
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
                let gib = |b: u64| b as f32 / 1_073_741_824.0;
                self.ram_gb = (gib(m.ullTotalPhys.saturating_sub(m.ullAvailPhys)), gib(m.ullTotalPhys));
            }
            let mut p = SYSTEM_POWER_STATUS::default();
            self.battery = (GetSystemPowerStatus(&mut p).is_ok() && p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0)
                .then_some(p.BatteryLifePercent);
            self.charging = p.ACLineStatus == 1;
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

pub fn capsule_clock(english: bool) -> String {
    let t = unsafe { GetLocalTime() };
    if english {
        const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
        let hour = match t.wHour % 12 { 0 => 12, h => h };
        format!("{}, {}:{:02} {}", DAYS[t.wDayOfWeek as usize % 7], hour, t.wMinute, if t.wHour < 12 { "AM" } else { "PM" })
    } else {
        const DAYS: [&str; 7] = ["dim.", "lun.", "mar.", "mer.", "jeu.", "ven.", "sam."];
        format!("{} {:02}:{:02}", DAYS[t.wDayOfWeek as usize % 7], t.wHour, t.wMinute)
    }
}

/// Days since 1970-01-01 for a proleptic Gregorian date.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i64, u16, u16) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u16;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u16;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// Current offset between local time and UTC, in seconds.
fn utc_offset() -> i64 {
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let secs = |t: &windows::Win32::Foundation::SYSTEMTIME| {
        days_from_civil(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 86400 + t.wHour as i64 * 3600 + t.wMinute as i64 * 60
    };
    secs(&l) - secs(&u)
}

/// Local (year, month, day, hour, minute) of a Unix timestamp.
pub fn local_parts(unix: i64) -> (i32, u16, u16, u16, u16) {
    let t = unix + utc_offset();
    let (y, m, d) = civil_from_days(t.div_euclid(86400));
    let s = t.rem_euclid(86400);
    (y as i32, m, d, (s / 3600) as u16, (s % 3600 / 60) as u16)
}

/// Short, human description of when a reminder is due ("today 18:30", "tomorrow 9:00", "24/12 9:00").
pub fn when(unix: i64, english: bool) -> String {
    let (y, m, d, hh, mm) = local_parts(unix);
    let (ty, tm, td, _, _) = local_parts(unix_now());
    let day = days_from_civil(y as i64, m as i64, d as i64) - days_from_civil(ty as i64, tm as i64, td as i64);
    let time = format!("{hh:02}:{mm:02}");
    match (day, english) {
        (0, true) => format!("today {time}"),
        (0, false) => format!("aujourd’hui {time}"),
        (1, true) => format!("tomorrow {time}"),
        (1, false) => format!("demain {time}"),
        (_, true) => format!("{m}/{d} {time}"),
        (_, false) => format!("{d}/{m} {time}"),
    }
}

/// Unix timestamp of a local date and time.
pub fn local_to_unix(y: i32, m: u16, d: u16, hh: u16, mm: u16) -> i64 {
    days_from_civil(y as i64, m as i64, d as i64) * 86400 + hh as i64 * 3600 + mm as i64 * 60 - utc_offset()
}

/// Local hour of the day (0–23), for quiet hours.
pub fn local_hour() -> u16 {
    unsafe { GetLocalTime() }.wHour
}

/// When a typed reminder is due.
#[derive(Debug, PartialEq, Eq)]
pub enum Due {
    /// In this many seconds.
    In(i64),
    /// On this local day (days since 1970-01-01) at this minute of the day.
    At(i64, u32),
}

fn parse_clock(token: &str, next: Option<&str>) -> Option<(u32, u32, bool)> {
    let t = token.to_lowercase();
    let (body, mut meridiem) = if let Some(b) = t.strip_suffix("am") { (b, Some(false)) } else if let Some(b) = t.strip_suffix("pm") { (b, Some(true)) } else { (t.as_str(), None) };
    let mut used_next = false;
    if meridiem.is_none() {
        match next.map(str::to_lowercase).as_deref() {
            Some("am") => { meridiem = Some(false); used_next = true; }
            Some("pm") => { meridiem = Some(true); used_next = true; }
            _ => {}
        }
    }
    let (h, m) = if let Some((h, m)) = body.split_once(':').or_else(|| body.split_once('h')).or_else(|| body.split_once('.')) {
        (h, if m.is_empty() { "0" } else { m })
    } else if meridiem.is_some() {
        (body, "0")
    } else {
        return None;
    };
    if h.is_empty() || h.len() > 2 || m.len() > 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) { return None; }
    let (mut h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    if let Some(pm) = meridiem {
        if !(1..=12).contains(&h) { return None; }
        h = h % 12 + if pm { 12 } else { 0 };
    }
    (h < 24 && m < 60).then_some((h, m, used_next))
}

/// Understands "Call mom in 20 min", "dentist tomorrow 9:30", "18h30 sport", "lundi 8h réunion", "5pm gym".
/// `today` is the local day number, `now` the current local minute of the day and `picked` a day chosen
/// in the calendar. Returns when it is due and the label (without the time words).
pub fn parse_reminder(input: &str, today: i64, now: u32, picked: Option<i64>) -> Option<(Due, String)> {
    const WEEKDAYS: [[&str; 2]; 7] = [["monday", "lundi"], ["tuesday", "mardi"], ["wednesday", "mercredi"], ["thursday", "jeudi"], ["friday", "vendredi"], ["saturday", "samedi"], ["sunday", "dimanche"]];
    const CONNECT: [&str; 6] = ["at", "à", "a", "on", "le", "@"];
    let tokens: Vec<&str> = input.split_whitespace().collect();
    let mut keep = vec![true; tokens.len()];
    let lower: Vec<String> = tokens.iter().map(|t| t.to_lowercase().trim_end_matches([',', '.', '!']).to_owned()).collect();
    let (mut relative, mut day, mut clock) = (None::<i64>, None::<i64>, None::<(u32, u32)>);
    let mut i = 0;
    while i < tokens.len() {
        let t = lower[i].as_str();
        if relative.is_none() && (t == "in" || t == "dans") {
            // "in 20 min", "dans 2 h", "in 20min", "dans 1h30"
            let num_and_unit = lower.get(i + 1).map(|n| {
                let split = n.find(|c: char| !c.is_ascii_digit()).unwrap_or(n.len());
                (n[..split].to_owned(), n[split..].to_owned())
            });
            if let Some((num, unit_inline)) = num_and_unit.filter(|(n, _)| !n.is_empty()) {
                let n: i64 = num.parse().unwrap_or(0);
                let (unit, extra) = if unit_inline.is_empty() { (lower.get(i + 2).cloned().unwrap_or_default(), 1) } else { (unit_inline, 0) };
                let (unit, tail) = match unit.find(|c: char| c.is_ascii_digit()) { Some(p) => (unit[..p].to_owned(), unit[p..].to_owned()), None => (unit, String::new()) };
                let secs = match unit.as_str() {
                    "m" | "min" | "mins" | "minute" | "minutes" | "mn" => Some(60),
                    "h" | "hr" | "hrs" | "hour" | "hours" | "heure" | "heures" => Some(3600),
                    "d" | "day" | "days" | "j" | "jour" | "jours" => Some(86400),
                    _ => None,
                };
                if let Some(secs) = secs.filter(|_| n > 0) {
                    let minutes_tail = if secs == 3600 { tail.parse::<i64>().unwrap_or(0) * 60 } else { 0 };
                    relative = Some(n * secs + minutes_tail);
                    for k in i..=(i + 1 + extra).min(tokens.len() - 1) { keep[k] = false; }
                    i += 2 + extra;
                    continue;
                }
            }
        }
        let day_hit = match t {
            "today" | "aujourd'hui" | "aujourd’hui" => Some(today),
            "tomorrow" | "demain" => Some(today + 1),
            _ => WEEKDAYS.iter().position(|w| w.contains(&t)).map(|wd| {
                // 1970-01-01 was a Thursday (index 3, Monday = 0).
                let current = (today + 3).rem_euclid(7);
                let ahead = (wd as i64 - current).rem_euclid(7);
                today + if ahead == 0 { 7 } else { ahead }
            }),
        };
        if day.is_none() {
            if let Some(d) = day_hit {
                day = Some(d);
                keep[i] = false;
                if i > 0 && CONNECT.contains(&lower[i - 1].as_str()) { keep[i - 1] = false; }
                i += 1;
                continue;
            }
        }
        if clock.is_none() {
            if let Some((h, m, used_next)) = parse_clock(t, lower.get(i + 1).map(String::as_str)) {
                clock = Some((h, m));
                keep[i] = false;
                if used_next { keep[i + 1] = false; }
                if i > 0 && CONNECT.contains(&lower[i - 1].as_str()) { keep[i - 1] = false; }
                i += 1 + usize::from(used_next);
                continue;
            }
        }
        i += 1;
    }
    let label = tokens.iter().zip(&keep).filter(|(_, k)| **k).map(|(t, _)| *t).collect::<Vec<_>>().join(" ");
    let label = label.trim_matches(|c: char| c.is_whitespace() || c == ',' || c == '-' || c == '·').to_owned();
    let due = if let Some(secs) = relative {
        Due::In(secs)
    } else {
        match (day.or(picked), clock) {
            (Some(d), Some((h, m))) => Due::At(d, h * 60 + m),
            (Some(d), None) => Due::At(d, 9 * 60),
            (None, Some((h, m))) => {
                let minute = h * 60 + m;
                Due::At(if minute <= now { today + 1 } else { today }, minute)
            }
            (None, None) => return None,
        }
    };
    Some((due, label))
}

/// Local day number and minute of the day right now.
pub fn local_today() -> (i64, u32) {
    let (y, m, d, hh, mm) = local_parts(unix_now());
    (days_from_civil(y as i64, m as i64, d as i64), hh as u32 * 60 + mm as u32)
}

/// Local day number of a calendar date.
pub fn day_number(y: i32, m: u16, d: u16) -> i64 {
    days_from_civil(y as i64, m as i64, d as i64)
}

/// Unix timestamp of a parsed reminder time.
pub fn due_unix(due: &Due) -> i64 {
    match *due {
        Due::In(secs) => unix_now() + secs,
        Due::At(day, minute) => {
            let (y, m, d) = civil_from_days(day);
            local_to_unix(y as i32, m, d, (minute / 60) as u16, (minute % 60) as u16)
        }
    }
}

pub struct MonthView {
    pub title: String,
    pub year: i32,
    pub month: u16,
    pub first_weekday: u16,
    pub days: u16,
    pub today: Option<u16>,
    pub weekdays: [&'static str; 7],
}

pub fn month_view(offset: i32, english: bool) -> MonthView {
    let now = unsafe { GetLocalTime() };
    let absolute = now.wYear as i32 * 12 + now.wMonth as i32 - 1 + offset;
    let year = absolute.div_euclid(12);
    let month = absolute.rem_euclid(12) as usize + 1;
    let names = if english {
        ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"]
    } else {
        ["Janvier", "Février", "Mars", "Avril", "Mai", "Juin", "Juillet", "Août", "Septembre", "Octobre", "Novembre", "Décembre"]
    };
    let days = match month { 4 | 6 | 9 | 11 => 30, 2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29, 2 => 28, _ => 31 };
    // Reconstruct the weekday of the first from today's weekday and day number.
    let today_weekday = (now.wDayOfWeek as i32 + 6).rem_euclid(7);
    let first_weekday = (today_weekday - (now.wDay as i32 - 1) + 35).rem_euclid(7) as u16;
    let first_weekday = if offset == 0 { first_weekday } else {
        let mut y = year;
        let mut m = month as i32;
        if m < 3 { m += 12; y -= 1; }
        let k = y % 100;
        let j = y / 100;
        let sunday_zero = (1 + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
        ((sunday_zero + 5).rem_euclid(7)) as u16
    };
    MonthView {
        title: format!("{} {}", names[month - 1], year), year, month: month as u16, first_weekday, days,
        today: (offset == 0).then_some(now.wDay),
        weekdays: if english { ["M", "T", "W", "T", "F", "S", "S"] } else { ["L", "M", "M", "J", "V", "S", "D"] },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 21), 20808);
        for z in [-1000, 0, 59, 60, 11016, 20808, 40000] {
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m as i64, d as i64), z);
        }
        assert_eq!(civil_from_days(20808), (2026, 12, 21));
        assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    }

    #[test]
    fn parses_reminders() {
        // 2026-12-21 is a Monday; it is 14:00.
        let today = days_from_civil(2026, 12, 21);
        let now = 14 * 60;
        let p = |s: &str| parse_reminder(s, today, now, None);
        assert_eq!(p("Call mom in 20 min"), Some((Due::In(1200), "Call mom".into())));
        assert_eq!(p("Appel dans 2 h"), Some((Due::In(7200), "Appel".into())));
        assert_eq!(p("dans 1h30 pause"), Some((Due::In(5400), "pause".into())));
        assert_eq!(p("in 10min"), Some((Due::In(600), "".into())));
        assert_eq!(p("dentist tomorrow 9:30"), Some((Due::At(today + 1, 570), "dentist".into())));
        assert_eq!(p("sport à 18h30"), Some((Due::At(today, 1110), "sport".into())));
        assert_eq!(p("18h sport"), Some((Due::At(today, 1080), "sport".into())));
        assert_eq!(p("gym at 5pm"), Some((Due::At(today, 1020), "gym".into())));
        assert_eq!(p("standup 9 am"), Some((Due::At(today + 1, 540), "standup".into())));
        assert_eq!(p("8:00 réveil"), Some((Due::At(today + 1, 480), "réveil".into())));
        assert_eq!(p("réunion lundi 8h"), Some((Due::At(today + 7, 480), "réunion".into())));
        assert_eq!(p("Meeting on friday 10:15"), Some((Due::At(today + 4, 615), "Meeting".into())));
        assert_eq!(p("just words"), None);
        assert_eq!(parse_reminder("Anniversaire", today, now, Some(today + 3)), Some((Due::At(today + 3, 540), "Anniversaire".into())));
        assert_eq!(parse_reminder("Cake 16:00", today, now, Some(today + 3)), Some((Due::At(today + 3, 960), "Cake".into())));
        assert_eq!(parse_clock("25:00", None), None);
        assert_eq!(parse_clock("the", None), None);
    }
}
