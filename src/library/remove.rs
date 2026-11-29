// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe package removal from the local library (LIB-014).

use std::fs;

use crate::core::{state, transaction};
use crate::error::{Result, RiceKitError};
use crate::system::filesystem::RicekitPaths;
use crate::system::test_hooks;

use super::registry::Registry;
use super::storage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoveOutcome {
    pub id: String,
    pub versions: Vec<String>,
    pub removed_directories: Vec<String>,
}

/// Removes one version, or every version of an id.
pub fn remove_rice(
    paths: &RicekitPaths,
    id: &str,
    version: Option<&str>,
    all_versions: bool,
    exclude_tx: Option<&str>,
) -> Result<RemoveOutcome> {
    let confirmed = state::load(paths)?;
    let mut registry = Registry::load(paths)?;

    let versions: Vec<String> = if all_versions {
        registry
            .versions_of(id)
            .iter()
            .map(|record| record.version.clone())
            .collect()
    } else {
        match version {
            Some(version) => vec![version.to_string()],
            None => {
                let available = registry.versions_of(id);
                if available.len() > 1 {
                    return Err(RiceKitError::Validation(format!(
                        "rice '{id}' has multiple versions; specify one or use --all-versions"
                    )));
                }
                let only = available
                    .first()
                    .map(|record| record.version.clone())
                    .ok_or_else(|| RiceKitError::Validation(format!("rice not found: {id}")))?;
                vec![only]
            }
        }
    };
    if versions.is_empty() {
        return Err(RiceKitError::Validation(format!("rice not found: {id}")));
    }

    if let Some(active) = &confirmed.active {
        if active.rice_id == id && versions.iter().any(|value| value == &active.version) {
            return Err(RiceKitError::Validation(
                "cannot remove the active rice version".into(),
            ));
        }
    }

    for tx in transaction::list(paths)? {
        if tx.is_pending()
            && exclude_tx != Some(tx.id.as_str())
            && tx.target_rice.as_deref() == Some(id)
        {
            return Err(RiceKitError::Validation(format!(
                "cannot remove {id}: pending transaction {} references it",
                tx.id
            )));
        }
    }
    // Backups are self-contained copies of the user's configuration; they do
    // not reference files inside library packages. Only pending transactions
    // can create a real dependency on a package (checked above).

    let mut removed_directories = Vec::new();
    for version in &versions {
        let directory = storage::package_dir(paths, id, version)?;
        if !directory.exists() {
            return Err(RiceKitError::Validation(format!(
                "package directory missing: {}",
                directory.display()
            )));
        }
        // Only remove below the library rices root.
        if !directory.starts_with(storage::rices_root(paths)) {
            return Err(RiceKitError::security(
                "package path escapes library storage",
            ));
        }
        test_hooks::wait_at("library_removing");
        fs::remove_dir_all(&directory)?;
        removed_directories.push(storage::relative_path(id, version));
        registry.remove(id, version);
    }
    let parent = storage::rices_root(paths).join(id);
    if parent.exists() && fs::read_dir(&parent)?.next().is_none() {
        fs::remove_dir(&parent)?;
    }
    registry.save(paths)?;

    Ok(RemoveOutcome {
        id: id.to_string(),
        versions,
        removed_directories,
    })
}
