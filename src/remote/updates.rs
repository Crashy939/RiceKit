// SPDX-License-Identifier: GPL-3.0-or-later
//! Available remote updates (REMOTE-023).

use serde::Serialize;

use crate::error::Result;
use crate::library::registry::Registry;
use crate::system::filesystem::RicekitPaths;

use super::provenance::ProvenanceStore;
use super::resolver;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AvailableUpdate {
    pub id: String,
    pub installed: String,
    pub available: String,
    pub repository: String,
}

pub fn available(paths: &RicekitPaths) -> Result<Vec<AvailableUpdate>> {
    let registry = Registry::load(paths)?;
    let provenance = ProvenanceStore::load(paths)?;
    let dir = paths.cache_home.join("ricekit/remote/catalogs");
    let mut updates = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(updates),
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let repo = entry
            .file_name()
            .to_string_lossy()
            .trim_end_matches(".toml")
            .to_string();
        let Ok(catalog) = resolver::load_catalog(paths, &repo) else {
            continue;
        };
        for record in &registry.rices {
            // Only suggest updates from the repository that provided the
            // installed package (REMOTE-023).
            if provenance
                .get(&record.id, &record.version)
                .map(|origin| origin.repository != repo)
                .unwrap_or(true)
            {
                continue;
            }
            let installed = semver::Version::parse(&record.version);
            let Ok(installed) = installed else { continue };
            let candidates: Vec<_> = catalog
                .packages
                .iter()
                .filter(|package| package.id == record.id)
                .filter_map(|package| {
                    semver::Version::parse(&package.version)
                        .ok()
                        .map(|v| (v, package))
                })
                .filter(|(version, _)| version > &installed && version.pre.is_empty())
                .collect();
            if let Some((version, _)) = candidates.iter().max_by(|left, right| left.0.cmp(&right.0))
            {
                updates.push(AvailableUpdate {
                    id: record.id.clone(),
                    installed: record.version.clone(),
                    available: version.to_string(),
                    repository: repo.clone(),
                });
            }
        }
    }
    updates.sort_by(|left, right| left.id.cmp(&right.id));
    Ok(updates)
}
