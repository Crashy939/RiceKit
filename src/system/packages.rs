// SPDX-License-Identifier: GPL-3.0-or-later
//! Pacman-based dependency detection.
//!
//! RiceKit never installs packages itself: it only reports what is missing
//! and prints the command the user can run manually.

use crate::error::{Result, RiceKitError};

use super::process;

/// Returns true when `pacman` is available in `PATH`.
pub fn pacman_available() -> bool {
    process::command_exists("pacman")
}

/// Validates a package name before it is passed to pacman.
pub fn valid_package_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 80 {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '_' | '-' | '.'))
}

/// Parses the output of `pacman -Q` into a set of installed package names.
pub fn parse_query_output(output: &str) -> std::collections::BTreeSet<String> {
    output
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| valid_package_name(name))
        .map(str::to_string)
        .collect()
}

/// Returns installed package names with versions from one `pacman -Q`.
pub fn installed_versions() -> std::collections::BTreeMap<String, String> {
    let mut result = std::collections::BTreeMap::new();
    if !pacman_available() {
        return result;
    }
    if let Ok(output) = process::run("pacman", &["-Q"]) {
        if output.status.success() {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                let mut parts = line.split_whitespace();
                if let (Some(name), Some(version)) = (parts.next(), parts.next()) {
                    if valid_package_name(name) {
                        result.insert(name.to_string(), version.to_string());
                    }
                }
            }
        }
    }
    result
}

/// Pacman version string, if available.
pub fn version() -> Option<String> {
    let output = process::run("pacman", &["--version"]).ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .next()
        .map(|line| line.trim().to_string())
}

/// Queries all installed packages with a single `pacman -Q` invocation.
pub fn installed_set() -> std::collections::BTreeSet<String> {
    if !pacman_available() {
        return std::collections::BTreeSet::new();
    }
    process::run("pacman", &["-Q"])
        .map(|output| {
            if output.status.success() {
                parse_query_output(&String::from_utf8_lossy(&output.stdout))
            } else {
                std::collections::BTreeSet::new()
            }
        })
        .unwrap_or_default()
}

/// Returns true when `pacman -Q <name>` succeeds.
pub fn is_installed(name: &str) -> bool {
    if !valid_package_name(name) || !pacman_available() {
        return false;
    }
    process::run("pacman", &["-Q", name])
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Returns the names from `packages` that are not installed.
pub fn missing(packages: &[String]) -> Vec<String> {
    packages
        .iter()
        .filter(|name| !is_installed(name))
        .cloned()
        .collect()
}

/// Builds the manual installation command shown to the user.
pub fn install_hint(packages: &[String]) -> String {
    let mut unique: Vec<String> = Vec::new();
    for name in packages {
        if !unique.contains(name) {
            unique.push(name.clone());
        }
    }
    format!("sudo pacman -S --needed {}", unique.join(" "))
}

/// Formats the missing-dependency report used by `apply` and `doctor`.
pub fn missing_report(packages: &[String]) -> Result<()> {
    if packages.is_empty() {
        return Ok(());
    }
    for name in packages {
        if !valid_package_name(name) {
            return Err(RiceKitError::validation(format!(
                "invalid dependency name in manifest: {name}"
            )));
        }
    }
    Err(RiceKitError::Dependencies(format!(
        "Missing dependencies:\n\n{}\nSuggested installation command:\n\n  {}\n",
        packages
            .iter()
            .map(|name| format!("  - {name}"))
            .collect::<Vec<_>>()
            .join("\n"),
        install_hint(packages)
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_package_names() {
        assert!(valid_package_name("waybar"));
        assert!(valid_package_name("kitty-plus_2.0"));
        assert!(!valid_package_name("../etc"));
        assert!(!valid_package_name(""));
        assert!(!valid_package_name("-bad"));
    }

    #[test]
    fn pacman_query_output_is_parsed() {
        let output = "waybar 1.2.0-1\nrofi 1.7.5-2\ninvalid;name 1.0\n";
        let set = parse_query_output(output);
        assert!(set.contains("waybar"));
        assert!(set.contains("rofi"));
        assert!(!set.contains("invalid;name"));
    }

    #[test]
    fn installs_hint_is_deduplicated() {
        assert_eq!(
            install_hint(&["waybar".into(), "waybar".into(), "rofi".into()]),
            "sudo pacman -S --needed waybar rofi"
        );
    }
}
