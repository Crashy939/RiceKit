# Third-party notices

RiceKit is licensed under GPL-3.0-or-later. The following components are
third-party works and are not relicensed by this project:

## Rust dependencies

Direct dependencies used by the workspace include `clap`, `serde`, `toml`,
`thiserror`, `directories`, `tracing`, `tracing-subscriber`, `tempfile`,
`walkdir`, `fs2`, `sha2`, `serde_json`, `ureq`, `ed25519-dalek`, `tar`,
`zstd`, `semver`, `url` and, for the GUI, `gtk4`, `gdk4`, `glib`, `gio` and
`async-channel`. `tempfile` is a GUI dev-dependency used only by headless tests.

Each crate retains the license declared in its own manifest and source tree.
The authoritative list of resolved versions is in `Cargo.lock`. An automated
transitive dependency license report was **not** produced in v0.6.1 because no
license scanner was available; see `validation/v0.6.1/license-audit.md` for the
manual compatibility review and its limits.

## Bundled assets

- GTK interface icons: licensed originally for this project, GPL-3.0-or-later.
- Example rice previews and wallpapers in `examples/`: synthetic test assets
  created for RiceKit and licensed GPL-3.0-or-later.
- `examples/remote-repository/`: test-only key and packages created for
  RiceKit; no production keys or third-party artwork are included.

No external proprietary wallpapers, fonts or icons are bundled.

## Historical and community content

Git history and release tags before v0.6.0 are preserved. Rice packages in a
user's library keep their own manifest license. RiceKit does not claim
ownership of user-provided content or raw output from external applications.

If a third-party notice is missing, report it through the project issue
tracker so it can be added without altering the upstream license.
