//! Meetings for the countdown, the "starting now" toast and the Calendar page. Read-only, refreshed every
//! 5 minutes on a background thread, from two sources:
//! - the Windows calendar: the accounts added to Windows (Outlook.com, Microsoft 365, Google, iCloud);
//! - an iCalendar link the user pastes: the "secret address in iCal format" of Outlook, Google or iCloud.
//! Only the start, end, title and online meeting link of the next 14 days are kept, in memory. The link is
//! stored in the settings folder and never written to the log.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use windows::core::HSTRING;
use windows::Foundation::{DateTime, TimeSpan};

use crate::{extra, log, sys};

/// Days ahead that are read.
const AHEAD_DAYS: i64 = 14;
/// Seconds between 1601-01-01 (Windows) and 1970-01-01 (Unix).
const EPOCH_GAP: i64 = 11_644_473_600;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meeting {
    pub start: i64,
    pub end: i64,
    pub title: String,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    /// Turned off, or no link.
    #[default]
    Off,
    /// Read: number of meetings in the next 14 days.
    Ok(usize),
    /// Could not be read (no access, offline, not an iCalendar file).
    Failed,
}

#[derive(Default)]
pub struct Agenda {
    pub meetings: Mutex<Vec<Meeting>>,
    pub windows: Mutex<Source>,
    pub ics: Mutex<Source>,
    refresh: AtomicBool,
}

impl Agenda {
    /// Reads again as soon as possible (after a setting changed).
    pub fn refresh(&self) {
        self.refresh.store(true, Ordering::Relaxed);
    }

    /// The next meeting starting within `seconds`, or started less than `grace` seconds ago.
    pub fn next_within(&self, now: i64, seconds: i64, grace: i64) -> Option<Meeting> {
        self.meetings.lock().unwrap().iter().filter(|m| m.start - now <= seconds && now - m.start <= grace).min_by_key(|m| m.start).cloned()
    }
}

pub fn start() -> Arc<Agenda> {
    let agenda: Arc<Agenda> = Default::default();
    let a = agenda.clone();
    let _ = std::thread::Builder::new().name("agenda".into()).spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        // Let the island start first.
        std::thread::sleep(Duration::from_secs(5));
        loop {
            read_all(&a);
            for _ in 0..300 {
                if a.refresh.swap(false, Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    });
    agenda
}

fn read_all(a: &Agenda) {
    let from = sys::unix_now() - 3600;
    let to = from + AHEAD_DAYS * 86_400;
    let mut all = Vec::new();
    let windows_status = if extra::load_flag("agenda-windows", true) {
        match windows_meetings(from, to) {
            Some(list) => {
                let n = list.len();
                all.extend(list);
                Source::Ok(n)
            }
            None => Source::Failed,
        }
    } else {
        Source::Off
    };
    let link = extra::load_text("agenda-ics");
    let ics_status = if link.trim().is_empty() {
        Source::Off
    } else {
        let url = link.trim().replacen("webcal://", "https://", 1);
        match extra::http_get(&url).filter(|t| t.contains("BEGIN:VCALENDAR")) {
            Some(text) => {
                let list = parse_ics(&text, from, to);
                let n = list.len();
                all.extend(list);
                Source::Ok(n)
            }
            None => Source::Failed,
        }
    };
    if *a.windows.lock().unwrap() != windows_status || *a.ics.lock().unwrap() != ics_status {
        log::info(&format!("agenda: windows {windows_status:?}, link {ics_status:?}"));
    }
    all.sort_by_key(|m| m.start);
    // The same meeting from both sources is shown once.
    all.dedup_by(|b, a| a.start == b.start && a.title.eq_ignore_ascii_case(&b.title));
    *a.meetings.lock().unwrap() = all;
    *a.windows.lock().unwrap() = windows_status;
    *a.ics.lock().unwrap() = ics_status;
}

// ── Windows calendar ──────────────────────────────────────────────────────────

fn to_datetime(unix: i64) -> DateTime {
    DateTime { UniversalTime: (unix + EPOCH_GAP) * 10_000_000 }
}

fn from_datetime(d: DateTime) -> i64 {
    d.UniversalTime / 10_000_000 - EPOCH_GAP
}

fn windows_meetings(from: i64, to: i64) -> Option<Vec<Meeting>> {
    use windows::ApplicationModel::Appointments::*;
    let store = AppointmentManager::RequestStoreAsync(AppointmentStoreAccessType::AllCalendarsReadOnly).ok()?.get().ok()?;
    let options = FindAppointmentsOptions::new().ok()?;
    let _ = options.SetMaxCount(300);
    if let Ok(props) = options.FetchProperties() {
        for p in [
            AppointmentProperties::Subject(),
            AppointmentProperties::StartTime(),
            AppointmentProperties::Duration(),
            AppointmentProperties::AllDay(),
            AppointmentProperties::IsCanceledMeeting(),
            AppointmentProperties::Location(),
            AppointmentProperties::OnlineMeetingLink(),
            AppointmentProperties::Details(),
        ]
        .into_iter()
        .flatten()
        {
            let _ = props.Append(&p);
        }
    }
    let found = store.FindAppointmentsAsyncWithOptions(to_datetime(from), TimeSpan { Duration: (to - from) * 10_000_000 }, &options).ok()?.get().ok()?;
    let mut out = Vec::new();
    for a in found {
        if a.AllDay().unwrap_or(false) || a.IsCanceledMeeting().unwrap_or(false) {
            continue;
        }
        let Ok(start) = a.StartTime().map(from_datetime) else { continue };
        let length = a.Duration().map_or(0, |d| d.Duration / 10_000_000);
        let text = |v: windows::core::Result<HSTRING>| v.map(|s| s.to_string()).unwrap_or_default();
        let link = [text(a.OnlineMeetingLink()), text(a.Location()), text(a.Details())].iter().find_map(|t| meeting_link(t));
        out.push(Meeting { start, end: start + length, title: text(a.Subject()).trim().to_owned(), link });
    }
    Some(out)
}

// ── Meeting links ─────────────────────────────────────────────────────────────

/// The first video-call link in a text: Teams, Google Meet, Zoom, Webex, Whereby, Jitsi, Skype, GoTo.
pub fn meeting_link(text: &str) -> Option<String> {
    const HOSTS: [&str; 9] = ["teams.microsoft.com", "teams.live.com", "meet.google.com", "zoom.us", "webex.com", "whereby.com", "meet.jit.si", "join.skype.com", "meet.goto.com"];
    let mut rest = text;
    while let Some(i) = rest.find("https://") {
        let tail = &rest[i..];
        let end = tail.find(|c: char| c.is_whitespace() || "\"'<>()[]{}|\\^`,;".contains(c)).unwrap_or(tail.len());
        let url = tail[..end].trim_end_matches(['.', ':']);
        let host = url["https://".len()..].split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
        if HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))) {
            return Some(url.to_owned());
        }
        rest = &tail[end.max(8)..];
    }
    None
}

// ── iCalendar ─────────────────────────────────────────────────────────────────

/// Days since 1970-01-01 for a calendar date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// 0 = Sunday … 6 = Saturday.
fn weekday(days: i64) -> u32 {
    (days + 4).rem_euclid(7) as u32
}

/// A wall-clock time: days since 1970 and seconds into the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Wall {
    day: i64,
    secs: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Zone {
    Utc,
    /// The PC's own time zone ("floating" times).
    Local,
    Named(String),
}

/// "20261221T150000Z", "20261221T150000", "20261221" (all-day: None for the time part).
fn parse_stamp(value: &str) -> Option<(Wall, bool, bool)> {
    let v = value.trim();
    let num = |a: usize, b: usize| v.get(a..b).and_then(|s| s.parse::<i64>().ok());
    let (y, m, d) = (num(0, 4)?, num(4, 6)? as u32, num(6, 8)? as u32);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(y, m, d);
    if v.len() == 8 {
        return Some((Wall { day, secs: 0 }, true, false));
    }
    if v.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let secs = num(9, 11)? * 3600 + num(11, 13)? * 60 + num(13, 15).unwrap_or(0);
    Some((Wall { day, secs }, false, v.ends_with('Z')))
}

/// Unix time of a wall-clock time in a zone. Windows zone names (Outlook) and IANA names (Google, iCloud)
/// are both understood; an unknown zone is read as the PC's own.
fn to_unix(w: Wall, zone: &Zone) -> i64 {
    let naive = w.day * 86_400 + w.secs;
    match zone {
        Zone::Utc => naive,
        Zone::Local => naive - local_offset(None, naive),
        Zone::Named(name) => naive - local_offset(Some(name), naive),
    }
}

/// Offset (seconds east of UTC) of a zone at about this wall-clock time.
fn local_offset(zone: Option<&str>, naive: i64) -> i64 {
    if let Some(name) = zone {
        if let Some(offset) = crate::zones::offset_at(name, naive) {
            return offset;
        }
        if let Some(offset) = iana_offset(name, naive) {
            return offset;
        }
    }
    crate::zones::offset_at("", naive).unwrap_or(0)
}

/// Offset of an IANA zone ("Europe/Paris") through Windows.Globalization.
fn iana_offset(name: &str, naive: i64) -> Option<i64> {
    use windows::Globalization::{Calendar, ClockIdentifiers};
    let cal = Calendar::new().ok()?;
    cal.ChangeClock(&ClockIdentifiers::TwentyFourHour().ok()?).ok()?;
    cal.ChangeTimeZone(&HSTRING::from(name)).ok()?;
    let (y, m, d) = civil_from_days(naive.div_euclid(86_400));
    let secs = naive.rem_euclid(86_400);
    cal.SetYear(y as i32).ok()?;
    cal.SetMonth(m as i32).ok()?;
    cal.SetDay(d as i32).ok()?;
    cal.SetHour((secs / 3600) as i32).ok()?;
    cal.SetMinute(((secs / 60) % 60) as i32).ok()?;
    cal.SetSecond((secs % 60) as i32).ok()?;
    cal.SetNanosecond(0).ok()?;
    let utc = from_datetime(cal.GetDateTime().ok()?);
    Some(naive - utc)
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Default, Clone)]
struct Event {
    uid: String,
    start: Option<(Wall, bool, Zone)>,
    end: Option<(Wall, Zone)>,
    duration: Option<i64>,
    title: String,
    link: Option<String>,
    cancelled: bool,
    rule: Option<String>,
    exdates: Vec<i64>,
    recurrence_id: Option<i64>,
}

/// "PT1H30M", "P1D", "-PT15M".
fn parse_duration(v: &str) -> Option<i64> {
    let (sign, v) = if let Some(rest) = v.strip_prefix('-') { (-1, rest) } else { (1, v.trim_start_matches('+')) };
    let v = v.strip_prefix('P')?;
    let mut total = 0i64;
    let mut number = String::new();
    for c in v.chars() {
        match c {
            '0'..='9' => number.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = number.parse().ok()?;
                number.clear();
                total += n * match c { 'W' => 604_800, 'D' => 86_400, 'H' => 3600, 'M' => 60, _ => 1 };
            }
            _ => return None,
        }
    }
    Some(sign * total)
}

fn zone_of(params: &str, value: &str) -> Zone {
    if value.trim().ends_with('Z') {
        return Zone::Utc;
    }
    params
        .split(';')
        .find_map(|p| p.strip_prefix("TZID="))
        .map(|t| Zone::Named(t.trim_matches('"').to_owned()))
        .unwrap_or(Zone::Local)
}

/// Meetings between `from` and `to` (Unix seconds) in an iCalendar file. All-day and cancelled events are left
/// out; repeating events (daily, weekly, monthly) are expanded, with their exceptions.
pub fn parse_ics(text: &str, from: i64, to: i64) -> Vec<Meeting> {
    // Unfold: a line starting with a space or tab continues the previous one.
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.trim_end_matches('\r');
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&raw[1..]);
        } else {
            lines.push(raw.to_owned());
        }
    }
    let mut events: Vec<Event> = Vec::new();
    let mut current: Option<Event> = None;
    let mut depth = 0;
    for line in &lines {
        if line == "BEGIN:VEVENT" {
            current = Some(Event::default());
            depth = 0;
            continue;
        }
        if line == "END:VEVENT" {
            if let Some(e) = current.take() {
                events.push(e);
            }
            continue;
        }
        let Some(e) = current.as_mut() else { continue };
        // Skip nested blocks (alarms).
        if line.starts_with("BEGIN:") {
            depth += 1;
            continue;
        }
        if line.starts_with("END:") {
            depth -= 1;
            continue;
        }
        if depth > 0 {
            continue;
        }
        let Some((head, value)) = line.split_once(':') else { continue };
        let (name, params) = head.split_once(';').unwrap_or((head, ""));
        match name.to_ascii_uppercase().as_str() {
            "UID" => e.uid = value.to_owned(),
            "SUMMARY" => e.title = unescape(value).trim().to_owned(),
            "DTSTART" => e.start = parse_stamp(value).map(|(w, all_day, _)| (w, all_day, zone_of(params, value))),
            "DTEND" => e.end = parse_stamp(value).map(|(w, _, _)| (w, zone_of(params, value))),
            "DURATION" => e.duration = parse_duration(value),
            "STATUS" => e.cancelled |= value.eq_ignore_ascii_case("CANCELLED"),
            "RRULE" => e.rule = Some(value.to_owned()),
            "EXDATE" => {
                let zone = zone_of(params, value);
                e.exdates.extend(value.split(',').filter_map(|v| parse_stamp(v).map(|(w, _, _)| to_unix(w, &zone))));
            }
            "RECURRENCE-ID" => e.recurrence_id = parse_stamp(value).map(|(w, _, _)| to_unix(w, &zone_of(params, value))),
            "LOCATION" | "DESCRIPTION" | "URL" | "X-GOOGLE-CONFERENCE" | "X-MICROSOFT-SKYPETEAMSMEETINGURL" | "X-MICROSOFT-ONLINEMEETINGEXTERNALLINK" => {
                if e.link.is_none() {
                    e.link = meeting_link(&unescape(value));
                }
            }
            _ => {}
        }
    }
    // Moved or cancelled single occurrences replace the master's occurrence at that time.
    let mut replaced: Vec<(String, i64)> = Vec::new();
    for e in &events {
        if let Some(at) = e.recurrence_id {
            replaced.push((e.uid.clone(), at));
        }
    }
    let mut out = Vec::new();
    for e in &events {
        let Some((first, all_day, zone)) = e.start.clone() else { continue };
        if all_day || e.cancelled {
            continue;
        }
        let start_unix = to_unix(first, &zone);
        let length = match (&e.end, e.duration) {
            (Some((w, z)), _) => to_unix(*w, z) - start_unix,
            (None, Some(d)) => d,
            _ => 0,
        }
        .max(0);
        let title = if e.title.is_empty() { "—".to_owned() } else { e.title.clone() };
        let mut push = |start: i64| {
            if start + length.max(1) > from && start < to && !e.exdates.contains(&start) {
                if e.recurrence_id.is_some() || !replaced.iter().any(|(uid, at)| *uid == e.uid && *at == start) {
                    out.push(Meeting { start, end: start + length, title: title.clone(), link: e.link.clone() });
                }
            }
        };
        match e.rule.as_deref().filter(|_| e.recurrence_id.is_none()) {
            None => push(start_unix),
            Some(rule) => {
                for wall in expand(rule, first, &zone, to) {
                    push(to_unix(wall, &zone));
                }
            }
        }
    }
    out.sort_by_key(|m| m.start);
    out
}

/// Occurrences of a repeating event, as wall-clock times, from its first one until `to` (or its end).
fn expand(rule: &str, first: Wall, zone: &Zone, to: i64) -> Vec<Wall> {
    let mut freq = "";
    let mut interval = 1i64;
    let mut count: Option<usize> = None;
    let mut until: Option<i64> = None;
    let mut by_day: Vec<(i64, u32)> = Vec::new();
    let mut by_month_day: Vec<i64> = Vec::new();
    for part in rule.split(';') {
        let Some((k, v)) = part.split_once('=') else { continue };
        match k {
            "FREQ" => freq = v,
            "INTERVAL" => interval = v.parse().unwrap_or(1).max(1),
            "COUNT" => count = v.parse().ok(),
            "UNTIL" => until = parse_stamp(v).map(|(w, all_day, utc)| {
                let w = if all_day { Wall { day: w.day, secs: 86_399 } } else { w };
                to_unix(w, if utc { &Zone::Utc } else { zone })
            }),
            "BYDAY" => {
                for d in v.split(',') {
                    let (n, code) = d.split_at(d.len().saturating_sub(2));
                    let wd = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"].iter().position(|c| *c == code);
                    if let Some(wd) = wd {
                        by_day.push((n.parse().unwrap_or(0), wd as u32));
                    }
                }
            }
            "BYMONTHDAY" => by_month_day = v.split(',').filter_map(|x| x.parse().ok()).collect(),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let limit_day = (to / 86_400) + 2;
    let end_ok = |w: Wall, n: usize| count.map_or(true, |c| n < c) && until.map_or(true, |u| to_unix(w, zone) <= u);
    let mut n = 0usize;
    let first_week = first.day - ((weekday(first.day) + 6) % 7) as i64;
    let (fy, fm, fd) = civil_from_days(first.day);
    // At most ~10 years of days are walked; meetings older than that are not worth it.
    for day in first.day..=limit_day.min(first.day + 3700) {
        let wd = weekday(day);
        let (y, m, d) = civil_from_days(day);
        let hit = match freq {
            "DAILY" => (day - first.day) % interval == 0 && (by_day.is_empty() || by_day.iter().any(|(_, w)| *w == wd)),
            "WEEKLY" => {
                let week = (day - first_week).div_euclid(7);
                week % interval == 0 && if by_day.is_empty() { wd == weekday(first.day) } else { by_day.iter().any(|(_, w)| *w == wd) }
            }
            "MONTHLY" => {
                let months = (y - fy) * 12 + m as i64 - fm as i64;
                months >= 0 && months % interval == 0 && {
                    let last = civil_from_days(days_from_civil(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1) - 1).2 as i64;
                    if !by_day.is_empty() {
                        by_day.iter().any(|(nth, w)| {
                            *w == wd && match *nth {
                                0 => true,
                                k if k > 0 => (d as i64 - 1) / 7 + 1 == k,
                                k => (last - d as i64) / 7 + 1 == -k,
                            }
                        })
                    } else if !by_month_day.is_empty() {
                        by_month_day.iter().any(|x| if *x > 0 { *x == d as i64 } else { last + 1 + x == d as i64 })
                    } else {
                        d == fd
                    }
                }
            }
            "YEARLY" => (y - fy) % interval == 0 && m == fm && d == fd,
            _ => day == first.day,
        };
        if !hit {
            continue;
        }
        let w = Wall { day, secs: first.secs };
        if !end_ok(w, n) {
            break;
        }
        out.push(w);
        n += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_meeting_links() {
        assert_eq!(
            meeting_link("Join: https://teams.microsoft.com/l/meetup-join/19%3a, or call").as_deref(),
            Some("https://teams.microsoft.com/l/meetup-join/19%3a")
        );
        assert_eq!(meeting_link("<https://meet.google.com/abc-defg-hij>").as_deref(), Some("https://meet.google.com/abc-defg-hij"));
        assert_eq!(meeting_link("https://us02web.zoom.us/j/123?pwd=x.").as_deref(), Some("https://us02web.zoom.us/j/123?pwd=x"));
        assert_eq!(meeting_link("https://example.com/teams.microsoft.com"), None);
        assert_eq!(meeting_link("Salle 4"), None);
    }

    #[test]
    fn converts_dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(days_from_civil(2026, 12, 21), 20_808);
        assert_eq!(civil_from_days(20_808), (2026, 12, 21));
        assert_eq!(weekday(20_808), 1); // Monday
        assert_eq!(parse_duration("PT1H30M"), Some(5400));
        assert_eq!(parse_duration("P1D"), Some(86_400));
    }

    #[test]
    fn reads_and_expands_an_icalendar_file() {
        // Monday 2026-12-21 is day 20808. All times in UTC so the test does not depend on the PC's zone.
        let ics = "BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nUID:one\r\nSUMMARY:Point\\, équipe\r\nDTSTART:20261221T150000Z\r\nDTEND:20261221T153000Z\r\n\
DESCRIPTION:Rejoindre : https://teams.microsoft.com/l/meetup-join/\r\n abc\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weekly\r\nSUMMARY:Standup\r\nDTSTART:20261130T090000Z\r\nDURATION:PT15M\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO,WE\r\nEXDATE:20261223T090000Z\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weekly\r\nRECURRENCE-ID:20261228T090000Z\r\nSUMMARY:Standup (moved)\r\nDTSTART:20261228T100000Z\r\nDURATION:PT15M\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:allday\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20261225\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:gone\r\nSUMMARY:Cancelled\r\nSTATUS:CANCELLED\r\nDTSTART:20261222T100000Z\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";
        let from = 20_808 * 86_400;
        let to = from + 14 * 86_400;
        let got = parse_ics(ics, from, to);
        let summary: Vec<(i64, &str)> = got.iter().map(|m| ((m.start - from) / 3600, m.title.as_str())).collect();
        // Wed 23 is excluded (EXDATE), Mon 28 moved to 10:00, Mon Jan 4 is after the window.
        assert_eq!(summary, vec![(9, "Standup"), (15, "Point, équipe"), (24 * 7 + 10, "Standup (moved)"), (24 * 9 + 9, "Standup")]);
        assert_eq!(got[1].link.as_deref(), Some("https://teams.microsoft.com/l/meetup-join/abc"));
        assert_eq!(got[1].end - got[1].start, 1800);
    }

    #[test]
    fn expands_monthly_rules() {
        // Second Tuesday of each month from 2026-01-13, 08:00 UTC, three times.
        let first = Wall { day: days_from_civil(2026, 1, 13), secs: 8 * 3600 };
        let days: Vec<(i64, u32, u32)> = expand("FREQ=MONTHLY;BYDAY=2TU;COUNT=3", first, &Zone::Utc, 30_000 * 86_400).iter().map(|w| civil_from_days(w.day)).collect();
        assert_eq!(days, vec![(2026, 1, 13), (2026, 2, 10), (2026, 3, 10)]);
    }
}
