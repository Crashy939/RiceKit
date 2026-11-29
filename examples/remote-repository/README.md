# RiceKit demo repository (TEST ONLY)

This directory is a fully local, synthetic remote repository for v0.3.0 tests.
The public key `test-key.pub` is a THROWAWAY key with no security value. The
private key is intentionally NOT stored in this repository.

Contents:
- `index.toml`: signed catalog (schema 1).
- `index.toml.sig`: Ed25519 signature over the exact bytes of `index.toml`.
- `test-key.pub`: 32-byte public key in hex.
- `packages/*.tar.zst`: three rices, one with two versions.

Serve locally (debug builds only allow localhost HTTP via
`RICEKIT_TEST_ALLOW_HTTP=1`; production requires HTTPS):

    cd examples/remote-repository
    python3 -m http.server 8765 --bind 127.0.0.1

Then:

    ricectl repo add demo http://127.0.0.1:8765/index.toml
    ricectl trust add demo test-key.pub
    ricectl repo sync demo
    ricectl search tokyo --remote
    ricectl download demo/tokyo-night@1.1.0

Fingerprint: `b6c4add16f4697b3c99a39a23c23e9b353f8b45ee74571218b3c67a68ba71a26`
