# Gate C Phase 5N — Diagnostic loader resource containment

Date: 2026-12-06

Decision: **PASS_WITH_SCOPE** for the already-qualified helper deadline and
process cleanup boundary; **PARTIAL** for the complete GUI aggregate resource
matrix.

The current diagnostic loader retained the production helper policy:

- Address space: 256 MiB.
- CPU: 6 seconds.
- File size: 160 MiB.
- Open files: 64.
- Parent deadline: 5 seconds.

The Phase 5L production-path integration observation returned `Err(Timeout)` at
approximately 5,136 ms, killed and reaped the helper descendants, published no
invalid cache entry, and succeeded on a subsequent valid preview. This is
qualifying helper-boundary evidence, not proof that ordinary
`glycin-image-rs` itself was independently held beyond the deadline.

The retained direct loader and resource evidence also records matching limits,
bounded input/output policies, no oversized cache publication, and successful
valid follow-up decoding. The historical large-allocation observation remains
scoped: it contained the failure but did not demonstrate graceful native
decoder rejection.

The Phase 5N two-GUI run established two simultaneous diagnostic process trees,
but the GUI cancellation did not complete. Consequently no new aggregate GUI
PSS, descendant-cleanup or cache-publication PASS is claimed from that run.

Evidence: `preview-resource-tests.json`,
`evidence/phase5l-20261206/phase5l-deadline/`, and
`evidence/phase5n-20261206/phase5n-two-gui-r5/`.
