# Gate C Phase 5N — Diagnostic loader packaging and traceability

Date: 2026-12-06

## Ordinary release binaries

- `target/release/ricectl`: `1aeadb0eb605838659b9ad02141681bd6954e940186ecaf564e184b7d7f27176`.
- `target/release/ricekit`: `aaeb66ddf1c00865a7cda37e8c468af00454d6c78c0a735d86de954cc51b0290`.
- `target/release/ricekit-preview`: `05a2327a09e0241c6a7a1ae1f7c08ca5f0f2bce39a1712e4b8b5f04bdf075cee`.

Ordinary packaging guards passed. The ordinary preview has no diagnostic
loader selector or integration fault behavior.

## Integration-only artifacts

- `target/phase5l-integration/release/ricectl`: `dab0e50127d947ca45af2f38065ff423975a67282cc324003cc59fee459fab63`.
- `target/phase5l-integration/release/ricekit`: `6013906d8be7a22c368263b74c6e69e269a8504bfc0152e2dd51a173c4d9b54d`.
- `target/phase5l-integration/release/ricekit-preview`: `f8056864e08295956f2ec7209f1e7ccfbf1f34afbba23c6596e38895996bd470`.
- Phase 5L driver: `eea20cd9ada9610c441a803f6e8fe9ec1cc141f0d40e0ddca0e301487a6642dd`.
- Guest diagnostic loader: `a0f0e3ee7c47f5bbf01cf078f749424532c1f8efb8c2abaa37ffb8899a3b1393`.

The packaging guard rejected integration CLI/GUI artifacts; the preview-only
diagnostic acceptance remains confined to the disposable validation VM.

## Reproducibility

- Source HEAD: `1de6e8a8210ed629e5b8a6109731fc1167a83b77`.
- Phase 5L source snapshot: `gate-c-phase5l-source-snapshot-20261206.tar`,
  SHA-256 `35b0b0ad2f643fe3872d6e5759e1c0e1ff1a6ac39cb3d053e460bc9b2be7360e`.
- Diagnostic source archive SHA-256:
  `131d95d95918e1569818b25b1533bb260d63d63330eab83280ccda2df4c060dc`.
- Workspace regression retained: `232 passed, 0 failed, 0 ignored`, serial
  default and all-features runs.
- Raw Phase 5N archive:
  `evidence/phase5n-two-gui-20261206.tar`, SHA-256
  `bb048970b06df2fe1b26556d2d329c93e62155c7df78305dff98b39b16256658`.

The overlay was snapshot-protected and its SHA-256 remained
`dd2e0341fc9bb0a17dfc5ea0915c0fc49d74dbe900b6c62c2ad696f42a28506d`; the VM
was shut down through its owned QMP connection. No release tag or public
distribution occurred.
