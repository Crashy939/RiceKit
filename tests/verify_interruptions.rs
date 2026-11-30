// SPDX-License-Identifier: GPL-3.0-or-later
//! VERIFY-002/003/004/005: real signals at instrumented transaction phases.

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

struct Sandbox {
    root: tempfile::TempDir,
    config: PathBuf,
    state: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let state = root.path().join("state");
        fs::create_dir_all(root.path().join("home")).unwrap();
        fs::create_dir_all(root.path().join("emptybin")).unwrap();
        let stub = root.path().join("emptybin/waybar");
        fs::write(
            &stub,
            "#!/bin/sh\ntrap 'exit 0' TERM\nwhile :; do sleep 1; done\n",
        )
        .unwrap();
        fs::set_permissions(&stub, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        fs::create_dir_all(config.join("hypr")).unwrap();
        fs::write(config.join("hypr/hyprland.conf"), b"original\n").unwrap();
        Self {
            root,
            config,
            state,
        }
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
            .env("XDG_STATE_HOME", &self.state)
            .env("XDG_CACHE_HOME", self.root.path().join("cache"));
        command
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        self.command().args(args).output().unwrap()
    }

    fn apply(&self, rice: &Path) {
        let output = self.run(&["apply", &rice.to_string_lossy(), "--yes"]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn clean(&self) -> bool {
        fs::read_to_string(self.config.join("hypr/hyprland.conf")).unwrap() == "original\n"
    }
}

fn write_rice(root: &Path, id: &str, files: usize) -> PathBuf {
    let rice = root.join(id);
    fs::create_dir_all(rice.join("dotfiles/hypr")).unwrap();
    let mut manifest = format!(
        "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\n"
    );
    for index in 0..files {
        let rel = format!("hypr/f{index:04}.conf");
        let path = rice.join("dotfiles").join(&rel);
        fs::write(&path, format!("rice-{index}\n")).unwrap();
        manifest.push_str(&format!(
            "\n[[dotfiles]]\nsource = \"dotfiles/{rel}\"\ntarget = \"{rel}\"\n"
        ));
    }
    fs::write(rice.join("rice.toml"), manifest).unwrap();
    rice
}

/// Spawns an apply, waits for the named hook, releases it and sends `signal`.
fn interrupt_apply(
    sandbox: &Sandbox,
    rice: &Path,
    hook: &str,
    signal: i32,
) -> (std::process::ExitStatus, bool) {
    let marker = sandbox.root.path().join("hook.marker");
    let _ = fs::remove_file(&marker);
    let _ = fs::remove_file(marker.with_extension("release"));

    let mut child = sandbox
        .command()
        .env("RICEKIT_TEST_HOOK", hook)
        .env("RICEKIT_TEST_HOOK_FILE", &marker)
        .args(["apply", &rice.to_string_lossy(), "--yes"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(marker.exists(), "hook {hook} was never reached");
    fs::write(marker.with_extension("release"), "go").unwrap();

    extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    let pid = child.id() as i32;
    assert_eq!(unsafe { kill(pid, signal) }, 0);
    let status = child.wait().unwrap();
    (status, true)
}

fn recover_and_check(sandbox: &Sandbox) {
    let dry = String::from_utf8_lossy(&sandbox.run(&["recover", "--dry-run"]).stdout).into_owned();
    assert!(dry.contains("Recovery plan:") || dry.contains("No transactions require recovery"));
    let recovered = sandbox.run(&["recover"]);
    assert!(
        recovered.status.success(),
        "{}",
        String::from_utf8_lossy(&recovered.stderr)
    );
    let second = sandbox.run(&["recover"]);
    assert!(second.status.success());
    assert!(String::from_utf8_lossy(&second.stdout).contains("No transactions require recovery"));
}

// VERIFY-003: real SIGINT/SIGTERM/SIGKILL at several critical phases.
#[test]
fn real_signals_during_apply_are_recovered() {
    let points = [
        "lock_acquired",
        "transaction_registered",
        "backup_complete",
        "after_first_file",
        "during_components",
        "before_state",
        "before_commit",
    ];
    let signals = [2i32, 15, 9]; // SIGINT, SIGTERM, SIGKILL
    for point in points {
        for signal in signals {
            let sandbox = Sandbox::new();
            let rice = write_rice(sandbox.root.path(), "signal-rice", 4);
            let (status, reached) = interrupt_apply(&sandbox, &rice, point, signal);
            assert!(reached);
            assert!(
                status.code().is_none(),
                "process exited normally at {point}"
            );
            recover_and_check(&sandbox);
            assert!(
                sandbox.clean(),
                "original content not restored at {point}, signal {signal}"
            );
        }
    }
}

// VERIFY-004: interruption between progress flushes (batch of 500 operations).
#[test]
fn batch_recovery_is_deterministic() {
    for index in [1usize, 2, 23, 49, 50, 51, 75, 99, 100, 101, 149, 150] {
        let sandbox = Sandbox::new();
        let rice = write_rice(sandbox.root.path(), "batch-rice", 150);
        let marker = sandbox.root.path().join("op.marker");
        let _ = fs::remove_file(&marker);
        let _ = fs::remove_file(marker.with_extension("release"));
        let mut child = sandbox
            .command()
            .env("RICEKIT_TEST_HOOK_OP", index.to_string())
            .env("RICEKIT_TEST_HOOK_FILE", &marker)
            .args(["apply", &rice.to_string_lossy(), "--yes"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !marker.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(marker.exists(), "operation {index} was never reached");
        fs::write(marker.with_extension("release"), "go").unwrap();
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        assert_eq!(unsafe { kill(child.id() as i32, 9) }, 0);
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(9));
        recover_and_check(&sandbox);
        assert!(
            sandbox.clean(),
            "batch interruption at {index} left inconsistent files"
        );
        let remaining: Vec<_> = fs::read_dir(sandbox.config.join("hypr"))
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name() != "hyprland.conf")
            .collect();
        assert!(
            remaining.is_empty(),
            "unexpected files after batch recovery at {index}"
        );
    }
}

// VERIFY-005: interrupt during rollback and recover themselves.
#[test]
fn rollback_and_recover_interrupts_are_safe() {
    for (command, hook) in [
        ("rollback", "during_rollback"),
        ("recover", "during_recover"),
    ] {
        let sandbox = Sandbox::new();
        let rice = write_rice(sandbox.root.path(), "commit-rice", 3);
        if command == "recover" {
            // Create a pending transaction through a killed apply first.
            let marker = sandbox.root.path().join("pending.marker");
            let _ = fs::remove_file(&marker);
            let _ = fs::remove_file(marker.with_extension("release"));
            let mut child = sandbox
                .command()
                .env("RICEKIT_TEST_HOOK", "before_commit")
                .env("RICEKIT_TEST_HOOK_FILE", &marker)
                .args(["apply", &rice.to_string_lossy(), "--yes"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .unwrap();
            let deadline = Instant::now() + Duration::from_secs(10);
            while !marker.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(2));
            }
            fs::write(marker.with_extension("release"), "go").unwrap();
            extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            assert_eq!(unsafe { kill(child.id() as i32, 9) }, 0);
            child.wait().unwrap();
        } else {
            sandbox.apply(&rice);
        }

        let marker = sandbox.root.path().join("hook.marker");
        let _ = fs::remove_file(&marker);
        let _ = fs::remove_file(marker.with_extension("release"));
        let mut child = sandbox
            .command()
            .env("RICEKIT_TEST_HOOK", hook)
            .env("RICEKIT_TEST_HOOK_FILE", &marker)
            .args([command])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !marker.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(marker.exists(), "hook {hook} was never reached");
        fs::write(marker.with_extension("release"), "go").unwrap();
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        assert_eq!(unsafe { kill(child.id() as i32, 9) }, 0);
        child.wait().unwrap();

        recover_and_check(&sandbox);
        assert!(sandbox.clean(), "original configuration was not restored");
    }
}
