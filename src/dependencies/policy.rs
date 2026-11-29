// SPDX-License-Identifier: GPL-3.0-or-later
//! Dependency policy and input validation (DEP-012/013/023).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::RicekitPaths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyConfig {
    #[serde(default)]
    pub automatic_installation: bool,
    #[serde(default)]
    pub include_optional: bool,
    #[serde(default)]
    pub allow_aur: bool,
    #[serde(default)]
    pub allow_custom_repositories: bool,
    #[serde(default = "default_true")]
    pub require_confirmation: bool,
    /// Explicit opt-in for real privileged installation. Disabled by default
    /// because the critical privilege/ENOSPC verifications are pending.
    #[serde(default)]
    pub privileged_installation: bool,
}

fn default_true() -> bool {
    true
}

impl Default for DependencyConfig {
    fn default() -> Self {
        Self {
            automatic_installation: false,
            include_optional: false,
            allow_aur: false,
            allow_custom_repositories: false,
            require_confirmation: true,
            privileged_installation: false,
        }
    }
}

impl DependencyConfig {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.config_file();
        if !path.exists() {
            return Ok(Self::default());
        }
        let text = fs::read_to_string(&path)?;
        let value: toml::Value = toml::from_str(&text).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        let Some(section) = value.get("dependencies") else {
            return Ok(Self::default());
        };
        section
            .clone()
            .try_into()
            .map_err(|error| RiceKitError::State(format!("invalid [dependencies] config: {error}")))
    }

    /// Refuses to weaken critical safety controls from the local config.
    pub fn validate(&self) -> Result<()> {
        if self.allow_aur {
            return Err(RiceKitError::Validation(
                "AUR installation is not supported".into(),
            ));
        }
        if self.allow_custom_repositories {
            return Err(RiceKitError::Validation(
                "custom package repositories are not allowed for automated installation".into(),
            ));
        }
        Ok(())
    }
}

/// Restrictive validation of a package name before any privileged command.
pub fn validate_package_name(raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(RiceKitError::Validation(
            "package name has invalid length".into(),
        ));
    }
    if name.starts_with('-') {
        return Err(RiceKitError::Validation(
            "package name must not start with '-'".into(),
        ));
    }
    if !name.bytes().enumerate().all(|(index, byte)| {
        if index == 0 {
            byte.is_ascii_alphanumeric()
        } else {
            byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'_' | b'-' | b'.')
        }
    }) {
        return Err(RiceKitError::Validation(format!(
            "invalid package name: {name}"
        )));
    }
    Ok(name.to_string())
}

/// Validates a repository/package identifier from a catalog or CLI.
pub fn validate_qualified_name(raw: &str) -> Result<(Option<String>, String)> {
    match raw.split_once('/') {
        Some((repo, package)) => {
            if repo.is_empty() || package.is_empty() || repo.contains('/') {
                return Err(RiceKitError::Validation(
                    "invalid qualified package name".into(),
                ));
            }
            if !crate::manifest::validator::validate_id_pattern(repo) {
                return Err(RiceKitError::Validation(format!(
                    "invalid repository id: {repo}"
                )));
            }
            if package.contains('/') {
                return Err(RiceKitError::Validation("invalid package name".into()));
            }
            Ok((Some(repo.to_string()), validate_package_name(package)?))
        }
        None => Ok((None, validate_package_name(raw)?)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_injection_names() {
        for value in [
            "-S", "../etc", "/bin/sh", "http://x", "a b", "a\nb", "a;id", "$(id)",
        ] {
            assert!(validate_package_name(value).is_err(), "accepted {value}");
        }
        assert_eq!(validate_package_name("waybar").unwrap(), "waybar");
        assert_eq!(validate_package_name("kitty+2.0").unwrap(), "kitty+2.0");
    }

    #[test]
    fn qualified_names_are_split() {
        assert_eq!(
            validate_qualified_name("community/waybar").unwrap(),
            (Some("community".into()), "waybar".into())
        );
        assert!(validate_qualified_name("community//waybar").is_err());
    }
}
