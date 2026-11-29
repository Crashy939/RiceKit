# RiceKit

RiceKit is a lightweight, CLI-first manager for Linux desktop customizations
("rices"). It uses declarative TOML manifests, XDG directories and reversible
transactions. The initial platform is Arch Linux with Hyprland.

## Features

- Local library with versioned, immutable packages and SHA-256 integrity.
- Signed remote repositories with explicit trust and safe tar.zst downloads.
- Transactional apply, backup, rollback and crash recovery.
- Dependency inspection, planning and optional Pacman installation.
- Scheduled rice rotation using user systemd timers (build-time gated).
- JSON output for all query commands.
- No permanent daemon and no administrative privileges for normal operation.

A native GTK4 graphical application (`ricekit`) is also provided. It shares the
same typed engine API as `ricectl`; the CLI builds without GTK4. See
`docs/gui-user-guide.md` for the current graphical functionality and
`docs/release-gates.md` for verified and unverified capabilities.

See `CHANGELOG.md` for release history and `docs/` for specifications.

## Build and install

```sh
cargo build --release --locked
install -Dm755 target/release/ricectl ~/.local/bin/ricectl
```

Optional build-time capabilities (disabled by default):

```sh
cargo build --release --features real-install,unattended-rotation
```

These features are only for authorized integration testing after the required
real-world security checks pass.

## Quick start

```sh
ricectl --help
ricectl doctor
ricectl validate ./examples/tokyo-night
ricectl info ./examples/tokyo-night
ricectl apply ./examples/tokyo-night --dry-run
ricectl apply ./examples/tokyo-night
ricectl status
ricectl rollback
```

Library and remote repositories:

```sh
ricectl import ./examples/tokyo-night
ricectl list
ricectl search dark
ricectl favorite tokyo-night
ricectl verify --all
ricectl repo add demo https://example.org/index.toml
ricectl trust add demo ./test-key.pub
ricectl repo sync
ricectl download demo/tokyo-night@1.1.0
ricectl updates
```

Dependencies and rotation:

```sh
ricectl deps check tokyo-night
ricectl deps plan tokyo-night
ricectl deps install tokyo-night --dry-run
ricectl apply tokyo-night --install-deps --dry-run
ricectl collection create daily-desktops
ricectl collection add daily-desktops tokyo-night@1.0.0
ricectl rotation approve tokyo-night@1.0.0
ricectl rotation status
ricectl rotation next --dry-run
```

## Storage

```
~/.config/ricekit/
~/.local/share/ricekit/library/
~/.local/state/ricekit/
~/.cache/ricekit/
```

All paths honor XDG environment variables.

## Security notes

- RiceKit refuses to run as root.
- Privileged dependency installation is unavailable in ordinary builds.
- Unattended rotation is unavailable until real desktop verification passes.
- A valid manifest or signature is not a guarantee that dotfiles are safe.
- Use only trusted local rices on the primary desktop.

See `docs/technical-debt.md` for unresolved verifications.

## License

RiceKit is licensed under the GNU General Public License v3.0 or later
(`GPL-3.0-or-later`). See `LICENSE`, `docs/licensing.md` and
`THIRD_PARTY_NOTICES.md`.
