// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent rotation transactions linked to core transactions (ROT-022).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::core::transaction::unique_id;
use crate::error::Result;
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RotationPhase {
    #[default]
    Preparing,
    Selecting,
    Applying,
    Committing,
    Committed,
    Failed,
    RecoveryRequired,
}

impl RotationPhase {
    pub fn is_pending(&self) -> bool {
        matches!(
            self,
            Self::Preparing | Self::Selecting | Self::Applying | Self::Committing
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationTransaction {
    pub schema_version: u32,
    pub id: String,
    pub trigger: String,
    pub collection: String,
    pub strategy: String,
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub core_transaction: Option<String>,
    #[serde(default)]
    pub phase: RotationPhase,
    pub started_at: String,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub errors: Vec<String>,
}

impl RotationTransaction {
    pub fn begin(
        paths: &RicekitPaths,
        trigger: &str,
        collection: &str,
        strategy: &str,
    ) -> Result<Self> {
        let transaction = Self {
            schema_version: 1,
            id: format!("rot-{}", unique_id()),
            trigger: trigger.to_string(),
            collection: collection.to_string(),
            strategy: strategy.to_string(),
            selected: None,
            core_transaction: None,
            phase: RotationPhase::Preparing,
            started_at: now_rfc3339(),
            finished_at: None,
            errors: Vec::new(),
        };
        transaction.save(paths)?;
        Ok(transaction)
    }

    pub fn update(&mut self, paths: &RicekitPaths, phase: RotationPhase) -> Result<()> {
        self.phase = phase;
        self.save(paths)
    }

    pub fn finish(&mut self, paths: &RicekitPaths, phase: RotationPhase) -> Result<()> {
        self.phase = phase;
        self.finished_at = Some(now_rfc3339());
        self.save(paths)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let dir = paths.state_dir().join("rotation-transactions");
        fs::create_dir_all(&dir)?;
        atomic_write_durable(
            &dir.join(format!("{}.toml", self.id)),
            &toml::to_string_pretty(self)?.into_bytes(),
        )
    }
}

pub fn list(paths: &RicekitPaths) -> Result<Vec<RotationTransaction>> {
    let dir = paths.state_dir().join("rotation-transactions");
    let mut result = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(result),
        Err(error) => return Err(error.into()),
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        if let Ok(text) = fs::read_to_string(entry.path()) {
            if let Ok(transaction) = toml::from_str(&text) {
                result.push(transaction);
            }
        }
    }
    result.sort_by(|left, right| left.started_at.cmp(&right.started_at));
    Ok(result)
}

pub fn pending(paths: &RicekitPaths) -> Result<Vec<RotationTransaction>> {
    Ok(list(paths)?
        .into_iter()
        .filter(|transaction| transaction.phase.is_pending())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_records_pending_state() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let mut tx = RotationTransaction::begin(&paths, "manual", "daily", "shuffle").unwrap();
        assert_eq!(pending(&paths).unwrap().len(), 1);
        tx.finish(&paths, RotationPhase::Committed).unwrap();
        assert!(pending(&paths).unwrap().is_empty());
    }
}
