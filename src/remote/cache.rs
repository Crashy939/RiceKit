// SPDX-License-Identifier: GPL-3.0-or-later
//! Remote cache inspection and cleaning (REMOTE-028).

use std::fs;

use serde::Serialize;
use walkdir::WalkDir;

use crate::error::Result;
use crate::system::filesystem::RicekitPaths;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct CacheInfo {
    pub catalog_bytes: u64,
    pub download_bytes: u64,
    pub staging_bytes: u64,
    pub incomplete_downloads: usize,
    pub stale_catalogs: usize,
    pub recoverable_bytes: u64,
}

fn dir_size(path: &std::path::Path) -> u64 {
    WalkDir::new(path)
        .into_iter()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.metadata().map(|m| m.is_file()).unwrap_or(false))
        .filter_map(|entry| entry.metadata().ok())
        .map(|metadata| metadata.len())
        .sum()
}

pub fn info(paths: &RicekitPaths) -> Result<CacheInfo> {
    let root = paths.cache_home.join("ricekit/remote");
    let catalogs = root.join("catalogs");
    let downloads = root.join("downloads");
    let staging = root.join("staging");
    let mut result = CacheInfo {
        catalog_bytes: dir_size(&catalogs),
        download_bytes: dir_size(&downloads),
        staging_bytes: dir_size(&staging),
        ..Default::default()
    };
    if let Ok(entries) = fs::read_dir(&downloads) {
        result.incomplete_downloads = entries.filter_map(|entry| entry.ok()).count();
    }
    if let Ok(entries) = fs::read_dir(&catalogs) {
        for entry in entries.filter_map(|entry| entry.ok()) {
            if let Ok(bytes) = fs::read(entry.path()) {
                if crate::remote::catalog::Catalog::parse(&bytes)
                    .map(|catalog| catalog.is_expired())
                    .unwrap_or(true)
                {
                    result.stale_catalogs += 1;
                }
            }
        }
    }
    result.recoverable_bytes = result.catalog_bytes + result.download_bytes + result.staging_bytes;
    Ok(result)
}

/// Removes only remote cache content. Local library, keys, backups and state
/// are never touched.
pub fn clean(paths: &RicekitPaths, dry_run: bool) -> Result<Vec<String>> {
    let root = paths.cache_home.join("ricekit/remote");
    let mut removed = Vec::new();
    for name in ["catalogs", "downloads", "staging"] {
        let dir = root.join(name);
        if !dir.is_dir() {
            continue;
        }
        if dry_run {
            removed.push(format!("would remove {}", dir.display()));
            continue;
        }
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            if entry.path().is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else {
                fs::remove_file(entry.path())?;
            }
        }
        removed.push(format!("removed contents of {}", dir.display()));
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_info_is_empty_for_missing_cache() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        let info = info(&paths).unwrap();
        assert_eq!(info.recoverable_bytes, 0);
    }
}
