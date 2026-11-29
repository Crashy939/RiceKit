SECURITY AUDIT — v0.6.1

CAPABILITY ENFORCEMENT
Ordinary build: PASS. `ricectl rotation doctor --json` reports
`unattended_capability: false` and `timer: unavailable-in-this-build`.
`ricectl deps install` on a package unavailable in allowed repositories is
rejected without invoking Pacman. The gates are compile-time `cfg!` checks in
`src/dependencies/backends/pacman.rs` and `src/rotation/executor.rs`; editing
`config.toml` cannot enable them. No GUI preference exposes a bypass.

CONFIRMATION ENFORCEMENT
Apply and rollback require an explicit AlertDialog confirmation. Recovery
offers explicit execution. Trust key authorization requires confirmation.

PREVIEW AND METADATA
Compressed size, extension and SVG checks run before decoding. Package text is
sanitized and rendered with `set_text`, never `set_markup`. Decoded image
limits, decoder concurrency and bounded thumbnail caches are NOT IMPLEMENTED.

ROOT AND PRIVILEGES
No root operation was attempted. No administrative password was requested.
No package was installed or removed on the host.

TELEMETRY AND NETWORK
No telemetry. No automatic repository connection at startup. The only network
activity was an explicit local HTTP server on 127.0.0.1 used to seed a catalog
in an isolated environment.

NETWORK ISOLATION / TLS / ENOSPC / TOCTOU
SKIPPED. No controlled network namespace, TLS fixture or fault-injection
resource was available. These remain release-gate blockers for community
distribution.

CONCURRENCY
The GUI uses the engine's locks and adds none of its own. The full GUI/CLI
concurrency matrix was not executed (SKIPPED).
