// SPDX-License-Identifier: GPL-3.0-or-later
//! End-to-end tests for apply, switching and rollback.

use std::fs;
use std::path::{Path, PathBuf};

use ricekit::core::apply::{build_plan, execute_apply, PreparedApply};
use ricekit::core::backup;
use ricekit::core::rollback;
use ricekit::core::state;
use ricekit::manifest::{self, Manifest, ValidationReport};
use ricekit::system::filesystem::RicekitPaths;

fn paths_for(root: &Path) -> RicekitPaths {
    let paths = RicekitPaths::new(
        root.join("config"),
        root.join("data"),
        root.join("state"),
        root.join("cache"),
    );
    paths.ensure_all().unwrap();
    paths
}

fn write_rice(root: &Path, id: &str, hypr: &str, bar: &str) -> (Manifest, PathBuf) {
    let rice_root = root.join("rices").join(id);
    let hypr_source = rice_root.join("dotfiles/hypr");
    let bar_source = rice_root.join("dotfiles/waybar");
    fs::create_dir_all(&hypr_source).unwrap();
    fs::create_dir_all(&bar_source).unwrap();
    fs::write(hypr_source.join("hyprland.conf"), hypr).unwrap();
    fs::write(bar_source.join("config"), bar).unwrap();

    let contents = format!(
        r#"
schema_version = 1
[rice]
id = "{id}"
name = "Test {id}"
version = "1.0.0"
author = "Tests"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
[[dotfiles]]
source = "dotfiles/waybar"
target = "waybar"
"#
    );
    (manifest::parse_str(&contents).unwrap(), rice_root)
}

fn prepared(paths: &RicekitPaths, manifest: Manifest, root: PathBuf) -> PreparedApply {
    let plan = build_plan(&manifest, &root, paths).unwrap();
    PreparedApply {
        manifest,
        rice_root: root,
        plan,
        validation: ValidationReport::default(),
        compatibility_warnings: Vec::new(),
        optional_missing: Vec::new(),
    }
}

fn read(paths: &RicekitPaths, relative: &str) -> String {
    fs::read_to_string(paths.config_home.join(relative)).unwrap()
}

#[test]
fn applying_and_rolling_back_restores_previous_configuration() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths_for(root.path());

    let hypr_conf = paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(hypr_conf.parent().unwrap()).unwrap();
    fs::write(&hypr_conf, b"original configuration").unwrap();

    let (manifest, rice_root) = write_rice(root.path(), "rice-a", "rice-a config", "rice-a bar");
    let outcome = execute_apply(&prepared(&paths, manifest, rice_root), &paths).unwrap();
    assert_eq!(outcome.files_applied, 2);
    assert_eq!(read(&paths, "hypr/hyprland.conf"), "rice-a config");
    assert_eq!(read(&paths, "waybar/config"), "rice-a bar");

    let current = state::load(&paths).unwrap();
    assert_eq!(current.active.unwrap().rice_id, "rice-a");
    assert_eq!(current.managed.len(), 2);

    let result = rollback::rollback(&paths, None).unwrap();
    assert_eq!(result.restored, 1);
    assert_eq!(result.removed, 1);
    assert_eq!(read(&paths, "hypr/hyprland.conf"), "original configuration");
    assert!(!paths.config_home.join("waybar/config").exists());

    let current = state::load(&paths).unwrap();
    assert!(current.active.is_none());
    assert!(current.managed.is_empty());
}

#[test]
fn switching_two_rices_and_rolling_back_twice_returns_to_original() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths_for(root.path());

    let hypr_conf = paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(hypr_conf.parent().unwrap()).unwrap();
    fs::write(&hypr_conf, b"original").unwrap();

    let (manifest_a, root_a) = write_rice(root.path(), "rice-a", "rice-a", "bar-a");
    execute_apply(&prepared(&paths, manifest_a, root_a), &paths).unwrap();

    let (manifest_b, root_b) = write_rice(root.path(), "rice-b", "rice-b", "bar-b");
    execute_apply(&prepared(&paths, manifest_b, root_b), &paths).unwrap();

    assert_eq!(read(&paths, "hypr/hyprland.conf"), "rice-b");
    assert_eq!(read(&paths, "waybar/config"), "bar-b");
    let backups = backup::list_backups(&paths).unwrap();
    assert_eq!(backups.len(), 2);

    // Undo the second apply: rice A comes back.
    rollback::rollback(&paths, None).unwrap();
    assert_eq!(read(&paths, "hypr/hyprland.conf"), "rice-a");
    assert_eq!(read(&paths, "waybar/config"), "bar-a");

    // Undo the first apply using the older backup: the original comes back.
    let remaining = backup::list_backups(&paths).unwrap();
    // v0.1.1 adds a safety backup before each rollback.
    assert_eq!(remaining.len(), 3);
    let older = remaining.last().unwrap().id.clone();
    let result = rollback::rollback(&paths, Some(&older)).unwrap();
    assert_eq!(result.restored, 1);
    assert_eq!(result.removed, 1);
    assert_eq!(read(&paths, "hypr/hyprland.conf"), "original");
    assert!(!paths.config_home.join("waybar/config").exists());
}

#[test]
fn state_is_not_updated_when_a_backup_cannot_be_created() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths_for(root.path());

    // A directory where a config file is expected makes the backup fail.
    fs::create_dir_all(paths.config_home.join("hypr/hyprland.conf")).unwrap();

    let (manifest, rice_root) = write_rice(root.path(), "rice-a", "rice-a", "bar-a");
    let result = execute_apply(&prepared(&paths, manifest, rice_root), &paths);
    assert!(result.is_err());

    let current = state::load(&paths).unwrap();
    assert!(current.active.is_none());
    assert!(current.managed.is_empty());
}
