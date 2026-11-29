// SPDX-License-Identifier: GPL-3.0-or-later
//! Adapter registry and common component interface (FIX-008).

pub mod cava;
pub mod hyprland;
pub mod hyprpaper;
pub mod kitty;
pub mod rofi;
pub mod waybar;

use std::path::Path;

use thiserror::Error;

use crate::error::Result as KitResult;
use crate::manifest::ValidationReport;
use crate::system::packages;
use crate::system::process;

/// Component role. Not every application is a persistent service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComponentKind {
    Compositor,
    PersistentService,
    OnDemand,
    Interactive,
    VisualResource,
}

/// Operational state of a component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeStatus {
    NotInstalled,
    InstalledNotRunning,
    RunningManaged,
    RunningUnmanaged,
    RunningUnverified,
    Failed,
    Unknown,
}

/// Explicit capabilities: unsupported operations must never be simulated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AdapterCapabilities {
    pub config_validation: bool,
    pub start: bool,
    pub stop: bool,
    pub reload: bool,
    pub restart: bool,
    pub requires_session: bool,
    pub on_demand: bool,
    pub status_check: bool,
}

/// Adapter-specific failure, including explicit unsupported operations.
#[derive(Debug, Error)]
pub enum AdapterError {
    #[error("operation not supported by adapter '{0}': {1}")]
    Unsupported(String, String),
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),
    #[error("component command failed: {0}")]
    Command(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Behaviour RiceKit needs from a managed application.
pub trait Adapter: Send + Sync {
    fn name(&self) -> &'static str;
    fn display_name(&self) -> &'static str;
    fn dotfile_target(&self) -> Option<&'static str> {
        None
    }
    fn kind(&self) -> ComponentKind;
    fn capabilities(&self) -> AdapterCapabilities;

    fn is_installed(&self) -> bool {
        packages::is_installed(self.name())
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

    /// Returns a report; `ValidationReport::is_clean()` means no findings.
    fn validate_config(&self, path: &Path) -> Result<ValidationReport, AdapterError> {
        if !path.is_file() {
            return Err(AdapterError::InvalidConfig(format!(
                "configuration file not found: {}",
                path.display()
            )));
        }
        let mut report = ValidationReport::default();
        report.warnings.push(format!(
            "{} has no semantic configuration validator in this build",
            self.display_name()
        ));
        Ok(report)
    }

    fn start(&self) -> Result<(), AdapterError> {
        Err(AdapterError::Unsupported(
            self.name().to_string(),
            "start".to_string(),
        ))
    }

    fn stop(&self) -> Result<(), AdapterError> {
        Err(AdapterError::Unsupported(
            self.name().to_string(),
            "stop".to_string(),
        ))
    }

    fn reload(&self) -> Result<(), AdapterError> {
        Err(AdapterError::Unsupported(
            self.name().to_string(),
            "reload".to_string(),
        ))
    }
}

/// Returns one instance of every registered adapter.
pub fn all() -> Vec<Box<dyn Adapter>> {
    vec![
        Box::new(hyprland::HyprlandAdapter),
        Box::new(waybar::WaybarAdapter),
        Box::new(rofi::RofiAdapter),
        Box::new(kitty::KittyAdapter),
        Box::new(hyprpaper::HyprpaperAdapter),
        Box::new(cava::CavaAdapter),
    ]
}

pub fn get(name: &str) -> Option<Box<dyn Adapter>> {
    all().into_iter().find(|adapter| adapter.name() == name)
}

pub fn is_supported(name: &str) -> bool {
    get(name).is_some()
}

pub fn display_name(name: &str) -> Option<String> {
    get(name).map(|adapter| adapter.display_name().to_string())
}

/// Helper used by adapters with a fixed reload command.
pub fn run_reload_command(program: &str, args: &[&str]) -> Result<(), AdapterError> {
    let output =
        process::run(program, args).map_err(|error| AdapterError::Command(error.to_string()))?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(AdapterError::Command(format!(
            "{program} exited with {}: {}",
            output.status,
            if detail.is_empty() {
                "no details"
            } else {
                &detail
            }
        )))
    }
}

/// Helper for commands that report validation errors on stdout/stderr.
pub fn looks_like_config_error(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    lower.contains("error") || lower.contains("invalid") || lower.contains("failed to parse")
}

/// Convenience conversion used by the engine.
pub fn to_kit_error(name: &str, error: AdapterError) -> KitResult<()> {
    Err(crate::error::RiceKitError::System(format!(
        "adapter '{name}': {error}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_knows_all_supported_apps() {
        for name in crate::manifest::SUPPORTED_COMPONENTS {
            assert!(is_supported(name), "missing adapter for {name}");
        }
        assert!(!is_supported("unknown"));
    }

    #[test]
    fn unsupported_operations_are_explicit() {
        let adapter = rofi::RofiAdapter;
        assert!(matches!(
            adapter.start(),
            Err(AdapterError::Unsupported(..))
        ));
        assert!(matches!(adapter.stop(), Err(AdapterError::Unsupported(..))));
        assert!(matches!(
            adapter.reload(),
            Err(AdapterError::Unsupported(..))
        ));
    }
}
