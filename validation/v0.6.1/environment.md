ENVIRONMENT — v0.6.1

Operating system: Arch Linux, kernel 7.3.6-zen1-1-zen
Rust: 1.100.0
GTK: 4.24.2 (gtk4-rs 0.11.5, feature v4_12)
Hyprland: 0.57.2 installed and running as the primary session (NOT used for tests)
systemd: 262.2-1-Arch
Xvfb: available, used with `-screen 0 1280x900x24` and `GDK_BACKEND=x11`
xdotool: available, used for scripted sidebar clicks and Ctrl+Q
KVM / virt-install: available, but no disposable Arch/Hyprland VM was prepared

Build configuration: release, `--locked`, default features.
Build capabilities: `real-install` disabled, `unattended-rotation` disabled.

Isolation: each script recreates its own HOME and XDG directories under
`validation/v0.6.1/`. The host package database, primary desktop configuration
and boot configuration were not modified. No packages were installed or
removed on the host.

Source revision: recorded in `revision.txt` after the final commit.
