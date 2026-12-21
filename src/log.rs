//! Local error log: `%APPDATA%\rusty-island-log.txt`, one line per event, kept under 256 KB (the previous
//! half goes to `rusty-island-log.old.txt`). Only events and errors are written, never titles, clipboard
//! text, notes or app content, so the file can be shared when reporting a problem.

use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());
const LIMIT: u64 = 256 * 1024;

pub fn path() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-log.txt")
}

fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn write(level: &str, message: &str) {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let file = path();
    if std::fs::metadata(&file).is_ok_and(|m| m.len() > LIMIT) {
        let _ = std::fs::rename(&file, file.with_file_name("rusty-island-log.old.txt"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file) {
        let line = message.replace(['\r', '\n'], " ");
        let _ = writeln!(f, "{} {level:5} {line}", stamp());
    }
}

pub fn info(message: &str) {
    write("INFO", message);
}

pub fn warn(message: &str) {
    write("WARN", message);
}

pub fn error(message: &str) {
    write("ERROR", message);
}

/// Panics are written to the log before the process stops (release builds abort on panic).
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let what = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let thread = std::thread::current().name().unwrap_or("worker").to_owned();
        error(&format!("crash in {thread} at {place}: {what}"));
    }));
}

/// The last `n` lines, for the diagnostic report.
pub fn tail(n: usize) -> Vec<String> {
    let text = std::fs::read_to_string(path()).unwrap_or_default();
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
}
