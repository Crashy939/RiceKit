# Gate C Phase 5N — Diagnostic loader equivalence

Date: 2026-12-06

Decision: **PARTIAL**. The private loader is protocol-compatible and is selected
only through the integration-only `GLYCIN_DATA_DIR` configuration. The captured
launches share the production RiceKit/Glycin/Bubblewrap boundary, but the
diagnostic executable and its private executable bind are additional behavior.
That is not sufficient to claim equivalence with the ordinary
`glycin-image-rs` loader.

## Identified artifacts

- Ordinary release preview: `05a2327a09e0241c6a7a1ae1f7c08ca5f0f2bce39a1712e4b8b5f04bdf075cee`.
- Integration release preview: `f8056864e08295956f2ec7209f1e7ccfbf1f34afbba23c6596e38895996bd470`.
- Diagnostic loader deployed in the snapshot guest: `a0f0e3ee7c47f5bbf01cf078f749424532c1f8efb8c2abaa37ffb8899a3b1393`.
- Diagnostic source archive: `evidence/phase5l-20261206/gatec-phase5l-diagnostic-loader-src.tar`, SHA-256 `131d95d95918e1569818b25b1533bb260d63d63330eab83280ccda2df4c060dc`.
- PNG configuration SHA-256: `5bd2a3f2b1821514eb99e9572cd7cc0264c80657a4ae5f3037786c10dcb6beb0`.
- WebP configuration SHA-256: `5a86546554cb0557db0370463628e0439c75326f7b9b02921c8e35e3144607be`.
- System loader retained for ordinary control: `/usr/lib/glycin-loaders/2+/glycin-image-rs`, SHA-256 `bf04e0cc4cd450778f11ed5e270fdc7008826e0a369406112cc1bf1950bd127f`.

## Compared boundary

The Phase 5L trace and Phase 5N process inventory show the same effective
boundary controls: `bwrap --unshare-all --die-with-parent --chdir /`, read-only
`/usr`, `/dev`, private `/tmp-home` and `/tmp-run`, cleared environment, the
same seccomp handoff and the Glycin D-Bus descriptor protocol. The diagnostic
loader reported `AS=268435456/268435456`, `CPU=6/6`,
`FSIZE=167772160/167772160` and `NOFILE=64/64`.

The diagnostic launch adds a read-only bind for
`ricekit-glycin-diagnostic` and selects a private loader data root. Its marker
parser, probes, synchronization delay and output are not present in the
ordinary loader. Therefore the following dimensions remain unproven as
equivalent: exact executable behavior, private bind effects, loader-specific
filesystem accesses, and cancellation timing inside the diagnostic code.

Evidence: `gatec-phase5l-diagnostic-validation-20261206.json`,
`evidence/phase5n-20261206/phase5n-two-gui-r5/processes-before-cancel.txt`,
and `evidence/phase5l-20261206/phase5l-deadline/`.

No production source correction was demonstrated or applied. The ordinary
release binary contains no diagnostic loader selector.
