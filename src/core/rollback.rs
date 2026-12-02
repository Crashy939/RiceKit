// SPDX-License-Identifier: GPL-3.0-or-later
//! Complete rollback: files, metadata, inventory, state and components.

use std::collections::BTreeMap;
use std::path::Path;

use crate::adapters;
use crate::error::{Result, RiceKitError};
use crate::system::filesystem::RicekitPaths;
use crate::system::metadata::FileMetadata;
use crate::system::test_hooks;

use super::backup::{self, BackupRecord};
use super::inventory::{Inventory, ManagedEntry, RestorePolicy};
use super::planner::{Operation, Plan};
use super::reconciliation;
use super::state::{self, AppState};
use super::transaction::{self, OperationKind, Phase, Transaction};

/// Result of a successful rollback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    pub backup_id: String,
    pub restored: usize,
    pub removed: usize,
    pub reload_warnings: Vec<String>,
    pub components_restored: bool,
}

/// Finds the transaction that created a backup, to recover its previous state.
fn transaction_for_backup(paths: &RicekitPaths, backup_id: &str) -> Option<Transaction> {
    transaction::list(paths)
        .ok()?
        .into_iter()
        .find(|tx| tx.backup_id.as_deref() == Some(backup_id))
}

fn build_restore_plan(record: &BackupRecord, _paths: &RicekitPaths) -> Plan {
    let backed_up: std::collections::BTreeSet<String> =
        record.metadata.files.iter().cloned().collect();
    let mut operations = Vec::new();
    for raw in &record.metadata.planned {
        if backed_up.contains(raw) {
            let from = record.dir.join("dotfiles").join(raw);
            operations.push(Operation::RestoreOriginalFile {
                target: raw.clone(),
                from,
            });
        } else {
            operations.push(Operation::RemoveManagedFile {
                target: raw.clone(),
                reason: "created by the operation being rolled back".into(),
            });
        }
    }
    let from_rice = record.metadata.rice_id.clone();
    Plan::finalize(from_rice, None, operations, Vec::new())
}

/// Generates the restoration plan without changing anything.
pub fn rollback_plan(paths: &RicekitPaths, backup_id: Option<&str>) -> Result<Plan> {
    let current = state::load(paths)?;
    let id = backup_id
        .map(str::to_string)
        .or_else(|| {
            current
                .backup
                .as_ref()
                .map(|backup| backup.last_backup.clone())
        })
        .ok_or_else(|| RiceKitError::rollback("there is no backup to roll back to"))?;
    let record = backup::load_backup(paths, &id)?;
    Ok(build_restore_plan(&record, paths))
}

/// Restores the last backup (or an explicitly requested one).
pub fn rollback(paths: &RicekitPaths, backup_id: Option<&str>) -> Result<RollbackOutcome> {
    transaction::ensure_no_pending(paths)?;
    state::ensure_migrated(paths)?;

    let current = state::load(paths)?;
    let id = backup_id
        .map(str::to_string)
        .or_else(|| {
            current
                .backup
                .as_ref()
                .map(|backup| backup.last_backup.clone())
        })
        .ok_or_else(|| RiceKitError::rollback("there is no backup to roll back to"))?;
    let record = backup::load_backup(paths, &id)?;
    let plan = build_restore_plan(&record, paths);

    let mut inventory = Inventory::load(paths)?;
    let conflicts = inventory.detect_manual_changes(paths);
    if !conflicts.is_empty() {
        inventory.save(paths)?;
        return Err(RiceKitError::Validation(format!(
            "refusing to roll back over manually modified files: {}",
            conflicts.join(", ")
        )));
    }

    // Safety backup of the current managed files before touching anything.
    // It is retained on disk but is not the recovery target: an interrupted
    // rollback must complete the restoration of `record`, not undo it.
    let _safety = backup::backup_managed(
        paths,
        &current.managed,
        current.active.as_ref().map(|rice| rice.rice_id.as_str()),
    )?;

    let previous_snapshot = transaction_for_backup(paths, &id)
        .and_then(|tx| tx.previous_state)
        .or_else(|| Some(current.snapshot()));
    let mut tx = Transaction::begin(
        paths,
        OperationKind::Rollback,
        record.metadata.rice_id.clone(),
        Some(current.snapshot()),
    )?;
    // If this rollback is interrupted, recovery must finish the rollback, so
    // the state snapshot to restore is the confirmed state the backup targets
    // (the state `previous_snapshot` came from), not the pre-rollback state.
    tx.previous_state = previous_snapshot.clone();
    tx.backup_id = Some(id.clone());
    tx.plan = plan
        .operations
        .iter()
        .map(|op| transaction::OperationRecord {
            kind: format!("{op:?}"),
            path: op.label(),
            reason: "rollback restoration plan".into(),
        })
        .collect();
    tx.save_at(paths)?;
    tx.advance(paths, Phase::RollingBack)?;

    test_hooks::wait_at("during_rollback");
    crate::system::faults::fault("BEFORE_ROLLBACK")?;
    crate::system::faults::fault("DURING_FILE_RESTORATION")?;
    let stats = match backup::restore_backup(&record, paths) {
        Ok(stats) => stats,
        Err(error) => {
            let _ = tx.add_error(paths, error.to_string());
            // A restoration that failed after touching the desktop must stay
            // resumable through recovery; it is not an abort that can be
            // forgotten.
            let _ = tx.finish(paths, Phase::RecoveryRequired, "restoration_failed");
            return Err(error);
        }
    };
    for operation in &plan.operations {
        tx.mark_completed(paths, &operation.label());
    }
    tx.flush(paths)?;

    // Rebuild inventory from the confirmed state before the rolled-back apply.
    let mut restored_inventory = Inventory::load(paths)?;
    if let Some(snapshot) = &previous_snapshot {
        for target in &snapshot.managed {
            let path = paths.config_home.join(target);
            if !path.is_file() {
                continue;
            }
            let metadata = FileMetadata::capture(&path, true)?;
            let applied_hash = metadata.sha256.clone();
            restored_inventory.upsert(ManagedEntry {
                target: target.clone(),
                rice_owner: snapshot.active_rice.clone().unwrap_or_default(),
                transaction_id: tx.id.clone(),
                preexisting: true,
                metadata,
                restore_policy: RestorePolicy::RestoreOriginal,
                backup_id: Some(id.clone()),
                applied_hash,
                manually_modified: false,
            });
        }
    }
    for operation in &plan.operations {
        if let Operation::RemoveManagedFile { target, .. } = operation {
            restored_inventory.remove(target);
        }
    }
    // Any entry not present in the confirmed pre-transaction inventory is no
    // longer managed, even if the backup's own plan did not mention it.
    if let Some(snapshot) = &previous_snapshot {
        let keep: std::collections::BTreeSet<String> = snapshot.managed.iter().cloned().collect();
        restored_inventory
            .entries
            .retain(|entry| keep.contains(&entry.target));
    }
    restored_inventory.save(paths)?;

    let mut next_state = current.clone();
    if let Some(snapshot) = &previous_snapshot {
        next_state.restore_snapshot(snapshot);
    } else {
        next_state = AppState::after_rollback(&current);
    }
    next_state.last_transaction = Some(tx.id.clone());
    state::save(paths, &next_state)?;

    // Reconcile components back to the previous set.
    let target_components: Vec<(String, String)> = next_state
        .components
        .iter()
        .map(|(slot, name)| (slot.clone(), name.clone()))
        .collect();
    let previous_components = super::apply::previous_component_names(&current.declared_components);
    crate::system::faults::fault("BEFORE_COMPONENT_RESTORATION")?;
    let component_plan = reconciliation::reconcile(&previous_components, &target_components);
    crate::system::faults::fault("DURING_COMPONENT_RESTORATION")?;
    let warnings = reconciliation::apply_actions(&component_plan).warnings;
    crate::system::faults::fault("AFTER_COMPONENT_RESTORATION")?;
    let components_restored = next_state.active.is_some();

    crate::system::faults::fault("BEFORE_TRANSACTION_COMMIT")?;
    tx.finish(paths, Phase::RolledBack, "rolled_back")?;

    Ok(RollbackOutcome {
        backup_id: id,
        restored: stats.restored,
        removed: stats.removed,
        reload_warnings: warnings,
        components_restored,
    })
}

/// Exposes runtime status for `status --verbose`.
pub fn component_status() -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    for name in crate::manifest::SUPPORTED_COMPONENTS {
        let status = match adapters::get(name) {
            Some(adapter) => format!(
                "{:?}",
                adapter
                    .runtime_status()
                    .unwrap_or(adapters::RuntimeStatus::Unknown)
            ),
            None => "UNKNOWN".to_string(),
        };
        result.insert((*name).to_string(), status);
    }
    result
}

/// Helper used by CLI to display paths in a compact form.
pub fn compact_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
