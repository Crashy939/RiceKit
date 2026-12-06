// SPDX-License-Identifier: GPL-3.0-or-later
//! v0.2.0 local library regression tests.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ricekit::core::LibraryLock;
use ricekit::library::{query::Filters, JsonOutput, Library};
use ricekit::system::filesystem::RicekitPaths;

struct Sandbox {
    root: tempfile::TempDir,
    paths: RicekitPaths,
}

impl Sandbox {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = RicekitPaths::new(
            root.path().join("config"),
            root.path().join("data"),
            root.path().join("state"),
            root.path().join("cache"),
        );
        paths.ensure_all().unwrap();
        Self { root, paths }
    }

    fn rice(&self, id: &str, version: &str, content: &str, tags: &[&str]) -> PathBuf {
        let dir = self.root.path().join(format!("{id}-{version}"));
        fs::create_dir_all(dir.join("dotfiles/hypr")).unwrap();
        fs::write(dir.join("dotfiles/hypr/hyprland.conf"), content).unwrap();
        fs::write(
            dir.join("rice.toml"),
            format!(
                "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"{version}\"\nauthor = \"QA\"\ndescription = \"A rice\"\nlicense = \"MIT\"\ntags = [{}]\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n",
                tags.iter().map(|tag| format!("\"{tag}\"")).collect::<Vec<_>>().join(", ")
            ),
        )
        .unwrap();
        dir
    }
}

#[test]
fn import_is_idempotent_and_detects_conflicts() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("tokyo-night", "1.0.0", "a\n", &["dark"]);
    let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
    let first = library.import(&source, false).unwrap();
    assert!(!first.duplicate);
    let second = library.import(&source, false).unwrap();
    assert!(second.duplicate);

    let conflict = sandbox.rice("tokyo-night", "1.0.0", "different\n", &["dark"]);
    assert!(library.import(&conflict, false).is_err());
}

#[test]
fn versions_and_favorites_work() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        for version in ["1.0.0", "1.10.0", "2.0.0-beta.1"] {
            let source = sandbox.rice("tokyo-night", version, "a\n", &["dark"]);
            library.import(&source, false).unwrap();
        }
    }
    let resolved = library.resolve("tokyo-night").unwrap();
    assert_eq!(resolved.version, "1.10.0");
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library
            .favorite("tokyo-night", Some("1.0.0"), true)
            .unwrap();
    }
    let favorites = library
        .list(&Filters {
            favorites: true,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(favorites.len(), 1);
    assert_eq!(favorites[0].version, "1.10.0");
    let found = library.search("DARK", &Filters::default()).unwrap();
    assert_eq!(found.len(), 1);
}

#[test]
fn integrity_detects_tampering_and_blocks_apply() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("rice", "1.0.0", "original\n", &[]);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library.import(&source, false).unwrap();
    }
    assert!(library.verify("rice").unwrap().issues.is_empty());
    let package = sandbox
        .paths
        .data_dir()
        .join("library/rices/rice/1.0.0/dotfiles/hypr/hyprland.conf");
    fs::write(&package, b"tampered\n").unwrap();
    assert!(!library.verify("rice").unwrap().issues.is_empty());
    assert!(library.resolve("rice").is_err());
}

#[test]
fn json_output_is_valid() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("rice", "1.0.0", "a\n", &["dark"]);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library.import(&source, false).unwrap();
    }
    let records = library.list(&Filters::default()).unwrap();
    let rendered = JsonOutput::from_records(&records, None).render().unwrap();
    let value: serde_json::Value = serde_json::from_str(&rendered).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["rices"][0]["id"], "rice");
}

#[test]
fn remove_protects_the_active_rice() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("rice", "1.0.0", "a\n", &[]);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library.import(&source, false).unwrap();
    }
    let active = ricekit::core::state::AppState {
        schema_version: 2,
        active: Some(ricekit::core::state::ActiveRice {
            rice_id: "rice".into(),
            version: "1.0.0".into(),
            applied_at: "2026-11-28T12:00:00Z".into(),
            name: "rice".into(),
        }),
        ..Default::default()
    };
    ricekit::core::state::save(&sandbox.paths, &active).unwrap();
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        assert!(library.remove("rice", None, false, None).is_err());
    }
}

#[test]
fn export_rejects_tampered_symlink_without_copying_outside_content() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("export-test", "1.0.0", "safe\n", &[]);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library.import(&source, false).unwrap();
    }

    let package = sandbox
        .paths
        .data_dir()
        .join("library/rices/export-test/1.0.0");
    let outside = sandbox.root.path().join("outside-secret");
    fs::write(&outside, b"must not be copied\n").unwrap();
    symlink(&outside, package.join("dotfiles/hypr/secret.conf")).unwrap();

    let destination = sandbox.root.path().join("exported");
    let error = library
        .export("export-test@1.0.0", &destination)
        .unwrap_err();
    assert!(error.to_string().contains("symbolic link"));
    assert!(!destination
        .join("export-test/1.0.0/dotfiles/hypr/secret.conf")
        .exists());
    assert_eq!(fs::read(&outside).unwrap(), b"must not be copied\n");
}

#[test]
fn export_rejects_symlinked_destination_before_outside_creation() {
    let sandbox = Sandbox::new();
    let library = Library::open(&sandbox.paths);
    let source = sandbox.rice("export-destination", "1.0.0", "safe\n", &[]);
    {
        let _lock = LibraryLock::acquire(&sandbox.paths).unwrap();
        library.import(&source, false).unwrap();
    }

    let outside = tempfile::tempdir().unwrap();
    let destination = sandbox.root.path().join("export-link");
    symlink(outside.path(), &destination).unwrap();

    let error = library
        .export("export-destination@1.0.0", &destination)
        .unwrap_err();
    assert!(error.to_string().contains("symbolic link"));
    assert!(!outside.path().join("export-destination").exists());
}
