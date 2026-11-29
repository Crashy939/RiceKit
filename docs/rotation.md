# Rice rotation

Rotation applies previously imported and explicitly approved rices according
to a collection and schedule. It reuses the transactional core; it is not a
second configuration engine.

## Quick start

```sh
ricectl collection create daily-desktops
ricectl collection add daily-desktops tokyo-night@1.0.0
ricectl collection add daily-desktops nord-frost@1.0.0
ricectl rotation approve tokyo-night@1.0.0
ricectl rotation approve nord-frost@1.0.0
ricectl rotation next --dry-run
ricectl rotation next
ricectl rotation status
```

Unattended scheduling requires a build with `unattended-rotation` and a
verified desktop environment. Ordinary builds report that the capability is
unavailable.

## Components

- `collection.rs`: named collections of pinned package identities
- `approval.rs`: explicit unattended-approval records
- `eligibility.rs`: current-state checks for every candidate
- `selection.rs`: sequential, random and shuffle strategies with persisted
  cursor/bag state
- `scheduler.rs`: schedule occurrence evaluation without a daemon
- `backends/systemd.rs`: user timer and oneshot service generation
- `executor.rs`: execution through the existing apply engine
- `history.rs`, `transaction.rs`, `recovery.rs`: auditability and consistency

## Safety

Rotation never downloads packages, installs dependencies or runs sudo. It
skips when the session is unavailable or ambiguous, when integrity fails, when
a package is unapproved, or when required dependencies are missing. A failed
application pauses unattended rotation until the user explicitly resumes it.
