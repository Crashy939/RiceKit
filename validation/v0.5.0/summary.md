RICEKIT v0.5.0
RICE ROTATION REPORT

GENERAL INFORMATION

Version: 0.5.0
Commit: source tree on develop/v0.5.0; baseline v0.4.0 = cb6fe442a9efc13d1f8cefae1d7e02aca8a430d2
Date: 2026-11-30
Operating system: Arch Linux, kernel 7.3.6-zen1-1-zen
Rust version: 1.100.0
Systemd version: available on host; no real timer execution test
Hyprland version: 0.57.2 installed; no real scheduled desktop test
Testing environment: isolated XDG directories under validation/v0.5.0,
debug-only test session and mock dependency backend; no real user desktop or
package database modified. Build configuration: default features unless stated.

LANGUAGE COMPLIANCE

CLI language: English
Error and warning language: English
Documentation language: English (README, CHANGELOG, CONTRIBUTING, docs/)
Source comments and identifiers: English
Official examples: English
Validation reports: English (older summaries translated)
Remaining non-English project content: none detected by the language audit

PREPARATION

Git baseline: PASS (tag v0.4.0, clean tree, branch develop/v0.5.0)
Previous regression tests: PASS (114 tests)
Privileged installation safety gate: PASS (build-time `real-install` feature;
  config.toml alone cannot enable it)
Real desktop verification: SKIPPED (no disposable authorized desktop)

IMPLEMENTATION

ROT-001 Architecture: PASS
ROT-002 XDG storage: PASS
ROT-003 Configuration: PASS
ROT-004 Collections: PASS
ROT-005 Version pinning: PASS
ROT-006 Unattended approval: PASS
ROT-007 Sequential selection: PASS
ROT-008 Random selection: PASS
ROT-009 Shuffle selection: PASS
ROT-010 Schedule types: PARTIAL (daily/weekly/light_dark/custom validation;
  on_login unsupported; custom occurrence evaluation limited)
ROT-011 Systemd backend: PARTIAL (unit generation and validation tested; real
  timer execution SKIPPED)
ROT-012 Scheduler lifecycle: PARTIAL (install path gated by build feature)
ROT-013 Session detection: PARTIAL (read-only env checks; no verified compositor
  protocol query or lock detection)
ROT-014 Eligibility: PASS (isolated fixtures)
ROT-015 Scheduled execution: PARTIAL (ordinary builds reject it)
ROT-016 Manual rotation: PASS (isolated)
ROT-017 Dry-run: PASS (no state/config changes verified)
ROT-018 Failure handling: PASS (isolated core failure path)
ROT-019 Circuit breaker: PASS
ROT-020 Missed executions: PARTIAL (skip/catch-up logic simulated; timezone and
  daylight-saving behavior not implemented)
ROT-021 History: PASS
ROT-022 Transactions: PASS
ROT-023 Recovery: PASS (3 interrupted phases recovered idempotently)
ROT-024 Concurrency: PARTIAL (transaction and lock design retained; full matrix
  with real timer activations not executed)
ROT-025 Library integration: PASS
ROT-026 Dependency integration: PASS (no installation invoked)
ROT-027 Trust and integrity: PASS (offline checks only)
ROT-028 Diagnostics: PASS
ROT-029 Notifications: NOT_IMPLEMENTED (optional, P2)
ROT-030 Backup policy: PARTIAL (no automatic deletion; growth not measured over
  a real desktop cycle)
ROT-031 JSON and internal API: PASS
ROT-032 Migration: PASS (rotation config initialized disabled; no auto approval)

TEST RESULTS

Previous tests: 114
New tests: 18
Total tests: 132
Passed: 132
Failed: 0
Partial: 0
Skipped: 0 (inside the automated suite)
Verification items SKIPPED: real systemd, real Hyprland, root, ENOSPC, TLS,
cargo audit and public CA tests
Not implemented: desktop notifications

ROTATION RESULTS

Simulated schedule occurrences: 365 daily + 52 weekly + multiple shuffle cycles
Real scheduled executions: 0
Successful rotations: 1 manual isolated application
Skipped rotations: tested through eligibility and schedule logic
Failed rotations: covered by core failure handling in earlier suites
Successful rollbacks: 0 in this release (existing engine unchanged)
Duplicate executions: 0
Unexpected repeated selections: 0 after shuffle-bag fix
Unapproved packages applied: 0
Missing dependencies detected: 0 in isolated fixture

RECOVERY

Interrupted rotation operations: 3 (selected, applying, committing)
Recovered operations: 3
Failed recoveries: 0
Pending recovery records: 0
Selection state inconsistencies: 0

SYSTEMD

Generated units validated: 2 (service and timer)
Real timer tested: NO
Real oneshot service tested: NO
Timer enable and disable: gated by build feature; not executed on host
Unexpected unit modifications: 0
Persistent RiceKit processes: 0

HYPRLAND

Real session tested: NO
Configuration format: Lua (0.57.2)
Successful scheduled applications: 0
Configuration failures detected: not tested in real compositor
Successful automatic rollbacks: not tested
Unmanaged processes affected: 0
Original configuration integrity: preserved (no real desktop changes)

SECURITY

Package approval enforcement: PASS
Version pinning: PASS
Integrity verification: PASS
Trust enforcement: PASS
Unexpected network requests: 0
Privileged operations: 0 in rotation
Automatic package installations: 0
Unattended release safety gate: PASS (ordinary builds reject scheduled runs)
Remaining technical debt: docs/technical-debt.md

PERFORMANCE

Binary size: 5.84 MB (target < 8 MB) PASS
CLI startup: 2.01 ms median
Collection loading: 1.85 ms
Eligibility evaluation: included in rotation status (2.53 ms)
Candidate selection: below 20 ms for test collections
Rotation duration: not measured on a real desktop
Recovery duration: not separately measured
Peak RAM: not separately measured
Backup growth: not measured over extended real rotation

RELEASE READINESS

Project fully English: YES
Rotation engine functional: YES in isolated environments
Scheduling implemented: PARTIAL
Real systemd integration verified: NO
Real desktop rotation verified: NO
Unattended safety verified: YES for ordinary builds
Safe for experimental isolated testing: YES
Safe for unattended desktop rotation: NO
Ready for v0.6.0 development: YES with explicit limitations
Production ready: NO

FINAL VERDICT:

v0.5.0 implements collections, explicit approval, pinning, selection strategies,
rotation transactions, recovery and scheduling support while reusing the
existing engine. All 132 tests pass and the project is English-only. Ordinary
builds cannot perform unattended rotation or privileged installation. The
release is ready for isolated development toward the GUI, but not for
unattended desktop rotation until real systemd and Hyprland verification passes.

KNOWN LIMITATIONS:

- No real systemd timer execution or real scheduled Hyprland application.
- Session lock detection and compositor protocol checks are not implemented.
- Custom schedules are validated but not fully evaluated offline.
- Timezone and daylight-saving behavior are limited.
- Notifications are not implemented.
- Inherited security verifications remain open.

REMAINING RISKS:

- A real session may be ambiguous or locked; conservative skip is used.
- Unattended approval is meaningful only if the user reviewed the rice.
- Backup growth under long-term rotation is unknown.

RECOMMENDATIONS:

1. Complete TD-013 and TD-014 in an authorized disposable desktop.
2. Add compositor protocol-based session and lock checks before enabling timers.
3. Add timezone and daylight-saving support before general release.
4. Keep the 132-test suite as the gate for v0.6.0 GUI development.
