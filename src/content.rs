// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared content-security policy for untrusted package content.
//!
//! The policy is deliberately fail-closed. The core content layer never
//! invokes an image decoder; the GUI must use its separately verified helper
//! boundary, and unavailable or invalid preview paths remain inert.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use fs2::FileExt;
use tempfile::NamedTempFile;
use walkdir::WalkDir;

use crate::error::{Result, RiceKitError};

pub const MAX_PREVIEW_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_PREVIEW_WIDTH: u32 = 8192;
pub const MAX_PREVIEW_HEIGHT: u32 = 8192;
pub const MAX_PREVIEW_PIXELS: u64 = 25_000_000;
pub const MAX_DECODED_IMAGE_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_THUMBNAIL_DIMENSION: u32 = 640;
pub const MAX_CONCURRENT_DECODERS: usize = 2;
pub const MAX_MEMORY_CACHE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_DISK_CACHE_BYTES: u64 = 128 * 1024 * 1024;
pub const MAX_DECODE_MILLIS: u64 = 5_000;
pub const PREVIEW_POLICY_VERSION: &str = "preview-policy-v1-fail-closed";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewDecision {
    Rejected(&'static str),
    SandboxUnavailable,
}

/// Inspect a preview without decoding it.
pub fn preview_decision(path: &Path) -> PreviewDecision {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(_) => return PreviewDecision::Rejected("preview is unavailable"),
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return PreviewDecision::Rejected("preview is not a regular file");
    }
    if metadata.len() > MAX_PREVIEW_BYTES {
        return PreviewDecision::Rejected("preview exceeds the compressed input limit");
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return PreviewDecision::Rejected("preview format is not supported");
    }

    // No unrestricted in-process decoder is permitted. The GUI owns the
    // separate helper capability; this core decision remains conservative.
    PreviewDecision::SandboxUnavailable
}

pub fn sandbox_decoder_available() -> bool {
    false
}

/// Checks image dimensions before a decoder can allocate a pixel buffer.
pub fn checked_decoded_size(width: u32, height: u32, channels: u32) -> Result<u64> {
    if width == 0 || height == 0 || width > MAX_PREVIEW_WIDTH || height > MAX_PREVIEW_HEIGHT {
        return Err(RiceKitError::validation(
            "image dimensions exceed the content-security limit",
        ));
    }
    let pixels = u64::from(width)
        .checked_mul(u64::from(height))
        .ok_or_else(|| RiceKitError::validation("image pixel count overflow"))?;
    if pixels > MAX_PREVIEW_PIXELS {
        return Err(RiceKitError::validation(
            "image pixel count exceeds the content-security limit",
        ));
    }
    let bytes = pixels
        .checked_mul(u64::from(channels))
        .ok_or_else(|| RiceKitError::validation("decoded image size overflow"))?;
    if bytes > MAX_DECODED_IMAGE_BYTES {
        return Err(RiceKitError::validation(
            "decoded image allocation exceeds the content-security limit",
        ));
    }
    Ok(bytes)
}

/// Builds a cache identity from content and every policy-sensitive parameter.
pub fn thumbnail_cache_key(
    content_sha256: &str,
    width: u32,
    height: u32,
    policy_version: &str,
) -> Result<String> {
    if content_sha256.len() != 64 || !content_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(RiceKitError::security(
            "thumbnail cache identity must use a SHA-256 content digest",
        ));
    }
    if width == 0
        || height == 0
        || width > MAX_THUMBNAIL_DIMENSION
        || height > MAX_THUMBNAIL_DIMENSION
    {
        return Err(RiceKitError::validation(
            "thumbnail dimensions exceed the bounded policy",
        ));
    }
    Ok(format!(
        "{content_sha256}-{width}x{height}-{policy_version}"
    ))
}

/// Resolves a cache entry without accepting publisher-controlled path syntax.
pub fn thumbnail_cache_path(root: &Path, key: &str) -> Result<PathBuf> {
    if key.is_empty()
        || key.len() > 256
        || key.contains('/')
        || key.contains('\\')
        || key.contains('\0')
        || key == "."
        || key == ".."
    {
        return Err(RiceKitError::security("unsafe thumbnail cache identity"));
    }
    Ok(root.join(key).with_extension("thumb"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CacheUsage {
    pub entries: usize,
    pub bytes: u64,
}

fn cache_usage(root: &Path) -> Result<CacheUsage> {
    let mut usage = CacheUsage::default();
    if !root.exists() {
        return Ok(usage);
    }
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = entry.map_err(|error| RiceKitError::validation(error.to_string()))?;
        if entry.depth() == 0 {
            continue;
        }
        if entry.file_name() == ".cache.lock" {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() {
            return Err(RiceKitError::security(
                "symbolic links are not allowed in the thumbnail cache",
            ));
        }
        if metadata.is_file() {
            if metadata.nlink() > 1 {
                return Err(RiceKitError::security(
                    "hard links are not allowed in the thumbnail cache",
                ));
            }
            usage.entries += 1;
            usage.bytes = usage
                .bytes
                .checked_add(metadata.len())
                .ok_or_else(|| RiceKitError::validation("thumbnail cache size overflow"))?;
        }
    }
    Ok(usage)
}

/// Publishes a generated thumbnail atomically under a bounded private cache.
/// No decoder is called here; the caller must provide bytes produced by an
/// authorized sandbox and must not use this function for untrusted originals.
pub fn publish_thumbnail(root: &Path, key: &str, bytes: &[u8]) -> Result<PathBuf> {
    let target = thumbnail_cache_path(root, key)?;
    if bytes.len() as u64 > MAX_MEMORY_CACHE_BYTES {
        return Err(RiceKitError::validation(
            "thumbnail exceeds the memory-cache limit",
        ));
    }
    if let Ok(metadata) = fs::symlink_metadata(root) {
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(RiceKitError::security(
                "thumbnail cache root must be a regular directory",
            ));
        }
    }
    fs::create_dir_all(root)?;
    fs::set_permissions(root, fs::Permissions::from_mode(0o700))?;
    let lock_path = root.join(".cache.lock");
    if let Ok(metadata) = fs::symlink_metadata(&lock_path) {
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(RiceKitError::security(
                "thumbnail cache lock must be a regular file",
            ));
        }
    }
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&lock_path)?;
    lock.lock_exclusive()?;

    let mut usage = cache_usage(root)?;
    if let Ok(existing) = fs::symlink_metadata(&target) {
        if existing.file_type().is_symlink() || !existing.is_file() {
            return Err(RiceKitError::security(
                "thumbnail cache destination is not a regular file",
            ));
        }
        if existing.nlink() > 1 {
            return Err(RiceKitError::security(
                "thumbnail cache destination has unexpected hard links",
            ));
        }
        usage.bytes = usage.bytes.saturating_sub(existing.len());
        usage.entries = usage.entries.saturating_sub(1);
    }
    let required = usage
        .bytes
        .checked_add(bytes.len() as u64)
        .ok_or_else(|| RiceKitError::validation("thumbnail cache size overflow"))?;
    if required > MAX_DISK_CACHE_BYTES {
        let mut victims = cache_files(root)?;
        victims.sort_by_key(|path| {
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .unwrap_or(UNIX_EPOCH)
        });
        let mut current = usage.bytes;
        for victim in victims {
            if victim == target {
                continue;
            }
            let metadata = fs::symlink_metadata(&victim)?;
            if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.nlink() > 1 {
                return Err(RiceKitError::security(
                    "thumbnail cache eviction target is unsafe",
                ));
            }
            fs::remove_file(&victim)?;
            current = current.saturating_sub(metadata.len());
            if current
                .checked_add(bytes.len() as u64)
                .is_some_and(|total| total <= MAX_DISK_CACHE_BYTES)
            {
                break;
            }
        }
        if current
            .checked_add(bytes.len() as u64)
            .is_none_or(|total| total > MAX_DISK_CACHE_BYTES)
        {
            return Err(RiceKitError::validation(
                "thumbnail disk cache limit exceeded",
            ));
        }
    }
    let mut temporary = NamedTempFile::new_in(root)?;
    temporary.write_all(bytes)?;
    temporary.as_file_mut().sync_all()?;
    // Copy-and-rename through the descriptor-relative filesystem primitive;
    // persisting the temporary pathname directly would leave a parent
    // substitution window after the cache checks above.
    crate::system::filesystem::copy_file_atomic(temporary.path(), &target)?;
    lock.unlock()?;
    Ok(target)
}

fn cache_files(root: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in WalkDir::new(root).min_depth(1).max_depth(1).into_iter() {
        let entry = entry.map_err(|error| RiceKitError::validation(error.to_string()))?;
        if entry.file_name() == ".cache.lock" {
            continue;
        }
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.nlink() > 1 {
            return Err(RiceKitError::security(
                "thumbnail cache contains an unsafe eviction entry",
            ));
        }
        files.push(entry.path().to_path_buf());
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    #[test]
    fn preview_policy_fails_closed_without_a_sandbox() {
        let root = tempfile::tempdir().unwrap();
        let preview = root.path().join("preview.png");
        fs::write(&preview, b"not decoded").unwrap();
        assert_eq!(
            preview_decision(&preview),
            PreviewDecision::SandboxUnavailable
        );
        assert!(!sandbox_decoder_available());
    }

    #[test]
    fn preview_policy_rejects_symlinks_and_unsupported_formats() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("real.png");
        fs::write(&real, b"data").unwrap();
        let link = root.path().join("link.png");
        symlink(&real, &link).unwrap();
        assert_eq!(
            preview_decision(&link),
            PreviewDecision::Rejected("preview is not a regular file")
        );
        let svg = root.path().join("preview.svg");
        fs::write(&svg, b"<svg/>").unwrap();
        assert_eq!(
            preview_decision(&svg),
            PreviewDecision::Rejected("preview format is not supported")
        );
    }

    #[test]
    fn thumbnail_identity_is_bounded_and_content_derived() {
        let digest = "a".repeat(64);
        let key = thumbnail_cache_key(&digest, 640, 640, PREVIEW_POLICY_VERSION).unwrap();
        assert!(key.contains("640x640"));
        assert!(thumbnail_cache_path(Path::new("/tmp/cache"), &key).is_ok());
        assert!(thumbnail_cache_path(Path::new("/tmp/cache"), "../escape").is_err());
        assert!(thumbnail_cache_key(&digest, 641, 640, PREVIEW_POLICY_VERSION).is_err());
    }

    #[test]
    fn decoded_image_budget_uses_checked_arithmetic() {
        assert_eq!(checked_decoded_size(640, 640, 4).unwrap(), 1_638_400);
        assert!(checked_decoded_size(8192, 8192, 4).is_err());
        assert!(checked_decoded_size(u32::MAX, 2, 4).is_err());
    }

    #[test]
    fn thumbnail_publication_is_atomic_and_private() {
        let root = tempfile::tempdir().unwrap();
        let digest = "b".repeat(64);
        let key = thumbnail_cache_key(&digest, 64, 64, PREVIEW_POLICY_VERSION).unwrap();
        let target = publish_thumbnail(root.path(), &key, b"safe-thumbnail").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"safe-thumbnail");
        assert_eq!(
            fs::metadata(root.path()).unwrap().permissions().mode() & 0o777,
            0o700
        );
    }

    #[test]
    fn thumbnail_cache_rejects_hard_link_entries() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::NamedTempFile::new().unwrap();
        fs::write(outside.path(), b"outside").unwrap();
        fs::create_dir(root.path().join("cache")).unwrap();
        let cache = root.path().join("cache");
        let linked = cache.join("linked.thumb");
        fs::hard_link(outside.path(), &linked).unwrap();
        let digest = "c".repeat(64);
        let key = thumbnail_cache_key(&digest, 64, 64, PREVIEW_POLICY_VERSION).unwrap();
        assert!(publish_thumbnail(&cache, &key, b"new").is_err());
        assert_eq!(fs::read(outside.path()).unwrap(), b"outside");
    }

    #[test]
    fn concurrent_thumbnail_publication_keeps_complete_records() {
        let root = tempfile::tempdir().unwrap();
        let cache = root.path().to_path_buf();
        let handles: Vec<_> = (0..4)
            .map(|index| {
                let cache = cache.clone();
                std::thread::spawn(move || {
                    let digest = format!("{:064x}", index + 1);
                    let key = thumbnail_cache_key(&digest, 64, 64, PREVIEW_POLICY_VERSION).unwrap();
                    let bytes = vec![index as u8; 128];
                    let target = publish_thumbnail(&cache, &key, &bytes).unwrap();
                    assert_eq!(fs::read(target).unwrap(), bytes);
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        assert_eq!(cache_usage(&cache).unwrap().entries, 4);
    }
}
