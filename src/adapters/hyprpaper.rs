// SPDX-License-Identifier: GPL-3.0-or-later
//! Hyprpaper adapter: persistent visual resource.

use std::path::Path;

use super::{
    run_reload_command, Adapter, AdapterCapabilities, AdapterError, ComponentKind, RuntimeStatus,
};
use crate::manifest::ValidationReport;
use crate::system::process;

pub struct HyprpaperAdapter;

impl Adapter for HyprpaperAdapter {
    fn name(&self) -> &'static str {
        "hyprpaper"
    }

    fn display_name(&self) -> &'static str {
        "Hyprpaper"
    }

    fn dotfile_target(&self) -> Option<&'static str> {
        Some("hyprpaper")
    }

    fn kind(&self) -> ComponentKind {
        ComponentKind::VisualResource
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            config_validation: true,
            restart: true,
            reload: true,
            requires_session: true,
            status_check: true,
            ..Default::default()
        }
    }

    fn validate_config(&self, path: &Path) -> Result<ValidationReport, AdapterError> {
        let contents = std::fs::read_to_string(path).map_err(|error| {
            AdapterError::InvalidConfig(format!("cannot read {}: {error}", path.display()))
        })?;
        let mut report = ValidationReport::default();
        let has_wallpaper = contents.lines().any(|line| {
            let line = line.trim().to_ascii_lowercase();
            line.starts_with("wallpaper") && line.contains('=')
        });
        if !has_wallpaper {
            report
                .warnings
                .push("no 'wallpaper =' directive found".to_string());
        }
        Ok(report)
    }

    fn runtime_status(&self) -> Result<RuntimeStatus, AdapterError> {
        if !self.is_installed() {
            return Ok(RuntimeStatus::NotInstalled);
        }
        if process::is_running(self.name()) {
            Ok(RuntimeStatus::RunningUnverified)
        } else {
            Ok(RuntimeStatus::InstalledNotRunning)
        }
    }

    fn reload(&self) -> Result<(), AdapterError> {
        if !process::command_exists("hyprctl") {
            return Err(AdapterError::Unsupported(
                self.name().into(),
                "hyprctl is required for reload".into(),
            ));
        }
        run_reload_command("hyprctl", &["hyprpaper", "reload"])
    }
}
