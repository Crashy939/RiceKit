KNOWN LIMITATIONS — v0.2.0
========================================

1. Inherited from v0.1.2 (see docs/technical-debt.md):
   - No real Hyprland rice application/rollback.
   - No invalid-config recovery in a real compositor.
   - No real component lifecycle test.
   - No root, network-isolation, ENOSPC or cargo-audit execution.
   - TOCTOU hardening beyond re-checks is incomplete.

2. New in v0.2.0:
   - `random --dry-run` verified; full random apply not run as an independent
     scenario.
   - Repair of non-empty abandoned staging is conservative: findings are
     reported but files are kept for manual review.
   - `verify --all` hashes each package twice (resolve plus verify); 1000
     rices take ~12.6 s.
   - Target ID resolution prefers an existing filesystem path. An ambiguous
     local directory shadows a library ID; this is deterministic and
     documented in docs/library-spec.md.
   - Favorites belong to the ID; favoriting `id@version` affects all versions.
   - Backups are self-contained, so they no longer block package removal.

3. Integrity verification is not a guarantee of safety or trustworthiness.
