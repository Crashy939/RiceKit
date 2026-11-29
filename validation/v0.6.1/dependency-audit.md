DEPENDENCY AUDIT — v0.6.1

No automated dependency inventory tool (`cargo-audit`, `cargo-deny`,
`cargo-license`) is installed in this environment, so no vulnerability scan or
generated license table was produced. This is recorded as SKIPPED, not PASS.

Direct dependencies were reviewed manually from `Cargo.toml` files:

- Engine: clap, serde, toml, thiserror, directories, tracing,
  tracing-subscriber, tempfile, walkdir, fs2, sha2, serde_json, ureq,
  ed25519-dalek, tar, zstd, semver, url.
- GUI: gtk4 0.11 (feature v4_12), gdk4 0.11, glib/gio 0.22, async-channel 2.
- GUI dev-only: tempfile 3.

Each crate retains its upstream license. Resolved versions are recorded in
`Cargo.lock`. GTK runtime libraries (GTK4 4.24.2, GLib, GIO, Pango, Cairo,
Mesa) are system-provided dynamic dependencies of the GUI binary; `ricectl`
does not link against them.

The GUI adds no new image-decoding Rust crate; preview images are decoded by
GTK's `Picture` widget after the bounded pre-check in `lib.rs`.

Known vulnerability status: UNKNOWN (cargo audit not run). The absence of a
scan is a release-gate item, not evidence of safety.
