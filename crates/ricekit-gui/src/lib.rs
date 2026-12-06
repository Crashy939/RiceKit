// SPDX-License-Identifier: GPL-3.0-or-later
//! Reusable presentation-model helpers for the RiceKit GUI.
//!
//! These helpers are deliberately free of GTK types so they can be tested in
//! headless unit tests. They enforce the security boundaries that the widgets
//! rely on before any untrusted package content reaches a GTK widget.

use std::path::{Path, PathBuf};

pub mod preview;

pub const MAX_TEXT_CHARS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathEntryKind {
    Directory,
    File,
}

/// Validate a path entered explicitly by the user.
///
/// The GUI passes the resulting path directly to the existing engine worker;
/// this function deliberately performs no shell expansion, interpolation or
/// command execution.
pub fn validate_path_entry(input: &str, kind: PathEntryKind) -> Result<PathBuf, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("A path is required.".to_string());
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err("Enter an absolute path.".to_string());
    }
    let valid = match kind {
        PathEntryKind::Directory => path.is_dir(),
        PathEntryKind::File => path.is_file(),
    };
    if !valid {
        return Err(format!(
            "Path does not name an existing {}: {trimmed}",
            match kind {
                PathEntryKind::Directory => "directory",
                PathEntryKind::File => "file",
            }
        ));
    }
    Ok(path)
}

pub fn library_filter_matches(
    metadata: &str,
    query: &str,
    favorites: bool,
    compatible: bool,
) -> bool {
    let metadata = metadata.to_ascii_lowercase();
    let query = query.to_ascii_lowercase();
    metadata.contains(&query)
        && (!favorites || metadata.contains("favorite=true"))
        && (!compatible || metadata.contains("integrity=verified"))
}

/// Returns true only when the shared content policy authorizes a sandboxed
/// decoder and the separate helper executable is available beside RiceKit.
/// The helper is intentionally required at runtime; a missing deployment
/// falls back to the inert placeholder.
pub fn preview_allowed(path: &Path) -> bool {
    matches!(
        ricekit::content::preview_decision(path),
        ricekit::content::PreviewDecision::SandboxUnavailable
    ) && preview::helper_available()
}

/// Render untrusted package metadata as inert plain text.
///
/// Removes C0/C1 control characters, flattens embedded newlines in fields
/// that must occupy a single line, and bounds the length. The result is safe
/// to pass to `gtk::Label::set_text` (never `set_markup`).
pub fn plain_text(input: &str, single_line: bool) -> String {
    let filtered: String = input
        .chars()
        .filter(|c| {
            let code = *c as u32;
            !((code < 0x20 && !matches!(c, '\n' | '\t')) || (0x7f..=0x9f).contains(&code))
        })
        .take(MAX_TEXT_CHARS)
        .collect();
    if single_line {
        filtered
            .replace(['\n', '\r', '\t'], " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        filtered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_rejects_unsupported_and_oversized_files() {
        let root = tempfile::tempdir().unwrap();
        let good = root.path().join("preview.webp");
        std::fs::write(&good, b"small").unwrap();
        assert_eq!(preview_allowed(&good), preview::helper_available());

        let svg = root.path().join("preview.svg");
        std::fs::write(&svg, b"small").unwrap();
        assert!(!preview_allowed(&svg));

        let missing = root.path().join("missing.png");
        assert!(!preview_allowed(&missing));

        // Oversized compressed data is rejected before any decoder runs.
        let oversized = root.path().join("preview.png");
        let file = std::fs::File::create(&oversized).unwrap();
        file.set_len(ricekit::content::MAX_PREVIEW_BYTES + 1)
            .unwrap();
        assert!(!preview_allowed(&oversized));
    }

    #[test]
    fn metadata_is_rendered_as_inert_plain_text() {
        let hostile = "Evil <b>name</b>\u{0007}\nsecond line\t<span color='red'>x</span>";
        let sanitized = plain_text(hostile, true);
        assert_eq!(
            sanitized,
            "Evil <b>name</b> second line <span color='red'>x</span>"
        );
        assert!(!sanitized.contains('\u{0007}'));
        assert!(!sanitized.contains('\n'));
    }

    #[test]
    fn metadata_length_is_bounded() {
        let long = "x".repeat(MAX_TEXT_CHARS * 2);
        assert_eq!(plain_text(&long, false).len(), MAX_TEXT_CHARS);
    }

    #[test]
    fn explicit_path_entry_validation_is_strict_and_shell_free() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("key.pub");
        std::fs::write(&file, "public-key").unwrap();
        assert_eq!(
            validate_path_entry(file.to_str().unwrap(), PathEntryKind::File).unwrap(),
            file
        );
        assert!(validate_path_entry("$HOME/key.pub", PathEntryKind::File).is_err());
        assert!(validate_path_entry("relative/path", PathEntryKind::Directory).is_err());
        assert!(validate_path_entry(file.to_str().unwrap(), PathEntryKind::Directory).is_err());
    }

    #[test]
    fn library_filter_matches_query_and_flags() {
        let remote = "remote-theme remote theme gatea favorite=false integrity=verified";
        assert!(library_filter_matches(remote, "REMOTE-THEME", false, false));
        assert!(!library_filter_matches(remote, "other", false, false));
        assert!(!library_filter_matches(remote, "remote", true, false));
        assert!(library_filter_matches(remote, "remote", false, true));
    }
}
