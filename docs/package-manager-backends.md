# Package manager backends

The `dependencies::backends::PackageManager` trait provides `name`,
`is_available`, `installed_packages`, `resolve`, `plan_install`, `verify` and
`install`. Future managers can be added without changing the CLI or engine.

## Pacman

- One `pacman -Q` call for the installed-package inventory.
- `pacman -Si` for availability, repository and sizes.
- Install: `/usr/bin/sudo /usr/bin/pacman -S --needed -- <packages>`.
- No `--noconfirm`, `-Sy`, shell or `-E`. Stdin is inherited so sudo and
  Pacman handle their own authentication and confirmation.
- Installation is blocked when `/var/lib/pacman/db.lck` exists.
- Only official repositories (core, extra, multilib, testing, community) and
  mandatory signatures are accepted.

## Test backend

A mock backend exists only in debug builds and only when
`RICEKIT_TEST_DEPS_BACKEND=mock` and `RICEKIT_TEST_DEPS_FIXTURE` are set. The
release binary contains no mock backend and no test environment switches.

No Apt, DNF, Zypper, Nix, Flatpak, AUR, Yay or Paru backend is implemented.
