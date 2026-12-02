// SPDX-License-Identifier: GPL-3.0-or-later
//! Operation planning and application engine (FIX-001..007).

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{Result, RiceKitError};
use crate::manifest::{self, Manifest};
use crate::system::filesystem::{
    assert_no_symlink_ancestors, copy_file_atomic, prune_empty_dirs, RicekitPaths,
};

// VERIFY-011: re-check safety immediately before destructive writes.
use crate::system::metadata::{hash_bytes, FileMetadata};
use crate::system::test_hooks;

pub use crate::system::locking::StateLock as ApplyLock;

use super::backup;
use super::inventory::{Inventory, ManagedEntry, RestorePolicy};
use super::planner::{self, Operation, Plan};
use super::reconciliation;
use super::recovery;
use super::state::{self, AppState};
use super::transaction::{self, OperationKind, Phase, Transaction};

/// A single file that will be written by an apply operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedFile {
    pub source: PathBuf,
    pub relative: PathBuf,
}

/// Legacy plan kept for API compatibility with v0.1.0 callers.
#[derive(Debug, Clone)]
pub struct OperationPlan {
    pub rice_id: String,
    pub rice_name: String,
    pub rice_root: PathBuf,
    pub files: Vec<PlannedFile>,
    pub components: Vec<(String, String)>,
    pub targets: Vec<String>,
    pub warnings: Vec<String>,
}

impl OperationPlan {
    pub fn relative_strings(&self) -> Vec<String> {
        self.files
            .iter()
            .map(|file| file.relative.to_string_lossy().into_owned())
            .collect()
    }

    pub fn destination(&self, paths: &RicekitPaths, file: &PlannedFile) -> PathBuf {
        paths.config_home.join(&file.relative)
    }
}

/// Everything needed to execute an apply after the checks have passed.
#[derive(Debug, Clone)]
pub struct PreparedApply {
    pub manifest: Manifest,
    pub rice_root: PathBuf,
    pub plan: OperationPlan,
    pub validation: manifest::ValidationReport,
    pub compatibility_warnings: Vec<String>,
    pub optional_missing: Vec<String>,
}

/// Result of runtime activation verification (FIX-004).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeVerificationStatus {
    Verified,
    Failed,
    Unverified,
    NotApplicable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeVerification {
    pub status: RuntimeVerificationStatus,
    pub details: Vec<String>,
}

impl RuntimeVerification {
    fn unverified(reason: &str) -> Self {
        Self {
            status: RuntimeVerificationStatus::Unverified,
            details: vec![reason.to_string()],
        }
    }
}

/// Result of a successful apply. File writes and verified compositor
/// activation are reported separately; they are not the same claim.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyOutcome {
    pub rice_id: String,
    pub backup_id: String,
    pub files_applied: usize,
    pub reload_warnings: Vec<String>,
    pub runtime_verification: RuntimeVerification,
}

/// Builds the legacy plan by expanding dotfile sources into individual files.
pub fn build_plan(
    manifest: &Manifest,
    rice_root: &Path,
    paths: &RicekitPaths,
) -> Result<OperationPlan> {
    let files = planner::expand_files(manifest, rice_root)?;
    let warnings = Vec::new();
    let mut targets = Vec::new();
    for dotfile in &manifest.dotfiles {
        if !targets.contains(&dotfile.target) {
            targets.push(dotfile.target.clone());
        }
    }
    for file in &files {
        let destination = paths.config_home.join(&file.1);
        assert_no_symlink_ancestors(&destination, &paths.config_home)?;
    }
    let planned: Vec<PlannedFile> = files
        .into_iter()
        .map(|(source, relative)| PlannedFile { source, relative })
        .collect();
    let mut components = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (slot, name) in manifest.components.entries() {
        if seen.insert(name.clone()) {
            components.push((slot, name));
        }
    }
    Ok(OperationPlan {
        rice_id: manifest.rice.id.clone(),
        rice_name: manifest.rice.name.clone(),
        rice_root: rice_root.to_path_buf(),
        files: planned,
        components,
        targets,
        warnings,
    })
}

/// Converts slot -> component state into the name-keyed map used by the
/// component reconciliation planner.
pub fn previous_component_names(declared: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    declared
        .iter()
        .map(|(slot, name)| (name.clone(), slot.clone()))
        .collect()
}

/// Runs all checks and builds the plan without touching the system.
pub fn prepare_apply(rice_dir: &Path, paths: &RicekitPaths) -> Result<PreparedApply> {
    let (rice_root, manifest) = manifest::load_rice(rice_dir)?;
    let validation = manifest::validate_manifest(&manifest, &rice_root)?;
    let compatibility_warnings = manifest::validator::check_compatibility(&manifest)?;
    // FIX-002: reject a legacy/ambiguous configuration before any file is
    // written. Offline planning is unaffected because no session exists.
    crate::adapters::hyprland::check_rice_compatibility(&manifest, &rice_root)?;
    let optional_missing = manifest::validator::check_dependencies(&manifest)?;
    let plan = build_plan(&manifest, &rice_root, paths)?;
    Ok(PreparedApply {
        manifest,
        rice_root,
        plan,
        validation,
        compatibility_warnings,
        optional_missing,
    })
}

/// Legacy plan description retained for compatibility.
pub fn describe_plan(plan: &OperationPlan, dry_run: bool) -> String {
    let mut output = String::new();
    output.push_str(&format!(
        "Applying {}{}\n\n",
        plan.rice_name,
        if dry_run { " (dry run)" } else { "" }
    ));
    output.push_str("[CHECK] Validating manifest\n[CHECK] Checking compatibility\n[CHECK] Checking dependencies\n\n");
    output.push_str("Planned operations:\n\n  Backup current configuration\n");
    for (_, name) in &plan.components {
        if let Some(adapter) = crate::adapters::get(name) {
            output.push_str(&format!(
                "  Apply {} configuration\n",
                adapter.display_name()
            ));
        }
    }
    output.push_str("  Reload managed components\n");
    if dry_run {
        output.push_str("\nNo files were modified.\n");
    }
    output
}

/// Builds and renders the detailed plan shared by dry-run and execution.
pub fn detailed_plan(prepared: &PreparedApply, paths: &RicekitPaths) -> Result<Plan> {
    transaction::ensure_no_pending(paths)?;
    state::ensure_migrated(paths)?;
    let state = state::load(paths)?;
    let mut inventory = Inventory::load(paths)?;
    inventory.detect_manual_changes(paths);
    let backup_id = transaction::unique_id();
    if paths.backups_dir().join(&backup_id).exists() {
        return Err(RiceKitError::Backup("backup id collision".into()));
    }
    let backup_dir = paths.backups_dir().join(&backup_id);
    planner::build_apply_plan(
        &prepared.manifest,
        &prepared.rice_root,
        paths,
        &state,
        &inventory,
        Some(&backup_dir),
    )
}

/// Applies a prepared rice. Every failure after the backup is rolled back.
pub fn execute_apply(prepared: &PreparedApply, paths: &RicekitPaths) -> Result<ApplyOutcome> {
    transaction::ensure_no_pending(paths)?;
    state::ensure_migrated(paths)?;

    let confirmed = state::load(paths)?;
    let mut inventory = Inventory::load(paths)?;
    let conflicts = inventory.detect_manual_changes(paths);
    if !conflicts.is_empty() {
        inventory.save(paths)?;
        return Err(RiceKitError::Validation(format!(
            "refusing to overwrite manually modified files: {}. Resolve them before applying.",
            conflicts.join(", ")
        )));
    }

    let backup_id = transaction::unique_id();
    if paths.backups_dir().join(&backup_id).exists() {
        return Err(RiceKitError::Backup("backup id collision".into()));
    }
    let backup_dir = paths.backups_dir().join(&backup_id);
    let plan = planner::build_apply_plan(
        &prepared.manifest,
        &prepared.rice_root,
        paths,
        &confirmed,
        &inventory,
        Some(&backup_dir),
    )?;

    // Plan component actions against the files currently on disk, before this
    // operation modifies anything. The same shared planner produced the
    // operations shown to the user.
    let previous_components = previous_component_names(&confirmed.declared_components);
    let components = reconciliation::reconcile_effective(
        paths,
        &prepared.manifest,
        &prepared.rice_root,
        &previous_components,
        &confirmed.managed,
        &prepared.plan.components,
    )?;
    // An unmanaged process with the same name cannot be adopted or signalled.
    // Refuse before any file is written so the desktop is left untouched.
    if !components.conflicts.is_empty() {
        return Err(RiceKitError::Validation(format!(
            "refusing to manage components with unresolved ownership: {}",
            components.conflicts.join(", ")
        )));
    }

    let mut transaction = Transaction::begin(
        paths,
        OperationKind::Apply,
        Some(prepared.manifest.rice.id.clone()),
        Some(confirmed.snapshot()),
    )?;
    transaction.backup_id = Some(backup_id.clone());
    transaction.plan = plan
        .operations
        .iter()
        .map(|operation| transaction::OperationRecord {
            kind: format!("{operation:?}"),
            path: operation.label(),
            reason: "generated by central planner".into(),
        })
        .collect();
    transaction.components_target = prepared
        .plan
        .components
        .iter()
        .cloned()
        .collect::<BTreeMap<_, _>>();
    transaction.save_at(paths)?;

    transaction.advance(paths, Phase::BackingUp)?;
    // The backup must also cover files that the plan will remove or restore.
    let mut backup_plan = prepared.plan.clone();
    for operation in &plan.operations {
        if let Operation::RemoveManagedFile { target, .. }
        | Operation::RestoreOriginalFile { target, .. } = operation
        {
            backup_plan.files.push(PlannedFile {
                source: prepared.rice_root.clone(),
                relative: PathBuf::from(target),
            });
        }
    }
    let record = match backup::create_backup_with_id(
        &backup_plan,
        paths,
        Some(&prepared.manifest.rice.id),
        backup_id.clone(),
    ) {
        Ok(record) => record,
        Err(error) => {
            let _ = transaction.add_error(paths, error.to_string());
            let _ = transaction.finish(paths, Phase::Aborted, "failed");
            return Err(RiceKitError::Apply(format!(
                "{error}\nNo files were modified."
            )));
        }
    };
    transaction.advance(paths, Phase::BackupComplete)?;

    let staging = match tempfile::Builder::new()
        .prefix("apply-")
        .tempdir_in(paths.temporary_dir())
    {
        Ok(directory) => directory,
        Err(error) => return fail_apply(&mut transaction, paths, error.into(), None),
    };

    test_hooks::wait_at("before_files");
    if let Err(error) = stage_files(&plan, staging.path()) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }
    // Bound the TOCTOU window: a source that changed after validation is
    // rejected before any destination is touched.
    if let Err(error) = verify_staged_hashes(&plan, staging.path()) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }
    transaction.advance(paths, Phase::ApplyingFiles)?;
    let mut applied = BTreeMap::new();
    if let Err(error) = execute_file_operations(
        &plan,
        paths,
        staging.path(),
        &inventory,
        &mut transaction,
        &mut applied,
    ) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }

    transaction.advance(paths, Phase::ActivatingComponents)?;
    test_hooks::wait_at("during_components");
    let actions = reconciliation::apply_actions(&components);
    let warnings = actions.warnings;
    // Any failed lifecycle action is a failed activation: the requested
    // desktop was not reached, so the transaction must roll back instead of
    // being committed as a success.
    if !actions.failed.is_empty() {
        return fail_apply(
            &mut transaction,
            paths,
            RiceKitError::Apply(format!(
                "component activation failed: {}",
                actions.failed.join(", ")
            )),
            Some(&record),
        );
    }
    // A reload that terminated the service is not a successful activation.
    // Give the process a brief settling window, then require the verified
    // identity to still be alive.
    std::thread::sleep(std::time::Duration::from_millis(500));
    for name in &components.reload {
        let Some(adapter) = crate::adapters::get(name) else {
            continue;
        };
        if adapter.kind() == crate::adapters::ComponentKind::PersistentService
            && !crate::system::process::managed_pid_running(paths, name)
        {
            let _ = crate::system::process::reconcile_stale(paths, name);
            return fail_apply(
                &mut transaction,
                paths,
                RiceKitError::Apply(format!(
                    "managed component {name} exited during reload verification"
                )),
                Some(&record),
            );
        }
    }
    // A process that exits shortly after a successful spawn is not a
    // verified activation. Fail before committing a desktop transaction.
    std::thread::sleep(std::time::Duration::from_millis(1500));
    for name in components.start.iter().chain(components.restart.iter()) {
        if !crate::system::process::managed_pid_running(paths, name) {
            let _ = crate::system::process::reconcile_stale(paths, name);
            return fail_apply(
                &mut transaction,
                paths,
                RiceKitError::Apply(format!(
                    "managed component {name} exited during startup verification"
                )),
                Some(&record),
            );
        }
    }

    transaction.advance(paths, Phase::Verifying)?;
    if let Err(error) = verify_files(&plan, staging.path(), paths) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }
    // FIX-004: a successful file transaction and reload exit code are not
    // sufficient evidence of compositor activation.
    if let Err(error) = crate::system::faults::fault("BEFORE_RUNTIME_VERIFICATION") {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }
    let runtime_verification = match verify_runtime_activation(&prepared.manifest) {
        Ok(result) => result,
        Err(error) => return fail_apply(&mut transaction, paths, error, Some(&record)),
    };

    transaction.advance(paths, Phase::Committing)?;
    let next_state = AppState::after_apply(
        &prepared.manifest.rice.id,
        &prepared.manifest.rice.name,
        &prepared.manifest.rice.version,
        &backup_id,
        &prepared.plan.components,
        plan_file_targets(&plan),
    );
    let mut next_state = next_state;
    next_state.last_transaction = Some(transaction.id.clone());
    test_hooks::wait_at("before_state");
    if let Err(error) = state::save(paths, &next_state) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }

    let tx_id = transaction.id.clone();
    for (target, entry) in applied {
        inventory.upsert(entry_for(
            target,
            entry,
            &tx_id,
            &prepared.manifest.rice.id,
            &backup_id,
        ));
    }
    for operation in &plan.operations {
        if let Operation::RemoveManagedFile { target, .. } = operation {
            inventory.remove(target);
        }
    }
    if let Err(error) = inventory.save(paths) {
        return fail_apply(&mut transaction, paths, error, Some(&record));
    }
    test_hooks::wait_at("before_commit");
    crate::system::faults::fault("BEFORE_TRANSACTION_COMMIT")?;
    if let Err(error) = transaction.finish(paths, Phase::Committed, "success") {
        let _ = recovery::recover_all(paths, false);
        return Err(error);
    }

    Ok(ApplyOutcome {
        rice_id: prepared.manifest.rice.id.clone(),
        backup_id,
        files_applied: plan.summary.created + plan.summary.updated,
        reload_warnings: warnings,
        runtime_verification,
    })
}

/// Identifies the backup a `RestoreOriginalFile` source came from.
fn restore_source_backup_id(paths: &RicekitPaths, from: &Path) -> Option<String> {
    from.strip_prefix(paths.backups_dir())
        .ok()?
        .components()
        .next()
        .and_then(|component| component.as_os_str().to_str())
        .map(str::to_string)
}

fn entry_for(
    target: String,
    metadata: FileMetadata,
    tx_id: &str,
    rice_id: &str,
    backup_id: &str,
) -> ManagedEntry {
    let applied_hash = metadata.sha256.clone();
    let preexisting = metadata.preexisting;
    ManagedEntry {
        target,
        rice_owner: rice_id.to_string(),
        transaction_id: tx_id.to_string(),
        preexisting,
        metadata,
        restore_policy: if preexisting {
            RestorePolicy::RestoreOriginal
        } else {
            RestorePolicy::RemoveIfCreated
        },
        backup_id: Some(backup_id.to_string()),
        applied_hash,
        manually_modified: false,
    }
}

fn plan_file_targets(plan: &Plan) -> Vec<String> {
    plan.operations
        .iter()
        .filter_map(|op| match op {
            Operation::CreateFile { target, .. }
            | Operation::UpdateFile { target, .. }
            | Operation::RestoreOriginalFile { target, .. } => Some(target.clone()),
            _ => None,
        })
        .collect()
}

fn stage_files(plan: &Plan, staging: &Path) -> Result<()> {
    for operation in &plan.operations {
        let (source, target) = match operation {
            Operation::CreateFile { source, target, .. }
            | Operation::UpdateFile { source, target, .. } => (source, target),
            _ => continue,
        };
        copy_file_atomic(source, &staging.join(target))?;
    }
    Ok(())
}

fn execute_file_operations(
    plan: &Plan,
    paths: &RicekitPaths,
    staging: &Path,
    inventory: &Inventory,
    transaction: &mut Transaction,
    applied: &mut BTreeMap<String, FileMetadata>,
) -> Result<()> {
    let mut completed = 0usize;
    for operation in &plan.operations {
        match operation {
            Operation::CreateFile { target, hash, .. }
            | Operation::UpdateFile { target, hash, .. } => {
                let key = operation.label();
                transaction.mark_started(paths, &key);
                let destination = paths.config_home.join(target);
                assert_no_symlink_ancestors(&destination, &paths.config_home)?;
                let previous = if destination.is_file() {
                    // Preserve the original ownership flag recorded by the
                    // inventory; an update must not turn a RiceKit-created
                    // file into a "pre-existing" one.
                    let preexisting = inventory
                        .by_target()
                        .get(target.as_str())
                        .map(|entry| entry.preexisting)
                        .unwrap_or(true);
                    Some(FileMetadata::capture(&destination, preexisting)?)
                } else {
                    None
                };
                copy_file_atomic(&staging.join(target), &destination)?;
                let mut metadata = if let Some(previous) = previous {
                    previous.restore_to(&destination)?;
                    previous
                } else {
                    fs::set_permissions(
                        &destination,
                        std::fs::Permissions::from_mode(FileMetadata::secure_mode_for_new_file()),
                    )?;
                    FileMetadata::capture(&destination, false)?
                };
                metadata.sha256 = Some(hash.clone());
                applied.insert(target.clone(), metadata);
                transaction.mark_completed(paths, &key);
            }
            Operation::RemoveManagedFile { target, .. } => {
                let key = operation.label();
                transaction.mark_started(paths, &key);
                let destination = paths.config_home.join(target);
                assert_no_symlink_ancestors(&destination, &paths.config_home)?;
                fs::remove_file(&destination)?;
                if let Some(parent) = destination.parent() {
                    prune_empty_dirs(parent, &paths.config_home)?;
                }
                transaction.mark_completed(paths, &key);
            }
            Operation::RestoreOriginalFile { target, from } => {
                let key = operation.label();
                transaction.mark_started(paths, &key);
                let destination = paths.config_home.join(target);
                assert_no_symlink_ancestors(&destination, &paths.config_home)?;
                copy_file_atomic(from, &destination)?;
                // `from` belongs to the backup recorded when the file was
                // first adopted. Metadata from the current transaction's
                // backup describes different bytes and would record a hash
                // that does not match the restored original.
                let origin = restore_source_backup_id(paths, from).ok_or_else(|| {
                    RiceKitError::Apply(format!(
                        "cannot restore original {target}: backup origin is unknown"
                    ))
                })?;
                if let Some(metadata) = backup::metadata_for(paths, &origin, target)? {
                    metadata.restore_to(&destination)?;
                    applied.insert(target.clone(), metadata);
                } else {
                    let mut metadata = FileMetadata::capture(&destination, true)?;
                    metadata.sha256 = Some(crate::system::metadata::hash_file(&destination)?);
                    applied.insert(target.clone(), metadata);
                }
                transaction.mark_completed(paths, &key);
            }
            Operation::BackupFile { .. } | Operation::CheckDependency { .. } => {}
            Operation::ReportConflict { target, reason } => {
                return Err(RiceKitError::Validation(format!(
                    "conflict at {target}: {reason}"
                )));
            }
            Operation::CreateDirectory { .. }
            | Operation::RemoveEmptyManagedDirectory { .. }
            | Operation::ReloadComponent { .. }
            | Operation::StopComponent { .. }
            | Operation::StartComponent { .. }
            | Operation::KeepComponent { .. } => {}
        }
        completed += 1;
        test_hooks::wait_at_operation("file", completed);
        if completed == 1 {
            test_hooks::wait_at("after_first_file");
        }
        if completed.is_multiple_of(500) {
            transaction.flush(paths)?;
        }
    }
    transaction.flush(paths)?;
    Ok(())
}

fn verify_staged_hashes(plan: &Plan, staging: &Path) -> Result<()> {
    for operation in &plan.operations {
        let (target, hash) = match operation {
            Operation::CreateFile { target, hash, .. }
            | Operation::UpdateFile { target, hash, .. } => (target, hash),
            _ => continue,
        };
        let staged = fs::read(staging.join(target))?;
        if hash_bytes(&staged) != *hash {
            return Err(RiceKitError::Validation(format!(
                "source changed between validation and staging: {target}"
            )));
        }
    }
    Ok(())
}

fn verify_files(plan: &Plan, staging: &Path, paths: &RicekitPaths) -> Result<()> {
    for operation in &plan.operations {
        let (target, hash) = match operation {
            Operation::CreateFile { target, hash, .. }
            | Operation::UpdateFile { target, hash, .. } => (target, hash),
            _ => continue,
        };
        let staged = fs::read(staging.join(target))?;
        if hash_bytes(&staged) != *hash {
            return Err(RiceKitError::Apply(format!(
                "staged hash mismatch: {target}"
            )));
        }
        let installed = fs::read(paths.config_home.join(target))?;
        if hash_bytes(&installed) != *hash {
            return Err(RiceKitError::Apply(format!(
                "verification failed: {target}"
            )));
        }
    }
    Ok(())
}

/// Verifies declared runtime values against the active compositor.
///
/// Packages without explicit runtime assertions are reported as unverified;
/// offline operations are `NotApplicable`. Values are never injected with
/// `hyprctl eval`, and Lua source text is never executed or scanned for
/// arbitrary behavior.
fn verify_runtime_activation(manifest: &Manifest) -> Result<RuntimeVerification> {
    let expected = match manifest
        .compatibility
        .hyprland
        .as_ref()
        .and_then(|value| value.runtime.as_ref())
    {
        Some(value) => value,
        None => {
            return Ok(RuntimeVerification::unverified(
                "no deterministic runtime assertions were declared; file application only",
            ))
        }
    };
    if crate::adapters::hyprland::effective_config().is_none() {
        return Ok(RuntimeVerification {
            status: RuntimeVerificationStatus::NotApplicable,
            details: vec!["no active Hyprland session; activation cannot be verified".into()],
        });
    }
    let snapshot = crate::adapters::hyprland::runtime_snapshot().map_err(|error| {
        RiceKitError::Apply(format!("runtime verification query failed: {error}"))
    })?;
    let mut mismatches = Vec::new();
    let mut check = |name: &str, expected: Option<i64>, actual: Option<i64>| {
        if let Some(expected) = expected {
            match actual {
                Some(actual) if actual == expected => {}
                Some(actual) => mismatches.push(format!(
                    "{name}: expected {expected}, active compositor reports {actual}"
                )),
                None => mismatches.push(format!("{name}: expected {expected}, query unavailable")),
            }
        }
    };
    check("gaps_in", expected.gaps_in, snapshot.gaps_in);
    check("gaps_out", expected.gaps_out, snapshot.gaps_out);
    check("border_size", expected.border_size, snapshot.border_size);
    if !snapshot.config_errors.is_empty() {
        mismatches.push(format!(
            "compositor configuration errors: {}",
            snapshot.config_errors.join(" | ")
        ));
    }
    if mismatches.is_empty() {
        Ok(RuntimeVerification {
            status: RuntimeVerificationStatus::Verified,
            details: vec![format!(
                "instance {:?}: runtime values match declared expectations",
                snapshot.instance
            )],
        })
    } else {
        Err(RiceKitError::Apply(format!(
            "Runtime activation verification failed: {}. Automatic rollback will be attempted.",
            mismatches.join("; ")
        )))
    }
}

fn fail_apply(
    transaction: &mut Transaction,
    paths: &RicekitPaths,
    error: RiceKitError,
    record: Option<&backup::BackupRecord>,
) -> Result<ApplyOutcome> {
    let _ = transaction.add_error(paths, error.to_string());
    let recovery_plan = recovery::plan_for(transaction);
    match recovery::execute(paths, transaction, &recovery_plan) {
        Ok(outcome) => Err(RiceKitError::Apply(format!(
            "{error}\nAutomatic rollback completed: {} restored, {} removed. Transaction {} marked rolled_back.",
            outcome.files_restored, outcome.files_removed, transaction.id
        ))),
        Err(rollback_error) => {
            let location = record
                .map(|record| record.dir.display().to_string())
                .unwrap_or_else(|| "unknown".to_string());
            Err(RiceKitError::Apply(format!(
                "{error}\nAutomatic rollback FAILED: {rollback_error}\nRestore manually from: {location}"
            )))
        }
    }
}

/// Small helper used by tests and by the CLI when summarizing a transaction.
pub fn serialize_outcome(outcome: &ApplyOutcome) -> Result<String> {
    #[derive(Serialize)]
    struct Summary<'a> {
        rice_id: &'a str,
        backup_id: &'a str,
        files_applied: usize,
    }
    Ok(toml::to_string(&Summary {
        rice_id: &outcome.rice_id,
        backup_id: &outcome.backup_id,
        files_applied: outcome.files_applied,
    })?)
}

#[cfg(test)]
mod component_tests {
    use super::*;

    #[test]
    fn obsolete_component_is_planned_for_stop() {
        let mut declared = BTreeMap::new();
        declared.insert("bar".to_string(), "waybar".to_string());
        declared.insert("compositor".to_string(), "hyprland".to_string());
        let previous = previous_component_names(&declared);
        assert_eq!(previous.get("waybar").map(String::as_str), Some("bar"));
        let plan =
            reconciliation::reconcile(&previous, &[("compositor".into(), "hyprland".into())]);
        assert!(plan.stop.contains(&"waybar".to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_expands_directories() {
        let rice = tempfile::tempdir().unwrap();
        let config = tempfile::tempdir().unwrap();
        let source = rice.path().join("dotfiles/waybar");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("config"), b"a").unwrap();
        fs::write(source.join("style.css"), b"b").unwrap();
        let paths = RicekitPaths::new(
            config.path().to_path_buf(),
            config.path().to_path_buf(),
            config.path().to_path_buf(),
            config.path().to_path_buf(),
        );
        let manifest = crate::manifest::parser::parse_str(
            r#"
schema_version = 1
[rice]
id = "test-rice"
name = "Test Rice"
version = "1.0.0"
author = "Tester"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[components]
bar = "waybar"
[[dotfiles]]
source = "dotfiles/waybar"
target = "waybar"
"#,
        )
        .unwrap();
        let plan = build_plan(&manifest, rice.path(), &paths).unwrap();
        assert_eq!(plan.files.len(), 2);
        assert_eq!(plan.files[0].relative, PathBuf::from("waybar/config"));
        assert_eq!(plan.files[1].relative, PathBuf::from("waybar/style.css"));
        assert!(describe_plan(&plan, true).contains("Apply Waybar configuration"));
    }

    #[test]
    fn restored_original_metadata_comes_from_source_backup() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        let target = paths.config_home.join("waybar/config");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "original\n").unwrap();
        let record =
            backup::backup_managed(&paths, &["waybar/config".to_string()], Some("rice")).unwrap();
        fs::write(&target, "changed\n").unwrap();

        let source = paths
            .backups_dir()
            .join(&record.id)
            .join("dotfiles/waybar/config");
        let origin = restore_source_backup_id(&paths, &source).unwrap();
        assert_eq!(origin, record.id);
        let metadata = backup::metadata_for(&paths, &origin, "waybar/config")
            .unwrap()
            .unwrap();
        assert_eq!(
            metadata.sha256.as_deref(),
            Some(
                crate::system::metadata::hash_file(&source)
                    .unwrap()
                    .as_str()
            )
        );
    }
}
