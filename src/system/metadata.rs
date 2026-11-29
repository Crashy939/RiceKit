// SPDX-License-Identifier: GPL-3.0-or-later
//! Filesystem metadata capture and restoration (FIX-003).
//!
//! Only permission bits and modification times are restored. Ownership is
//! recorded but never changed (no admin privileges are requested). Special
//! bits (setuid/setgid/sticky) are deliberately not applied.

use std::fs::{self, File, FileTimes, OpenOptions, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Result, RiceKitError};

/// Type of a managed filesystem element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ElementKind {
    File,
    Directory,
}

/// Metadata recorded for a backed-up element.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileMetadata {
    pub kind: ElementKind,
    /// Permission bits only (`0o777`); special bits are never applied.
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub size: u64,
    pub mtime_secs: i64,
    pub mtime_nanos: i64,
    pub sha256: Option<String>,
    pub preexisting: bool,
    #[serde(default)]
    pub had_special_bits: bool,
}

impl FileMetadata {
    /// Captures metadata from a regular file or directory.
    ///
    /// Symbolic links are rejected: RiceKit never manages them.
    pub fn capture(path: &Path, preexisting: bool) -> Result<Self> {
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() {
            return Err(RiceKitError::security(format!(
                "refusing to manage a symbolic link: {}",
                path.display()
            )));
        }
        let kind = if metadata.is_dir() {
            ElementKind::Directory
        } else if metadata.is_file() {
            ElementKind::File
        } else {
            return Err(RiceKitError::validation(format!(
                "unsupported element type: {}",
                path.display()
            )));
        };
        let raw_mode = metadata.mode();
        let had_special_bits = raw_mode & 0o7000 != 0;
        if had_special_bits {
            tracing::warn!(path = %path.display(), "special permission bits will not be restored");
        }
        let sha256 = if kind == ElementKind::File {
            Some(hash_file(path)?)
        } else {
            None
        };
        Ok(Self {
            kind,
            mode: raw_mode & 0o777,
            uid: metadata.uid(),
            gid: metadata.gid(),
            size: metadata.len(),
            mtime_secs: metadata.mtime(),
            mtime_nanos: metadata.mtime_nsec(),
            sha256,
            preexisting,
            had_special_bits,
        })
    }

    /// Restores supported metadata. Ownership and special bits are skipped.
    pub fn restore_to(&self, path: &Path) -> Result<()> {
        fs::set_permissions(path, Permissions::from_mode(self.mode))?;
        let modified = UNIX_EPOCH
            + Duration::from_secs(self.mtime_secs.max(0) as u64)
            + Duration::from_nanos(self.mtime_nanos.max(0) as u64);
        let file = OpenOptions::new().write(true).open(path)?;
        if let Err(error) = file.set_times(FileTimes::new().set_modified(modified)) {
            tracing::debug!(error = %error, path = %path.display(), "mtime not restored");
        }
        Ok(())
    }

    /// Applies safe permissions to a newly created file (never widening beyond
    /// `0o644`).
    pub fn secure_mode_for_new_file() -> u32 {
        0o600
    }
}

/// Computes the SHA-256 hash of a file.
pub fn hash_file(path: &Path) -> Result<String> {
    let contents = fs::read(path)?;
    Ok(hex(&Sha256::digest(&contents)))
}

/// Computes the SHA-256 hash of a byte slice.
pub fn hash_bytes(contents: &[u8]) -> String {
    hex(&Sha256::digest(contents))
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

/// Syncs a directory after a rename so the entry is durable.
pub fn sync_directory(path: &Path) -> Result<()> {
    let file = File::open(path).map_err(|error| {
        RiceKitError::Io(io::Error::new(
            error.kind(),
            format!("cannot open directory {} for sync: {error}", path.display()),
        ))
    })?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_permissions_and_hash() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("file.conf");
        fs::write(&path, b"content").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        let meta = FileMetadata::capture(&path, true).unwrap();
        assert_eq!(meta.mode, 0o640);
        assert!(meta.sha256.is_some());
        assert!(meta.preexisting);
    }

    #[test]
    fn restores_permissions_and_content_hash() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("file.conf");
        fs::write(&path, b"content").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        let meta = FileMetadata::capture(&path, true).unwrap();

        fs::write(&path, b"changed").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o600)).unwrap();
        fs::write(&path, b"content").unwrap();
        meta.restore_to(&path).unwrap();
        let restored = FileMetadata::capture(&path, true).unwrap();
        assert_eq!(restored.mode, 0o640);
        assert_eq!(restored.sha256, meta.sha256);
    }

    #[test]
    fn secure_mode_is_not_world_readable() {
        assert_eq!(FileMetadata::secure_mode_for_new_file(), 0o600);
    }
}
