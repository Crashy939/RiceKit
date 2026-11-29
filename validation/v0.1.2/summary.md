RICEKIT v0.1.2
CORE VERIFICATION REPORT
========================================

GENERAL INFORMATION

Version: 0.1.2
Commit: not a git repository (no commit hash available)
Date: 2026-11-28
Operating system: Arch Linux
Kernel: 7.3.6-zen1-1-zen
Filesystem: ext4 (/dev/nvme0n1p2); no btrfs available
Hyprland version: 0.57.2
Configuration format: hyprland.lua (Lua), not hyprland.conf
Testing environment: isolated XDG directories under
  /home/Isaac/ricekit/validation/v0.1.2/sandboxes and /tmp/opencode.
  No real user configuration was modified. No disposable graphical session
  was available.

VERIFICATION RESULTS

VERIFY-001 Isolated environment: PARTIAL
  XDG isolation, disposable test users were not created and no VM was used.
  Remaining scenarios classified SKIPPED.

VERIFY-002 Transaction instrumentation: PASS
  Hooks compiled only under debug_assertions. Release binary has no hooks.
  Points: lock_acquired, transaction_registered, before_backup,
  backup_in_progress, backup_complete, before_files, after_first_file,
  numbered operation hook, during_components, before_state,
  during_state_write, during_inventory_write, before_commit, during_rollback,
  during_recover. A rice manifest cannot activate them.

VERIFY-003 Real process interruptions: PASS
  SIGINT, SIGTERM and SIGKILL at 7 distinct phases (21 scenarios).
  All hooks reached; all processes terminated by signal; pending transaction
  detected in every applicable case; recover restored original content;
  second recover was a no-op.

VERIFY-004 Batch recovery: PASS
  150-file rice interrupted after operations 1, 2, 23, 49, 50, 51, 75, 99,
  100, 101, 149 and 150. Recovery deterministic in all cases; no leftover
  managed files. Batch size is 500 operations.

VERIFY-005 Commit consistency: PASS
  Interrupts at before_state, during_state_write, during_inventory_write,
  before_commit, during_rollback and during_recover. Source of truth during
  recovery: persisted transaction (plan + previous state snapshot) plus the
  durable backup created before any write.

VERIFY-006 Lock scope: PASS
  Two flocks: state and config, acquired in that order. Tested same state /
  same config, different state / same config, same state / different config,
  equivalent paths and different working directories. 100 cycles x 8
  concurrent processes: 100 successes, 700 controlled rejections, no duplicate
  IDs, no overwritten backups.

VERIFY-007 Hyprland compatibility: PARTIAL
  Version detected via hyprctl version. Lua and Hyprlang formats distinguished
  without executing Lua. Lua validation limitation reported explicitly.
  Real Lua semantics validation is not implemented and not claimed.

VERIFY-008 Real Hyprland apply and rollback: SKIPPED
  No disposable graphical session. Applying test rices to the user's real
  Hyprland configuration was not authorized. A plain reload of the existing
  configuration was executed previously but is NOT an application of a rice.

VERIFY-009 Invalid configuration recovery: PARTIAL
  Synthetic tests reject unbalanced Hyprlang braces and missing includes.
  Fake-command paths exercise reload errors. Real compositor failure and
  recovery test SKIPPED (see VERIFY-008).

VERIFY-010 Component lifecycle: PARTIAL
  Managed-process identity, duplicate prevention and exclusive stopping
  verified with a synthetic fake waybar executable. Real Waybar/Hyprpaper/
  Rofi/Kitty/Cava lifecycle in a desktop session not tested.

VERIFY-011 Filesystem security: PASS
  Path traversal, absolute paths, symlinks, symlink swap after validation,
  directory swap after validation, FIFO, read-only directories, manual edits.
  No writes outside authorized paths. Re-check of destinations before write.

VERIFY-012 Root execution: SKIPPED
  No authorized privileged environment; sudo requires a password.

VERIFY-013 Network isolation: SKIPPED
  unshare -n not permitted. Static inspection shows no network crates; this
  is not a functional test.

VERIFY-014 Disk exhaustion: SKIPPED
  No tmpfs or ENOSPC injection was authorized or available.

VERIFY-015 Dependency audit: SKIPPED
  cargo-audit is not installed; no vulnerabilities are claimed absent.

VERIFY-016 Stress testing: PASS
  Scenarios separated with independent state, hashes and permissions.
  50 cycles (150 applies + 150 rollbacks), 100 concurrency cycles, 20
  cancellations. final_hash_matches = true after fixing scenario contamination.

VERIFY-017 State migration: PASS
  v0.1 state migrated once, original preserved as state-v1-*.toml, damaged
  state reported, old backups without sidecar restore content, unknown
  permissions are not invented.

OPT-001 Doctor optimization: PASS
  One pacman -Q instead of five. Median 39.69 ms vs ~247 ms baseline
  (84% reduction).

REGRESSION RESULTS

Previous tests: 59
New tests: 16
Total tests: 75
Passed: 75
Failed: 0
Partial: 0
Skipped: 0 (inside the automated suite)
Not implemented: 0

TRANSACTION INTEGRITY

Real SIGINT interruptions: 7 phases, all recovered
Real SIGTERM interruptions: 7 phases, all recovered
Real SIGKILL interruptions: 7 phases + 12 batch points, all recovered
Interrupted transactions: detected in every applicable scenario
Recovered transactions: all applicable scenarios
Failed recoveries: 0
Unexpected file modifications: 0
Permission mismatches: 0
State inconsistencies: 0
Pending transactions: 0 after recovery

CONCURRENCY

Cycles executed: 100
Concurrent processes: 8 per cycle
Duplicate IDs: 0
Lock violations: 0
Overwritten backups: 0
Resource scope conflicts: 0 (state and config locks)

HYPRLAND INTEGRATION

Versions tested: 0.57.2
Configuration formats tested: Lua (structurally), Hyprlang (validation unit tests)
Real session tested: NO
Successful rice applications: 0 (not attempted on real config)
Successful reloads: 0 in v0.1.2 (plain reload of existing config in v0.1.1)
Invalid configurations tested: synthetic only
Configuration errors detected: synthetic only
Successful automatic rollbacks: synthetic only
Compositor crashes: 0

COMPONENT MANAGEMENT

Managed processes started: synthetic fake waybar
Managed processes stopped: synthetic fake waybar
Managed processes restored: not tested in real desktop
Duplicated processes: 0 (second start refused)
Unmanaged processes affected: 0
PID identity verification: PID file plus /proc cmdline and RICEKIT_MANAGED

SECURITY

Root execution protection: SKIPPED (static check only)
Network isolation: SKIPPED (no network crates statically)
Disk exhaustion recovery: SKIPPED
Filesystem safety: PASS (synthetic TOCTOU and special-file tests)
Cargo audit: SKIPPED
Known vulnerabilities: unknown

PERFORMANCE

Binary size: 1,65 MB (target < 3 MB) PASS
Startup time: 1,42 ms median (target < 10 ms) PASS
Typical RAM usage: not re-measured in this run; baseline 8,62 MB
RAM with 1000 files: 17,36 MB (target < 20 MB) PASS
Doctor time: 39,69 ms median (baseline ~247 ms) PASS
Validate: 1,70 ms median
Dry-run: 1,74 ms median
Apply 1 file: 2,84 ms median
Apply 1000 files: 194,01 ms
Apply 10000 files: 3380,70 ms
Rollback: 207,83 ms minimum (median inflated by one cold-run outlier)
Recovery: 99,35 ms median

FINAL INTEGRITY

Content hashes match: YES (50 switch cycles, final hash equals baseline)
Original permissions match: YES for 0600/0640/0644/0755
Inventory consistent: YES
State consistent: YES
Unexpected temporary files: 0
Real user configuration modified: NO

RELEASE READINESS

Core stable: YES
Crash recovery verified: YES for instrumented phases and synthetic environments
Hyprland integration verified: NO
Component lifecycle verified: NO (synthetic only)
Security checks completed: NO
Safe for trusted local rices: PARTIAL
Ready for v0.2.0: YES with explicit pending verifications

FINAL VERDICT:

v0.1.2 demonstrates reproducible integrity, locking and crash recovery in an
isolated CLI environment. All 75 automated tests pass. The version is NOT
declared fully approved because P0 tests requiring a disposable Hyprland
session, root execution and disk exhaustion are SKIPPED. It is a stable
candidate to begin v0.2.0 provided those risks are tracked.

KNOWN LIMITATIONS:

- No disposable graphical session; no real rice application in Hyprland.
- Root, network isolation, disk exhaustion and cargo audit untested.
- Lua semantics are not statically validated; no third-party Lua is executed.
- UID/GID, ACL, xattr and special bits are not restored.
- Progress persistence is batched (500 operations), but the plan and backup
  are durable before any destructive write.

REMAINING RISKS:

- A real compositor reload failure with automatic rollback remains unverified.
- Real desktop component lifecycle (start/stop/restart) remains unverified.
- Vulnerabilities in Rust dependencies are unknown without cargo audit.

RECOMMENDATIONS:

1. Prepare a disposable Arch VM with a Hyprland session and execute VERIFY-008
   and VERIFY-009 with two visually distinguishable rice configurations.
2. Authorize and execute root, network-isolation and ENOSPC tests.
3. Install cargo-audit with authorization and audit Cargo.lock.
4. Keep the 75-test suite as the regression gate for v0.2.0.
