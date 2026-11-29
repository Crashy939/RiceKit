# Recovery

## Commands

```
ricectl status --verbose
ricectl transactions
ricectl transactions --id <id>
ricectl recover --dry-run
ricectl recover
ricectl rollback --dry-run
ricectl rollback <backup-id>
```

Transaction phases: PREPARING, BACKING_UP, BACKUP_COMPLETE, APPLYING_FILES,
ACTIVATING_COMPONENTS, VERIFYING, COMMITTING, COMMITTED, ROLLING_BACK,
ROLLED_BACK, RECOVERY_REQUIRED, ABORTED.

A pending transaction blocks write operations until `ricectl recover` runs.
Recovery uses the persisted transaction plan, previous state snapshot and
durable backup. It is idempotent. Backups from older releases without a
metadata sidecar can restore content but not original permissions; RiceKit
reports this limitation.

## Manual recovery

If automatic recovery fails, `ricectl` prints the exact backup path. Inspect:

```sh
cat "$XDG_DATA_HOME/ricekit/backups/<id>/metadata.toml"
cat "$XDG_DATA_HOME/ricekit/backups/<id>/file-metadata.toml"
```

Then run `ricectl rollback <backup-id>` and `ricectl recover`.

Ownership, ACLs, xattrs and special permission bits are not restored.
