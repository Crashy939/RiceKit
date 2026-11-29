# RiceKit GUI user guide

Launch `ricekit` from an application launcher or a terminal.

## Navigation

The left sidebar contains Workspace, Library, Discover, Rotation, Dependencies,
Repositories, History, Backups, Diagnostics and Settings.

## Common workflows

### Import a rice

Library -> Import Rice -> select a local directory. The import runs in the
background; progress appears in the status bar. Import never applies a rice.

### Inspect a rice

Library card -> Details shows name, version, author, license, tags, component
count and whether an integrity manifest exists.

### Apply a rice

Library card -> Verify to check integrity, then Apply. A confirmation dialog
shows the exact package identity before any change. A backup is created by the
shared transactional engine.

### Diagnostics

Diagnostics -> Run Diagnostics reports the shared doctor result.

## Restrictions

- Privileged dependency installation is unavailable in ordinary builds; the
  GUI explains the restriction.
- Unattended rotation requires a verified desktop and a capability-enabled
  build; ordinary builds do not show it as available.
- A signature or manifest is not a guarantee that a rice is safe.

## Appearance and keyboard

Settings offers dark/light/system appearance and reduced-motion preference.
GTK standard shortcuts and focus handling apply.
