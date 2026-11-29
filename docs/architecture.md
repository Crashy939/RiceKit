# Architecture

RiceKit keeps a strict separation between presentation and business logic.

```
CLI (src/main.rs, src/cli.rs)
GUI (crates/ricekit-gui)
    |
    +--> core/          transactional engine, planner, inventory, recovery
    +--> manifest/      schema, parser, validator
    +--> library/       local versioned package library
    +--> remote/        repositories, trust, sync, download, extraction
    +--> dependencies/  Pacman coordination and package policy
    +--> rotation/      collections, approval, selection, scheduling
    +--> system/        XDG paths, filesystem, processes, locks, metadata
    +--> adapters/      Hyprland, Waybar, Rofi, Kitty, Hyprpaper, Cava
```

`main.rs` only collects arguments and renders results. All operations live in
the library modules and can be reused by a future GUI.

## Transactional core

Operations are recorded before any destructive step. Phases are persisted with
atomic writes and fsync. Failures after a backup trigger compensating restore;
a second recovery run is idempotent.

Lock order is always library -> state -> config. Two flocks are held: one on
the state directory and one on the config directory, so processes with
different state directories cannot modify the same config tree concurrently.

## Library

Packages are stored under `$XDG_DATA_HOME/ricekit/library/rices/<id>/<version>`
with a SHA-256 integrity manifest. `library.toml` in the state directory is
the registry; the active rice is read from `state.toml` only.

## Remote layer

`remote/` verifies Ed25519 signatures over exact catalog bytes, enforces
sequence and expiration rules, streams downloads with incremental hashing,
extracts tar.zst archives entry by entry, and hands validated directories to
the local library. It never applies a rice.

## Dependency layer

`dependencies/` coordinates Pacman. Pacman remains the source of truth for
installed packages. The backend trait allows future managers; only Pacman is
implemented. Privileged installation requires the build-time `real-install`
capability and explicit user confirmation.

## Rotation layer

`rotation/` coordinates collections, approvals, eligibility, selection and
scheduling. It reuses the core apply engine and never implements a second
configuration engine. Unattended execution requires the build-time
`unattended-rotation` capability and a verified desktop environment.

## Extensibility

New applications: add an adapter module and register it. New package managers:
implement the backend trait. New compositors: extend system detection and
adapters. Manifest extensions use optional fields without breaking v0.1
manifests.
