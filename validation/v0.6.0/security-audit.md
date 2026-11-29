SECURITY AUDIT — v0.6.0
Ordinary builds reject privileged installation and unattended rotation. GUI
actions delegate to the engine and require confirmation for apply. No sudo,
no telemetry, no automatic repository connection, no private data upload and
no unexpected network requests were observed in isolated tests. Preview input
limits and bounded thumbnail cache remain open.
