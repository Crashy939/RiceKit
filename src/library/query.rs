// SPDX-License-Identifier: GPL-3.0-or-later
//! Local library queries, filters and search (LIB-009/010/018).

use crate::manifest;
use crate::system::filesystem::RicekitPaths;

use super::registry::{LibraryRecord, Registry};

#[derive(Debug, Clone, Default)]
pub struct Filters {
    pub favorites: bool,
    pub compatible: bool,
    pub all_versions: bool,
    pub tag: Option<String>,
    pub component: Option<String>,
}

/// Returns records ordered deterministically.
pub fn list(
    registry: &Registry,
    filters: &Filters,
    paths: Option<&RicekitPaths>,
) -> Vec<LibraryRecord> {
    let mut records: Vec<LibraryRecord> = registry.rices.clone();
    records.retain(|record| !filters.favorites || record.favorite);
    if let Some(tag) = &filters.tag {
        let tag = tag.to_ascii_lowercase();
        records.retain(|record| record.tags.iter().any(|value| value == &tag));
    }
    if let Some(component) = &filters.component {
        records.retain(|record| package_has_component(paths, record, component));
    }
    if filters.compatible {
        records.retain(|record| package_is_compatible(paths, record));
    }
    if !filters.all_versions {
        let mut chosen: Vec<LibraryRecord> = Vec::new();
        for id in registry.ids() {
            let available: Vec<String> = registry
                .versions_of(&id)
                .iter()
                .map(|record| record.version.clone())
                .collect();
            if let Some(latest) =
                super::versions::select_latest(available.iter().map(String::as_str))
            {
                if let Some(candidate) = records.iter().find(|r| r.id == id && r.version == latest)
                {
                    chosen.push(candidate.clone());
                }
            }
        }
        records = chosen;
    }
    records.sort_by(|left, right| {
        left.id.cmp(&right.id).then_with(|| {
            super::versions::Version::parse(&right.version)
                .cmp(&super::versions::Version::parse(&left.version))
        })
    });
    records
}

/// Searches id, name, description, author and tags.
pub fn search(
    registry: &Registry,
    query: &str,
    filters: &Filters,
    paths: Option<&RicekitPaths>,
) -> Vec<LibraryRecord> {
    let needle = query.trim().to_ascii_lowercase();
    list(registry, filters, paths)
        .into_iter()
        .filter(|record| {
            record.id.to_ascii_lowercase().contains(&needle)
                || record.name.to_ascii_lowercase().contains(&needle)
                || record.description.to_ascii_lowercase().contains(&needle)
                || record.author.to_ascii_lowercase().contains(&needle)
                || record
                    .tags
                    .iter()
                    .any(|tag| tag.to_ascii_lowercase().contains(&needle))
        })
        .collect()
}

fn package_root(
    paths: Option<&RicekitPaths>,
    record: &LibraryRecord,
) -> Option<std::path::PathBuf> {
    paths.map(|paths| paths.data_dir().join("library").join(&record.relative_path))
}

fn package_has_component(
    paths: Option<&RicekitPaths>,
    record: &LibraryRecord,
    component: &str,
) -> bool {
    let Some(root) = package_root(paths, record) else {
        return false;
    };
    let Ok(manifest) = manifest::parse_file(&root.join(manifest::MANIFEST_FILE)) else {
        return false;
    };
    manifest
        .components
        .applications()
        .iter()
        .any(|name| name == component)
}

fn package_is_compatible(paths: Option<&RicekitPaths>, record: &LibraryRecord) -> bool {
    let Some(root) = package_root(paths, record) else {
        return false;
    };
    let Ok(manifest) = manifest::parse_file(&root.join(manifest::MANIFEST_FILE)) else {
        return false;
    };
    manifest::validator::check_compatibility(&manifest).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(id: &str, tags: &[&str]) -> LibraryRecord {
        LibraryRecord {
            id: id.into(),
            name: id.into(),
            version: "1.0.0".into(),
            author: "QA".into(),
            description: "A rice".into(),
            license: String::new(),
            imported_at: "2026-11-28T12:00:00Z".into(),
            source_type: "local".into(),
            relative_path: String::new(),
            content_hash: String::new(),
            integrity: "verified".into(),
            favorite: id == "fav",
            tags: tags.iter().map(|tag| tag.to_string()).collect(),
            components: 3,
            file_count: 1,
            size_bytes: 1,
        }
    }

    #[test]
    fn search_is_case_insensitive_and_uses_tags() {
        let registry = Registry {
            schema_version: 1,
            rices: vec![
                record("tokyo-night", &["dark"]),
                record("gruvbox", &["retro"]),
                record("minimal-rice", &["minimal"]),
            ],
        };
        assert_eq!(
            search(&registry, "DARK", &Filters::default(), None).len(),
            1
        );
        assert_eq!(
            search(&registry, "minimal", &Filters::default(), None).len(),
            1
        );
        let favorites = Filters {
            favorites: true,
            ..Default::default()
        };
        assert!(list(&registry, &favorites, None).is_empty());
    }
}
