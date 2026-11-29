# Local library specification

## Storage

```
$XDG_DATA_HOME/ricekit/library/rices/<id>/<version>/
    rice.toml
    ricekit-integrity.toml
    dotfiles/
    preview.webp (optional)
    wallpapers/ (optional)
$XDG_DATA_HOME/ricekit/library/staging/
$XDG_STATE_HOME/ricekit/library.toml
$XDG_CACHE_HOME/ricekit/
```

The original rice directory is never used as permanent storage. Packages are
copies, not symlinks.

## Registry

`library.toml` uses `schema_version = 1` and `[[rices]]` entries containing id,
name, version, author, description, license, import time, source type, relative
path, content hash, integrity status, favorite flag, tags, component count,
file count and size. Writes are atomic. The active rice is never duplicated
here; it comes from `state.toml`.

## Identifiers

Letters (lowercase ASCII), digits and hyphens; maximum 64 characters. No
slashes, spaces, control characters or path navigation. The visible name is
never used as a directory name.

## Versions

Semantic versions with an optional pre-release suffix. Bare ids resolve to the
newest stable version. Pre-releases are selected only when no stable version
exists. Comparison is numeric, never lexicographic.

## Integrity

Each package contains `ricekit-integrity.toml` with relative path, size and
SHA-256 per file plus a deterministic aggregate hash. Verification runs after
import, before apply and on request. A modified package is marked inconsistent
and cannot be applied. Integrity is not a safety guarantee.

## Import limits

Manifest 1 MiB, files 20000, total size 1 GiB, depth 32. Symlinks, hard links,
FIFOs, sockets and device files are rejected.

## Commands

`import`, `list`, `search`, `info`, `verify`, `remove`, `favorite`,
`unfavorite`, `export`, `random`, `library check`, `library repair`.
