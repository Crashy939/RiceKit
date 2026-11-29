// SPDX-License-Identifier: GPL-3.0-or-later
//! Package integrity with SHA-256 (LIB-013).

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::Result;
use crate::system::filesystem::list_files;
use crate::system::metadata::hash_file;

pub const INTEGRITY_FILE: &str = "ricekit-integrity.toml";
pub const INTEGRITY_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileHash {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrityManifest {
    pub schema_version: u32,
    pub id: String,
    pub version: String,
    pub aggregate_hash: String,
    pub files: Vec<FileHash>,
}

/// Computes a deterministic manifest for a package directory.
pub fn compute(root: &Path, id: &str, version: &str) -> Result<IntegrityManifest> {
    let mut files = Vec::new();
    for path in list_files(root)? {
        let relative = path.strip_prefix(root)?.to_string_lossy().into_owned();
        if relative == INTEGRITY_FILE {
            continue;
        }
        let metadata = fs::metadata(&path)?;
        files.push(FileHash {
            path: relative,
            size: metadata.len(),
            sha256: hash_file(&path)?,
        });
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let mut digest = Sha256::new();
    for file in &files {
        digest.update(file.path.as_bytes());
        digest.update(b"\0");
        digest.update(file.sha256.as_bytes());
        digest.update(b"\0");
    }
    Ok(IntegrityManifest {
        schema_version: INTEGRITY_SCHEMA_VERSION,
        id: id.to_string(),
        version: version.to_string(),
        aggregate_hash: format!("sha256:{}", hex(&digest.finalize())),
        files,
    })
}

/// Verifies a package against a manifest. Returns human-readable issues.
pub fn verify(root: &Path, manifest: &IntegrityManifest) -> Result<Vec<String>> {
    // Single pass: compute hashes once, then compare against the stored
    // manifest. The previous implementation read every file twice.
    let current = compute(root, &manifest.id, &manifest.version)?;
    let mut issues = Vec::new();
    for file in &manifest.files {
        match current.files.iter().find(|entry| entry.path == file.path) {
            None => issues.push(format!("missing: {}", file.path)),
            Some(actual) if actual.sha256 != file.sha256 || actual.size != file.size => {
                issues.push(format!("modified: {}", file.path))
            }
            Some(_) => {}
        }
    }
    for actual in &current.files {
        if !manifest.files.iter().any(|entry| entry.path == actual.path) {
            issues.push(format!("unexpected: {}", actual.path));
        }
    }
    if current.aggregate_hash != manifest.aggregate_hash {
        issues.push("aggregate hash mismatch".to_string());
    }
    Ok(issues)
}

pub fn load(root: &Path) -> Result<IntegrityManifest> {
    let path = root.join(INTEGRITY_FILE);
    let contents = fs::read_to_string(&path)?;
    toml::from_str(&contents).map_err(Into::into)
}

pub fn save(root: &Path, manifest: &IntegrityManifest) -> Result<()> {
    let path = root.join(INTEGRITY_FILE);
    crate::system::filesystem::atomic_write_durable(
        &path,
        &toml::to_string_pretty(manifest)?.into_bytes(),
    )
}

fn hex(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(TABLE[(byte >> 4) as usize] as char);
        output.push(TABLE[(byte & 0x0f) as usize] as char);
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_modified_files() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("rice.toml"), "schema_version = 1\n").unwrap();
        let manifest = compute(root.path(), "rice", "1.0.0").unwrap();
        assert!(verify(root.path(), &manifest).unwrap().is_empty());
        fs::write(root.path().join("rice.toml"), "changed\n").unwrap();
        let issues = verify(root.path(), &manifest).unwrap();
        assert!(issues.iter().any(|issue| issue.contains("modified")));
        assert!(issues.iter().any(|issue| issue.contains("aggregate")));
    }

    #[test]
    fn aggregate_hash_is_deterministic() {
        let root = tempfile::tempdir().unwrap();
        fs::write(root.path().join("b"), "b").unwrap();
        fs::write(root.path().join("a"), "a").unwrap();
        let first = compute(root.path(), "rice", "1.0.0")
            .unwrap()
            .aggregate_hash;
        let second = compute(root.path(), "rice", "1.0.0")
            .unwrap()
            .aggregate_hash;
        assert_eq!(first, second);
    }
}
