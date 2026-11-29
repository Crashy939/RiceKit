# Remote security

## Transport

HTTPS is mandatory. TLS certificate validation is enabled and is never
disabled. Embedded credentials, unsupported schemes, fragments and redirects to
HTTP or another origin are rejected. Connection and read timeouts apply, with
at most three redirects. Downloads stream to disk with incremental hashing.

Localhost HTTP is allowed only in debug builds via `RICEKIT_TEST_ALLOW_HTTP=1`.

## Integrity

Catalog signatures cover exact bytes. Downloaded archive hashes are compared
to the signed catalog before extraction. Extracted manifests are validated and
their id and version must match the catalog entry. The remote module delegates
import to the library and never applies a rice.

## Archive validation

Every tar entry is checked before writing: relative safe paths, no links,
devices, FIFOs or special bits. Entry count, file size, uncompressed total and
depth are bounded. Archive ownership and attributes are not restored.

## Locking and concurrency

Lock order is library -> state -> config. Network operations do not hold
engine locks; locks are acquired only for publication, import and provenance.
Trust is revalidated before import.

## Limitations

This is not a complete TUF-like update system. There is no key rotation,
delegation or distributed revocation. Expiration relies on the local clock.
A valid signature and hash are integrity checks, not safety guarantees.
