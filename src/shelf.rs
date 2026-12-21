//! File shelf: files dropped on the island wait here (paths only, nothing is copied), then go back out by
//! dragging them from the island, by copy and paste, or by opening them.

use std::path::{Path, PathBuf};

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DoDragDrop, IDropSource, IDropSource_Impl, OleFlushClipboard, OleSetClipboard, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
use windows::Win32::System::SystemServices::{MK_LBUTTON, MODIFIERKEYS_FLAGS};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{ILFree, SHCreateDataObject, SHParseDisplayName};

pub const MAX: usize = 12;

fn file() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("rusty-island-shelf.txt")
}

pub fn load() -> Vec<PathBuf> {
    std::fs::read_to_string(file())
        .unwrap_or_default()
        .lines()
        .map(|l| PathBuf::from(l.trim()))
        .filter(|p| !p.as_os_str().is_empty())
        .take(MAX)
        .collect()
}

pub fn save(items: &[PathBuf]) {
    let text = items.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
    let _ = std::fs::write(file(), text);
}

/// Adds files at the top; a file already there moves up. Returns how many were new.
pub fn add(items: &mut Vec<PathBuf>, new: &[PathBuf]) -> usize {
    let mut added = 0;
    for p in new.iter().rev() {
        let before = items.len();
        items.retain(|q| q != p);
        if items.len() == before {
            added += 1;
        }
        items.insert(0, p.clone());
    }
    items.truncate(MAX);
    added
}

pub fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string_lossy().into_owned())
}

/// "PDF · 2.4 MB", or "Folder", or "Missing" when the file was moved or deleted since.
pub fn details(p: &Path, en: bool) -> String {
    match std::fs::metadata(p) {
        Ok(m) if m.is_dir() => if en { "Folder".into() } else { "Dossier".into() },
        Ok(m) => {
            let ext = p.extension().map(|e| e.to_string_lossy().to_uppercase()).unwrap_or_default();
            let size = m.len() as f64;
            let size = if size >= 1e9 {
                format!("{:.1} {}", size / 1e9, if en { "GB" } else { "Go" })
            } else if size >= 1e6 {
                format!("{:.1} {}", size / 1e6, if en { "MB" } else { "Mo" })
            } else {
                format!("{:.0} {}", (size / 1e3).max(1.0), if en { "KB" } else { "Ko" })
            };
            if ext.is_empty() { size } else { format!("{ext} · {size}") }
        }
        Err(_) => if en { "Missing · moved or deleted".into() } else { "Introuvable · déplacé ou supprimé".into() },
    }
}

/// A shell data object for the files (what Explorer itself hands out when dragging or copying them).
unsafe fn data_object(paths: &[PathBuf]) -> Option<IDataObject> {
    let mut pidls: Vec<*mut ITEMIDLIST> = Vec::new();
    for p in paths.iter().filter(|p| p.exists()) {
        let mut pidl = std::ptr::null_mut();
        if SHParseDisplayName(&HSTRING::from(p.as_os_str()), None, &mut pidl, 0, None).is_ok() && !pidl.is_null() {
            pidls.push(pidl);
        }
    }
    if pidls.is_empty() {
        return None;
    }
    let list: Vec<*const ITEMIDLIST> = pidls.iter().map(|p| *p as *const ITEMIDLIST).collect();
    let object = SHCreateDataObject::<_, IDataObject>(None, Some(&list), None).ok();
    for p in pidls {
        ILFree(Some(p));
    }
    object
}

#[implement(IDropSource)]
struct Source;

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, keys: MODIFIERKEYS_FLAGS) -> HRESULT {
        if escape.as_bool() {
            DRAGDROP_S_CANCEL
        } else if keys.0 & MK_LBUTTON.0 == 0 {
            DRAGDROP_S_DROP
        } else {
            S_OK
        }
    }
    fn GiveFeedback(&self, _effect: DROPEFFECT) -> HRESULT {
        DRAGDROP_S_USEDEFAULTCURSORS
    }
}

/// Drags the files out of the island (copy by default, like dragging from a download bar).
/// Returns true when they were dropped somewhere.
pub unsafe fn drag_out(paths: &[PathBuf]) -> bool {
    let Some(object) = data_object(paths) else { return false };
    let source: IDropSource = Source.into();
    let mut effect = DROPEFFECT(0);
    let hr = DoDragDrop(&object, &source, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK, &mut effect);
    hr == DRAGDROP_S_DROP && effect.0 != 0
}

/// Puts the files on the clipboard, ready to paste in Explorer, a chat or an e-mail.
pub unsafe fn copy(paths: &[PathBuf]) -> bool {
    let Some(object) = data_object(paths) else { return false };
    OleSetClipboard(&object).is_ok() && OleFlushClipboard().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adds_new_files_on_top_without_duplicates() {
        let mut shelf = vec![PathBuf::from("C:\\a.txt"), PathBuf::from("C:\\b.txt")];
        let added = add(&mut shelf, &[PathBuf::from("C:\\c.txt"), PathBuf::from("C:\\a.txt")]);
        assert_eq!(added, 1);
        assert_eq!(shelf, vec![PathBuf::from("C:\\c.txt"), PathBuf::from("C:\\a.txt"), PathBuf::from("C:\\b.txt")]);
        let many: Vec<PathBuf> = (0..20).map(|i| PathBuf::from(format!("C:\\{i}.txt"))).collect();
        add(&mut shelf, &many);
        assert_eq!(shelf.len(), MAX);
        assert_eq!(name(Path::new("C:\\dir\\report.pdf")), "report.pdf");
        assert!(details(Path::new("C:\\definitely\\not\\here.bin"), true).starts_with("Missing"));
    }
}
