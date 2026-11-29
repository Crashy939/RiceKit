// SPDX-License-Identifier: GPL-3.0-or-later
//! Resolving rice specifications to packages (LIB-006/011/012).

use std::path::{Path, PathBuf};

use crate::error::{Result, RiceKitError};
use crate::manifest;
use crate::system::filesystem::RicekitPaths;

use super::integrity;
use super::registry::{LibraryRecord, Registry};
use super::versions;

/// A package resolved from a path or from the local library.
#[derive(Debug, Clone)]
pub struct ResolvedRice {
    pub root: PathBuf,
    pub id: String,
    pub version: String,
    pub record: Option<LibraryRecord>,
    pub from_library: bool,
    pub integrity_verified: bool,
}

/// Parses a user-supplied specification. An existing path always wins over
/// an identifier; this policy is deterministic and documented (LIB-011).
pub fn parse_spec(input: &str) -> RiceSpec {
    let path = Path::new(input);
    if path.exists() {
        RiceSpec::Path(path.to_path_buf())
    } else {
        let (id, version) = match input.split_once('@') {
            Some((id, version)) => (id.to_string(), Some(version.to_string())),
            None => (input.to_string(), None),
        };
        RiceSpec::Id { id, version }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RiceSpec {
    Path(PathBuf),
    Id { id: String, version: Option<String> },
}

/// Resolves a specification without checking package integrity.
pub fn resolve_unchecked(paths: &RicekitPaths, input: &str) -> Result<ResolvedRice> {
    match parse_spec(input) {
        RiceSpec::Path(root) => {
            let (canonical, manifest) = manifest::load_rice(&root)?;
            Ok(ResolvedRice {
                root: canonical,
                id: manifest.rice.id,
                version: manifest.rice.version,
                record: None,
                from_library: false,
                integrity_verified: false,
            })
        }
        RiceSpec::Id { id, version } => {
            let registry = Registry::load(paths)?;
            let chosen = match version {
                Some(version) => registry.find(&id, &version).cloned().ok_or_else(|| {
                    RiceKitError::Validation(format!(
                        "rice not found in local library: {id}@{version}"
                    ))
                })?,
                None => {
                    let available: Vec<String> = registry
                        .versions_of(&id)
                        .iter()
                        .map(|r| r.version.clone())
                        .collect();
                    let latest = versions::select_latest(available.iter().map(String::as_str))
                        .ok_or_else(|| {
                            RiceKitError::Validation(format!(
                                "rice not found in local library: {id}"
                            ))
                        })?;
                    registry.find(&id, &latest).cloned().ok_or_else(|| {
                        RiceKitError::Validation(format!("rice version not found: {id}@{latest}"))
                    })?
                }
            };
            let root = paths.data_dir().join("library").join(&chosen.relative_path);
            if !root.join(manifest::MANIFEST_FILE).is_file() {
                return Err(RiceKitError::Validation(format!(
                    "package files are missing for {}@{}; run 'ricectl library check'",
                    chosen.id, chosen.version
                )));
            }
            Ok(ResolvedRice {
                root,
                id: chosen.id.clone(),
                version: chosen.version.clone(),
                record: Some(chosen),
                from_library: true,
                integrity_verified: false,
            })
        }
    }
}

/// Resolves a specification and verifies integrity for library packages.
pub fn resolve(paths: &RicekitPaths, input: &str) -> Result<ResolvedRice> {
    let mut resolved = resolve_unchecked(paths, input)?;
    if resolved.from_library {
        let issues = match integrity::load(&resolved.root) {
            Ok(stored) => integrity::verify(&resolved.root, &stored)?,
            Err(_) => vec!["missing integrity manifest".to_string()],
        };
        if !issues.is_empty() {
            return Err(RiceKitError::Validation(format!(
                "package integrity failed for {}@{}: {}",
                resolved.id,
                resolved.version,
                issues.join(", ")
            )));
        }
        resolved.integrity_verified = true;
    }
    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_parsing_prefers_existing_paths() {
        assert!(matches!(parse_spec("tokyo-night"), RiceSpec::Id { .. }));
        assert_eq!(
            parse_spec("tokyo-night@1.2.0"),
            RiceSpec::Id {
                id: "tokyo-night".into(),
                version: Some("1.2.0".into())
            }
        );
        let root = tempfile::tempdir().unwrap();
        assert!(matches!(
            parse_spec(root.path().to_str().unwrap()),
            RiceSpec::Path(_)
        ));
    }
}
