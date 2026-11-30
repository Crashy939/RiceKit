// SPDX-License-Identifier: GPL-3.0-or-later
//! System detection and diagnostics.

pub mod faults;
pub mod filesystem;
pub mod locking;
pub mod metadata;
pub mod packages;
pub mod process;
pub mod test_hooks;

pub use filesystem::RicekitPaths;
pub use locking::{StateLock, LOCK_SCOPE};

use std::fs;
use std::path::Path;

use crate::error::Result;

/// Result of a single diagnostic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticStatus {
    Ok,
    Warn,
    Fail,
}

impl DiagnosticStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "OK",
            Self::Warn => "WARN",
            Self::Fail => "FAIL",
        }
    }
}

/// One line of the `doctor` report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub status: DiagnosticStatus,
    pub label: String,
    pub detail: String,
}

/// Full `doctor` report.
#[derive(Debug, Clone)]
pub struct DoctorReport {
    pub diagnostics: Vec<Diagnostic>,
    /// True when no check failed (warnings are allowed).
    pub ready: bool,
}

/// Detects the distribution from `/etc/os-release`.
///
/// Returns `(ID, human readable name)`.
pub fn distribution() -> (String, String) {
    let contents = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let mut id = String::new();
    let mut name = String::new();
    for line in contents.lines() {
        if let Some(value) = line.strip_prefix("ID=") {
            id = value.trim().trim_matches('"').to_ascii_lowercase();
        }
        if let Some(value) = line.strip_prefix("NAME=") {
            name = value.trim().trim_matches('"').to_string();
        }
    }
    if name.is_empty() {
        name = if id.is_empty() {
            "Unknown".to_string()
        } else {
            id.clone()
        };
    }
    (id, name)
}

/// Detects the active compositor from the Wayland environment.
pub fn compositor() -> Option<String> {
    let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let session = std::env::var("DESKTOP_SESSION").unwrap_or_default();
    let has_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();

    if signature
        || current_desktop.to_ascii_lowercase().contains("hyprland")
        || session.to_ascii_lowercase().contains("hyprland")
    {
        return Some("hyprland".to_string());
    }
    if has_wayland && (current_desktop.is_empty() && session.is_empty()) {
        return None;
    }
    None
}

/// Runs every check used by `ricectl doctor`.
pub fn doctor(paths: &RicekitPaths) -> Result<DoctorReport> {
    let mut diagnostics = Vec::new();
    let mut push = |status, label: &str, detail: String| {
        diagnostics.push(Diagnostic {
            status,
            label: label.to_string(),
            detail,
        });
    };

    let (distro_id, distro_name) = distribution();
    if distro_id == "arch" {
        push(DiagnosticStatus::Ok, "Operating system", distro_name);
    } else {
        push(
            DiagnosticStatus::Fail,
            "Operating system",
            format!("{distro_name} (only Arch Linux is supported in 0.1.0)"),
        );
    }

    match compositor() {
        Some(value) if value == "hyprland" => {
            push(DiagnosticStatus::Ok, "Compositor", "Hyprland".to_string());
        }
        _ => push(
            DiagnosticStatus::Warn,
            "Compositor",
            "Hyprland not detected in this session".to_string(),
        ),
    }

    if packages::pacman_available() {
        push(
            DiagnosticStatus::Ok,
            "Package manager",
            "Pacman".to_string(),
        );
    } else {
        push(
            DiagnosticStatus::Fail,
            "Package manager",
            "Pacman not found in PATH".to_string(),
        );
    }

    for (label, path) in [
        ("Configuration directory", paths.config_dir()),
        ("Data directory", paths.data_dir()),
        ("State directory", paths.state_dir()),
        ("Cache directory", paths.cache_dir()),
    ] {
        if path_exists_and_writable(&path) {
            push(DiagnosticStatus::Ok, label, path.display().to_string());
        } else {
            push(
                DiagnosticStatus::Warn,
                label,
                format!("{} (not writable)", path.display()),
            );
        }
    }

    if process::is_root() {
        push(
            DiagnosticStatus::Fail,
            "Privileges",
            "running as root is not allowed".to_string(),
        );
    } else {
        push(
            DiagnosticStatus::Ok,
            "Privileges",
            format!("running as {}", process::current_username()),
        );
    }

    match std::env::var("WAYLAND_DISPLAY") {
        Ok(value) if !value.is_empty() => {
            push(DiagnosticStatus::Ok, "Wayland session", value);
        }
        _ => push(
            DiagnosticStatus::Warn,
            "Wayland session",
            "WAYLAND_DISPLAY is not set".to_string(),
        ),
    }

    // OPT-001: one `pacman -Q` instead of five `pacman -Q <name>` calls.
    let installed = packages::installed_set();
    for package in ["waybar", "rofi", "kitty", "hyprpaper", "cava"] {
        if installed.contains(package) {
            push(
                DiagnosticStatus::Ok,
                &capitalize(package),
                "installed".to_string(),
            );
        } else {
            push(
                DiagnosticStatus::Warn,
                &capitalize(package),
                "not installed".to_string(),
            );
        }
    }

    let ready = diagnostics
        .iter()
        .all(|item| item.status != DiagnosticStatus::Fail);
    Ok(DoctorReport { diagnostics, ready })
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn path_exists_and_writable(path: &Path) -> bool {
    path.is_dir() && process::is_writable(path)
}
