// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe tar.zst extraction (REMOTE-017/020/021).

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use sha2::{Digest, Sha256};
use tar::Archive;
use zstd::stream::read::Decoder;

use crate::error::{Result, RiceKitError};

pub const MAX_UNCOMPRESSED_BYTES: u64 = 1024 * 1024 * 1024;
pub const MAX_COMPRESSED_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_ARCHIVE_FILES: usize = 20_000;
pub const MAX_ARCHIVE_DIRECTORIES: usize = 20_000;
pub const MAX_ARCHIVE_ENTRIES: usize = MAX_ARCHIVE_FILES + MAX_ARCHIVE_DIRECTORIES;
pub const MAX_ENTRY_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExtractStats {
    pub entries: usize,
    pub files: usize,
    pub directories: usize,
    pub bytes: u64,
}

/// Opens the exact archive bytes that have been authenticated by the caller.
///
/// The returned snapshot is the authenticated byte stream that must
/// subsequently be consumed. Re-opening `path` after this check would
/// reintroduce both a path-replacement and same-inode mutation window between
/// authentication and extraction.
pub fn open_verified_archive(
    archive: &Path,
    expected_sha256: &str,
    expected_size: u64,
) -> Result<VerifiedArchive> {
    let metadata = fs::symlink_metadata(archive)?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(RiceKitError::security(
            "archive must be a regular non-symlink file",
        ));
    }
    if metadata.len() != expected_size || expected_size > MAX_COMPRESSED_BYTES {
        return Err(RiceKitError::Validation(
            "authenticated archive size does not match expected size".to_string(),
        ));
    }
    let mut source = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(archive)?;
    // The authenticated bytes are copied to a private disk-backed snapshot in
    // the same operation that hashes them.  Consuming the original descriptor
    // would still permit a same-inode writer to change bytes after hashing and
    // before extraction.  This is bounded by the existing compressed archive
    // limit and never creates an in-memory archive copy.
    let parent = archive.parent().ok_or_else(|| {
        RiceKitError::validation(format!("archive has no parent: {}", archive.display()))
    })?;
    let mut snapshot = tempfile::Builder::new()
        .prefix(".ricekit-authenticated-")
        .tempfile_in(parent)?;
    let mut digest = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        size = size
            .checked_add(read as u64)
            .ok_or_else(|| RiceKitError::Validation("archive size overflow".to_string()))?;
        if size > MAX_COMPRESSED_BYTES {
            return Err(RiceKitError::Validation(
                "compressed archive exceeds limit".to_string(),
            ));
        }
        snapshot.write_all(&buffer[..read])?;
        digest.update(&buffer[..read]);
    }
    snapshot.as_file_mut().sync_all()?;
    let expected = expected_sha256
        .strip_prefix("sha256:")
        .unwrap_or(expected_sha256)
        .to_ascii_lowercase();
    let actual = super::signature::hex(&digest.finalize());
    if size != expected_size || actual != expected {
        return Err(RiceKitError::Validation(format!(
            "authenticated archive identity changed: expected sha256:{expected} ({expected_size} bytes), got sha256:{actual} ({size} bytes)"
        )));
    }
    snapshot.as_file_mut().seek(SeekFrom::Start(0))?;
    let file = snapshot.as_file().try_clone()?;
    Ok(VerifiedArchive {
        file,
        _snapshot: snapshot,
    })
}

/// A verified, private disk-backed archive snapshot.
///
/// The snapshot remains alive until extraction completes.  Keeping the
/// temporary owner together with the descriptor prevents the authenticated
/// stream from being replaced or modified through the original pathname.
#[derive(Debug)]
pub struct VerifiedArchive {
    file: File,
    _snapshot: tempfile::NamedTempFile,
}

struct CompressedLimitReader {
    file: fs::File,
    bytes_read: Arc<AtomicU64>,
}

impl Read for CompressedLimitReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        let already_read = self.bytes_read.load(Ordering::Relaxed);
        let remaining = MAX_COMPRESSED_BYTES.saturating_sub(already_read);
        // Permit one byte beyond the boundary so a growing/replaced regular
        // file is detected instead of silently accepting an over-limit stream.
        let request = buffer.len().min(remaining.saturating_add(1) as usize);
        let read = self.file.read(&mut buffer[..request])?;
        let total = already_read.saturating_add(read as u64);
        self.bytes_read.store(total, Ordering::Relaxed);
        if total > MAX_COMPRESSED_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "compressed archive exceeds limit",
            ));
        }
        Ok(read)
    }
}

/// Extracts a tar.zst archive into a fresh staging directory.
///
/// Only regular files and directories are accepted; paths are validated for
/// every entry and metadata from the archive is never applied.
pub fn extract_tar_zst(archive: &Path, destination: &Path) -> Result<ExtractStats> {
    let destination_metadata = fs::symlink_metadata(destination)?;
    if destination_metadata.file_type().is_symlink() || !destination_metadata.is_dir() {
        return Err(RiceKitError::Validation(
            "extraction destination must be an existing directory".to_string(),
        ));
    }
    if fs::read_dir(destination)?.next().is_some() {
        return Err(RiceKitError::Validation(
            "extraction destination must be empty staging".to_string(),
        ));
    }
    let archive_metadata = fs::symlink_metadata(archive)?;
    if archive_metadata.file_type().is_symlink() || !archive_metadata.is_file() {
        return Err(RiceKitError::security(
            "archive must be a regular non-symlink file",
        ));
    }
    let archive_size = archive_metadata.len();
    if archive_size > MAX_COMPRESSED_BYTES {
        return Err(RiceKitError::Validation(
            "compressed archive exceeds limit".to_string(),
        ));
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(archive)?;
    extract_tar_zst_inner(file, archive_size, destination)
}

/// Extracts an already-opened archive descriptor into a fresh staging
/// directory. The descriptor is intentionally supplied by the caller so an
/// authenticated archive cannot be replaced through its pathname.
pub fn extract_tar_zst_file(
    verified: VerifiedArchive,
    archive_size: u64,
    destination: &Path,
) -> Result<ExtractStats> {
    let VerifiedArchive { file, _snapshot } = verified;
    let result = extract_tar_zst_inner(file, archive_size, destination);
    drop(_snapshot);
    result
}

fn extract_tar_zst_inner(
    file: File,
    archive_size: u64,
    destination: &Path,
) -> Result<ExtractStats> {
    if archive_size > MAX_COMPRESSED_BYTES {
        return Err(RiceKitError::Validation(
            "compressed archive exceeds limit".to_string(),
        ));
    }
    let destination_metadata = fs::symlink_metadata(destination)?;
    if destination_metadata.file_type().is_symlink() || !destination_metadata.is_dir() {
        return Err(RiceKitError::Validation(
            "extraction destination must be an existing directory".to_string(),
        ));
    }
    if fs::read_dir(destination)?.next().is_some() {
        return Err(RiceKitError::Validation(
            "extraction destination must be empty staging".to_string(),
        ));
    }
    let compressed_bytes = Arc::new(AtomicU64::new(0));
    let limited = CompressedLimitReader {
        file,
        bytes_read: compressed_bytes.clone(),
    };
    let decoder = Decoder::new(limited)
        .map_err(|error| RiceKitError::Validation(format!("invalid zstd stream: {error}")))?;
    let mut tar = Archive::new(decoder);
    let mut seen: BTreeMap<PathBuf, bool> = BTreeMap::new();
    let mut stats = ExtractStats::default();
    let mut extraction_started = false;

    for entry in tar.entries()? {
        let mut entry = entry
            .map_err(|error| RiceKitError::Validation(format!("invalid tar entry: {error}")))?;
        let name = entry.path()?.into_owned();
        let safe = validate_entry_path(&name)?;
        let kind = entry.header().entry_type();
        stats.entries = stats
            .entries
            .checked_add(1)
            .ok_or_else(|| RiceKitError::Validation("archive entry count overflow".to_string()))?;
        if stats.entries > MAX_ARCHIVE_ENTRIES {
            return Err(RiceKitError::Validation(
                "archive contains too many entries".to_string(),
            ));
        }
        let is_dir = kind.is_dir();
        register_destination(&safe, is_dir, &mut seen)?;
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
        let declared_size = entry.header().size()?;
        if is_dir && declared_size != 0 {
            return Err(RiceKitError::validation(
                "directory archive entries must have zero size",
            ));
        }
        if declared_size > MAX_ENTRY_BYTES {
            return Err(RiceKitError::Validation(
                "tar entry exceeds size limit".to_string(),
            ));
        }
        if stats
            .bytes
            .checked_add(declared_size)
            .is_none_or(|total| total > MAX_UNCOMPRESSED_BYTES)
        {
            return Err(RiceKitError::Validation(
                "uncompressed content exceeds limit".to_string(),
            ));
        }

        let target = destination.join(&safe);
        if kind.is_dir() {
            crate::system::filesystem::assert_no_symlink_ancestors(&target, destination)?;
            fs::create_dir_all(&target)?;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
            stats.directories += 1;
            if stats.directories > MAX_ARCHIVE_DIRECTORIES {
                return Err(RiceKitError::Validation(
                    "archive contains too many directories".to_string(),
                ));
            }
        } else if kind.is_file() {
            if stats.files >= MAX_ARCHIVE_FILES {
                return Err(RiceKitError::Validation(
                    "too many files in archive".to_string(),
                ));
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            crate::system::filesystem::assert_no_symlink_ancestors(&target, destination)?;
            let mut output = crate::system::filesystem::create_new_file_no_follow(&target)?;
            let mut buffer = [0u8; 64 * 1024];
            let mut actual_size = 0u64;
            loop {
                let read = entry.read(&mut buffer).map_err(|error| {
                    RiceKitError::Validation(format!("corrupt tar data: {error}"))
                })?;
                if read == 0 {
                    break;
                }
                if !extraction_started {
                    extraction_started = true;
                    // Integration-only checkpoint: the first archive payload
                    // has been read and is about to be published to staging.
                    // Release builds compile this to a no-op.
                    crate::system::test_hooks::wait_at("archive_entry_extracting");
                }
                actual_size = actual_size
                    .checked_add(read as u64)
                    .ok_or_else(|| RiceKitError::Validation("tar entry size overflow".into()))?;
                output.write_all(&buffer[..read])?;
            }
            if actual_size != declared_size {
                return Err(RiceKitError::Validation(format!(
                    "truncated tar entry: declared {declared_size} bytes, read {actual_size}"
                )));
            }
            output.sync_all()?;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o600))?;
            stats.files += 1;
            stats.bytes = stats
                .bytes
                .checked_add(actual_size)
                .ok_or_else(|| RiceKitError::Validation("archive size overflow".into()))?;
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
    if compressed_bytes.load(Ordering::Relaxed) > MAX_COMPRESSED_BYTES {
        return Err(RiceKitError::Validation(
            "compressed archive exceeds limit".to_string(),
        ));
    }
    Ok(stats)
}

fn register_destination(
    path: &Path,
    is_dir: bool,
    seen: &mut BTreeMap<PathBuf, bool>,
) -> Result<()> {
    if seen.contains_key(path) {
        return Err(RiceKitError::Validation(format!(
            "duplicate tar entry: {}",
            path.display()
        )));
    }
    let mut ancestor = path.parent();
    while let Some(parent) = ancestor {
        if seen
            .get(parent)
            .is_some_and(|existing_is_dir| !existing_is_dir)
        {
            return Err(RiceKitError::security(format!(
                "tar entry is below a file destination: {}",
                path.display()
            )));
        }
        ancestor = parent.parent();
    }
    if !is_dir && seen.keys().any(|existing| existing.starts_with(path)) {
        return Err(RiceKitError::security(format!(
            "tar file conflicts with an existing child: {}",
            path.display()
        )));
    }
    seen.insert(path.to_path_buf(), is_dir);
    Ok(())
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

    #[test]
    fn rejects_destination_conflicts() {
        let mut seen = BTreeMap::new();
        register_destination(Path::new("a"), false, &mut seen).unwrap();
        assert!(register_destination(Path::new("a/b"), true, &mut seen).is_err());

        let mut seen = BTreeMap::new();
        register_destination(Path::new("a/b"), true, &mut seen).unwrap();
        assert!(register_destination(Path::new("a"), false, &mut seen).is_err());
    }

    #[test]
    fn rejects_authenticated_archive_replacement() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("package.tar.zst");
        let replacement = root.path().join("replacement.tar.zst");
        let outside = root.path().join("outside-sentinel");
        let original = b"authenticated-original";
        let substituted = b"substituted-original!!";
        fs::write(&archive, original).unwrap();
        fs::write(&replacement, substituted).unwrap();
        fs::write(&outside, b"unchanged").unwrap();

        let expected = super::super::signature::hex(&Sha256::digest(original));
        fs::rename(&replacement, &archive).unwrap();

        let error = open_verified_archive(&archive, &expected, original.len() as u64)
            .unwrap_err()
            .to_string();
        assert!(error.contains("authenticated archive identity changed"));
        assert_eq!(fs::read(&archive).unwrap(), substituted);
        assert_eq!(fs::read(&outside).unwrap(), b"unchanged");
    }

    #[test]
    fn authenticated_descriptor_pins_original_bytes_after_path_replacement() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("package.tar.zst");
        let replacement = root.path().join("replacement.tar.zst");
        let destination = root.path().join("extracted");
        fs::create_dir(&destination).unwrap();

        let output = File::create(&archive).unwrap();
        let encoder = zstd::stream::write::Encoder::new(output, 1).unwrap();
        let mut builder = tar::Builder::new(encoder);
        let data = b"authenticated original payload";
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        builder
            .append_data(&mut header, "content.txt", data.as_slice())
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();

        let original_bytes = fs::read(&archive).unwrap();
        let expected = super::super::signature::hex(&Sha256::digest(&original_bytes));
        let verified =
            open_verified_archive(&archive, &expected, original_bytes.len() as u64).unwrap();

        fs::write(&replacement, b"different bytes at the original path").unwrap();
        fs::rename(&replacement, &archive).unwrap();

        let stats =
            extract_tar_zst_file(verified, original_bytes.len() as u64, &destination).unwrap();
        assert_eq!(stats.files, 1);
        assert_eq!(fs::read(destination.join("content.txt")).unwrap(), data);
    }

    #[test]
    fn authenticated_snapshot_pins_same_inode_after_in_place_mutation() {
        let root = tempfile::tempdir().unwrap();
        let archive = root.path().join("package.tar.zst");
        let destination = root.path().join("extracted");
        fs::create_dir(&destination).unwrap();

        let output = File::create(&archive).unwrap();
        let encoder = zstd::stream::write::Encoder::new(output, 1).unwrap();
        let mut builder = tar::Builder::new(encoder);
        let data = b"authenticated same-inode payload";
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        builder
            .append_data(&mut header, "content.txt", data.as_slice())
            .unwrap();
        builder.into_inner().unwrap().finish().unwrap();

        let original_bytes = fs::read(&archive).unwrap();
        let expected = super::super::signature::hex(&Sha256::digest(&original_bytes));
        let inode = std::os::unix::fs::MetadataExt::ino(&fs::metadata(&archive).unwrap());
        let verified =
            open_verified_archive(&archive, &expected, original_bytes.len() as u64).unwrap();

        let mut source = OpenOptions::new().write(true).open(&archive).unwrap();
        source.write_all(&vec![0xA5; original_bytes.len()]).unwrap();
        source.sync_all().unwrap();
        assert_eq!(
            std::os::unix::fs::MetadataExt::ino(&fs::metadata(&archive).unwrap()),
            inode
        );

        let stats =
            extract_tar_zst_file(verified, original_bytes.len() as u64, &destination).unwrap();
        assert_eq!(stats.files, 1);
        assert_eq!(fs::read(destination.join("content.txt")).unwrap(), data);
        assert_ne!(fs::read(&archive).unwrap(), original_bytes);
    }
}
