// SPDX-License-Identifier: GPL-3.0-or-later
//! REMOTE-020/021: adversarial archive extraction (synthetic files only).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

type EntrySpec = (String, EntryType, Vec<u8>, u32, Option<String>);

use ricekit::remote::archive;
use tar::{Builder, EntryType, Header};

fn make_archive(entries: Vec<EntrySpec>) -> PathBuf {
    let root = tempfile::tempdir().unwrap();
    let path = root.keep().join("evil.tar.zst");
    let mut builder = Builder::new(Vec::new());
    for (name, kind, data, mode, link) in entries {
        let mut header = Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(mode);
        header.set_mtime(0);
        header.set_entry_type(kind);
        if let Some(link) = link {
            header.set_link_name(link).unwrap();
        }
        header.set_cksum();
        builder
            .append_data(&mut header, name, data.as_slice())
            .unwrap();
    }
    let tar_bytes = builder.into_inner().unwrap();
    let file = File::create(&path).unwrap();
    let mut encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    encoder.write_all(&tar_bytes).unwrap();
    encoder.finish().unwrap();
    path
}

fn extract_path(archive: &Path) -> Result<(), ricekit::error::RiceKitError> {
    let root = tempfile::tempdir().unwrap();
    archive::extract_tar_zst(archive, root.path()).map(|_| ())
}

#[test]
fn rejects_path_traversal() {
    assert!(archive::validate_entry_path(std::path::Path::new("../escaped.conf")).is_err());
    assert!(archive::validate_entry_path(std::path::Path::new("/etc/passwd")).is_err());
    assert!(archive::validate_entry_path(std::path::Path::new("dotfiles/hyprland.conf")).is_ok());
}

#[test]
fn rejects_links_and_special_files() {
    for kind in [
        EntryType::Symlink,
        EntryType::Link,
        EntryType::Fifo,
        EntryType::Block,
        EntryType::Char,
    ] {
        let archive = make_archive(vec![(
            "dotfiles/hyprland.conf".into(),
            kind,
            Vec::new(),
            0o644,
            if kind == EntryType::Symlink || kind == EntryType::Link {
                Some("../etc/passwd".to_string())
            } else {
                None
            },
        )]);
        assert!(
            extract_path(&archive).is_err(),
            "accepted entry type {kind:?}"
        );
    }
}

#[test]
fn rejects_special_permission_bits() {
    let archive = make_archive(vec![(
        "rice.toml".into(),
        EntryType::Regular,
        b"schema_version = 1\n".to_vec(),
        0o4755,
        None,
    )]);
    assert!(extract_path(&archive).is_err());
}

#[test]
fn extracts_safe_archive() {
    let archive = make_archive(vec![
        (
            "rice.toml".into(),
            EntryType::Regular,
            b"schema_version = 1\n".to_vec(),
            0o644,
            None,
        ),
        (
            "dotfiles/hypr/hyprland.conf".into(),
            EntryType::Regular,
            b"gaps_in = 5\n".to_vec(),
            0o600,
            None,
        ),
    ]);
    let root = tempfile::tempdir().unwrap();
    let stats = archive::extract_tar_zst(&archive, root.path()).unwrap();
    assert_eq!(stats.files, 2);
    assert!(root.path().join("dotfiles/hypr/hyprland.conf").exists());
}
