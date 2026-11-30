RICEKIT v0.6.2

DESKTOP RELIABILITY — FINAL CHECKPOINT

GENERAL

Tested source commit: to be recorded after the correction commit
Evidence commit: to be recorded after the evidence commit
Ordinary CLI hash: 7d43c04223b6c7186cc750ca4ca12ec667b358a2d037dfd13643f9d82ec2b0f8
Ordinary GUI hash: a069bed09cc7982f51dfea7b0bc03fc82b099916c74ddc2a0553e7e66e69186b
Integration CLI hash: d8d771b4dde97d1f80bad4a5818a4c5fe0efb59067e6aa06e7a5943501c45bf2
Integration GUI hash: 64454f552b6fa145fc474c79aab9700e7ee2ae06a20b4e5829301ecba9f00534
VM checkpoint: arch-sequence-checkpoint.qcow2, arch-fault-checkpoint.qcow2
GTK backend: wayland
Hyprland version: 0.57.2

FAULT INSTRUMENTATION

Dedicated test build: PASS (feature integration-test, separate target directory)
Ordinary release hooks excluded: PASS (fault env produced no marker)
Fault points implemented: 9
Fault scenarios executed: 5
Fault points actually reached: 5

INVALID CONFIGURATION RECOVERY

FAIL-001 Legacy configuration: PASS (preflight rejection)
FAIL-002 Invalid Lua syntax: PASS (automatic rollback)
FAIL-003 Invalid compositor option: PASS (automatic rollback)
FAIL-004 Missing Lua module: PASS (automatic rollback)
FAIL-005 Runtime assertion mismatch: PASS (automatic rollback)
FAIL-006 Reload or verification failure: PASS (BEFORE_RUNTIME_VERIFICATION and BEFORE_COMPONENT_START reached; rollback verified)
FAIL-007 Managed component startup failure: PASS (early exit and controlled fake process)
FAIL-008 Restoration failure: PASS (BEFORE_ROLLBACK reached; recovery required enforced; GUI recovery completed)

COMPONENT LIFECYCLE

LIFE-001 Managed startup: PASS
LIFE-002 Changed component reload: PARTIAL
LIFE-003 Unchanged component preservation: PARTIAL
LIFE-004 Obsolete component shutdown: PASS
LIFE-005 Component restoration: PASS
LIFE-006 Unmanaged process preservation: PASS
LIFE-007 Process identity protection: PASS (synthetic reuse cases)
LIFE-008 Terminal preservation: PASS
LIFE-009 Duplicate prevention: PARTIAL
LIFE-010 Failed component restoration: PASS (BEFORE_COMPONENT_RESTORATION reached; recovery required enforced)

INTERRUPTION RECOVERY

Interrupted startup: PARTIAL (BEFORE_PROCESS_IDENTITY_PERSISTENCE reached; pending transaction detected; GUI recovery completed)
Interrupted shutdown: SKIPPED
Interrupted restoration: SKIPPED
Recovery-required enforcement: PASS
GUI recovery: PASS
Idempotent recovery: PASS (second recovery performed no destructive operation)
Unresolved transactions: 0 after recovery

SAFETY

Incorrect success states: 0
Duplicate managed processes: 0 in passing sequences
Obsolete managed processes: 0 in passing sequences
Unresolved ownership records: 0 after recovery
Unmanaged processes affected: 0
Manual cleanup required: only final test-environment restoration after scenarios

FINAL DESKTOP

Original file hashes restored: YES (41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17)
Original permissions restored: YES (644 tester:tester)
Original runtime values restored: YES (5, 20, 1)
Original component state restored: YES (no RiceKit-owned Waybar)
Inventory reconciled: YES
Pending recovery: NO
Configuration errors: 0

REGRESSION

Previous tests: 147
New tests: 1 (ordinary-build fault no-op)
Total passed: 148
Failed: 0
Skipped: interrupted shutdown, interrupted restoration, LIFE-002/003 full verification

GATE B — Desktop reliability:

PARTIAL

REMAINING BLOCKERS:

- Interrupted component shutdown and interrupted restoration scenarios were not
  executed, although their fault points are implemented.
- Changed-component reload and unchanged-component preservation remain only
  partially verified.

REMAINING RISKS:

- Residual PID-reuse window exists because /proc attribute verification is used
  instead of pidfd-based signalling.
- Integration-test binaries must never be distributed as ordinary releases.

NEXT REQUIRED ACTION:

Execute the interrupted shutdown and restoration scenarios with the
integration-test build, complete LIFE-002/003 verification, then re-evaluate
Gate B before proceeding to Gate A.
