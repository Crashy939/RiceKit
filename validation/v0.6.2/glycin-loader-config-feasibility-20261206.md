# RiceKit v0.6.2 — Trusted Glycin Loader Configuration Feasibility

Date: 2026-12-06

## Decision

**PARTIAL.** Glycin 2.2.6 can select a private external loader through its
configuration search path, and the selected loader is still launched through
the normal Glycin 2.2.6 Bubblewrap path. The current RiceKit C integration does
not expose a loader-configuration selector, a trusted loader barrier, or a
diagnostic event channel. Therefore a private diagnostic loader is technically
possible for a separately controlled integration process, but it cannot yet
provide qualifying production-path evidence without an explicitly authorized
diagnostic integration change.

No diagnostic loader was implemented or deployed. No package was installed,
no system loader was replaced, and no production source or binary was changed.

## Source and deployed-build basis

The source copies inspected for this feasibility decision are:

| Item | Identity |
|---|---|
| Glycin 2.2.6 source archive | `6a114aa1117ec2d7bd578c8cefd235d993304dedfd1a62575dc31be9a146b791` |
| glycin-core 4.0.5 crate | `fdade20eb67ac75b5c306a99c594155e1096ea7aa536741f64158afa1ffdeb36` |
| `glycin-core/src/config.rs` | `02161753524159f35790c6b8c77f073834a0ac5ba723cc7983ab751ea2c72d80` |
| `glycin-core/src/sandbox.rs` | `250152c162920947fd4462619ae115b04b83c4cd3727f8bbc03f97b44cb25cf4` |
| `libglycin/include/glycin.h` | `6aef5e96765a58b151ebc08c9fad35c84a2784c32fd6776ee974cf6930bd574d` |
| RiceKit `ricekit-preview.rs` | `19fccb9c87cfec4e8feda88b9cb439f90687b41ad048db8becd7d415ee4037e0` |

The previously captured deployed Arch build is the basis for runtime
verification: Glycin 2.2.6, Bubblewrap 0.13.1, loader
`/usr/lib/glycin-loaders/2+/glycin-image-rs` with SHA-256
`bf04e0cc4cd450778f11ed5e270fdc7008826e0a369406112cc1bf1950bd127f`, and
`/usr/bin/bwrap` with SHA-256
`33516b9cd1fa6432307ad71f23765fa30604b0a8d769dac0d2ba054e85aeec83`.
The Phase 5J trace opened the deployed system configuration in
`/usr/share/glycin-loaders/2+/conf.d` and observed the expected loader path and
Bubblewrap command. This batch did not restart the VM or install anything.

Upstream references: [glycin-core 4.0.5 documentation](https://docs.rs/crate/glycin-core/4.0.5), [the 4.0.5 `config.rs` source mirror](https://sources.debian.org/src/rust-glycin-core/4.0.5-1/src/config.rs), and [the Glycin 2.2.6 source archive](https://download.gnome.org/sources/glycin/2.2/glycin-2.2.6.tar.xz).

## Configuration discovery and precedence

The inspected `glycin-core 4.0.5` code loads external files below:

```text
<data-dir>/glycin-loaders/2+/conf.d/*.conf
```

The README describes the normal XDG locations. The implementation first
checks the Glycin-specific `GLYCIN_DATA_DIR` override. If it is absent, it
uses GLib's user data directory followed by GLib's system data directories.
The retained Arch trace shows the resulting search order beginning with:

```text
/home/tester/.local/share/glycin-loaders/2+/conf.d
/usr/local/share/glycin-loaders/2+/conf.d
/usr/share/glycin-loaders/2+/conf.d
```

Built-in entries, when the library is compiled with the corresponding builtin
features, are loaded before external entries. External entries are then read
in data-directory order; an already-defined MIME type is skipped, so an earlier
user entry wins over a later system entry. The order of multiple `.conf` files
inside one directory is filesystem enumeration order and is not a suitable
precedence mechanism. `GLYCIN_DATA_DIR` replaces the normal list rather than
adding a directory to it. The configuration is cached once per Glycin process.

Each loader group is a GLib KeyFile group such as
`[loader:image/png]`. `Exec` is canonicalized when the path exists and is
otherwise retained as supplied. It is passed to `Command::new`; no shell
expansion is involved. The parser does not perform ownership, mode or trusted
ancestor checks on the configured loader executable.

`ExposeBaseDir` controls whether an input file's parent is added to the
sandbox. `Fontconfig` controls additional font/config/cache mounts. RiceKit
passes image bytes with `gly_loader_new_for_bytes` and permits only PNG, JPEG
and WebP, so the normal RiceKit preview path does not need a source-directory
mount. A diagnostic config should set both options to `false`.

## Sandbox and protocol

For an external loader, Glycin constructs the Bubblewrap command itself. The
inspected 4.0.5 implementation uses `--unshare-all`, `--die-with-parent`,
`--chdir /`, a read-only `/usr`, a private `/dev`, temporary HOME and runtime
directories, `--clearenv`, a small allow-list of inherited variables, a
seccomp memfd and the loader executable. The inherited variables are exactly
`RUST_BACKTRACE`, `RUST_LOG` and `XDG_RUNTIME_DIR`; user `XDG_DATA_*` and
`GLYCIN_DATA_DIR` are not forwarded into the loader sandbox.

If `Exec` is outside `/usr`, Glycin adds a read-only bind for that executable.
This permits a private loader binary without replacing the installed system
loader, but it also means that the diagnostic binary must use libraries and
data available under the same mounts. A loader-specific parent directory is
not implicitly exposed. Fontconfig mounts and a writable Glycin cache are
added only when the config requests fontconfig.

The external protocol is peer-to-peer D-Bus over a Unix socket. Glycin passes
the shared descriptor as `--dbus-fd N`; the upstream loader entry point uses
`init_main_loader_editor!` to implement the compatible loader/editor protocol.
The loader returns image data through Glycin's protocol, including the sealed
memfd path used for texture data. A diagnostic binary must implement this
protocol; a process that only decodes an image or writes a marker is not
protocol-compatible evidence.

## What a private diagnostic configuration could do

A test-only integration process could set `GLYCIN_DATA_DIR` to a private,
owner-created data root containing a MIME mapping for PNG, JPEG or WebP and a
trusted protocol-compatible loader. The config would use `ExposeBaseDir=false`
and `Fontconfig=false`. The diagnostic executable would be outside `/usr`, so
the normal Glycin code would add only a read-only bind for that executable;
Bubblewrap, seccomp, namespace setup, descriptor setup and resource-limit code
would still come from the deployed Glycin 2.2.6 implementation.

The smallest practical implementation is a loader built on the existing
`glycin-utils` protocol macro and a minimal image-loader implementation. It
would need a deterministic test-only synchronization signal before returning a
frame, plus a way for the validation harness to observe that signal. The
current production helper sends stderr to `/dev/null`, and the current C API
does not expose the loader config, process, D-Bus socket or a trusted barrier.
Consequently, a marker written by the loader would not be observable through
the ordinary RiceKit path without an additional diagnostic-only integration
hook. A standalone loader or standalone Bubblewrap profile would not prove
production equivalence.

## Equivalence obligations

Any future authorized diagnostic run must capture and compare, rather than
assume, the following values against the ordinary run:

1. Glycin and Bubblewrap executable identities and the complete Bubblewrap
   argument vector.
2. Read-only mounts, private temporary mounts, loader bind and optional
   fontconfig/cache mounts.
3. User and mount/network namespaces, effective credentials and capability
   state.
4. Seccomp filter installation and descriptor inheritance/closure.
5. Cleared environment, the three intentionally inherited variables and
   resource limits AS 256 MiB, CPU 6 seconds, FSIZE 160 MiB and NOFILE 64.
6. Parent-death behavior, cancellation, process-group cleanup and descendant
   reaping.
7. Protocol messages, frame output and cache-publication behavior.

The diagnostic loader itself necessarily differs in executable identity,
loader code, image-decoder behavior and synchronization code. Those
differences must be reported explicitly. They cannot be used to claim that an
ordinary `glycin-image-rs` decode, deadline or cancellation path was directly
observed.

## Production trust review

The ordinary GUI preview path is currently protected against user-controlled
loader selection at the process boundary. `crates/ricekit-gui/src/preview.rs`
uses `env_clear()` and then sets fixed `PATH`, `HOME`, `XDG_CONFIG_HOME`,
`XDG_CONFIG_DIRS`, `XDG_DATA_DIRS`, `XDG_DATA_HOME`, `GIO_USE_VFS` and `LC_ALL`
before spawning `ricekit-preview`; it also fixes the working directory to `/`
and closes descriptors 3 and above. Therefore user `GLYCIN_DATA_DIR`, custom
XDG data paths and inherited loader-selection variables do not reach the
production helper. The helper separately validates its own trusted location and
`/usr/bin/bwrap`.

The C API used by `ricekit-preview` exposes the sandbox selector, but not a
loader-config selector. RiceKit content cannot set the helper environment or
change Glycin configuration, so no package-controlled loader-selection defect
was demonstrated. A user who manually launches the helper outside the GUI can
choose a different Glycin config through its process environment; that is a
manual diagnostic/developer invocation, not the ordinary GUI threat path.

## Required authorization and proposed acceptance

Before any implementation or VM deployment, the owner must explicitly
authorize all of the following, separately from the existing `strace`
authorization:

- building one private protocol-compatible diagnostic loader from the pinned
  Glycin 2.2.6/glycin-core 4.0.5 sources;
- creating a private `GLYCIN_DATA_DIR` tree in the snapshot-protected guest;
- adding a diagnostic-only synchronization/observation channel that is not
  selectable by package content and is absent from ordinary release binaries;
- running the loader through the ordinary Glycin/Bubblewrap path in an
  integration-only process.

If authorized, the acceptance sequence would be: config-selection proof,
complete Bubblewrap argument and namespace comparison, positive/negative
network/IPC/descriptor/filesystem sentinels, direct limit capture, five-second
deadline with descendant reaping, two simultaneous GUI requests with one-sided
cancellation, a valid follow-up preview, and ordinary/integration packaging
guards. Any missing barrier or changed sandbox argument keeps the result
`PARTIAL` or `BLOCKED`.

Current Gate C remains **PARTIAL**. Gate D remains **SKIPPED / NOT_STARTED**.
