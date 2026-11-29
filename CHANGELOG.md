# Changelog

All project-authored text uses English.

## [0.6.1] — 2026-11-29 — GUI completion and desktop validation

- Completed functional GUI workflows: library search/filters/sorting, rice
  details, import/export, apply confirmation, Discover catalog browsing,
  repository add/toggle, trust key import/revocation, dependency checks,
  rotation approval, backup creation/restore and recovery status.
- Added bounded preview pre-checks and inert plain-text rendering of untrusted
  package metadata, with headless presentation-model tests.
- Added scripted Xvfb GUI checks and real screenshots of populated pages.
- Added `docs/testing-environment.md`, `docs/gui-testing.md`,
  `docs/preview-security.md` and `docs/release-gates.md`.
- Real Wayland/Hyprland, systemd, Pacman, TLS and ENOSPC verification remain
  SKIPPED because no authorized disposable desktop was prepared. Those gates
  are unchanged. See `validation/v0.6.1/summary.md`.

## [0.6.0] — 2026-11-30 — Native GUI

- License migrated from MIT to GPL-3.0-or-later; official GPLv3 text added,
  metadata, README and contribution policy updated, SPDX headers added.
- Added a native GTK4 graphical application sharing the existing engine.
- CLI remains independently buildable without GTK4.
- Project-authored content remains English.

## [0.5.0] — 2026-11-30 — Rice Rotation

- Added the `rotation` module: collections, version/content pinning, explicit
  unattended approval, eligibility evaluation, sequential/random/shuffle
  selection, schedule validation, systemd user units, session checks,
  rotation transactions, history, circuit breaker, recovery and diagnostics.
- Added `collection` and `rotation` CLI commands with JSON output.
- Language policy: all project-authored content converted to English;
  `CONTRIBUTING.md` documents the rule.
- Build-time capability gates: `real-install` and `unattended-rotation`.
  Ordinary builds cannot perform privileged installation or unattended
  rotation, regardless of configuration changes.
- Rotation never installs dependencies, downloads packages or invokes sudo.
- Real systemd and Hyprland rotation tests remain SKIPPED; ordinary unattended
  rotation stays disabled.

## [0.4.0] — 2026-11-29 — Dependency Manager

- Added the `dependencies` module with a Pacman backend and a debug-only mock.
- Added `deps check/info/list/plan/install/unused/history/recover` and
  `apply --install-deps` with combined dry-run.
- Strict package-name validation; no `-Sy`, `--noconfirm`, shell, `sudo -E`,
  package removal or `db.lck` manipulation.
- Privileged installation disabled by default; manual instructions provided.
- Real Pacman, root, ENOSPC, TLS and cargo-audit checks remain SKIPPED.

## [0.3.0] — 2026-11-29 — Remote Repositories

- Git initialized; baseline v0.2.0 commit and tag created.
- Added signed catalogs, explicit trust, HTTPS transport, streaming downloads,
  safe tar.zst extraction, provenance, cache and update queries.
- Added `repo`, `trust`, `download`, `updates`, `cache`, `pack` and `repo build`.
- Downgrade, expiration and invalid-signature protection.
- Example repository with a throwaway test key; private key not stored.

## [0.2.0] — 2026-11-29 — Local Library

- Added versioned local library, import, integrity, favorites, tags, export
  and repair.
- Added `import`, `list`, `search`, `verify`, `remove`, `favorite`, `export`,
  `random` and `library check/repair`.
- Library lock order: library -> state -> config.

## [0.1.2] — 2026-11-28 — Core Verification

- Added debug-only transaction instrumentation and real SIGINT/SIGTERM/SIGKILL
  recovery tests.
- Fixed lock scope across different state directories with the same config.
- Optimized `verify --all` from ~12.6 s to ~102 ms for 1000 rices.

## [0.1.1] — 2026-11-28 — Core Stabilization

- Replaced file-existence locking with flock(2).
- Added persistent transaction phases and idempotent recovery.
- Preserved file permissions and metadata through apply and rollback.
- Added managed-file inventory, central planner and detailed dry-run.
- Extended adapters and added Hyprland validation/recognition.

## [0.1.0] — 2026-11-28 — Initial Prototype

- Initial modular Rust CLI with manifests, backup, apply and rollback.
