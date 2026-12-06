// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 4 deterministic source and publication containment checks.

use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ricekit::library::Library;
use ricekit::system::filesystem::RicekitPaths;

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

#[test]
fn source_replacement_after_validation_stays_contained_and_registry_matches() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir_all(source.join("dotfiles/hypr")).unwrap();
    fs::write(
        source.join("rice.toml"),
        "schema_version = 1\n[rice]\nid = \"phase4-source-swap\"\nname = \"Phase 4 Source Swap\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n",
    )
    .unwrap();
    let source_file = source.join("dotfiles/hypr/hyprland.conf");
    fs::write(&source_file, b"initial\n").unwrap();
    let sentinel = root.path().join("outside-sentinel");
    fs::write(&sentinel, b"unchanged\n").unwrap();
    let marker = root.path().join("library_source_hashed.marker");

    let child = Command::new(BIN)
        .env_clear()
        .env("HOME", root.path().join("home"))
        .env("XDG_CONFIG_HOME", root.path().join("config"))
        .env("XDG_DATA_HOME", root.path().join("data"))
        .env("XDG_STATE_HOME", root.path().join("state"))
        .env("XDG_CACHE_HOME", root.path().join("cache"))
        .env("RICEKIT_TEST_HOOK", "library_source_hashed")
        .env("RICEKIT_TEST_HOOK_FILE", &marker)
        .env("RICEKIT_TEST_HOOK_TIMEOUT_SECS", "30")
        .arg("import")
        .arg(&source)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(marker.exists(), "source hash checkpoint was not reached");

    fs::write(&source_file, b"substituted-after-validation\n").unwrap();
    fs::write(marker.with_extension("release"), b"go").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&sentinel).unwrap(), b"unchanged\n");

    let paths = RicekitPaths::new(
        root.path().join("config"),
        root.path().join("data"),
        root.path().join("state"),
        root.path().join("cache"),
    );
    let library = Library::open(&paths);
    let imported = paths
        .data_dir()
        .join("library/rices/phase4-source-swap/1.0.0/dotfiles/hypr/hyprland.conf");
    assert_eq!(
        fs::read(&imported).unwrap(),
        b"substituted-after-validation\n"
    );
    assert!(library
        .verify("phase4-source-swap")
        .unwrap()
        .issues
        .is_empty());
    assert!(paths
        .state_dir()
        .join("transactions")
        .read_dir()
        .unwrap()
        .any(|entry| entry.is_ok()));
}
