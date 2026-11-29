// SPDX-License-Identifier: GPL-3.0-or-later
//! Hyprland compositor adapter (FIX-009).

use std::fs;
use std::path::Path;

use super::{
    looks_like_config_error, Adapter, AdapterCapabilities, AdapterError, ComponentKind,
    RuntimeStatus,
};
use crate::manifest::ValidationReport;
use crate::system::process;

pub struct HyprlandAdapter;

impl Adapter for HyprlandAdapter {
    fn name(&self) -> &'static str {
        "hyprland"
    }

    fn display_name(&self) -> &'static str {
        "Hyprland"
    }

    fn dotfile_target(&self) -> Option<&'static str> {
        Some("hypr")
    }

    fn kind(&self) -> ComponentKind {
        ComponentKind::Compositor
    }

    fn capabilities(&self) -> AdapterCapabilities {
        AdapterCapabilities {
            config_validation: true,
            reload: true,
            requires_session: true,
            status_check: true,
            ..Default::default()
        }
    }

    fn runtime_status(&self) -> Result<RuntimeStatus, AdapterError> {
        if !self.is_installed() {
            return Ok(RuntimeStatus::NotInstalled);
        }
        if process::command_exists("hyprctl") && hypr_session_active() {
            // RiceKit never starts or stops the compositor itself.
            Ok(RuntimeStatus::RunningUnmanaged)
        } else {
            Ok(RuntimeStatus::InstalledNotRunning)
        }
    }

    fn validate_config(&self, path: &Path) -> Result<ValidationReport, AdapterError> {
        let contents = fs::read_to_string(path).map_err(|error| {
            AdapterError::InvalidConfig(format!("cannot read {}: {error}", path.display()))
        })?;
        let mut report = ValidationReport::default();

        // VERIFY-007: a Lua config must not be validated with a Hyprlang
        // brace checker. Lua is never executed by RiceKit.
        if config_format(path, &contents) == ConfigFormat::Lua {
            report.warnings.push(
                "Lua configuration detected: only structural file checks are available; \
                 static validation of Lua semantics and side effects is not supported"
                    .into(),
            );
            return Ok(report);
        }

        let mut depth = 0i32;
        for line in contents.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            depth += line.matches('{').count() as i32;
            depth -= line.matches('}').count() as i32;
            if depth < 0 {
                return Err(AdapterError::InvalidConfig(
                    "unbalanced closing brace in Hyprland configuration".into(),
                ));
            }
            if let Some(value) = line
                .strip_prefix("source")
                .and_then(|v| v.trim_start().strip_prefix('='))
            {
                let included = value.trim().trim_matches('"');
                if included.starts_with('~') || included.starts_with('/') {
                    report.warnings.push(format!(
                        "included path '{included}' cannot be validated automatically"
                    ));
                } else if let Some(parent) = path.parent() {
                    let resolved = parent.join(included);
                    if !resolved.is_file() {
                        report
                            .warnings
                            .push(format!("included file is missing: {included}"));
                    }
                }
            }
            let lowered = line.to_ascii_lowercase();
            if lowered.starts_with("exec-once") || lowered.starts_with("exec =") {
                report.warnings.push(
                    "configuration declares automatic execution; use trusted dotfiles only".into(),
                );
            }
        }
        if depth != 0 {
            return Err(AdapterError::InvalidConfig(
                "unbalanced braces in Hyprland configuration".into(),
            ));
        }
        Ok(report)
    }

    fn reload(&self) -> Result<(), AdapterError> {
        if !hypr_session_active() || !process::command_exists("hyprctl") {
            return Err(AdapterError::Unsupported(
                "hyprland".into(),
                "reload requires an active Hyprland session with hyprctl".into(),
            ));
        }
        // Do not treat the exit code as the only evidence of success.
        let output = process::run("hyprctl", &["reload"])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if looks_like_config_error(&combined) {
            return Err(AdapterError::Command(format!(
                "hyprctl reload reported an error: {}",
                combined.trim()
            )));
        }
        if !output.status.success() {
            return Err(AdapterError::Command(format!(
                "hyprctl reload exited with {}",
                output.status
            )));
        }
        let probe = process::run("hyprctl", &["version"])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        if !probe.status.success() {
            return Err(AdapterError::Command(
                "Hyprland session did not respond after reload".into(),
            ));
        }
        // VERIFY-008/009: reload exit code and `version` are not sufficient
        // evidence; ask the running compositor for its parse errors.
        let errors = process::run("hyprctl", &["configerrors"])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        let error_text = format!(
            "{}{}",
            String::from_utf8_lossy(&errors.stdout),
            String::from_utf8_lossy(&errors.stderr)
        );
        if !errors.status.success() || looks_like_config_error(&error_text) {
            return Err(AdapterError::Command(format!(
                "Hyprland reported configuration errors after reload: {}",
                error_text.trim()
            )));
        }
        Ok(())
    }
}

/// Detected Hyprland configuration format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigFormat {
    Hyprlang,
    Lua,
    Unknown,
}

/// Detects the configuration format without interpreting its contents.
pub fn config_format(path: &Path, contents: &str) -> ConfigFormat {
    if path.extension().and_then(|value| value.to_str()) == Some("lua") {
        return ConfigFormat::Lua;
    }
    let lower = contents.to_ascii_lowercase();
    if lower.contains("require(")
        || lower.contains("function ")
        || lower.contains("local ")
        || lower.contains("hyprland.on_event")
    {
        return ConfigFormat::Lua;
    }
    if lower.contains("=") || lower.contains("{") {
        ConfigFormat::Hyprlang
    } else {
        ConfigFormat::Unknown
    }
}

/// Reads the installed Hyprland version from `hyprctl version`.
pub fn installed_version() -> Option<String> {
    let output = process::run("hyprctl", &["version"]).ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let first = text.lines().next()?.trim();
    let version = first.split_whitespace().nth(1)?;
    Some(version.to_string())
}

fn hypr_session_active() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
        || std::env::var("XDG_CURRENT_DESKTOP")
            .map(|value| value.to_ascii_lowercase().contains("hyprland"))
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unbalanced_configuration() {
        let adapter = HyprlandAdapter;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hyprland.conf");
        fs::write(&path, "general {\n  gaps_in = 5\n").unwrap();
        assert!(adapter.validate_config(&path).is_err());
        fs::write(&path, "general {\n  gaps_in = 5\n}\n").unwrap();
        assert!(adapter.validate_config(&path).unwrap().is_clean());
    }

    #[test]
    fn lua_configuration_is_not_validated_as_hyprlang() {
        let adapter = HyprlandAdapter;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hyprland.lua");
        fs::write(&path, "require('hyprland')\nlocal x = { a = 1 }\n").unwrap();
        let report = adapter.validate_config(&path).unwrap();
        assert!(report
            .warnings
            .iter()
            .any(|w| w.contains("Lua configuration")));
        assert_eq!(
            config_format(&path, &fs::read_to_string(&path).unwrap()),
            ConfigFormat::Lua
        );
    }

    #[test]
    fn warns_about_missing_included_file() {
        let adapter = HyprlandAdapter;
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("hyprland.conf");
        fs::write(&path, "source = missing.conf\n").unwrap();
        let report = adapter.validate_config(&path).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("missing")));
    }
}
