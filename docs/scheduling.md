# Scheduling

Rotation uses user-level systemd timers; no permanent RiceKit daemon runs.

`rotation schedule --dry-run` generates and validates the units without
installing them. `rotation schedule` asks for confirmation and installs them
only in builds with the `unattended-rotation` capability.

Schedule occurrence evaluation is clock-injectable for tests. The current
implementation treats configured times as UTC when `timezone = "local"`; this
limitation is explicit. Daylight-saving and arbitrary timezone handling are
not implemented.

Missed executions default to `skip`: if the machine was off at the configured
time, no historical rotation is replayed. `catch_up` executes at most one
missed occurrence after an eligible session is available. The rotation state
persists the last occurrence to avoid duplicate executions after timer
restarts or clock changes.

`on_login` is not supported by the timer backend without a verified
session-ready event. `custom` expressions are validated for unsafe characters
but cannot be fully evaluated by the built-in occurrence engine; use explicit
manual execution or a verified backend extension.
