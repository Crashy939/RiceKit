// SPDX-License-Identifier: GPL-3.0-or-later
//! REMOTE-020/021: adversarial archive extraction (synthetic files only).

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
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

#[test]
fn rejects_duplicate_and_conflicting_destinations() {
    let duplicate = make_archive(vec![
        (
            "same.txt".into(),
            EntryType::Regular,
            b"one".to_vec(),
            0o644,
            None,
        ),
        (
            "same.txt".into(),
            EntryType::Regular,
            b"two".to_vec(),
            0o644,
            None,
        ),
    ]);
    assert!(extract_path(&duplicate).is_err());

    let conflict = make_archive(vec![
        (
            "file".into(),
            EntryType::Regular,
            b"file".to_vec(),
            0o644,
            None,
        ),
        (
            "file/child".into(),
            EntryType::Regular,
            b"child".to_vec(),
            0o644,
            None,
        ),
    ]);
    assert!(extract_path(&conflict).is_err());
}

#[test]
fn rejects_non_empty_staging_directory() {
    let archive = make_archive(vec![(
        "file.txt".into(),
        EntryType::Regular,
        b"data".to_vec(),
        0o644,
        None,
    )]);
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("preexisting"), b"must remain").unwrap();
    assert!(archive::extract_tar_zst(&archive, root.path()).is_err());
    assert_eq!(
        std::fs::read(root.path().join("preexisting")).unwrap(),
        b"must remain"
    );
}

#[test]
fn rejects_symlinked_archive_path() {
    let archive = make_archive(vec![(
        "file.txt".into(),
        EntryType::Regular,
        b"data".to_vec(),
        0o644,
        None,
    )]);
    let root = tempfile::tempdir().unwrap();
    let link = root.path().join("link.tar.zst");
    std::os::unix::fs::symlink(&archive, &link).unwrap();
    let destination = tempfile::tempdir().unwrap();
    assert!(archive::extract_tar_zst(&link, destination.path()).is_err());
}

#[test]
fn rejects_archive_entry_count_without_large_files() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("many.tar.zst");
    let file = File::create(&path).unwrap();
    let encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    let mut builder = Builder::new(encoder);
    for index in 0..=archive::MAX_ARCHIVE_FILES {
        let name = format!("f{index}");
        let mut header = Header::new_gnu();
        header.set_size(0);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        builder.append_data(&mut header, name, &[][..]).unwrap();
    }
    let encoder = builder.into_inner().unwrap();
    encoder.finish().unwrap();
    assert!(archive::extract_tar_zst(&path, tempfile::tempdir().unwrap().path()).is_err());
}

#[test]
fn rejects_truncated_archive_and_over_limit_compressed_stream() {
    let archive = make_archive(vec![(
        "file.txt".into(),
        EntryType::Regular,
        b"data".to_vec(),
        0o644,
        None,
    )]);
    let truncated = tempfile::tempdir().unwrap();
    let truncated_path = truncated.path().join("truncated.tar.zst");
    let bytes = std::fs::read(&archive).unwrap();
    std::fs::write(&truncated_path, &bytes[..bytes.len() - 2]).unwrap();
    assert!(
        archive::extract_tar_zst(&truncated_path, tempfile::tempdir().unwrap().path()).is_err()
    );

    let oversized = truncated.path().join("oversized.tar.zst");
    std::fs::copy(&archive, &oversized).unwrap();
    let file = std::fs::OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_CLOEXEC)
        .open(&oversized)
        .unwrap();
    file.set_len(archive::MAX_COMPRESSED_BYTES + 1).unwrap();
    assert!(archive::extract_tar_zst(&oversized, tempfile::tempdir().unwrap().path()).is_err());
}

#[test]
fn rejects_pax_path_escape() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("pax.tar.zst");
    let file = File::create(&path).unwrap();
    let encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    let mut builder = Builder::new(encoder);
    let pax = b"18 path=../escape\n";
    let mut pax_header = Header::new_gnu();
    pax_header.set_size(pax.len() as u64);
    pax_header.set_mode(0o644);
    pax_header.set_mtime(0);
    pax_header.set_entry_type(EntryType::XHeader);
    pax_header.set_cksum();
    builder
        .append_data(&mut pax_header, "PaxHeaders.0/meta", pax.as_slice())
        .unwrap();
    let mut file_header = Header::new_gnu();
    file_header.set_size(4);
    file_header.set_mode(0o644);
    file_header.set_mtime(0);
    file_header.set_cksum();
    builder
        .append_data(&mut file_header, "safe.txt", b"data".as_slice())
        .unwrap();
    let encoder = builder.into_inner().unwrap();
    encoder.finish().unwrap();
    assert!(archive::extract_tar_zst(&path, tempfile::tempdir().unwrap().path()).is_err());
}

#[test]
fn rejects_excessive_directory_depth() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("deep.tar.zst");
    let file = File::create(&path).unwrap();
    let encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    let mut builder = Builder::new(encoder);
    let name = (0..=archive::MAX_DEPTH)
        .map(|_| "d")
        .collect::<Vec<_>>()
        .join("/");
    let mut header = Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o755);
    header.set_mtime(0);
    header.set_entry_type(EntryType::Directory);
    header.set_cksum();
    builder.append_data(&mut header, name, &[][..]).unwrap();
    let encoder = builder.into_inner().unwrap();
    encoder.finish().unwrap();
    assert!(archive::extract_tar_zst(&path, tempfile::tempdir().unwrap().path()).is_err());
}

fn make_zero_expansion_archive(path: &Path, include_one_extra_byte: bool) {
    let file = File::create(path).unwrap();
    let encoder = zstd::stream::write::Encoder::new(file, 1).unwrap();
    let mut builder = Builder::new(encoder);
    for index in 0..if include_one_extra_byte { 3 } else { 2 } {
        let size = if index < 2 {
            archive::MAX_ENTRY_BYTES
        } else {
            1
        };
        let mut header = Header::new_gnu();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        let zeros = std::io::repeat(0).take(size);
        builder
            .append_data(&mut header, format!("payload-{index}"), zeros)
            .unwrap();
    }
    let encoder = builder.into_inner().unwrap();
    encoder.finish().unwrap();
}

#[test]
fn accepts_exact_production_decompressed_boundary() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("exact-1gib.tar.zst");
    make_zero_expansion_archive(&path, false);
    let destination = tempfile::tempdir().unwrap();
    let stats = archive::extract_tar_zst(&path, destination.path()).unwrap();
    assert_eq!(stats.bytes, archive::MAX_UNCOMPRESSED_BYTES);
    assert_eq!(stats.files, 2);
    for index in 0..2 {
        assert_eq!(
            std::fs::metadata(destination.path().join(format!("payload-{index}")))
                .unwrap()
                .len(),
            archive::MAX_ENTRY_BYTES
        );
    }
}

#[test]
fn rejects_one_byte_over_production_decompressed_boundary() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("over-1gib.tar.zst");
    make_zero_expansion_archive(&path, true);
    let destination = tempfile::tempdir().unwrap();
    let error = archive::extract_tar_zst(&path, destination.path()).unwrap_err();
    assert!(error
        .to_string()
        .contains("uncompressed content exceeds limit"));
}
