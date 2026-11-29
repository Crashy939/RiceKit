# GUI security

The GUI cannot bypass engine restrictions. Build-time capabilities for
privileged installation and unattended rotation are reported by the engine;
settings cannot enable them.

- Apply requires explicit confirmation tied to the resolved package.
- Integrity and trust are checked before application.
- Long operations run in worker threads; cancellation respects transaction
  boundaries.
- Pending recovery is shown prominently and blocks modifying actions.
- Previews are treated as untrusted input: invalid images use placeholders.
- Package descriptions are plain text, never interpreted markup.
- No telemetry, no automatic repository connection at startup, no password
  dialogs, no shell strings and no privileged GUI helpers.
- Concurrent CLI/GUI operations share the same engine locks.

A verified signature only proves catalog provenance, not that configuration
code is safe.
