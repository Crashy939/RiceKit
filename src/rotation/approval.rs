// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit unattended-rotation approvals (ROT-006).

use std::collections::BTreeMap;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub version: String,
    pub content_hash: String,
    pub source: String,
    pub approved_at: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approvals {
    pub schema_version: u32,
    #[serde(default)]
    pub entries: BTreeMap<String, Approval>,
}

impl Approvals {
    fn path(paths: &RicekitPaths) -> std::path::PathBuf {
        paths.state_dir().join("rotation-approvals.toml")
    }

    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = Self::path(paths);
        if !path.exists() {
            return Ok(Self {
                schema_version: 1,
                entries: BTreeMap::new(),
            });
        }
        let text = fs::read_to_string(&path)?;
        Ok(toml::from_str(&text)?)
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

    pub fn approve(&mut self, approval: Approval) -> Result<()> {
        self.entries
            .insert(Self::key(&approval.id, &approval.version), approval);
        Ok(())
    }

    pub fn revoke(&mut self, id: &str, version: &str) -> Result<()> {
        if self.entries.remove(&Self::key(id, version)).is_none() {
            return Err(crate::error::RiceKitError::Validation(format!(
                "approval not found: {id}@{version}"
            )));
        }
        Ok(())
    }

    pub fn is_approved(&self, id: &str, version: &str, content_hash: &str) -> bool {
        self.entries
            .get(&Self::key(id, version))
            .map(|approval| approval.content_hash == content_hash)
            .unwrap_or(false)
    }

    pub fn new_approval(id: &str, version: &str, content_hash: &str, source: &str) -> Approval {
        Approval::new_approval(id, version, content_hash, source)
    }
}

impl Approval {
    pub fn new_approval(id: &str, version: &str, content_hash: &str, source: &str) -> Self {
        Self {
            id: id.to_string(),
            version: version.to_string(),
            content_hash: content_hash.to_string(),
            source: source.to_string(),
            approved_at: now_rfc3339(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_requires_exact_hash() {
        let mut approvals = Approvals::default();
        approvals
            .approve(Approval::new_approval("rice", "1.0.0", "sha256:a", "local"))
            .unwrap();
        assert!(approvals.is_approved("rice", "1.0.0", "sha256:a"));
        assert!(!approvals.is_approved("rice", "1.0.0", "sha256:b"));
        approvals.revoke("rice", "1.0.0").unwrap();
        assert!(!approvals.is_approved("rice", "1.0.0", "sha256:a"));
    }
}
