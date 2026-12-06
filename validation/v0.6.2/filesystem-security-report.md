# RiceKit v0.6.2 — Phase 4 Filesystem Security Report

Status: **PARTIAL — targeted filesystem checks passed; Gate C remains open**

## Current evidence

- `FS-01` through `FS-08` are recorded in `filesystem-security-tests.json`.
- Source replacement after validation was exercised through the integration-only `library_source_hashed` checkpoint. The import remained contained, the registry and integrity verification matched the substituted bytes, and an outside sentinel was unchanged.
- Four concurrent production thumbnail publications completed under the cache lock and produced complete records.
- Export now rejects a tampered stored-package symlink before copying; the outside target remained unchanged.
- Archive extraction and package-copy paths reject links, special files, unsafe permissions and conflicting destinations.
- The historical Phase 4 workspace regression log records 208 passed, 0 failed and 0 ignored tests; the current Phase 4B run is recorded below.

## Remaining acceptance gaps

- Descriptor-relative `openat2`/equivalent containment evidence is not complete for every publication path.
- Deterministic interruption during publication and isolated ENOSPC behavior remain unexecuted.
- The archive interruption and publication-failure cases are explicitly `NOT_EXECUTED`; they are not inferred from unit tests.
- The current VM is stopped, so no Phase 4 binary deployment or guest filesystem probe was claimed.

## Traceability

- Focused evidence: `phase4-focused-current.txt`, SHA-256 `18cff5396b9f11c63cac1179c38cb5c1eefb2f53456fbd17391bd00503bbe7cf`.
- Historical full regression evidence: `phase4-regression-full.txt`, SHA-256 `fb049cd3cba922fb4a519c4622fa477cd02113fc4a3a4fd9ae03671a1ddd43dc`.
- Archive source: `src/remote/archive.rs`, SHA-256 `488fb9b8e7f1d53420a39ce79e980e80ed3d42a3693da001c53da0829c6a89e2`.
- Export source: `src/library/mod.rs`, SHA-256 `d072eb72bb4af11118c0575cb000ed37a3e47ba9b5e9d1ad678f7004b02bf0e9`.

No privileged package installation, primary-desktop mutation, real-install or unattended-rotation was used.

## Phase 5 local interruption and publication evidence (2026-12-04)

The new deterministic archive interruption test reached the integration-only
`archive_entry_extracting` checkpoint after a real archive payload write. The
child was terminated, the partial staging state was removed through the
ordinary cache-clean path, and a retry imported and verified the package. This
closes the exercised archive-extraction interruption case (`ARC-14`); it does
not close archive-specific publication failure.

The package-file publication test made the destination directory read-only and
observed the real publication `rename` failure. No new registry entry or
partial package directory remained, the existing version stayed verified, and
the retry after fixture restoration succeeded. This is recorded separately as
`LIB-PUB-FAIL-01`; it is not substituted for an archive-specific publication
fixture.

The current complete workspace run is **221 passed, 0 failed, 0 ignored**
(`phase5-regression-final.txt`, SHA-256
`7dbd0e3393d211808d201d6f57851a3af787f5fdff9d734b9c6aaee897f103a2`). The
ordinary release binaries were rebuilt and accepted by the packaging guard;
the integration CLI and GUI were rejected, while the helper has no fault
hooks. No QEMU guest was running during this batch, so remote, GUI and
guest-specific execution-boundary cases remain unexecuted.

The exercised descriptor-relative scope remains qualified: Linux
`openat2`/`openat` no-follow handling covers the tested package-copy and
archive-entry paths, not every publication path or an exhaustive injected
race matrix. Gate C remains **PARTIAL**.

## Phase 4B closure work (2026-12-04)

The current Phase 4B source adds Linux descriptor-relative containment for the exercised package-copy and archive-entry publication paths. `openat2` is used with no-symlink/no-magic-link resolution and there is no unrestricted path fallback on Linux. The dedicated parent-symlink regressions passed; this does not claim exhaustive race injection across every filesystem publication path.

## Phase 5B publication reconciliation (2026-12-04)

The current disposable-VM batch did not add a second archive-publication
fixture. The Phase 5 package-file publication failure remains a qualified
PASS: the existing version and registry were preserved and retry succeeded.
That result is not substituted for archive-file publication. Descriptor-relative
no-follow evidence remains limited to the exercised package-copy and
archive-entry paths; exhaustive race injection across every publication path
is still open. See `gatec-phase5b-native-runtime.json` for the current
traceability and status.

The exact production decompressed archive boundary was executed: a 1 GiB expansion was accepted and a 1 GiB plus one byte expansion was rejected. Four isolated private-tmpfs ENOSPC cases passed for archive extraction, library staging, cache publication and registry persistence. The registry-persistence failure was repaired and verified idempotently; no host filesystem was filled.

Two deterministic library publication interruptions passed: interruption after package publication was repaired without data loss, and interruption before registry persistence was repaired idempotently. Archive-extraction interruption and archive-specific publication failure remain open and are not inferred from these library cases.

Source identity semantics remain qualified: the local source-replacement fixture intentionally has no pre-authenticated expected package-content digest, so its registry/integrity result proves containment and consistency with the observed source, not authenticity against an external reviewed digest. Remote archive digests remain verified before extraction where that workflow is exercised.

Current verification: `phase4b-regression-final.txt`, SHA-256 `b66c04d19f12dca91a83a7b08ca0e01a7031f9dc1e26c5bae0dac3f50a8b5813`, **218 passed, 0 failed, 0 ignored**. Format and Clippy pass; ordinary packaging passes and integration CLI/GUI are rejected by the packaging guard. The reproducible snapshot is `gate-c-phase4b-source-snapshot-20261204.tar`, SHA-256 `3d5c266219c16edcc597e1725eea6f88689150ed18a450905e654ab3e56132ff`; extracted-snapshot check passed with log SHA-256 `6d360b19c976db1eb044567ffeb6cd44284d58b48cf620ff396f1d5542c02d0b`.

Gate C remains **PARTIAL**. Remaining blockers include archive-extraction interruption, archive-specific publication failure, exhaustive all-path race injection, remote/download/GUI execution-boundary sentinels, actual-loader endpoint/IPC/FD probes, decoder timeout/resource-failure acceptance, two-GUI cancellation and complete performance/resource measurements. The VM was not deployed in Phase 4B; no current guest result is claimed.
