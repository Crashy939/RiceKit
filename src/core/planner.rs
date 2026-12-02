// SPDX-License-Identifier: GPL-3.0-or-later
//! Central operation planner shared by apply, dry-run, rollback and recovery.
//!
//! The plan presented to the user is the exact plan executed by the engine
//! (FIX-005 and FIX-006).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::{Result, RiceKitError};
use crate::manifest::Manifest;
use crate::system::filesystem::{
    canonicalize_within, list_files, safe_relative_path, RicekitPaths,
};
use crate::system::metadata::hash_file;
use crate::system::packages;

use super::inventory::{Inventory, RestorePolicy};
use super::state::AppState;

/// One concrete step of a transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Operation {
    CreateFile {
        target: String,
        source: PathBuf,
        hash: String,
    },
    UpdateFile {
        target: String,
        source: PathBuf,
        hash: String,
    },
    RemoveManagedFile {
        target: String,
        reason: String,
    },
    RestoreOriginalFile {
        target: String,
        from: PathBuf,
    },
    CreateDirectory {
        path: String,
    },
    RemoveEmptyManagedDirectory {
        path: String,
    },
    BackupFile {
        target: String,
        to: PathBuf,
    },
    ReloadComponent {
        name: String,
    },
    StopComponent {
        name: String,
    },
    StartComponent {
        name: String,
    },
    KeepComponent {
        name: String,
    },
    CheckDependency {
        name: String,
        installed: bool,
        optional: bool,
    },
    ReportConflict {
        target: String,
        reason: String,
    },
}

impl Operation {
    /// Human readable line used by the detailed dry-run output.
    pub fn label(&self) -> String {
        match self {
            Self::CreateFile { target, .. } => format!("[CREATE] {target}"),
            Self::UpdateFile { target, .. } => format!("[UPDATE] {target}"),
            Self::RemoveManagedFile { target, .. } => format!("[REMOVE] {target}"),
            Self::RestoreOriginalFile { target, .. } => format!("[RESTORE] {target}"),
            Self::CreateDirectory { path } => format!("[MKDIR] {path}"),
            Self::RemoveEmptyManagedDirectory { path } => format!("[RMDIR] {path}"),
            Self::BackupFile { target, .. } => format!("[BACKUP] {target}"),
            Self::ReloadComponent { name } => format!("[RELOAD] {name}"),
            Self::StopComponent { name } => format!("[STOP] {name}"),
            Self::StartComponent { name } => format!("[START] {name}"),
            Self::KeepComponent { name } => format!("[KEEP] {name}"),
            Self::CheckDependency {
                name,
                installed,
                optional,
            } => {
                let status = if *installed { "OK" } else { "MISSING" };
                let kind = if *optional { "optional" } else { "required" };
                format!("[DEP:{status}] {name} ({kind})")
            }
            Self::ReportConflict { target, reason } => format!("[WARNING] {target}: {reason}"),
        }
    }

    pub fn is_conflict(&self) -> bool {
        matches!(self, Self::ReportConflict { .. })
    }

    pub fn is_destructive(&self) -> bool {
        matches!(
            self,
            Self::RemoveManagedFile { .. }
                | Self::RestoreOriginalFile { .. }
                | Self::UpdateFile { .. }
                | Self::RemoveEmptyManagedDirectory { .. }
        )
    }
}

/// Counters shown in the dry-run summary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanSummary {
    pub created: usize,
    pub updated: usize,
    pub removed: usize,
    pub restored: usize,
    pub preserved: usize,
    pub components_started: usize,
    pub components_stopped: usize,
    pub components_reloaded: usize,
    pub conflicts: usize,
}

/// Complete plan for one operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub from_rice: Option<String>,
    pub to_rice: Option<String>,
    pub operations: Vec<Operation>,
    pub warnings: Vec<String>,
    pub summary: PlanSummary,
}

impl Plan {
    pub fn finalize(
        from_rice: Option<String>,
        to_rice: Option<String>,
        operations: Vec<Operation>,
        warnings: Vec<String>,
    ) -> Self {
        let mut summary = PlanSummary::default();
        for operation in &operations {
            match operation {
                Operation::CreateFile { .. } => summary.created += 1,
                Operation::UpdateFile { .. } => summary.updated += 1,
                Operation::RemoveManagedFile { .. } => summary.removed += 1,
                Operation::RestoreOriginalFile { .. } => summary.restored += 1,
                Operation::KeepComponent { .. } => summary.preserved += 1,
                Operation::StartComponent { .. } => summary.components_started += 1,
                Operation::StopComponent { .. } => summary.components_stopped += 1,
                Operation::ReloadComponent { .. } => summary.components_reloaded += 1,
                Operation::ReportConflict { .. } => summary.conflicts += 1,
                _ => {}
            }
        }
        Self {
            from_rice,
            to_rice,
            operations,
            warnings,
            summary,
        }
    }

    /// Renders the detailed dry-run report (FIX-006).
    pub fn describe(&self) -> String {
        let mut out = String::new();
        let from = self.from_rice.as_deref().unwrap_or("none");
        let to = self.to_rice.as_deref().unwrap_or("none");
        out.push_str(&format!("RiceKit v{}\n", env!("CARGO_PKG_VERSION")));
        out.push_str(&format!("Operation plan: {from} -> {to}\n\n"));

        let file_ops: Vec<_> = self
            .operations
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    Operation::CreateFile { .. }
                        | Operation::UpdateFile { .. }
                        | Operation::RemoveManagedFile { .. }
                        | Operation::RestoreOriginalFile { .. }
                        | Operation::KeepComponent { .. }
                )
            })
            .collect();
        let file_ops: Vec<_> = file_ops
            .into_iter()
            .filter(|op| !matches!(op, Operation::KeepComponent { .. }))
            .collect();
        if !file_ops.is_empty() {
            out.push_str("FILES\n\n");
            for op in file_ops {
                out.push_str(&format!("{}\n", op.label()));
            }
            out.push('\n');
        }

        let components: Vec<_> = self
            .operations
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    Operation::ReloadComponent { .. }
                        | Operation::StopComponent { .. }
                        | Operation::StartComponent { .. }
                        | Operation::KeepComponent { .. }
                )
            })
            .collect();
        if !components.is_empty() {
            out.push_str("COMPONENTS\n\n");
            for op in components {
                out.push_str(&format!("{}\n", op.label()));
            }
            out.push('\n');
        }

        let dependencies: Vec<_> = self
            .operations
            .iter()
            .filter(|op| matches!(op, Operation::CheckDependency { .. }))
            .collect();
        if !dependencies.is_empty() {
            out.push_str("DEPENDENCIES\n\n");
            for op in dependencies {
                out.push_str(&format!("{}\n", op.label()));
            }
            out.push('\n');
        }

        let conflicts: Vec<_> = self
            .operations
            .iter()
            .filter(|op| op.is_conflict())
            .collect();
        if !conflicts.is_empty() || !self.warnings.is_empty() {
            out.push_str("CONFLICTS\n\n");
            for op in conflicts {
                out.push_str(&format!("{}\n", op.label()));
            }
            for warning in &self.warnings {
                out.push_str(&format!("[WARNING] {warning}\n"));
            }
            out.push('\n');
        }

        out.push_str("SUMMARY\n\n");
        out.push_str(&format!("Files created: {}\n", self.summary.created));
        out.push_str(&format!("Files updated: {}\n", self.summary.updated));
        out.push_str(&format!("Files removed: {}\n", self.summary.removed));
        out.push_str(&format!("Files restored: {}\n", self.summary.restored));
        out.push_str(&format!(
            "Components started: {}\n",
            self.summary.components_started
        ));
        out.push_str(&format!(
            "Components stopped: {}\n",
            self.summary.components_stopped
        ));
        out.push_str(&format!(
            "Components reloaded: {}\n",
            self.summary.components_reloaded
        ));
        out.push_str(&format!("Conflicts: {}\n", self.summary.conflicts));
        out
    }
}

/// Expands dotfile sources into `(absolute source, relative target)` pairs.
pub fn expand_files(
    manifest: &Manifest,
    rice_root: &std::path::Path,
) -> Result<Vec<(PathBuf, PathBuf)>> {
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    for dotfile in &manifest.dotfiles {
        let source_relative = safe_relative_path(&dotfile.source)?;
        let target_relative = safe_relative_path(&dotfile.target)?;
        let absolute = rice_root.join(source_relative);
        let absolute = canonicalize_within(rice_root, &absolute)?;
        let metadata = std::fs::symlink_metadata(&absolute)?;
        if metadata.is_file() {
            files.push((absolute, target_relative));
        } else if metadata.is_dir() {
            let found = list_files(&absolute)?;
            if found.is_empty() {
                warnings.push(format!("empty dotfile source: {}", dotfile.source));
            }
            for file in found {
                let suffix = file.strip_prefix(&absolute)?.to_path_buf();
                files.push((file, target_relative.join(suffix)));
            }
        } else {
            return Err(RiceKitError::validation(format!(
                "unsupported dotfile source: {}",
                absolute.display()
            )));
        }
    }
    let mut seen = BTreeSet::new();
    for (_, target) in &files {
        if !seen.insert(target.clone()) {
            return Err(RiceKitError::validation(format!(
                "duplicate destination: {}",
                target.display()
            )));
        }
    }
    files.sort_by(|left, right| left.1.cmp(&right.1));
    Ok(files)
}

/// Builds the apply plan. No filesystem modifications are performed.
pub fn build_apply_plan(
    manifest: &Manifest,
    rice_root: &std::path::Path,
    paths: &RicekitPaths,
    state: &AppState,
    inventory: &Inventory,
    backup_dir: Option<&std::path::Path>,
) -> Result<Plan> {
    let mut operations = Vec::new();
    let mut warnings = Vec::new();
    let files = expand_files(manifest, rice_root)?;
    let mut manual_conflicts: BTreeSet<String> = BTreeSet::new();
    for entry in &inventory.entries {
        if entry.manually_modified {
            manual_conflicts.insert(entry.target.clone());
        }
    }
    let new_targets: BTreeSet<String> = files
        .iter()
        .map(|(_, target)| target.to_string_lossy().into_owned())
        .collect();

    for (source, target_relative) in &files {
        let target = paths.config_home.join(target_relative);
        let relative = target_relative.to_string_lossy().into_owned();
        if manual_conflicts.contains(&relative) {
            operations.push(Operation::ReportConflict {
                target: relative,
                reason: "the managed file was modified manually".into(),
            });
            continue;
        }
        let hash = hash_file(source)?;
        if target.exists() {
            if let Some(backup) = backup_dir {
                operations.push(Operation::BackupFile {
                    target: relative.clone(),
                    to: backup.join("dotfiles").join(target_relative),
                });
            }
            operations.push(Operation::UpdateFile {
                target: relative,
                source: source.clone(),
                hash,
            });
        } else {
            operations.push(Operation::CreateFile {
                target: relative,
                source: source.clone(),
                hash,
            });
        }
    }

    // Files managed by the previous rice but absent from the new one.
    for entry in &inventory.entries {
        if new_targets.contains(&entry.target) {
            continue;
        }
        if manual_conflicts.contains(&entry.target) {
            operations.push(Operation::ReportConflict {
                target: entry.target.clone(),
                reason: "managed file was modified manually".into(),
            });
            continue;
        }
        if entry.restore_policy == RestorePolicy::RestoreOriginal {
            if let Some(backup_id) = &entry.backup_id {
                let from = paths
                    .backups_dir()
                    .join(backup_id)
                    .join("dotfiles")
                    .join(&entry.target);
                operations.push(Operation::RestoreOriginalFile {
                    target: entry.target.clone(),
                    from,
                });
            } else {
                warnings.push(format!(
                    "cannot restore '{}': original backup is unknown",
                    entry.target
                ));
            }
        } else {
            operations.push(Operation::RemoveManagedFile {
                target: entry.target.clone(),
                reason: "created by a previous rice and not used by the target rice".into(),
            });
        }
    }

    // Content-aware component reconciliation. The comparison is made against
    // the files currently on disk, before any file is modified, so an
    // unchanged component is preserved instead of being reloaded.
    let previous_components: BTreeMap<String, String> = state
        .declared_components
        .iter()
        .map(|(slot, name)| (name.clone(), slot.clone()))
        .collect();
    let target_components: Vec<(String, String)> = manifest.components.entries();
    let component_plan = super::reconciliation::reconcile_effective(
        paths,
        manifest,
        rice_root,
        &previous_components,
        &state.managed,
        &target_components,
    )?;
    warnings.extend(component_plan.warnings.iter().cloned());
    for name in &component_plan.start {
        operations.push(Operation::StartComponent { name: name.clone() });
    }
    for name in &component_plan.restart {
        operations.push(Operation::StopComponent { name: name.clone() });
        operations.push(Operation::StartComponent { name: name.clone() });
    }
    for name in &component_plan.stop {
        operations.push(Operation::StopComponent { name: name.clone() });
    }
    for name in &component_plan.reload {
        operations.push(Operation::ReloadComponent { name: name.clone() });
    }
    for name in &component_plan.keep {
        operations.push(Operation::KeepComponent { name: name.clone() });
    }

    for package in &manifest.dependencies.required {
        operations.push(Operation::CheckDependency {
            name: package.clone(),
            installed: packages::is_installed(package),
            optional: false,
        });
    }
    for package in &manifest.dependencies.optional {
        operations.push(Operation::CheckDependency {
            name: package.clone(),
            installed: packages::is_installed(package),
            optional: true,
        });
    }

    Ok(Plan::finalize(
        state.active.as_ref().map(|rice| rice.rice_id.clone()),
        Some(manifest.rice.id.clone()),
        operations,
        warnings,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_describes_created_and_updated_files() {
        let plan = Plan::finalize(
            None,
            Some("test".into()),
            vec![
                Operation::CreateFile {
                    target: "kitty/kitty.conf".into(),
                    source: PathBuf::from("/tmp/kitty.conf"),
                    hash: "abc".into(),
                },
                Operation::ReloadComponent {
                    name: "hyprland".into(),
                },
            ],
            Vec::new(),
        );
        let text = plan.describe();
        assert!(text.contains("[CREATE] kitty/kitty.conf"));
        assert!(text.contains("[RELOAD] hyprland"));
        assert!(text.contains("Files created: 1"));
        assert!(text.contains(&format!("RiceKit v{}", env!("CARGO_PKG_VERSION"))));
    }
}
