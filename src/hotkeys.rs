//! Global shortcuts. The letters stay the same; the modifier keys are chosen in Settings › More
//! (Ctrl+Alt by default), or the shortcuts are turned off. A shortcut another app already owns is reported.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_SPACE,
};

pub const HIDE: i32 = 1;
pub const MIC: i32 = 2;
pub const CAMERA: i32 = 3;
pub const NOTE: i32 = 4;
pub const KEYBOARD: i32 = 5;

/// (id, key, English name, French name)
pub const ACTIONS: [(i32, u32, &str, &str); 5] = [
    (HIDE, b'I' as u32, "show or hide", "afficher ou masquer"),
    (MIC, b'M' as u32, "microphone", "micro"),
    (CAMERA, b'K' as u32, "camera", "caméra"),
    (NOTE, b'N' as u32, "quick note", "note rapide"),
    (KEYBOARD, b'O' as u32, "keyboard control", "contrôle au clavier"),
];

/// Modifier sets offered: Ctrl+Alt, Ctrl+Shift, Win+Alt, none.
pub const SETS: [HOT_KEY_MODIFIERS; 4] = [
    HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0),
    HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_SHIFT.0),
    HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0),
    HOT_KEY_MODIFIERS(0),
];

pub fn set_label(set: usize, en: bool) -> &'static str {
    match (set, en) {
        (0, _) => "Ctrl+Alt",
        (1, true) => "Ctrl+Shift",
        (1, false) => "Ctrl+Maj",
        (2, _) => "Win+Alt",
        (_, true) => "Off",
        (_, false) => "Aucun",
    }
}

/// "Ctrl+Alt+M", or "" when shortcuts are off.
pub fn label(set: usize, id: i32, en: bool) -> String {
    if set >= 3 {
        return String::new();
    }
    let key = match ACTIONS.iter().find(|a| a.0 == id).map(|a| a.1) {
        Some(k) if k == VK_SPACE.0 as u32 => if en { "Space".to_owned() } else { "Espace".to_owned() },
        Some(k) => char::from_u32(k).map(String::from).unwrap_or_default(),
        None => String::new(),
    };
    format!("{}+{key}", set_label(set, en))
}

pub fn load() -> usize {
    crate::extra::load_text("hotkeys").parse::<usize>().ok().filter(|s| *s < SETS.len()).unwrap_or(0)
}

pub fn save(set: usize) {
    crate::extra::save_text("hotkeys", &set.to_string());
}

/// Registers every shortcut with the chosen modifiers; returns the actions another app already owns.
pub unsafe fn register(hwnd: HWND, set: usize) -> Vec<i32> {
    for (id, ..) in ACTIONS {
        let _ = UnregisterHotKey(hwnd, id);
    }
    let Some(mods) = SETS.get(set).copied().filter(|m| m.0 != 0) else { return Vec::new() };
    let mut taken = Vec::new();
    for (id, key, ..) in ACTIONS {
        let extra = if id == HIDE { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT };
        if RegisterHotKey(hwnd, id, HOT_KEY_MODIFIERS(mods.0 | extra.0), key).is_err() {
            taken.push(id);
        }
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_follow_the_chosen_modifiers() {
        assert_eq!(label(0, MIC, true), "Ctrl+Alt+M");
        assert_eq!(label(1, NOTE, false), "Ctrl+Maj+N");
        assert_eq!(label(2, KEYBOARD, true), "Win+Alt+O");
        assert_eq!(label(3, MIC, true), "");
    }
}
