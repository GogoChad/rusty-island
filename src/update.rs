//! "Check for updates": asks GitHub for the latest published release of the project and compares versions.
//! Nothing is downloaded or installed by the island: a newer version opens its release page.
//! The repository can be changed with the `rusty-island-update-repo.cfg` file ("owner/name").

use std::sync::{Arc, Mutex};

pub const DEFAULT_REPO: &str = "GogoChad/rusty-island";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Checking,
    UpToDate(String),
    Newer { version: String, url: String },
    NoRelease,
    Offline,
}

pub fn repo() -> String {
    let r = crate::extra::load_text("update-repo");
    if r.contains('/') && !r.contains(' ') { r } else { DEFAULT_REPO.to_owned() }
}

/// "v1.2.3" / "1.2" → (1, 2, 3) / (1, 2, 0).
pub fn parse(v: &str) -> Option<(u32, u32, u32)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let mut it = v.split(['.', '-', '+']).map(|p| p.parse::<u32>());
    let major = it.next()?.ok()?;
    let minor = it.next().and_then(|p| p.ok()).unwrap_or(0);
    let patch = it.next().and_then(|p| p.ok()).unwrap_or(0);
    Some((major, minor, patch))
}

pub fn newer(remote: &str, local: &str) -> bool {
    matches!((parse(remote), parse(local)), (Some(r), Some(l)) if r > l)
}

fn latest() -> Outcome {
    use windows::core::HSTRING;
    use windows::Data::Json::JsonObject;
    let url = format!("https://api.github.com/repos/{}/releases/latest", repo());
    let Some(text) = crate::extra::http_get(&url) else {
        // GitHub answers 404 (an error here) when the project has no release yet; offline looks the same.
        return if crate::extra::http_get(&format!("https://api.github.com/repos/{}", repo())).is_some() { Outcome::NoRelease } else { Outcome::Offline };
    };
    let Ok(json) = JsonObject::Parse(&HSTRING::from(text)) else { return Outcome::NoRelease };
    let tag = json.GetNamedString(&HSTRING::from("tag_name")).map(|s| s.to_string()).unwrap_or_default();
    let page = json.GetNamedString(&HSTRING::from("html_url")).map(|s| s.to_string()).unwrap_or_default();
    let local = env!("CARGO_PKG_VERSION");
    if parse(&tag).is_none() {
        Outcome::NoRelease
    } else if newer(&tag, local) && page.starts_with("https://github.com/") {
        Outcome::Newer { version: tag.trim_start_matches(['v', 'V']).to_owned(), url: page }
    } else {
        Outcome::UpToDate(local.to_owned())
    }
}

/// Checks in the background; the result lands in `out` and the window is woken.
pub fn check(out: Arc<Mutex<Option<Outcome>>>, hwnd: isize) {
    *out.lock().unwrap() = Some(Outcome::Checking);
    std::thread::spawn(move || {
        let result = latest();
        crate::log::info(&format!("update check: {:?}", std::mem::discriminant(&result)));
        *out.lock().unwrap() = Some(result);
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void),
                crate::watch::WM_WATCH,
                windows::Win32::Foundation::WPARAM(0),
                windows::Win32::Foundation::LPARAM(0),
            );
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert_eq!(parse("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse("0.11"), Some((0, 11, 0)));
        assert!(newer("v0.11.0", "0.10.0"));
        assert!(!newer("0.10.0", "0.10.0"));
        assert!(!newer("v0.9.9", "0.10.0"));
        assert!(!newer("nightly", "0.10.0"));
    }
}
