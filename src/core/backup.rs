// SPDX-License-Identifier: GPL-3.0-or-later
//! Backup creation, listing and restoration.
//!
//! A backup stores both the files that existed before an apply and the full
//! list of files the apply was going to manage. Rollback uses the first set
//! to restore original content and the second set to delete files that did
//! not exist before, which makes switching between rices reversible.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{
    assert_no_symlink_ancestors, atomic_write_durable, copy_file_atomic, now_rfc3339,
    prune_empty_dirs, remove_file_if_exists, safe_relative_path, RicekitPaths,
};
use crate::system::metadata::FileMetadata;
use crate::system::test_hooks;

use super::apply::OperationPlan;

/// Schema version of `metadata.toml` inside a backup.
pub const BACKUP_SCHEMA_VERSION: u32 = 1;

/// Sidecar file with permissions, ownership and hashes of backed-up files.
const METADATA_SIDECAR: &str = "file-metadata.toml";

/// Metadata stored with each backup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMetadata {
    pub schema_version: u32,
    pub created_at: String,
    #[serde(default)]
    pub rice_id: Option<String>,
    #[serde(default)]
    pub components: Vec<String>,
    /// All paths the operation intended to manage.
    #[serde(default)]
    pub planned: Vec<String>,
    /// Subset of `planned` that existed before the operation.
    #[serde(default)]
    pub files: Vec<String>,
}

/// A backup together with its location on disk.
#[derive(Debug, Clone)]
pub struct BackupRecord {
    pub id: String,
    pub dir: PathBuf,
    pub metadata: BackupMetadata,
}

/// Counts returned by a successful restore.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RestoreStats {
    pub restored: usize,
    pub removed: usize,
}

/// Creates a backup for an operation plan.
pub fn create_backup(
    plan: &OperationPlan,
    paths: &RicekitPaths,
    rice_id: Option<&str>,
) -> Result<BackupRecord> {
    create_backup_with_id(plan, paths, rice_id, super::transaction::unique_id())
}

/// Creates a backup with an id reserved earlier by the operation plan.
pub fn create_backup_with_id(
    plan: &OperationPlan,
    paths: &RicekitPaths,
    rice_id: Option<&str>,
    id: String,
) -> Result<BackupRecord> {
    let components: Vec<String> = plan
        .components
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    write_backup(
        paths,
        plan.relative_strings(),
        components,
        rice_id,
        Some(id),
    )
}

/// Creates a standalone backup of the files managed by the active rice.
pub fn backup_managed(
    paths: &RicekitPaths,
    managed: &[String],
    rice_id: Option<&str>,
) -> Result<BackupRecord> {
    let existing: Vec<String> = managed
        .iter()
        .filter(|relative| {
            recorded_path(relative)
                .map(|path| paths.config_home.join(path).is_file())
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    write_backup(paths, existing, Vec::new(), rice_id, None)
}

fn write_backup(
    paths: &RicekitPaths,
    planned: Vec<String>,
    components: Vec<String>,
    rice_id: Option<&str>,
    reserved_id: Option<String>,
) -> Result<BackupRecord> {
    let id = reserved_id.unwrap_or_else(super::transaction::unique_id);
    if paths.backups_dir().join(&id).exists() {
        return Err(RiceKitError::backup(
            "backup id collision; refusing to overwrite",
        ));
    }
    let dir = paths.backups_dir().join(&id);
    let dotfiles = dir.join("dotfiles");
    fs::create_dir_all(&dotfiles)?;

    let mut files = Vec::new();
    let mut metadata_map: std::collections::BTreeMap<String, FileMetadata> =
        std::collections::BTreeMap::new();
    for raw in &planned {
        test_hooks::wait_at("backup_in_progress");
        let relative = recorded_path(raw)?;
        let target = paths.config_home.join(&relative);
        assert_no_symlink_ancestors(&target, &paths.config_home)?;
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.is_file() => {
                let recorded = FileMetadata::capture(&target, true)?;
                copy_file_atomic(&target, &dotfiles.join(&relative))?;
                metadata_map.insert(raw.clone(), recorded);
                files.push(raw.clone());
                tracing::debug!(path = %target.display(), "backed up file");
            }
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(RiceKitError::security(format!(
                    "refusing to back up a symbolic link: {}",
                    target.display()
                )));
            }
            Ok(_) => {
                return Err(RiceKitError::backup(format!(
                    "expected a regular file at {}, found something else",
                    target.display()
                )));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }

    let metadata = BackupMetadata {
        schema_version: BACKUP_SCHEMA_VERSION,
        created_at: now_rfc3339(),
        rice_id: rice_id.map(str::to_string),
        components,
        planned,
        files,
    };
    let contents = toml::to_string_pretty(&metadata)?;
    atomic_write_durable(&dir.join("metadata.toml"), contents.as_bytes())?;
    if !metadata_map.is_empty() {
        let sidecar = toml::to_string_pretty(&metadata_map)?;
        atomic_write_durable(&dir.join(METADATA_SIDECAR), sidecar.as_bytes())?;
    }
    crate::system::metadata::sync_directory(&dir)?;
    test_hooks::wait_at("backup_complete");

    Ok(BackupRecord { id, dir, metadata })
}

/// Lists existing backups, newest first.
pub fn list_backups(paths: &RicekitPaths) -> Result<Vec<BackupRecord>> {
    let mut backups = Vec::new();
    let entries = match fs::read_dir(paths.backups_dir()) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(backups),
        Err(error) => return Err(error.into()),
    };
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let metadata_path = path.join("metadata.toml");
        if !metadata_path.is_file() {
            continue;
        }
        let contents = fs::read_to_string(&metadata_path)?;
        let metadata: BackupMetadata = toml::from_str(&contents).map_err(|error| {
            RiceKitError::backup(format!(
                "invalid backup metadata in {}: {error}",
                metadata_path.display()
            ))
        })?;
        let id = entry.file_name().to_string_lossy().into_owned();
        backups.push(BackupRecord {
            id,
            dir: path,
            metadata,
        });
    }
    backups.sort_by(|left, right| right.id.cmp(&left.id));
    Ok(backups)
}

/// Loads one backup by id.
pub fn load_backup(paths: &RicekitPaths, id: &str) -> Result<BackupRecord> {
    let safe = safe_relative_path(id)
        .map_err(|_| RiceKitError::backup(format!("invalid backup id: {id}")))?;
    if safe.components().count() != 1 {
        return Err(RiceKitError::backup(format!("invalid backup id: {id}")));
    }
    let dir = paths.backups_dir().join(safe);
    let metadata_path = dir.join("metadata.toml");
    if !metadata_path.is_file() {
        return Err(RiceKitError::backup(format!("backup not found: {id}")));
    }
    let contents = fs::read_to_string(&metadata_path)?;
    let metadata: BackupMetadata = toml::from_str(&contents).map_err(|error| {
        RiceKitError::backup(format!(
            "invalid backup metadata in {}: {error}",
            metadata_path.display()
        ))
    })?;
    Ok(BackupRecord {
        id: id.to_string(),
        dir,
        metadata,
    })
}

/// Restores a backup: original files are copied back and files created by the
/// operation are removed.
pub fn restore_backup(record: &BackupRecord, paths: &RicekitPaths) -> Result<RestoreStats> {
    let mut stats = RestoreStats::default();
    let backed_up: BTreeSet<String> = record.metadata.files.iter().cloned().collect();
    let metadata_map = load_metadata_sidecar(record)?;

    // Remove files that did not exist before the operation.
    for raw in &record.metadata.planned {
        if backed_up.contains(raw) {
            continue;
        }
        let relative = recorded_path(raw)?;
        let target = paths.config_home.join(&relative);
        assert_no_symlink_ancestors(&target, &paths.config_home)?;
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(RiceKitError::security(format!(
                    "refusing to overwrite a symbolic link: {}",
                    target.display()
                )));
            }
            Ok(metadata) if metadata.is_file() => {
                remove_file_if_exists(&target)?;
                stats.removed += 1;
                if stats.removed + stats.restored == 1 {
                    // Fault point after at least one real restoration step.
                    crate::system::faults::fault("AFTER_FILE_RESTORATION")?;
                }
                if let Some(parent) = target.parent() {
                    prune_empty_dirs(parent, &paths.config_home)?;
                }
            }
            _ => {}
        }
    }

    // Restore the files that existed before the operation.
    for raw in &record.metadata.files {
        let relative = recorded_path(raw)?;
        let source = record.dir.join("dotfiles").join(&relative);
        let target = paths.config_home.join(&relative);
        assert_no_symlink_ancestors(&target, &paths.config_home)?;
        if !source.is_file() {
            return Err(RiceKitError::backup(format!(
                "backup file is missing: {}",
                source.display()
            )));
        }
        copy_file_atomic(&source, &target)?;
        if let Some(original) = metadata_map.get(raw) {
            original.restore_to(&target)?;
        } else {
            tracing::warn!(
                path = %target.display(),
                "backup has no metadata sidecar; original permissions cannot be restored"
            );
        }
        stats.restored += 1;
        if stats.removed + stats.restored == 1 {
            // Fault point after at least one real restoration step.
            crate::system::faults::fault("AFTER_FILE_RESTORATION")?;
        }
        tracing::info!(path = %target.display(), "restored file from backup");
    }

    Ok(stats)
}

/// Looks up recorded metadata for one backed-up path, if available.
pub fn metadata_for(
    paths: &RicekitPaths,
    backup_id: &str,
    target: &str,
) -> Result<Option<FileMetadata>> {
    let record = load_backup(paths, backup_id)?;
    Ok(load_metadata_sidecar(&record)?.get(target).cloned())
}

/// Reads the optional metadata sidecar. Old v0.1 backups simply return an
/// empty map and are reported as unable to restore permissions.
fn load_metadata_sidecar(
    record: &BackupRecord,
) -> Result<std::collections::BTreeMap<String, FileMetadata>> {
    let path = record.dir.join(METADATA_SIDECAR);
    if !path.is_file() {
        return Ok(std::collections::BTreeMap::new());
    }
    let contents = fs::read_to_string(&path)?;
    toml::from_str(&contents).map_err(|error| {
        RiceKitError::backup(format!(
            "invalid metadata sidecar {}: {error}",
            path.display()
        ))
    })
}

fn recorded_path(raw: &str) -> Result<PathBuf> {
    safe_relative_path(raw)
        .map_err(|error| RiceKitError::backup(format!("invalid recorded path '{raw}': {error}")))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn paths_for(dir: &Path) -> RicekitPaths {
        RicekitPaths::new(
            dir.join("config"),
            dir.join("data"),
            dir.join("state"),
            dir.join("cache"),
        )
    }

    #[test]
    fn backup_and_restore_roundtrip() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        paths.ensure_all().unwrap();
        fs::create_dir_all(paths.config_home.join("hypr")).unwrap();
        let original = paths.config_home.join("hypr/hyprland.conf");
        fs::write(&original, b"original").unwrap();

        let plan = OperationPlan {
            rice_id: "test".into(),
            rice_name: "Test".into(),
            rice_root: root.path().to_path_buf(),
            files: vec![],
            components: vec![],
            targets: vec!["hypr".into()],
            warnings: vec![],
        };
        let mut metadata_plan = plan.clone();
        metadata_plan.files = vec![crate::core::apply::PlannedFile {
            source: root.path().to_path_buf(),
            relative: PathBuf::from("hypr/hyprland.conf"),
        }];
        let record = create_backup(&metadata_plan, &paths, Some("test")).unwrap();
        assert_eq!(record.metadata.files.len(), 1);
        assert_eq!(record.metadata.planned.len(), 1);

        fs::write(&original, b"modified").unwrap();
        let stats = restore_backup(&record, &paths).unwrap();
        assert_eq!(stats.restored, 1);
        assert_eq!(stats.removed, 0);
        assert_eq!(fs::read(&original).unwrap(), b"original");
    }

    #[test]
    fn restore_removes_files_created_during_apply() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths_for(root.path());
        paths.ensure_all().unwrap();
        let created = paths.config_home.join("waybar/config");
        fs::create_dir_all(created.parent().unwrap()).unwrap();
        fs::write(&created, b"new").unwrap();

        let record = BackupRecord {
            id: "test-backup".into(),
            dir: paths.backups_dir().join("test-backup"),
            metadata: BackupMetadata {
                schema_version: BACKUP_SCHEMA_VERSION,
                created_at: "2026-11-28T12:00:00Z".into(),
                rice_id: None,
                components: vec![],
                planned: vec!["waybar/config".into()],
                files: vec![],
            },
        };
        let stats = restore_backup(&record, &paths).unwrap();
        assert_eq!(stats.removed, 1);
        assert!(!created.exists());
        assert!(!created.parent().unwrap().exists());
    }
}
