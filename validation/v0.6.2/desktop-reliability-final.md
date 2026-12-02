RICEKIT v0.6.2 — GATE B RESOLUTION

GENERAL

Exact tested source commit: d19a9cbfcf06901460a74263448445ef7e4dbcc5 plus the
  Gate B correction diff recorded in evidence commit 00d2e03a0b5bd0d8ce95c82552e39beb6d125e1c
Evidence commit: 00d2e03a0b5bd0d8ce95c82552e39beb6d125e1c
Prior evidence commits: d19a9cbfcf06901460a74263448445ef7e4dbcc5,
  6fa6e2a089f086b7cb7b71bc692ea78f7ed45715
Ordinary CLI hash: cd9b1a14ecb5955d62fe7b5e88137980ca2b4297507bff60f0da37e8b4abf98d
Ordinary GUI hash: 68730e93f3314439ef5f30a0f690ef21f709bbe6108c7924af2885973e42d720
Integration CLI hash: 274f08c02035f8dec4823e12ecc9e6e0150f267905d19f6de6703e6dc3f6e981
Integration GUI hash: 982dcdb807d8c8668ca0f2285fbfe9c585e8b6ce120a32974ad3373ad0213b5c
Local and VM hashes verified identical; ordinary binaries pass
  packaging/verify-release-binary.sh, integration binaries are rejected by it.
Testbed: disposable Arch Linux VM, Hyprland 0.57.2, native Wayland/GTK4 GUI,
  AT-SPI controls, integration-test Cargo feature only in integration binaries.
Primary desktop was not modified. No v0.6.2 tag was created.
Sources of truth: preservation-final.json, components-final.json,
  faults-final.json, baseline-final5.json, final-state.json, screenshots/,
  gate-results.json, revision.txt. Previous evidence retained in
  faults-prior-final4.json and desktop-reliability-prior.md.

PROCESS SAFETY

Stable process signalling: PASS. Managed signalling uses pidfd_open plus
  pidfd_send_signal after full ManagedIdentity verification (pid, component,
  start_ticks, exe, boot_id, user, session). Termination is verified against
  /proc and an already-exited process is reconciled without a signal.
Unsafe numeric-PID fallback: REMOVED. No managed path sends a signal to a
  numeric PID when pidfd creation or identity verification fails; failure is
  conservative and unresolved ownership records are preserved.
Identity regression tests: PASS. New tests cover pidfd signalling, pidfd_open
  failure, identity mismatch, process exit during verification, PID reuse and
  unmanaged process preservation. Regression suite: 172 passed, 0 failed.
Unmanaged processes affected: 0. Only processes marked RICEKIT_MANAGED=1 with
  RICEKIT_COMPONENT=<name> are reconciled after ownership verification.
  LIFE-009-unexpected-exit shows an externally killed Waybar is not adopted;
  reapply creates exactly one new verified identity (PID 16743).

COMPONENT PLANNING

LIFE-002 Changed-component reload: PASS. A -> B planned
  reload=["hyprland","waybar"], preserving PID 947 but reloading both changed
  components; observed runtime 8/16/2 -> 12/24/4 and changed Waybar files.
  B -> A and comp-a -> comp-b behaved identically with reload of changed
  components only (components-final.json).
LIFE-003 Unchanged-component preservation: PASS. B -> C planned
  reload=["hyprland"], keep=["kitty","waybar"]; Waybar PID 947 and
  start_ticks 23854 were unchanged, with no STOPPED/RELOADED Waybar action in
  the component trace, while Hyprland runtime changed 12/24/4 -> 2/4/1.
  A -> A planned keep=["hyprland","kitty","waybar"] with no action at all.
  Waybar config/style are byte-identical between B and C.
LIFE-009 Duplicate prevention: PASS. Verified for unchanged reapply, changed
  configuration, component removal (comp-c stopped Waybar), restoration
  (comp-a started exactly one new Waybar), unexpected process exit, and all
  interrupted recovery scenarios. Actual identity records and PIDs, not only
  process counts, are recorded in preservation-final.json,
  components-final.json and faults-final.json.

FAILURE RECOVERY

FAIL-006 Compositor reload failure: PASS. The exact
  BEFORE_COMPOSITOR_RELOAD fault was reached in the integration GUI; the
  result was "component activation failed: hyprland" with automatic rollback
  (4 restored, 0 removed, transaction rolled_back). Active rice, file hashes,
  permissions, Waybar identity/PID 947 and runtime 2/4/1 matched the previous
  state; no pending transaction remained. Additional BEFORE_RUNTIME_VERIFICATION
  fault independently produced the same restored state. No component-start
  fault was substituted.
FAIL-007 Real Waybar startup failure: PASS. The real /usr/bin/waybar was used
  with the controlled fail-waybar-real manifest; Waybar exited on malformed
  JSON, was classified as "managed component waybar exited during startup
  verification", and automatic rollback restored the previous comp-c desktop.
  /usr/bin/waybar hash was unchanged:
  81bdae629c8a78416488a91aa0c54bda020d623011f2f927b91576015efdebf3.
  No system executable was replaced.
FAIL-008 Partial restoration failure: PASS. AFTER_FILE_RESTORATION fired
  after at least one real restoration step and left transaction
  20261201-234909-3301-18ed4624afa6dceb in RECOVERY_REQUIRED. A fresh ordinary
  GUI blocked an incompatible apply with "recovery required for incomplete
  transaction(s)". After removing the fault environment, recovery was
  confirmed through the GUI Recover button: active rice comp-c, restored file
  hashes and permissions, runtime 2/4/1, Waybar stopped, no ownership records,
  no pending transactions. A second fresh GUI offered no recovery and state was
  unchanged; a subsequent ordinary apply of comp-a succeeded without manual
  cleanup, confirming inventory reconciliation.

INTERRUPTION RECOVERY

Startup: PASS. BEFORE_PROCESS_IDENTITY_PERSISTENCE reached; integration process
  killed with pending ACTIVATING_COMPONENTS, orphan Waybar PID 5510 and a stale
  PID file but no verified identity. Ordinary GUI recovery stopped the orphan,
  restored comp-c, runtime 2/4/1 and an empty component record set.
Shutdown: PASS. BEFORE_COMPONENT_STOP reached; after kill, pending
  ACTIVATING_COMPONENTS with Waybar PID 6313 still present. Ordinary GUI
  recovery restored comp-a, retained the same verified Waybar PID 6313 and
  runtime 8/16/2, with no duplicate.
After termination request: PASS. AFTER_TERMINATION_REQUEST and
  BEFORE_TERMINATION_VERIFICATION reached in two separate runs; Waybar had
  exited, pending transaction remained. GUI recovery restored comp-a with one
  new verified Waybar (PIDs 8838 and 10270 respectively).
Restoration: PASS. AFTER_FILE_RESTORATION (pause), DURING_COMPONENT_RESTORATION,
  AFTER_COMPONENT_RESTORATION and BEFORE_TRANSACTION_COMMIT all reached; each
  integration process was killed, and ordinary GUI recovery restored the
  expected target comp-c with files, permissions, runtime 2/4/1, stopped
  Waybar, empty ownership records and zero pending transactions.
Fault points actually reached: BEFORE_COMPOSITOR_RELOAD,
  BEFORE_RUNTIME_VERIFICATION, AFTER_FILE_RESTORATION, BEFORE_PROCESS_IDENTITY_PERSISTENCE,
  BEFORE_COMPONENT_STOP, AFTER_TERMINATION_REQUEST, BEFORE_TERMINATION_VERIFICATION,
  DURING_COMPONENT_RESTORATION, AFTER_COMPONENT_RESTORATION, BEFORE_TRANSACTION_COMMIT.
  Marker files and watcher logs are retained with the records.
Graphical recovery: PASS for all interrupted and FAIL-008 scenarios, using the
  AT-SPI Recover button in an ordinary release GUI after restart.
Idempotent recovery: PASS. Repeated recovery in a fresh ordinary GUI reported
  no pending recovery, identical files, runtime, PIDs and inventory in every
  scenario.
No unrelated processes terminated: Hyprland PID 322 was unchanged in all 13
  fault scenarios. No unexpected duplicates, untracked managed processes,
  unresolved ownership records or unresolved transactions were observed.
  Manual cleanup was not required to obtain any recovery result.

FINAL STATE

Original files restored: YES. Pristine baseline hyprland.lua hash
  41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17 restored
  in the disposable VM after evidence (final-state.json).
Original permissions restored: YES, 644 tester:tester for hyprland.lua.
Original runtime values restored: YES, gaps_in 5, gaps_out 20, border_size 1.
Expected component state restored: YES. No active rice, no managed files, no
  RiceKit-owned Waybar, Hyprland PID 322 still running.
Unexpected duplicate processes: 0.
Unmanaged processes affected: 0.
Unresolved ownership records: 0 (no identities, PID files or marked orphans).
Unresolved transactions: 0.
Manual cleanup required: 0 for recovery; test artefacts in the disposable VM
  were cleared only after every result had been recorded.
Ordinary builds with RICEKIT_TEST_FAULT set applied comp-b successfully with
  no marker file, confirming fault hooks are compiled out of ordinary binaries.

REGRESSION

Previous tests: 148 preserved.
New tests: 24 (process identity/signalling, content-aware planning,
  interrupted rollback state and inventory reconciliation, restored-original
  metadata, failure and recovery regressions).
Total passed: 172.
Failed: 0.
Skipped: 0.
Workspace check, test, release build, Clippy -D warnings and rustfmt all pass.
Three-rice sequence and managed-component sequence repeated with the corrected
  ordinary release binaries (preservation-final.json, components-final.json).
Persistent-component adapter coverage retained; GPL-3.0-or-later, English-only
  content, independent CLI, GTK4, transactional engine and in-window review
  unchanged. real-install and unattended-rotation remain disabled; integration
  binaries are not distributed.

GATE B: PASS

REMAINING BLOCKERS:

None for Gate B.

NEXT REQUIRED ACTION:

Proceed directly to Gate A graphical reliability and concurrency using this
  corrected source tree and ordinary release binaries. Gates A, B and C remain
  mandatory for v0.6.2; Gate D remains mandatory for public distribution;
  Gate E remains restricted. Do not tag v0.6.2 until all mandatory gates pass.
