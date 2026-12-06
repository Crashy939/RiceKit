# Phase 5F transient regression-run failure

Date: 2026-12-05

The first full workspace rerun after adding the descriptor-pinning regression
did not qualify as a regression result. The two remote archive boundary tests
failed with `Disk quota exceeded` while the isolated source-snapshot check's
temporary Cargo target and the workspace target were both present:

- `remote_security::accepts_exact_production_decompressed_boundary` failed
  while creating its 1 GiB fixture.
- `remote_security::rejects_one_byte_over_production_decompressed_boundary`
  consequently did not reach its expected validation error.

The source-snapshot check directory was a temporary directory created for this
run; only those two run-owned temporary directories were removed. The focused
`remote_security` rerun then passed all 13 tests, and the subsequent complete
workspace rerun passed 226 tests with 0 failures and 0 ignored. No production
code was changed in response to the quota failure.

