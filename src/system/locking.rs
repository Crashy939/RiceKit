// SPDX-License-Identifier: GPL-3.0-or-later
//! Exclusive, process-wide resource locking (FIX-001, VERIFY-006).
//!
//! Two advisory `flock(2)` locks are held: one on the state directory and one
//! on the config directory. Holding the config lock as well closes the gap
//! where two processes with different `XDG_STATE_HOME` values could modify the
//! same configuration tree. Locks are always acquired in the order state,
//! then config, to avoid deadlocks. Lock files are never deleted or replaced.

use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

use fs2::FileExt;

use crate::error::{Result, RiceKitError};

use super::filesystem::RicekitPaths;

/// Scope of the lock, documented for operators.
pub const LOCK_SCOPE: &str =
    "per-XDG-state and per-XDG-config directory (state, inventory, transactions, backups and all managed files)";

/// Guard holding both exclusive flocks. Dropping it releases them.
#[derive(Debug)]
pub struct StateLock {
    state_file: File,
    config_file: File,
    state_path: PathBuf,
    config_path: PathBuf,
}

impl StateLock {
    /// Acquires state lock first and config lock second, without waiting.
    pub fn acquire(paths: &RicekitPaths) -> Result<Self> {
        let state_path = paths.lock_file();
        let config_path = paths.config_dir().join("ricekit.lock");
        let state_file = lock_one(&state_path)?;
        let config_file = match lock_one(&config_path) {
            Ok(file) => file,
            Err(error) => {
                let _ = state_file.unlock();
                return Err(error);
            }
        };
        tracing::debug!(
            state = %state_path.display(),
            config = %config_path.display(),
            "exclusive state and config locks acquired"
        );
        Ok(Self {
            state_file,
            config_file,
            state_path,
            config_path,
        })
    }

    pub fn state_path(&self) -> &PathBuf {
        &self.state_path
    }

    pub fn config_path(&self) -> &PathBuf {
        &self.config_path
    }
}

/// Guard for library operations.
///
/// Lock order is always library -> state -> config. Every write command that
/// may touch the local library uses this guard, so no operation can deadlock
/// against the desktop engine's `StateLock`.
#[derive(Debug)]
pub struct LibraryLock {
    library_file: File,
    library_path: PathBuf,
    _state: StateLock,
}

impl LibraryLock {
    pub fn acquire(paths: &RicekitPaths) -> Result<Self> {
        let library_path = paths.data_dir().join("library.lock");
        let library_file = lock_one(&library_path)?;
        match StateLock::acquire(paths) {
            Ok(state) => {
                super::test_hooks::wait_at("lock_acquired");
                Ok(Self {
                    library_file,
                    library_path,
                    _state: state,
                })
            }
            Err(error) => {
                let _ = library_file.unlock();
                Err(error)
            }
        }
    }

    pub fn path(&self) -> &PathBuf {
        &self.library_path
    }
}

impl Drop for LibraryLock {
    fn drop(&mut self) {
        if let Err(error) = self.library_file.unlock() {
            tracing::warn!(error = %error, "could not release library lock");
        }
    }
}

fn lock_one(path: &Path) -> Result<File> {
    let parent = path.parent().unwrap_or_else(|| Path::new("/"));
    fs::create_dir_all(parent)?;
    // Canonicalize the parent so equivalent paths (symlinks, `..`, different
    // working directories) contend on the same inode.
    let canonical_parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
    let canonical_path = canonical_parent.join(path.file_name().unwrap_or_default());
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&canonical_path)?;
    match file.try_lock_exclusive() {
        Ok(()) => Ok(file),
        Err(error) => {
            if error.kind() == std::io::ErrorKind::WouldBlock
                || error.raw_os_error() == Some(11)
                || error.raw_os_error() == Some(35)
            {
                Err(RiceKitError::Busy(canonical_path))
            } else {
                Err(error.into())
            }
        }
    }
}

impl Drop for StateLock {
    fn drop(&mut self) {
        if let Err(error) = self.config_file.unlock() {
            tracing::warn!(error = %error, "could not release config lock");
        }
        if let Err(error) = self.state_file.unlock() {
            tracing::warn!(error = %error, "could not release state lock");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(root: &std::path::Path, config: &std::path::Path) -> RicekitPaths {
        RicekitPaths::new(
            config.to_path_buf(),
            root.join("data"),
            root.join("state"),
            root.join("cache"),
        )
    }

    #[test]
    fn exclusive_lock_blocks_second_acquirer_and_is_released_on_drop() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path(), &root.path().join("config"));
        let first = StateLock::acquire(&paths).unwrap();
        let second = StateLock::acquire(&paths);
        assert!(matches!(second, Err(RiceKitError::Busy(_))));
        drop(first);
        assert!(StateLock::acquire(&paths).is_ok());
    }

    #[test]
    fn lock_files_are_not_deleted() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path(), &root.path().join("config"));
        {
            let _lock = StateLock::acquire(&paths).unwrap();
            assert!(paths.lock_file().exists());
            assert!(paths.config_dir().join("ricekit.lock").exists());
        }
        assert!(paths.lock_file().exists());
        assert!(paths.config_dir().join("ricekit.lock").exists());
    }

    #[test]
    fn different_state_dirs_with_same_config_still_conflict() {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("shared-config");
        let a = paths(&root.path().join("a"), &config);
        let b = paths(&root.path().join("b"), &config);
        let _first = StateLock::acquire(&a).unwrap();
        let second = StateLock::acquire(&b);
        assert!(matches!(second, Err(RiceKitError::Busy(_))));
    }

    #[test]
    fn same_state_dir_with_different_configs_still_conflicts() {
        let root = tempfile::tempdir().unwrap();
        let state = root.path().join("shared-state");
        let a = RicekitPaths::new(
            root.path().join("config-a"),
            root.path().join("data"),
            state.clone(),
            root.path().join("cache"),
        );
        let b = RicekitPaths::new(
            root.path().join("config-b"),
            root.path().join("data"),
            state,
            root.path().join("cache"),
        );
        let _first = StateLock::acquire(&a).unwrap();
        let second = StateLock::acquire(&b);
        assert!(matches!(second, Err(RiceKitError::Busy(_))));
    }
}
