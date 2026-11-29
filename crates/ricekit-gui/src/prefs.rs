// SPDX-License-Identifier: GPL-3.0-or-later
//! GUI-only preferences. Engine state never lives here.

use std::fs;

use ricekit::system::filesystem::RicekitPaths;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuiPrefs {
    #[serde(default = "default_page")]
    pub startup_page: String,
    #[serde(default = "default_width")]
    pub width: i32,
    #[serde(default = "default_height")]
    pub height: i32,
    #[serde(default = "default_true")]
    pub restore_window_size: bool,
    #[serde(default)]
    pub theme: ThemePref,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub preview_density: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemePref {
    System,
    Light,
    #[default]
    Dark,
}

fn default_page() -> String {
    "overview".to_string()
}
fn default_width() -> i32 {
    1100
}
fn default_height() -> i32 {
    760
}
fn default_true() -> bool {
    true
}

impl Default for GuiPrefs {
    fn default() -> Self {
        Self {
            startup_page: default_page(),
            width: default_width(),
            height: default_height(),
            restore_window_size: true,
            theme: ThemePref::Dark,
            reduced_motion: false,
            preview_density: false,
        }
    }
}

impl GuiPrefs {
    fn path(paths: &RicekitPaths) -> std::path::PathBuf {
        paths.config_dir().join("gui-prefs.toml")
    }

    pub fn load(paths: &RicekitPaths) -> Self {
        let path = Self::path(paths);
        fs::read_to_string(path)
            .ok()
            .and_then(|text| toml::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, paths: &RicekitPaths) {
        if let Some(parent) = Self::path(paths).parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = toml::to_string_pretty(self) {
            let _ = fs::write(Self::path(paths), text);
        }
    }
}
