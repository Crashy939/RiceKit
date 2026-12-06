// SPDX-License-Identifier: GPL-3.0-or-later
//! Rice import into the local library (LIB-004/005/008/023).

use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::error::{Result, RiceKitError};
use crate::manifest::{self, MANIFEST_FILE};
use crate::system::filesystem::{now_rfc3339, RicekitPaths};
use crate::system::metadata::FileMetadata;
use crate::system::test_hooks;

use super::integrity;
use super::registry::{LibraryRecord, Registry};
use super::storage;
use super::versions::Version;

pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
pub const MAX_FILES: usize = 20_000;
pub const MAX_TOTAL_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    pub id: String,
    pub version: String,
    pub name: String,
    pub destination: PathBuf,
    pub files: usize,
    pub size_bytes: u64,
    pub content_hash: String,
    pub duplicate: bool,
    pub dry_run: bool,
    pub warnings: Vec<String>,
}

/// Collects and validates every file in a source package.
fn collect_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = entry?;
        let path = entry.path();
        let relative = path.strip_prefix(root)?;
        if entry.file_type().is_symlink() {
            return Err(RiceKitError::security(format!(
                "symbolic links are not allowed in a rice package: {}",
                relative.display()
            )));
        }
        let depth = relative.components().count();
        if depth > MAX_DEPTH {
            return Err(RiceKitError::validation(format!(
                "package path exceeds depth limit {MAX_DEPTH}: {}",
                relative.display()
            )));
        }
        if !entry.file_type().is_file() {
            continue;
        }
        storage::assert_regular_file(root, path)?;
        files.push(path.to_path_buf());
    }
    files.sort();
    Ok(files)
}

fn copy_tree(files: &[PathBuf], root: &Path, destination: &Path) -> Result<()> {
    for source in files {
        let relative = source.strip_prefix(root)?;
        let target = destination.join(relative);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        test_hooks::wait_at("library_copying");
        crate::system::filesystem::copy_file_atomic(source, &target)?;
        // New package files always use safe permissions.
        let metadata = FileMetadata::capture(&target, false)?;
        metadata.restore_to(&target)?;
    }
    Ok(())
}

/// Imports (or idempotently re-detects) a local rice package.
pub fn import_rice(paths: &RicekitPaths, source: &Path, dry_run: bool) -> Result<ImportOutcome> {
    let (root, manifest) = manifest::load_rice(source)?;
    let validation = manifest::validate_manifest(&manifest, &root)?;
    let warnings = validation.warnings;
    test_hooks::wait_at("library_validated");

    let manifest_path = root.join(MANIFEST_FILE);
    let manifest_size = fs::metadata(&manifest_path)?.len();
    if manifest_size > MAX_MANIFEST_BYTES {
        return Err(RiceKitError::validation(format!(
            "manifest exceeds {MAX_MANIFEST_BYTES} bytes"
        )));
    }

    let id = manifest.rice.id.clone();
    let version = manifest.rice.version.clone();
    Version::parse(&version); // version is used as a directory name
    let destination = storage::package_dir(paths, &id, &version)?;

    let files = collect_files(&root)?;
    if files.is_empty() {
        return Err(RiceKitError::validation("package contains no files"));
    }
    if files.len() > MAX_FILES {
        return Err(RiceKitError::validation(format!(
            "package exceeds {MAX_FILES} files"
        )));
    }
    let total: u64 = files
        .iter()
        .map(|path| fs::metadata(path).map(|m| m.len()).unwrap_or(0))
        .sum();
    if total > MAX_TOTAL_BYTES {
        return Err(RiceKitError::validation(format!(
            "package exceeds {MAX_TOTAL_BYTES} bytes"
        )));
    }

    let source_integrity = integrity::compute(&root, &id, &version)?;
    // Integration-only boundary used to deterministically replace a source
    // after validation and before staging. Release builds compile this to a
    // no-op, so package import never waits on test state in production.
    test_hooks::wait_at("library_source_hashed");
    let mut registry = Registry::load(paths)?;

    if let Some(existing) = registry.find(&id, &version) {
        let existing_dir = root_of_existing(paths, existing);
        let stored = integrity::load(&existing_dir).ok();
        let matches = stored
            .as_ref()
            .map(|stored| stored.aggregate_hash == source_integrity.aggregate_hash)
            .unwrap_or(false);
        if !matches {
            return Err(RiceKitError::Validation(format!(
                "conflict: {id}@{version} is already imported with different content"
            )));
        }
        return Ok(ImportOutcome {
            id,
            version,
            name: manifest.rice.name.clone(),
            destination: existing_dir,
            files: files.len(),
            size_bytes: total,
            content_hash: source_integrity.aggregate_hash,
            duplicate: true,
            dry_run,
            warnings,
        });
    }

    let outcome = ImportOutcome {
        id: id.clone(),
        version: version.clone(),
        name: manifest.rice.name.clone(),
        destination: destination.clone(),
        files: files.len(),
        size_bytes: total,
        content_hash: source_integrity.aggregate_hash.clone(),
        duplicate: false,
        dry_run,
        warnings,
    };
    if dry_run {
        return Ok(outcome);
    }

    storage::ensure_layout(paths)?;
    if destination.exists() {
        return Err(RiceKitError::Validation(format!(
            "inconsistency: package directory exists without a valid registry entry: {}",
            destination.display()
        )));
    }

    let staging = tempfile::Builder::new()
        .prefix("import-")
        .tempdir_in(storage::staging_root(paths))?;
    let staged_package = staging.path().join("package");
    fs::create_dir_all(&staged_package)?;
    copy_tree(&files, &root, &staged_package)?;

    let staged_integrity = integrity::compute(&staged_package, &id, &version)?;
    integrity::save(&staged_package, &staged_integrity)?;
    let issues = integrity::verify(&staged_package, &staged_integrity)?;
    if !issues.is_empty() {
        return Err(RiceKitError::Apply(format!(
            "staged package failed integrity verification: {}",
            issues.join(", ")
        )));
    }

    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    // Integration-only boundary: the package is fully staged and verified,
    // immediately before the atomic publication rename. Release builds
    // compile this to a no-op and cannot be paused by package content.
    test_hooks::wait_at("library_ready_to_publish");
    crate::system::filesystem::rename_directory_atomic(&staged_package, &destination)?;
    test_hooks::wait_at("library_published");

    registry.upsert(LibraryRecord {
        id: id.clone(),
        name: manifest.rice.name.clone(),
        version: version.clone(),
        author: manifest.rice.author.clone(),
        description: manifest.rice.description.clone(),
        license: manifest.rice.license.clone(),
        imported_at: now_rfc3339(),
        source_type: "local".to_string(),
        relative_path: storage::relative_path(&id, &version),
        content_hash: staged_integrity.aggregate_hash,
        integrity: "verified".to_string(),
        favorite: false,
        tags: manifest_tags(&manifest),
        components: manifest.components.applications().len(),
        file_count: staged_integrity.files.len(),
        size_bytes: total,
    });
    test_hooks::wait_at("library_registry_write");
    registry.save(paths)?;
    Ok(outcome)
}

fn root_of_existing(paths: &RicekitPaths, record: &LibraryRecord) -> PathBuf {
    paths.data_dir().join("library").join(&record.relative_path)
}

fn manifest_tags(manifest: &manifest::Manifest) -> Vec<String> {
    // v0.1 manifests have no tags; the field is added in v0.2 and ignored by
    // older readers. Values are normalised and deduplicated here.
    let mut tags = Vec::new();
    for value in &manifest.rice.tags {
        let tag = value.trim().to_ascii_lowercase();
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    }
    tags
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_are_defined() {
        assert_eq!(MAX_FILES, 20_000);
        assert_eq!(MAX_DEPTH, 32);
        assert_eq!(MAX_TOTAL_BYTES, 1024 * 1024 * 1024);
    }
}
