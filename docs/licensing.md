# Licensing

## Current license

RiceKit v0.6.0 and later (including v0.6.1) are licensed under the GNU General Public License,
version 3 or (at your option) any later version.

- SPDX identifier: `GPL-3.0-or-later`
- Official text: <https://www.gnu.org/licenses/gpl-3.0.txt>
- The root `LICENSE` file contains the unmodified official GPLv3 text.

Versions up to v0.5.0 were distributed under MIT. Those release tags and their
permissions are unchanged. Transitioning a project to GPL does not revoke
rights already granted under earlier versions.

## Source distribution obligations

When distributing a compiled RiceKit binary, provide the corresponding source
code and complete build materials under the GPL, including:

- all Rust sources and Cargo manifests;
- Cargo.lock or equivalent dependency version information;
- assets, icons and desktop integration files;
- build instructions sufficient to reproduce the binary.

The source must be made available through a GPL-compliant mechanism for at
least the period required by the license. Do not add proprietary restrictions
that conflict with the GPL.

## Third-party code and assets

RiceKit does not claim ownership of third-party code, rice packages, artwork,
fonts, wallpapers or icons. Community rice packages keep their own declared
licenses. Importing a package does not relicense it.

Dependencies retain their own licenses. See `THIRD_PARTY_NOTICES.md` for
attribution and known license identifiers. License compatibility and
vulnerability auditing are separate processes; see
`validation/v0.6.0/license-audit.md` and `dependency-audit.md`.

## Contributions

Unless explicitly stated otherwise, contributions to RiceKit are licensed
under `GPL-3.0-or-later`. A contributor may choose a GPL-compatible license
for a specific third-party component when the component has its own upstream
license.
