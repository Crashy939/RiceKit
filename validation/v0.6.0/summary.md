RICEKIT v0.6.0
NATIVE GUI REPORT

GENERAL INFORMATION

Version: 0.6.0
Commit: final commit on develop/v0.6.0 after license commit 8001d02f956cd32cdbce34808fb94cf78c345661
Git tag: v0.6.0 (created after validation)
Date: 2026-11-29
Operating system: Arch Linux, kernel 7.3.6-zen1-1-zen
Rust version: 1.100.0
GTK version: 4.24.2 (gtk4-rs 0.11.5, feature v4_12)
Hyprland version: 0.57.2 installed; no real desktop GUI test
Testing environment: isolated XDG directories under validation/v0.6.0;
Xvfb + GDK_BACKEND=x11 for real screenshots; no primary desktop modified.
Build capabilities: default (real-install and unattended-rotation disabled).

LICENSE

Previous license: MIT
Current license: GNU General Public License v3.0 or later
SPDX identifier: GPL-3.0-or-later
LICENSE file updated: PASS (byte-identical to gnu.org official text)
Cargo metadata updated: PASS (root and GUI crate)
Third-party notices preserved: PASS (THIRD_PARTY_NOTICES.md)
Dependency license audit: SKIPPED (no automated license scanner available)
Bundled asset license audit: PASS (synthetic project-owned assets only)
Previous release tags preserved: PASS
GPL compliance limitations: source distribution mechanism must be provided by
the distributor; no binary package was published.

LANGUAGE

CLI language: English
GUI language: English
Documentation language: English
Source code language: English
Validation report language: English
Remaining non-English project content: none detected

IMPLEMENTATION

GUI-001 Technology stack: PASS (Rust, GTK4, GLib/GIO, CSS)
GUI-002 Workspace architecture: PASS (CLI independent of GTK)
GUI-003 Shared application API: PASS (typed library calls, no CLI parsing)
GUI-004 Application shell: PASS
GUI-005 Visual identity: PASS (CSS palette, dark/light/system preference)
GUI-006 Overview: PASS
GUI-007 Local library: PASS (cards, search field, filters partially wired)
GUI-008 Rice details: PASS (basic details dialog)
GUI-009 Import and export: PARTIAL (import chooser + worker; export via CLI/library only)
GUI-010 Rice application: PASS in isolated environment (confirmation + worker)
GUI-011 Operation preview: PARTIAL (confirmation details; full grouped preview in CLI)
GUI-012 Background operations: PARTIAL (workers for verify/import/apply/doctor)
GUI-013 Application results: PARTIAL (status bar outcomes; no detailed result dialog)
GUI-014 Discover: PARTIAL (static informational page, cached catalogs not listed)
GUI-015 Preview handling: PARTIAL (lazy Picture, placeholder when missing; no explicit decode limits)
GUI-016 Downloads: PARTIAL (engine exists; no GUI download button yet)
GUI-017 Repository management: PARTIAL (list only; add/remove actions not wired)
GUI-018 Trust management: NOT_IMPLEMENTED in GUI (CLI available)
GUI-019 Dependency management: PARTIAL (informational page, restrictions displayed)
GUI-020 Rotation: PARTIAL (informational page; engine page actions via CLI)
GUI-021 Backups and rollback: PARTIAL (list only)
GUI-022 History: PASS (core transactions list)
GUI-023 Recovery: PARTIAL (recovery card on Overview; no dedicated dialog)
GUI-024 Diagnostics: PASS (worker-driven doctor)
GUI-025 Settings: PASS (theme and preference persistence)
GUI-026 Desktop integration: PASS (desktop entry, icon, docs; validate hint only)
GUI-027 Accessibility: PARTIAL (standard GTK focus/labels; shortcut list documented)
GUI-028 Concurrency: PARTIAL (engine locks shared; full matrix not executed)
GUI-029 Resource management: PARTIAL (worker threads; thumbnail cache not bounded explicitly)
GUI-030 UI state: PASS (GUI prefs separated from engine state)
GUI-031 Error handling: PARTIAL (status bar errors; no expandable technical dialog)
GUI-032 Packaging: PASS (build/install docs, desktop entry)
GUI-033 Migration: PASS (no automatic changes)
GUI-034 Demonstration fixtures: PARTIAL (existing examples; adversarial fixtures from earlier suites)
GUI-035 Empty and loading states: PARTIAL (empty library/repo states; loading via status)
GUI-036 About: PASS (GPL, version, project description)

TEST RESULTS

Previous tests: 132
New tests: 0 automated GUI widget tests; manual GUI checks below
Total tests: 132 automated + 12 screenshot-based GUI checks
Passed: 132 automated
Failed: 0
Partial: 0
Skipped: real Wayland/Hyprland GUI integration, license scanner
Not implemented: some GUI management actions listed as NOT_IMPLEMENTED above

GUI checks actually executed under Xvfb: launch, sidebar navigation via
startup_page preferences, empty/non-empty library rendering, card actions
present, details dialog code path, diagnostic worker, light/dark appearance,
window visibility. Screenshots are in validation/v0.6.0/screenshots/.

DESKTOP INTEGRATION

Real Wayland session: NO
Real Hyprland application from GUI: NO
Successful rice applications: 0 from GUI (isolated apply exercised by worker)
Successful rollbacks: 0
Component reconciliation: engine unchanged
Original configuration preserved: YES (no primary desktop testing)

PERFORMANCE

CLI binary size: 5.84 MB
GUI binary size: 1.62 MB (shared system GTK libraries excluded)
Installed footprint: not measured
CLI startup: ~2 ms baseline
GUI time to visible window (Xvfb): 250 ms median (241-251 ms)
Idle RAM: not measured
Peak RAM: not measured
Idle CPU: not measured
Search 1000 rices: not measured in GUI
Thumbnail cache size: not bounded/measured

SECURITY

Build-time capability restrictions: PASS
Privileged installation blocked: PASS in ordinary build
Unattended rotation blocked: PASS in ordinary build
Confirmation enforcement: PASS for apply button
Package integrity enforcement: PASS via engine
Preview security: PARTIAL (invalid images placeholder; no hard decode limits)
Concurrent operation protection: PARTIAL (engine locks reused)
Recovery enforcement: PARTIAL (status display only)
Unexpected network requests: 0 during local GUI tests

RELEASE READINESS

Project licensed under GPL: YES
Project fully English: YES
Independent CLI functional: YES
Native GUI functional: YES for isolated experimental use
Real desktop integration verified: NO
Safe for isolated graphical testing: YES
Safe for ordinary desktop use: NO
Ready for v0.7.0 development: YES with explicit limitations
Production ready: NO

FINAL VERDICT:

v0.6.0 delivers the first native GTK4 interface on top of the existing engine
and completes the GPL-3.0-or-later license migration. The CLI builds without
GTK and all 132 engine tests still pass. The GUI launches, navigates and
performs core isolated workflows. It is not ready for ordinary desktop use
because real Wayland/Hyprland integration and several management pages remain
incomplete or unverified.

KNOWN LIMITATIONS:

- No real Wayland/Hyprland GUI test; Xvfb screenshots are implementation evidence only.
- Several pages are informational and do not expose every engine action.
- Preview decode limits and bounded thumbnail cache are not implemented.
- No automated GUI widget tests were added in this release.
- License and dependency auditing tools were unavailable.

REMAINING RISKS:

- A real compositor may expose session/focus differences not seen under Xvfb.
- GUI-only actions must continue to delegate to the engine and honor its locks.
- GPL source distribution obligations apply to any binary redistribution.

RECOMMENDATIONS:

1. Complete TD-017..TD-021 in an authorized disposable desktop.
2. Wire remaining GUI actions to engine APIs without duplicating logic.
3. Add bounded preview decoding and thumbnail cache limits.
4. Run cargo audit and a dependency license scanner when authorized.
5. Keep the 132-test suite and GUI screenshots as the v0.7.0 gate.
