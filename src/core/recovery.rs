// SPDX-License-Identifier: GPL-3.0-or-later
//! Transaction recovery with compensating actions (FIX-002).

use std::collections::BTreeMap;

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;
use crate::system::metadata::FileMetadata;
use crate::system::{process, test_hooks};

use super::backup;
use super::inventory::{Inventory, ManagedEntry, RestorePolicy};
use super::reconciliation;
use super::state;
use super::transaction::{self, Phase, StateSnapshot, Transaction};

/// One compensating step of a recovery plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecoveryAction {
    Abort,
    RestoreBackup { backup_id: String },
    RestoreStateSnapshot,
    MarkRolledBack,
}

/// Plan describing how an interrupted transaction will be reconciled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub transaction_id: String,
    pub operation: String,
    pub phase: Phase,
    pub actions: Vec<RecoveryAction>,
}

/// Result of one recovery execution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryOutcome {
    pub transaction_id: String,
    pub actions_executed: Vec<String>,
    pub files_restored: usize,
    pub files_removed: usize,
    pub already_reconciled: bool,
}

/// Builds a recovery plan from the persisted transaction.
pub fn plan_for(transaction: &Transaction) -> RecoveryPlan {
    let mut actions = Vec::new();
    if !transaction.is_pending() {
        return RecoveryPlan {
            transaction_id: transaction.id.clone(),
            operation: transaction.operation.as_str().to_string(),
            phase: transaction.phase,
            actions,
        };
    }
    match transaction.phase {
        Phase::Preparing | Phase::BackingUp => {
            // No write may have happened yet; only abort the record.
            actions.push(RecoveryAction::Abort);
        }
        _ => {
            if let Some(backup_id) = &transaction.backup_id {
                actions.push(RecoveryAction::RestoreBackup {
                    backup_id: backup_id.clone(),
                });
            }
            actions.push(RecoveryAction::RestoreStateSnapshot);
            actions.push(RecoveryAction::MarkRolledBack);
        }
    }
    RecoveryPlan {
        transaction_id: transaction.id.clone(),
        operation: transaction.operation.as_str().to_string(),
        phase: transaction.phase,
        actions,
    }
}

/// Renders a recovery plan for `recover --dry-run`.
pub fn describe(plan: &RecoveryPlan) -> String {
    let mut out = String::new();
    out.push_str(&format!("RiceKit v{}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!(
        "Recovery plan: {} ({:?})\n\n",
        plan.transaction_id, plan.phase
    ));
    for action in &plan.actions {
        let label = match action {
            RecoveryAction::Abort => {
                "[ABORT] incomplete transaction, no files modified".to_string()
            }
            RecoveryAction::RestoreBackup { backup_id } => {
                format!("[RESTORE] backup {backup_id}")
            }
            RecoveryAction::RestoreStateSnapshot => {
                "[STATE] restore confirmed snapshot".to_string()
            }
            RecoveryAction::MarkRolledBack => "[COMMIT] mark transaction rolled back".to_string(),
        };
        out.push_str(&format!("{label}\n"));
    }
    out.push_str("\nNo files were modified.\n");
    out
}

/// Executes a recovery plan. Repeated execution is safe: once the transaction
/// is terminal, no compensating action is performed again.
pub fn execute(
    paths: &RicekitPaths,
    transaction: &mut Transaction,
    plan: &RecoveryPlan,
) -> Result<RecoveryOutcome> {
    if !transaction.is_pending() {
        return Ok(RecoveryOutcome {
            transaction_id: transaction.id.clone(),
            actions_executed: Vec::new(),
            files_restored: 0,
            files_removed: 0,
            already_reconciled: true,
        });
    }
    test_hooks::wait_at("during_recover");
    transaction.advance(paths, Phase::RollingBack)?;
    let mut outcome = RecoveryOutcome {
        transaction_id: transaction.id.clone(),
        actions_executed: Vec::new(),
        files_restored: 0,
        files_removed: 0,
        already_reconciled: false,
    };

    for action in &plan.actions {
        match action {
            RecoveryAction::Abort => {
                transaction.finish(paths, Phase::Aborted, "aborted")?;
                outcome.actions_executed.push("abort".to_string());
            }
            RecoveryAction::RestoreBackup { backup_id } => {
                let record = backup::load_backup(paths, backup_id)?;
                let stats = backup::restore_backup(&record, paths)?;
                outcome.files_restored = stats.restored;
                outcome.files_removed = stats.removed;
                outcome
                    .actions_executed
                    .push(format!("restore:{backup_id}"));
                transaction.advance(paths, Phase::BackupComplete)?;
            }
            RecoveryAction::RestoreStateSnapshot => {
                if let Some(snapshot) = transaction.previous_state.as_ref() {
                    let mut state = state::load(paths)?;
                    state.restore_snapshot(snapshot);
                    state.last_transaction = Some(transaction.id.clone());
                    state::save(paths, &state)?;
                    restore_inventory(paths, transaction, snapshot)?;
                    outcome.actions_executed.push("state".to_string());
                } else {
                    // Never invent historical state that was not recorded.
                    transaction.add_error(
                        paths,
                        "no previous state snapshot; confirmed state left unchanged".into(),
                    )?;
                    outcome.actions_executed.push("state-skipped".to_string());
                }
            }
            RecoveryAction::MarkRolledBack => {
                // Files and state were restored; make the managed components
                // match the recovered state before declaring recovery done.
                let warnings = restore_components(paths)?;
                if !warnings.is_empty() {
                    outcome
                        .actions_executed
                        .push(format!("components:warnings={}", warnings.len()));
                }
                outcome.actions_executed.push("components".to_string());
                transaction.finish(paths, Phase::RolledBack, "recovered")?;
                outcome.actions_executed.push("rolled_back".to_string());
            }
        }
    }
    Ok(outcome)
}

/// Rebuilds the managed inventory so it describes the recovered snapshot.
///
/// Recovery rewrites files without going through the normal apply path; if the
/// inventory kept pre-recovery hashes and owners, the next unrelated apply
/// would report manual modification or conflicts and demand manual cleanup.
fn restore_inventory(
    paths: &RicekitPaths,
    transaction: &Transaction,
    snapshot: &StateSnapshot,
) -> Result<()> {
    let mut inventory = Inventory::load(paths)?;
    inventory
        .entries
        .retain(|entry| snapshot.managed.contains(&entry.target));
    for target in &snapshot.managed {
        let path = paths.config_home.join(target);
        if !path.is_file() {
            inventory.remove(target);
            continue;
        }
        let metadata = FileMetadata::capture(&path, true)?;
        let applied_hash = metadata.sha256.clone();
        inventory.upsert(ManagedEntry {
            target: target.clone(),
            rice_owner: snapshot.active_rice.clone().unwrap_or_default(),
            transaction_id: transaction.id.clone(),
            preexisting: true,
            metadata,
            restore_policy: RestorePolicy::RestoreOriginal,
            backup_id: transaction.backup_id.clone(),
            applied_hash,
            manually_modified: false,
        });
    }
    inventory.save(paths)?;
    Ok(())
}

/// Reconciles managed components with the recovered confirmed state.
///
/// Only components whose identity is currently verified count as running.
/// Verified running components are reloaded against the recovered files,
/// requested persistent services that are absent are started, and managed
/// components that are no longer declared are stopped.
fn restore_components(paths: &RicekitPaths) -> Result<Vec<String>> {
    let state = state::load(paths)?;
    if state.declared_components.is_empty() {
        return Ok(Vec::new());
    }
    let running: Vec<String> = process::managed_component_names(paths)
        .into_iter()
        .filter(|name| process::managed_pid_running(paths, name))
        .collect();
    let previous: BTreeMap<String, String> = running
        .into_iter()
        .map(|name| (name.clone(), name))
        .collect();
    let target: Vec<(String, String)> = state
        .declared_components
        .iter()
        .map(|(slot, name)| (slot.clone(), name.clone()))
        .collect();
    let plan = reconciliation::reconcile(&previous, &target);
    let warnings = reconciliation::apply_actions(&plan).warnings;
    let allowed: Vec<String> = target.iter().map(|(_, name)| name.clone()).collect();
    process::stop_marked_except(&allowed);
    process::prune_stale_records(paths);
    Ok(warnings)
}

/// Recovers every pending transaction. Newest first.
pub fn recover_all(paths: &RicekitPaths, dry_run: bool) -> Result<Vec<RecoveryOutcome>> {
    let pending = transaction::pending(paths)?;
    if dry_run {
        return Ok(pending
            .iter()
            .map(|tx| RecoveryOutcome {
                transaction_id: tx.id.clone(),
                actions_executed: plan_for(tx)
                    .actions
                    .iter()
                    .map(|action| format!("{action:?}"))
                    .collect(),
                files_restored: 0,
                files_removed: 0,
                already_reconciled: false,
            })
            .collect());
    }
    let mut outcomes = Vec::new();
    for mut tx in pending {
        let plan = plan_for(&tx);
        outcomes.push(execute(paths, &mut tx, &plan)?);
    }
    Ok(outcomes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths_for(root: &std::path::Path) -> RicekitPaths {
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
    fn partial_restoration_is_recovered_and_idempotent() {
        use std::fs;

        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let target = paths.config_home.join("hypr/hyprland.lua");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "old\n").unwrap();
        let backup =
            backup::backup_managed(&paths, &["hypr/hyprland.lua".to_string()], Some("rice"))
                .unwrap();
        fs::write(&target, "new\n").unwrap();

        let mut tx = Transaction::begin(
            &paths,
            transaction::OperationKind::Rollback,
            Some("rice".to_string()),
            Some(state::AppState::default().snapshot()),
        )
        .unwrap();
        tx.backup_id = Some(backup.id.clone());
        tx.save_at(&paths).unwrap();
        tx.advance(&paths, Phase::RollingBack).unwrap();
        // Simulate a restoration that stopped after touching the desktop.
        fs::write(&target, "partial\n").unwrap();
        tx.add_error(&paths, "injected restoration failure".to_string())
            .unwrap();
        tx.finish(&paths, Phase::RecoveryRequired, "restoration_failed")
            .unwrap();

        assert_eq!(transaction::pending(&paths).unwrap().len(), 1);
        let outcomes = recover_all(&paths, false).unwrap();
        assert_eq!(outcomes.len(), 1);
        assert_eq!(fs::read_to_string(&target).unwrap(), "old\n");
        assert!(transaction::pending(&paths).unwrap().is_empty());

        // A second recovery performs no further action.
        assert!(recover_all(&paths, false).unwrap().is_empty());
        assert_eq!(fs::read_to_string(&target).unwrap(), "old\n");
    }

    #[test]
    fn recovery_rebuilds_inventory_to_restored_snapshot() {
        use crate::core::inventory::{Inventory, ManagedEntry, RestorePolicy};
        use std::fs;

        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let target = paths.config_home.join("hypr/hyprland.lua");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "old\n").unwrap();
        let backup =
            backup::backup_managed(&paths, &["hypr/hyprland.lua".to_string()], Some("rice"))
                .unwrap();
        fs::write(&target, "new\n").unwrap();

        // Stale inventory written by the interrupted operation.
        let mut inventory = Inventory::load(&paths).unwrap();
        let stale = FileMetadata::capture(&target, true).unwrap();
        inventory.upsert(ManagedEntry {
            target: "hypr/hyprland.lua".into(),
            rice_owner: "other".into(),
            transaction_id: "old".into(),
            preexisting: true,
            metadata: stale.clone(),
            restore_policy: RestorePolicy::RestoreOriginal,
            backup_id: None,
            applied_hash: stale.sha256.clone(),
            manually_modified: false,
        });
        inventory.save(&paths).unwrap();

        let snapshot = transaction::StateSnapshot {
            active_rice: Some("rice".into()),
            active_version: Some("1.0.0".into()),
            components: BTreeMap::new(),
            managed: vec!["hypr/hyprland.lua".to_string()],
            last_backup: None,
        };
        let mut tx = Transaction::begin(
            &paths,
            transaction::OperationKind::Rollback,
            Some("rice".into()),
            Some(snapshot),
        )
        .unwrap();
        tx.backup_id = Some(backup.id.clone());
        tx.save_at(&paths).unwrap();
        tx.advance(&paths, Phase::RollingBack).unwrap();
        tx.add_error(&paths, "injected restoration failure".into())
            .unwrap();
        tx.finish(&paths, Phase::RecoveryRequired, "restoration_failed")
            .unwrap();

        recover_all(&paths, false).unwrap();

        let restored = Inventory::load(&paths).unwrap();
        assert_eq!(restored.entries.len(), 1);
        let entry = &restored.entries[0];
        assert_eq!(entry.target, "hypr/hyprland.lua");
        assert_eq!(entry.rice_owner, "rice");
        assert_eq!(fs::read_to_string(&target).unwrap(), "old\n");
        assert_eq!(
            entry.applied_hash,
            FileMetadata::capture(&target, true).unwrap().sha256
        );
        assert!(!entry.manually_modified);
    }

    #[test]
    fn pre_backup_interruption_is_aborted_without_file_changes() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let mut tx = Transaction::begin(
            &paths,
            transaction::OperationKind::Apply,
            Some("rice-a".into()),
            None,
        )
        .unwrap();
        let plan = plan_for(&tx);
        assert_eq!(plan.actions, vec![RecoveryAction::Abort]);
        let outcome = execute(&paths, &mut tx, &plan).unwrap();
        assert_eq!(outcome.actions_executed, vec!["abort"]);
        assert!(transaction::pending(&paths).unwrap().is_empty());
        assert!(execute(&paths, &mut tx, &plan).unwrap().already_reconciled);
    }
}
