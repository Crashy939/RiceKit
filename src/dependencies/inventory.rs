// SPDX-License-Identifier: GPL-3.0-or-later
//! Initative package-usage inventory (DEP-019/020).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const DEPENDENCIES_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageUsage {
    #[serde(default)]
    pub requested_by: Vec<String>,
    #[serde(default)]
    pub installed_via_ricekit: bool,
    #[serde(default)]
    pub first_observed_installed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyInventory {
    pub schema_version: u32,
    #[serde(default)]
    pub packages: BTreeMap<String, PackageUsage>,
}

impl DependencyInventory {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("dependencies.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: DEPENDENCIES_SCHEMA_VERSION,
                packages: BTreeMap::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let inventory: Self = toml::from_str(&contents).map_err(|error| {
            crate::error::RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        Ok(inventory)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("dependencies.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn record(
        &mut self,
        rice: &str,
        names: &[String],
        installed_via_ricekit: bool,
        preexisting: &[String],
    ) {
        for name in names {
            let entry = self
                .packages
                .entry(name.clone())
                .or_insert_with(|| PackageUsage {
                    requested_by: Vec::new(),
                    installed_via_ricekit: false,
                    first_observed_installed: false,
                });
            if !entry.requested_by.iter().any(|value| value == rice) {
                entry.requested_by.push(rice.to_string());
                entry.requested_by.sort();
            }
            if installed_via_ricekit {
                entry.installed_via_ricekit = true;
            }
            if preexisting.contains(name) {
                entry.first_observed_installed = true;
            }
        }
    }

    /// Packages installed via RiceKit but no longer referenced by any rice.
    pub fn unused(&self) -> Vec<String> {
        self.packages
            .iter()
            .filter(|(_, usage)| usage.installed_via_ricekit && usage.requested_by.is_empty())
            .map(|(name, _)| name.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_usage_and_unused_packages() {
        let mut inventory = DependencyInventory {
            schema_version: DEPENDENCIES_SCHEMA_VERSION,
            packages: BTreeMap::new(),
        };
        inventory.record("rice-a", &["cava".into()], true, &[]);
        assert!(inventory.unused().is_empty());
        inventory
            .packages
            .get_mut("cava")
            .unwrap()
            .requested_by
            .clear();
        assert_eq!(inventory.unused(), vec!["cava"]);
    }
}
