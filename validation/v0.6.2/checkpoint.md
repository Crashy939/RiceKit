RICEKIT v0.6.2

NATIVE GUI ACTIVATION CHECKPOINT

GENERAL

Tested source commit: f7b8749f4f6e01ebbfdfc1944b805475323232ad (exact commit
  that produced the successful GUI executable; baseline 7444e4c4be4aab2562932de90ed36d5daa49bfd1)
Evidence commit: f7b8749f4f6e01ebbfdfc1944b805475323232ad
CLI executable hash: 5e8909e23f94b4638a9efd955839ba0b049044d86fe3bbc45fa433f87c19593c
GUI executable hash: 01e177e25e87eaec0d9866cb5e1d0bd98b89941e9d75d968f6353448460d6438
Actual GTK backend: wayland (GDK_BACKEND=wayland, verified in the structured trace)
Hyprland version: 0.57.2
Active compositor instance: 11cbc6c577b84ffb1edf4df3fc5b6128c3ae6947_1796010481_722271056
Effective configuration path: /home/tester/.config/hypr/hyprland.lua

ROOT CAUSE

Apply confirmation failure: the AlertDialog-based confirmation was not presented
  reliably when the GUI carried an active compositor session. It was replaced
  by an in-window review page with ordinary GTK buttons.
Rollback confirmation failure: same presentation path; replaced by the same
  in-window review mechanism.
Main-thread blocking detected: plan generation and compositor queries occurred
  on the GTK main thread. They now run in worker threads with structured events.
Application instance conflict: GApplication was unique, so a new launcher could
  forward activation to an older process with a different environment.
  NON_UNIQUE is now set.
Worker communication failure: none observed; errors propagate through typed
  channel messages.
Dialog presentation failure: confirmed; no dialog-dependent consent remains.
Confirmed root cause: modal dialog presentation plus main-thread blocking and
  single-instance activation forwarding.
Implemented correction: structured event tracing, worker-based planning and
  execution, in-window review pages, explicit validated session context,
  accessible control names/identifiers and NON_UNIQUE application.

INTERACTION

AT-SPI available: YES
QEMU input available: events accepted by QMP but did not reach the GTK client
Selected interaction mechanism: AT-SPI accessible button actions (automated)
Actual graphical controls used: Apply, Cancel Application, Confirm Apply,
  Review Rollback, Confirm Rollback
Automated interaction: YES
Manual interaction: NO

APPLICATION

Review displayed: YES
Cancellation verified: YES — no desktop files were modified
GUI confirmation recorded: YES (USER_CONFIRMED, correlation
  apply-1796011949538-1883)
Transaction ID: 20261130-041235-1883-18ecb75bab94f9ca
Backup ID: 20261130-041235-1883-18ecb75bab79525d
Files modified: 1 (hypr/hyprland.lua)
Runtime activation verified: YES
Configuration errors: 0

EXPECTED RUNTIME

gaps_in: 8
gaps_out: 16
border_size: 2

ACTUAL RUNTIME

gaps_in: 8
gaps_out: 16
border_size: 2

ROLLBACK

Review displayed: YES
GUI confirmation recorded: YES (correlation rollback-1796012015836-1883)
Restoration transaction ID: 20261130-041339-1883-18ecb76a9f819d68
Original file hashes restored: YES
  (41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17)
Original permissions restored: YES (644 tester:tester)
Original runtime values restored: YES (5, 20, 1)
Unmanaged processes preserved: YES
Pending recovery: NO

REGRESSION

Previous automated tests: 139
New tests: 3 GUI worker/presentation tests (142 total)
Total passed: 142
Failed: 0
Skipped: 0 (automated unit/integration scope)

CHECKPOINT RESULT:

PASS

BLOCKERS:

None for this checkpoint. Unrelated reliability and security phases from the
previous release candidate remain open and are not claimed here.

NEXT REQUIRED ACTION:

Resume the existing three-rice desktop sequence and the remaining reliability
and security gates only after this checkpoint is recorded.
