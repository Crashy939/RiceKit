SECURITY AUDIT — v0.1.2
========================================

Executed (synthetic, isolated):
  - Path traversal and absolute target/source paths: rejected.
  - Symbolic links in rice sources: rejected.
  - Symbolic link target or ancestor in config tree: rejected.
  - Symbolic link substituted after validation but before write: rejected by
    re-check at write time.
  - Directory replaced by symbolic link after validation: rejected.
  - FIFO where a regular file was expected: rejected.
  - Read-only destination directory: controlled error, no write.
  - Manually modified managed files: apply and rollback blocked.
  - Concurrent writers across different state dirs with same config dir:
    blocked by config lock.
  - Progress batch interruptions: deterministic recovery.

Not executed / SKIPPED:
  - Root execution: no authorized privileged environment.
  - Network isolation: unshare -n denied; no network crates found statically.
  - Disk exhaustion / ENOSPC: no tmpfs or injection authorized.
  - cargo audit: tool not installed.

Policies:
  - ACL, xattr, UID/GID and setuid/setgid/sticky bits are recorded when
    possible but never applied.
  - No pre-existing file is deleted unless RiceKit recorded that it created
    it and a valid backup exists.
  - No shell interpretation of manifest data; external commands use explicit
    argument arrays.
  - Test hooks are compiled out of release builds and cannot be triggered by
    a rice manifest.

Known vulnerabilities: unknown (audit not executed).
