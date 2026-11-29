// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for manifest parsing and validation.

use std::path::{Path, PathBuf};

use ricekit::manifest::{self, Manifest};

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("examples")
}

fn tokyo_dir() -> PathBuf {
    examples_dir().join("tokyo-night")
}

fn original_manifest() -> String {
    std::fs::read_to_string(tokyo_dir().join("rice.toml")).unwrap()
}

fn parse(contents: &str) -> Manifest {
    manifest::parse_str(contents).expect("manifest should parse")
}

#[test]
fn parses_bundled_example() {
    let (root, manifest) = manifest::load_rice(&tokyo_dir()).unwrap();
    assert!(root.ends_with("tokyo-night"));
    assert_eq!(manifest.schema_version, 1);
    assert_eq!(manifest.rice.id, "tokyo-night");
    assert_eq!(manifest.rice.name, "Tokyo Night");
    assert_eq!(manifest.components.compositor.as_deref(), Some("hyprland"));
    assert_eq!(manifest.dotfiles.len(), 5);
    assert_eq!(manifest.assets.preview.as_deref(), Some("preview.webp"));
}

#[test]
fn validates_bundled_example() {
    let (root, manifest) = manifest::load_rice(&tokyo_dir()).unwrap();
    let report = manifest::validate_manifest(&manifest, &root).unwrap();
    assert!(!report.is_clean());
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("exec-once")));
    assert!(report
        .warnings
        .iter()
        .any(|warning| warning.contains("trusted local sources")));
}

#[test]
fn parses_second_example_for_switching() {
    let (_, manifest) = manifest::load_rice(&examples_dir().join("nord-frost")).unwrap();
    assert_eq!(manifest.rice.id, "nord-frost");
    assert_eq!(manifest.dotfiles.len(), 2);
}

#[test]
fn detects_unsupported_schema_version() {
    let contents = original_manifest().replace("schema_version = 1", "schema_version = 2");
    let manifest = parse(&contents);
    let error = manifest::validate_manifest(&manifest, &tokyo_dir())
        .unwrap_err()
        .to_string();
    assert!(error.contains("unsupported schema_version"), "{error}");
}

#[test]
fn detects_path_traversal_in_sources() {
    let contents = original_manifest().replace(
        "source = \"dotfiles/hypr\"",
        "source = \"../dotfiles/hypr\"",
    );
    let manifest = parse(&contents);
    assert!(manifest::validate_manifest(&manifest, &tokyo_dir()).is_err());
}

#[test]
fn detects_absolute_target_paths() {
    let contents = original_manifest().replace("target = \"hypr\"", "target = \"/etc/hypr\"");
    let manifest = parse(&contents);
    assert!(manifest::validate_manifest(&manifest, &tokyo_dir()).is_err());
}

#[test]
fn detects_missing_dotfile_source() {
    let contents = original_manifest().replace(
        "source = \"dotfiles/hypr\"",
        "source = \"dotfiles/does-not-exist\"",
    );
    let manifest = parse(&contents);
    let error = manifest::validate_manifest(&manifest, &tokyo_dir())
        .unwrap_err()
        .to_string();
    assert!(error.contains("dotfile source missing"), "{error}");
}

#[test]
fn detects_unknown_component() {
    let contents = original_manifest().replace("bar = \"waybar\"", "bar = \"unknown-bar\"");
    let manifest = parse(&contents);
    let error = manifest::validate_manifest(&manifest, &tokyo_dir())
        .unwrap_err()
        .to_string();
    assert!(error.contains("no registered adapter"), "{error}");
}

#[test]
fn detects_missing_manifest_file() {
    let directory = tempfile::tempdir().unwrap();
    assert!(manifest::load_rice(directory.path()).is_err());
}
