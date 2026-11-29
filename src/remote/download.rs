// SPDX-License-Identifier: GPL-3.0-or-later
//! Secure remote package download and import (REMOTE-018/019/024/026).

use std::fs;

use crate::core::{transaction, LibraryLock};
use crate::error::{Result, RiceKitError};
use crate::library::Library;
use crate::manifest;
use crate::system::filesystem::{now_rfc3339, RicekitPaths};
use crate::system::test_hooks;

use super::archive;
use super::provenance::{Provenance, ProvenanceStore};
use super::resolver::{self, PackageRef};
use super::state::RemoteState;
use super::transport;

pub const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadOutcome {
    pub repository: String,
    pub id: String,
    pub version: String,
    pub trust: String,
    pub expected_hash: String,
    pub expected_size: u64,
    pub destination: String,
    pub conflicts: Vec<String>,
    pub imported: bool,
    pub dry_run: bool,
}

pub fn download(
    paths: &RicekitPaths,
    package: &PackageRef,
    dry_run: bool,
) -> Result<DownloadOutcome> {
    let (repository, catalog, entry) = resolver::find_package(paths, package)?;
    let remote_state = RemoteState::load(paths)?;
    let state = remote_state.entry(&repository);
    if state.trust_status != "VERIFIED" {
        return Err(RiceKitError::Validation(format!(
            "repository '{repository}' is not verified (status: {})",
            state.trust_status
        )));
    }
    if catalog.is_expired() {
        return Err(RiceKitError::Validation(
            "cached catalog has expired; sync required".to_string(),
        ));
    }
    // Reconstruct the real catalog URL from the repository configuration.
    let repositories = super::repository::Repositories::load(paths)?;
    let repo = repositories.find(&repository).ok_or_else(|| {
        RiceKitError::Validation(format!("repository config missing: {repository}"))
    })?;
    if !repo.enabled {
        return Err(RiceKitError::Validation(format!(
            "repository '{repository}' is disabled"
        )));
    }
    let real_url = catalog.archive_url(&repo.url, &entry)?;

    let library = Library::open(paths);
    let mut conflicts = Vec::new();
    if let Ok(_resolved) = library.resolve(&format!("{}@{}", entry.id, entry.version)) {
        let known = ProvenanceStore::load(paths)?
            .get(&entry.id, &entry.version)
            .map(|record| record.archive_hash.clone())
            .unwrap_or_default();
        if known == entry.archive_sha256 {
            conflicts.push("already imported with the same archive".to_string());
        } else {
            return Err(RiceKitError::Validation(format!(
                "conflict: {}@{} is already imported with different content",
                entry.id, entry.version
            )));
        }
    }

    let outcome = DownloadOutcome {
        repository: repository.clone(),
        id: entry.id.clone(),
        version: entry.version.clone(),
        trust: state.trust_status.clone(),
        expected_hash: entry.archive_sha256.clone(),
        expected_size: entry.archive_size,
        destination: paths
            .data_dir()
            .join("library/rices")
            .join(&entry.id)
            .join(&entry.version)
            .display()
            .to_string(),
        conflicts: conflicts.clone(),
        imported: false,
        dry_run,
    };
    if dry_run || !conflicts.is_empty() {
        return Ok(outcome);
    }

    let cache_dir = paths.cache_home.join("ricekit/remote/staging");
    fs::create_dir_all(&cache_dir)?;
    let staging = tempfile::Builder::new()
        .prefix("download-")
        .tempdir_in(&cache_dir)?;
    let archive_path = staging.path().join("package.tar.zst");
    let fetched = transport::fetch_to_file(&real_url, &archive_path, MAX_ARCHIVE_BYTES)?;
    test_hooks::wait_at("package_downloaded");
    let actual_hash = format!("sha256:{}", fetched.sha256);
    let expected = entry
        .archive_sha256
        .strip_prefix("sha256:")
        .unwrap_or(&entry.archive_sha256);
    let actual = actual_hash.strip_prefix("sha256:").unwrap_or(&actual_hash);
    if actual != expected || fetched.size != entry.archive_size {
        return Err(RiceKitError::Validation(format!(
            "downloaded package failed hash/size verification: expected {}, got {} ({} bytes)",
            entry.archive_sha256, actual_hash, fetched.size
        )));
    }

    test_hooks::wait_at("package_verified");
    let extracted = staging.path().join("extracted");
    fs::create_dir_all(&extracted)?;
    test_hooks::wait_at("extracting");
    archive::extract_tar_zst(&archive_path, &extracted)?;
    let (root, manifest) = manifest::load_rice(&extracted)?;
    if manifest.rice.id != entry.id || manifest.rice.version != entry.version {
        return Err(RiceKitError::Validation(format!(
            "archive manifest identity mismatch: {}@{} != {}@{}",
            manifest.rice.id, manifest.rice.version, entry.id, entry.version
        )));
    }
    let validation = manifest::validate_manifest(&manifest, &root)?;
    if !validation.warnings.is_empty() {
        tracing::warn!(
            count = validation.warnings.len(),
            "remote package has validation warnings"
        );
    }

    // Network work is done; acquire locks only for the local transaction.
    let _lock = LibraryLock::acquire(paths)?;
    transaction::ensure_no_pending(paths)?;
    let mut tx = transaction::Transaction::begin(
        paths,
        transaction::OperationKind::Download,
        Some(format!("{repository}/{}", entry.id)),
        None,
    )?;
    tx.advance(paths, transaction::Phase::BackingUp)?;
    test_hooks::wait_at("importing");
    let imported = library.import(&root, false)?;
    tx.finish(paths, transaction::Phase::Committed, "success")?;

    let mut provenance = ProvenanceStore::load(paths)?;
    provenance.upsert(Provenance {
        repository: repository.clone(),
        repository_url: repo.url.clone(),
        id: entry.id.clone(),
        version: entry.version.clone(),
        archive_hash: actual_hash,
        package_hash: imported.content_hash.clone(),
        key_id: state.key_id.clone(),
        signature_status: "VERIFIED".to_string(),
        downloaded_at: now_rfc3339(),
    });
    test_hooks::wait_at("provenance_write");
    provenance.save(paths)?;

    Ok(DownloadOutcome {
        repository,
        id: entry.id.clone(),
        version: entry.version.clone(),
        trust: state.trust_status,
        expected_hash: entry.archive_sha256,
        expected_size: entry.archive_size,
        destination: imported.destination.display().to_string(),
        conflicts,
        imported: true,
        dry_run: false,
    })
}
