// SPDX-License-Identifier: GPL-3.0-or-later
//! VERIFY-010: synthetic managed-process lifecycle tests.
//!
//! These use a fake waybar executable in a temporary directory. They verify
//! PID identity, duplicate prevention and exclusive stopping, but they are NOT
//! a real desktop component test.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ricekit::system::filesystem::RicekitPaths;
use ricekit::system::process;

fn paths(root: &Path) -> RicekitPaths {
    let paths = RicekitPaths::new(
        root.join("config"),
        root.join("data"),
        root.join("state"),
        root.join("cache"),
    );
    paths.ensure_all().unwrap();
    paths
}

fn fake_waybar(root: &Path) -> String {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = bin.join("fake-waybar");
    fs::write(
        &script,
        "#!/bin/sh\ntrap 'exit 0' TERM\nwhile :; do sleep 1; done\n",
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    script.to_string_lossy().into_owned()
}

#[test]
fn managed_process_is_identified_and_stopped_exclusively() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let program = fake_waybar(root.path());

    assert!(process::spawn_managed(&paths, "waybar", &program, &[]).unwrap());
    for _ in 0..100 {
        if process::managed_pid_running(&paths, "waybar") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(process::managed_pid_running(&paths, "waybar"));
    // A second start must not duplicate the managed instance.
    assert!(!process::spawn_managed(&paths, "waybar", &program, &[]).unwrap());

    let pid = fs::read_to_string(process::managed_pid_file(&paths, "waybar")).unwrap();
    assert!(pid.trim().parse::<u32>().is_ok());
    assert_eq!(
        process::stop_managed(&paths, "waybar").unwrap(),
        process::ManagedOutcome::Stopped
    );
    assert!(!process::managed_pid_running(&paths, "waybar"));
    assert!(!process::managed_pid_file(&paths, "waybar").exists());
    assert!(!paths
        .state_dir()
        .join("components/waybar.identity.json")
        .exists());
}

#[test]
fn stale_identity_never_signals_an_unrelated_process() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let directory = paths.state_dir().join("components");
    fs::create_dir_all(&directory).unwrap();
    let identity = serde_json::json!({
        "pid": 1,
        "component": "waybar",
        "start_ticks": 0,
        "exe": "/unrelated/executable",
        "boot_id": "stale",
        "user": "nobody",
        "session": null
    });
    fs::write(directory.join("waybar.identity.json"), identity.to_string()).unwrap();
    let outcome = process::stop_managed(&paths, "waybar").unwrap();
    assert_eq!(outcome, process::ManagedOutcome::IdentityMismatch);
    assert!(directory.join("waybar.identity.json").exists());
}

#[test]
fn immediate_exit_is_detected_during_startup_verification() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let bin = root.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = bin.join("exiting-waybar");
    fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(process::spawn_managed(&paths, "waybar", &script.to_string_lossy(), &[]).unwrap());
    assert!(process::verify_startup(&paths, "waybar").is_err());
    assert!(!process::managed_pid_running(&paths, "waybar"));
}

#[test]
fn stale_pid_file_is_not_treated_as_managed() {
    let root = tempfile::tempdir().unwrap();
    let paths = paths(root.path());
    let file = process::managed_pid_file(&paths, "waybar");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "999999").unwrap();
    assert!(!process::managed_pid_running(&paths, "waybar"));
    assert!(!process::signal_managed(&paths, "waybar", "USR2").unwrap());
}
