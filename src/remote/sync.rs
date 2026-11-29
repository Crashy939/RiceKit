// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog synchronization and downgrade protection (REMOTE-013/012).

use sha2::{Digest, Sha256};

use crate::core::{transaction, LibraryLock};
use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{now_rfc3339, RicekitPaths};
use crate::system::test_hooks;

use super::catalog::Catalog;
use super::repository::Repositories;
use super::signature;
use super::state::{RemoteState, RepositoryState};
use super::transport;
use super::trust::TrustStore;

pub const MAX_CATALOG_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_SIGNATURE_BYTES: u64 = 16 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncOutcome {
    pub repository: String,
    pub status: String,
    pub message: String,
}

pub fn sync_all(paths: &RicekitPaths, id: Option<&str>) -> Result<Vec<SyncOutcome>> {
    let repositories = Repositories::load(paths)?;
    let trust = TrustStore::load(paths)?;
    let mut remote_state = RemoteState::load(paths)?;
    let mut outcomes = Vec::new();

    for repository in repositories
        .repositories
        .iter()
        .filter(|repo| id.map(|value| value == repo.id).unwrap_or(repo.enabled))
    {
        let result = sync_one(
            paths,
            repository,
            &trust,
            &remote_state.entry(&repository.id),
        );
        match result {
            Ok((catalog, hash, signature_hex, key_id)) => {
                // The network part is over: acquire locks only for publication.
                let _lock = LibraryLock::acquire(paths)?;
                let mut tx = transaction::Transaction::begin(
                    paths,
                    transaction::OperationKind::Sync,
                    Some(repository.id.clone()),
                    None,
                )?;
                tx.advance(paths, transaction::Phase::BackingUp)?;
                let dir = paths.cache_home.join("ricekit/remote/catalogs");
                std::fs::create_dir_all(&dir)?;
                let target = dir.join(format!("{}.toml", repository.id));
                test_hooks::wait_at("catalog_publishing");
                crate::system::filesystem::atomic_write_durable(
                    &target,
                    &toml::to_string_pretty(&catalog)?.into_bytes(),
                )?;
                let entry = RepositoryState {
                    last_sequence: catalog.repository.sequence,
                    catalog_hash: Some(hash),
                    signature: Some(signature_hex),
                    key_id: Some(key_id),
                    fetched_at: Some(now_rfc3339()),
                    expires_at: Some(catalog.repository.expires_at.clone()),
                    trust_status: "VERIFIED".to_string(),
                    last_error: None,
                };
                remote_state
                    .repositories
                    .insert(repository.id.clone(), entry);
                remote_state.save(paths)?;
                tx.finish(paths, transaction::Phase::Committed, "success")?;

                let mut repositories = repositories.clone();
                if let Some(stored) = repositories.find_mut(&repository.id) {
                    stored.last_sync = Some(now_rfc3339());
                    stored.last_error = None;
                    repositories.save(paths)?;
                }
                outcomes.push(SyncOutcome {
                    repository: repository.id.clone(),
                    status: "VERIFIED".into(),
                    message: format!("catalog sequence {}", catalog.repository.sequence),
                });
            }
            Err(error) => {
                // Keep the last verified catalog and state untouched.
                let mut repositories = repositories.clone();
                if let Some(stored) = repositories.find_mut(&repository.id) {
                    stored.last_error = Some(error.to_string());
                    let _ = repositories.save(paths);
                }
                outcomes.push(SyncOutcome {
                    repository: repository.id.clone(),
                    status: "FAILED".into(),
                    message: error.to_string(),
                });
            }
        }
    }
    if let Some(id) = id {
        if outcomes.is_empty() {
            return Err(RiceKitError::Validation(format!(
                "repository not found: {id}"
            )));
        }
    }
    Ok(outcomes)
}

fn sync_one(
    _paths: &RicekitPaths,
    repository: &super::repository::RepositoryRecord,
    trust: &TrustStore,
    previous: &RepositoryState,
) -> Result<(Catalog, String, String, String)> {
    if !repository.enabled {
        return Err(RiceKitError::Validation(
            "repository is disabled".to_string(),
        ));
    }
    let bytes = transport::fetch_bounded(&repository.url, MAX_CATALOG_BYTES)?;
    test_hooks::wait_at("catalog_downloaded");
    let hash = format!("sha256:{}", signature::hex(&Sha256::digest(&bytes)));
    if previous.trust_status == "REVOKED" {
        return Err(RiceKitError::Validation(
            "repository trust was revoked locally".to_string(),
        ));
    }
    let signature_hex = if repository.signature_required {
        let key_ref = repository.trusted_key.as_deref();
        let key = trust
            .authorized_key(&repository.id, key_ref)
            .ok_or_else(|| {
                RiceKitError::Validation(
                    "no authorized key for this repository; trust not granted automatically"
                        .to_string(),
                )
            })?;
        let sig_url = format!("{}.sig", repository.url);
        let sig_bytes = transport::fetch_bounded(&sig_url, MAX_SIGNATURE_BYTES)?;
        let sig_text = String::from_utf8_lossy(&sig_bytes).trim().to_string();
        test_hooks::wait_at("signature_verified");
        if !signature::verify_detached(&key.material, &sig_text, &bytes)? {
            return Err(RiceKitError::Validation(
                "catalog signature is invalid".to_string(),
            ));
        }
        sig_text
    } else {
        String::new()
    };

    test_hooks::wait_at("catalog_validated");
    let catalog = Catalog::parse(&bytes)?;
    if catalog.repository.id != repository.id {
        return Err(RiceKitError::Validation(
            "catalog repository identity mismatch".to_string(),
        ));
    }
    if catalog.is_expired() {
        return Err(RiceKitError::Validation("catalog has expired".to_string()));
    }
    if catalog.repository.sequence < previous.last_sequence {
        return Err(RiceKitError::Validation(
            "catalog downgrade rejected".to_string(),
        ));
    }
    if catalog.repository.sequence == previous.last_sequence
        && previous.catalog_hash.as_deref() != Some(hash.as_str())
    {
        return Err(RiceKitError::Validation(
            "catalog content changed without a sequence increase".to_string(),
        ));
    }
    let key_id = trust
        .authorized_key(&repository.id, repository.trusted_key.as_deref())
        .map(|key| key.id.clone())
        .unwrap_or_default();
    Ok((catalog, hash, signature_hex, key_id))
}
