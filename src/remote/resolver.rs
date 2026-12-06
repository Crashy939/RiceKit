// SPDX-License-Identifier: GPL-3.0-or-later
//! Remote package resolution and cached-catalog search (REMOTE-015/016/022).

use std::fs;

use crate::error::{Result, RiceKitError};
use crate::library::registry::Registry;
use crate::system::filesystem::RicekitPaths;

use super::catalog::{Catalog, CatalogPackage};
use super::repository::Repositories;
use super::state::RemoteState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageRef {
    pub repository: Option<String>,
    pub id: String,
    pub version: Option<String>,
}

/// Parses `repo/id@version`, `id@version` or `id`.
pub fn parse_ref(input: &str) -> Result<PackageRef> {
    let (head, version) = match input.split_once('@') {
        Some((head, version)) if !version.is_empty() => (head, Some(version.to_string())),
        Some((head, _)) => (head, None),
        None => (input, None),
    };
    let (repository, id) = match head.split_once('/') {
        Some((repository, id)) if !repository.is_empty() && !id.is_empty() => {
            (Some(repository.to_string()), id.to_string())
        }
        _ => (None, head.to_string()),
    };
    if !crate::manifest::validator::validate_id_pattern(&id) {
        return Err(RiceKitError::Validation(format!(
            "invalid remote package id: {id}"
        )));
    }
    if let Some(repository) = &repository {
        if !crate::remote::repository::valid_id(repository) {
            return Err(RiceKitError::Validation(format!(
                "invalid repository id: {repository}"
            )));
        }
    }
    Ok(PackageRef {
        repository,
        id,
        version,
    })
}

pub fn catalog_path(paths: &RicekitPaths, repository: &str) -> std::path::PathBuf {
    paths
        .cache_home
        .join("ricekit/remote/catalogs")
        .join(format!("{repository}.toml"))
}

pub fn load_catalog(paths: &RicekitPaths, repository: &str) -> Result<Catalog> {
    let path = catalog_path(paths, repository);
    let bytes = fs::read(&path).map_err(|_| {
        RiceKitError::Validation(format!(
            "no cached catalog for repository '{repository}'; run 'ricectl repo sync {repository}'"
        ))
    })?;
    Catalog::parse(&bytes)
}

/// Returns repositories that are still configured and enabled. Cached
/// catalogs are deliberately not treated as repository registrations: a
/// removed repository may leave historical cache files behind, but those
/// files must never become selectable input for a new operation.
fn active_repository_ids(paths: &RicekitPaths) -> Result<Vec<String>> {
    let repositories = Repositories::load(paths)?;
    Ok(repositories
        .repositories
        .into_iter()
        .filter(|repository| repository.enabled)
        .map(|repository| repository.id)
        .collect())
}

/// Finds a package in one repository or across all cached catalogs.
pub fn find_package(
    paths: &RicekitPaths,
    package: &PackageRef,
) -> Result<(String, Catalog, CatalogPackage)> {
    let active = active_repository_ids(paths)?;
    let mut candidates = Vec::new();
    if let Some(repository) = &package.repository {
        if !active.iter().any(|configured| configured == repository) {
            return Err(RiceKitError::Validation(format!(
                "repository is not configured or enabled: {repository}"
            )));
        }
        candidates.push(repository.clone());
    } else {
        candidates.extend(active);
    }
    candidates.sort();
    let mut found = Vec::new();
    for repository in candidates {
        if let Ok(catalog) = load_catalog(paths, &repository) {
            if let Ok(package_entry) = catalog.find(&package.id, package.version.as_deref()) {
                let cloned = package_entry.clone();
                found.push((repository, catalog, cloned));
            }
        }
    }
    if found.len() > 1 && package.repository.is_none() {
        return Err(RiceKitError::Validation(format!(
            "ambiguous package '{}' in {} repositories; use repo/id syntax",
            package.id,
            found.len()
        )));
    }
    found.pop().ok_or_else(|| {
        RiceKitError::Validation(format!("remote package not found: {}", package.id))
    })
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RemoteHit {
    pub repository: String,
    pub id: String,
    pub version: String,
    pub name: String,
    pub status: String,
    pub trust: String,
    pub expired: bool,
}

/// Searches cached catalogs only; no network access.
pub fn search_cached(
    paths: &RicekitPaths,
    query: &str,
    repository: Option<&str>,
    installed_only: bool,
) -> Result<Vec<RemoteHit>> {
    let needle = query.trim().to_ascii_lowercase();
    let registry = Registry::load(paths)?;
    let remote_state = RemoteState::load(paths)?;
    let active = active_repository_ids(paths)?;
    let mut hits = Vec::new();
    for repo in active {
        if repository.map(|value| value != repo).unwrap_or(false) {
            continue;
        }
        let Ok(catalog) = load_catalog(paths, &repo) else {
            continue;
        };
        let trust = remote_state
            .repositories
            .get(&repo)
            .map(|entry| entry.trust_status.clone())
            .unwrap_or_else(|| "UNTRUSTED".into());
        for package in &catalog.packages {
            let haystack = format!(
                "{} {} {} {} {}",
                package.id,
                package.name,
                package.author,
                package.description,
                package.tags.join(" ")
            )
            .to_ascii_lowercase();
            if !haystack.contains(&needle) {
                continue;
            }
            let installed = registry.find(&package.id, &package.version).is_some();
            if installed_only && !installed {
                continue;
            }
            hits.push(RemoteHit {
                repository: repo.clone(),
                id: package.id.clone(),
                version: package.version.clone(),
                name: package.name.clone(),
                status: if installed {
                    "INSTALLED".into()
                } else {
                    "AVAILABLE".into()
                },
                trust: trust.clone(),
                expired: catalog.is_expired(),
            });
        }
    }
    hits.sort_by(|left, right| {
        left.repository
            .cmp(&right.repository)
            .then_with(|| left.id.cmp(&right.id))
            .then_with(|| {
                semver::Version::parse(&right.version)
                    .unwrap_or(semver::Version::new(0, 0, 0))
                    .cmp(
                        &semver::Version::parse(&left.version)
                            .unwrap_or(semver::Version::new(0, 0, 0)),
                    )
            })
    });
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_paths() -> RicekitPaths {
        let root = tempfile::tempdir().unwrap();
        let root = Box::leak(Box::new(root));
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        paths
    }

    #[test]
    fn parses_remote_references() {
        let reference = parse_ref("community/tokyo-night@1.1.0").unwrap();
        assert_eq!(reference.repository.as_deref(), Some("community"));
        assert_eq!(reference.id, "tokyo-night");
        assert_eq!(reference.version.as_deref(), Some("1.1.0"));
        assert!(parse_ref("../bad").is_err());
    }

    #[test]
    fn cached_catalogs_from_removed_repositories_are_not_searchable() {
        let paths = test_paths();
        let mut repositories = Repositories {
            schema_version: 1,
            repositories: Vec::new(),
        };
        repositories
            .add(super::super::repository::RepositoryRecord {
                id: "current".into(),
                name: "Current".into(),
                url: "https://example.org/index.toml".into(),
                enabled: true,
                priority: 100,
                signature_required: true,
                trusted_key: None,
                last_sync: None,
                last_error: None,
            })
            .unwrap();
        repositories.save(&paths).unwrap();
        let catalogs = paths.cache_home.join("ricekit/remote/catalogs");
        fs::create_dir_all(&catalogs).unwrap();
        fs::write(
            catalogs.join("removed.toml"),
            "schema_version = 1\n[repository]\nid = \"removed\"\nname = \"Removed\"\ndescription = \"test\"\nsequence = 1\ngenerated_at = \"2026-11-29T00:00:00Z\"\nexpires_at = \"2099-01-01T00:00:00Z\"\n[[packages]]\nid = \"obsolete-theme\"\nname = \"Obsolete Theme\"\nversion = \"1.0.0\"\narchive = \"packages/obsolete.tar.zst\"\narchive_sha256 = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\"\narchive_size = 100\n",
        )
        .unwrap();
        assert!(search_cached(&paths, "obsolete", None, false)
            .unwrap()
            .is_empty());
        assert!(find_package(&paths, &parse_ref("removed/obsolete-theme").unwrap()).is_err());
    }
}
