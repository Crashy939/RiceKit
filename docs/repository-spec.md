# Remote repository specification

## Catalog (index.toml)

```toml
schema_version = 1

[repository]
id = "demo"
name = "Demo Repository"
description = "Test repository"
sequence = 1
generated_at = "2026-11-29T00:00:00Z"
expires_at = "2099-01-01T00:00:00Z"

[[packages]]
id = "tokyo-night"
name = "Tokyo Night"
version = "1.1.0"
author = "Community"
description = "Dark desktop"
license = "MIT"
tags = ["dark"]
distributions = ["arch"]
compositors = ["hyprland"]
components = ["hyprland", "waybar"]
archive = "packages/tokyo-night-1.1.0.tar.zst"
archive_sha256 = "sha256:..."
archive_size = 4500000
```

`sequence` must never decrease. The same sequence with different content is
rejected. Expired catalogs block downloads; cached searches remain informative.

Relative paths resolve against the catalog URL and must stay on the same
origin. Catalog limit 16 MiB, packages 10000.

## Signature

`index.toml.sig` contains a 64-byte Ed25519 signature in hex. It covers the
exact bytes of `index.toml`, not a reconstructed TOML value. Public keys are
authorized per repository with `ricectl trust add`.

## Identity

`repository/package@version`. Two repositories may publish the same id and
version; RiceKit does not assume identical content. Local packages are
immutable; conflicting content is rejected.

## Storage

```
$XDG_CONFIG_HOME/ricekit/repositories.toml
$XDG_CONFIG_HOME/ricekit/trusted-keys/keys.toml
$XDG_STATE_HOME/ricekit/remote-state.toml
$XDG_STATE_HOME/ricekit/provenance.toml
$XDG_CACHE_HOME/ricekit/remote/catalogs/
$XDG_CACHE_HOME/ricekit/remote/downloads/
$XDG_CACHE_HOME/ricekit/remote/staging/
```
