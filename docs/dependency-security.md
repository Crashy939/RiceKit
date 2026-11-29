# Dependency security

Package names are validated before any privileged operation: ASCII
alphanumeric first character, then `+ _ - .`, maximum 80 characters, no
leading hyphen, paths, URLs, spaces, control characters, shell expressions or
extra arguments. `repository/package` identifiers are validated separately.

A signed catalog may only propose package names. It cannot control options,
paths, repositories or keys used by Pacman. Only configured official Arch
repositories with signature verification are accepted. Custom repositories or
disabled signatures block automated installation and produce manual
instructions.

Partial upgrades are forbidden. No `-Sy` or `-Syy` is combined with package
installation. RiceKit never deletes packages, modifies `pacman.conf`, adds
keys or removes `db.lck`.

Dependency transactions are persisted atomically. If RiceKit terminates
unexpectedly, `deps recover` reconciles its records with the real installed
state without repeating an installation.
