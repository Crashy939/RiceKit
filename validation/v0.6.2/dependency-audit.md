DEPENDENCY AUDIT — v0.6.2

AUDIT EXECUTED: NO.

`cargo audit` and `cargo deny` are not installed and were not installed because
SEC-004 requires authorization to make auditing tools available. No audit
database was downloaded and no tool version was recorded. The dependency
vulnerability status is therefore UNKNOWN, not clean.

Manually reviewed direct dependencies from both Cargo.toml files:

- Engine: clap, serde, toml, thiserror, directories, tracing,
  tracing-subscriber, tempfile, walkdir, fs2, sha2, serde_json, ureq,
  ed25519-dalek, tar, zstd, semver, url.
- GUI: gtk4 0.11 (v4_12), gdk4 0.11, glib/gio 0.22, async-channel 2.
- GUI dev-only: tempfile 3.

No new image-decoding dependency was added in v0.6.2; a sandboxed decoder was
not integrated. Resolved versions are in Cargo.lock. Each crate retains its
upstream license. This manual list is not a transitive license inventory and
does not establish GPL compatibility or absence of vulnerabilities.

Required user action: authorize installing cargo-audit and cargo-deny, then run
`cargo audit` and `cargo deny check` with a fresh advisory database.
