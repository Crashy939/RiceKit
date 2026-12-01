RICEKIT v0.6.2

RELIABILITY & SECURITY REPORT

Version: 0.6.2 development candidate (no release tag)
Tested source commit: 7444e4c4be4aab2562932de90ed36d5daa49bfd1
Evidence commit: 05db63f04adad0862c33864c7ddf15eab4a059a0
Testing environment: disposable Arch Linux 2026.11.01 QEMU/KVM VM with a real
Hyprland 0.57.2 Wayland session, dedicated test user tester, SSH and serial
console access; interactions driven with xdotool under Xvfb inside the VM. The
primary desktop was not modified.
Build capabilities: default release build; `real-install` and
`unattended-rotation` disabled.

UPDATE (continuation): the Hyprland format-compatibility defect was fixed in
the shared engine, explicit manifest metadata and runtime activation
verification were added. The native GUI activation checkpoint then PASSED:
RiceKit ran on the native GTK Wayland backend, AT-SPI accessible actions drove
the review/cancel/confirm flow, Rice A was applied with runtime values 8/16/2,
and rollback restored the original file, permissions and runtime values 5/20/1.
See `checkpoint.md`, `native-wayland-interaction.json`, `gui-rollback.json` and
`runtime-activation.json`. Total automated tests: 142.

DESKTOP-001 milestone: the complete three-rice sequence (original -> A -> B ->
C -> restore B -> restore A -> restore original) was executed twice through
AT-SPI on the native GTK Wayland GUI with all runtime assertions matching after
every transition. See `three-rice-sequence.json`, `three-rice-sequence-run1.json`
and `three-rice-sequence-run2.json`. Only this milestone is claimed here; the
remaining security and reliability gates are still open.

ACCEPTANCE GATES

GATE A — Graphical reliability: PARTIAL.
  GUI launch, sidebar navigation, library rendering, Apply confirmation and a
  confirmed GUI application of rice-a@1.0.0 were executed in the VM. The
  engine wrote 5 managed files and created backup
  20261130-013129-1942-18ecae910a0b4ca3. Full grouped plan dialog, detailed
  result dialog, reliable rollback dialog and widget-level tests are missing.
GATE B — Desktop reliability: PARTIAL.
  ENV-001 was completed: the disposable VM boots a real Hyprland Wayland
  session and the RiceKit GUI rendered under it (grim screenshot). One GUI
  application was performed. Compositor activation was NOT verified because
  Rice A wrote a legacy hyprland.conf while Hyprland 0.57.2 reads
  hyprland.lua; hyprctl continued to report gaps_in 5, gaps_out 20 and
  border_size 1. The full three-rice sequence, invalid-configuration recovery
  and component lifecycle remain unverified.
GATE C — Content security: PARTIAL.
  Pre-decode size/extension checks and inert metadata rendering exist; no
  sandboxed decoder, decoded limits, bounded caches, filesystem fault tests
  or ENOSPC recovery.
GATE D — Remote distribution: SKIPPED.
  No controlled TLS fixtures, archive resource tests, cargo audit or license
  scanner.
GATE E — Optional capabilities: RESTRICTED.
  Privileged installation and unattended rotation remain disabled.

Mandatory gates A, B and C did not pass. No v0.6.2 release tag was created.

FUNCTIONAL RESULTS

GUI interaction tests: 28 scenarios recorded — 9 PASS, 5 PARTIAL, 14 SKIPPED;
0 widget-level tests added in the repository.
GUI-driven applications: 1 (rice-a@1.0.0) with 5 managed files written.
GUI-driven rollbacks: 0 confirmed; original file hash and permissions were
  restored after a GUI interaction but the dialog confirmation was not
  reliably captured.
Invalid configurations rejected: 0 tested.
Automatic recoveries: 0.
Managed components started: 0 (Waybar/Hyprpaper configured but not verified
  as processes).
Managed components stopped: 0.
Original content restored: PASS (sha256
  5788cb7b1e9e08ac96a306b5d7f6bec7e8c7d569a38fb52010de95783f8f4b29).
Original permissions restored: PASS (644 tester:tester).
Unmanaged processes affected: 0.

SECURITY

Sandboxed image decoder: NOT_IMPLEMENTED.
Decoded resource limits: NOT_IMPLEMENTED (compressed size/extension only).
Cache limits: NOT_IMPLEMENTED.
Filesystem race protection: SKIPPED.
ENOSPC recovery: SKIPPED.
TLS verification: SKIPPED.
Network isolation: SKIPPED (only user-mode NAT used for setup).
Root execution protection: PASS by construction (ordinary build gates).
Dependency audit: SKIPPED (cargo audit unavailable).
License audit: PARTIAL (manual review; automated compatibility review missing).

CONCURRENCY

Executed scenarios: 0
Lock violations: 0 (no scenario executed)
Deadlocks: 0 (no scenario executed)
Stale confirmations accepted: 0 (no scenario executed)
Duplicate transactions: 0 (no scenario executed)
Unexpected modifications: 0 (no scenario executed)

PERFORMANCE

CLI binary size: 5.84 MB
GUI binary size: 4.19 MB
Wayland startup: not measured (session used for rendering verification only)
Idle RSS: 332,772 KiB (inherited Xvfb measurement on host)
Idle PSS: 159,201 KiB (inherited Xvfb measurement on host)
Peak memory: 332,772 KiB VmHWM (inherited)
Idle CPU: approximately zero over 3 seconds (inherited Xvfb measurement)
Thumbnail cache size: not implemented
Search latency: not measured
Memory growth: +128 KiB after 100 Xvfb navigation operations (inherited)

TEST RESULTS

Previous tests: 135
New engine tests: 0
New presentation tests: 0
New widget interaction tests: 0
Executed integration scenarios: 1 confirmed GUI apply plus 8 xdotool
  interactions and 4 engine state checks in the disposable VM
Passed: 135 automated tests
Failed: 0 automated; 1 integration defect (compositor activation not verified)
Partial: GATE A, GATE B, GATE C and 5 GUI scenarios
Skipped: 14 GUI scenarios plus DESKTOP-002, DESKTOP-003, SEC-001 (limits),
  SEC-002, SEC-003, SEC-004, CON-001, CAP-001 and PERF-001 Wayland metrics

RELEASE READINESS

Safe for trusted local desktop use: PARTIAL (real VM apply executed, but
  compositor activation could not be verified)
Safe for public community distribution: NO
Privileged installation approved: NO
Unattended rotation approved: NO
Ready for v0.7.0: NO — mandatory gates remain unresolved
Production ready: NO

BLOCKERS:

B1 — Compositor activation: the engine wrote a legacy hyprland.conf that
  Hyprland 0.57.2 does not load. A Lua-configured rice (rice-lua) was prepared
  but its GUI apply did not complete reliably, so `hyprctl getoption` still
  reported default values. This must be fixed before GATE B can pass.
B2 — GUI reliability: full grouped plan, detailed results, reliable rollback
  confirmation, recovery UI and widget-level tests are still missing.
B3 — Content security: no sandboxed decoder or decoded resource limits; no
  filesystem fault or ENOSPC tests.
B4 — Remote distribution: no TLS fixtures, cargo audit or license scanner.
B5 — Optional capabilities: privileged installation and unattended rotation
  remain independently unverified.

REMAINING RISKS:

- Applying a rice can change files without changing the running compositor if
  the package uses a config format the compositor does not load.
- GUI interactions driven by synthetic input are not equivalent to real user
  interaction on the primary desktop.
- No concurrency or recovery verification has been performed in the VM.
- A verified backup does not guarantee compositor state was activated.

REQUIRED USER ACTIONS:

1. Fix the test rices to use Hyprland 0.57 Lua configuration (hl.config) and
   rerun the three-rice GUI sequence with `hyprctl getoption` assertions.
2. Add widget-level GUI tests and reliable rollback/recovery dialogs.
3. Authorize installing cargo-audit, cargo-deny and a license scanner, then
   execute GATE D.
4. Complete SEC-001 decoder isolation, SEC-002 fault injection and CON-001
   concurrency before enabling any optional capability.

FINAL VERDICT:

ENV-001 was successfully recovered: a disposable Arch Linux VM with a real
Hyprland Wayland session now exists, the GUI renders under Wayland, and one
application was genuinely driven through GUI controls with engine state and
file restoration verified. However, compositor activation was not verified,
and the remaining mandatory gates are still partial. This remains an
unfinished development candidate. No v0.6.2 tag was created; work must resume
after the blockers above are resolved.


DESKTOP RELIABILITY UPDATE (DESKTOP-002/003): five invalid-configuration scenarios were executed through the GUI; four post-modification failures produced verified automatic rollbacks, and the legacy package was rejected before modification. Managed Waybar startup and unmanaged Kitty preservation were verified. LIFE-004 failed: an obsolete managed Waybar process and its PID file persisted, requiring manual cleanup in the disposable VM. Gate B is PARTIAL. See desktop-reliability-checkpoint.md.


MANAGED COMPONENT CORRECTION: obsolete Waybar shutdown, startup failure detection, identity verification and transactional component restoration were corrected and verified through the GUI. Root cause and evidence: component-lifecycle-checkpoint.md, lifecycle-root-cause.md, component-shutdown-tests.json, component-startup-tests.json, component-restoration-tests.json. 147 automated tests pass.


FAULT INJECTION CLOSURE: dedicated integration-test build added with one-shot deterministic fault points; ordinary release excludes hooks (verified). FAIL-006, FAIL-008, LIFE-010 and interrupted startup reached their fault points and produced verified recovery behaviour. Interrupted shutdown and interrupted restoration remain SKIPPED; Gate B remains PARTIAL. See desktop-reliability-final.md.


GATE B CLOSURE ATTEMPT: pidfd-based stable signalling added; interrupted startup and shutdown faults reached and recovered; compositor reload-stage fault, PRESERVE planner behaviour and interrupted restoration remain open. Gate B remains PARTIAL. See desktop-reliability-final.md.
