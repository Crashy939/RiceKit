# Trust model

RiceKit never trusts a repository automatically. Adding a repository performs
no network request and grants no trust. A key obtained from the same server is
not trusted.

States: UNTRUSTED, TRUSTED_KEY, VERIFIED, INVALID_SIGNATURE, UNKNOWN_KEY,
EXPIRED, REVOKED.

Rules:

- `ricectl trust add` shows the fingerprint and asks for confirmation.
- Keys are scoped to one repository.
- `repo sync` verifies the signature before accepting a catalog.
- An invalid catalog never replaces the last verified one.
- Lower sequences and same-sequence content changes are rejected.
- Revocation prevents future verification; previously imported packages keep
  their historical provenance but are not presented as currently authorized.

A valid signature proves only who published the catalog. It does not mean the
rice is safe or free of executable configuration.
