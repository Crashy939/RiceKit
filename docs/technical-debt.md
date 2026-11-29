# Technical debt and unresolved verifications

This file records checks that could not be executed. They are not approved.

| ID | Item | Severity | Status | Environment | Resolution criterion | Target |
| --- | --- | --- | --- | --- | --- | --- |
| TD-001 | Real Hyprland rice application | HIGH | SKIPPED | disposable Hyprland VM | apply two distinct rices and verify compositor options | v0.6.0 |
| TD-002 | Invalid config recovery in compositor | HIGH | SKIPPED | disposable desktop | invalid config detected, rolled back, session alive | v0.6.0 |
| TD-003 | Real component lifecycle | MEDIUM | PARTIAL | disposable desktop | start/stop managed Waybar/Hyprpaper | v0.6.0 |
| TD-004 | Root execution test | MEDIUM | SKIPPED | authorized root VM | destructive commands rejected as root | v0.6.0 |
| TD-005 | Network isolation | LOW | SKIPPED | network namespace | local commands run with no network | v0.6.0 |
| TD-006 | ENOSPC recovery | HIGH | SKIPPED | tmpfs or fault injection | consistent state after write failure | v0.6.0 |
| TD-007 | cargo audit | MEDIUM | SKIPPED | cargo-audit installed | no findings or documented exceptions | v0.6.0 |
| TD-008 | Additional TOCTOU hardening | MEDIUM | PARTIAL | fault-injection harness | openat2/O_NOFOLLOW on all writes | v0.6.0 |
| TD-009 | Repository key rotation | MEDIUM | NOT IMPLEMENTED | design + test repo | rotation and revocation verified | v0.5.x+ |
| TD-010 | Real HTTPS with public CA | MEDIUM | SKIPPED | HTTPS test repo | sync with valid certificate | v0.6.0 |
| TD-011 | Real Pacman installation | HIGH | SKIPPED | disposable Arch VM | full check/plan/install/verify cycle | v0.6.0 |
| TD-012 | Real privilege separation | HIGH | SKIPPED | disposable root VM | root rejection and scoped elevation | v0.6.0 |
| TD-013 | Real systemd timer execution | HIGH | SKIPPED | disposable desktop | unit install/enable/activation | v0.6.0 |
| TD-014 | Real unattended rotation | CRITICAL | SKIPPED | disposable desktop | three scheduled applications verified | v0.6.0 |
| TD-015 | Virtual dependency providers | LOW | PARTIAL | pacman provides fixtures | explicit provider selection | v0.5.x+ |
| TD-016 | Advanced package requirements | LOW | NOT IMPLEMENTED | design | version constraints with Arch pkgver semantics | v0.5.x+ |

Development blockers differ from distribution blockers. Real desktop
verification is required to enable ordinary unattended rotation. Real
privileged installation verification is required to enable the `real-install`
build capability in distribution builds.

## GUI additions (v0.6.0)

| ID | Item | Severity | Status | Environment | Resolution | Target |
| --- | --- | --- | --- | --- | --- | --- |
| TD-017 | Real Wayland GUI interaction test | MEDIUM | PARTIAL | disposable Wayland desktop | launch/click/resize in real session | v0.7.0 |
| TD-018 | Real desktop rice application from GUI | CRITICAL | SKIPPED | disposable Hyprland desktop | apply/verify compositor options | v0.7.0 |
| TD-019 | GUI/CLI concurrency matrix | HIGH | PARTIAL | shared XDG sandbox | full matrix with real locks | v0.7.0 |
| TD-020 | GUI search over 1000 entries | LOW | PARTIAL | synthetic library | measured responsive search | v0.7.0 |
| TD-021 | License audit with tooling | MEDIUM | SKIPPED | license scanner installed | clean report or documented exceptions | v0.7.0 |
| TD-022 | Repository key rotation | MEDIUM | NOT IMPLEMENTED | design + test repo | rotation/revocation verified | v0.7.0+ |

The GTK interface does not resolve these engine limitations.

## v0.6.1 updates

| ID | Item | Severity | Status | Environment | Resolution | Target |
| --- | --- | --- | --- | --- | --- | --- |
| TD-023 | Disposable Arch/Hyprland VM | CRITICAL | SKIPPED | VM with snapshot | provisioned desktop and test user | v0.7.0 |
| TD-024 | GUI-driven real apply/rollback | CRITICAL | SKIPPED | disposable desktop | VAL-001 sequence with screenshots | v0.7.0 |
| TD-025 | Invalid config recovery in compositor | CRITICAL | SKIPPED | disposable desktop | VAL-002 sequence | v0.7.0 |
| TD-026 | Managed component lifecycle | HIGH | SKIPPED | disposable desktop | VAL-003 sequence | v0.7.0 |
| TD-027 | Real systemd timer execution | HIGH | SKIPPED | disposable user session | VAL-004 sequence | v0.7.0 |
| TD-028 | Real Pacman installation | HIGH | SKIPPED | authorized disposable Arch VM | VAL-005 sequence | v0.7.0 |
| TD-029 | TLS / ENOSPC / TOCTOU checks | HIGH | SKIPPED | fault-injection resources | VAL-006 checks | v0.7.0 |
| TD-030 | Automated license scan and cargo audit | MEDIUM | SKIPPED | tooling installed | clean reports or documented exceptions | v0.7.0 |
| TD-031 | Decoded image limits and bounded caches | HIGH | NOT IMPLEMENTED | sandboxed decoder (e.g. Glycin) | all limits in docs/preview-security.md | v0.7.0 |
| TD-032 | GUI widget interaction tests | MEDIUM | PARTIAL | isolated Xvfb | widget-level tests for GUI-TEST-003..021 | v0.7.0 |
| TD-033 | Keyboard shortcuts beyond Ctrl+Q | LOW | NOT_IMPLEMENTED | GTK accelerators | bind Ctrl+F/O/R/, and Escape | v0.7.0 |
| TD-034 | GUI memory goal (<80 MB PSS) | MEDIUM | FAIL | Xvfb software rendering | measure on real Wayland; reduce footprint | v0.7.0 |

The capability gates for privileged installation and unattended rotation are
unchanged and remain the release boundary for those features.
