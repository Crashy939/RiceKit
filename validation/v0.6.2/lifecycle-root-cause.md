LIFECYCLE ROOT CAUSE ANALYSIS

Obsolete component shutdown failure (LIFE-004): the component reconciliation
planner compared component SLOT keys from persisted state (for example "bar")
with component NAMES from the target manifest (for example "waybar"). The
intersection and difference were therefore computed on mismatched identifiers,
so no STOP operation was ever generated; warnings reported "no adapter for
bar" instead. Fixed by converting persisted slot -> name state into a
name-keyed map via apply::previous_component_names before reconciliation.

Stale PID record failure: process::stop_managed treated a failed identity
check or an unsignalled process as success and deleted the ownership record
unconditionally. Fixed with ManagedIdentity (PID, component, start ticks,
executable, boot ID, user, session), atomic persistence, verification of every
attribute against /proc, verified termination with a bounded timeout, zombie
awareness, and conservative preservation of unresolved records.

Startup failure detection (FAIL-007): a process surviving only a few
milliseconds after spawn was treated as activated. Fixed with a bounded
observation window and a post-activation liveness check before transaction
commit. A fake Waybar that exits immediately now produces STARTUP_FAILED and
an automatic rollback; the previous rice and files are restored.

Component restoration (LIFE-005): rollback used the same slot/name mismatch
when reconciling components, so previously managed components were not
restarted. Fixed by applying the same name-keyed conversion in rollback.
