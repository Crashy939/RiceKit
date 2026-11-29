// SPDX-License-Identifier: GPL-3.0-or-later
//! Reusable presentation-model helpers for the RiceKit GUI.
//!
//! These helpers are deliberately free of GTK types so they can be tested in
//! headless unit tests. They enforce the security boundaries that the widgets
//! rely on before any untrusted package content reaches a GTK widget.

use std::fs;
use std::path::Path;

pub const MAX_PREVIEW_BYTES: u64 = 16 * 1024 * 1024;
pub const MAX_TEXT_CHARS: usize = 4096;

/// Bounded pre-check before any image decoder sees an untrusted preview.
///
/// GTK's `Picture` widget is only given a path after this check passes. SVG is
/// rejected outright: untrusted packages must never cause active SVG content
/// to be rendered by the application.
pub fn preview_allowed(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() || metadata.len() > MAX_PREVIEW_BYTES {
        return false;
    }
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(extension.as_str(), "png" | "webp" | "jpg" | "jpeg")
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
        fs::write(&good, b"small").unwrap();
        assert!(preview_allowed(&good));

        let svg = root.path().join("preview.svg");
        fs::write(&svg, b"small").unwrap();
        assert!(!preview_allowed(&svg));

        let missing = root.path().join("missing.png");
        assert!(!preview_allowed(&missing));

        // Oversized compressed data is rejected before any decoder runs.
        let oversized = root.path().join("preview.png");
        let file = fs::File::create(&oversized).unwrap();
        file.set_len(MAX_PREVIEW_BYTES + 1).unwrap();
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
}
