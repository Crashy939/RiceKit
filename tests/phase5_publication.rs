// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 5 package-file publication failure containment.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ricekit::library::{storage, Library};
use ricekit::remote::publish;
use ricekit::system::filesystem::RicekitPaths;

fn package(root: &Path, id: &str, version: &str, contents: &[u8]) -> std::path::PathBuf {
    let path = root.join(format!("{id}-{version}"));
    fs::create_dir_all(path.join("dotfiles/hypr")).unwrap();
    fs::write(path.join("dotfiles/hypr/hyprland.conf"), contents).unwrap();
    fs::write(
        path.join("rice.toml"),
        format!(
            "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"Phase 5 publication\"\nversion = \"{version}\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n"
        ),
    )
    .unwrap();
    path
}

#[test]
fn package_publication_failure_preserves_existing_version_and_retries() {
    let root = tempfile::tempdir().unwrap();
    let paths = RicekitPaths::new(
        root.path().join("config"),
        root.path().join("data"),
        root.path().join("state"),
        root.path().join("cache"),
    );
    paths.ensure_all().unwrap();
    let library = Library::open(&paths);
    let old = package(root.path(), "phase5-publication", "1.0.0", b"old\n");
    let candidate = package(root.path(), "phase5-publication", "2.0.0", b"new\n");
    library.import(&old, false).unwrap();
    let old_before = library.verify("phase5-publication@1.0.0").unwrap();

    let destination_parent = storage::rices_root(&paths).join("phase5-publication");
    fs::set_permissions(&destination_parent, fs::Permissions::from_mode(0o555)).unwrap();
    let failure = library.import(&candidate, false).unwrap_err();
    assert!(
        failure.to_string().contains("Permission denied")
            || failure.to_string().contains("permission denied")
    );

    let registry = library.registry().unwrap();
    assert!(registry.find("phase5-publication", "2.0.0").is_none());
    assert!(!storage::package_dir(&paths, "phase5-publication", "2.0.0")
        .unwrap()
        .exists());
    assert!(library
        .verify("phase5-publication@1.0.0")
        .unwrap()
        .issues
        .is_empty());
    assert_eq!(old_before.files, 2);
    assert!(fs::read_dir(storage::staging_root(&paths))
        .unwrap()
        .next()
        .is_none());

    fs::set_permissions(&destination_parent, fs::Permissions::from_mode(0o755)).unwrap();
    library.import(&candidate, false).unwrap();
    assert!(library
        .verify("phase5-publication@1.0.0")
        .unwrap()
        .issues
        .is_empty());
    assert!(library
        .verify("phase5-publication@2.0.0")
        .unwrap()
        .issues
        .is_empty());
    assert!(library.repair(false).unwrap().is_empty());
}

#[test]
fn archive_file_publication_failure_leaves_no_partial_archive_and_retries() {
    let root = tempfile::tempdir().unwrap();
    let source = package(
        root.path(),
        "phase5-archive-publication",
        "1.0.0",
        b"archive\n",
    );
    let destination_parent = root.path().join("readonly-publication");
    fs::create_dir(&destination_parent).unwrap();
    fs::set_permissions(&destination_parent, fs::Permissions::from_mode(0o555)).unwrap();
    let destination = destination_parent.join("phase5-archive-publication-1.0.0.tar.zst");

    let failure = publish::pack(&source, &destination).unwrap_err();
    assert!(
        failure.to_string().contains("Permission denied")
            || failure.to_string().contains("permission denied")
    );
    assert!(!destination.exists());
    assert!(source.join("rice.toml").is_file());
    assert!(source.join("dotfiles/hypr/hyprland.conf").is_file());

    fs::set_permissions(&destination_parent, fs::Permissions::from_mode(0o755)).unwrap();
    let packed = publish::pack(&source, &destination).unwrap();
    assert_eq!(packed.id, "phase5-archive-publication");
    assert_eq!(packed.version, "1.0.0");
    assert_eq!(packed.files, 2);
    assert!(destination.is_file());
    assert!(fs::metadata(&destination).unwrap().len() > 0);
}
