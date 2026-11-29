// SPDX-License-Identifier: GPL-3.0-or-later
//! Library consistency checks and conservative repair (LIB-020).

use std::fs;

use crate::error::Result;
use crate::manifest;
use crate::system::filesystem::RicekitPaths;
use crate::system::test_hooks;

use super::integrity;
use super::registry::Registry;
use super::storage;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub kind: String,
    pub detail: String,
    pub repairable: bool,
}

/// Inspects registry and storage without modifying anything.
pub fn check(paths: &RicekitPaths, registry: &Registry) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    for record in &registry.rices {
        let root = paths.data_dir().join("library").join(&record.relative_path);
        if !root.is_dir() || !root.join(manifest::MANIFEST_FILE).is_file() {
            findings.push(Finding {
                kind: "registry_without_package".into(),
                detail: format!("{}@{} has no package directory", record.id, record.version),
                repairable: false,
            });
            continue;
        }
        if let Ok(stored) = integrity::load(&root) {
            let issues = integrity::verify(&root, &stored)?;
            if !issues.is_empty() {
                findings.push(Finding {
                    kind: "integrity_mismatch".into(),
                    detail: format!("{}@{}: {}", record.id, record.version, issues.join(", ")),
                    repairable: false,
                });
            }
        } else {
            findings.push(Finding {
                kind: "missing_integrity".into(),
                detail: format!("{}@{} has no integrity manifest", record.id, record.version),
                repairable: false,
            });
        }
    }

    let rices_root = storage::rices_root(paths);
    if rices_root.is_dir() {
        for id_entry in fs::read_dir(&rices_root)? {
            let id_entry = id_entry?;
            if !id_entry.path().is_dir() {
                continue;
            }
            let id = id_entry.file_name().to_string_lossy().into_owned();
            for version_entry in fs::read_dir(id_entry.path())? {
                let version_entry = version_entry?;
                if !version_entry.path().is_dir() {
                    continue;
                }
                let version = version_entry.file_name().to_string_lossy().into_owned();
                if registry.find(&id, &version).is_none() {
                    let root = version_entry.path();
                    let repairable = root.join(manifest::MANIFEST_FILE).is_file()
                        && integrity::load(&root).is_ok()
                        && integrity::verify(&root, &integrity::load(&root)?)
                            .map(|issues| issues.is_empty())
                            .unwrap_or(false);
                    findings.push(Finding {
                        kind: "package_without_registry".into(),
                        detail: format!("{id}@{version} exists on disk but is not registered"),
                        repairable,
                    });
                }
            }
        }
    }

    for entry in fs::read_dir(storage::staging_root(paths))? {
        let entry = entry?;
        if entry.path().is_dir() {
            findings.push(Finding {
                kind: "abandoned_staging".into(),
                detail: format!("temporary directory: {}", entry.path().display()),
                repairable: fs::read_dir(entry.path())?.next().is_none(),
            });
        }
    }
    Ok(findings)
}

/// Repairs only findings that can be resolved without guessing hashes.
pub fn repair(paths: &RicekitPaths, dry_run: bool) -> Result<Vec<Finding>> {
    let findings = check(paths, &Registry::load(paths)?)?;
    if dry_run {
        return Ok(findings);
    }
    let mut registry = Registry::load(paths)?;
    let mut applied = Vec::new();
    for finding in findings {
        if !finding.repairable {
            continue;
        }
        match finding.kind.as_str() {
            "package_without_registry" => {
                let (id, version) = parse_finding_id(&finding.detail);
                let root = storage::package_dir(paths, &id, &version)?;
                let manifest = manifest::parse_file(&root.join(manifest::MANIFEST_FILE))?;
                let stored = integrity::load(&root)?;
                registry.upsert(super::registry::LibraryRecord {
                    id,
                    name: manifest.rice.name.clone(),
                    version,
                    author: manifest.rice.author.clone(),
                    description: manifest.rice.description.clone(),
                    license: manifest.rice.license.clone(),
                    imported_at: crate::system::filesystem::now_rfc3339(),
                    source_type: "local".into(),
                    relative_path: storage::relative_path(
                        &finding_id(&finding.detail),
                        &finding_version(&finding.detail),
                    ),
                    content_hash: stored.aggregate_hash.clone(),
                    integrity: "verified".into(),
                    favorite: false,
                    tags: Vec::new(),
                    components: manifest.components.applications().len(),
                    file_count: stored.files.len(),
                    size_bytes: stored.files.iter().map(|file| file.size).sum(),
                });
                applied.push(finding);
            }
            "abandoned_staging" => {
                let path = finding.detail.trim_start_matches("temporary directory: ");
                if std::path::Path::new(path).is_dir() {
                    fs::remove_dir(path)?;
                }
                applied.push(finding);
            }
            _ => {}
        }
    }
    test_hooks::wait_at("library_repair_write");
    registry.save(paths)?;
    Ok(applied)
}

fn finding_id(detail: &str) -> String {
    detail.split('@').next().unwrap_or("").to_string()
}

fn finding_version(detail: &str) -> String {
    detail
        .split('@')
        .nth(1)
        .and_then(|value| value.split_whitespace().next())
        .unwrap_or("")
        .to_string()
}

fn parse_finding_id(detail: &str) -> (String, String) {
    (finding_id(detail), finding_version(detail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_finding_details() {
        let (id, version) =
            parse_finding_id("tokyo-night@1.0.0 exists on disk but is not registered");
        assert_eq!(id, "tokyo-night");
        assert_eq!(version, "1.0.0");
    }
}
