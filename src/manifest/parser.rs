// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading and deserializing `rice.toml` manifests.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{Result, RiceKitError};

use super::schema::Manifest;

/// Name of the manifest file expected at the root of every rice directory.
pub const MANIFEST_FILE: &str = "rice.toml";

/// Parses a manifest from an in-memory string (also handy for unit tests).
pub fn parse_str(input: &str) -> Result<Manifest> {
    toml::from_str(input).map_err(Into::into)
}

/// Parses a manifest from an explicit file path.
pub fn parse_file(path: &Path) -> Result<Manifest> {
    if !path.is_file() {
        return Err(RiceKitError::manifest(format!(
            "manifest file not found: {}",
            path.display()
        )));
    }
    let contents = fs::read_to_string(path)?;
    parse_str(&contents)
        .map_err(|error| RiceKitError::manifest(format!("in {}: {error}", path.display())))
}

/// Loads a rice directory and its manifest.
///
/// The directory is canonicalized so every later operation works with an
/// absolute, symlink-free root path.
pub fn load_rice(dir: &Path) -> Result<(PathBuf, Manifest)> {
    if !dir.exists() {
        return Err(RiceKitError::manifest(format!(
            "rice directory does not exist: {}",
            dir.display()
        )));
    }
    if !dir.is_dir() {
        return Err(RiceKitError::manifest(format!(
            "rice path is not a directory: {}",
            dir.display()
        )));
    }

    let root = dir.canonicalize()?;
    let manifest_path = root.join(MANIFEST_FILE);
    let manifest = parse_file(&manifest_path)?;
    Ok((root, manifest))
}
