// SPDX-License-Identifier: GPL-3.0-or-later
//! Persistent transaction log and phase tracking (FIX-002).
//!
//! A transaction is written before any destructive step and is updated after
//! each phase with atomic, durable writes. Interrupted transactions remain in
//! a non-terminal phase and are detected on the next write operation.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{atomic_write_durable, RicekitPaths};
use crate::system::metadata::sync_directory;
use crate::system::test_hooks;

/// Schema version of the transaction record.
pub const TRANSACTION_SCHEMA_VERSION: u32 = 2;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Operation phases. Transitions are documented in `docs/architecture.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    Preparing,
    BackingUp,
    BackupComplete,
    ApplyingFiles,
    ActivatingComponents,
    Verifying,
    Committing,
    Committed,
    RollingBack,
    RolledBack,
    RecoveryRequired,
    Aborted,
}

impl Phase {
    pub fn is_terminal(self) -> bool {
        matches!(self, Phase::Committed | Phase::RolledBack | Phase::Aborted)
    }

    pub fn needs_recovery(self) -> bool {
        !self.is_terminal()
    }
}

/// Kind of operation recorded by a transaction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OperationKind {
    #[default]
    Apply,
    Rollback,
    Backup,
    Recover,
    Import,
    Remove,
    Repair,
    Export,
    Sync,
    Download,
}

impl OperationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Apply => "apply",
            Self::Rollback => "rollback",
            Self::Backup => "backup",
            Self::Recover => "recover",
            Self::Import => "import",
            Self::Remove => "remove",
            Self::Repair => "repair",
            Self::Export => "export",
            Self::Sync => "sync",
            Self::Download => "download",
        }
    }
}

/// Minimal snapshot of the confirmed state before an operation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateSnapshot {
    #[serde(default)]
    pub active_rice: Option<String>,
    #[serde(default)]
    pub active_version: Option<String>,
    #[serde(default)]
    pub components: BTreeMap<String, String>,
    #[serde(default)]
    pub managed: Vec<String>,
    #[serde(default)]
    pub last_backup: Option<String>,
}

/// Compact record of one planned step, used for auditing and recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationRecord {
    pub kind: String,
    pub path: String,
    pub reason: String,
}

/// Persistent transaction record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transaction {
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub operation: OperationKind,
    #[serde(default)]
    pub started_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default = "default_phase")]
    pub phase: Phase,
    #[serde(default)]
    pub previous_state: Option<StateSnapshot>,
    #[serde(default)]
    pub target_rice: Option<String>,
    #[serde(default)]
    pub components_target: BTreeMap<String, String>,
    #[serde(default)]
    pub backup_id: Option<String>,
    #[serde(default)]
    pub plan: Vec<OperationRecord>,
    #[serde(default)]
    pub started_operations: Vec<String>,
    #[serde(default)]
    pub completed_operations: Vec<String>,
    #[serde(default)]
    pub errors: Vec<String>,
    #[serde(default)]
    pub final_result: Option<String>,
    #[serde(default)]
    pub finished_at: Option<String>,
    // Legacy fields from v0.1.0 are kept for backwards compatibility.
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub rice_id: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
}

fn default_phase() -> Phase {
    Phase::Preparing
}

impl Transaction {
    /// Creates a transaction and persists it immediately.
    pub fn begin(
        paths: &RicekitPaths,
        operation: OperationKind,
        target_rice: Option<String>,
        previous: Option<StateSnapshot>,
    ) -> Result<Self> {
        let now = crate::system::filesystem::now_rfc3339();
        let mut transaction = Self {
            schema_version: TRANSACTION_SCHEMA_VERSION,
            id: unique_id(),
            operation,
            started_at: now.clone(),
            updated_at: now,
            phase: Phase::Preparing,
            previous_state: previous,
            target_rice,
            components_target: BTreeMap::new(),
            backup_id: None,
            plan: Vec::new(),
            started_operations: Vec::new(),
            completed_operations: Vec::new(),
            errors: Vec::new(),
            final_result: None,
            finished_at: None,
            status: None,
            rice_id: None,
            files: Vec::new(),
        };
        transaction.status = Some("running".to_string());
        transaction.rice_id = transaction.target_rice.clone();
        save(paths, &transaction)?;
        test_hooks::wait_at("transaction_registered");
        test_hooks::wait_at("before_backup");
        Ok(transaction)
    }

    /// Persists the current record without changing its phase.
    pub fn save_at(&self, paths: &RicekitPaths) -> Result<()> {
        save(paths, self)
    }

    /// Persists an updated phase and optional details.
    pub fn advance(&mut self, paths: &RicekitPaths, phase: Phase) -> Result<()> {
        self.phase = phase;
        self.updated_at = crate::system::filesystem::now_rfc3339();
        save(paths, self)
    }

    /// Records an operation as started in memory.
    ///
    /// The complete plan and the backup are already durable before any
    /// destructive step; persisting a fsync'd record per file made a
    /// 3000-file apply take almost six minutes. Progress is flushed in
    /// bounded batches and at every phase boundary (see [`Self::flush`]).
    pub fn mark_started(&mut self, _paths: &RicekitPaths, operation: &str) {
        self.started_operations.push(operation.to_string());
        self.updated_at = crate::system::filesystem::now_rfc3339();
    }

    /// Records an operation as completed in memory.
    pub fn mark_completed(&mut self, _paths: &RicekitPaths, operation: &str) {
        self.completed_operations.push(operation.to_string());
        self.updated_at = crate::system::filesystem::now_rfc3339();
    }

    /// Persists accumulated progress durably.
    pub fn flush(&mut self, paths: &RicekitPaths) -> Result<()> {
        save(paths, self)
    }

    pub fn add_error(&mut self, paths: &RicekitPaths, error: String) -> Result<()> {
        self.errors.push(error);
        self.updated_at = crate::system::filesystem::now_rfc3339();
        save(paths, self)
    }

    /// Finalizes the transaction with a terminal phase.
    pub fn finish(&mut self, paths: &RicekitPaths, phase: Phase, result: &str) -> Result<()> {
        self.phase = phase;
        self.final_result = Some(result.to_string());
        self.status = Some(result.to_string());
        self.finished_at = Some(crate::system::filesystem::now_rfc3339());
        self.updated_at = self.finished_at.clone().unwrap_or_default();
        save(paths, self)
    }

    pub fn is_pending(&self) -> bool {
        self.phase.needs_recovery()
    }
}

/// Generates an identifier unique across processes and rapid successive calls.
pub fn unique_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{}-{}-{:x}",
        crate::system::filesystem::timestamp_id(),
        std::process::id(),
        (nanos as u64) ^ sequence
    )
}

/// Writes a transaction with fsync of both the file and its directory.
pub fn save(paths: &RicekitPaths, transaction: &Transaction) -> Result<()> {
    let path = transaction_path(paths, &transaction.id);
    let contents = toml::to_string_pretty(transaction)?;
    atomic_write_durable(&path, contents.as_bytes())?;
    if let Some(parent) = path.parent() {
        sync_directory(parent)?;
    }
    Ok(())
}

pub fn transaction_path(paths: &RicekitPaths, id: &str) -> std::path::PathBuf {
    paths.transactions_dir().join(format!("{id}.toml"))
}

/// Loads one transaction, migrating v0.1 records on the fly.
pub fn load(paths: &RicekitPaths, id: &str) -> Result<Transaction> {
    let path = transaction_path(paths, id);
    let contents = fs::read_to_string(&path)?;
    let mut transaction: Transaction = toml::from_str(&contents).map_err(|error| {
        RiceKitError::State(format!(
            "cannot read transaction {}: {error}",
            path.display()
        ))
    })?;
    if transaction.schema_version == 1 {
        migrate_legacy(&mut transaction);
    }
    if transaction.schema_version > TRANSACTION_SCHEMA_VERSION {
        return Err(RiceKitError::State(format!(
            "unsupported transaction schema_version {}",
            transaction.schema_version
        )));
    }
    Ok(transaction)
}

fn migrate_legacy(transaction: &mut Transaction) {
    let status = transaction
        .status
        .clone()
        .unwrap_or_else(|| "running".to_string());
    let (phase, result) = match status.as_str() {
        "success" => (Phase::Committed, "success"),
        "failed" => (Phase::Aborted, "failed"),
        "rolled_back" => (Phase::RolledBack, "rolled_back"),
        _ => (Phase::RecoveryRequired, "interrupted"),
    };
    transaction.schema_version = TRANSACTION_SCHEMA_VERSION;
    transaction.phase = phase;
    transaction.operation = OperationKind::Apply;
    transaction.final_result = Some(result.to_string());
    transaction.files = transaction.files.clone();
}

/// Lists all transactions sorted by start time.
pub fn list(paths: &RicekitPaths) -> Result<Vec<Transaction>> {
    let mut transactions = Vec::new();
    let entries = match fs::read_dir(paths.transactions_dir()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(transactions),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = entry?;
        if entry.path().extension().and_then(|value| value.to_str()) != Some("toml") {
            continue;
        }
        let id = entry
            .file_name()
            .to_string_lossy()
            .trim_end_matches(".toml")
            .to_string();
        match load(paths, &id) {
            Ok(transaction) => transactions.push(transaction),
            Err(error) => tracing::warn!(error = %error, "skipping unreadable transaction"),
        }
    }
    transactions.sort_by(|left, right| left.started_at.cmp(&right.started_at));
    Ok(transactions)
}

/// Returns pending transactions. Callers must refuse write operations while
/// any of them exists.
pub fn pending(paths: &RicekitPaths) -> Result<Vec<Transaction>> {
    Ok(list(paths)?
        .into_iter()
        .filter(|transaction| transaction.is_pending())
        .collect())
}

/// Returns a human-readable description of a pending recovery situation.
pub fn pending_message(pending: &[Transaction]) -> String {
    let ids: Vec<&str> = pending.iter().map(|tx| tx.id.as_str()).collect();
    format!(
        "recovery required for incomplete transaction(s): {}. Run 'ricectl recover' before modifying anything.",
        ids.join(", ")
    )
}

/// Checks that no transaction needs recovery; returns an error otherwise.
pub fn ensure_no_pending(paths: &RicekitPaths) -> Result<()> {
    let pending = pending(paths)?;
    if pending.is_empty() {
        Ok(())
    } else {
        Err(RiceKitError::RecoveryRequired(pending_message(&pending)))
    }
}

/// Loads a transaction by path (used by recovery when only the file is known).
pub fn load_from_path(_paths: &RicekitPaths, path: &Path) -> Result<Transaction> {
    let id = path
        .file_stem()
        .ok_or_else(|| RiceKitError::State("transaction file has no name".into()))?
        .to_string_lossy()
        .to_string();
    load(_paths, &id)
}

#[cfg(test)]
mod tests {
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
    fn ids_are_unique_under_rapid_creation() {
        let mut ids = Vec::new();
        for _ in 0..1000 {
            ids.push(unique_id());
        }
        let unique: std::collections::BTreeSet<_> = ids.iter().collect();
        assert_eq!(unique.len(), ids.len());
    }

    #[test]
    fn phases_persist_and_pending_is_detected() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let mut tx =
            Transaction::begin(&paths, OperationKind::Apply, Some("rice-a".into()), None).unwrap();
        assert!(!pending(&paths).unwrap().is_empty());
        tx.advance(&paths, Phase::ApplyingFiles).unwrap();
        let loaded = load(&paths, &tx.id).unwrap();
        assert_eq!(loaded.phase, Phase::ApplyingFiles);
        tx.finish(&paths, Phase::Committed, "success").unwrap();
        assert!(pending(&paths).unwrap().is_empty());
    }

    #[test]
    fn legacy_v0_transaction_is_migrated() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let legacy = r#"
schema_version = 1
id = "apply-20261128-120000"
rice_id = "old-rice"
status = "success"
 started_at = "2026-11-28T12:00:00Z"
"#;
        fs::write(transaction_path(&paths, "apply-20261128-120000"), legacy).unwrap();
        let loaded = load(&paths, "apply-20261128-120000").unwrap();
        assert_eq!(loaded.phase, Phase::Committed);
        assert_eq!(loaded.operation, OperationKind::Apply);
    }
}
