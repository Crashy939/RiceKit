# RiceKit v0.6.2 — Preview Sandbox Report

Date: 2026-12-04

## Environment evaluation

- Arch host package `glycin`: 2.2.6, with `glycin-gtk4` 2.2.6 installed.
- `/usr/bin/glycin-thumbnailer`: present.
- `bwrap`: present.
- unprivileged user namespaces: enabled (`/proc/sys/kernel/unprivileged_userns_clone` was `1`).
- Rust workspace binding/integration: not present.

## Decision

The selected implementation is a separate `ricekit-preview` helper linked to the installed Glycin 2 C library. The helper accepts image bytes on stdin, requests Glycin's Bubblewrap sandbox selector, applies process resource limits, and returns only a private `RKP1` premultiplied-RGBA protocol. The ordinary GUI creates GTK textures only from that validated protocol. There is no unsandboxed fallback: missing helper, missing Bubblewrap or failed validation leaves `No preview`.

The host smoke evidence demonstrates successful PNG, JPEG and static WebP decoding and fail-closed rejection of unsupported/truncated input. A first background QEMU attempt stopped at GRUB, but a subsequent persistent `snapshot=on` launch booted the disposable guest, exposed SSH/QMP and provided native Hyprland/Wayland. The Phase 2 checkpoint captured `ricekit-preview`, Bubblewrap with `--unshare-all` and `--seccomp 10`, and the Glycin loader in distinct mount/network/user namespaces; its filesystem, network/session-bus and arbitrary-FD sentinels and `/proc` limits were still open at that checkpoint. Phase 3 adds partial PID-owned filesystem/session-bus/write, route and limit observations below.

The ordinary GUI also rendered a synthetic `gatec-preview@1.0.0` WebP in Library after the real Refresh action: its card no longer contained `No preview`, the GUI remained alive, and the private 0700 cache was populated. At that checkpoint Discover-page and missing-sandbox GUI cases remained open; Phase 3B later added the Discover and missing-helper checks, while native cancellation/scroll stress remains open.

Evidence: `preview-helper-smoke-20261204.json`, `preview-isolation-observation-20261204.json`, `gui-preview-20261204.json`, `preview-cache-tests.json`.

## Current policy and implementation tests

The shared policy tests pass for symlink rejection, unsupported SVG rejection, compressed-size rejection, checked dimensions, cache identity validation, private atomic publication, hard-link rejection and sandbox-unavailable fail-closed behavior. The helper protocol parser rejects malformed output. These host tests are not proof that a decoder sandbox is active.

## Runtime limits

- Encoded input: 16 MiB.
- Dimensions/pixels/decoded bytes: 8192x8192, 25,000,000 pixels, 128 MiB.
- Thumbnail: 640x640.
- Concurrent helpers: 2.
- Cache: 32 MiB memory and 128 MiB disk.
- Parent deadline: 5 seconds; helper CPU limit: 6 seconds; helper address-space limit: 256 MiB; file-size limit: 160 MiB; descriptor limit: 64.

These limits are implemented in the current source and exercised by policy/protocol tests; VM-level timeout, namespace and GUI cancellation acceptance remains open.

## Phase 3 enforcement update (2026-12-04)

The GUI now accepts a helper only when it is a regular executable with trusted ownership, no group/other write permission and non-writable trusted ancestors. Symlinks and helper substitution through a writable directory are rejected. The helper launch clears the inherited environment, fixes system data/config paths, forces `/` as the working directory and closes non-standard inherited file descriptors before execution. Bubblewrap is independently checked as a root-owned, non-writable system executable. The parent RKP1 reader now bounds captured output to the protocol header plus the decoded-byte limit.

The actual updated helper was deployed separately in the disposable snapshot VM. A PID-owned process-chain observation captured the helper, two Bubblewrap stages and the Glycin loader. The loader's private root hid the tester sentinel and session bus, rejected a write outside its root, exposed no route, and inherited CPU/FSIZE/NOFILE/address-space limits. A large adversarial fixture also caused a zero-output resource failure; this is retained as a resource-stability residual, not a successful graceful-limit result.

Updated Library and Discover GUI instances rendered the synthetic WebP preview, retained `No preview` for packages without a valid preview, populated the private 0700 cache and remained alive. Phase 3B additionally verified missing-helper fail-closed behavior, running-GUI corrupt-cache recovery and two-GUI shared-cache recovery. Native GUI cancellation, desktop IPC/FD probes and complete performance measurements remain open. Phase 3 therefore does not close the preview security subphase.

Evidence: `preview-isolation-tests.json`, `preview-resource-tests.json`, `preview-cancellation-tests.json`, `image-security-tests.json`, `preview-cache-tests.json`.

## Phase 3B targeted closure observations (2026-12-04)

- The missing-helper runtime was rechecked with a valid cache entry still present. A fresh ordinary GUI deployed without `ricekit-preview` showed `No preview` and remained alive; this is fail-closed behavior, not a cache bypass. Evidence: `screenshots/phase3-no-helper-cache-present.png` (SHA-256 `03f3a0ac1897cc38afc34759211f569e0d2a537e87ff29078a88f6126e23a60e`).
- A running ordinary GUI was then given a deliberately corrupt 12-byte cache record. The real `Refresh` control discarded it and regenerated a valid 1,052-byte `RPC1` record while the GUI stayed alive. Evidence: `screenshots/phase3-cache-corrupt-recovered.png` (SHA-256 `1672964039417901379b80fdc24281254a354d6a5a3ceebd768dee9ccf4f692f`).
- A controlled probe of the deployed Bubblewrap profile reached an outer guest HTTP endpoint (exit `0`), while the isolated profile could not reach `127.0.0.1:18080` (exit `7`), could not see the tester private sentinel (exit `1`) or session bus (exit `1`). The direct profile probe retained an inherited FD 42, so it is not substituted for the production helper's `close_range` path. Evidence: `gatec-phase3-bwrap-controls.txt` (SHA-256 `2b3a473cfe3909574c4a2e8476b00066e842286643d7fbbd7322095a41f3d38c`).
- Two real helper processes decoding a valid 512x512 PNG completed concurrently with status `0`, 1,048,608-byte output each, and a measured aggregate process-tree PSS peak of 10,841 kB. Idle GUI PSS samples were 168,376 kB, 165,468 kB and 164,908 kB. Evidence: `gatec-phase3-resource-probe.txt` (SHA-256 `da4d0ede43913ce364341ad7a9036a98387878389ac8f90fec73cb1fb52e6fc5`).

These observations improve the evidence but do not close the actual-loader endpoint/IPC/FD matrix, native GUI cancellation/lazy request cleanup, source-mutated cache validation or full performance measurements. Two-GUI corrupt-cache publication is now observed. Gate C remains PARTIAL.

## Phase 3C targeted preview closure (2026-12-04)

The production helper launch boundary now has a deterministic regression test for inherited descriptors. A direct positive-control helper saw fd 100, while the production `pre_exec` boundary hid fd 100 and preserved stdin, stdout and stderr. This is production launch evidence, not a substitute for the still-open direct probe of the short-lived Glycin loader's endpoint, desktop IPC and descriptor state.

The disposable overlay also exercised the helper-present/sandbox-unavailable condition by temporarily removing `/usr/bin/bwrap`, then restoring it with its original SHA-256. The ordinary GUI remained alive and published no cache record. The captured screenshot was page-level rather than a qualifying card-level placeholder, so the observation remains partial.

The corrected GUI cancels preview workers when leaving Library and on normal close. QMP navigation, close and rapid-scroll observations are recorded separately; the two-GUI cancellation matrix remains open. The actual GUI large-allocation path remained alive, avoided oversized cache publication and recovered to a valid RPC1 cache after fixture restoration. A retained exit-134/zero-output helper observation means graceful resource-failure acceptance remains open. Gate C remains **PARTIAL**.

## Phase 5J resource-limit diagnosis (2026-12-06)

The disposable snapshot VM received only the owner-authorized `strace 7.3-1`
package. A resource-syscall trace of the ordinary preview helper completed
successfully with a 36-byte `RKP1` response; an untraced control matched it.
The helper's four limit calls returned success: address space 256 MiB, CPU 6
seconds, file size 160 MiB and 64 open descriptors, with soft and hard values
equal.

The trace then showed the Glycin sandbox-launch child reading `/proc/meminfo`,
writing `Setting process memory limit`, and requesting an address-space limit of
1,090,168,422 bytes for both soft and hard values. The kernel returned `EPERM`
before that child executed `/usr/bin/bwrap`, after which the normal namespace,
seccomp, descriptor and loader chain proceeded. The warning is not generated
by `strace` and is not evidence that RiceKit's stricter limit was removed. The
failed nested raise leaves the inherited 256 MiB ceiling in force.

This is classified as `DIAGNOSED_WITH_SCOPE`: expected rejection of Glycin's
dynamic limit request after RiceKit lowers the hard ceiling, with degraded
compatibility between the two limit policies. It is not a demonstrated
RiceKit resource-policy defect, and no source correction or rebuild was made.
The direct loader's live `/proc` limits were not captured, so this does not
upgrade the active-loader equivalence or deadline rows. See
`phase5j-resource-limits-20261206.json` and
`decoder-strace-resource-20261206/`.
