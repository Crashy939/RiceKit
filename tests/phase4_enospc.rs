// SPDX-License-Identifier: GPL-3.0-or-later
//! Gate C Phase 4 isolated ENOSPC observations.
//!
//! The child runs in an unshared user/mount namespace with a bounded tmpfs.
//! No host filesystem is mounted or filled by these tests.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use ricekit::library::Library;
use ricekit::remote::archive;
use ricekit::system::filesystem::RicekitPaths;

fn child_root() -> Option<PathBuf> {
    std::env::var_os("RICEKIT_ENOSPC_ROOT").map(PathBuf::from)
}

fn child_payload() -> PathBuf {
    PathBuf::from(std::env::var_os("RICEKIT_ENOSPC_PAYLOAD").unwrap())
}

fn child_paths(root: &Path) -> RicekitPaths {
    RicekitPaths::new(
        root.join("config"),
        root.join("data"),
        root.join("state"),
        root.join("cache"),
    )
}

fn make_archive(path: &Path, bytes: u64) {
    let file = File::create(path).unwrap();
    let encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    let mut builder = tar::Builder::new(encoder);
    let mut header = tar::Header::new_gnu();
    header.set_size(bytes);
    header.set_mode(0o644);
    header.set_mtime(0);
    header.set_cksum();
    builder
        .append_data(&mut header, "large.bin", std::io::repeat(0).take(bytes))
        .unwrap();
    builder.into_inner().unwrap().finish().unwrap();
}

fn make_package(root: &Path, id: &str, bytes: usize) -> PathBuf {
    make_package_version(root, id, "1.0.0", bytes)
}

fn make_package_version(root: &Path, id: &str, version: &str, bytes: usize) -> PathBuf {
    let package = root.join(id);
    fs::create_dir_all(package.join("dotfiles/hypr")).unwrap();
    fs::write(
        package.join("rice.toml"),
        format!(
            "schema_version = 1\n[rice]\nid = \"{id}\"\nname = \"Phase 4 ENOSPC\"\nversion = \"{version}\"\nauthor = \"QA\"\n[compatibility]\ndistributions = [\"arch\"]\ncompositors = [\"hyprland\"]\n[dependencies]\n[components]\ncompositor = \"hyprland\"\n[[dotfiles]]\nsource = \"dotfiles/hypr\"\ntarget = \"hypr\"\n"
        ),
    )
    .unwrap();
    let file = File::create(package.join("dotfiles/hypr/hyprland.conf")).unwrap();
    file.set_len(bytes as u64).unwrap();
    package
}

fn run_isolated_child(test_name: &str, size_mb: u32, payload: &Path) {
    let root = tempfile::tempdir().unwrap();
    let mountpoint = root.path().join("bounded-fs");
    fs::create_dir(&mountpoint).unwrap();
    let child_binary = std::env::current_exe().unwrap();
    let script = r#"
set -eu
mount -t tmpfs -o "size=$2M" tmpfs "$1"
chmod 0777 "$1"
export RICEKIT_ENOSPC_ROOT="$1"
export RICEKIT_ENOSPC_PAYLOAD="$3"
if [ "$5" = "isolated_registry_persistence_failure_is_recoverable" ]; then
    export RICEKIT_TEST_HOOK=library_registry_write
    export RICEKIT_TEST_HOOK_FILE="$1/registry.marker"
    export RICEKIT_TEST_HOOK_TIMEOUT_SECS=30
fi
    if [ "$5" = "isolated_package_publication_reports_enospc" ]; then
        export RICEKIT_TEST_HOOK=library_published
        export RICEKIT_TEST_HOOK_FILE="$1/package_publication.marker"
        export RICEKIT_TEST_HOOK_RELEASE_CONTENT=go
        export RICEKIT_TEST_HOOK_TIMEOUT_SECS=30
    fi
exec "$4" --exact "$5" --nocapture
"#;
    let output = Command::new("unshare")
        .args([
            "--user",
            "--map-root-user",
            "--mount",
            "--fork",
            "--kill-child",
            "--",
            "sh",
            "-c",
            script,
            "ricekit-enospc",
            mountpoint.to_str().unwrap(),
            &size_mb.to_string(),
            payload.to_str().unwrap(),
            child_binary.to_str().unwrap(),
            test_name,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "isolated ENOSPC child {test_name} failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn isolated_archive_extraction_reports_enospc() {
    if child_root().is_some() {
        let root = child_root().unwrap();
        let destination = root.join("archive-destination");
        fs::create_dir_all(&destination).unwrap();
        let error = archive::extract_tar_zst(&child_payload(), &destination).unwrap_err();
        assert!(error.to_string().to_ascii_lowercase().contains("space"));
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let archive_path = root.path().join("large.tar.zst");
    make_archive(&archive_path, 16 * 1024 * 1024);
    run_isolated_child(
        "isolated_archive_extraction_reports_enospc",
        8,
        &archive_path,
    );
}

#[test]
fn isolated_library_staging_reports_enospc_without_registry_record() {
    if child_root().is_some() {
        let root = child_root().unwrap();
        let paths = child_paths(&root);
        paths.ensure_all().unwrap();
        let error = Library::open(&paths)
            .import(&child_payload(), false)
            .unwrap_err();
        assert!(error.to_string().to_ascii_lowercase().contains("space"));
        assert!(!paths.state_dir().join("library.toml").exists());
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let package = make_package(root.path(), "phase4-enospc-staging", 16 * 1024 * 1024);
    run_isolated_child(
        "isolated_library_staging_reports_enospc_without_registry_record",
        8,
        &package,
    );
}

#[test]
fn isolated_cache_publication_reports_enospc() {
    if child_root().is_some() {
        let root = child_root().unwrap();
        let bytes = vec![0u8; 8 * 1024 * 1024];
        let error =
            ricekit::content::publish_thumbnail(&root.join("cache"), &"a".repeat(64), &bytes)
                .unwrap_err();
        assert!(error.to_string().to_ascii_lowercase().contains("space"));
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let payload = root.path().join("cache-payload");
    fs::write(&payload, b"cache publication uses generated bytes").unwrap();
    run_isolated_child("isolated_cache_publication_reports_enospc", 4, &payload);
}

#[test]
fn isolated_registry_persistence_failure_is_recoverable() {
    if child_root().is_some() {
        let root = child_root().unwrap();
        let paths = child_paths(&root);
        paths.ensure_all().unwrap();
        let marker = root.join("registry.marker");
        let release = marker.with_extension("release");
        let release_reserved = marker.with_extension("release.reserved");
        fs::write(&release_reserved, b"release").unwrap();
        let package = child_payload();
        let paths_for_thread = paths.clone();
        let import =
            std::thread::spawn(move || Library::open(&paths_for_thread).import(&package, false));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !marker.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        if !marker.exists() {
            let result = import.join().unwrap();
            panic!("registry persistence checkpoint was not reached; import result: {result:?}");
        }
        let filler_path = root.join("filler");
        let mut filler = File::create(&filler_path).unwrap();
        let block = [0u8; 64 * 1024];
        loop {
            if filler.write_all(&block).is_err() {
                break;
            }
        }
        fs::rename(release_reserved, &release).unwrap();
        let result = import.join().unwrap().unwrap_err();
        assert!(result.to_string().to_ascii_lowercase().contains("space"));
        drop(filler);
        fs::remove_file(filler_path).unwrap();
        Library::open(&paths).repair(false).unwrap();
        assert!(Library::open(&paths)
            .verify("phase4-enospc-registry")
            .unwrap()
            .issues
            .is_empty());
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let package = make_package(root.path(), "phase4-enospc-registry", 1024);
    run_isolated_child(
        "isolated_registry_persistence_failure_is_recoverable",
        4,
        &package,
    );
}

#[test]
fn isolated_package_publication_reports_enospc() {
    if child_root().is_some() {
        let root = child_root().unwrap();
        let paths = child_paths(&root);
        paths.ensure_all().unwrap();

        let baseline = make_package_version(&root, "phase5e-package-publication", "1.0.0", 1024);
        let library = Library::open(&paths);
        // The hook is only for the candidate publication.  Disable it while
        // creating the valid baseline so the baseline import cannot consume
        // the candidate's synchronization point.
        std::env::remove_var("RICEKIT_TEST_HOOK");
        std::env::remove_var("RICEKIT_TEST_HOOK_FILE");
        std::env::remove_var("RICEKIT_TEST_HOOK_RELEASE_CONTENT");
        library.import(&baseline, false).unwrap();
        // Keep the registry publication write materially larger than the
        // directory-entry rename so ENOSPC is observed after package
        // publication, not nondeterministically at the rename boundary.
        let mut registry = library.registry().unwrap();
        registry.rices[0].tags = vec!["publication-padding".to_string(); 10_000];
        registry.save(&paths).unwrap();

        let candidate = child_payload();
        std::env::set_var("RICEKIT_TEST_HOOK", "library_published");
        std::env::set_var(
            "RICEKIT_TEST_HOOK_FILE",
            root.join("package_publication.marker"),
        );
        std::env::set_var("RICEKIT_TEST_HOOK_RELEASE_CONTENT", "go");
        let paths_for_thread = paths.clone();
        let import =
            std::thread::spawn(move || Library::open(&paths_for_thread).import(&candidate, false));
        let marker = root.join("package_publication.marker");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !marker.exists() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            marker.exists(),
            "package publication checkpoint was not reached"
        );

        let filler_path = root.join("package-publication-filler");
        let release = marker.with_extension("release");
        fs::write(&release, b"pending").unwrap();
        let mut filler = File::create(&filler_path).unwrap();
        let block = [0u8; 64 * 1024];
        while filler.write_all(&block).is_ok() {}
        let mut signal = std::fs::OpenOptions::new()
            .write(true)
            .open(&release)
            .unwrap();
        signal.write_all(b"go").unwrap();
        let result = import.join().unwrap();
        let error = result.expect_err("publication unexpectedly succeeded on a full filesystem");
        assert!(
            error.to_string().to_ascii_lowercase().contains("space"),
            "{error}"
        );
        let published = paths
            .data_dir()
            .join("library/rices/phase5e-package-publication/2.0.0");
        assert!(
            published.is_dir(),
            "the package rename must have completed before registry ENOSPC"
        );
        assert!(library
            .verify("phase5e-package-publication@1.0.0")
            .unwrap()
            .issues
            .is_empty());
        assert!(library
            .resolve("phase5e-package-publication@2.0.0")
            .is_err());

        drop(filler);
        fs::remove_file(filler_path).unwrap();
        let repaired = library.repair(false).unwrap();
        assert!(repaired
            .iter()
            .any(|finding| finding.kind == "package_without_registry"));
        assert!(library
            .verify("phase5e-package-publication@2.0.0")
            .unwrap()
            .issues
            .is_empty());
        let retry = make_package_version(&root, "phase5e-package-publication", "3.0.0", 1024);
        library.import(&retry, false).unwrap();
        assert!(library
            .verify("phase5e-package-publication@3.0.0")
            .unwrap()
            .issues
            .is_empty());
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let package = make_package_version(root.path(), "phase5e-package-publication", "2.0.0", 1024);
    run_isolated_child("isolated_package_publication_reports_enospc", 4, &package);
}
