# Release gates

This file records which verification gates have passed and which remain open.
It is authoritative for release-readiness claims.

| Gate | Status | Blocked by |
| --- | --- | --- |
| Engine regression suite (135 tests) | PASS | — |
| No warnings under `clippy -D warnings` | PASS | — |
| Formatting clean | PASS | — |
| `cargo check` / `cargo test` / `cargo build --release --locked` | PASS | — |
| CLI builds without GTK4 | PASS | — |
| Ordinary build rejects privileged installation | PASS | compile-time `real-install` gate |
| Ordinary build rejects unattended rotation | PASS | compile-time `unattended-rotation` gate |
| GPL-3.0-or-later license and notices | PASS | — |
| English-only project content | PASS | — |
| GUI presentation-model tests | PASS | 3 tests |
| GUI launch/navigation under Xvfb | PASS | implementation evidence only |
| Real Hyprland application (VAL-001) | SKIPPED | no disposable Arch/Hyprland desktop |
| Invalid configuration recovery (VAL-002) | SKIPPED | no disposable desktop |
| Managed component lifecycle (VAL-003) | SKIPPED | no disposable desktop |
| Real systemd timer execution (VAL-004) | SKIPPED | no disposable user session |
| Real Pacman installation (VAL-005) | SKIPPED | no authorization / no disposable VM |
| TLS, ENOSPC and TOCTOU checks (VAL-006) | SKIPPED | no controlled fault-injection resources |
| Automated dependency license scan (LIC-002) | SKIPPED | tooling unavailable; manual review only |
| cargo audit | SKIPPED | `cargo-audit` not installed |
| Full decoded-image sandbox limits | NOT IMPLEMENTED | Glycin / decoder integration pending |
| GUI memory under 80 MB PSS | FAIL (goal not met) | 159 MB measured under Xvfb software rendering |

## Decisions

- `real-install` and `unattended-rotation` remain disabled in ordinary builds.
  They are not enabled by passing a systemd unit check or by editing config.
- Public distribution of community packages remains experimental and blocked
  until remote transport, extraction, image decoding, trust and resource
  exhaustion checks pass.
- Real desktop use is **not** declared verified.
- Development of the next release may begin; public community distribution
  must not.

## v0.6.2 current Gate C authority (2026-12-05)

The older rows above are retained as historical gate context. For the current
v0.6.2 acceptance state, use
`validation/v0.6.2/gatec-acceptance-blockers-20261205.md` and
`validation/v0.6.2/gate-results.json`. Gate A is
`PASS_WITH_ACCEPTED_RESIDUAL_RISK`, Gate B is `PASS`, Gate C is `PARTIAL`, and
Gate D is `SKIPPED / NOT STARTED`. Archive interruption and archive-file
publication are current PASS results; the matrix lists the loader, deadline,
two-GUI cancellation, direct-loader sentinel, TOCTOU and performance
observations that remain open. The integration-only remote/GUI sentinel and
ordinary HTTPS fail-closed result are recorded separately and do not authorize
Gate D. No v0.6.2 release tag or public distribution is authorized.
