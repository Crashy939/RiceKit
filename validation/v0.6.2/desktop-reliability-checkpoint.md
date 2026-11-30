RICEKIT v0.6.2

DESKTOP RELIABILITY CHECKPOINT

GENERAL

Tested source commit: to be recorded in revision.txt after the commit that
  includes the Hyprland format-classification fix
Evidence commit: to be recorded after the evidence commit
CLI executable hash: d9c8074a5d412dc5dc14444a31d9628f30d38ae726c623e416fbea4ceb918291
GUI executable hash: f6050bac87ce50f88af5519b5d3e31a0103a8720aed870dd362ee6cb6c0bf82a
VM checkpoint: /home/Isaac/rk-vm/arch-sequence-checkpoint.qcow2 and
  /home/Isaac/rk-vm/arch-fault-checkpoint.qcow2 (both verified)
GTK backend: wayland
Hyprland version: 0.57.2
Automated interaction mechanism: AT-SPI accessible actions

BASELINE

Three-rice sequences previously verified: 2 (all transitions PASS)
Existing automated tests: 143 after the new regression test

INVALID CONFIGURATION RECOVERY

FAIL-001 Legacy configuration: PASS (preflight rejection, no file modified)
FAIL-002 Invalid Lua syntax: PASS (runtime verification failure + automatic rollback)
FAIL-003 Invalid compositor option: PASS (config error reported + automatic rollback)
FAIL-004 Missing Lua module: PASS (runtime verification failure + automatic rollback)
FAIL-005 Runtime assertion mismatch: PASS (declared gaps_in 12, active 8; automatic rollback)
FAIL-006 Reload or verification failure: SKIPPED (no release-binary fault instrumentation)
FAIL-007 Managed component startup failure: PARTIAL (Waybar exited; engine did not classify activation failure)
FAIL-008 Restoration failure: SKIPPED (no release-binary fault instrumentation)

FAILURE RESULTS

Configurations rejected before modification: 1
Applications that failed after modification: 4
Automatic rollbacks attempted: 4
Automatic rollbacks verified: 4 (files, permissions and runtime values restored)
Recovery-required states: 0 observed
Successful recoveries: 0 required
Incorrect success states: 0
Unexpected modifications: 0

COMPONENT LIFECYCLE

LIFE-001 Managed startup: PASS (Waybar PID 14149, managed marker verified)
LIFE-002 Changed component reload: PARTIAL (same PID, no distinguishable reload)
LIFE-003 Unchanged component preservation: PARTIAL (same PID; plan classification not captured)
LIFE-004 Obsolete component shutdown: FAIL (Waybar PID and pid file persisted; manual cleanup required)
LIFE-005 Component restoration: PARTIAL (files/runtime restored; component restart not observed)
LIFE-006 Unmanaged process preservation: PASS (Kitty PID 13537 preserved)
LIFE-007 Process identity protection: PARTIAL (valid identity verified; stale PID not dynamic)
LIFE-008 Terminal preservation: PASS (terminal and sleep process preserved)
LIFE-009 Duplicate prevention: PARTIAL (no duplicates, but obsolete process persisted)
LIFE-010 Failed component restoration: SKIPPED (no release fault instrumentation)

COMPONENT RESULTS

Managed processes started: 1 (Waybar 14149)
Managed processes stopped: 0 verified (defect in LIFE-004)
Managed processes reloaded: 0 verified
Managed processes preserved: 1 (unchanged PID across component rices)
Duplicate managed processes: 0
Unmanaged processes affected: 0
Existing terminal sessions affected: 0

FINAL DESKTOP STATE

Original file hashes restored: YES
  (41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17)
Original file permissions restored: YES (644 tester:tester)
Original runtime values restored: YES (5, 20, 1)
Original component state restored: YES after manual cleanup of orphan Waybar PID
  and stale pid file; engine did not perform the cleanup
Original inventory reconciled: NO (stale Waybar pid file required manual removal)
Pending recovery: NO
Configuration errors: 0

REGRESSION

Previous automated tests: 142
New tests: 1 (unrelated dotfiles do not change Hyprland config format)
Total passed: 143
Failed: 0
Skipped: 0 in the automated scope

GATE B — Desktop reliability:

PARTIAL

REMAINING BLOCKERS:

B1 — Obsolete managed Waybar process is not reliably stopped when a rice no
  longer declares it; its PID file remains. This violates LIFE-004.
B2 — FAIL-006, FAIL-008 and LIFE-010 require fault injection that is absent
  from the release binary; they were not executed.
B3 — Component reload/activation classification is only partially observed.

REMAINING RISKS:

- A managed component that exits silently is not reported as a failed
  activation; the engine may still report success.
- Stale PID files can outlive their processes.
- Restoration of managed components was not demonstrated end to end.

NEXT REQUIRED ACTION:

Fix managed component shutdown verification and stale PID cleanup, add a
focused regression test, then repeat LIFE-004 and LIFE-005 through GUI
controls before reconsidering Gate B.
