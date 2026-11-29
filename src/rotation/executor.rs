// SPDX-License-Identifier: GPL-3.0-or-later
//! Rotation execution through the existing transactional core (ROT-015/016/018).

use crate::core::{apply, transaction as core_tx, LibraryLock};
use crate::error::{Result, RiceKitError};
use crate::library::Library;
use crate::rotation::approval::Approvals;
use crate::rotation::collection::Collections;
use crate::rotation::config::RotationConfig;
use crate::rotation::eligibility::{self, Candidate};
use crate::rotation::history::{RotationHistory, RotationRecord};
use crate::rotation::selection::{self, RotationState};
use crate::rotation::transaction::{RotationPhase, RotationTransaction};
use crate::system::filesystem::{now_rfc3339, RicekitPaths};
use crate::system::process;
use crate::system::test_hooks;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RotationExecution {
    pub selected: String,
    pub result: String,
    pub core_transaction: Option<String>,
}

/// Returns eligible candidates for the configured collection.
pub fn eligible_candidates(
    paths: &RicekitPaths,
) -> Result<(RotationConfig, Vec<Candidate>, RotationState)> {
    let config = RotationConfig::load(paths)?;
    let state = RotationState::load(paths)?;
    let collections = Collections::load(paths)?;
    let approvals = Approvals::load(paths)?;
    let library = Library::open(paths);
    let entries = collections
        .collections
        .get(&config.rotation.collection)
        .cloned()
        .unwrap_or_default();
    let current = state
        .current
        .as_deref()
        .and_then(|value| value.split_once('@'));
    let candidates =
        eligibility::evaluate(paths, &library, &approvals, &config, &entries, current)?;
    Ok((config, candidates, state))
}

pub fn choose(
    config: &RotationConfig,
    candidates: &[Candidate],
    state: &RotationState,
) -> Option<crate::rotation::collection::CollectionEntry> {
    let eligible: Vec<_> = candidates
        .iter()
        .filter(|candidate| candidate.eligibility == eligibility::Eligibility::Eligible)
        .map(|candidate| candidate.entry.clone())
        .collect();
    selection::select(&eligible, config.rotation.selection, state)
}

/// Executes one pinned package. `scheduled` requires the build-time gate.
pub fn run(
    paths: &RicekitPaths,
    spec: &str,
    scheduled: bool,
    dry_run: bool,
) -> Result<RotationExecution> {
    if process::is_root() {
        return Err(RiceKitError::Validation(
            "rotation must not run as root".into(),
        ));
    }
    if scheduled && !cfg!(feature = "unattended-rotation") {
        return Err(RiceKitError::Validation(
            "unattended rotation is unavailable in this build; real desktop verification is required".into(),
        ));
    }
    let confirmation = if scheduled { "scheduled" } else { "manual" };
    let library = Library::open(paths);
    let resolved = library.resolve(spec)?;
    let record = resolved.record.ok_or_else(|| {
        RiceKitError::Validation(format!("rice is not in the local library: {spec}"))
    })?;
    let approvals = Approvals::load(paths)?;
    if !approvals.is_approved(&record.id, &record.version, &record.content_hash) {
        return Err(RiceKitError::Validation(format!(
            "package is not approved for unattended rotation: {spec}"
        )));
    }
    let config = RotationConfig::load(paths)?;
    let prepared = apply::prepare_apply(&resolved.root, paths)?;
    if dry_run {
        let plan = apply::detailed_plan(&prepared, paths)?;
        return Ok(RotationExecution {
            selected: spec.to_string(),
            result: format!("dry run: {} operations", plan.operations.len()),
            core_transaction: None,
        });
    }

    let mut rotation_tx = RotationTransaction::begin(
        paths,
        confirmation,
        &config.rotation.collection,
        &format!("{:?}", config.rotation.selection),
    )?;
    rotation_tx.selected = Some(spec.to_string());
    rotation_tx.update(paths, RotationPhase::Selecting)?;
    test_hooks::wait_at("rotation_selected");

    let started = std::time::Instant::now();
    let previous = RotationState::load(paths)?.current.clone();
    let _lock = LibraryLock::acquire(paths)?;
    core_tx::ensure_no_pending(paths)?;
    rotation_tx.update(paths, RotationPhase::Applying)?;
    test_hooks::wait_at("rotation_applying");
    let _outcome = match apply::execute_apply(&prepared, paths) {
        Ok(outcome) => outcome,
        Err(error) => {
            let mut state = RotationState::load(paths)?;
            selection::record_failure(&mut state, &error.to_string());
            state.save(paths)?;
            rotation_tx.errors.push(error.to_string());
            rotation_tx.finish(paths, RotationPhase::Failed)?;
            let mut history = RotationHistory::load(paths)?;
            history.append(
                RotationRecord {
                    id: rotation_tx.id.clone(),
                    scheduled_at: now_rfc3339(),
                    executed_at: now_rfc3339(),
                    trigger: confirmation.to_string(),
                    collection: config.rotation.collection.clone(),
                    strategy: format!("{:?}", config.rotation.selection),
                    previous,
                    selected: Some(spec.to_string()),
                    content_hash: Some(record.content_hash.clone()),
                    core_transaction: None,
                    result: "FAILED".to_string(),
                    duration_ms: started.elapsed().as_millis() as u64,
                    failure_reason: error.to_string(),
                    recovery_result: String::new(),
                },
                config.limits.maximum_history_entries,
            );
            let _ = history.save(paths);
            return Err(error);
        }
    };

    let core_id = core_tx::list(paths)?
        .into_iter()
        .rev()
        .find(|tx| tx.target_rice.as_deref() == Some(&record.id))
        .map(|tx| tx.id);
    rotation_tx.core_transaction = core_id.clone();
    test_hooks::wait_at("rotation_committing");
    rotation_tx.update(paths, RotationPhase::Committing)?;

    let collections = Collections::load(paths)?;
    let entries: Vec<_> = collections
        .collections
        .get(&config.rotation.collection)
        .cloned()
        .unwrap_or_default();
    let mut state = RotationState::load(paths)?;
    if let Some(entry) = entries
        .iter()
        .find(|entry| entry.id == record.id && entry.version == record.version)
    {
        selection::commit_success(&mut state, &entries, entry);
    } else {
        state.current = Some(spec.to_string());
    }
    state.last_occurrence = Some(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            .to_string(),
    );
    state.save(paths)?;
    rotation_tx.finish(paths, RotationPhase::Committed)?;

    let mut history = RotationHistory::load(paths)?;
    history.append(
        RotationRecord {
            id: rotation_tx.id.clone(),
            scheduled_at: now_rfc3339(),
            executed_at: now_rfc3339(),
            trigger: confirmation.to_string(),
            collection: config.rotation.collection.clone(),
            strategy: format!("{:?}", config.rotation.selection),
            previous,
            selected: Some(spec.to_string()),
            content_hash: Some(record.content_hash.clone()),
            core_transaction: core_id.clone(),
            result: "SUCCESS".to_string(),
            duration_ms: started.elapsed().as_millis() as u64,
            failure_reason: String::new(),
            recovery_result: String::new(),
        },
        config.limits.maximum_history_entries,
    );
    history.save(paths)?;

    Ok(RotationExecution {
        selected: spec.to_string(),
        result: "SUCCESS".to_string(),
        core_transaction: core_id,
    })
}
