// SPDX-License-Identifier: GPL-3.0-or-later
//! Named collections of pinned local packages (ROT-004/005).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::library::Library;
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const COLLECTIONS_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CollectionEntry {
    pub id: String,
    pub version: String,
    pub content_hash: String,
    #[serde(default)]
    pub provenance: String,
    #[serde(default)]
    pub approved: bool,
    #[serde(default)]
    pub approved_at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Collections {
    pub schema_version: u32,
    #[serde(default)]
    pub collections: BTreeMap<String, Vec<CollectionEntry>>,
}

impl Collections {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("collections.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: COLLECTIONS_SCHEMA_VERSION,
                collections: BTreeMap::new(),
            });
        }
        let text = fs::read_to_string(&path)?;
        let collections: Self = toml::from_str(&text).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        Ok(collections)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("collections.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn create(&mut self, name: &str) -> Result<()> {
        if !crate::manifest::validator::validate_id_pattern(name) {
            return Err(RiceKitError::Validation(format!(
                "invalid collection name: {name}"
            )));
        }
        if self.collections.contains_key(name) {
            return Err(RiceKitError::Validation(format!(
                "collection already exists: {name}"
            )));
        }
        self.collections.insert(name.to_string(), Vec::new());
        Ok(())
    }

    pub fn delete(&mut self, name: &str) -> Result<()> {
        if self.collections.remove(name).is_none() {
            return Err(RiceKitError::Validation(format!(
                "collection not found: {name}"
            )));
        }
        Ok(())
    }

    pub fn rename(&mut self, old: &str, new: &str) -> Result<()> {
        if !crate::manifest::validator::validate_id_pattern(new) {
            return Err(RiceKitError::Validation(format!(
                "invalid collection name: {new}"
            )));
        }
        if old == new {
            return Ok(());
        }
        if self.collections.contains_key(new) {
            return Err(RiceKitError::Validation(format!(
                "collection already exists: {new}"
            )));
        }
        let entries = self
            .collections
            .remove(old)
            .ok_or_else(|| RiceKitError::Validation(format!("collection not found: {old}")))?;
        self.collections.insert(new.to_string(), entries);
        Ok(())
    }

    pub fn add(&mut self, name: &str, entry: CollectionEntry) -> Result<()> {
        let entries = self
            .collections
            .get_mut(name)
            .ok_or_else(|| RiceKitError::Validation(format!("collection not found: {name}")))?;
        if entries
            .iter()
            .any(|value| value.id == entry.id && value.version == entry.version)
        {
            return Err(RiceKitError::Validation(format!(
                "duplicate collection entry: {}@{}",
                entry.id, entry.version
            )));
        }
        entries.push(entry);
        Ok(())
    }

    pub fn remove(&mut self, name: &str, id: &str, version: &str) -> Result<()> {
        let entries = self
            .collections
            .get_mut(name)
            .ok_or_else(|| RiceKitError::Validation(format!("collection not found: {name}")))?;
        let position = entries
            .iter()
            .position(|entry| entry.id == id && entry.version == version)
            .ok_or_else(|| RiceKitError::Validation(format!("entry not found: {id}@{version}")))?;
        entries.remove(position);
        Ok(())
    }

    pub fn reorder(&mut self, name: &str, id: &str, version: &str, position: usize) -> Result<()> {
        let entries = self
            .collections
            .get_mut(name)
            .ok_or_else(|| RiceKitError::Validation(format!("collection not found: {name}")))?;
        let current = entries
            .iter()
            .position(|entry| entry.id == id && entry.version == version)
            .ok_or_else(|| RiceKitError::Validation(format!("entry not found: {id}@{version}")))?;
        let entry = entries.remove(current);
        let target = position.min(entries.len());
        entries.insert(target, entry);
        Ok(())
    }

    /// Builds a pinned entry from a package already present in the library.
    pub fn pinned_entry(
        library: &Library,
        id: &str,
        version: Option<&str>,
    ) -> Result<CollectionEntry> {
        let resolved = library.resolve(&match version {
            Some(version) => format!("{id}@{version}"),
            None => id.to_string(),
        })?;
        let record = resolved.record.ok_or_else(|| {
            RiceKitError::Validation(format!("rice is not in the local library: {id}"))
        })?;
        if resolved.root.join("ricekit-integrity.toml").exists() {
            // Integrity is checked by the resolver; content hash comes from
            // the library record and is pinned here.
        }
        Ok(CollectionEntry {
            id: record.id.clone(),
            version: record.version.clone(),
            content_hash: record.content_hash.clone(),
            provenance: crate::remote::provenance::ProvenanceStore::load(library.paths())?
                .get(&record.id, &record.version)
                .map(|origin| origin.repository.clone())
                .unwrap_or_else(|| "local".to_string()),
            approved: false,
            approved_at: None,
        })
    }

    pub fn references(id: &str, version: &str) -> Vec<String> {
        // Implemented by callers through `collections` map; kept as a static
        // helper for incremental scans.
        let _ = (id, version);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_add_reorder_and_delete() {
        let mut collections = Collections {
            schema_version: COLLECTIONS_SCHEMA_VERSION,
            collections: BTreeMap::new(),
        };
        collections.create("daily").unwrap();
        for id in ["b", "a", "c"] {
            collections
                .add(
                    "daily",
                    CollectionEntry {
                        id: id.into(),
                        version: "1.0.0".into(),
                        content_hash: "sha256:x".into(),
                        provenance: "local".into(),
                        approved: false,
                        approved_at: None,
                    },
                )
                .unwrap();
        }
        assert!(collections
            .add(
                "daily",
                CollectionEntry {
                    id: "a".into(),
                    version: "1.0.0".into(),
                    content_hash: "sha256:x".into(),
                    provenance: "local".into(),
                    approved: false,
                    approved_at: None,
                }
            )
            .is_err());
        collections.reorder("daily", "c", "1.0.0", 0).unwrap();
        assert_eq!(collections.collections["daily"][0].id, "c");
        collections.rename("daily", "weekly").unwrap();
        assert!(collections.collections.contains_key("weekly"));
        assert!(!collections.collections.contains_key("daily"));
        assert!(collections.delete("daily").is_err());
        collections.delete("weekly").unwrap();
        assert!(collections.collections.is_empty());
    }
}
