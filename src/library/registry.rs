// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent local library registry (LIB-003).

use std::collections::BTreeSet;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

/// Schema version of `library.toml`.
pub const REGISTRY_SCHEMA_VERSION: u32 = 1;

/// One imported package in the local library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryRecord {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub license: String,
    pub imported_at: String,
    #[serde(default = "default_source_type")]
    pub source_type: String,
    pub relative_path: String,
    pub content_hash: String,
    #[serde(default = "default_integrity")]
    pub integrity: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub components: usize,
    #[serde(default)]
    pub file_count: usize,
    #[serde(default)]
    pub size_bytes: u64,
}

fn default_source_type() -> String {
    "local".to_string()
}

fn default_integrity() -> String {
    "verified".to_string()
}

/// Content of `$XDG_STATE_HOME/ricekit/library.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    pub schema_version: u32,
    #[serde(default)]
    pub rices: Vec<LibraryRecord>,
}

impl Registry {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("library.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: REGISTRY_SCHEMA_VERSION,
                rices: Vec::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let registry: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        if registry.schema_version > REGISTRY_SCHEMA_VERSION {
            return Err(RiceKitError::State(format!(
                "unsupported library schema_version {}",
                registry.schema_version
            )));
        }
        Ok(registry)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("library.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    /// Returns the record for an exact id and version.
    pub fn find(&self, id: &str, version: &str) -> Option<&LibraryRecord> {
        self.rices
            .iter()
            .find(|record| record.id == id && record.version == version)
    }

    pub fn find_mut(&mut self, id: &str, version: &str) -> Option<&mut LibraryRecord> {
        self.rices
            .iter_mut()
            .find(|record| record.id == id && record.version == version)
    }

    pub fn versions_of(&self, id: &str) -> Vec<&LibraryRecord> {
        let mut records: Vec<_> = self.rices.iter().filter(|record| record.id == id).collect();
        records.sort_by(|left, right| {
            crate::library::versions::Version::parse(&left.version)
                .cmp(&crate::library::versions::Version::parse(&right.version))
        });
        records
    }

    pub fn ids(&self) -> BTreeSet<String> {
        self.rices.iter().map(|record| record.id.clone()).collect()
    }

    pub fn upsert(&mut self, record: LibraryRecord) {
        if let Some(existing) = self.find_mut(&record.id, &record.version) {
            *existing = record;
        } else {
            self.rices.push(record);
        }
        self.sort();
    }

    pub fn remove(&mut self, id: &str, version: &str) -> Option<LibraryRecord> {
        let position = self
            .rices
            .iter()
            .position(|record| record.id == id && record.version == version)?;
        Some(self.rices.remove(position))
    }

    pub fn sort(&mut self) {
        self.rices.sort_by(|left, right| {
            left.id.cmp(&right.id).then_with(|| {
                crate::library::versions::Version::parse(&left.version)
                    .cmp(&crate::library::versions::Version::parse(&right.version))
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, version: &str) -> LibraryRecord {
        LibraryRecord {
            id: id.into(),
            name: id.into(),
            version: version.into(),
            author: "QA".into(),
            description: String::new(),
            license: String::new(),
            imported_at: "2026-11-28T12:00:00Z".into(),
            source_type: "local".into(),
            relative_path: format!("rices/{id}/{version}"),
            content_hash: "sha256:abc".into(),
            integrity: "verified".into(),
            favorite: false,
            tags: Vec::new(),
            components: 0,
            file_count: 1,
            size_bytes: 10,
        }
    }

    #[test]
    fn registry_roundtrip() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let mut registry = Registry {
            schema_version: REGISTRY_SCHEMA_VERSION,
            rices: Vec::new(),
        };
        registry.upsert(record("tokyo-night", "1.0.0"));
        registry.upsert(record("tokyo-night", "1.10.0"));
        registry.upsert(record("tokyo-night", "2.0.0-beta.1"));
        registry.save(&paths).unwrap();
        let loaded = Registry::load(&paths).unwrap();
        assert_eq!(loaded.rices.len(), 3);
        assert_eq!(
            loaded.versions_of("tokyo-night").last().unwrap().version,
            "2.0.0-beta.1"
        );
    }
}
