# RiceKit v0.6.2 — Gate C Content Security Plan

Status: Phase 2 implementation started; Gate C remains PARTIAL and is not promoted.

## Scope

Preserve fail-closed behavior for untrusted previews and validate bounded resource use without enabling real installation, unattended rotation, or privileged package operations.

## Implementation work

1. Audit preview decoding boundaries and enforce pre-decode size, format, dimension, nesting and decoded-memory limits.
2. Return safe placeholders for rejected or unavailable previews; never render untrusted content as trusted metadata.
3. Bound preview caches and catalog/package caches by count, bytes and lifetime, with deterministic eviction.
4. Add filesystem race coverage for preview and cache paths, including replacement, symlink and permission changes.
5. Add isolated ENOSPC and short-write fixtures behind integration-test features only. Ordinary release binaries must not activate them.

The first implementation slice is complete: shared fail-closed preview policy, checked image-budget arithmetic, private content-derived thumbnail identities, atomic bounded thumbnail publication, no-follow package copying, and hardened tar.zst staging. Phase 2 adds the separate Glycin/Bubblewrap helper, bounded process protocol, cancellation/process-group termination, resource limits and lazy GTK texture handoff. Host smoke evidence is recorded, but VM isolation and GUI acceptance remain open.

## Validation

- Unit and integration tests for malformed, oversized, truncated and adversarial content.
- Race tests proving no path escape, unauthorized write or stale-cache trust.
- Bounded-resource tests proving deterministic rejection and recovery.
- Isolated ENOSPC tests proving safe failure and cleanup.
- Ordinary/integration packaging separation and TLS verification unchanged.
- Re-run the full workspace suite and record exact source and executable identities.

Gate C will be promoted only from actual execution evidence. The current evidence is partial and does not claim Gate C acceptance.
