// SPDX-License-Identifier: GPL-3.0-or-later
//! VERIFY-011: filesystem safety, including TOCTOU swaps (all synthetic).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

struct Sandbox {
    root: tempfile::TempDir,
    config: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        fs::create_dir_all(root.path().join("home")).unwrap();
        fs::create_dir_all(root.path().join("emptybin")).unwrap();
        fs::create_dir_all(config.join("hypr")).unwrap();
        fs::write(config.join("hypr/hyprland.conf"), b"original\n").unwrap();
        Self { root, config }
    }

    fn command(&self) -> Command {
        let mut command = Command::new(BIN);
        command.env_clear();
        command
            .env("PATH", self.root.path().join("emptybin"))
            .env("HOME", self.root.path().join("home"))
            .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
            .env_remove("XDG_CURRENT_DESKTOP")
            .env("XDG_CONFIG_HOME", &self.config)
            .env("XDG_DATA_HOME", self.root.path().join("data"))
            .env("XDG_STATE_HOME", self.root.path().join("state"))
            .env("XDG_CACHE_HOME", self.root.path().join("cache"));
        command
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        self.command().args(args).output().unwrap()
    }
}

fn rice(root: &std::path::Path, id: &str, extra: &str) -> PathBuf {
    let dir = root.join(id);
    fs::create_dir_all(dir.join("dotfiles/hypr")).unwrap();
    fs::write(dir.join("dotfiles/hypr/hyprland.conf"), b"applied\n").unwrap();
    fs::write(
        dir.join("rice.toml"),
        format!(
            "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\n{extra}\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n"
        ),
    )
    .unwrap();
    dir
}

fn pause_at_hook(sandbox: &Sandbox, hook: &str) -> (std::process::Child, PathBuf) {
    let marker = sandbox.root.path().join(format!("{hook}.marker"));
    let _ = fs::remove_file(&marker);
    let _ = fs::remove_file(marker.with_extension("release"));
    let child = sandbox
        .command()
        .env("RICEKIT_TEST_HOOK", hook)
        .env("RICEKIT_TEST_HOOK_FILE", &marker)
        .args([
            "apply",
            &rice(sandbox.root.path(), "swap-rice", "").to_string_lossy(),
            "--yes",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(marker.exists(), "hook {hook} was never reached");
    (child, marker)
}

#[test]
fn traversal_absolute_and_symlinks_are_rejected() {
    let sandbox = Sandbox::new();
    for manifest in [
        "target = \"../../etc\"",
        "target = \"/etc\"",
        "source = \"../../etc\"",
    ] {
        let dir = rice(sandbox.root.path(), "bad", "");
        let contents = fs::read_to_string(dir.join("rice.toml")).unwrap();
        fs::write(
            dir.join("rice.toml"),
            contents.replace("target = \"hypr\"", manifest),
        )
        .unwrap();
        let output = sandbox.run(&["validate", &dir.to_string_lossy()]);
        assert!(!output.status.success());
    }

    let outside = sandbox.root.path().join("outside.conf");
    fs::write(&outside, b"secret\n").unwrap();
    let target = sandbox.config.join("hypr/hyprland.conf");
    fs::remove_file(&target).unwrap();
    std::os::unix::fs::symlink(&outside, &target).unwrap();
    let dir = rice(sandbox.root.path(), "symlink-rice", "");
    let output = sandbox.run(&["apply", &dir.to_string_lossy(), "--yes"]);
    assert!(!output.status.success());
    assert_eq!(fs::read(&outside).unwrap(), b"secret\n");
}

#[test]
fn symlink_swapped_after_validation_is_rejected() {
    let sandbox = Sandbox::new();
    let (child, marker) = pause_at_hook(&sandbox, "before_files");
    let target = sandbox.config.join("hypr/hyprland.conf");
    let outside = sandbox.root.path().join("outside.conf");
    fs::write(&outside, b"secret\n").unwrap();
    fs::remove_file(&target).unwrap();
    std::os::unix::fs::symlink(&outside, &target).unwrap();
    fs::write(marker.with_extension("release"), "go").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("symbolic link"), "{stderr}");
    assert_eq!(fs::read(&outside).unwrap(), b"secret\n");
}

#[test]
fn directory_swapped_after_validation_is_rejected() {
    let sandbox = Sandbox::new();
    let (child, marker) = pause_at_hook(&sandbox, "before_files");
    let dir = sandbox.config.join("hypr");
    let replacement = sandbox.root.path().join("outside-dir");
    fs::create_dir_all(&replacement).unwrap();
    fs::remove_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&replacement, &dir).unwrap();
    fs::write(marker.with_extension("release"), "go").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("symbolic link"), "{stderr}");
}

#[test]
fn special_files_and_read_only_targets_are_handled() {
    let sandbox = Sandbox::new();
    let dir = rice(sandbox.root.path(), "special-rice", "");
    let target = sandbox.config.join("hypr/hyprland.conf");

    // FIFO where a regular file is expected.
    fs::remove_file(&target).unwrap();
    nixless_mkfifo(&target);
    let output = sandbox.run(&["apply", &dir.to_string_lossy(), "--yes"]);
    assert!(!output.status.success());

    // Read-only directory.
    fs::remove_file(&target).unwrap();
    fs::write(&target, b"original\n").unwrap();
    fs::set_permissions(
        sandbox.config.join("hypr"),
        fs::Permissions::from_mode(0o555),
    )
    .unwrap();
    let output = sandbox.run(&["apply", &dir.to_string_lossy(), "--yes"]);
    fs::set_permissions(
        sandbox.config.join("hypr"),
        fs::Permissions::from_mode(0o755),
    )
    .unwrap();
    assert!(!output.status.success());
    assert_eq!(fs::read(&target).unwrap(), b"original\n");
}

fn nixless_mkfifo(path: &std::path::Path) {
    let path = path.to_string_lossy();
    let status = Command::new("mkfifo").arg(path.as_ref()).status().unwrap();
    assert!(status.success(), "mkfifo not available");
}
