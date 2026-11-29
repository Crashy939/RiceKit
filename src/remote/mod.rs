// SPDX-License-Identifier: GPL-3.0-or-later
//! Remote repositories module (v0.3.0).
//!
//! This module never touches desktop configuration directly. It resolves,
//! verifies and downloads packages, then delegates import to `library`.

pub mod archive;
pub mod cache;
pub mod catalog;
pub mod download;
pub mod provenance;
pub mod publish;
pub mod repository;
pub mod resolver;
pub mod signature;
pub mod state;
pub mod sync;
pub mod transport;
pub mod trust;
pub mod updates;

use serde::Serialize;

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;

/// Stable handle to remote operations.
#[derive(Debug, Clone)]
pub struct Remote {
    paths: RicekitPaths,
}

impl Remote {
    pub fn open(paths: &RicekitPaths) -> Self {
        Self {
            paths: paths.clone(),
        }
    }

    pub fn repositories(&self) -> Result<repository::Repositories> {
        repository::Repositories::load(&self.paths)
    }

    pub fn trust(&self) -> Result<trust::TrustStore> {
        trust::TrustStore::load(&self.paths)
    }

    pub fn remote_state(&self) -> Result<state::RemoteState> {
        state::RemoteState::load(&self.paths)
    }

    pub fn sync(&self, id: Option<&str>) -> Result<Vec<sync::SyncOutcome>> {
        sync::sync_all(&self.paths, id)
    }

    pub fn search(
        &self,
        query: &str,
        repository: Option<&str>,
        installed_only: bool,
    ) -> Result<Vec<resolver::RemoteHit>> {
        resolver::search_cached(&self.paths, query, repository, installed_only)
    }

    pub fn download(
        &self,
        package: &resolver::PackageRef,
        dry_run: bool,
    ) -> Result<download::DownloadOutcome> {
        download::download(&self.paths, package, dry_run)
    }

    pub fn updates(&self) -> Result<Vec<updates::AvailableUpdate>> {
        updates::available(&self.paths)
    }

    pub fn cache_info(&self) -> Result<cache::CacheInfo> {
        cache::info(&self.paths)
    }

    pub fn cache_clean(&self, dry_run: bool) -> Result<Vec<String>> {
        cache::clean(&self.paths, dry_run)
    }

    pub fn pack(
        &self,
        source: &std::path::Path,
        destination: &std::path::Path,
    ) -> Result<publish::PackInfo> {
        publish::pack(source, destination)
    }

    pub fn repo_build(
        &self,
        source: &std::path::Path,
        output: &std::path::Path,
    ) -> Result<std::path::PathBuf> {
        publish::repo_build(source, output)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RemoteJson<T: Serialize> {
    pub schema_version: u32,
    pub items: T,
}

impl<T: Serialize> RemoteJson<T> {
    pub fn new(items: T) -> Self {
        Self {
            schema_version: 1,
            items,
        }
    }

    pub fn render(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }
}
