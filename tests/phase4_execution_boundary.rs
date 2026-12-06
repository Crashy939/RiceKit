// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 4 harmless execution-boundary sentinels.

use std::fs;
use std::process::Command;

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

#[test]
fn local_import_info_and_verify_do_not_execute_configuration_sentinels() {
    let root = tempfile::tempdir().unwrap();
    let package = root.path().join("sentinel-package");
    let sentinel = root.path().join("must-not-exist");
    fs::create_dir_all(package.join("dotfiles/hypr")).unwrap();
    fs::write(
        package.join("rice.toml"),
        "schema_version = 1\n[rice]\nid = \"phase4-sentinel\"\nname = \"Phase 4 Sentinel\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n",
    )
    .unwrap();
    fs::write(
        package.join("dotfiles/hypr/hyprland.conf"),
        format!("exec-once = \"touch {}\"\n", sentinel.display()),
    )
    .unwrap();

    let validate = run(root.path(), &["validate", package.to_str().unwrap()]);
    assert!(validate.status.success(), "validate failed");
    let import = run(root.path(), &["import", package.to_str().unwrap()]);
    assert!(import.status.success(), "import failed");
    let info = run(root.path(), &["info", "phase4-sentinel@1.0.0"]);
    assert!(info.status.success(), "info failed");
    let verify = run(root.path(), &["verify", "phase4-sentinel@1.0.0"]);
    assert!(verify.status.success(), "verify failed");
    assert!(!sentinel.exists(), "configuration sentinel was executed");
}
