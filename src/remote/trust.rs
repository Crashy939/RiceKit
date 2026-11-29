// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit trust store (REMOTE-009/010).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};

use super::signature;

pub const TRUST_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedKey {
    pub id: String,
    pub algorithm: String,
    pub fingerprint: String,
    pub material: String,
    pub added_at: String,
    #[serde(default)]
    pub repositories: Vec<String>,
    #[serde(default = "default_status")]
    pub status: String,
}

fn default_status() -> String {
    "trusted".to_string()
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustStore {
    pub schema_version: u32,
    #[serde(default)]
    pub keys: Vec<TrustedKey>,
}

impl TrustStore {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.config_dir().join("trusted-keys/keys.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: TRUST_SCHEMA_VERSION,
                keys: Vec::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let store: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        if store.schema_version > TRUST_SCHEMA_VERSION {
            return Err(RiceKitError::State(
                "unsupported trust schema_version".into(),
            ));
        }
        Ok(store)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let dir = paths.config_dir().join("trusted-keys");
        fs::create_dir_all(&dir)?;
        atomic_write_durable(
            &dir.join("keys.toml"),
            &toml::to_string_pretty(self)?.into_bytes(),
        )
    }

    pub fn add(&mut self, material: &str, repository: &str) -> Result<TrustedKey> {
        let fingerprint = signature::fingerprint(material)?;
        let id = signature::key_id(material)?;
        if let Some(existing) = self.keys.iter_mut().find(|key| key.id == id) {
            if !existing
                .repositories
                .iter()
                .any(|value| value == repository)
            {
                existing.repositories.push(repository.to_string());
                existing.repositories.sort();
            }
            existing.status = "trusted".to_string();
            return Ok(existing.clone());
        }
        let key = TrustedKey {
            id: id.clone(),
            algorithm: "ed25519".to_string(),
            fingerprint,
            material: material.trim().to_string(),
            added_at: now_rfc3339(),
            repositories: vec![repository.to_string()],
            status: "trusted".to_string(),
        };
        self.keys.push(key.clone());
        self.keys.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(key)
    }

    pub fn find(&self, id: &str) -> Option<&TrustedKey> {
        self.keys
            .iter()
            .find(|key| key.id == id || key.fingerprint.starts_with(id))
    }

    pub fn authorized_key(&self, repository: &str, key_ref: Option<&str>) -> Option<&TrustedKey> {
        self.keys.iter().find(|key| {
            key.status == "trusted"
                && key.repositories.iter().any(|value| value == repository)
                && key_ref
                    .map(|value| value == key.id || value == key.fingerprint)
                    .unwrap_or(true)
        })
    }

    pub fn remove(&mut self, id: &str) -> Option<TrustedKey> {
        let position = self.keys.iter().position(|key| key.id == id)?;
        Some(self.keys.remove(position))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    #[test]
    fn trust_is_repository_scoped() {
        let signing = SigningKey::from_bytes(&[3u8; 32]);
        let material = signature::hex(signing.verifying_key().as_bytes());
        let mut store = TrustStore {
            schema_version: TRUST_SCHEMA_VERSION,
            keys: Vec::new(),
        };
        let key = store.add(&material, "community").unwrap();
        assert!(store.authorized_key("community", Some(&key.id)).is_some());
        assert!(store.authorized_key("personal", Some(&key.id)).is_none());
        store.remove(&key.id);
        assert!(store.authorized_key("community", Some(&key.id)).is_none());
    }
}
