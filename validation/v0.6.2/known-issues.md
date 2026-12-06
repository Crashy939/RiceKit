# RiceKit v0.6.2 — Accepted Gate A Known Issues

Date: 2026-12-04

These items are accepted residual risks for continued development. They do not constitute release approval.

1. Historical rollback SIGABRT: `ROOT_CAUSE_UNRESOLVED`. The preserved crash core and investigation records remain intact. Three current full-runtime release rollback repetitions did not reproduce the crash. No product fix is claimed.
2. Native file chooser: successful native chooser selection remains unverified. The production explicit-path alternative uses the same validation and engine pipeline and is verified.
3. Recovery banner reconstruction: a page created before a pending transaction may require an explicit `Refresh` before the recovery controls are reconstructed.

Gate A decision: `PASS_WITH_ACCEPTED_RESIDUAL_RISK` by owner acceptance on 2026-12-04.
Gate B: `PASS`, retained.
Gate C: `PARTIAL`; sandboxed decoder integration, full malicious-content matrix, TOCTOU race fixtures, ENOSPC fixtures and performance measurements remain open.

Phase 4B closes the exact 1 GiB decompressed boundary, four isolated private-tmpfs ENOSPC cases and two library publication interruption/recovery cases. Remaining open items are archive-extraction interruption, archive-specific publication failure, exhaustive descriptor-relative race coverage across every publication path, complete remote/download/GUI execution-boundary sentinel coverage, actual short-lived loader probes, decoder timeout/resource-failure acceptance, two-GUI cancellation and complete descendant/resource measurements. These remain explicitly unexecuted or partial; no PASS is inferred from unrelated focused tests.

## Phase 5 additions (2026-12-04)

The deterministic archive-extraction interruption and package-file publication
failure cases now have direct local evidence. These do not imply archive-
specific publication coverage. A controlled helper deadline boundary also
passes, but actual Glycin-loader timeout/termination and graceful resource
failure remain open. Remote/download/GUI execution sentinels, two-GUI
cancellation, actual-loader endpoint/IPC/FD probes and disposable-guest
performance measurements were not executed in the current batch because QEMU
was stopped. Gate C remains `PARTIAL`; Gate D remains `SKIPPED / NOT STARTED`.

## Phase 5B current native-runtime findings (2026-12-04)

The recovered snapshot-overlay VM was started and supplied current ordinary
GUI, integration-debug Discover/download, actual preview, loader and
two-window observations. This supersedes the earlier Phase-5 statement that
the VM was unavailable, but it does not close Gate C.

Still open: direct short-lived loader endpoint/IPC/FD sentinels, actual
Glycin deadline enforcement, proof of two simultaneous active decoder requests
across two GUIs, archive-specific publication failure, exhaustive publication
TOCTOU injection, graceful decoder resource-failure acceptance and the full
performance workload. The 5001x5001 GUI fixture was contained and recovered;
its direct Glycin helper returned an allocation error before the deadline.
The current measured GUI idle PSS was 192,573 kB and AT-SPI readiness was about
6.1 seconds, so those targets are not claimed as passes.
