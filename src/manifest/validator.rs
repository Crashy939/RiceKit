// SPDX-License-Identifier: GPL-3.0-or-later
//! Manifest validation, compatibility checks and dependency checks.
//!
//! Validation never writes anything. Hard violations (path traversal,
//! unsupported schema, unknown applications, missing files) produce an
//! error; suspicious configuration constructs produce warnings.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{
    assert_no_symlinks, canonicalize_within, list_files, safe_relative_path,
};
use crate::system::packages;
use crate::system::{compositor, distribution};

use super::schema::Manifest;

/// Distributions supported by RiceKit 0.1.0.
pub const SUPPORTED_DISTRIBUTIONS: &[&str] = &["arch"];
/// Compositors supported by RiceKit 0.1.0.
pub const SUPPORTED_COMPOSITORS: &[&str] = &["hyprland"];
/// Applications with a registered adapter.
pub const SUPPORTED_COMPONENTS: &[&str] =
    &["hyprland", "waybar", "rofi", "kitty", "hyprpaper", "cava"];

/// Non-fatal findings from a validation run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    pub warnings: Vec<String>,
}

impl ValidationReport {
    pub fn is_clean(&self) -> bool {
        self.warnings.is_empty()
    }
}

/// Validates the manifest itself and the files it references.
pub fn validate_manifest(manifest: &Manifest, rice_root: &Path) -> Result<ValidationReport> {
    let mut warnings = Vec::new();

    if manifest.schema_version != super::schema::SUPPORTED_SCHEMA_VERSION {
        return Err(RiceKitError::Manifest(format!(
            "unsupported schema_version {}: this build supports {}",
            manifest.schema_version,
            super::schema::SUPPORTED_SCHEMA_VERSION
        )));
    }

    validate_metadata(manifest, &mut warnings)?;
    validate_compatibility(manifest)?;
    validate_dependencies(manifest, &mut warnings)?;
    validate_components(manifest, &mut warnings)?;
    validate_dotfiles(manifest, rice_root)?;
    validate_assets(manifest, rice_root)?;
    scan_auto_execution(manifest, rice_root, &mut warnings)?;

    warnings.push(
        "Only apply rices from trusted local sources: manifest validation cannot \
         guarantee that application config files are safe"
            .to_string(),
    );

    Ok(ValidationReport { warnings })
}

fn validate_metadata(manifest: &Manifest, warnings: &mut Vec<String>) -> Result<()> {
    let rice = &manifest.rice;
    if !valid_id(&rice.id) {
        return Err(RiceKitError::validation(format!(
            "invalid rice id '{}': use 1-64 lowercase letters, digits or '-' (no leading, trailing or doubled '-')",
            rice.id
        )));
    }
    for (field, value) in [
        ("name", &rice.name),
        ("version", &rice.version),
        ("author", &rice.author),
    ] {
        if value.trim().is_empty() {
            return Err(RiceKitError::validation(format!(
                "[rice].{field} must not be empty"
            )));
        }
    }
    if !semver_like(&rice.version) {
        warnings.push(format!(
            "rice version '{}' is not semver-like (expected MAJOR.MINOR.PATCH)",
            rice.version
        ));
    }
    Ok(())
}

fn validate_compatibility(manifest: &Manifest) -> Result<()> {
    if manifest.compatibility.distributions.is_empty() {
        return Err(RiceKitError::Compatibility(
            "compatibility.distributions must not be empty".to_string(),
        ));
    }
    if manifest.compatibility.compositors.is_empty() {
        return Err(RiceKitError::Compatibility(
            "compatibility.compositors must not be empty".to_string(),
        ));
    }
    for distro in &manifest.compatibility.distributions {
        if !SUPPORTED_DISTRIBUTIONS.contains(&distro.as_str()) {
            return Err(RiceKitError::Compatibility(format!(
                "unsupported distribution '{distro}' in manifest (supported: arch)"
            )));
        }
    }
    for name in &manifest.compatibility.compositors {
        if !SUPPORTED_COMPOSITORS.contains(&name.as_str()) {
            return Err(RiceKitError::Compatibility(format!(
                "unsupported compositor '{name}' in manifest (supported: hyprland)"
            )));
        }
    }
    if let Some(compositor_name) = &manifest.components.compositor {
        if !manifest.compatibility.compositors.contains(compositor_name) {
            return Err(RiceKitError::Compatibility(format!(
                "components.compositor '{compositor_name}' is not listed in compatibility.compositors"
            )));
        }
    }
    Ok(())
}

fn validate_dependencies(manifest: &Manifest, warnings: &mut Vec<String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for name in manifest
        .dependencies
        .required
        .iter()
        .chain(manifest.dependencies.optional.iter())
    {
        if !packages::valid_package_name(name) {
            return Err(RiceKitError::validation(format!(
                "invalid dependency name: '{name}'"
            )));
        }
        if !seen.insert(name.clone()) {
            warnings.push(format!("duplicate dependency '{name}' in manifest"));
        }
    }
    Ok(())
}

fn validate_components(manifest: &Manifest, warnings: &mut Vec<String>) -> Result<()> {
    let mut seen = BTreeSet::new();
    for (slot, name) in manifest.components.entries() {
        if !SUPPORTED_COMPONENTS.contains(&name.as_str()) {
            return Err(RiceKitError::validation(format!(
                "component '{name}' (slot '{slot}') has no registered adapter"
            )));
        }
        if !seen.insert(name.clone()) {
            warnings.push(format!(
                "application '{name}' is configured in more than one slot"
            ));
        }
    }
    Ok(())
}

fn validate_dotfiles(manifest: &Manifest, rice_root: &Path) -> Result<()> {
    if manifest.dotfiles.is_empty() {
        return Err(RiceKitError::validation(
            "dotfiles must contain at least one entry",
        ));
    }

    let mut targets: Vec<(String, std::path::PathBuf)> = Vec::new();
    for dotfile in &manifest.dotfiles {
        let source = safe_relative_path(&dotfile.source).map_err(|error| {
            RiceKitError::validation(format!(
                "invalid dotfiles.source '{}': {error}",
                dotfile.source
            ))
        })?;
        let target = safe_relative_path(&dotfile.target).map_err(|error| {
            RiceKitError::validation(format!(
                "invalid dotfiles.target '{}': {error}",
                dotfile.target
            ))
        })?;

        assert_no_symlinks(rice_root, &source)?;
        let absolute_source = rice_root.join(&source);
        canonicalize_within(rice_root, &absolute_source).map_err(|error| {
            RiceKitError::validation(format!("dotfile source missing: {error}"))
        })?;

        if target.as_os_str() == "ricekit" || target.starts_with("ricekit") {
            return Err(RiceKitError::security(
                "dotfiles.target must not write into RiceKit's own configuration directory",
            ));
        }

        if targets.iter().any(|(_, existing)| {
            existing == &target || existing.starts_with(&target) || target.starts_with(existing)
        }) {
            return Err(RiceKitError::validation(format!(
                "duplicate or nested dotfiles.target '{}'",
                dotfile.target
            )));
        }
        targets.push((dotfile.target.clone(), target));
    }
    Ok(())
}

fn validate_assets(manifest: &Manifest, rice_root: &Path) -> Result<()> {
    for asset in [&manifest.assets.preview, &manifest.assets.wallpaper]
        .into_iter()
        .flatten()
    {
        let relative = safe_relative_path(asset).map_err(|error| {
            RiceKitError::validation(format!("invalid asset path '{asset}': {error}"))
        })?;
        assert_no_symlinks(rice_root, &relative)?;
        let absolute = rice_root.join(&relative);
        canonicalize_within(rice_root, &absolute)
            .map_err(|error| RiceKitError::validation(format!("asset file missing: {error}")))?;
    }
    Ok(())
}

/// Patterns that may cause applications to execute commands on startup.
const EXEC_MARKERS: &[&str] = &[
    "exec-once",
    "exec =",
    "exec=",
    "\"exec\"",
    "'exec'",
    "execspawn",
    "execr=",
    "autostart",
    "auto-start",
    "/bin/sh -c",
    "/bin/bash -c",
];

fn scan_auto_execution(
    manifest: &Manifest,
    rice_root: &Path,
    warnings: &mut Vec<String>,
) -> Result<()> {
    let mut reported = 0;
    for dotfile in &manifest.dotfiles {
        let relative = safe_relative_path(&dotfile.source)?;
        let source = rice_root.join(relative);
        for file in list_files(&source)? {
            let bytes = fs::read(&file)?;
            let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
            for marker in EXEC_MARKERS {
                if text.contains(marker) {
                    let display = file.strip_prefix(rice_root).unwrap_or(&file).display();
                    warnings.push(format!(
                        "potential automatic execution mechanism ('{marker}') in {display}"
                    ));
                    reported += 1;
                    break;
                }
            }
            if reported >= 10 {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Checks whether the current system satisfies the manifest's compatibility
/// declarations. Returns non-fatal warnings (e.g. compositor not detectable).
pub fn check_compatibility(manifest: &Manifest) -> Result<Vec<String>> {
    let mut warnings = Vec::new();
    let (distro_id, distro_name) = distribution();
    if !manifest
        .compatibility
        .distributions
        .iter()
        .any(|value| value == &distro_id)
    {
        return Err(RiceKitError::Compatibility(format!(
            "rice is not compatible with this distribution ({distro_name}); \
             declared: {}",
            manifest.compatibility.distributions.join(", ")
        )));
    }

    match compositor() {
        Some(active) => {
            if !manifest.compatibility.compositors.contains(&active) {
                return Err(RiceKitError::Compatibility(format!(
                    "active compositor '{active}' is not supported by this rice; declared: {}",
                    manifest.compatibility.compositors.join(", ")
                )));
            }
        }
        None => warnings.push(
            "no supported compositor was detected in this session; \
             compatibility could not be confirmed"
                .to_string(),
        ),
    }
    Ok(warnings)
}

/// Checks required and optional dependencies.
///
/// Missing required dependencies are a hard error with a ready-to-copy
/// pacman command; missing optional dependencies are returned as warnings.
pub fn check_dependencies(manifest: &Manifest) -> Result<Vec<String>> {
    let missing_required = packages::missing(&manifest.dependencies.required);
    packages::missing_report(&missing_required)?;
    Ok(packages::missing(&manifest.dependencies.optional))
}

/// Public wrapper used by the remote repository registry.
pub fn validate_id_pattern(id: &str) -> bool {
    valid_id(id)
}

fn valid_id(id: &str) -> bool {
    if id.is_empty()
        || id.len() > 64
        || id.starts_with('-')
        || id.ends_with('-')
        || id.contains("--")
    {
        return false;
    }
    id.bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn semver_like(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or("");
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ids() {
        assert!(valid_id("tokyo-night"));
        assert!(valid_id("rice123"));
        assert!(!valid_id("Tokyo-Night"));
        assert!(!valid_id("-bad"));
        assert!(!valid_id("bad--id"));
        assert!(!valid_id("has space"));
    }

    #[test]
    fn validates_semver() {
        assert!(semver_like("1.0.0"));
        assert!(semver_like("1.2.3-beta.1"));
        assert!(!semver_like("v1.0"));
        assert!(!semver_like("1.0"));
    }

    #[test]
    fn rejects_unknown_components() {
        let mut manifest = crate::manifest::parser::parse_str(
            r#"
schema_version = 1
[rice]
id = "test"
name = "Test"
version = "1.0.0"
author = "Tester"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
[components]
bar = "unknown-app"
"#,
        )
        .unwrap();
        assert!(validate_manifest(&manifest, Path::new("/tmp")).is_err());
        manifest.components.bar = Some("waybar".to_string());
        // The source file does not exist, so validation still fails, but not
        // because of the component anymore.
        let error = validate_manifest(&manifest, Path::new("/tmp"))
            .unwrap_err()
            .to_string();
        assert!(!error.contains("no registered adapter"));
    }
}
