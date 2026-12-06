// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 4 process-interruption recovery at library publication.

use std::fs;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

fn run(root: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .env_clear()
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .args(args)
        .output()
        .unwrap()
}

fn spawn_import(root: &std::path::Path, package: &std::path::Path, hook: &str) -> Child {
    let marker = root.join(format!("{hook}.marker"));
    Command::new(BIN)
        .env_clear()
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .env("RICEKIT_TEST_HOOK", hook)
        .env("RICEKIT_TEST_HOOK_FILE", marker)
        .env("RICEKIT_TEST_HOOK_TIMEOUT_SECS", "30")
        .arg("import")
        .arg(package)
        .spawn()
        .unwrap()
}

fn run_interrupted_import(hook: &str, id: &str) {
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("package");
    fs::create_dir_all(package.join("dotfiles/hypr")).unwrap();
    fs::write(
        package.join("rice.toml"),
        format!(
            "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"Phase 4 interruption\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n"
        ),
    )
    .unwrap();
    fs::write(
        package.join("dotfiles/hypr/hyprland.conf"),
        b"general { gaps_in = 4 }\n",
    )
    .unwrap();

    let marker = root.path().join(format!("{hook}.marker"));
    let mut child = spawn_import(root.path(), &package, hook);
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(marker.exists(), "interruption hook was not reached: {hook}");

    let result = unsafe { libc::kill(child.id() as i32, libc::SIGKILL) };
    assert_eq!(result, 0, "failed to interrupt import at {hook}");
    let status = child.wait().unwrap();
    assert!(
        !status.success(),
        "interrupted import unexpectedly succeeded"
    );

    let package_dir = root
        .path()
        .join("data/ricekit/library/rices")
        .join(id)
        .join("1.0.0");
    assert!(package_dir.join("rice.toml").is_file());
    assert!(package_dir.join("ricekit-integrity.toml").is_file());
    let registry = root.path().join("state/ricekit/library.toml");
    assert!(!registry.exists() || !fs::read_to_string(&registry).unwrap().contains(id));

    let repaired = run(root.path(), &["library", "repair"]);
    assert!(
        repaired.status.success(),
        "repair failed: {}",
        String::from_utf8_lossy(&repaired.stderr)
    );
    let verified = run(root.path(), &["verify", id]);
    assert!(
        verified.status.success(),
        "verification failed: {}",
        String::from_utf8_lossy(&verified.stderr)
    );
    let checked = run(root.path(), &["library", "check"]);
    assert!(
        checked.status.success(),
        "library check failed: {}",
        String::from_utf8_lossy(&checked.stderr)
    );
}

#[test]
fn interrupted_after_package_rename_is_repaired_without_data_loss() {
    run_interrupted_import("library_published", "phase4-interrupt-published");
}

#[test]
fn interrupted_before_registry_persistence_is_repaired_idempotently() {
    run_interrupted_import("library_registry_write", "phase4-interrupt-registry");
}
