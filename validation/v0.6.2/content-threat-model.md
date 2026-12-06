# RiceKit v0.6.2 — Gate C Content Threat Model

Status: implementation in progress; this document records the security boundary and does not claim Gate C acceptance.

## Trust boundaries

The following inputs are untrusted, including when a catalog or archive has a valid publisher signature:

- local package imports and downloaded package archives;
- remote repository metadata, manifests and provenance strings;
- preview images, wallpapers and package configuration files;
- manifest names, descriptions, tags and other strings;
- library storage, staging directories, thumbnail caches, backups and transaction records when they are read from disk.

Authenticity proves who signed a catalog or archive. Integrity proves that bytes match the reviewed digest. Structural validation proves that paths, archive entries and resource declarations are acceptable. Execution authorization is a separate decision made only by the existing explicit apply or rotation workflow. None of these properties makes arbitrary desktop configuration safe.

Importing, inspecting, browsing, verifying or downloading a package must not execute its configuration files. Applying arbitrary third-party configuration can execute code with the user's privileges through supported desktop applications; RiceKit does not claim that package validation makes arbitrary dotfiles safe.

## Current implementation boundary

- Manifest strings are rendered as inert plain text in the GUI.
- Preview paths are checked with `symlink_metadata`, bounded by compressed size and restricted to a small static-raster extension set.
- No unrestricted in-process image decoder is used. Until a verified Glycin integration is available, ordinary builds return the safe placeholder.
- Archive extraction rejects unsafe paths, links, special files, setuid/setgid bits, duplicate/conflicting destinations, non-empty staging directories and over-limit streamed content.
- Package staging and publication continue to use the existing atomic transaction architecture.
- Real installation and unattended rotation remain disabled.

## Remaining boundary work

Glycin sandbox integration, decoder-specific limits, full filesystem race coverage, ENOSPC fixtures and execution-boundary sentinel tests remain open and are tracked in the Gate C evidence files.
