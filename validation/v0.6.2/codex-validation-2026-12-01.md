# RiceKit v0.6.2 — Codex validation run

Date: 2026-12-01

## Tested source

- Repository: `/home/Isaac/ricekit`
- Branch: `develop/v0.6.2`
- `HEAD`: `1de6e8a8210ed629e5b8a6109731fc1167a83b77`
- Working-tree state: dirty before this evidence file; pre-existing changes were preserved.
- Pre-existing working-tree diff SHA-256: `fedef6bfe70688671765e770b008adc6c456ee90561c799beb9f37c934d8efa5`
- No release tag was created.

## Executed checks

The following checks were run against the working tree, using temporary build directories outside the repository:

- `cargo test --workspace --locked`: PASS, 175 tests passed, 0 failed, 0 skipped.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: PASS.
- Ordinary release build: CLI artifact produced; the combined workspace build later stopped while compiling GTK4 after the temporary filesystem quota was exhausted.
- `packaging/verify-release-binary.sh`: PASS for the ordinary CLI and GUI release binaries available in `target/release`; no fault hooks detected.
- Focused `cargo build -p ricekit-gui --release --locked`, with `CARGO_BUILD_JOBS=1`: PASS.
- Focused GUI binary SHA-256: `67327b87e5ecda567f9f11d985c3eb35a9234e3a7b059c3f240a00ab0d4f8887`.
- `git diff --check`: PASS.

The initial build attempt failed only because the repository's existing `target/` is read-only. Re-running in a temporary target directory resolved that issue. The first combined release build then hit the temporary filesystem quota while compiling GTK4; the focused GUI build completed after cleaning only the temporary directory created by this run.

## GUI and desktop status

No new X11 GUI result is claimed. The host could not start a disposable Xvfb display: `Xvfb` failed to create its listening socket because `/tmp/.X11-unix` is not writable by the test process. The primary desktop display was not used.

The existing Wayland/Hyprland and AT-SPI evidence remains unchanged and is not re-counted as newly executed here. Gate A therefore remains `PARTIAL`; no new claim is made for the 28-interaction matrix, GUI/GUI or GUI/CLI concurrency, worker lifecycle, cancellation, stale-plan rejection, or exact plan/result dialogs.

Gate B remains `PASS` according to the prior evidence and the local regression checks above. Gate C, D, and E remain unchanged from `validation/v0.6.2/gate-results.json`. No installation, unattended rotation, primary-desktop modification, package installation, VM-disk mutation, or release tag operation was performed.

An isolated VM attempt was also made from `arch-gateb-final5.qcow2` in snapshot mode. It could not start in this host environment: QEMU could not bind a QMP socket under the permitted paths, the checkpoint was already write-locked by another process, and a temporary copy then failed because QEMU required a writable `/var/tmp`. No VM process or disk was altered by this run.

## Next step

Run the remaining Gate A AT-SPI/concurrency matrix in the disposable Arch/Hyprland VM after starting the VM from an authorized checkpoint, or provide a host test session where a disposable Xvfb/Wayland display can be created. Record each interaction and checkpoint individually before changing Gate A from `PARTIAL`.
