// SPDX-License-Identifier: GPL-3.0-or-later
//! VERIFY-017: migration from v0.1.0 state and backup formats.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use ricekit::core::backup;
use ricekit::core::state;
use ricekit::system::filesystem::RicekitPaths;
use ricekit::system::metadata::FileMetadata;

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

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

    fn command(&self) -> std::process::Command {
        let mut command = std::process::Command::new(BIN);
        command.env_clear();
        command
            .env("PATH", self.root.path().join("emptybin"))
            .env("HOME", self.root.path().join("home"))
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            .env_remove("XDG_CURRENT_DESKTOP")
            .env("XDG_CONFIG_HOME", &self.paths.config_home)
            .env("XDG_DATA_HOME", &self.paths.data_home)
            .env("XDG_STATE_HOME", &self.paths.state_home)
            .env("XDG_CACHE_HOME", &self.paths.cache_home);
        command
    }
}

const LEGACY_STATE: &str = r#"
schema_version = 1
managed = ["hypr/hyprland.conf"]

[active]
rice_id = "tokyo-night"
version = "1.0.0"
applied_at = "2026-11-28T12:00:00Z"
name = "Tokyo Night"

[backup]
last_backup = "20261128-120000"

[components]
bar = "waybar"
"#;

fn rice(root: &std::path::Path, id: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(dir.join("dotfiles/hypr")).unwrap();
    fs::write(dir.join("dotfiles/hypr/hyprland.conf"), b"new\n").unwrap();
    fs::write(
        dir.join("rice.toml"),
        format!(
            "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n"
        ),
    )
    .unwrap();
    dir
}

#[test]
fn valid_v0_state_is_migrated_once_and_preserved() {
    let sandbox = Sandbox::new();
    fs::write(sandbox.paths.state_file(), LEGACY_STATE).unwrap();
    let migrated_in_memory = state::load(&sandbox.paths).unwrap();
    assert_eq!(
        migrated_in_memory.declared_components.get("bar").unwrap(),
        "waybar"
    );
    let r = rice(sandbox.root.path(), "migrate-rice");
    for _ in 0..2 {
        let output = sandbox
            .command()
            .args(["apply", &r.to_string_lossy(), "--yes"])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let current = state::load(&sandbox.paths).unwrap();
    assert_eq!(current.schema_version, 2);
    let copies: Vec<_> = fs::read_dir(sandbox.paths.state_dir())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("state-v1-"))
        .collect();
    assert_eq!(copies.len(), 1, "migration must be idempotent");
}

#[test]
fn damaged_v0_state_is_reported() {
    let sandbox = Sandbox::new();
    fs::write(
        sandbox.paths.state_file(),
        "schema_version = 1\nactive = [[[\n",
    )
    .unwrap();
    let output = sandbox.command().arg("status").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot read"));
}

#[test]
fn old_backup_without_metadata_sidecar_restores_content() {
    let sandbox = Sandbox::new();
    let target = sandbox.paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"original\n").unwrap();
    let backup =
        backup::backup_managed(&sandbox.paths, &["hypr/hyprland.conf".into()], None).unwrap();
    let sidecar = backup.dir.join("file-metadata.toml");
    assert!(sidecar.exists());
    fs::remove_file(&sidecar).unwrap();
    fs::write(&target, b"changed\n").unwrap();
    let stats = backup::restore_backup(&backup, &sandbox.paths).unwrap();
    assert_eq!(stats.restored, 1);
    assert_eq!(fs::read(&target).unwrap(), b"original\n");
}

#[test]
fn unknown_permissions_are_not_invented() {
    let sandbox = Sandbox::new();
    let target = sandbox.paths.config_home.join("hypr/hyprland.conf");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"original\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    let metadata = FileMetadata::capture(&target, true).unwrap();
    assert!(metadata.sha256.is_some());
    fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
    metadata.restore_to(&target).unwrap();
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    // Ownership is recorded but never changed by restoration.
    assert_eq!(
        FileMetadata::capture(&target, true).unwrap().uid,
        metadata.uid
    );
}
