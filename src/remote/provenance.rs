// SPDX-License-Identifier: GPL-3.0-or-later
//! Provenance records for packages imported from remote repositories.

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const PROVENANCE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub repository: String,
    pub repository_url: String,
    pub id: String,
    pub version: String,
    pub archive_hash: String,
    pub package_hash: String,
    pub key_id: Option<String>,
    pub signature_status: String,
    pub downloaded_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceStore {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: BTreeMap<String, Provenance>,
}

impl ProvenanceStore {
    fn path(paths: &RicekitPaths) -> std::path::PathBuf {
        paths.state_dir().join("provenance.toml")
    }

    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = Self::path(paths);
        if !path.exists() {
            return Ok(Self {
                schema_version: PROVENANCE_SCHEMA_VERSION,
                entries: BTreeMap::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let store: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        Ok(store)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        atomic_write_durable(
            &Self::path(paths),
            &toml::to_string_pretty(self)?.into_bytes(),
        )
    }

    pub fn key(id: &str, version: &str) -> String {
        format!("{id}@{version}")
    }

    pub fn get(&self, id: &str, version: &str) -> Option<&Provenance> {
        self.entries.get(&Self::key(id, version))
    }

    pub fn upsert(&mut self, record: Provenance) {
        self.entries
            .insert(Self::key(&record.id, &record.version), record);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_stable() {
        assert_eq!(
            ProvenanceStore::key("tokyo-night", "1.0.0"),
            "tokyo-night@1.0.0"
        );
    }
}
