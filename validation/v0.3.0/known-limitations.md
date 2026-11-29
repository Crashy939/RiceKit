KNOWN LIMITATIONS — v0.3.0
- HTTP tests are localhost-only and gated to debug builds via RICEKIT_TEST_ALLOW_HTTP.
- No public HTTPS/CA test executed; TLS validation is implemented but not proven against a real CA.
- Not a full TUF-like system: no key rotation, delegation, or distributed revocation.
- Expiration trusts the local system clock.
- ENOSPC injection and cargo audit not executed.
- Real Hyprland integration and inherited v0.1.2/v0.2.0 security tests remain SKIPPED.
- A valid signature and hash are integrity checks, not safety guarantees.
