RICEKIT v0.2.0
LOCAL LIBRARY REPORT

GENERAL INFORMATION

Version: 0.2.0
Commit: not a git repository (no commit hash available)
Date: 2026-11-29
Operating system: Arch Linux, kernel 7.3.6-zen1-1-zen
Rust version: 1.100.0
Testing environment: isolated XDG directories under validation/v0.2.0/sandbox
and validation/v0.2.0/stress, with an empty PATH. No real user configuration
was modified. No disposable Hyprland session was available.

IMPLEMENTATION

LIB-001 Library architecture: PASS
  src/library/ with storage, registry, import, remove, query, integrity,
  versions, selection and repair. CLI stays presentation-only.

LIB-002 Local storage: PASS
  XDG_DATA_HOME/ricekit/library/rices/<id>/<version> plus staging in the same
  filesystem. XDG_STATE_HOME/ricekit/library.toml. No symlinks to sources.

LIB-003 Local registry: PASS
  TOML schema_version 1, atomic durable writes, all required fields. Active
  rice is read from state.toml only.

LIB-004 Import: PASS
  Full flow validated with local paths, absolute and relative. No scripts,
  Lua or package dependencies are executed or installed.

LIB-005 Import dry-run: PASS
  Shows files, count, size, destination, conflicts and warnings; no registry
  or package changes.

LIB-006 Unique identifiers: PASS
  Existing restrictive id policy reused and enforced for directory names.

LIB-007 Version management: PASS
  Multiple versions coexist; numeric semver subset; latest stable preferred;
  prerelease used only when no stable version exists.

LIB-008 Duplicate detection: PASS
  Idempotent same content, rejected conflicting content, independent versions,
  packages never silently overwritten.

LIB-009 List: PASS
  Deterministic table with ACTIVE/INSTALLED/DAMAGED states and filters.

LIB-010 Search: PASS
  Local case-insensitive search over id, name, description, author, tags.

LIB-011 Package information: PASS
  Accepts path, id and id@version; deterministic path-wins policy; JSON output.

LIB-012 Apply from library: PASS (isolated environment)
  Resolves, verifies integrity and delegates to the existing transactional
  engine. Real desktop integration remains pending (TD-001).

LIB-013 Integrity verification: PASS
  SHA-256 per file plus deterministic aggregate; tampering detected and apply
  blocked.

LIB-014 Package removal: PASS
  Confirmation, active-version protection, pending-transaction check, package
  only deletion, registry update. Backups are self-contained and do not block
  removal. No force flag.

LIB-015 Favorites: PASS
  Per-ID favorites, updated across versions; removing a rice removes its
  favorite automatically with the record.

LIB-016 Tags: PASS
  Optional [rice].tags field backward-compatible with v0.1 manifests.

LIB-017 Random selection: PARTIAL
  Eligibility filters, per-ID selection, dry-run and confirmation path
  implemented and verified in dry-run. Applying a randomly chosen rice was
  not executed as a separate scenario.

LIB-018 Compatibility: PARTIAL
  list --compatible and pre-apply compatibility checks work. Classification
  states are derived from existing engine checks; real desktop compatibility
  remains pending.

LIB-019 Export: PASS
  Copies verified package contents; no internal state or private backups.

LIB-020 Library repair: PARTIAL
  check, repair --dry-run and repair of an orphaned package with valid
  integrity manifest executed. Non-empty abandoned staging is conservatively
  left for manual review.

LIB-021 Library transactions: PARTIAL
  Interrupted import at library_copying recovered with SIGKILL. Interrupted
  removal and repair were not executed.

LIB-022 Concurrency: PASS
  100 cycles with 4 concurrent imports of the same rice: no duplicate
  registrations, no overwritten packages. Shared lock order library -> state
  -> config prevents deadlocks with apply.

LIB-023 Import security: PASS (synthetic)
  Path traversal, symlinks, hardlinks, FIFOs, size/count/depth limits and
  re-check during copy covered with isolated fixtures.

LIB-024 JSON output: PASS
  list/info/search/status/verify emit deterministic versioned JSON without
  diagnostics on stdout.

LIB-025 Internal API: PASS
  Library struct exposes open/import/list/search/resolve/info/verify/remove/
  favorite/export/random/check/repair without println! in library modules.

TEST RESULTS

Previous tests: 75
New tests: 17
Total tests: 92
Passed: 92
Failed: 0
Partial: 0
Skipped: 0 (inside the automated suite)
Verification items SKIPPED: 9 (inherited from v0.1.2, see technical-debt.md)

LIBRARY INTEGRITY

Imported packages: 5 in the functional scenario, 1111 in scale scenarios
Removed packages: 1 inactive version
Imported versions: 3 versions of tokyo-night plus 2 other rices
Duplicate entries: 0
Version conflicts detected: 1 (expected, rejected)
Corrupted packages detected: 1 (expected, apply blocked)
Incomplete packages: 0 after recovery
Registry inconsistencies: 1 orphaned package, repaired
Recovered operations: 1 interrupted import

CONCURRENCY

Executed cycles: 100 (import) + 100 (engine apply)
Concurrent processes: 4 for library imports, 8 for engine apply
Lock violations: 0
Deadlocks: 0
Overwritten packages: 0
Duplicate registrations: 0

INTEGRATION

Successful rice applications: 3 from library IDs
Successful rollbacks: 3
Random selections: 1 dry-run
Active package removal protection: PASS
Original configuration integrity: PASS (hash matches baseline)

PERFORMANCE

Binary size: 2.06 MB (target < 3 MB) PASS
CLI startup: 2.24 ms (target < 10 ms) PASS
Doctor execution: 53.9 ms
Import time: medians 24-47 ms depending on library size
List 100 rices: 3.88 ms (target < 20 ms) PASS
Search 1000 rices: 25.85 ms (target < 100 ms) PASS
Verification time: 3.5 ms (1 rice), 12.6 s (1000 rices, bottleneck)
Peak RAM: 17.36 MB reference from v0.1.2; library scenario not re-measured
Registry size: 452579 bytes for 1000 rices

SECURITY

Path validation: PASS
Symbolic link protection: PASS
Hard link protection: PASS
TOCTOU protection: PASS (synthetic swaps)
Package size limits: PASS (defined and tested values)
Interrupted import recovery: PASS
Interrupted removal recovery: NOT TESTED
Pending v0.1.2 security tests: root, network, ENOSPC, cargo-audit

RELEASE READINESS

Library functional: YES
Core regression tests passed: YES
Library transactions verified: PARTIAL
Safe for trusted local package management: YES in isolated environments
Real desktop integration verified: NO
Ready for v0.3.0 development: YES with tracked risks
Production ready: NO

FINAL VERDICT:

The local library is functional and keeps the v0.1.2 engine unchanged. The
92-test suite passes and the v0.2.0 scenarios in validation/v0.2.0 are
reproducible. The version is approved for trusted local package management in
isolated environments, but not for production use while the critical v0.1.2
desktop and security verifications remain SKIPPED.

KNOWN LIMITATIONS:

- No disposable Hyprland session; no real rice application or invalid-config
  recovery in the compositor.
- Real component lifecycle and root/network/ENOSPC/cargo-audit tests pending.
- verify --all is slow for 1000 rices (12.6 s).
- Abandoned non-empty staging directories require manual review.
- Lua configurations are never executed or semantically validated.

REMAINING RISKS:

- Integrity verification is not a trust or safety guarantee.
- Interrupted removal/repair recovery paths are untested.
- Real desktop integration may reveal issues not visible in isolated XDG tests.

RECOMMENDATIONS:

1. Resolve TD-001..TD-007 in a disposable test desktop before stable release.
2. Optimise verify --all to avoid duplicate hashing per package.
3. Add explicit recovery tests for interrupted remove and repair.
4. Keep validation/v0.2.0 scripts and the 92-test suite as the regression gate
   for v0.3.0 remote repository work.
