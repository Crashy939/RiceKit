// SPDX-License-Identifier: GPL-3.0-or-later
//! Declarative schema for `rice.toml`.
//!
//! The schema is intentionally small and permissive: unknown component keys
//! are captured in [`Components::extra`] so new applications can be described
//! without changing the file format. Support is still gated by the validator
//! and the adapter registry, so an unknown key never reaches the filesystem.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Version of the manifest format understood by RiceKit 0.1.0.
pub const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// Root of a `rice.toml` file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub schema_version: u32,
    pub rice: RiceMetadata,
    pub compatibility: Compatibility,
    #[serde(default)]
    pub dependencies: Dependencies,
    #[serde(default)]
    pub components: Components,
    #[serde(default)]
    pub dotfiles: Vec<Dotfile>,
    #[serde(default)]
    pub assets: Assets,
}

/// Identification metadata of a rice.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiceMetadata {
    /// Stable identifier: lowercase ASCII letters, digits and hyphens.
    pub id: String,
    /// Human readable name.
    pub name: String,
    /// Version of the rice (semver recommended).
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub license: String,
    /// Optional local categories (LIB-016). Unknown to v0.1 manifests.
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Systems the rice declares support for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Compatibility {
    #[serde(default)]
    pub distributions: Vec<String>,
    #[serde(default)]
    pub compositors: Vec<String>,
    /// Optional, explicit Hyprland capability declaration. Legacy manifests
    /// omit it and are handled conservatively by the runtime compatibility
    /// check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hyprland: Option<HyprlandCompatibility>,
}

/// Explicit Hyprland configuration metadata (FIX-003).
///
/// Publisher declarations are never sufficient runtime evidence: the engine
/// still compares them with the actual package contents and with the active
/// compositor before any file is modified.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HyprlandCompatibility {
    /// `lua` or `hyprlang`. Must match the files shipped by the package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_format: Option<String>,
    /// Minimum Hyprland version required by this package.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minimum_version: Option<String>,
    /// Deterministic runtime values that can be verified after activation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<HyprlandRuntimeExpectation>,
}

/// Runtime values asserted by a package after compositor activation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HyprlandRuntimeExpectation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaps_in: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gaps_out: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_size: Option<i64>,
}

/// Runtime dependencies. Installation is always performed manually.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependencies {
    #[serde(default)]
    pub required: Vec<String>,
    #[serde(default)]
    pub optional: Vec<String>,
}

/// Applications configured by the rice.
///
/// The five well-known slots are typed for readability; `extra` keeps the
/// format open for future applications.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Components {
    #[serde(default)]
    pub compositor: Option<String>,
    #[serde(default)]
    pub bar: Option<String>,
    #[serde(default)]
    pub launcher: Option<String>,
    #[serde(default)]
    pub terminal: Option<String>,
    #[serde(default)]
    pub wallpaper: Option<String>,
    #[serde(default, flatten)]
    pub extra: BTreeMap<String, String>,
}

impl Components {
    /// Returns every configured application name in a deterministic order.
    pub fn applications(&self) -> Vec<String> {
        let mut names = Vec::new();
        for name in [
            &self.compositor,
            &self.bar,
            &self.launcher,
            &self.terminal,
            &self.wallpaper,
        ]
        .into_iter()
        .flatten()
        {
            names.push(name.clone());
        }
        names.extend(self.extra.values().cloned());
        names
    }

    /// Returns `(slot, application)` pairs in a deterministic order.
    pub fn entries(&self) -> Vec<(String, String)> {
        let mut entries = Vec::new();
        for (slot, value) in [
            ("compositor", &self.compositor),
            ("bar", &self.bar),
            ("launcher", &self.launcher),
            ("terminal", &self.terminal),
            ("wallpaper", &self.wallpaper),
        ] {
            if let Some(name) = value {
                entries.push((slot.to_string(), name.clone()));
            }
        }
        entries.extend(
            self.extra
                .iter()
                .map(|(slot, name)| (slot.clone(), name.clone())),
        );
        entries
    }
}

/// A directory or file copied from the rice into the user's config tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dotfile {
    /// Path relative to the rice root.
    pub source: String,
    /// Path relative to `$XDG_CONFIG_HOME`.
    pub target: String,
}

/// Optional media referenced by the rice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Assets {
    #[serde(default)]
    pub preview: Option<String>,
    #[serde(default)]
    pub wallpaper: Option<String>,
}

impl Manifest {
    /// Returns all declared application names, with duplicates removed.
    pub fn component_names(&self) -> Vec<String> {
        let mut seen = BTreeMap::new();
        for name in self.components.applications() {
            seen.insert(name, ());
        }
        seen.into_keys().collect()
    }
}
