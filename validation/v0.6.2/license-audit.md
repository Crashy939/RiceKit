LICENSE AUDIT — v0.6.2

PROJECT LICENSE
GPL-3.0-or-later preserved. The root LICENSE file is unchanged from the
official GPLv3 text. Both workspace packages declare `GPL-3.0-or-later` and all
tracked Rust source files carry the SPDX header. No historical tag was
modified. No community package license was changed.

ENGLISH POLICY
All project-authored content remains English. Third-party rice metadata is not
translated.

THIRD-PARTY REVIEW
Manual review of direct dependencies and bundled assets was performed; see
dependency-audit.md. THIRD_PARTY_NOTICES.md remains authoritative for upstream
licenses.

AUTOMATED COMPATIBILITY REVIEW
NOT EXECUTED. No `cargo-deny` license check was run, so GPL compatibility of
the full transitive dependency graph is not established. An automated
inventory alone would not be legal proof, but its absence is recorded as a
blocker for GATE D rather than as a passing result.

BUNDLED ASSETS
Project-owned SVG and desktop entry only; no third-party artwork in the GUI.
Example rices are synthetic fixtures under their existing licenses.

Required user action: authorize `cargo deny check licenses` and a documented
manual compatibility review before public community distribution.
