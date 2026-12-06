// SPDX-License-Identifier: GPL-3.0-or-later
//! Available remote updates (REMOTE-023).

use serde::Serialize;

use crate::error::Result;
use crate::library::registry::Registry;
use crate::system::filesystem::RicekitPaths;

use super::provenance::ProvenanceStore;
use super::repository::Repositories;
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
    let mut updates = Vec::new();
    let repositories = Repositories::load(paths)?;
    for repo in repositories
        .repositories
        .into_iter()
        .filter(|repository| repository.enabled)
        .map(|repository| repository.id)
    {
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
