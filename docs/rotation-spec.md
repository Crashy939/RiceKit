# Rotation configuration specification

`rotation.toml` uses `schema_version = 1`.

```toml
[rotation]
enabled = false
collection = "daily-desktops"
selection = "shuffle"
exclude_current = true

[schedule]
type = "daily"
time = "08:00"
timezone = "local"
missed_execution = "skip"

[safety]
require_active_session = true
skip_locked_session = true
require_integrity = true
require_approval = true
require_dependencies = true
rollback_on_failure = true
pause_on_failure = true

[limits]
maximum_history_entries = 1000
maximum_consecutive_failures = 1
```

Strategies: `sequential`, `random`, `shuffle`. Schedule types: `daily`,
`weekly`, `light_dark`, `custom`, `on_login` (partial/unsupported without a
verified session-ready event). Missed execution: `skip` or `catch_up` (at most
one missed rotation).

Security-critical restrictions are engine constants. Configuration cannot
enable downloads, dependency installation or ignored integrity checks.

Collections store exact `id`, `version`, aggregate `content_hash`, provenance,
approval flag and approval timestamp. A newer remote version never replaces an
approved pinned version. Changing content invalidates approval.

Approvals require interactive confirmation and show identity, hash, source,
trust status, dependencies, components and validation limitations.
