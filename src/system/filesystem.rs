// SPDX-License-Identifier: GPL-3.0-or-later
//! XDG-aware paths and filesystem primitives.
//!
//! Every write goes through [`atomic_write`] or [`copy_file_atomic`] so a
//! failed operation never leaves a half-written configuration file. Path
//! helpers reject absolute paths, `..`, `.` and symlinks before anything is
//! created or removed.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::BaseDirs;
use tempfile::NamedTempFile;
use walkdir::WalkDir;

use crate::error::{Result, RiceKitError};

use super::process;

/// XDG base directories used by RiceKit, already scoped to the `ricekit`
/// subdirectory where appropriate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RicekitPaths {
    pub config_home: PathBuf,
    pub data_home: PathBuf,
    pub state_home: PathBuf,
    pub cache_home: PathBuf,
}

impl RicekitPaths {
    /// Builds paths from the environment, respecting every XDG override.
    pub fn from_env() -> Self {
        if let Some(dirs) = BaseDirs::new() {
            let state = dirs
                .state_dir()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| dirs.data_dir().join("state"));
            return Self::new(
                dirs.config_dir().to_path_buf(),
                dirs.data_dir().to_path_buf(),
                state,
                dirs.cache_dir().to_path_buf(),
            );
        }

        // Extremely minimal fallback for environments without a home dir.
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::new(
            home.join(".config"),
            home.join(".local/share"),
            home.join(".local/state"),
            home.join(".cache"),
        )
    }

    /// Builds paths explicitly. Mainly used by tests.
    pub fn new(
        config_home: PathBuf,
        data_home: PathBuf,
        state_home: PathBuf,
        cache_home: PathBuf,
    ) -> Self {
        Self {
            config_home,
            data_home,
            state_home,
            cache_home,
        }
    }

    pub fn config_dir(&self) -> PathBuf {
        self.config_home.join("ricekit")
    }

    pub fn data_dir(&self) -> PathBuf {
        self.data_home.join("ricekit")
    }

    pub fn state_dir(&self) -> PathBuf {
        self.state_home.join("ricekit")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.cache_home.join("ricekit")
    }

    pub fn config_file(&self) -> PathBuf {
        self.config_dir().join("config.toml")
    }

    pub fn rices_dir(&self) -> PathBuf {
        self.data_dir().join("rices")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data_dir().join("backups")
    }

    pub fn state_file(&self) -> PathBuf {
        self.state_dir().join("state.toml")
    }

    pub fn transactions_dir(&self) -> PathBuf {
        self.state_dir().join("transactions")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.state_dir().join("logs")
    }

    pub fn temporary_dir(&self) -> PathBuf {
        self.cache_dir().join("temporary")
    }

    pub fn lock_file(&self) -> PathBuf {
        self.state_dir().join("ricekit.lock")
    }

    /// Creates the whole directory layout described in the specification.
    pub fn ensure_all(&self) -> Result<()> {
        for dir in [
            self.config_dir(),
            self.rices_dir(),
            self.backups_dir(),
            self.state_dir(),
            self.transactions_dir(),
            self.logs_dir(),
            self.cache_dir(),
            self.temporary_dir(),
        ] {
            fs::create_dir_all(&dir)?;
        }

        let config_file = self.config_file();
        if !config_file.exists() {
            atomic_write(
                &config_file,
                b"# RiceKit configuration (reserved for future versions)\nschema_version = 1\n",
            )?;
        }
        Ok(())
    }

    /// Resolves a manifest `target` to an absolute path under `$XDG_CONFIG_HOME`.
    pub fn config_target(&self, target: &str) -> Result<PathBuf> {
        let relative = safe_relative_path(target)?;
        Ok(self.config_home.join(relative))
    }
}

/// Validates a manifest-supplied relative path.
///
/// Rejects absolute paths, `~`, backslashes, NUL bytes, empty segments and
/// the special `.` / `..` components. This is the first line of defence
/// against path traversal.
pub fn safe_relative_path(raw: &str) -> Result<PathBuf> {
    if raw.trim().is_empty() {
        return Err(RiceKitError::security("path must not be empty"));
    }
    if raw.contains('\0') {
        return Err(RiceKitError::security("path contains a NUL byte"));
    }
    if raw.contains('\\') {
        return Err(RiceKitError::security(
            "path must use '/' as separator (backslashes are not allowed)",
        ));
    }
    if raw.starts_with('~') {
        return Err(RiceKitError::security(
            "path must be relative and must not start with '~'",
        ));
    }
    if Path::new(raw).is_absolute() {
        return Err(RiceKitError::security(format!(
            "absolute paths are not allowed: {raw}"
        )));
    }

    for segment in raw.split('/') {
        if segment.is_empty() {
            return Err(RiceKitError::security(format!(
                "path contains an empty segment: {raw}"
            )));
        }
        if segment == "." || segment == ".." {
            return Err(RiceKitError::security(format!(
                "path traversal is not allowed: {raw}"
            )));
        }
    }

    let path = Path::new(raw);
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            _ => {
                return Err(RiceKitError::security(format!(
                    "path contains an unsupported component: {raw}"
                )))
            }
        }
    }

    Ok(path.to_path_buf())
}

/// Ensures no component of `relative` (below `root`) is a symbolic link.
pub fn assert_no_symlinks(root: &Path, relative: &Path) -> Result<()> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        current.push(component);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(RiceKitError::security(format!(
                    "symbolic links are not allowed in rice paths: {}",
                    current.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}

/// Canonicalizes `path` and checks that it stays inside `root`.
pub fn canonicalize_within(root: &Path, path: &Path) -> Result<PathBuf> {
    let canonical_root = root.canonicalize()?;
    let canonical_path = path.canonicalize().map_err(|error| {
        RiceKitError::validation(format!("cannot resolve {}: {error}", path.display()))
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(RiceKitError::security(format!(
            "path escapes the rice directory: {}",
            path.display()
        )));
    }
    Ok(canonical_path)
}

/// Checks that no existing ancestor of `path` up to `boundary` is a symlink.
pub fn assert_no_symlink_ancestors(path: &Path, boundary: &Path) -> Result<()> {
    let mut current = path.to_path_buf();
    loop {
        if current == boundary {
            break;
        }
        if let Ok(metadata) = fs::symlink_metadata(&current) {
            if metadata.file_type().is_symlink() {
                return Err(RiceKitError::security(format!(
                    "symbolic link in target path: {}",
                    current.display()
                )));
            }
        }
        if !current.pop() {
            break;
        }
    }
    Ok(())
}

/// Writes bytes to `path` using a temporary file and an atomic rename.
pub fn atomic_write(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        RiceKitError::validation(format!("path has no parent directory: {}", path.display()))
    })?;
    fs::create_dir_all(parent)?;

    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file_mut().sync_all()?;
    temporary.persist(path).map_err(|error| {
        RiceKitError::Io(io::Error::other(format!(
            "cannot persist {}: {error}",
            path.display()
        )))
    })?;
    Ok(())
}

/// Writes bytes atomically and durably: fsync of the file, rename, and fsync
/// of the parent directory. Used for state and transaction records.
pub fn atomic_write_durable(path: &Path, contents: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or_else(|| {
        RiceKitError::validation(format!("path has no parent directory: {}", path.display()))
    })?;
    fs::create_dir_all(parent)?;

    let mut temporary = NamedTempFile::new_in(parent)?;
    temporary.write_all(contents)?;
    temporary.as_file_mut().sync_all()?;
    temporary.persist(path).map_err(|error| {
        RiceKitError::Io(io::Error::other(format!(
            "cannot persist {}: {error}",
            path.display()
        )))
    })?;
    super::metadata::sync_directory(parent)?;
    Ok(())
}

/// Copies a file atomically, avoiding partially written destinations.
pub fn copy_file_atomic(source: &Path, destination: &Path) -> Result<()> {
    let parent = destination.parent().ok_or_else(|| {
        RiceKitError::validation(format!(
            "path has no parent directory: {}",
            destination.display()
        ))
    })?;
    fs::create_dir_all(parent)?;

    let mut input = File::open(source)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    io::copy(&mut input, &mut temporary)?;
    temporary.as_file_mut().sync_all()?;
    temporary.persist(destination).map_err(|error| {
        RiceKitError::Io(io::Error::other(format!(
            "cannot persist {}: {error}",
            destination.display()
        )))
    })?;
    Ok(())
}

/// Lists regular files below `root`. Symbolic links are skipped on purpose.
pub fn list_files(root: &Path) -> Result<Vec<PathBuf>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in WalkDir::new(root).follow_links(false).into_iter() {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if metadata.is_file() && !metadata.file_type().is_symlink() {
            files.push(entry.into_path());
        }
    }
    files.sort();
    Ok(files)
}

/// Removes `path` if it is a regular file; symlinks are never followed.
pub fn remove_file_if_exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            fs::remove_file(path)?;
            Ok(true)
        }
        Ok(_) => Err(RiceKitError::security(format!(
            "refusing to remove non-regular path: {}",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Prunes empty directories upwards until `boundary` is reached.
pub fn prune_empty_dirs(path: &Path, boundary: &Path) -> Result<()> {
    let mut current = path.to_path_buf();
    while current != boundary && current.starts_with(boundary) {
        match fs::read_dir(&current) {
            Ok(entries) => {
                if entries.count() != 0 {
                    break;
                }
                fs::remove_dir(&current)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        }
        match current.parent() {
            Some(parent) => current = parent.to_path_buf(),
            None => break,
        }
    }
    Ok(())
}

/// Returns a compact, sortable timestamp such as `20261128-120000`.
pub fn timestamp_id() -> String {
    let (year, month, day, hour, minute, second, _) = split_system_time(SystemTime::now());
    format!("{year:04}{month:02}{day:02}-{hour:02}{minute:02}{second:02}")
}

/// Returns an RFC 3339 UTC timestamp such as `2026-11-28T12:00:00Z`.
pub fn now_rfc3339() -> String {
    format_rfc3339(SystemTime::now())
}

/// Formats a [`SystemTime`] as RFC 3339 UTC.
pub fn format_rfc3339(time: SystemTime) -> String {
    let (year, month, day, hour, minute, second, _) = split_system_time(time);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

fn split_system_time(time: SystemTime) -> (i64, u32, u32, u32, u32, u32, u32) {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = duration.as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let remainder = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    (
        year,
        month,
        day,
        (remainder / 3600) as u32,
        ((remainder % 3600) / 60) as u32,
        (remainder % 60) as u32,
        duration.subsec_millis(),
    )
}

/// Howard Hinnant's civil-from-days algorithm (proleptic Gregorian calendar).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    (year, month as u32, day as u32)
}

/// Logs a command and runs it directly (never through a shell).
pub fn run_command(program: &str, args: &[&str]) -> Result<std::process::Output> {
    tracing::debug!(program, ?args, "running command");
    process::run(program, args)
}

/// Opens (creating if needed) a log file in append mode.
pub fn open_append(path: &Path) -> Result<File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(OpenOptions::new().create(true).append(true).open(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_and_absolute_paths() {
        assert!(safe_relative_path("../etc/passwd").is_err());
        assert!(safe_relative_path("hypr/../../etc").is_err());
        assert!(safe_relative_path("/etc/passwd").is_err());
        assert!(safe_relative_path("hypr/./config").is_err());
        assert!(safe_relative_path("hypr//config").is_err());
        assert!(safe_relative_path("~user/config").is_err());
    }

    #[test]
    fn accepts_simple_relative_paths() {
        assert_eq!(safe_relative_path("hypr").unwrap(), PathBuf::from("hypr"));
        assert_eq!(
            safe_relative_path("waybar/config").unwrap(),
            PathBuf::from("waybar/config")
        );
    }

    #[test]
    fn timestamp_has_expected_shape() {
        let id = timestamp_id();
        assert_eq!(id.len(), 15);
        assert!(id.as_bytes()[8] == b'-');
        let stamp = now_rfc3339();
        assert_eq!(stamp.len(), 20);
        assert!(stamp.ends_with('Z'));
    }

    #[test]
    fn atomic_write_creates_parents() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/b/file.conf");
        atomic_write(&target, b"hello").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"hello");
    }
}
