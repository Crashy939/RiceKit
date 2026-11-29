RICEKIT v0.6.1

GUI COMPLETION & DESKTOP VALIDATION REPORT

GENERAL INFORMATION

Version: 0.6.1
Commit: to be recorded in revision.txt after the final commit
Git tag: v0.6.1 (created after validation)
Date: 2026-11-29
Operating system: Arch Linux, kernel 7.3.6-zen1-1-zen
Rust version: 1.100.0
GTK version: 4.24.2 (gtk4-rs 0.11.5, feature v4_12)
Hyprland version: 0.57.2 installed; primary session, not used for tests
Systemd version: 262.2-1-Arch
Testing environment: isolated XDG directories under validation/v0.6.1;
Xvfb with GDK_BACKEND=x11 for scripted GUI checks and screenshots. No
disposable Arch/Hyprland desktop was prepared. Primary desktop untouched.
Build capabilities: default; real-install and unattended-rotation disabled.

PROJECT COMPLIANCE

GPL-3.0-or-later: PASS (official LICENSE unchanged from v0.6.0; both Cargo
packages and all source files carry the SPDX identifier)
English-language policy: PASS (all project-authored content, GUI strings,
docs, tests and this report are in English)
Dependency license audit: SKIPPED (no scanner installed; manual review only)
Bundled asset audit: PASS (project-owned SVG and desktop entry only)
Third-party notices: PASS (THIRD_PARTY_NOTICES.md updated)

GUI COMPLETION

GUI-FIX-001 Library filters: PARTIAL (search over id/name/author/tags, favorites,
compatibility and name/date sorting implemented on engine data; no widget-level
test; active rice badge shown; grid presentation only)
GUI-FIX-002 Rice details: PARTIAL (identity, version, author, license, description,
tags, component count, integrity, versions and plain-text metadata; Verify,
Apply, Favorite and Export buttons; Favorite does not persist)
GUI-FIX-003 Import and export: PARTIAL (native folder/destination dialogs and
workers; import verified in isolated env; conflict/size preview and GUI-driven
export not executed)
GUI-FIX-004 Application plan: PARTIAL (confirmation shows exact package/version
and backup warning; grouped FILES/COMPONENTS/DEPENDENCIES/SECURITY/CONFLICTS
view not implemented)
GUI-FIX-005 Application results: PARTIAL (status-bar outcome; no detailed result
dialog distinguishing file writes from compositor activation)
GUI-FIX-006 Background operations: PARTIAL (workers for verify, import, export,
apply, rollback, recovery, sync, download, dependency checks and diagnostics;
indeterminate stages rather than fabricated percentages; no cancellation at
transaction boundaries)
GUI-FIX-007 Discover: PASS for catalog browsing (screenshots/discover.png shows
actual cached entries from a configured repository); filtering by repository,
tag, installed state and expiration is not implemented
GUI-FIX-008 Downloads: PARTIAL (download worker resolves, verifies and imports;
GUI-driven download and cancellation not executed)
GUI-FIX-009 Repositories: PARTIAL (add, enable/disable and synchronize wired;
remove and details view not implemented in GUI)
GUI-FIX-010 Trust management: PARTIAL (authorized key list, fingerprint display,
local key import with confirmation and revocation wired; GUI-driven execution
not scripted)
GUI-FIX-011 Dependencies: PARTIAL (check worker wired; plan inspection, manual
command copy, history and recovery inspection remain CLI-only)
GUI-FIX-012 Rotation: PARTIAL (configuration, collections, approval and
capability status shown; collection create/rename/delete/reorder and manual
rotation not implemented)
GUI-FIX-013 Backups: PARTIAL (create and restore wired; file count and integrity
display present; preview rollback dialog not implemented)
GUI-FIX-014 Recovery: PARTIAL (persistent warning banner with Inspect and Recover;
engine enforcement unchanged; no interrupted transaction generated in tests)
GUI-FIX-015 Preview security: PARTIAL (16 MiB compressed limit, extension allowlist
and SVG rejection enforced before decoding; decoded-dimension, pixel, allocation,
concurrency, timeout and cache limits NOT IMPLEMENTED)
GUI-FIX-016 Metadata safety: PASS (plain_text sanitizer, set_text only, bounded
length; headless unit tests)
GUI-FIX-017 Resource management: PARTIAL (lazy previews, no network polling,
bounded worker concurrency per action; no thumbnail cache, no virtualized list)
GUI-FIX-018 Accessibility: PARTIAL (standard GTK focus and textual state; only
Ctrl+Q bound; no screen-reader test)
GUI-FIX-019 Error presentation: PARTIAL (status-bar errors; no contextual dialog
with cause, recovery status and expandable details)
GUI-FIX-020 Capability enforcement: PASS (same engine cfg! gates; verified false
in ordinary build; config cannot enable them)
GUI-FIX-021 Concurrency: SKIPPED (no real concurrent GUI/CLI matrix executed)
GUI-FIX-022 Automated GUI tests: PARTIAL (3 headless presentation-model tests plus
scripted Xvfb launch/navigation checks; no widget interaction tests)

REAL VALIDATION

VAL-001 Real Hyprland: SKIPPED — no disposable Arch/Hyprland environment was
prepared; primary desktop deliberately untouched
VAL-002 Invalid configuration recovery: SKIPPED — same reason
VAL-003 Component lifecycle: SKIPPED — same reason
VAL-004 Systemd: SKIPPED — no disposable user manager/graphical session;
ordinary build reports timer unavailable
VAL-005 Pacman and privileges: SKIPPED — no authorized disposable Arch VM; no
packages installed or removed on host; ordinary build rejects unavailable
packages without invoking Pacman
VAL-006 Remaining security checks: SKIPPED — no TLS/ENOSPC/TOCTOU fault
injection resources
LIC-002 License compliance: PARTIAL — manual review complete; automated scan
and cargo audit unavailable
PERF-001 Performance: PARTIAL — release binaries and Xvfb timing/memory measured;
real Wayland figures not measured
REG-001 Regression verification: PASS — 135 automated tests, clean fmt/clippy/
check/build; independent CLI confirmed

TEST RESULTS

Previous automated tests: 132
New engine tests: 0
New graphical tests: 3 headless presentation-model tests (plus 11 scripted
Xvfb launch/screenshot checks, which are not functional interaction tests)
Total automated tests: 135
Passed: 135
Failed: 0
Partial: 23 GUI-FIX items
Skipped: VAL-001..VAL-006, LIC-002 tooling, GUI-FIX-021, several accessibility
and concurrency checks
Not implemented: full grouped apply plan, detailed result dialog, favorite
persistence, version selector, download cancellation, collection management,
contextual error dialog, decoded-image limits and thumbnail caches

DESKTOP INTEGRATION

Real Wayland session: NO (Xvfb/X11 only)
GUI-driven successful applications: 0
GUI-driven successful rollbacks: 0
Configuration failures tested: 0
Successful automatic recoveries: 0
Managed processes started: 0
Managed processes stopped: 0
Unmanaged processes affected: 0 (no desktop operation attempted)
Original file hashes match: NOT MEASURED
Original permissions match: NOT MEASURED

SECURITY

Secure preview decoding: PARTIAL (size/format gate before decoding only)
Resource limits enforced: PARTIAL (compressed size and text length; no decoded
limits or caches)
Pending recovery enforcement: PARTIAL (banner and engine restriction; not
triggered in GUI tests)
Confirmation enforcement: PASS for apply, rollback, trust import and download
Root protection: PASS in ordinary build (no root operation attempted)
Privileged installation verification: SKIPPED (real-install feature remains disabled)
Unattended rotation verification: SKIPPED (capability remains disabled)
TLS verification: SKIPPED
ENOSPC recovery: SKIPPED
Network isolation: SKIPPED (only explicit 127.0.0.1 fixture used)
Cargo audit: SKIPPED (tool unavailable)
License audit: PARTIAL (manual; automated scan unavailable)
Remaining vulnerabilities: UNKNOWN (no scan performed)

PERFORMANCE

CLI binary size: 5.84 MB (target <8 MB: met)
GUI binary size: 4.19 MB (target <15 MB: met)
Installed footprint: not measured
GUI cold startup: 299 ms under Xvfb (target <500 ms: met in this environment)
GUI warm startup: 234 ms under Xvfb
Time to usable interface: not separately measured
Idle RSS: 332,772 KB (~325 MB, Xvfb software rendering)
Idle PSS: 159,201 KB (~155 MB; target <80 MB: NOT met)
Peak RAM: 332,772 KB (VmHWM)
Idle CPU: 0 ticks over 3 seconds (near zero)
Search 1000 rices: not measured
Thumbnail memory cache: not implemented
Thumbnail disk cache: not implemented
Memory growth after repeated navigation: +128 KB RSS over 100 sidebar switches
(bounded); measured with xdotool inside the Xvfb shell
CLI startup: 3.31 ms median over 40 invocations (target <10 ms: met)

RELEASE READINESS

Project fully English: YES
GPL compliance reviewed: PARTIAL (manual only)
Independent CLI functional: YES
Graphical workflows complete: NO
Automated GUI tests functional: PARTIAL (presentation-model layer only)
Real desktop integration verified: NO
Safe for trusted local desktop use: YES for isolated experimental use
Privileged installation approved: NO
Unattended rotation approved: NO
Ready for Community Registry development: YES with explicit limitations
Ready for public community distribution: NO
Production ready: NO

FINAL VERDICT:

v0.6.1 completes the first pass of graphical workflows on top of the shared
Rust engine and keeps the GPL-3.0-or-later license and English policy intact.
The CLI remains independent of GTK, all 135 automated tests pass, capability
gates are enforced by the engine, and populated GUI pages are evidenced by
real screenshots under Xvfb. However, no disposable Arch/Hyprland environment
was prepared, so all real desktop, systemd, Pacman, TLS and fault-injection
checks are recorded as SKIPPED rather than simulated. Decoded-image limits and
bounded thumbnail caches are not implemented. The release is a foundation for
v0.7.0, not a verified desktop product or a candidate for public community
distribution.

KNOWN LIMITATIONS:

- No real Wayland/Hyprland application, rollback, recovery or component tests.
- Several graphical controls are informational or not fully wired.
- Screenshots prove rendering, not that an underlying action works.
- Decoded image allocation, concurrency and cache limits are absent.
- No automated dependency license scan or cargo audit.
- Idle PSS exceeds the 80 MB goal under Xvfb software rendering.
- Only Ctrl+Q is bound among the documented shortcuts.

REMAINING RISKS:

- A real compositor may expose session, focus and lifecycle differences not
  visible under Xvfb.
- Untrusted preview images are only partially bounded; a compressed image with
  large decoded dimensions could still exhaust memory.
- GUI-only state must continue to delegate to the engine and honor its locks.
- GPL source-distribution obligations apply to any future binary release.

RECOMMENDATIONS:

1. Provision the disposable Arch/Hyprland VM from docs/testing-environment.md
   and execute VAL-001..VAL-005 before enabling any desktop capability.
2. Integrate a sandboxed decoder with explicit decoded dimension, pixel and
   allocation limits, plus bounded thumbnail caches.
3. Add widget-level GUI tests for GUI-TEST-003..021 and the full GUI/CLI
   concurrency matrix.
4. Install cargo-deny/cargo-audit and a license scanner, then rerun LIC-002.
5. Measure real Wayland memory/CPU and reduce the GUI footprint toward 80 MB PSS.
6. Keep the 135-test suite, capability gates and screenshots as the v0.7.0 gate.
