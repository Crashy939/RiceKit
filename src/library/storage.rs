// SPDX-License-Identifier: GPL-3.0-or-later
//! Physical storage layout for the local library (LIB-002).

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::error::{Result, RiceKitError};
use crate::system::filesystem::{
    assert_no_symlink_ancestors, canonicalize_within, safe_relative_path, RicekitPaths,
};

/// `$XDG_DATA_HOME/ricekit/library`
pub fn root(paths: &RicekitPaths) -> PathBuf {
    paths.data_dir().join("library")
}

/// Directory containing every imported package.
pub fn rices_root(paths: &RicekitPaths) -> PathBuf {
    root(paths).join("rices")
}

/// Staging lives in the same filesystem as the final packages so that
/// publication is a single atomic rename (LIB-021).
pub fn staging_root(paths: &RicekitPaths) -> PathBuf {
    root(paths).join("staging")
}

pub fn package_dir(paths: &RicekitPaths, id: &str, version: &str) -> Result<PathBuf> {
    let safe_id = safe_relative_path(id)
        .map_err(|_| RiceKitError::Validation(format!("invalid rice id: {id}")))?;
    let safe_version = safe_relative_path(version)
        .map_err(|_| RiceKitError::Validation(format!("invalid rice version: {version}")))?;
    if safe_id.components().count() != 1 || safe_version.components().count() != 1 {
        return Err(RiceKitError::Validation(
            "rice id and version must be single path components".into(),
        ));
    }
    Ok(rices_root(paths).join(safe_id).join(safe_version))
}

pub fn relative_path(id: &str, version: &str) -> String {
    format!("rices/{id}/{version}")
}

pub fn ensure_layout(paths: &RicekitPaths) -> Result<()> {
    fs::create_dir_all(rices_root(paths))?;
    fs::create_dir_all(staging_root(paths))?;
    Ok(())
}

/// Rejects paths that are not plain regular files below `root`.
pub fn assert_regular_file(root: &Path, path: &Path) -> Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink() {
        return Err(RiceKitError::security(format!(
            "symbolic links are not allowed in a rice package: {}",
            path.display()
        )));
    }
    if !metadata.is_file() {
        return Err(RiceKitError::validation(format!(
            "unsupported file type in package: {}",
            path.display()
        )));
    }
    if metadata.nlink() > 1 {
        return Err(RiceKitError::security(format!(
            "hard links are not allowed in a rice package: {}",
            path.display()
        )));
    }
    assert_no_symlink_ancestors(path, root)?;
    canonicalize_within(root, path).map_err(|_| {
        RiceKitError::security(format!("path escapes the package: {}", path.display()))
    })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_paths_reject_traversal() {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        assert!(package_dir(&paths, "../etc", "1.0.0").is_err());
        assert!(package_dir(&paths, "rice", "1.0.0/../../x").is_err());
        assert!(package_dir(&paths, "rice", "1.0.0").is_ok());
    }
}
