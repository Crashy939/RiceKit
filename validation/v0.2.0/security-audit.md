SECURITY AUDIT — v0.2.0 library
========================================

Executed with synthetic files in isolated XDG directories:
  - Path traversal and absolute id/version rejected on package paths.
  - Symbolic links in imported packages rejected.
  - Hard links rejected (nlink > 1).
  - FIFO, socket and device files rejected as non-regular.
  - Manifest size limit 1 MiB, file count 20000, total 1 GiB, depth 32.
  - Re-check of paths and hashes before destructive writes.
  - Import of a package does not execute scripts, Lua or install dependencies.
  - 100 concurrent import cycles: no duplicate registrations.
  - SIGKILL during import recovered by `ricectl recover`.

Library lock order: library -> state -> config. Verified by unit tests with
different state/config combinations and by concurrent CLI imports.

Not executed:
  - root execution (no privileged environment).
  - network isolation (unshare -n denied).
  - ENOSPC injection.
  - cargo audit (tool not installed).

Known vulnerabilities: unknown.
