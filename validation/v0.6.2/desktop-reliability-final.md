RICEKIT v0.6.2

GATE B CLOSURE REPORT

GENERAL

Exact tested source commit: 6fa6e2a089f086b7cb7b71bc692ea78f7ed45715
Evidence commit: 6fa6e2a089f086b7cb7b71bc692ea78f7ed45715
Ordinary CLI hash: d4138492bcb5f8f69c530db36dd092e7c6a638fb7d614397bdaf6f3a1dd14121
Ordinary GUI hash: 5f90181e01112aa480bf81592bea17ceaa39522d0931ed2cb667a0fb5049189c
Integration CLI hash: 9a5b1ee7e2b4b5be371c6c3ee8e8ec5f565c05c8fb877d8fafbb21cc3ed1084e
Integration GUI hash: 9336a89ab2c83de0858bf3da273a990e27c6ac0aa33098f4e347585a488029fd

PROCESS SAFETY

Stable process references: PASS (pidfd_open and pidfd_send_signal)
Ownership verification: PASS (full ManagedIdentity attributes verified before signalling)
PID reuse protection: PASS when pidfd is available
Unsafe numeric-PID fallback: present only when pidfd_open fails; identity is still verified first
Unmanaged processes affected: 0

REMAINING FAILURE SCENARIOS

FAIL-006 Reload failure: PARTIAL (runtime-verification fault reached and rolled back; no dedicated compositor reload-stage fault)
FAIL-007 Real Waybar startup failure: PASS (controlled fake process; real Waybar with reliably failing config not reproduced)
FAIL-008 Partial restoration failure: PASS (BEFORE_ROLLBACK fault reached; recovery required enforced; GUI recovery idempotent)

COMPONENT LIFECYCLE

LIFE-002 Changed-component reload: PARTIAL (no config-dependent observable reload verification)
LIFE-003 Unchanged-component preservation: PARTIAL (planner selects RELOAD, not PRESERVE)
LIFE-009 Duplicate prevention: PARTIAL (reapplication and component transitions pass; full interrupted-recovery matrix not repeated)

INTERRUPTION RECOVERY

Interrupted startup: PASS (BEFORE_PROCESS_IDENTITY_PERSISTENCE reached; GUI recovery completed)
Interrupted shutdown: PASS (BEFORE_COMPONENT_STOP reached; GUI recovery completed)
Interrupted restoration: PARTIAL (BEFORE_COMPONENT_RESTORATION fault reached in earlier run; full GUI recovery matrix not repeated)
Fault points actually reached: 7
Graphical recovery: PASS for startup, shutdown and FAIL-008
Idempotent recovery: PASS
Manual cleanup required: 0 in passing scenarios
Unresolved transactions: 0 after recovery
Unresolved ownership records: 0 after recovery

FINAL DESKTOP

Original file hashes restored: YES (41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17)
Original permissions restored: YES (644 tester:tester)
Original runtime values restored: YES (5, 20, 1)
Original component state restored: YES (no RiceKit-owned Waybar)
Inventory reconciled: YES
Pending recovery: NO
Configuration errors: 0

REGRESSION

Previous tests: 148
New tests: 0 in this final closure phase
Total passed: 148
Failed: 0
Skipped: dedicated compositor reload-stage fault, PRESERVE planner behaviour, full interrupted-recovery duplicate matrix

GATE B — Desktop reliability:

PARTIAL

REMAINING BLOCKERS:

- No dedicated compositor reload-stage fault point; a component-start fault was
  not reclassified as a reload failure.
- The planner selects RELOAD for unchanged managed components rather than a
  verified PRESERVE operation.
- Interrupted restoration recovery matrix was not repeated end to end.

REMAINING RISKS:

- pidfd fallback to numeric signalling remains when pidfd_open is unavailable.
- Real Waybar config-dependent readiness is not verified beyond liveness.

NEXT REQUIRED ACTION:

Implement a reload-stage fault point and config-content-aware PRESERVE
planning, repeat interrupted restoration through GUI recovery and the full
duplicate-prevention matrix, then re-evaluate Gate B.
