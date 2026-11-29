# Remote package format

Format: `tar.zst`, exactly one rice per archive.

Expected root entries:

```
rice.toml
README.md (optional)
preview.webp (optional)
dotfiles/
wallpapers/ (optional)
```

No extra container directory is allowed.

Forbidden: personal backups, RiceKit internal state, private keys, symlinks,
hard links, block/character devices, FIFOs, sockets, setuid/setgid/sticky bits.
Ownership and extended attributes from the archive are ignored.

Limits: manifest 1 MiB, compressed archive 512 MiB, uncompressed total 1 GiB,
files 20000, depth 32.

Extraction uses a controlled staging directory and validates every entry
before writing. Extracted files use mode 0600, directories 0755.

Tools: `ricectl pack <source> <destination>` and
`ricectl repo build <packages> <output>`. Signing is delegated to external
tools.
