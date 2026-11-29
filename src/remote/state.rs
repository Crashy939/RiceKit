// SPDX-License-Identifier: GPL-3.0-or-later
//! Persisted remote synchronization state (REMOTE-012/014).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const REMOTE_STATE_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryState {
    #[serde(default)]
    pub last_sequence: u64,
    #[serde(default)]
    pub catalog_hash: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default)]
    pub key_id: Option<String>,
    #[serde(default)]
    pub fetched_at: Option<String>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub trust_status: String,
    #[serde(default)]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteState {
    pub schema_version: u32,
    #[serde(default)]
    pub repositories: BTreeMap<String, RepositoryState>,
}

impl RemoteState {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("remote-state.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: REMOTE_STATE_SCHEMA_VERSION,
                repositories: BTreeMap::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let state: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        if state.schema_version > REMOTE_STATE_SCHEMA_VERSION {
            return Err(RiceKitError::State(
                "unsupported remote state schema_version".into(),
            ));
        }
        Ok(state)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("remote-state.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn entry(&self, id: &str) -> RepositoryState {
        self.repositories.get(id).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_preserves_sequence() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let mut state = RemoteState {
            schema_version: REMOTE_STATE_SCHEMA_VERSION,
            repositories: BTreeMap::new(),
        };
        state.repositories.insert(
            "community".into(),
            RepositoryState {
                last_sequence: 7,
                catalog_hash: Some("sha256:abc".into()),
                trust_status: "VERIFIED".into(),
                ..Default::default()
            },
        );
        state.save(&paths).unwrap();
        let loaded = RemoteState::load(&paths).unwrap();
        assert_eq!(loaded.entry("community").last_sequence, 7);
    }
}
