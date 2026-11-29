// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent dependency-operation records (DEP-017).

use std::fs;

use serde::{Deserialize, Serialize};

use crate::core::transaction::unique_id;
use crate::error::Result;
use crate::system::filesystem::{atomic_write_durable, now_rfc3339, RicekitPaths};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DependencyPhase {
    Preparing,
    Resolving,
    AwaitingConfirmation,
    Installing,
    Verifying,
    Completed,
    Failed,
    Cancelled,
    RecoveryRequired,
}

impl DependencyPhase {
    pub fn is_pending(&self) -> bool {
        !matches!(self, Self::Completed | Self::Failed | Self::Cancelled)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyTransaction {
    pub schema_version: u32,
    pub id: String,
    pub rice: String,
    pub rice_hash: Option<String>,
    pub packages: Vec<String>,
    pub initial_state: Vec<String>,
    pub authorized: bool,
    pub started_at: String,
    pub phase: DependencyPhase,
    #[serde(default)]
    pub pacman_result: Option<String>,
    #[serde(default)]
    pub final_state: Vec<String>,
    #[serde(default)]
    pub new_packages: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
}

impl DependencyTransaction {
    pub fn begin(
        paths: &RicekitPaths,
        rice: &str,
        rice_hash: Option<String>,
        packages: Vec<String>,
        initial_state: Vec<String>,
    ) -> Result<Self> {
        let transaction = Self {
            schema_version: 1,
            id: format!("dep-{}", unique_id()),
            rice: rice.to_string(),
            rice_hash,
            packages,
            initial_state,
            authorized: false,
            started_at: now_rfc3339(),
            phase: DependencyPhase::Preparing,
            pacman_result: None,
            final_state: Vec::new(),
            new_packages: Vec::new(),
            errors: Vec::new(),
        };
        transaction.save(paths)?;
        Ok(transaction)
    }

    pub fn update(&mut self, paths: &RicekitPaths, phase: DependencyPhase) -> Result<()> {
        self.phase = phase;
        self.save(paths)
    }

    pub fn finish(&mut self, paths: &RicekitPaths, phase: DependencyPhase) -> Result<()> {
        self.phase = phase;
        self.save(paths)
    }

    pub fn save(&self, paths: &RicekitPaths) -> Result<()> {
        let dir = paths.state_dir().join("dependency-transactions");
        fs::create_dir_all(&dir)?;
        atomic_write_durable(
            &dir.join(format!("{}.toml", self.id)),
            &toml::to_string_pretty(self)?.into_bytes(),
        )
    }
}

pub fn list(paths: &RicekitPaths) -> Result<Vec<DependencyTransaction>> {
    let dir = paths.state_dir().join("dependency-transactions");
    let mut result = Vec::new();
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(result),
        Err(error) => return Err(error.into()),
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        if entry.path().extension().and_then(|value| value.to_str()) != Some("toml") {
            continue;
        }
        if let Ok(text) = fs::read_to_string(entry.path()) {
            if let Ok(transaction) = toml::from_str(&text) {
                result.push(transaction);
            }
        }
    }
    result.sort_by(|left, right| left.started_at.cmp(&right.started_at));
    Ok(result)
}

pub fn pending(paths: &RicekitPaths) -> Result<Vec<DependencyTransaction>> {
    Ok(list(paths)?
        .into_iter()
        .filter(|transaction| transaction.phase.is_pending())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transaction_persists_phases() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let mut tx =
            DependencyTransaction::begin(&paths, "rice", None, vec!["waybar".into()], Vec::new())
                .unwrap();
        assert_eq!(pending(&paths).unwrap().len(), 1);
        tx.finish(&paths, DependencyPhase::Completed).unwrap();
        assert!(pending(&paths).unwrap().is_empty());
        assert_eq!(list(&paths).unwrap().len(), 1);
    }
}
