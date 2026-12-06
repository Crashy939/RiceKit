ENVIRONMENT — RiceKit v0.1.2 validation
========================================

Distribution: Arch Linux
Kernel: 7.3.6-zen1-1-zen
Architecture: x86_64
CPU: AMD Ryzen 5 7520U with Radeon Graphics, 8 logical cores
RAM: 7.0 GiB
Root filesystem: ext4 on /dev/nvme0n1p2 (no btrfs)
Hyprland: 0.57.2
Hyprland config format: hyprland.lua (Lua)
Rust: rustc 1.100.0
Cargo: cargo 1.100.0
RiceKit: 0.1.2

Isolation method:
  - Separate XDG_CONFIG_HOME, XDG_DATA_HOME, XDG_STATE_HOME and
    XDG_CACHE_HOME per scenario under validation/v0.1.2/sandboxes and
    /tmp/opencode/ricekit-*.
  - PATH restricted to an empty temporary bin directory so no real package
    manager or desktop component is invoked by the CLI tests.
  - Test hooks enabled only in debug builds through RICEKIT_TEST_HOOK and
    RICEKIT_TEST_HOOK_FILE environment variables.

Not available:
  - Virtual machine or disposable graphical session.
  - btrfs, Timeshift or Snapper.
  - Passwordless sudo.
  - Network namespace creation (unshare -n denied).
  - cargo-audit.

Real user configuration: not modified. A user-level rsync snapshot was
created at /tmp/opencode/ricekit-snapshot-20261128-023652 during the previous
phase and verified unchanged after the v0.1.2 tests.
