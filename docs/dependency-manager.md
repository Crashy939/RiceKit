# Dependency manager

RiceKit coordinates Pacman; it does not replace it. Manifests declare package
names, never commands or package-manager options.

## Commands

```
ricectl deps check <rice> [--json]
ricectl deps info <rice>
ricectl deps list <rice>
ricectl deps plan <rice> [--include-optional] [--json]
ricectl deps install <rice> [--dry-run] [--include-optional]
ricectl deps unused [--json]
ricectl deps history [--verbose] [--id <id>]
ricectl deps recover [--dry-run]
ricectl apply <rice> --install-deps [--dry-run]
```

## Install flow

1. Resolve the rice and verify integrity.
2. Read and deduplicate declared dependencies.
3. Query installed packages once.
4. Resolve availability and repository origin.
5. Build a plan with sizes, warnings and authorization requirement.
6. Show the plan and ask for explicit confirmation.
7. Record a dependency transaction.
8. Elevate privileges only for the Pacman operation.
9. Verify the real package state after installation.
10. Update the informative package-usage inventory.

Statuses: INSTALLED, MISSING, AVAILABLE, UNAVAILABLE, VERSION_MISMATCH,
PROVIDED, AMBIGUOUS_PROVIDER, UNSUPPORTED_SOURCE, UNKNOWN.

Optional dependencies are not installed unless `--include-optional` is used.
Arch partial upgrades are forbidden: no `-Sy` or `-Syy` with package
installation. Storage: `$XDG_STATE_HOME/ricekit/dependencies.toml` and
`dependency-transactions/`.
