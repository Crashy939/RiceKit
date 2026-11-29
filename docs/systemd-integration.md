# systemd user integration

RiceKit generates:

- `ricekit-rotation.service` (`Type=oneshot`, `ExecStart=<absolute path> rotation run --scheduled`)
- `ricekit-rotation.timer` (`OnCalendar=...`, `Persistent=false`, `AccuracySec=1min`)

Unit paths are escaped and validated; manifest content is never interpolated
into unit directives. Existing units not containing the RiceKit marker are
never overwritten.

Installation uses `systemctl --user daemon-reload` and
`systemctl --user enable --now ricekit-rotation.timer`. No sudo is used. User
lingering is not enabled. System-wide units are never installed.

`rotation disable` stops the timer and removes only RiceKit units. It does not
terminate an apply transaction already in progress.

Real timer activation and service execution tests are recorded as SKIPPED
until an authorized disposable environment is available.
