# RiceKit GUI user guide

Launch `ricekit` from an application launcher or a terminal. The application
uses a left sidebar with the following pages: Overview, Library, Discover,
Rotation, Dependencies, Repositories, Trust, History, Backups, Diagnostics and
Settings. An About button is available on Overview.

## Library

- Search filters cards by id, name, author, tags and flags.
- "Favorites only" and "Compatible only" narrow the visible cards.
- "Sort by import date" toggles between name and date ordering.
- Each card shows the installed state badge, Verify, Details and Apply buttons.
- "Import Rice" opens a native folder chooser. Import runs in a worker thread
  and never applies a rice.

### Details

The Details dialog shows identity, version, author, license, tags, description,
component count, integrity state and available versions. Values originating in
a package are rendered as inert plain text. Actions: Verify Integrity, Apply,
Favorite and Export (native destination chooser).

## Discover

The Discover page lists entries from cached catalogs of configured, trusted
repositories. Each entry shows repository, trust and availability state.
"Refresh Catalogs" performs an explicit synchronization; no network request is
made at startup. "Download" asks for confirmation, then downloads, verifies
and imports the exact package in a worker. Downloading never applies a rice or
installs dependencies.

## Repositories and Trust

- Repositories: add by id and URL, enable/disable, and synchronize. Removing a
  repository does not delete already imported packages.
- Trust: import a local public key for a repository, inspect its fingerprint,
  and revoke it. Authorizing a key requires explicit confirmation. A verified
  signature identifies the publisher; it does not guarantee that a rice is
  safe to execute.

## Rotation

The Rotation page shows the current configuration and collections, lets you
approve an exact `id@version` package, and states that unattended rotation is
unavailable in ordinary builds. Timezone, DST, on-login and custom occurrence
support remain partial.

## Dependencies and Backups

- Dependencies: enter a package specification and run a check. Privileged
  installation is unavailable in ordinary builds; use the CLI plan for manual
  instructions.
- Backups: create a backup of the current managed configuration, or restore
  the previous configuration after confirmation. Backups are never deleted
  automatically.

## Recovery

When unfinished transactions exist, Overview shows a persistent warning with
"Inspect Transaction" and "Recover" actions. The engine enforces the recovery
restriction independently of the interface.

## Diagnostics and Settings

Diagnostics runs the shared doctor check in a worker. Settings offers dark or
light appearance and documents keyboard shortcuts.

## Keyboard

Ctrl+Q quits the application. Ctrl+F, Ctrl+O, Ctrl+R and Ctrl+, are documented
planned shortcuts; they are not yet bound in code. Standard GTK focus handling
applies throughout.

## Limitations

Several pages expose inspection rather than every engine action. Full
Wayland/Hyprland application verification has not been completed; see
`docs/release-gates.md`.
