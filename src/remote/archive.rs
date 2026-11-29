// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe tar.zst extraction (REMOTE-017/020/021).

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};

use tar::Archive;
use zstd::stream::read::Decoder;

use crate::error::{Result, RiceKitError};

pub const MAX_UNCOMPRESSED_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_ARCHIVE_FILES: usize = 20_000;
pub const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtractStats {
    pub files: usize,
    pub directories: usize,
    pub bytes: u64,
}

/// Extracts a tar.zst archive into a fresh staging directory.
///
/// Only regular files and directories are accepted; paths are validated for
/// every entry and metadata from the archive is never applied.
pub fn extract_tar_zst(archive: &Path, destination: &Path) -> Result<ExtractStats> {
    if !destination.is_dir() {
        return Err(RiceKitError::Validation(
            "extraction destination must be an existing directory".to_string(),
        ));
    }
    let file = File::open(archive)?;
    let decoder = Decoder::new(file)
        .map_err(|error| RiceKitError::Validation(format!("invalid zstd stream: {error}")))?;
    let mut tar = Archive::new(decoder);
    let mut seen: BTreeSet<PathBuf> = BTreeSet::new();
    let mut stats = ExtractStats::default();

    for entry in tar.entries()? {
        let mut entry = entry
            .map_err(|error| RiceKitError::Validation(format!("invalid tar entry: {error}")))?;
        let name = entry.path()?.into_owned();
        let safe = validate_entry_path(&name)?;
        if !seen.insert(safe.clone()) {
            return Err(RiceKitError::Validation(format!(
                "duplicate tar entry: {}",
                safe.display()
            )));
        }
        let kind = entry.header().entry_type();
        if kind.is_symlink() || kind.is_hard_link() {
            return Err(RiceKitError::security(
                "links are not allowed in rice archives",
            ));
        }
        if matches!(
            kind,
            tar::EntryType::Block | tar::EntryType::Char | tar::EntryType::Fifo
        ) {
            return Err(RiceKitError::security(
                "special files are not allowed in rice archives",
            ));
        }
        let mode = entry.header().mode().unwrap_or(0);
        if mode & 0o7000 != 0 {
            return Err(RiceKitError::security(
                "special permission bits are not allowed",
            ));
        }
        if entry.header().size()? > MAX_ENTRY_BYTES {
            return Err(RiceKitError::Validation(
                "tar entry exceeds size limit".to_string(),
            ));
        }
        stats.bytes += entry.header().size()?;
        if stats.bytes > MAX_UNCOMPRESSED_BYTES {
            return Err(RiceKitError::Validation(
                "uncompressed content exceeds limit".to_string(),
            ));
        }

        let target = destination.join(&safe);
        if kind.is_dir() {
            fs::create_dir_all(&target)?;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
            stats.directories += 1;
        } else if kind.is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut output = File::create(&target)?;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let read = entry.read(&mut buffer).map_err(|error| {
                    RiceKitError::Validation(format!("corrupt tar data: {error}"))
                })?;
                if read == 0 {
                    break;
                }
                output.write_all(&buffer[..read])?;
            }
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
            stats.files += 1;
            if stats.files > MAX_ARCHIVE_FILES {
                return Err(RiceKitError::Validation(
                    "too many files in archive".to_string(),
                ));
            }
        } else {
            return Err(RiceKitError::Validation(
                "unsupported tar entry type".to_string(),
            ));
        }
    }
    Ok(stats)
}

pub fn validate_entry_path(path: &Path) -> Result<PathBuf> {
    if path.as_os_str().to_string_lossy().contains('\\') {
        return Err(RiceKitError::security("backslash in tar path"));
    }
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                if part == "." || part == ".." {
                    return Err(RiceKitError::security("path traversal in tar entry"));
                }
                result.push(part);
            }
            _ => return Err(RiceKitError::security("absolute or navigating tar path")),
        }
    }
    if result.components().count() > MAX_DEPTH {
        return Err(RiceKitError::Validation(
            "tar path exceeds depth limit".to_string(),
        ));
    }
    if result.as_os_str().is_empty() {
        return Err(RiceKitError::Validation("empty tar path".to_string()));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_tar_paths() {
        assert!(validate_entry_path(Path::new("dotfiles/hypr/hyprland.conf")).is_ok());
        assert!(validate_entry_path(Path::new("../etc/passwd")).is_err());
        assert!(validate_entry_path(Path::new("/etc/passwd")).is_err());
        assert!(validate_entry_path(Path::new("a\\b")).is_err());
    }
}
