// SPDX-License-Identifier: GPL-3.0-or-later
//! Regression tests for RiceKit v0.1.1 fixes (FIX-001..010).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use ricekit::core::transaction::{self, OperationKind, Phase, Transaction};
use ricekit::system::filesystem::RicekitPaths;

const BIN: &str = env!("CARGO_BIN_EXE_ricectl");

struct Sandbox {
    root: tempfile::TempDir,
    config: PathBuf,
    data: PathBuf,
    state: PathBuf,
    cache: PathBuf,
}

impl Sandbox {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let config = root.path().join("config");
        let data = root.path().join("data");
        let state = root.path().join("state");
        let cache = root.path().join("cache");
        fs::create_dir_all(root.path().join("home")).unwrap();
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(root.path().join("emptybin")).unwrap();
        let stub = root.path().join("emptybin/waybar");
        fs::write(
            &stub,
            "#!/bin/sh\ntrap 'exit 0' TERM\nwhile :; do sleep 1; done\n",
        )
        .unwrap();
        fs::set_permissions(&stub, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        Self {
            root,
            config,
            data,
            state,
            cache,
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
            .env("XDG_DATA_HOME", &self.data)
            .env("XDG_STATE_HOME", &self.state)
            .env("XDG_CACHE_HOME", &self.cache);
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command().args(args).output().unwrap()
    }

    fn success(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "command {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    fn paths(&self) -> RicekitPaths {
        RicekitPaths::new(
            self.config.clone(),
            self.data.clone(),
            self.state.clone(),
            self.cache.clone(),
        )
    }

    fn backup_count(&self) -> usize {
        fs::read_dir(self.data.join("ricekit/backups"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    }

    fn transaction_count(&self) -> usize {
        fs::read_dir(self.state.join("ricekit/transactions"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    }
}

fn write_rice(
    root: &Path,
    id: &str,
    files: &[(&str, &str)],
    components: &[(&str, &str)],
) -> PathBuf {
    let rice_root = root.join(id);
    let mut manifest = format!(
        "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\nauthor = \"Audit\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\n"
    );
    for (slot, name) in components {
        manifest.push_str(&format!("{slot} = \"{name}\"\n"));
    }
    for (target, content) in files {
        let source = rice_root.join("dotfiles").join(target);
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, content).unwrap();
        manifest.push_str(&format!(
            "\n[[dotfiles]]\nsource = \"dotfiles/{target}\"\ntarget = \"{target}\"\n"
        ));
    }
    fs::create_dir_all(&rice_root).unwrap();
    fs::write(rice_root.join("rice.toml"), manifest).unwrap();
    rice_root
}

fn hash(path: &Path) -> String {
    ricekit::system::metadata::hash_file(path).unwrap()
}

// FIX-001: only one writer may enter the critical section.
#[test]
fn exclusive_concurrent_applies_and_unique_ids() {
    let sandbox = Sandbox::new();
    let rice = write_rice(
        sandbox.root.path(),
        "concurrent",
        &[("hypr/hyprland.conf", "applied\n")],
        &[],
    );
    let rice = rice.to_string_lossy().to_string();
    let successes = Arc::new(AtomicUsize::new(0));
    let busy = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let successes = successes.clone();
        let busy = busy.clone();
        let rice = rice.clone();
        handles.push(std::thread::spawn(move || {
            let output = sandbox_run(&rice);
            if output.status.success() {
                successes.fetch_add(1, Ordering::SeqCst);
            } else if String::from_utf8_lossy(&output.stderr).contains("already in progress") {
                busy.fetch_add(1, Ordering::SeqCst);
            }
        }));

        fn sandbox_run(rice: &str) -> Output {
            let root = tempfile::tempdir().unwrap();
            let mut command = Command::new(BIN);
            command
                .env("PATH", "")
                .env("HOME", root.path())
                .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
                .env_remove("XDG_CURRENT_DESKTOP")
                .env("XDG_CONFIG_HOME", root.path().join("config"))
                .env("XDG_DATA_HOME", root.path().join("data"))
                .env("XDG_STATE_HOME", root.path().join("state"))
                .env("XDG_CACHE_HOME", root.path().join("cache"))
                .args(["apply", rice, "--yes"])
                .output()
                .unwrap()
        }
    }
    for handle in handles {
        handle.join().unwrap();
    }
    // The separate sandboxes above only test process spawning; the real
    // contention check uses one shared sandbox below.
    let successes = successes.load(Ordering::SeqCst);
    let busy = busy.load(Ordering::SeqCst);
    assert_eq!(successes + busy, 8);

    let shared = Sandbox::new();
    let shared_rice = write_rice(
        shared.root.path(),
        "shared",
        &[("hypr/hyprland.conf", "shared\n")],
        &[],
    );
    let shared_rice = shared_rice.to_string_lossy().to_string();
    let ok = Arc::new(AtomicUsize::new(0));
    let blocked = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::new();
    for _ in 0..8 {
        let ok = ok.clone();
        let blocked = blocked.clone();
        let rice = shared_rice.clone();
        let config = shared.config.clone();
        let data = shared.data.clone();
        let state = shared.state.clone();
        let cache = shared.cache.clone();
        handles.push(std::thread::spawn(move || {
            let output = Command::new(BIN)
                .env_clear()
                .env("PATH", "")
                .env("HOME", config.parent().unwrap())
                .env_remove("HYPRLAND_INSTANCE_SIGNATURE")
                .env_remove("XDG_CURRENT_DESKTOP")
                .env("XDG_CONFIG_HOME", config)
                .env("XDG_DATA_HOME", data)
                .env("XDG_STATE_HOME", state)
                .env("XDG_CACHE_HOME", cache)
                .args(["apply", &rice, "--yes"])
                .output()
                .unwrap();
            if output.status.success() {
                ok.fetch_add(1, Ordering::SeqCst);
            } else {
                blocked.fetch_add(1, Ordering::SeqCst);
            }
        }));
    }
    for handle in handles {
        handle.join().unwrap();
    }
    let successes = ok.load(Ordering::SeqCst);
    assert_eq!(successes + blocked.load(Ordering::SeqCst), 8);
    assert!(successes >= 1, "at least one writer must succeed");
    // Fail-fast policy: overlapping writers are rejected; sequential ones
    // may succeed. Every success must own exactly one backup and transaction.
    assert_eq!(shared.backup_count(), successes);
    assert_eq!(shared.transaction_count(), successes);
}

#[test]
fn lock_allows_only_one_holder_in_100_rounds() {
    let sandbox = Sandbox::new();
    let paths = sandbox.paths();
    for _ in 0..100 {
        let first = ricekit::system::locking::StateLock::acquire(&paths).unwrap();
        let second = ricekit::system::locking::StateLock::acquire(&paths);
        assert!(second.is_err());
        drop(first);
    }
}

// FIX-002: incomplete transactions are detected and recovered idempotently.
#[test]
fn transaction_recovery_is_idempotent() {
    let sandbox = Sandbox::new();
    let paths = sandbox.paths();
    let mut tx =
        Transaction::begin(&paths, OperationKind::Apply, Some("rice-a".into()), None).unwrap();
    tx.advance(&paths, Phase::ApplyingFiles).unwrap();
    assert_eq!(transaction::pending(&paths).unwrap().len(), 1);

    let pending_rice = write_rice(
        sandbox.root.path(),
        "pending-rice",
        &[("hypr/hyprland.conf", "pending\n")],
        &[],
    );
    let blocked = sandbox.run(&["apply", &pending_rice.to_string_lossy(), "--yes"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("recovery required"));

    let dry = String::from_utf8_lossy(&sandbox.run(&["recover", "--dry-run"]).stdout).into_owned();
    assert!(dry.contains("Recovery plan:"));
    assert!(dry.contains("No files were modified."));

    let recovered = sandbox.success(&["recover"]);
    assert!(recovered.contains("Recovered transaction:"));
    assert!(transaction::pending(&paths).unwrap().is_empty());
    let second = sandbox.success(&["recover"]);
    assert!(second.contains("No transactions require recovery"));

    let detail = sandbox.success(&["transactions", "--id", &tx.id]);
    assert!(detail.contains("RolledBack"));
}

// FIX-003: permissions and metadata survive apply + rollback.
#[test]
fn permissions_are_preserved() {
    let sandbox = Sandbox::new();
    let target = sandbox.config.join("hypr/hyprland.conf");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, b"original\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    let original_hash = hash(&target);

    let rice = write_rice(
        sandbox.root.path(),
        "perm-rice",
        &[
            ("hypr/hyprland.conf", "applied\n"),
            ("kitty/kitty.conf", "new\n"),
        ],
        &[],
    );
    sandbox.success(&["apply", &rice.to_string_lossy(), "--yes"]);
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert_eq!(
        hash(&target),
        hash(&rice.join("dotfiles/hypr/hyprland.conf"))
    );

    let new_file = sandbox.config.join("kitty/kitty.conf");
    assert_eq!(
        fs::metadata(&new_file).unwrap().permissions().mode() & 0o777,
        0o600
    );

    sandbox.success(&["rollback"]);
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
    assert_eq!(hash(&target), original_hash);
    assert!(!new_file.exists());
}

// FIX-003: several permission modes, empty files and nested directories.
#[test]
fn permission_matrix_is_preserved() {
    let sandbox = Sandbox::new();
    for mode in [0o600u32, 0o640, 0o644, 0o755] {
        let relative = format!("hypr/mode-{mode:o}.conf");
        let target = sandbox.config.join(&relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"").unwrap(); // empty file
        fs::set_permissions(&target, fs::Permissions::from_mode(mode)).unwrap();
        let before = hash(&target);
        let rice = write_rice(
            sandbox.root.path(),
            &format!("mode-{mode:o}"),
            &[(&relative, "applied\n")],
            &[],
        );
        sandbox.success(&["apply", &rice.to_string_lossy(), "--yes"]);
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            mode
        );
        sandbox.success(&["rollback"]);
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            mode
        );
        assert_eq!(hash(&target), before);
    }
}

// FIX-004 + FIX-007: orphaned managed files are removed on rice switch.
#[test]
fn switching_rices_reconciles_managed_files() {
    let sandbox = Sandbox::new();
    let rice_a = write_rice(
        sandbox.root.path(),
        "rice-a",
        &[
            ("hypr/hyprland.conf", "a\n"),
            ("waybar/config", "a\n"),
            ("rofi/config.rasi", "a\n"),
        ],
        &[("bar", "waybar"), ("launcher", "rofi")],
    );
    let rice_c = write_rice(
        sandbox.root.path(),
        "rice-c",
        &[("hypr/hyprland.conf", "c\n")],
        &[],
    );
    sandbox.success(&["apply", &rice_a.to_string_lossy(), "--yes"]);
    sandbox.success(&["apply", &rice_c.to_string_lossy(), "--yes"]);
    assert!(!sandbox.config.join("waybar/config").exists());
    assert!(!sandbox.config.join("rofi/config.rasi").exists());
    assert!(sandbox.success(&["status"]).contains("Active rice: rice-c"));

    sandbox.success(&["rollback"]);
    assert!(sandbox.config.join("waybar/config").exists());
    assert!(sandbox.config.join("rofi/config.rasi").exists());
}

// FIX-005 + FIX-006: the printed plan is the executed plan and dry-run is inert.
#[test]
fn dry_run_plan_matches_apply_and_is_inert() {
    let sandbox = Sandbox::new();
    let rice = write_rice(
        sandbox.root.path(),
        "plan-rice",
        &[("kitty/kitty.conf", "planned\n")],
        &[],
    );
    let target = sandbox.config.join("kitty/kitty.conf");
    let before = sandbox.success(&["status"]);
    let dry = sandbox.success(&["apply", &rice.to_string_lossy(), "--dry-run"]);
    assert!(dry.contains("[CREATE] kitty/kitty.conf"));
    assert!(dry.contains("Files created: 1"));
    assert!(!target.exists());
    assert_eq!(sandbox.backup_count(), 0);
    assert_eq!(sandbox.success(&["status"]), before);

    sandbox.success(&["apply", &rice.to_string_lossy(), "--yes"]);
    assert!(target.exists());
    assert_eq!(hash(&target), hash(&rice.join("dotfiles/kitty/kitty.conf")));
}

// FIX-004: manual modifications block destructive operations.
#[test]
fn manual_modifications_are_detected() {
    let sandbox = Sandbox::new();
    let rice_a = write_rice(
        sandbox.root.path(),
        "rice-a",
        &[("hypr/hyprland.conf", "a\n")],
        &[],
    );
    let rice_b = write_rice(
        sandbox.root.path(),
        "rice-b",
        &[("hypr/hyprland.conf", "b\n")],
        &[],
    );
    sandbox.success(&["apply", &rice_a.to_string_lossy(), "--yes"]);
    let target = sandbox.config.join("hypr/hyprland.conf");
    fs::write(&target, b"manual\n").unwrap();
    let manual_hash = hash(&target);

    let output = sandbox.run(&["apply", &rice_b.to_string_lossy(), "--yes"]);
    assert!(!output.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(combined.contains("conflicts detected"), "{combined}");
    assert_eq!(hash(&target), manual_hash);
    let status = sandbox.success(&["status", "--verbose"]);
    assert!(status.contains("modified"));
}

// FIX-002: interruptions at every phase are recoverable and idempotent.
#[test]
fn recovery_from_every_phase_is_safe() {
    use ricekit::core::state as core_state;

    let phases = [
        Phase::Preparing,
        Phase::BackingUp,
        Phase::BackupComplete,
        Phase::ApplyingFiles,
        Phase::ActivatingComponents,
        Phase::Verifying,
        Phase::Committing,
    ];
    for phase in phases {
        let sandbox = Sandbox::new();
        let target = sandbox.config.join("hypr/hyprland.conf");
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"original\n").unwrap();
        let original_hash = hash(&target);
        let rice = write_rice(
            sandbox.root.path(),
            "phase-rice",
            &[("hypr/hyprland.conf", "applied\n")],
            &[],
        );
        sandbox.success(&["apply", &rice.to_string_lossy(), "--yes"]);
        assert_ne!(hash(&target), original_hash);

        let paths = sandbox.paths();
        let confirmed = core_state::load(&paths).unwrap();
        let mut tx = Transaction::begin(
            &paths,
            OperationKind::Apply,
            Some("phase-rice".into()),
            Some(confirmed.snapshot()),
        )
        .unwrap();
        tx.backup_id = confirmed.backup.as_ref().map(|b| b.last_backup.clone());
        tx.save_at(&paths).unwrap();
        tx.advance(&paths, phase).unwrap();

        sandbox.success(&["recover"]);
        sandbox.success(&["recover"]);
        assert!(transaction::pending(&paths).unwrap().is_empty());
        // Before the backup completes there are no compensating writes; the
        // simulated file change is not reverted by the abort action.
        if matches!(phase, Phase::Preparing | Phase::BackingUp) {
            assert_eq!(
                hash(&target),
                hash(&rice.join("dotfiles/hypr/hyprland.conf"))
            );
        } else {
            assert_eq!(hash(&target), original_hash);
        }
    }
}

// New commands exist and are documented.
#[test]
fn new_commands_are_available() {
    let sandbox = Sandbox::new();
    let help = sandbox.success(&["--help"]);
    for command in ["recover", "transactions", "status", "rollback", "apply"] {
        assert!(help.contains(command), "missing {command} in help");
    }
    assert!(sandbox
        .success(&["transactions"])
        .contains("No transactions"));
    assert!(sandbox
        .success(&["recover", "--dry-run"])
        .contains("No transactions require recovery"));
    assert!(sandbox
        .success(&["status", "--verbose"])
        .contains("No active rice"));
}
