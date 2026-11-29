# GUI security

The GUI cannot bypass engine restrictions. Build-time capabilities for
privileged installation and unattended rotation are reported by the engine;
settings cannot enable them.

- Apply requires explicit confirmation tied to the resolved package.
- Integrity and trust are checked before application.
- Long operations run in worker threads; cancellation respects transaction
  boundaries.
- Pending recovery is shown prominently and blocks modifying actions.
- Previews are treated as untrusted input: files above 16 MiB, SVG files and
  unsupported formats are rejected before any decoder runs (see
  `docs/preview-security.md`).
- Package names, authors, tags, licenses and descriptions pass through a
  plain-text sanitizer; labels never use `set_markup`.
- No telemetry, no automatic repository connection at startup, no password
  dialogs, no shell strings and no privileged GUI helpers.
- Concurrent CLI/GUI operations share the same engine locks.
- Capability checks use the engine's `cfg!` gates; editing config cannot enable
  privileged installation or unattended rotation.

Decoded-dimension, decoded-pixel, decoder-concurrency and thumbnail-cache
limits are not yet implemented. Public distribution of community packages
remains restricted until those checks pass.

A verified signature only proves catalog provenance, not that configuration
code is safe.
