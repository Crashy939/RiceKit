// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent inventory of managed files (FIX-004).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};
use crate::system::metadata::{hash_file, FileMetadata};
use crate::system::test_hooks;

/// Schema version of `inventory.toml`.
pub const INVENTORY_SCHEMA_VERSION: u32 = 1;

/// How a managed file should be treated when it leaves the active rice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestorePolicy {
    /// Restore the user's pre-existing content and metadata.
    RestoreOriginal,
    /// Delete the file because RiceKit created it.
    RemoveIfCreated,
}

/// One managed destination.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedEntry {
    pub target: String,
    pub rice_owner: String,
    pub transaction_id: String,
    pub preexisting: bool,
    pub metadata: FileMetadata,
    pub restore_policy: RestorePolicy,
    #[serde(default)]
    pub backup_id: Option<String>,
    /// Hash of the content RiceKit wrote; used to detect manual edits.
    #[serde(default)]
    pub applied_hash: Option<String>,
    #[serde(default)]
    pub manually_modified: bool,
}

/// Inventory stored at `$XDG_STATE_HOME/ricekit/inventory.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: Vec<ManagedEntry>,
}

impl Inventory {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("inventory.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: INVENTORY_SCHEMA_VERSION,
                entries: Vec::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let inventory: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        if inventory.schema_version > INVENTORY_SCHEMA_VERSION {
            return Err(RiceKitError::State(format!(
                "unsupported inventory schema_version {}",
                inventory.schema_version
            )));
        }
        Ok(inventory)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        test_hooks::wait_at("during_inventory_write");
        let path = paths.state_dir().join("inventory.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn by_target(&self) -> BTreeMap<String, &ManagedEntry> {
        self.entries
            .iter()
            .map(|entry| (entry.target.clone(), entry))
            .collect()
    }

    /// Records or replaces an entry, keeping target order deterministic.
    pub fn upsert(&mut self, entry: ManagedEntry) {
        if let Some(existing) = self.entries.iter_mut().find(|e| e.target == entry.target) {
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
        self.entries
            .sort_by(|left, right| left.target.cmp(&right.target));
    }

    pub fn remove(&mut self, target: &str) {
        self.entries.retain(|entry| entry.target != target);
    }

    /// Compares recorded hashes with the real files and flags manual edits.
    /// Missing files are also reported as conflicts.
    pub fn detect_manual_changes(&mut self, paths: &RicekitPaths) -> Vec<String> {
        let mut conflicts = Vec::new();
        for entry in &mut self.entries {
            entry.manually_modified = false;
            let path = paths.config_home.join(&entry.target);
            if !path.is_file() {
                conflicts.push(format!("managed file is missing: {}", entry.target));
                continue;
            }
            if let Ok(current) = hash_file(&path) {
                if entry.applied_hash.as_deref() != Some(current.as_str()) {
                    entry.manually_modified = true;
                    conflicts.push(format!(
                        "managed file was modified manually: {}",
                        entry.target
                    ));
                }
            }
        }
        conflicts
    }

    /// Returns entries owned by a rice other than `active_id`.
    pub fn entries_not_owned_by(&self, active_id: &str) -> Vec<&ManagedEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.rice_owner != active_id)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn paths_for(root: &Path) -> RicekitPaths {
        let paths = RicekitPaths::new(
            root.join("config"),
            root.join("data"),
            root.join("state"),
            root.join("cache"),
        );
        paths.ensure_all().unwrap();
        paths
    }

    #[test]
    fn inventory_roundtrip() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let file = paths.config_home.join("kitty/kitty.conf");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"font_size 12").unwrap();
        let metadata = FileMetadata::capture(&file, false).unwrap();
        let mut inventory = Inventory::load(&paths).unwrap();
        inventory.upsert(ManagedEntry {
            target: "kitty/kitty.conf".into(),
            rice_owner: "rice-a".into(),
            transaction_id: "tx-1".into(),
            preexisting: false,
            metadata,
            restore_policy: RestorePolicy::RemoveIfCreated,
            backup_id: None,
            applied_hash: Some(crate::system::metadata::hash_bytes(b"font_size 12")),
            manually_modified: false,
        });
        inventory.save(&paths).unwrap();
        let mut loaded = Inventory::load(&paths).unwrap();
        assert_eq!(loaded.entries.len(), 1);
        assert!(loaded.detect_manual_changes(&paths).is_empty());
    }

    #[test]
    fn manual_edits_are_detected() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let file = paths.config_home.join("kitty/kitty.conf");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"original").unwrap();
        let metadata = FileMetadata::capture(&file, true).unwrap();
        let mut inventory = Inventory::load(&paths).unwrap();
        inventory.upsert(ManagedEntry {
            target: "kitty/kitty.conf".into(),
            rice_owner: "rice-a".into(),
            transaction_id: "tx-1".into(),
            preexisting: true,
            metadata,
            restore_policy: RestorePolicy::RestoreOriginal,
            backup_id: Some("b1".into()),
            applied_hash: Some(crate::system::metadata::hash_bytes(b"original")),
            manually_modified: false,
        });
        fs::write(&file, b"manual edit").unwrap();
        assert_eq!(inventory.detect_manual_changes(&paths).len(), 1);
        assert!(inventory.entries[0].manually_modified);
    }
}
