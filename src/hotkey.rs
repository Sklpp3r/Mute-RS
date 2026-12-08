// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

use eframe::egui::{Key, Modifiers};

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;

const SPECIAL: &[(Key, u32, &str)] = &[
    (Key::Space, 0x20, "Space"),
    (Key::PageUp, 0x21, "PageUp"),
    (Key::PageDown, 0x22, "PageDown"),
    (Key::End, 0x23, "End"),
    (Key::Home, 0x24, "Home"),
    (Key::ArrowLeft, 0x25, "Left"),
    (Key::ArrowUp, 0x26, "Up"),
    (Key::ArrowRight, 0x27, "Right"),
    (Key::ArrowDown, 0x28, "Down"),
    (Key::Insert, 0x2D, "Insert"),
    (Key::Delete, 0x2E, "Delete"),
    (Key::Semicolon, 0xBA, ";"),
    (Key::Equals, 0xBB, "="),
    (Key::Plus, 0xBB, "="),
    (Key::Comma, 0xBC, ","),
    (Key::Minus, 0xBD, "-"),
    (Key::Period, 0xBE, "."),
    (Key::Slash, 0xBF, "/"),
    (Key::Backtick, 0xC0, "`"),
    (Key::OpenBracket, 0xDB, "["),
    (Key::Backslash, 0xDC, "\\"),
    (Key::CloseBracket, 0xDD, "]"),
    (Key::Quote, 0xDE, "'"),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hotkey {
    pub mods: u32,
    pub vk: u32,
}

impl Default for Hotkey {
    fn default() -> Self {
        Self {
            mods: MOD_CONTROL | MOD_SHIFT,
            vk: 0x4D,
        }
    }
}

impl Hotkey {
    pub fn from_input(key: Key, physical: Option<Key>, modifiers: Modifiers) -> Option<Self> {
        let vk = vk_of(key).or_else(|| physical.and_then(vk_of))?;
        let mut mods = 0;
        if modifiers.ctrl {
            mods |= MOD_CONTROL;
        }
        if modifiers.shift {
            mods |= MOD_SHIFT;
        }
        if modifiers.alt {
            mods |= MOD_ALT;
        }
        Some(Self { mods, vk })
    }

    pub fn label(self) -> String {
        let mut out = String::new();
        if self.mods & MOD_CONTROL != 0 {
            out.push_str("Ctrl+");
        }
        if self.mods & MOD_ALT != 0 {
            out.push_str("Alt+");
        }
        if self.mods & MOD_SHIFT != 0 {
            out.push_str("Shift+");
        }
        out.push_str(&key_name(self.vk));
        out
    }

    pub fn from_parts(mods: u32, vk: u32) -> Option<Self> {
        (mods & !(MOD_ALT | MOD_CONTROL | MOD_SHIFT) == 0 && is_known(vk))
            .then_some(Self { mods, vk })
    }
}

fn vk_of(key: Key) -> Option<u32> {
    let name = key.name();
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return Some(u32::from(bytes[0].to_ascii_uppercase()));
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    SPECIAL
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, vk, _)| *vk)
}

fn key_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from).unwrap_or_default(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        _ => SPECIAL
            .iter()
            .find(|(_, v, _)| *v == vk)
            .map_or_else(|| format!("Key {vk}"), |(_, _, name)| (*name).to_owned()),
    }
}

fn is_known(vk: u32) -> bool {
    matches!(vk, 0x30..=0x39 | 0x41..=0x5A | 0x70..=0x87)
        || SPECIAL.iter().any(|(_, v, _)| *v == vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_label() {
        assert_eq!(Hotkey::default().label(), "Ctrl+Shift+M");
    }

    #[test]
    fn rejects_unknown_parts() {
        assert!(Hotkey::from_parts(MOD_CONTROL, 0x4D).is_some());
        assert!(Hotkey::from_parts(0x8, 0x4D).is_none());
        assert!(Hotkey::from_parts(MOD_CONTROL, 0x07).is_none());
    }

    #[test]
    fn maps_function_keys() {
        let hotkey = Hotkey::from_input(Key::F9, None, Modifiers::NONE).unwrap();
        assert_eq!(hotkey.label(), "F9");
    }
}
