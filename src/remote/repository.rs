// SPDX-License-Identifier: GPL-3.0-or-later
//! Local repository registry (REMOTE-004/005).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

pub const REPOSITORIES_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RepositoryRecord {
    pub id: String,
    pub name: String,
    pub url: String,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default = "default_signature_required")]
    pub signature_required: bool,
    #[serde(default)]
    pub trusted_key: Option<String>,
    #[serde(default)]
    pub last_sync: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
}

fn default_enabled() -> bool {
    true
}
fn default_priority() -> i32 {
    100
}
fn default_signature_required() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Repositories {
    pub schema_version: u32,
    #[serde(default)]
    pub repositories: Vec<RepositoryRecord>,
}

impl Repositories {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.config_dir().join("repositories.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: REPOSITORIES_SCHEMA_VERSION,
                repositories: Vec::new(),
            });
        }
        let contents = fs::read_to_string(&path)?;
        let registry: Self = toml::from_str(&contents).map_err(|error| {
            RiceKitError::State(format!("cannot read {}: {error}", path.display()))
        })?;
        if registry.schema_version > REPOSITORIES_SCHEMA_VERSION {
            return Err(RiceKitError::State(format!(
                "unsupported repositories schema_version {}",
                registry.schema_version
            )));
        }
        Ok(registry)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.config_dir().join("repositories.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    pub fn find(&self, id: &str) -> Option<&RepositoryRecord> {
        self.repositories.iter().find(|repo| repo.id == id)
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut RepositoryRecord> {
        self.repositories.iter_mut().find(|repo| repo.id == id)
    }

    pub fn add(&mut self, record: RepositoryRecord) -> Result<()> {
        if !crate::manifest::validator::validate_id_pattern(&record.id) {
            return Err(RiceKitError::Validation(format!(
                "invalid repository id: {}",
                record.id
            )));
        }
        if self.find(&record.id).is_some() {
            return Err(RiceKitError::Validation(format!(
                "repository already exists: {}",
                record.id
            )));
        }
        crate::remote::transport::validate_catalog_url(&record.url)?;
        self.repositories.push(record);
        self.repositories
            .sort_by(|left, right| left.id.cmp(&right.id));
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Option<RepositoryRecord> {
        let position = self.repositories.iter().position(|repo| repo.id == id)?;
        Some(self.repositories.remove(position))
    }
}

/// Validates a simple local id using the same policy as rice ids.
pub fn valid_id(id: &str) -> bool {
    crate::manifest::validator::validate_id_pattern(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_and_invalid_ids() {
        let mut repos = Repositories {
            schema_version: 1,
            repositories: Vec::new(),
        };
        let make = |id: &str| RepositoryRecord {
            id: id.into(),
            name: id.into(),
            url: "https://example.org/index.toml".into(),
            enabled: true,
            priority: 100,
            signature_required: true,
            trusted_key: None,
            last_sync: None,
            last_error: None,
        };
        assert!(repos.add(make("Bad Id")).is_err());
        assert!(repos.add(make("community")).is_ok());
        assert!(repos.add(make("community")).is_err());
        assert!(repos.remove("community").is_some());
    }
}
