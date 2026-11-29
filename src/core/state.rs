// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent confirmed state and safe schema migration (FIX-002, FIX-004).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};
use crate::system::metadata::sync_directory;
use crate::system::test_hooks;

use super::transaction::StateSnapshot;
use super::STATE_SCHEMA_VERSION;

/// Content of `$XDG_STATE_HOME/ricekit/state.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppState {
    pub schema_version: u32,
    #[serde(default)]
    pub active: Option<ActiveRice>,
    #[serde(default)]
    pub backup: Option<BackupRef>,
    /// Components managed (and, in v0.1, declared) by the active rice.
    #[serde(default)]
    pub components: BTreeMap<String, String>,
    /// Components declared by the active rice manifest.
    #[serde(default)]
    pub declared_components: BTreeMap<String, String>,
    /// Operational status known for each component.
    #[serde(default)]
    pub component_activation: BTreeMap<String, String>,
    /// Relative paths of every file managed by the last successful apply.
    #[serde(default)]
    pub managed: Vec<String>,
    #[serde(default)]
    pub last_transaction: Option<String>,
    #[serde(default)]
    pub pending_transactions: Vec<String>,
    #[serde(default)]
    pub recovery: Option<String>,
}

/// The rice currently applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveRice {
    pub rice_id: String,
    pub version: String,
    pub applied_at: String,
    #[serde(default)]
    pub name: String,
}

/// Reference to the most recent backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRef {
    pub last_backup: String,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            schema_version: STATE_SCHEMA_VERSION,
            active: None,
            backup: None,
            components: BTreeMap::new(),
            declared_components: BTreeMap::new(),
            component_activation: BTreeMap::new(),
            managed: Vec::new(),
            last_transaction: None,
            pending_transactions: Vec::new(),
            recovery: None,
        }
    }
}

impl AppState {
    /// Returns the state that should be written after a successful apply.
    pub fn after_apply(
        rice_id: &str,
        name: &str,
        version: &str,
        backup_id: &str,
        components: &[(String, String)],
        managed: Vec<String>,
    ) -> Self {
        let components: BTreeMap<_, _> = components.iter().cloned().collect();
        let activation = components
            .keys()
            .map(|name| (name.clone(), "unknown".to_string()))
            .collect();
        Self {
            schema_version: STATE_SCHEMA_VERSION,
            active: Some(ActiveRice {
                rice_id: rice_id.to_string(),
                version: version.to_string(),
                applied_at: now_rfc3339(),
                name: name.to_string(),
            }),
            backup: Some(BackupRef {
                last_backup: backup_id.to_string(),
            }),
            declared_components: components.clone(),
            component_activation: activation,
            components,
            managed,
            last_transaction: None,
            pending_transactions: Vec::new(),
            recovery: None,
        }
    }

    /// Returns a clean state after a rollback.
    pub fn after_rollback(previous: &AppState) -> Self {
        let mut state = previous.clone();
        state.active = None;
        state.backup = None;
        state.components.clear();
        state.declared_components.clear();
        state.component_activation.clear();
        state.managed.clear();
        state
    }

    pub fn snapshot(&self) -> StateSnapshot {
        StateSnapshot {
            active_rice: self.active.as_ref().map(|rice| rice.rice_id.clone()),
            active_version: self.active.as_ref().map(|rice| rice.version.clone()),
            components: self.components.clone(),
            managed: self.managed.clone(),
            last_backup: self
                .backup
                .as_ref()
                .map(|backup| backup.last_backup.clone()),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &StateSnapshot) {
        self.active = snapshot.active_rice.as_ref().map(|id| ActiveRice {
            rice_id: id.clone(),
            version: snapshot.active_version.clone().unwrap_or_default(),
            applied_at: now_rfc3339(),
            name: String::new(),
        });
        self.backup = snapshot.last_backup.as_ref().map(|id| BackupRef {
            last_backup: id.clone(),
        });
        self.components = snapshot.components.clone();
        self.declared_components = snapshot.components.clone();
        self.component_activation = snapshot
            .components
            .keys()
            .map(|name| (name.clone(), "unknown".to_string()))
            .collect();
        self.managed = snapshot.managed.clone();
        self.pending_transactions.clear();
        self.recovery = None;
    }
}

/// Loads the state file, returning a default state when it does not exist.
///
/// v0.1 state files are read with defaults for the new fields. The migration
/// is persisted only by [`ensure_migrated`], which must run under the lock.
pub fn load(paths: &RicekitPaths) -> Result<AppState> {
    let path = paths.state_file();
    if !path.exists() {
        return Ok(AppState::default());
    }
    let contents = fs::read_to_string(&path)?;
    let mut state: AppState = toml::from_str(&contents)
        .map_err(|error| RiceKitError::state(format!("cannot read {}: {error}", path.display())))?;
    if state.schema_version > STATE_SCHEMA_VERSION {
        return Err(RiceKitError::state(format!(
            "unsupported state schema_version {}",
            state.schema_version
        )));
    }
    if state.schema_version == 1 {
        // v0.1 only had `components`; treat them as both managed and declared.
        state.schema_version = STATE_SCHEMA_VERSION;
        state.declared_components = state.components.clone();
        state.component_activation = state
            .components
            .keys()
            .map(|name| (name.clone(), "unknown".to_string()))
            .collect();
    }
    Ok(state)
}

/// Persists a v2 state file, keeping a copy of any v1 file that is being
/// migrated. Must be called while holding the exclusive state lock.
pub fn ensure_migrated(paths: &RicekitPaths) -> Result<()> {
    let path = paths.state_file();
    if !path.exists() {
        return Ok(());
    }
    let contents = fs::read_to_string(&path)?;
    if !contents.contains("schema_version = 1") {
        return Ok(());
    }
    let backup_name = format!(
        "state-v1-{}.toml",
        crate::system::filesystem::timestamp_id()
    );
    let backup_path = paths.state_dir().join(backup_name);
    atomic_write_durable(&backup_path, contents.as_bytes())?;
    sync_directory(&paths.state_dir())?;
    tracing::info!(path = %backup_path.display(), "preserved v0.1 state before migration");
    save(paths, &load(paths)?)?;
    Ok(())
}

/// Saves the state file atomically and durably.
pub fn save(paths: &RicekitPaths, state: &AppState) -> Result<()> {
    test_hooks::wait_at("during_state_write");
    let contents = toml::to_string_pretty(state)?;
    atomic_write_durable(&paths.state_file(), contents.as_bytes())?;
    sync_directory(&paths.state_dir())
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
    fn default_state_is_empty() {
        let state = AppState::default();
        assert!(state.active.is_none());
        assert!(state.backup.is_none());
        assert!(state.components.is_empty());
    }

    #[test]
    fn save_and_load_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths_for(dir.path());
        let state = AppState::after_apply(
            "tokyo-night",
            "Tokyo Night",
            "1.0.0",
            "20261128-120000",
            &[("bar".into(), "waybar".into())],
            vec!["hypr/hyprland.conf".into()],
        );
        save(&paths, &state).unwrap();
        assert_eq!(load(&paths).unwrap(), state);
    }

    #[test]
    fn v0_state_is_migrated_and_original_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let paths = paths_for(dir.path());
        let legacy = "schema_version = 1\nmanaged = [\"hypr/hyprland.conf\"]\n\n[active]\nrice_id = \"old\"\nversion = \"1.0.0\"\napplied_at = \"2026-11-28T12:00:00Z\"\n\n[components]\nbar = \"waybar\"\n";
        fs::write(paths.state_file(), legacy).unwrap();
        let migrated = load(&paths).unwrap();
        assert_eq!(migrated.schema_version, STATE_SCHEMA_VERSION);
        assert_eq!(migrated.declared_components.get("bar").unwrap(), "waybar");
        ensure_migrated(&paths).unwrap();
        let copies: Vec<_> = fs::read_dir(paths.state_dir())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_name().to_string_lossy().starts_with("state-v1-"))
            .collect();
        assert_eq!(copies.len(), 1);
    }
}
