// SPDX-License-Identifier: GPL-3.0-or-later
//! Transaction recovery with compensating actions (FIX-002).

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;
use crate::system::test_hooks;

use super::backup;
use super::state;
use super::transaction::{self, Phase, Transaction};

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
                transaction.finish(paths, Phase::RolledBack, "recovered")?;
                outcome.actions_executed.push("rolled_back".to_string());
            }
        }
    }
    Ok(outcome)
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
