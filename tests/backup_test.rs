// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for the backup subsystem.

use std::fs;
use std::path::{Path, PathBuf};

use ricekit::core::apply::{build_plan, OperationPlan};
use ricekit::core::backup::{self, RestoreStats};
use ricekit::manifest;
use ricekit::system::filesystem::RicekitPaths;

fn paths_for(root: &Path) -> RicekitPaths {
    RicekitPaths::new(
        root.join("config"),
        root.join("data"),
        root.join("state"),
        root.join("cache"),
    )
}

fn fixture(root: &Path) -> (RicekitPaths, OperationPlan, PathBuf) {
    let paths = paths_for(root);
    paths.ensure_all().unwrap();

    let rice_root = root.join("rice");
    let source = rice_root.join("dotfiles/hypr");
    fs::create_dir_all(&source).unwrap();
    fs::write(source.join("hyprland.conf"), b"new configuration").unwrap();

    let manifest = manifest::parse_str(
        r#"
schema_version = 1
[rice]
id = "backup-test"
name = "Backup Test"
version = "1.0.0"
author = "Tests"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
"#,
    )
    .unwrap();
    let plan = build_plan(&manifest, &rice_root, &paths).unwrap();
    (paths, plan, rice_root)
}

#[test]
fn backup_records_existing_files_only() {
    let root = tempfile::tempdir().unwrap();
    let (paths, plan, _) = fixture(root.path());

    let original = paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(original.parent().unwrap()).unwrap();
    fs::write(&original, b"original configuration").unwrap();

    let record = backup::create_backup(&plan, &paths, Some("backup-test")).unwrap();
    assert_eq!(record.metadata.planned.len(), 1);
    assert_eq!(record.metadata.files, vec!["hypr/hyprland.conf"]);
    assert!(record.dir.join("dotfiles/hypr/hyprland.conf").is_file());
    assert!(list_has(&paths, &record.id));

    let listed = backup::list_backups(&paths).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, record.id);
}

#[test]
fn backup_handles_files_created_during_apply() {
    let root = tempfile::tempdir().unwrap();
    let (paths, plan, _) = fixture(root.path());

    let record = backup::create_backup(&plan, &paths, Some("backup-test")).unwrap();
    assert!(record.metadata.files.is_empty());
    assert_eq!(record.metadata.planned.len(), 1);
}

#[test]
fn restore_brings_back_original_and_removes_new_files() {
    let root = tempfile::tempdir().unwrap();
    let (paths, plan, _) = fixture(root.path());

    let target = paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"original").unwrap();

    let record = backup::create_backup(&plan, &paths, None).unwrap();
    fs::write(&target, b"applied").unwrap();
    let stats = backup::restore_backup(&record, &paths).unwrap();

    assert_eq!(
        stats,
        RestoreStats {
            restored: 1,
            removed: 0
        }
    );
    assert_eq!(fs::read(&target).unwrap(), b"original");
}

#[test]
fn restore_deletes_files_that_did_not_exist() {
    let root = tempfile::tempdir().unwrap();
    let (paths, plan, _) = fixture(root.path());

    let target = paths.config_home.join("hypr/hyprland.conf");

    // The file only appears after the backup, just like an applied dotfile.
    let record = backup::create_backup(&plan, &paths, None).unwrap();
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"applied").unwrap();
    let stats = backup::restore_backup(&record, &paths).unwrap();

    assert_eq!(stats.removed, 1);
    assert!(!target.exists());
    assert!(!target.parent().unwrap().exists());
}

#[test]
fn standalone_backup_uses_managed_list() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths_for(root.path());
    paths.ensure_all().unwrap();
    let managed = paths.config_home.join("kitty/kitty.conf");
    fs::create_dir_all(managed.parent().unwrap()).unwrap();
    fs::write(&managed, b"font_family Mono").unwrap();

    let record = backup::backup_managed(
        &paths,
        &["kitty/kitty.conf".to_string()],
        Some("kitty-rice"),
    )
    .unwrap();
    assert_eq!(record.metadata.files, vec!["kitty/kitty.conf"]);
}

fn list_has(paths: &RicekitPaths, id: &str) -> bool {
    backup::list_backups(paths)
        .unwrap()
        .iter()
        .any(|record| record.id == id)
}
