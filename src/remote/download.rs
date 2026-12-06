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
use super::repository::RepositoryRecord;
use super::resolver::{self, PackageRef};
use super::state::{RemoteState, RepositoryState};
use super::transport;
use super::trust::TrustStore;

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

fn verify_current_trust(
    repository: &str,
    record: &RepositoryRecord,
    state: &RepositoryState,
    trust: &TrustStore,
) -> Result<String> {
    if state.trust_status != "VERIFIED" {
        return Err(RiceKitError::Validation(format!(
            "repository '{repository}' is not verified (status: {})",
            state.trust_status
        )));
    }
    let authorized = trust
        .authorized_key(repository, record.trusted_key.as_deref())
        .ok_or_else(|| {
            RiceKitError::Validation(format!(
                "publisher trust changed for repository '{repository}'; reauthorize the publisher key"
            ))
        })?;
    if state.key_id.as_deref() != Some(authorized.id.as_str()) {
        return Err(RiceKitError::Validation(format!(
            "publisher key changed for repository '{repository}'; synchronize after reauthorization"
        )));
    }
    Ok(authorized.id.clone())
}

pub fn download(
    paths: &RicekitPaths,
    package: &PackageRef,
    dry_run: bool,
) -> Result<DownloadOutcome> {
    // Trust changes and download/import use one process-wide lock. A cached
    // VERIFIED state must not authorize a package after its publisher key was
    // revoked.
    let _lock = LibraryLock::acquire(paths)?;
    let (repository, catalog, entry) = resolver::find_package(paths, package)?;
    let remote_state = RemoteState::load(paths)?;
    let state = remote_state.entry(&repository);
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
    let trust = TrustStore::load(paths)?;
    let key_id = verify_current_trust(&repository, repo, &state, &trust)?;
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
    // Consume the same descriptor whose bytes were authenticated after the
    // package_verified checkpoint. Re-opening archive_path here would allow
    // a pathname replacement to substitute different bytes before extraction.
    let verified_archive =
        archive::open_verified_archive(&archive_path, expected, entry.archive_size)?;
    archive::extract_tar_zst_file(verified_archive, entry.archive_size, &extracted)?;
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
        key_id: Some(key_id),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::trust::TrustedKey;

    fn record() -> RepositoryRecord {
        RepositoryRecord {
            id: "gatea-validation".into(),
            name: "Gate A".into(),
            url: "https://example.org/index.toml".into(),
            enabled: true,
            priority: 100,
            signature_required: true,
            trusted_key: None,
            last_sync: None,
            last_error: None,
        }
    }

    fn state() -> RepositoryState {
        RepositoryState {
            trust_status: "VERIFIED".into(),
            key_id: Some("test-key".into()),
            ..Default::default()
        }
    }

    fn trusted(status: &str) -> TrustStore {
        TrustStore {
            schema_version: 1,
            keys: vec![TrustedKey {
                id: "test-key".into(),
                algorithm: "ed25519".into(),
                fingerprint: "test-fingerprint".into(),
                material: "test-material".into(),
                added_at: "2026-12-03T00:00:00Z".into(),
                repositories: vec!["gatea-validation".into()],
                status: status.into(),
            }],
        }
    }

    #[test]
    fn revoked_publisher_cannot_authorize_download_from_cached_verified_state() {
        let error =
            verify_current_trust("gatea-validation", &record(), &state(), &trusted("revoked"))
                .unwrap_err()
                .to_string();
        assert!(error.contains("publisher trust changed"));
    }
}
