// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation recovery after interruptions (ROT-023).

use crate::core::transaction as core_tx;
use crate::error::Result;
use crate::rotation::collection::Collections;
use crate::rotation::selection::RotationState;
use crate::rotation::transaction::{self, RotationPhase};
use crate::system::filesystem::RicekitPaths;

pub fn recover(paths: &RicekitPaths, dry_run: bool) -> Result<Vec<String>> {
    let pending = transaction::pending(paths)?;
    let mut messages = Vec::new();
    if pending.is_empty() {
        return Ok(messages);
    }
    let mut state = RotationState::load(paths)?;
    let collections = Collections::load(paths)?;

    for mut tx in pending {
        let core = tx
            .core_transaction
            .as_deref()
            .and_then(|id| core_tx::load(paths, id).ok());
        let committed = core
            .as_ref()
            .map(|transaction| transaction.phase == core_tx::Phase::Committed)
            .unwrap_or(false);
        if committed {
            if dry_run {
                messages.push(format!("[PLAN] reconcile committed rotation {}", tx.id));
                continue;
            }
            if let Some(selected) = &tx.selected {
                let (id, version) = selected.split_once('@').unwrap_or((selected.as_str(), ""));
                let entries: Vec<_> = collections
                    .collections
                    .values()
                    .flatten()
                    .filter(|entry| entry.id == id && entry.version == version)
                    .cloned()
                    .collect();
                if let Some(entry) = entries.first() {
                    crate::rotation::selection::commit_success(&mut state, &entries, entry);
                } else {
                    state.current = Some(selected.clone());
                }
            }
            state.last_success = Some(crate::system::filesystem::now_rfc3339());
            tx.finish(paths, RotationPhase::Committed)?;
            messages.push(format!("[RECONCILED] {} -> Committed", tx.id));
        } else {
            if dry_run {
                messages.push(format!("[PLAN] mark {} recovery required", tx.id));
                continue;
            }
            state.recovery_required = true;
            state.paused = true;
            state.pause_reason = "rotation recovery required".to_string();
            tx.finish(paths, RotationPhase::RecoveryRequired)?;
            messages.push(format!(
                "[RECOVERY_REQUIRED] {}; run 'ricectl recover' for core transactions",
                tx.id
            ));
        }
    }
    if !dry_run {
        state.save(paths)?;
    }
    Ok(messages)
}

pub fn clear_recovery(state: &mut RotationState) {
    state.recovery_required = false;
    state.paused = false;
    state.pause_reason.clear();
    state.consecutive_failures = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rotation::transaction::RotationTransaction;

    #[test]
    fn unresolved_transaction_requires_recovery() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let _tx = RotationTransaction::begin(&paths, "manual", "daily", "shuffle").unwrap();
        let messages = recover(&paths, false).unwrap();
        assert!(messages
            .iter()
            .any(|value| value.contains("RECOVERY_REQUIRED")));
        assert!(RotationState::load(&paths).unwrap().recovery_required);
    }
}
