// Copyright (c) 2026 Sklpp3r — https://github.com/Sklpp3r
// Licensed under the MIT License

use std::fs;
use std::path::PathBuf;

use crate::hotkey::Hotkey;

pub const LEVELS: [u8; 10] = [0, 10, 20, 30, 40, 50, 60, 70, 80, 90];

#[derive(Clone, Copy, Default)]
pub struct Settings {
    pub hotkey: Hotkey,
    pub level: u8,
}

impl Settings {
    pub fn load() -> Self {
        let mut settings = Self::default();
        if cfg!(feature = "demo") {
            return settings;
        }
        let Some(text) = path().and_then(|path| fs::read_to_string(path).ok()) else {
            return settings;
        };
        for line in text.lines() {
            let Some((name, value)) = line.trim().split_once('=') else {
                continue;
            };
            match name {
                "hotkey" => {
                    if let Some(hotkey) = value.split_once(',').and_then(|(mods, vk)| {
                        Hotkey::from_parts(mods.trim().parse().ok()?, vk.trim().parse().ok()?)
                    }) {
                        settings.hotkey = hotkey;
                    }
                }
                "level" => {
                    if let Ok(level) = value.trim().parse()
                        && LEVELS.contains(&level)
                    {
                        settings.level = level;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save(self) {
        if cfg!(feature = "demo") {
            return;
        }
        let Some(path) = path() else { return };
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let text = format!(
            "hotkey={},{}\nlevel={}\n",
            self.hotkey.mods, self.hotkey.vk, self.level
        );
        let _ = fs::write(path, text);
    }
}

pub fn level_label(level: u8) -> String {
    if level == 0 {
        "Mute".to_owned()
    } else {
        format!("{level}%")
    }
}

fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("MuteRS").join("settings.txt"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_labels() {
        assert_eq!(level_label(0), "Mute");
        assert_eq!(level_label(20), "20%");
    }
}
