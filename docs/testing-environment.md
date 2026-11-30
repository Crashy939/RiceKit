# Testing environment

## Isolation policy

RiceKit tests must never modify the primary desktop, partitions, package
database or boot configuration. The primary desktop observed during v0.6.1
development is a running Hyprland session with Waybar, Rofi, Kitty and
Hyprpaper. It was **not** used for application, recovery, component-lifecycle
or systemd tests.

All GUI checks used separate `HOME`, `XDG_CONFIG_HOME`, `XDG_DATA_HOME`,
`XDG_STATE_HOME`, `XDG_CACHE_HOME` and `XDG_RUNTIME_DIR` directories under
`validation/v0.6.1/`, with an empty `PATH` directory where necessary to block
accidental privilege escalation tools.

## What was available

| Capability | Available | Used for real integration |
| --- | --- | --- |
| Xvfb | yes | screenshots, launch/navigation checks |
| xdotool | yes | scripted sidebar clicks, Ctrl+Q |
| GTK4 4.24.2 | yes | native GTK4 rendering under X11 backend |
| Hyprland binary | yes (primary session) | not used — primary desktop |
| KVM / virt-install | yes | no disposable Arch VM was prepared |
| systemd 262 | yes | user-manager tests not executed in disposable session |
| cargo-audit / cargo-deny / cargo-license | no | manual license review only |

## Disposable Arch/Hyprland environment — STATUS: NOT PREPARED

The preferred environment for VAL-001..VAL-005 is a disposable Arch Linux
virtual machine with a dedicated test user, Hyprland (Lua config), Waybar,
Rofi, Kitty, Hyprpaper, Cava, Pacman, systemd user services, controllable
network and a controlled storage-exhaustion mechanism.

No such environment existed at the start of v0.6.1 and none was provisioned
during this release. Although the host has KVM and `virt-install`, preparing
the environment requires downloading an Arch installation image and installing
the complete desktop stack inside a new VM. That was not completed, so the
real desktop checks are recorded as **SKIPPED**, not simulated. Xvfb/X11
checks are implementation evidence only and are never reported as Wayland
integration results.

## Reproduction

The scripted Xvfb checks are reproducible:

```sh
python3 validation/v0.6.1/run_gui_tests.py
python3 validation/v0.6.1/measure_memory.py
python3 validation/v0.6.1/measure_performance.py
```

Each script recreates its own isolated environment under
`validation/v0.6.1/`. No host configuration is touched.

## Dedicated integration-test build

Fault-injection instrumentation is compiled only with the Cargo feature
`integration-test`. Ordinary release builds contain no hook code, and neither
rice manifests nor user configuration can activate a fault.

```sh
CARGO_TARGET_DIR=target/integration-test cargo build --workspace --release \
  --locked --features integration-test
```

The integration binaries are written to `target/integration-test/release/` and
must never be distributed as ordinary release binaries. A fault is requested
by the harness through `RICEKIT_TEST_FAULT`, `RICEKIT_TEST_FAULT_FILE` and
`RICEKIT_TEST_FAULT_MODE`; the marker file proves the fault point was reached.
Faults are one-shot so recovery is never faulted unintentionally.

## Recovery procedure

For a future disposable environment: snapshot the VM before each apply,
record original file hashes and permissions, and restore the snapshot after
the test sequence. For the current release, recovery consists of deleting the
generated `validation/v0.6.1/*-env/` directories; no user data is referenced.
