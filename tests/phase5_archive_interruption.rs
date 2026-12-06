// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 5 archive-extraction interruption and recovery.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use ricekit::remote::archive;

fn append_entry(builder: &mut tar::Builder<zstd::Encoder<'_, File>>, name: &str, data: &[u8]) {
    let mut header = tar::Header::new_gnu();
    header.set_size(data.len() as u64);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    builder.append_data(&mut header, name, data).unwrap();
}

fn make_archive(path: &Path) {
    let file = File::create(path).unwrap();
    let encoder = zstd::Encoder::new(file, 1).unwrap();
    let mut builder = tar::Builder::new(encoder);
    append_entry(
        &mut builder,
        "dotfiles/hypr/hyprland.conf",
        &vec![b'x'; 2 * 1024 * 1024],
    );
    append_entry(
        &mut builder,
        "rice.toml",
        br#"schema_version = 1
[rice]
id = "phase5-archive-recovery"
name = "Phase 5 archive recovery"
version = "1.0.0"
author = "QA"
[compatibility]
distributions = ["arch"]
compositors = ["hyprland"]
[dependencies]
[components]
compositor = "hyprland"
[[dotfiles]]
source = "dotfiles/hypr"
target = "hypr"
"#,
    );
    builder.into_inner().unwrap().finish().unwrap();
}

fn child_root() -> Option<PathBuf> {
    std::env::var_os("RICEKIT_PHASE5_ARCHIVE_ROOT").map(PathBuf::from)
}

fn child_extract() {
    let root = child_root().unwrap();
    let archive_path = root.join("fixture.tar.zst");
    let destination = root.join("cache/ricekit/remote/staging/extraction");
    fs::create_dir_all(&destination).unwrap();
    archive::extract_tar_zst(&archive_path, &destination).unwrap();
}

fn ordinary_command(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ricectl"))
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

fn ordinary_cache_clean(root: &Path) -> std::process::Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_ricectl"))
        .env_clear()
        .env("HOME", root.join("home"))
        .env("XDG_CONFIG_HOME", root.join("config"))
        .env("XDG_DATA_HOME", root.join("data"))
        .env("XDG_STATE_HOME", root.join("state"))
        .env("XDG_CACHE_HOME", root.join("cache"))
        .args(["cache", "clean"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"y\n").unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn interrupted_archive_extraction_is_cleaned_and_retry_succeeds() {
    if child_root().is_some() {
        child_extract();
        return;
    }

    let root = tempfile::tempdir().unwrap();
    let fixture = root.path().join("fixture.tar.zst");
    make_archive(&fixture);
    let marker = root.path().join("archive-entry.marker");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .env("RICEKIT_PHASE5_ARCHIVE_ROOT", root.path())
        .env("RICEKIT_TEST_HOOK", "archive_entry_extracting")
        .env("RICEKIT_TEST_HOOK_FILE", &marker)
        .env("RICEKIT_TEST_HOOK_TIMEOUT_SECS", "30")
        .arg("--exact")
        .arg("interrupted_archive_extraction_is_cleaned_and_retry_succeeds")
        .arg("--nocapture")
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        marker.exists(),
        "active archive extraction checkpoint not reached"
    );

    let partial = root
        .path()
        .join("cache/ricekit/remote/staging/extraction/dotfiles/hypr/hyprland.conf");
    assert!(
        partial.is_file(),
        "extraction did not create a staging file"
    );
    assert!(fs::metadata(&partial).unwrap().len() < 2 * 1024 * 1024);
    let killed = unsafe { libc::kill(child.id() as i32, libc::SIGKILL) };
    assert_eq!(killed, 0);
    assert!(!child.wait().unwrap().success());

    let cleaned = ordinary_cache_clean(root.path());
    assert!(
        cleaned.status.success(),
        "ordinary cache cleanup failed: {}",
        String::from_utf8_lossy(&cleaned.stderr)
    );
    let staging = root.path().join("cache/ricekit/remote/staging");
    assert!(fs::read_dir(&staging).unwrap().next().is_none());
    let lock_check = ordinary_command(root.path(), &["cache", "info"]);
    assert!(
        lock_check.status.success(),
        "subsequent lock-protected cache inspection failed: {}",
        String::from_utf8_lossy(&lock_check.stderr)
    );

    let retry = root.path().join("retry");
    fs::create_dir_all(&retry).unwrap();
    archive::extract_tar_zst(&fixture, &retry).unwrap();
    let imported = ordinary_command(root.path(), &["import", &retry.to_string_lossy()]);
    assert!(
        imported.status.success(),
        "subsequent ordinary import failed: {}",
        String::from_utf8_lossy(&imported.stderr)
    );
    let verified = ordinary_command(root.path(), &["verify", "phase5-archive-recovery@1.0.0"]);
    assert!(
        verified.status.success(),
        "subsequent ordinary verification failed: {}",
        String::from_utf8_lossy(&verified.stderr)
    );
}
