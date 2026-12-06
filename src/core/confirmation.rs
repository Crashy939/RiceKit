// SPDX-License-Identifier: GPL-3.0-or-later
//! Exact-plan confirmation binding (GUI-A004).
//!
//! The GUI never uses a confirmation flag as execution authority. A reviewed
//! plan is reduced to a deterministic fingerprint of the engine inputs that
//! matter to the operation. After the user confirms, the same fingerprint is
//! recomputed while holding the shared engine locks. Material changes reject
//! the confirmation before any file is touched.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::dependencies::{resolver as dependency_resolver, Dependencies};
use crate::error::{Result, RiceKitError};
use crate::library::Library;
use crate::system::filesystem::RicekitPaths;
use crate::system::metadata::{hash_bytes, hash_file};

use super::apply::{self, PreparedApply};
use super::backup;
use super::inventory::Inventory;
use super::planner::Plan;
use super::{state, transaction, LibraryLock};
use crate::rotation::{
    approval::Approvals, collection::Collections, config::RotationConfig, selection::RotationState,
};

pub const EXPIRED_MESSAGE: &str = "Application plan expired. The desktop configuration has changed since this plan was prepared. Review the updated plan before continuing.";

/// Immutable representation of an in-window reviewed operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewedPlan {
    pub id: String,
    pub operation: String,
    pub spec: String,
    pub fingerprint: String,
}

impl ReviewedPlan {
    pub fn apply(id: String, spec: String, fingerprint: String) -> Self {
        Self {
            id,
            operation: "apply".to_string(),
            spec,
            fingerprint,
        }
    }

    pub fn rollback(id: String, backup_id: String, fingerprint: String) -> Self {
        Self {
            id,
            operation: "rollback".to_string(),
            spec: backup_id,
            fingerprint,
        }
    }
}

fn session_digest() -> String {
    #[cfg(debug_assertions)]
    let test_observation = std::env::var_os("RICEKIT_TEST_SESSION_OBSERVATION_FILE")
        .map(|path| fs::read_to_string(path).unwrap_or_else(|error| format!("error:{error}")))
        .unwrap_or_default();
    #[cfg(not(debug_assertions))]
    let test_observation = String::new();
    format!(
        "instance={:?}|backend={:?}|display={:?}|config={:?}|test_observation={:?}",
        std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok(),
        std::env::var("GDK_BACKEND").ok(),
        std::env::var("WAYLAND_DISPLAY").ok(),
        std::env::var("XDG_CONFIG_HOME")
            .or_else(|_| std::env::var("HOME").map(|home| format!("{home}/.config")))
            .ok(),
        test_observation
    )
}

fn state_digest(paths: &RicekitPaths) -> String {
    let state = state::load(paths).unwrap_or_default();
    let active = state
        .active
        .as_ref()
        .map(|value| format!("{}@{}", value.rice_id, value.version))
        .unwrap_or_else(|| "none".to_string());
    let pending = transaction::pending(paths)
        .map(|items| {
            items
                .into_iter()
                .map(|tx| format!("{}:{:?}", tx.id, tx.phase))
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_else(|_| "unknown".to_string());
    format!(
        "active={active}|backup={:?}|declared={:?}|managed={:?}|pending={pending}",
        state.backup.as_ref().map(|value| &value.last_backup),
        state.declared_components,
        state.managed
    )
}

fn inventory_digest(paths: &RicekitPaths) -> String {
    let inventory = Inventory::load(paths).unwrap_or_default();
    inventory
        .entries
        .iter()
        .map(|entry| {
            format!(
                "{}:{}:{}:{}",
                entry.target,
                entry.rice_owner,
                entry.applied_hash.clone().unwrap_or_default(),
                entry.manually_modified
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn plan_digest(plan: &Plan) -> String {
    let operations = plan
        .operations
        .iter()
        .map(|operation| {
            let hash = match operation {
                super::planner::Operation::CreateFile { hash, .. }
                | super::planner::Operation::UpdateFile { hash, .. } => hash.as_str(),
                _ => "",
            };
            format!("{}:{}", operation.label(), hash)
        })
        .collect::<Vec<_>>()
        .join("|");
    format!(
        "from={:?}|to={:?}|ops=[{operations}]|warnings={:?}",
        plan.from_rice, plan.to_rice, plan.warnings
    )
}

/// Binds confirmation to the dependency observation used by the review.
///
/// The resolver is selected through the normal dependency abstraction.  In
/// ordinary builds this is the configured system backend; the mock backend is
/// available only to explicitly built integration/debug binaries.
fn dependency_digest(
    paths: &RicekitPaths,
    manifest: &crate::manifest::schema::Manifest,
) -> Result<String> {
    let dependencies = Dependencies::open(paths)?;
    let backend = dependencies.backend()?;
    let report = dependency_resolver::resolve(backend.as_ref(), manifest)?;
    Ok(serde_json::to_string(&report).unwrap_or_default())
}

fn destination_digest<I>(paths: &RicekitPaths, planned_targets: I) -> String
where
    I: IntoIterator<Item = String>,
{
    let state = state::load(paths).unwrap_or_default();
    let targets = state
        .managed
        .iter()
        .cloned()
        .chain(planned_targets)
        .collect::<BTreeSet<_>>();
    targets
        .iter()
        .map(|target| {
            let path = paths.config_home.join(target);
            format!("{target}={}", destination_entry_digest(&path))
        })
        .collect::<Vec<_>>()
        .join("|")
}

fn destination_entry_digest(path: &std::path::Path) -> String {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return "absent".to_string(),
        Err(error) => return format!("error:{error}"),
    };
    let mode = metadata.permissions().mode() & 0o7777;
    if metadata.file_type().is_symlink() {
        return format!("symlink:{mode:o}:{:?}", fs::read_link(path).ok());
    }
    if metadata.is_file() {
        let hash = hash_file(path).unwrap_or_else(|_| "unreadable".to_string());
        return format!("file:{mode:o}:{}:{hash}", metadata.len());
    }
    if metadata.is_dir() {
        return format!("directory:{mode:o}");
    }
    format!("other:{mode:o}")
}

fn finish(parts: &[String]) -> String {
    hash_bytes(parts.join("\n").as_bytes())
}

/// Fingerprint of the exact shared-engine apply plan shown to the user.
pub fn apply_fingerprint(
    paths: &RicekitPaths,
    spec: &str,
    content_hash: &str,
    prepared: &PreparedApply,
    plan: &Plan,
) -> Result<String> {
    let manifest = &prepared.manifest;
    let planned_targets = plan
        .operations
        .iter()
        .filter_map(|operation| match operation {
            super::planner::Operation::CreateFile { target, .. }
            | super::planner::Operation::UpdateFile { target, .. }
            | super::planner::Operation::RemoveManagedFile { target, .. }
            | super::planner::Operation::RestoreOriginalFile { target, .. }
            | super::planner::Operation::BackupFile { target, .. } => Some(target.clone()),
            _ => None,
        });
    let parts = vec![
        "apply-v1".to_string(),
        format!("spec={spec}"),
        format!(
            "package={}@{}:{}",
            manifest.rice.id, manifest.rice.version, content_hash
        ),
        format!(
            "components={:?}|required={:?}|optional={:?}",
            manifest.components.entries(),
            manifest.dependencies.required,
            manifest.dependencies.optional
        ),
        format!(
            "dependency_observation={}",
            dependency_digest(paths, manifest)?
        ),
        plan_digest(plan),
        state_digest(paths),
        inventory_digest(paths),
        destination_digest(paths, planned_targets),
        session_digest(),
    ];
    Ok(finish(&parts))
}

/// Fingerprint of the exact rollback target shown to the user.
pub fn rollback_fingerprint(paths: &RicekitPaths, backup_id: &str) -> Result<String> {
    let record = backup::load_backup(paths, backup_id)?;
    let files = record
        .metadata
        .files
        .iter()
        .map(|target| {
            let source = record.dir.join("dotfiles").join(target);
            format!("{}={}", target, hash_file(&source).unwrap_or_default())
        })
        .collect::<Vec<_>>()
        .join("|");
    let parts = vec![
        "rollback-v1".to_string(),
        format!("backup={backup_id}"),
        format!("rice={:?}", record.metadata.rice_id),
        files,
        state_digest(paths),
        inventory_digest(paths),
        destination_digest(paths, std::iter::empty()),
        session_digest(),
    ];
    Ok(finish(&parts))
}

fn reject(reviewed: &str, current: &str) -> RiceKitError {
    RiceKitError::StalePlan {
        reviewed: reviewed.to_string(),
        current: current.to_string(),
        message: EXPIRED_MESSAGE.to_string(),
    }
}

/// Revalidates a reviewed apply under the caller's shared engine locks.
pub fn validate_apply(
    paths: &RicekitPaths,
    reviewed: &ReviewedPlan,
    _lock: &LibraryLock,
) -> Result<()> {
    if reviewed.operation != "apply" {
        return Err(reject(&reviewed.fingerprint, "wrong operation type"));
    }
    let resolved = Library::open(paths).resolve(&reviewed.spec)?;
    let content_hash = resolved
        .record
        .as_ref()
        .map(|value| value.content_hash.clone())
        .unwrap_or_default();
    let prepared = apply::prepare_apply(&resolved.root, paths)?;
    let plan = apply::detailed_plan(&prepared, paths)?;
    let current = apply_fingerprint(paths, &reviewed.spec, &content_hash, &prepared, &plan)?;
    if current != reviewed.fingerprint {
        return Err(reject(&reviewed.fingerprint, &current));
    }
    Ok(())
}

/// Revalidates a reviewed rollback under the caller's shared engine locks.
pub fn validate_rollback(
    paths: &RicekitPaths,
    reviewed: &ReviewedPlan,
    backup_id: &str,
    _lock: &LibraryLock,
) -> Result<()> {
    if reviewed.operation != "rollback" || reviewed.spec != backup_id {
        return Err(reject(&reviewed.fingerprint, "wrong rollback target"));
    }
    let current = rollback_fingerprint(paths, backup_id)?;
    if current != reviewed.fingerprint {
        return Err(reject(&reviewed.fingerprint, &current));
    }
    Ok(())
}

/// Fingerprint for a manually reviewed rotation.  It binds the selected
/// package to the collection entry, approval, package contents, rotation
/// cursor and current desktop plan before the worker is allowed to mutate
/// anything.
pub fn manual_rotation_fingerprint(paths: &RicekitPaths, spec: &str) -> Result<String> {
    let library = Library::open(paths);
    let resolved = library.resolve(spec)?;
    let record = resolved.record.as_ref().ok_or_else(|| {
        RiceKitError::Validation(format!("rice is not in the local library: {spec}"))
    })?;
    let prepared = apply::prepare_apply(&resolved.root, paths)?;
    let plan = apply::detailed_plan(&prepared, paths)?;
    let config = RotationConfig::load(paths)?;
    let collections = Collections::load(paths)?;
    let approvals = Approvals::load(paths)?;
    let rotation_state = RotationState::load(paths)?;
    let collection = collections
        .collections
        .get(&config.rotation.collection)
        .cloned()
        .unwrap_or_default();
    let approval = approvals
        .entries
        .get(&Approvals::key(&record.id, &record.version))
        .cloned();
    let apply = apply_fingerprint(paths, spec, &record.content_hash, &prepared, &plan)?;
    Ok(finish(&[
        "manual-rotation-v1".to_string(),
        format!("spec={spec}"),
        format!("collection={:?}", config.rotation.collection),
        format!("selection={:?}", config.rotation.selection),
        format!("entries={collection:?}"),
        format!("approval={approval:?}"),
        format!("rotation_state={rotation_state:?}"),
        format!("apply={apply}"),
    ]))
}

/// Revalidates a manually reviewed rotation while the caller holds the
/// shared engine lock.
pub fn validate_manual_rotation(
    paths: &RicekitPaths,
    spec: &str,
    reviewed_fingerprint: &str,
    _lock: &LibraryLock,
) -> Result<()> {
    let current = manual_rotation_fingerprint(paths, spec)?;
    if current != reviewed_fingerprint {
        return Err(reject(reviewed_fingerprint, &current));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::transaction::Transaction;
    use std::fs;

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
    fn fingerprints_are_deterministic_and_change_with_state() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let first = rollback_fingerprint_missing_backup(&paths);
        let second = rollback_fingerprint_missing_backup(&paths);
        assert_eq!(first, second);
        let tx = Transaction::begin(
            &paths,
            transaction::OperationKind::Apply,
            Some("rice".into()),
            None,
        )
        .unwrap();
        tx.save_at(&paths).unwrap();
        let changed = rollback_fingerprint_missing_backup(&paths);
        assert_ne!(first, changed);
    }

    fn rollback_fingerprint_missing_backup(paths: &RicekitPaths) -> String {
        let parts = vec![
            "rollback-v1".to_string(),
            "backup=missing".to_string(),
            state_digest(paths),
            inventory_digest(paths),
            destination_digest(paths, std::iter::empty()),
            session_digest(),
        ];
        finish(&parts)
    }

    #[test]
    fn stale_plan_error_is_explicit() {
        let error = reject("old", "new");
        assert!(matches!(error, RiceKitError::StalePlan { .. }));
        assert!(error.to_string().contains("reviewed old"));
        assert!(error.to_string().contains(EXPIRED_MESSAGE));
    }

    #[test]
    fn destination_digest_tracks_planned_file_changes() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let target = paths.config_home.join("hypr/hyprland.lua");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "old\n").unwrap();
        let before = destination_digest(&paths, ["hypr/hyprland.lua".to_string()]);
        fs::write(&target, "new\n").unwrap();
        let after = destination_digest(&paths, ["hypr/hyprland.lua".to_string()]);
        assert_ne!(before, after);
    }

    #[cfg(unix)]
    #[test]
    fn destination_digest_tracks_permissions_and_symlink_substitution() {
        use std::os::unix::fs::symlink;

        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        let target = paths.config_home.join("hypr/hyprland.lua");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, "same\n").unwrap();
        let before = destination_digest(&paths, ["hypr/hyprland.lua".to_string()]);
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        let permission_changed = destination_digest(&paths, ["hypr/hyprland.lua".to_string()]);
        assert_ne!(before, permission_changed);
        fs::remove_file(&target).unwrap();
        let replacement = root.path().join("replacement");
        fs::write(&replacement, "same\n").unwrap();
        symlink(&replacement, &target).unwrap();
        let symlink_changed = destination_digest(&paths, ["hypr/hyprland.lua".to_string()]);
        assert_ne!(permission_changed, symlink_changed);
    }
}
