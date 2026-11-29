KNOWN LIMITATIONS — v0.6.1

REAL VALIDATION
- No disposable Arch/Hyprland environment was prepared, so VAL-001 through
  VAL-005 are SKIPPED. Xvfb/X11 checks are not Wayland integration tests.
- No real application of a rice was performed through the GUI on a compositor.
- No invalid compositor configuration was tested.
- No real systemd timer activation or unattended rotation was tested.
- No real Pacman installation, privilege escalation or root rejection test.

GUI COMPLETION
- Favorite, version selection, download cancellation, collection management,
  full grouped apply-plan dialog, contextual error dialog and several
  keyboard shortcuts are not implemented or not fully wired.
- Search/filtering exists but no widget-level automated test drives it.
- Some pages are informational rather than exposing every engine action.

SECURITY
- Decoded image dimensions, pixel count, allocation, decoder concurrency and
  timeouts are not enforced; there is no bounded thumbnail cache and no
  sandboxed decoder such as Glycin.
- TLS certificate checks, ENOSPC fault injection and extra TOCTOU hardening
  were not executed.
- No `cargo audit` or automated license scan was possible.

PERFORMANCE
- Idle PSS (~159 MB under Xvfb software rendering) exceeds the 80 MB goal.
- Search latency over 1000 rices was not measured.
- Installed footprint and real Wayland memory/CPU were not measured.

DOCUMENTATION
- All project-authored content remains English. Third-party rice metadata is
  not translated.
