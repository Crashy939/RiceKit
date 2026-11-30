RICEKIT v0.6.2 — DESKTOP ACTIVATION CHECKPOINT

Source commit: 7444e4c4be4aab2562932de90ed36d5daa49bfd1
  (the commit that produced the release binaries tested in the VM)
Evidence commit: ee46f3c6373c10c140bca36745b5ca9661167ca9
VM executable hash: 5e8909e23f94b4638a9efd955839ba0b049044d86fe3bbc45fa433f87c19593c
  (ricectl), 400b51c9fdca6d08a5d13a236a06e9655d6fe52e4bf0aba8a8e34190e26a09e1
  (ricekit); both match the locally built release binaries
GTK backend: x11 under Xvfb inside the disposable VM for interactions;
  native Wayland rendering was separately verified on the same VM with grim
  using the previous binary
Hyprland version: 0.57.2
Active compositor instance: 11cbc6c577b84ffb1edf4df3fc5b6128c3ae6947_1796004782_2034224654
Effective configuration path: /home/tester/.config/hypr/hyprland.lua
Configuration format: Lua (hl.config)

COMPATIBILITY

Legacy package rejected: PASS — the engine returned "Incompatible Hyprland
  configuration. The active compositor uses Lua configuration, but this rice
  provides a legacy Hyprlang configuration. No desktop files were modified."
  The hyprland.lua hash was unchanged before and after the attempt.
Lua package accepted: PASS via CLI with runtime assertions; the engine applied
  rice-lua-a and verified gaps_in 8, gaps_out 16, border_size 2 through
  hyprctl -j getoption.
Unauthorized file modifications: 0 during the rejected legacy attempt.

APPLICATION

GUI action confirmed: BLOCKED — the Apply button click did not produce the
  confirmation dialog when the GUI was launched with HYPRLAND_INSTANCE_SIGNATURE
  set. Sidebar navigation clicks worked, so the failure is specific to the
  apply confirmation path under that environment. The earlier GUI apply that
  worked used a binary without the compatibility/runtime checks.
Transaction ID: 20261130-022125-1264-18ecb14aafaf750e (CLI apply used for
  engine-level runtime verification, not a GUI-driven application)
Backup ID: 20261130-022125-1264-18ecb14aafaf750e
Files applied: 1 (hypr/hyprland.lua)
Reload successful: PASS via the engine adapter during the CLI apply
Configuration errors: none reported by hyprctl configerrors

EXPECTED RUNTIME VALUES (from rice-lua-a fixture)

gaps_in: 8
gaps_out: 16
border_size: 2

ACTUAL RUNTIME VALUES (after the CLI apply, before rollback)

gaps_in: 8
gaps_out: 16
border_size: 2

ROLLBACK

GUI rollback confirmed: BLOCKED — the same dialog issue affects the Overview
  rollback button when the GUI has the active-session environment.
Original file hashes restored: PASS via CLI rollback (hyprland.lua sha256
  41c327b347ccc7d6db6103de5d17d8d195ffedb2cd7300456cd4bffced62aa17)
Original permissions restored: PASS (644 tester:tester)
Original runtime values restored: PASS via CLI rollback (5, 20, 1)
Unmanaged processes preserved: PASS (no desktop process was terminated)

REGRESSION TESTS

Previous tests: 135
New tests: 4 (3 compatibility/runtime regression tests plus 1 runtime JSON
  normalization test)
Passed: 139
Failed: 0

CHECKPOINT RESULT:

BLOCKED

BLOCKERS:

B1 — The GUI apply confirmation dialog does not appear when the GUI process
  carries the active Hyprland session environment needed for runtime
  verification. Without that environment the dialog appears, but the engine
  cannot verify compositor activation.
B2 — No native Wayland input mechanism is available in this VM: ydotool
  devices are visible to Hyprland but key and button events do not reach the
  GTK client. Therefore no GUI-driven application can be attributed to a
  native Wayland interaction.
B3 — The verified apply and rollback were performed by the CLI, not by GUI
  controls, so they cannot be counted as GUI-driven desktop operations.

NEXT REQUIRED ACTION:

Add deterministic, accessible widget identifiers or an AT-SPI/DBus-based
interaction path that works both with the active-session environment and on
native Wayland; then repeat Original -> Rice A -> rollback with hyprctl
runtime assertions before continuing with the three-rice sequence.
