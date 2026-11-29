# Packaging and desktop integration

Two executables are produced:

- `ricectl` — CLI, buildable without GTK4 development packages.
- `ricekit` — native GTK4 graphical application.

## Build

```sh
cargo build --release --locked -p ricekit
cargo build --release --locked -p ricekit-gui
```

The CLI package depends only on the shared Rust engine. The GUI package
additionally needs GTK4 >= 4.12 development files (gtk4, gdk4, glib, gio,
pango, cairo and their Rust bindings).

## Install

```sh
install -Dm755 target/release/ricectl ~/.local/bin/ricectl
install -Dm755 target/release/ricekit ~/.local/bin/ricekit
install -Dm644 packaging/ricekit.desktop ~/.local/share/applications/ricekit.desktop
install -Dm644 assets/ricekit.svg ~/.local/share/icons/hicolor/scalable/apps/ricekit.svg
update-desktop-database ~/.local/share/applications || true
```

The application ID is `org.ricekit.RiceKit`. No domain ownership is claimed.

RiceKit is not added to desktop autostart and installs no background service.

## GPL source availability

Distributed binaries must be accompanied by the corresponding source and
build materials as required by GPL-3.0-or-later. See `docs/licensing.md`.
