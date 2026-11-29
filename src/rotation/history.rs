// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation history with bounded retention (ROT-021).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationRecord {
    pub id: String,
    pub scheduled_at: String,
    pub executed_at: String,
    pub trigger: String,
    pub collection: String,
    pub strategy: String,
    pub previous: Option<String>,
    pub selected: Option<String>,
    pub content_hash: Option<String>,
    #[serde(default)]
    pub core_transaction: Option<String>,
    pub result: String,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub failure_reason: String,
    #[serde(default)]
    pub recovery_result: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RotationHistory {
    pub schema_version: u32,
    #[serde(default)]
    pub records: Vec<RotationRecord>,
}

impl RotationHistory {
    pub fn load(paths: &RicekitPaths) -> Result<Self> {
        let path = paths.state_dir().join("rotation-history.toml");
        if !path.exists() {
            return Ok(Self {
                schema_version: 1,
                records: Vec::new(),
            });
        }
        let text = fs::read_to_string(&path)?;
        Ok(toml::from_str(&text)?)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let path = paths.state_dir().join("rotation-history.toml");
        atomic_write_durable(&path, &toml::to_string_pretty(self)?.into_bytes())
    }

    /// Appends a record and applies retention without deleting unresolved
    /// recovery records.
    pub fn append(&mut self, record: RotationRecord, maximum: usize) {
        self.records.push(record);
        self.records
            .sort_by(|left, right| left.executed_at.cmp(&right.executed_at));
        if self.records.len() > maximum {
            let all = std::mem::take(&mut self.records);
            let unresolved: Vec<_> = all
                .iter()
                .filter(|record| record.result == "RECOVERY_REQUIRED")
                .cloned()
                .collect();
            let resolved: Vec<_> = all
                .into_iter()
                .filter(|record| record.result != "RECOVERY_REQUIRED")
                .rev()
                .take(maximum)
                .collect();
            let mut kept = unresolved;
            kept.extend(resolved.into_iter().rev());
            kept.sort_by(|left, right| left.executed_at.cmp(&right.executed_at));
            self.records = kept;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, result: &str) -> RotationRecord {
        RotationRecord {
            id: id.into(),
            scheduled_at: "a".into(),
            executed_at: id.into(),
            trigger: "manual".into(),
            collection: "c".into(),
            strategy: "shuffle".into(),
            previous: None,
            selected: None,
            content_hash: None,
            core_transaction: None,
            result: result.into(),
            duration_ms: 0,
            failure_reason: String::new(),
            recovery_result: String::new(),
        }
    }

    #[test]
    fn retention_preserves_recovery_records() {
        let mut history = RotationHistory::default();
        for i in 0..5 {
            history.append(record(&i.to_string(), "SUCCESS"), 2);
        }
        assert_eq!(history.records.len(), 2);
        history.append(record("rec", "RECOVERY_REQUIRED"), 2);
        history.append(record("new", "SUCCESS"), 2);
        assert!(history
            .records
            .iter()
            .any(|r| r.result == "RECOVERY_REQUIRED"));
    }
}
