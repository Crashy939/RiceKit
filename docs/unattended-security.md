# Unattended rotation security

Ordinary builds cannot perform unattended rotation. The capability is a
compile-time feature, not a configuration flag: editing `rotation.toml` never
enables it.

Before execution RiceKit verifies:

- non-root user
- explicit enablement and no circuit-breaker pause
- active, unambiguous Hyprland session
- exact pinned id, version and content hash
- current approval record
- current trust policy and provenance
- installed required dependencies
- package integrity and manifest validation
- no pending core transactions

Rotation never installs packages, downloads files or invokes sudo. It never
applies an unapproved package. A failure pauses unattended rotation and
records a recovery requirement; a system restart does not clear that state.

A valid remote signature is not approval to execute configuration. Hyprland
Lua and other dotfiles may execute code. Approval is an explicit user decision
and is not a sandbox or security guarantee.
