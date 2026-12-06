# Gate C Trusted Decoder Observation Proposal

Date: 2026-12-05

## Status

This is a source-level proposal only. It is not a new diagnostic mechanism,
not a test result, and not a Gate C pass. The earlier short-lived-process
capture attempt remains closed as technically insufficient and is not repeated.

The deployed environment contains Glycin 2.2.6, Bubblewrap 0.13.1 and
Hyprland 0.57.2. The RiceKit helper selects Glycin's Bubblewrap sandbox through
the production C API. The inspected API exposes sandbox selection but does not
expose a trusted pause, barrier, loader substitution point, or observer handle
that can be selected by untrusted package content.

## Candidate mechanism

Use a dedicated integration build of the existing `ricekit-preview` executable
with a trusted, host-controlled observer attached to the process boundary
before the production Glycin call. The observer must use process identity and
PIDFD-based lifecycle tracking, and must coordinate only through a pre-armed
test-owned marker. The GUI and package content must not be able to select the
observer or choose its marker.

The production helper must still invoke the same Glycin/Bubblewrap path, with
the same loader selector and limits. No system loader replacement, package
controlled pause, environment weakening, or ordinary-release diagnostic code is
acceptable. If the authorized VM cannot provide a trusted observer or a
deterministic barrier at this boundary, the result remains BLOCKED.

## Equivalence evidence required

For every diagnostic run, capture and compare the production and diagnostic
boundaries for:

- mount and private-file policy;
- network namespace and controlled endpoint reachability;
- user namespace and effective IDs;
- seccomp policy;
- cleared environment and loader configuration;
- inherited descriptor closure;
- address-space, CPU, file-size and descriptor limits;
- helper, loader and descendant process identities and reaping.

The probe set needs both negative and positive controls: a private host file,
an unrelated descriptor, a session D-Bus endpoint, a controlled network
endpoint, and a harmless host-owned sentinel. A positive host control must be
run outside the sandbox so an absent sandbox result is not confused with a
broken probe.

## Decoder deadline run

Once a trusted active-loader barrier exists, feed a bounded valid decoder input,
hold the real production Glycin operation beyond five seconds, and verify the
helper deadline, process-group termination, descendant reaping, absence of
cache publication, GUI responsiveness and a subsequent valid preview. The
existing `preview.rs` process-group deadline regression is useful boundary
evidence but does not replace this native Glycin observation.

## Two-GUI cancellation run

Start two ordinary GUI requests and require a synchronized active-loader marker
from each before cancellation. Record both process trees, cancel only GUI A
through its actual control, and verify that GUI B completes or rejects safely,
GUI A publishes no stale result, no descendants remain, and a later valid
preview succeeds. A missing AT-SPI object or an open GTK window is not a
worker-result observation.

## Current decision

No trusted barrier was available in the current Glycin C API/VM combination,
so ISO-03/05/06, IMG-12/15 and the qualifying two-GUI cancellation remain
BLOCKED or PARTIAL in the Gate C matrix. No product defect was demonstrated,
and no diagnostic component was added to distributed binaries.

## Phase 5G bounded feasibility check (2026-12-05)

The disposable VM was restarted with the current binaries and then stopped
cleanly through the owned QMP connection. A single bounded feasibility check
was made for an external process-creation/exec observer before attempting any
new loader claim. The guest provided `nsenter`, but no `strace`, `perf` or
`bpftrace`; the inspected production Glycin/Bubblewrap path still exposed no
trusted pause, barrier or observer handle. No polling loop, loader replacement,
package-selected diagnostic, system-loader change or production sandbox change
was introduced.

Result: **BLOCKED** for this diagnostic objective. The existing native loader
equivalence, production Glycin deadline and qualifying two-GUI cancellation
requirements remain open. This is an environmental/observability limitation,
not evidence of a decoder product defect.

## Phase 5H diagnostic authorization proposal (2026-12-06)

The unchanged feasibility blocker was not retried. A deterministic observation
would require a trusted tool inside the disposable VM, attached to the actual
Glycin/Bubblewrap process boundary rather than a standalone Bubblewrap probe.

| Tool | Intended observation | Footprint/privilege | Sandbox impact | Synchronization value |
|---|---|---|---|---|
| `strace` | loader `execve`, descendants, descriptors and exit/reap | package install; ptrace policy may be required | may alter timing and syscall visibility | useful if attached before loader start |
| `perf` | process lifetime and scheduling markers | package install; kernel perf permission may be required | low-to-moderate timing effect | can provide bounded process markers |
| `bpftrace` | process/exec/exit and namespace probes | package install; elevated tracing capability may be required | potentially material observer effect | strong synchronization if permitted |
| `gdb`/`ptrace` | trusted stop/resume at loader boundary | package install; ptrace permission required | high observer effect | deterministic pause, but least representative |

No package was installed and no host permission, system loader, production
sandbox policy or distributed binary was changed. Owner authorization is
required before installing any of these tools in the disposable VM. The
loader-equivalence, production Glycin deadline and qualifying two-GUI
cancellation classifications therefore remain **BLOCKED/PARTIAL**.

## Phase 5I authorized `strace` result (2026-12-06)

The owner-authorized package installation was limited to `strace 7.3-1` in the
existing snapshot-protected disposable VM. No host package or additional
diagnostic tool was installed. Installation evidence is
`phase5i-strace-install.txt`.

One pre-armed `strace -ff` run wrapped the current ordinary
`ricekit-preview` binary and captured the real chain: `ricekit-preview`, the
Glycin loader selection, Bubblewrap fallback to `/usr/bin/bwrap`, and
`glycin-image-rs --dbus-fd 9`. The trace observed the requested namespace
clone flags, seccomp setup, descriptor transfer and `--die-with-parent`
cleanup. The helper returned a valid 36-byte RKP1 response with exit code 0.

An untraced control produced the same exit code, output length and empty
stderr. The traced run also emitted `Error setrlimit(RLIMIT_AS)` during
Bubblewrap initialization. Because tracing changes timing and this warning
was not independently shown to be harmless, the run is not evidence of
resource-limit equivalence.

`strace` does not provide a trusted pause at the active loader boundary. It
therefore cannot, by itself, establish the direct network/IPC/FD/filesystem
sentinels or the production deadline under an equivalent active loader. The
decoder objectives remain **PARTIAL/BLOCKED**; no additional tool is requested
yet and no PASS is claimed. Full trace evidence is in
`decoder-strace-20261206/` and summarized in
`phase5h-decoder-strace-20261206.json`.

## Phase 5J resource-limit diagnosis (2026-12-06)

The authorized `strace 7.3-1` resource-syscall run resolved the retained
`Error setrlimit(RLIMIT_AS)` warning without changing the production binary.
RiceKit's helper process first set `RLIMIT_AS` to 268,435,456 bytes (256 MiB),
with equal soft and hard limits, and set CPU, file-size and descriptor limits
successfully. The Glycin sandbox-launch child then read `/proc/meminfo` and,
immediately before `execve("/usr/bin/bwrap")`, attempted:

```text
prlimit64(0, RLIMIT_AS, {rlim_cur=1090168422, rlim_max=1090168422}, NULL)
  = -1 EPERM (Operation not permitted)
```

The warning is therefore produced by Glycin's pre-exec sandbox path, not by
`strace`, `bwrap` after it starts, or `glycin-image-rs`. The published
`glycin-core 4.0.5` source used by the Glycin 2.2.6 release has this exact
path in `src/sandbox.rs`: the Bubblewrap command installs a `pre_exec` callback
that calls `set_memory_limit`, computes the address-space value from
`MemAvailable`/`SwapFree`, and calls `setrlimit(RLIMIT_AS, limit, limit)`.

The rejection is the expected kernel result when an unprivileged child tries
to raise a hard limit that RiceKit has already lowered. It does not weaken the
RiceKit limit: the 256 MiB address-space ceiling remains inherited by the
launcher and descendants. The same applies to the successful 6-second CPU,
160 MiB file-size and 64-descriptor limits. This is a Glycin/RiceKit nested
limit interoperability observation, not a demonstrated RiceKit resource-policy
failure. No limit was increased and no source correction is justified by this
evidence.

The direct loader was too short-lived for a `/proc/<loader>/limits` dump in this
run, so the inherited-limit conclusion is evidence-supported but not a direct
active-loader limits capture. This diagnosis does not close trusted loader
equivalence, the actual Glycin five-second deadline, graceful decoder resource
failure, or qualifying two-GUI cancellation. The structured evidence is
`phase5j-resource-limits-20261206.json`; the raw traces are in
`decoder-strace-resource-20261206/` and `gatec-strace-resource.tar`.

## Phase 5K trusted external-loader configuration feasibility (2026-12-06)

The exact Glycin 2.2.6 and glycin-core 4.0.5 sources were inspected. External
loader configuration is technically selectable through `GLYCIN_DATA_DIR`, or
through GLib's user/system XDG data directories when that override is absent.
The effective path is `glycin-loaders/2+/conf.d/*.conf`; the first entry for a
MIME type wins, and the configuration is cached per Glycin process. `Exec` is
passed directly to the process launcher. `ExposeBaseDir` and `Fontconfig`
change the Bubblewrap mounts. The external protocol is peer-to-peer D-Bus over
the descriptor passed as `--dbus-fd`.

The retained Arch trace matches this model: Glycin 2.2.6 read the system
configuration and launched `/usr/lib/glycin-loaders/2+/glycin-image-rs` through
Bubblewrap 0.13.1 with the expected namespace, clean-environment, seccomp and
parent-death arguments. The C API used by RiceKit exposes the sandbox selector,
but not configuration selection, loader process handles or a trusted barrier.

A private protocol-compatible diagnostic loader is therefore **PARTIALLY
FEASIBLE** for an integration-only process using a private `GLYCIN_DATA_DIR`.
It is not yet a qualifying production-path observer: the production helper
clears the environment before Glycin starts and discards stderr, and no trusted
barrier or loader event channel is available. No loader was built or deployed,
and no system configuration was changed. The complete decision and required
owner authorization are in `glycin-loader-config-feasibility-20261206.md` and
`glycin-loader-config-feasibility-20261206.json`.

## Phase 5L private diagnostic loader validation (2026-12-06)

Owner authorization was used to build and deploy one private,
protocol-compatible diagnostic loader only inside the snapshot-protected
validation VM. The loader was selected through a private `GLYCIN_DATA_DIR`
configuration for the integration-only preview driver; no system loader or
ordinary release binary was changed. An ordinary control continued to launch
`/usr/lib/glycin-loaders/2+/glycin-image-rs` and emitted no diagnostic marker.

The diagnostic loader reached the same RiceKit Glycin/Bubblewrap boundary and
reported the intended limits (AS 256 MiB, CPU 6 s, FSIZE 160 MiB, NOFILE 64).
Its private-file read, network, session-bus and unrelated-descriptor probes
were rejected. Its outside-write marker means only that it could create a
file in its own private namespace; the file did not persist outside that
namespace. This establishes useful scoped boundary evidence, not equivalence
to the production Glycin decoder: the diagnostic executable, private bind and
probe code are additional differences.

The integration-only production preview path then held the diagnostic decode
long enough for the existing five-second deadline to return `Timeout` at
approximately 5.136 s. The helper and descendants were killed and reaped, no
cache was published, and a subsequent valid decode succeeded. This is
**PASS_WITH_SCOPE** for the RiceKit deadline/cleanup path with the diagnostic
loader, not a claim about an independently controlled ordinary
`glycin-image-rs` deadline.

Two independent worker requests were also observed active together: cancelling
request A produced `Cancelled`, request B completed successfully, and no
descendants remained. The required two-GUI result is still **BLOCKED**. Two
windows were visible, but AT-SPI did not register the applications and input
could not reliably target both windows, so ownership of simultaneous active
decoders by two GUI instances was not established. The raw evidence and exact
classification are in `gatec-phase5l-diagnostic-validation-20261206.json` and
`evidence/phase5l-20261206/`.

Gate C remains **PARTIAL**. No product defect or ordinary-binary diagnostic
selector was demonstrated. No further diagnostic package or security-policy
change was made.

