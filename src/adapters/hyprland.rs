// SPDX-License-Identifier: GPL-3.0-or-later
//! Hyprland compositor adapter (FIX-009).

use std::fs;
use std::path::{Path, PathBuf};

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
        crate::system::faults::fault("BEFORE_COMPOSITOR_RELOAD")
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        let output = process::run("hyprctl", &["reload"])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        // Deterministic injection point inside the reload operation, after
        // the compositor command ran but before activation is verified.
        crate::system::faults::fault("AFTER_COMPOSITOR_RELOAD_BEFORE_VERIFICATION")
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

/// Effective configuration of the *running* compositor (FIX-002).
///
/// This is detected from the active session and the configuration files that
/// actually exist. It is never inferred from the installed version alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveConfig {
    pub path: PathBuf,
    pub format: ConfigFormat,
    pub version: Option<String>,
    pub ambiguous: bool,
}

/// Detects the effective Hyprland configuration of the active session.
///
/// Returns `None` when no graphical Hyprland session is available, so
/// read-only inspection and recovery keep working offline.
pub fn effective_config() -> Option<EffectiveConfig> {
    if !hypr_session_active() {
        return None;
    }
    let config_home = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    let base = config_home.join("hypr");
    let lua = base.join("hyprland.lua");
    let legacy = base.join("hyprland.conf");
    let version = installed_version();

    if let Ok(custom) = std::env::var("HYPRLAND_CONFIG") {
        let path = PathBuf::from(custom);
        if path.is_file() {
            let contents = fs::read_to_string(&path).unwrap_or_default();
            return Some(EffectiveConfig {
                format: config_format(&path, &contents),
                path,
                version,
                ambiguous: false,
            });
        }
    }

    let lua_exists = lua.is_file();
    let legacy_exists = legacy.is_file();
    if lua_exists && legacy_exists {
        return Some(EffectiveConfig {
            path: lua,
            format: ConfigFormat::Unknown,
            version,
            ambiguous: true,
        });
    }
    if lua_exists {
        return Some(EffectiveConfig {
            path: lua,
            format: ConfigFormat::Lua,
            version,
            ambiguous: false,
        });
    }
    if legacy_exists {
        return Some(EffectiveConfig {
            path: legacy,
            format: ConfigFormat::Hyprlang,
            version,
            ambiguous: false,
        });
    }
    // No configuration could be identified: activation cannot be verified.
    Some(EffectiveConfig {
        path: lua,
        format: ConfigFormat::Unknown,
        version,
        ambiguous: true,
    })
}

/// Runtime values reported by the active compositor (FIX-004).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeSnapshot {
    pub gaps_in: Option<i64>,
    pub gaps_out: Option<i64>,
    pub border_size: Option<i64>,
    pub config_errors: Vec<String>,
    pub instance: Option<String>,
}

/// Normalizes the runtime representations Hyprland uses for scalar options.
fn parse_option_value(value: &serde_json::Value, name: &str) -> Option<i64> {
    if let Some(number) = value.get("int").and_then(serde_json::Value::as_i64) {
        return Some(number);
    }
    // Hyprland 0.57 reports css_gaps as a four-value string, for example
    // "5 5 5 5". A single edge is sufficient for a scalar assertion.
    if let Some(css) = value.get("css").and_then(serde_json::Value::as_str) {
        if let Some(first) = css.split_whitespace().next() {
            if let Ok(number) = first.parse::<i64>() {
                return Some(number);
            }
        }
    }
    let entry = value.get(name.trim_start_matches("general:"))?;
    if let Some(number) = entry.get("int").and_then(serde_json::Value::as_i64) {
        return Some(number);
    }
    if let Some(gap) = entry.get("css_gap_data") {
        for key in ["top", "left", "right", "bottom"] {
            if let Some(number) = gap.get(key).and_then(serde_json::Value::as_i64) {
                return Some(number);
            }
        }
    }
    entry.as_i64()
}

fn option_i64(name: &str) -> Option<i64> {
    let output = process::run("hyprctl", &["-j", "getoption", name]).ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    parse_option_value(&value, name)
}

/// Reads runtime state with bounded, read-only queries. No value is injected.
pub fn runtime_snapshot() -> Result<RuntimeSnapshot, AdapterError> {
    let mut snapshot = RuntimeSnapshot {
        gaps_in: option_i64("general:gaps_in"),
        gaps_out: option_i64("general:gaps_out"),
        border_size: option_i64("general:border_size"),
        instance: std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
        config_errors: Vec::new(),
    };
    if process::command_exists("hyprctl") {
        let output = process::run("hyprctl", &["configerrors"])
            .map_err(|error| AdapterError::Command(error.to_string()))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        if looks_like_config_error(&text) {
            snapshot.config_errors.push(text.trim().to_string());
        }
    }
    Ok(snapshot)
}

fn rice_config_formats(
    manifest: &crate::manifest::Manifest,
    rice_root: &Path,
) -> Vec<ConfigFormat> {
    let mut formats = Vec::new();
    for dotfile in &manifest.dotfiles {
        let source = rice_root.join(&dotfile.source);
        let mut candidates = Vec::new();
        if source.is_dir() {
            if let Ok(entries) = fs::read_dir(&source) {
                for entry in entries.flatten() {
                    candidates.push(entry.path());
                }
            }
        } else {
            candidates.push(source);
        }
        for candidate in candidates {
            // Only the compositor configuration determines Hyprland format.
            // Other dotfiles (Waybar, Hyprpaper, Kitty, ...) are not Hyprland
            // configuration and must not be classified as Hyprlang.
            let is_compositor_config = matches!(
                candidate.file_name().and_then(|value| value.to_str()),
                Some("hyprland.lua") | Some("hyprland.conf")
            );
            if !is_compositor_config {
                continue;
            }
            let contents = fs::read_to_string(&candidate).unwrap_or_default();
            let format = config_format(&candidate, &contents);
            if format != ConfigFormat::Unknown && !formats.contains(&format) {
                formats.push(format);
            }
        }
    }
    formats
}

/// Rejects an incompatible rice before any desktop file is modified.
///
/// Offline operations remain available: without an active session there is no
/// activation to verify, so this check is a no-op.
pub fn check_rice_compatibility(
    manifest: &crate::manifest::Manifest,
    rice_root: &Path,
) -> crate::error::Result<()> {
    use crate::error::RiceKitError;

    let Some(effective) = effective_config() else {
        return Ok(());
    };
    let formats = rice_config_formats(manifest, rice_root);
    let declared = manifest
        .compatibility
        .hyprland
        .as_ref()
        .and_then(|value| value.config_format.as_deref());

    if let Some(declared) = declared {
        let declared_format = match declared.to_ascii_lowercase().as_str() {
            "lua" => ConfigFormat::Lua,
            "hyprlang" => ConfigFormat::Hyprlang,
            other => {
                return Err(RiceKitError::Compatibility(format!(
                    "unsupported Hyprland config_format declaration: {other}"
                )))
            }
        };
        if formats.len() != 1 || !formats.contains(&declared_format) {
            return Err(RiceKitError::Compatibility(format!(
                "Hyprland config_format declaration '{declared}' does not match package contents"
            )));
        }
    }

    let Some(minimum) = manifest
        .compatibility
        .hyprland
        .as_ref()
        .and_then(|value| value.minimum_version.as_deref())
    else {
        // No declaration: fall through to content-vs-session comparison.
        let _ = declared;
        return compare_formats(&effective, &formats);
    };
    let minimum_version = semver::Version::parse(minimum).map_err(|error| {
        RiceKitError::Compatibility(format!("invalid minimum_version '{minimum}': {error}"))
    })?;
    if let Some(installed) = effective.version.as_deref() {
        let installed_clean = installed.trim_start_matches('v');
        if let Ok(installed_version) = semver::Version::parse(installed_clean) {
            if installed_version < minimum_version {
                return Err(RiceKitError::Compatibility(format!(
                    "Hyprland {installed_clean} is older than the declared minimum {minimum}"
                )));
            }
        }
    }
    compare_formats(&effective, &formats)
}

fn compare_formats(
    effective: &EffectiveConfig,
    formats: &[ConfigFormat],
) -> crate::error::Result<()> {
    use crate::error::RiceKitError;

    if effective.ambiguous || effective.format == ConfigFormat::Unknown {
        return Err(RiceKitError::Compatibility(
            "Incompatible Hyprland configuration. The effective configuration cannot be \
             determined reliably; no desktop files were modified."
                .into(),
        ));
    }
    if formats.is_empty() {
        return Ok(());
    }
    if formats.len() > 1 {
        return Err(RiceKitError::Compatibility(
            "Incompatible Hyprland configuration. The package mixes Lua and Hyprlang \
             configuration formats; no desktop files were modified."
                .into(),
        ));
    }
    if !formats.contains(&effective.format) {
        let package = match formats[0] {
            ConfigFormat::Lua => "Lua",
            ConfigFormat::Hyprlang => "legacy Hyprlang",
            ConfigFormat::Unknown => "unknown",
        };
        let active = match effective.format {
            ConfigFormat::Lua => "Lua",
            ConfigFormat::Hyprlang => "legacy Hyprlang",
            ConfigFormat::Unknown => "unknown",
        };
        return Err(RiceKitError::Compatibility(format!(
            "Incompatible Hyprland configuration. The active compositor uses {active} \
             configuration, but this rice provides a {package} configuration. \
             No desktop files were modified."
        )));
    }
    Ok(())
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
    fn unrelated_dotfiles_do_not_change_config_format() {
        let root = tempfile::tempdir().unwrap();
        let lua = root.path().join("hyprland.lua");
        fs::write(&lua, "hl.config({ general = { gaps_in = 8 } })\n").unwrap();
        let other = root.path().join("hyprpaper.conf");
        fs::write(&other, "wallpaper = ,/tmp/wall.png\n").unwrap();
        let manifest = crate::manifest::parse_str(
            r#"
schema_version = 1
[rice]
id = "fmt-test"
name = "Format Test"
version = "1.0.0"
author = "Test"
description = "test"
license = "GPL-3.0-or-later"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[components]
compositor = "hyprland"
[[dotfiles]]
source = "hyprland.lua"
target = "hypr/hyprland.lua"
[[dotfiles]]
source = "hyprpaper.conf"
target = "hyprpaper/hyprpaper.conf"
"#,
        )
        .unwrap();
        let formats = rice_config_formats(&manifest, root.path());
        assert_eq!(formats, vec![ConfigFormat::Lua]);
    }

    #[test]
    fn runtime_option_json_is_normalized() {
        let gaps: serde_json::Value =
            serde_json::from_str(r#"{"option":"general:gaps_in","css":"8 8 8 8","set":true}"#)
                .unwrap();
        assert_eq!(parse_option_value(&gaps, "general:gaps_in"), Some(8));
        let scalar: serde_json::Value =
            serde_json::from_str(r#"{"option":"general:border_size","int":2,"set":true}"#).unwrap();
        assert_eq!(parse_option_value(&scalar, "general:border_size"), Some(2));
    }

    #[test]
    fn legacy_rice_is_rejected_on_a_lua_session() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("hyprland.conf");
        fs::write(&source, "general {\n  gaps_in = 5\n}\n").unwrap();
        let contents = fs::read_to_string(&source).unwrap();
        let formats = vec![config_format(&source, &contents)];
        let effective = EffectiveConfig {
            path: root.path().join("hyprland.lua"),
            format: ConfigFormat::Lua,
            version: Some("0.57.2".into()),
            ambiguous: false,
        };
        let error = compare_formats(&effective, &formats).unwrap_err();
        assert!(error
            .to_string()
            .contains("Incompatible Hyprland configuration"));
        assert!(error.to_string().contains("No desktop files were modified"));
    }

    #[test]
    fn lua_rice_is_accepted_on_a_lua_session() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("hyprland.lua");
        fs::write(&source, "hl.config({ general = { gaps_in = 8 } })\n").unwrap();
        let contents = fs::read_to_string(&source).unwrap();
        let formats = vec![config_format(&source, &contents)];
        let effective = EffectiveConfig {
            path: source.clone(),
            format: ConfigFormat::Lua,
            version: Some("0.57.2".into()),
            ambiguous: false,
        };
        assert!(compare_formats(&effective, &formats).is_ok());
    }

    #[test]
    fn ambiguous_session_is_rejected_before_writes() {
        let root = tempfile::tempdir().unwrap();
        let effective = EffectiveConfig {
            path: root.path().join("hyprland.lua"),
            format: ConfigFormat::Unknown,
            version: None,
            ambiguous: true,
        };
        assert!(compare_formats(&effective, &[ConfigFormat::Lua]).is_err());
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
