// SPDX-License-Identifier: GPL-3.0-or-later
//! Local rice library (v0.2.0).
//!
//! The library only stores, resolves and verifies packages. Applying a rice
//! is delegated to the existing transactional engine in `core`.

pub mod import;
pub mod integrity;
pub mod query;
pub mod registry;
pub mod remove;
pub mod repair;
pub mod selection;
pub mod storage;
pub mod versions;

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::core::state;
use crate::error::{Result, RiceKitError};
use crate::manifest;
use crate::system::filesystem::{assert_no_symlink_ancestors, copy_file_atomic, RicekitPaths};

use import::ImportOutcome;
use query::Filters;
use registry::{LibraryRecord, Registry};
use selection::ResolvedRice;

/// Stable handle to the local library.
#[derive(Debug, Clone)]
pub struct Library {
    paths: RicekitPaths,
}

impl Library {
    pub fn open(paths: &RicekitPaths) -> Self {
        Self {
            paths: paths.clone(),
        }
    }

    pub fn paths(&self) -> &RicekitPaths {
        &self.paths
    }

    pub fn registry(&self) -> Result<Registry> {
        Registry::load(&self.paths)
    }

    pub fn import(&self, source: &Path, dry_run: bool) -> Result<ImportOutcome> {
        import::import_rice(&self.paths, source, dry_run)
    }

    pub fn list(&self, filters: &Filters) -> Result<Vec<LibraryRecord>> {
        Ok(query::list(&self.registry()?, filters, Some(&self.paths)))
    }

    pub fn search(&self, query_text: &str, filters: &Filters) -> Result<Vec<LibraryRecord>> {
        Ok(query::search(
            &self.registry()?,
            query_text,
            filters,
            Some(&self.paths),
        ))
    }

    pub fn resolve(&self, spec: &str) -> Result<ResolvedRice> {
        selection::resolve(&self.paths, spec)
    }

    pub fn info(&self, spec: &str) -> Result<(ResolvedRice, manifest::Manifest)> {
        let resolved = self.resolve(spec)?;
        let (_, manifest) = manifest::load_rice(&resolved.root)?;
        Ok((resolved, manifest))
    }

    pub fn verify(&self, spec: &str) -> Result<VerifyOutcome> {
        let resolved = selection::resolve_unchecked(&self.paths, spec)?;
        let stored = integrity::load(&resolved.root)?;
        let issues = integrity::verify(&resolved.root, &stored)?;
        Ok(VerifyOutcome {
            id: resolved.id,
            version: resolved.version,
            files: stored.files.len(),
            issues,
        })
    }

    pub fn verify_all(&self) -> Result<Vec<VerifyOutcome>> {
        // Load the registry once instead of resolving every package through
        // a separate registry read (PRE-003).
        let registry = self.registry()?;
        let mut outcomes = Vec::new();
        for record in registry.rices {
            let root = self
                .paths
                .data_dir()
                .join("library")
                .join(&record.relative_path);
            let stored = integrity::load(&root)?;
            let issues = integrity::verify(&root, &stored)?;
            outcomes.push(VerifyOutcome {
                id: record.id,
                version: record.version,
                files: stored.files.len(),
                issues,
            });
        }
        Ok(outcomes)
    }

    pub fn remove(
        &self,
        id: &str,
        version: Option<&str>,
        all_versions: bool,
        exclude_tx: Option<&str>,
    ) -> Result<remove::RemoveOutcome> {
        remove::remove_rice(&self.paths, id, version, all_versions, exclude_tx)
    }

    pub fn favorite(&self, id: &str, version: Option<&str>, value: bool) -> Result<usize> {
        let mut registry = self.registry()?;
        if let Some(version) = version {
            if registry.find(id, version).is_none() {
                return Err(RiceKitError::Validation(format!(
                    "rice not found: {id}@{version}"
                )));
            }
        }
        // Favorites belong to the rice id, not to a specific version (LIB-015).
        let mut changed = 0;
        for record in registry.rices.iter_mut().filter(|record| record.id == id) {
            record.favorite = value;
            changed += 1;
        }
        if changed == 0 {
            return Err(RiceKitError::Validation(format!("rice not found: {id}")));
        }
        registry.save(&self.paths)?;
        Ok(changed)
    }

    pub fn export(&self, spec: &str, destination: &Path) -> Result<usize> {
        let resolved = self.resolve(spec)?;
        let outcome = self.verify(spec)?;
        if !outcome.issues.is_empty() {
            return Err(RiceKitError::Validation(format!(
                "refusing to export an inconsistent package: {}",
                outcome.issues.join(", ")
            )));
        }
        let target = destination.join(&resolved.id).join(&resolved.version);
        if target.exists() {
            return Err(RiceKitError::Validation(format!(
                "export destination already exists: {}",
                target.display()
            )));
        }
        // Validate the complete user-selected destination before create_dir_all.
        // Otherwise a pre-existing symlink in the destination chain could make
        // export create files outside the requested tree.
        let boundary = if destination.is_absolute() {
            Path::new("/")
        } else {
            Path::new(".")
        };
        assert_no_symlink_ancestors(destination, boundary)?;
        assert_no_symlink_ancestors(&target, boundary)?;
        fs::create_dir_all(&target)?;
        let mut copied = 0;
        for entry in fs::read_dir(&resolved.root)? {
            let entry = entry?;
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink() {
                return Err(RiceKitError::security(format!(
                    "refusing to export a symbolic link: {}",
                    path.display()
                )));
            }
            if metadata.is_file() {
                copy_file_atomic(&path, &target.join(entry.file_name()))?;
                copied += 1;
            } else if metadata.is_dir() {
                copy_dir(&path, &target.join(entry.file_name()))?;
                copied += count_files(&path);
            } else {
                return Err(RiceKitError::security(format!(
                    "refusing to export unsupported file type: {}",
                    path.display()
                )));
            }
        }
        Ok(copied)
    }

    pub fn random(&self, filters: &Filters, include_current: bool) -> Result<Option<ResolvedRice>> {
        let confirmed = state::load(&self.paths)?;
        let active = confirmed.active.as_ref();
        let registry = self.registry()?;
        let mut candidates: Vec<LibraryRecord> = Vec::new();
        for record in query::list(&registry, filters, Some(&self.paths)) {
            if !include_current
                && active
                    .map(|rice| rice.rice_id == record.id)
                    .unwrap_or(false)
            {
                continue;
            }
            let root = self
                .paths
                .data_dir()
                .join("library")
                .join(&record.relative_path);
            if let Ok(stored) = integrity::load(&root) {
                if integrity::verify(&root, &stored)
                    .map(|issues| issues.is_empty())
                    .unwrap_or(false)
                {
                    candidates.push(record);
                }
            }
        }
        if candidates.is_empty() {
            return Ok(None);
        }
        // Pick an id first, then a version, so multiple versions do not
        // increase the probability of a rice (LIB-017).
        let mut ids: Vec<String> = candidates.iter().map(|record| record.id.clone()).collect();
        ids.sort();
        ids.dedup();
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let mut hasher = DefaultHasher::new();
        seed.hash(&mut hasher);
        let index = (hasher.finish() as usize) % ids.len();
        let id = &ids[index];
        let mut versions: Vec<&LibraryRecord> = candidates
            .iter()
            .filter(|record| record.id == *id)
            .collect();
        versions.sort_by(|left, right| {
            versions::Version::parse(&left.version).cmp(&versions::Version::parse(&right.version))
        });
        let version = versions.last().unwrap().version.clone();
        self.resolve(&format!("{id}@{version}")).map(Some)
    }

    pub fn check(&self) -> Result<Vec<repair::Finding>> {
        repair::check(&self.paths, &self.registry()?)
    }

    pub fn repair(&self, dry_run: bool) -> Result<Vec<repair::Finding>> {
        repair::repair(&self.paths, dry_run)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerifyOutcome {
    pub id: String,
    pub version: String,
    pub files: usize,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JsonRice {
    pub id: String,
    pub name: String,
    pub version: String,
    pub active: bool,
    pub favorite: bool,
    pub integrity: String,
    pub tags: Vec<String>,
    pub components: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct JsonOutput {
    pub schema_version: u32,
    pub rices: Vec<JsonRice>,
}

impl JsonOutput {
    pub fn from_records(records: &[LibraryRecord], active: Option<(&str, &str)>) -> Self {
        let rices = records
            .iter()
            .map(|record| JsonRice {
                id: record.id.clone(),
                name: record.name.clone(),
                version: record.version.clone(),
                active: active
                    .map(|(id, version)| id == record.id && version == record.version)
                    .unwrap_or(false),
                favorite: record.favorite,
                integrity: record.integrity.clone(),
                tags: record.tags.clone(),
                components: record.components,
            })
            .collect();
        Self {
            schema_version: 1,
            rices,
        }
    }

    pub fn render(&self) -> Result<String> {
        serde_json::to_string_pretty(self).map_err(Into::into)
    }
}

fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(RiceKitError::security(format!(
                "refusing to export a symbolic link: {}",
                path.display()
            )));
        }
        if metadata.is_file() {
            copy_file_atomic(&path, &destination.join(entry.file_name()))?;
        } else if metadata.is_dir() {
            copy_dir(&path, &destination.join(entry.file_name()))?;
        } else {
            return Err(RiceKitError::security(format!(
                "refusing to export unsupported file type: {}",
                path.display()
            )));
        }
    }
    Ok(())
}

fn count_files(root: &Path) -> usize {
    fs::read_dir(root)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().is_file())
                .count()
        })
        .unwrap_or(0)
}
