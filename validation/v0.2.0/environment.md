ENVIRONMENT — RiceKit v0.2.0 validation
========================================

Distribution: Arch Linux
Kernel: 7.3.6-zen1-1-zen
Architecture: x86_64
CPU: AMD Ryzen 5 7520U with Radeon Graphics, 8 logical cores
RAM: 7.0 GiB
Filesystem: ext4 (no btrfs snapshots available)
Hyprland: 0.57.2 (Lua configuration, hyprland.lua)
Rust/Cargo: 1.100.0
RiceKit: 0.2.0

Isolation:
  - XDG_CONFIG_HOME, XDG_DATA_HOME, XDG_STATE_HOME and XDG_CACHE_HOME under
    validation/v0.2.0/sandbox and validation/v0.2.0/stress.
  - PATH restricted to an empty temporary bin directory.
  - Test hooks enabled only in debug builds via RICEKIT_TEST_HOOK and
    RICEKIT_TEST_HOOK_FILE.

Not available:
  - disposable graphical session, root, network namespace, tmpfs, cargo-audit.

Real user configuration: not modified.
