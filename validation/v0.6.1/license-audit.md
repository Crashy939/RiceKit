LICENSE AUDIT — v0.6.1

PROJECT LICENSE
Current license: GPL-3.0-or-later. The root `LICENSE` file is the unmodified
official GPLv3 text from gnu.org (verified byte-identical in v0.6.0 and
unchanged in v0.6.1). Cargo metadata for both workspace packages uses
`GPL-3.0-or-later`. All tracked Rust source files carry the SPDX header,
including the new `crates/ricekit-gui/src/lib.rs`.

HISTORICAL TAGS
Tags through v0.6.0 were not rewritten. Previous MIT permissions for those
releases are unchanged.

THIRD-PARTY MATERIAL
Third-party crates keep their own licenses; see `THIRD_PARTY_NOTICES.md`.
No imported community package was relicensed. Bundled project assets
(`assets/ricekit.svg`, desktop entry) are project-owned under
GPL-3.0-or-later. Example rices under `examples/` are synthetic test fixtures.

AUTOMATED SCAN
SKIPPED: no `cargo-deny`, `cargo-license` or equivalent scanner is installed.
The manual review above is not proof of GPL compatibility for every transitive
dependency. A documented scanner run remains a release-gate item.

SOURCE DISTRIBUTION
No binary package was published in v0.6.1. Any future distributor must provide
the corresponding source and build materials under GPL-3.0-or-later, as
described in `docs/licensing.md`.
