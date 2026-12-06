# Gate C deterministic acceptance matrix

Date: 2026-12-05

This matrix is the current authority for Gate C closure. Historical evidence is
retained, but an omitted observation is not treated as a pass. `PARTIAL` means
that a containment or regression observation exists but the mandatory acceptance
claim is incomplete. `BLOCKED` means that the required observation was not
obtained. `NOT_EXECUTED` means that no qualifying run exists.

| Requirement | Classification | Qualifying evidence retained | Exact missing observation | Deterministic closure test |
| --- | --- | --- | --- | --- |
| IMG-05 malformed metadata | PARTIAL | Malformed input is rejected | A decoder-specific malformed-metadata fixture is not separately recorded | Feed a fixed malformed-metadata corpus through the ordinary preview helper and require zero protocol output and a bounded exit |
| IMG-08 / IMG-09 decoded dimensions and allocation | PARTIAL | 5001x5001 and 4096x4096 GUI cases stayed alive, emitted no preview and published no oversized cache | A clean policy rejection or equivalent bounded result from the real decoder is not established; one direct run ended in a Glycin allocation failure | Run fixed oversized-dimension and decoded-allocation fixtures through the real production path with an armed deadline and capture worker exit, descendants, cache and follow-up valid decode |
| ISO-03 / ISO-05 / ISO-06 actual loader equivalence | BLOCKED | Native chain, namespaces, empty route, private HOME, clearenv, seccomp and production limits were observed; profile controls and launch-boundary FD closure passed | Direct endpoint, desktop-IPC and arbitrary-inherited-FD probes against the short-lived Glycin process did not complete; sandbox equivalence is therefore not proven | Start a long-lived harmless loader probe through the actual Glycin/Bubblewrap path, arm sentinels before launch, and prove the same namespace, route, IPC and FD policy with positive host controls |
| IMG-12 / RES-11 production deadline | BLOCKED | Controlled `preview.rs` process-group deadline regression passed | The actual Glycin loader was not held beyond five seconds with helper/descendant termination and reap proven | Use a deterministic active-loader barrier in the isolated test build, hold a real Glycin operation past the policy deadline, then verify group termination, reap, GUI responsiveness and a valid subsequent decode |
| IMG-14 / IMG-15 direct loader sentinels | BLOCKED | Owned loader-root and deployed Bubblewrap profile hid private files, endpoint and session bus | The in-loader filesystem/network/IPC sentinel matrix against the real short-lived loader remains open | Use pre-armed file, endpoint, session-bus and inherited-FD sentinels with a synchronized loader barrier and record both negative and positive controls |
| IMG-16 / CACHE-09 concurrent cancellation | PARTIAL | Single-GUI navigation, close, scroll cleanup, cache locking and two-GUI process survival are recorded | One active decoder owned by each GUI at the same instant, lazy obsolete-request cleanup and repeated orphan absence were not captured | Arm two independent decoder barriers, prove one helper tree per GUI simultaneously, cancel one GUI, and verify the other worker, cache, descendants and later valid preview |
| CANCEL-06 / CANCEL-07 two-GUI acceptance | BLOCKED | GUI B close and GUI A survival were observed in a prior sample | The required overlapping active operations and complete repeated per-instance/global orphan matrix are missing | Repeat the synchronized two-GUI barrier run for the defined repetitions; classify a bounded safe rejection as complete only with both worker results and final cache state |
| ARC-14 archive interruption | PASS | Deterministic SIGKILL during extraction cleaned staging and an ordinary retry plus verify succeeded | None for the defined interruption case | Retained by `tests/phase5_archive_interruption.rs` and its regression log |
| ARC-16 archive publication | PASS | Permission failure at the real archive destination left no partial archive and retry succeeded | None for the defined publication case | Retained by `tests/phase5_publication.rs::archive_file_publication_failure_leaves_no_partial_archive_and_retries` |
| FS-04 / TOCTOU authenticated content identity | PASS_WITH_SCOPE | `open_verified_archive` rechecks the exact expected SHA-256 and size after the `package_verified` checkpoint, copies the authenticated stream to a bounded private disk-backed snapshot, and extraction consumes that snapshot; same-size replacement and same-inode mutation are covered | Local directory-import source replacement remains a separate containment-only case; the finite publication race corpus is not exhaustive | `remote::archive::tests::rejects_authenticated_archive_replacement`; `remote::archive::tests::authenticated_descriptor_pins_original_bytes_after_path_replacement`; `remote::archive::tests::authenticated_snapshot_pins_same_inode_after_in_place_mutation` |
| TOCTOU exhaustive publication races | PARTIAL | Package-directory publication now uses pinned-parent `rename_directory_atomic`; archive publication uses `create_new_file_no_follow`; thumbnail lock creation uses `O_NOFOLLOW` and copy uses the descriptor-relative primitive; symlinked-parent regression passes | Every publication path and archive-extraction interruption has not been race-injected with a post-check parent substitution | Run the finite race corpus against each publication boundary and require no outside write, duplicate publication or inconsistent registry |
| C6-03 package publication ENOSPC | PASS | A private 4 MiB tmpfs reached ENOSPC after the atomic package rename during durable registry publication; the prior version stayed valid, the candidate had no registry record, repair registered it idempotently, and a later publication succeeded | None for this defined boundary; the evidence is specifically registry-persistence ENOSPC after package rename, not a claim that `rename(2)` itself failed | `tests/phase4_enospc.rs::isolated_package_publication_reports_enospc` |
| EXEC-01..06 execution boundaries | PARTIAL | Local CLI sentinel absence, current integration-only signed Discover refresh/download with an absent `exec-once` marker, ordinary HTTPS fail-closed behavior and ordinary image-byte preview are recorded | A complete direct-loader sentinel matrix remains open; loopback evidence is not TLS or Gate D evidence | Use a synchronized trusted-loader boundary to exercise direct loader sentinels without adding diagnostic components to distributed binaries |
| RES-03 / RES-06 graceful resource failure | PARTIAL | GUI remained alive, no oversized cache was published and valid state was restored | The real decoder's bounded failure/termination and graceful resource acceptance are not both proven | Use fixed resource fixtures with deterministic loader synchronization and verify bounded exit, descendant reap, cache invariants and valid follow-up decode |
| Performance acceptance | PARTIAL | Integration-only timing after `GridView` virtualization loaded 1,015 records and produced 129 card-bind events with 211,176 kB GUI PSS; ordinary release remains free of timing markers | 0/100/500 post-change profiles, scroll latency, preview-populated workload, cache eviction, full two-GUI aggregate footprint and actual Glycin peak decoder memory remain missing; the 80 MiB and 500 ms targets are not met/qualified | Complete only the remaining measurements with the ordinary release in the disposable VM; do not infer a PASS from the model timing or visible-card count |

## Current decision

Gate C remains **PARTIAL**. The current evidence supports real containment and
fail-closed behavior in several paths, but does not support a full preview
security acceptance claim.

Option A is the current decision: retain Gate C PARTIAL and keep untrusted
previews in scope for deterministic closure. Option B (disable untrusted
previews, including reuse of cached untrusted previews) is not applied because
it changes the accepted scope and requires explicit owner authorization.

Gate D remains **SKIPPED / NOT STARTED**. No release tag is created.

## Phase 5J resource-limit diagnosis (2026-12-06)

The owner-authorized `strace` resource trace is now a qualifying diagnosis of
the retained RLIMIT_AS warning, but not a decoder-security acceptance. RiceKit's
ordinary helper successfully applies `RLIMIT_AS=256 MiB`, `RLIMIT_CPU=6 s`,
`RLIMIT_FSIZE=160 MiB` and `RLIMIT_NOFILE=64`, all with equal soft and hard
values. The Glycin sandbox-launch child then calculates a 1,090,168,422-byte
address-space value from guest memory and calls `prlimit64` before executing
Bubblewrap. The call returns `EPERM` because the child cannot raise the hard
ceiling previously lowered by RiceKit. No limit is increased, and the stricter
256 MiB ceiling remains inherited by the launch chain.

The warning is not `strace` interference and is not a demonstrated RiceKit
resource-policy failure. It is a diagnosed Glycin/RiceKit nested-limit
interoperability condition. The direct loader was too short-lived for a live
`/proc/<loader>/limits` dump, so active-loader equivalence remains unproven.
Evidence: `phase5j-resource-limits-20261206.json`,
`decoder-strace-resource-20261206/` and `gatec-strace-resource.tar`.
The actual Glycin deadline, direct loader sentinels, graceful decoder resource
failure and qualifying two-GUI cancellation remain BLOCKED/PARTIAL.

## Phase 5G targeted integrity, virtualization and decoder diagnostics (2026-12-05)

The authenticated archive boundary now consumes a bounded, private,
disk-backed snapshot created while hashing the archive. The permanent same-inode
regression mutates the original file after authentication and verifies that
extraction still produces the authenticated payload. The existing path
replacement regression remains green. A same-user writer can still cause a
hash failure or denial of service before the snapshot is complete; this is not
claimed as a defense against privileged filesystem tampering or cryptographic
collisions. The structured record is `phase5g-integrity-performance.json`.

Publication hardening is `PASS_WITH_SCOPE`: package-directory publication is
now descriptor-relative with pinned parents and `RENAME_NOREPLACE`; archive
publication uses `create_new_file_no_follow` rather than path-based
`File::create`; and thumbnail cache lock creation rejects final symlinks with
`O_NOFOLLOW`. The new symlinked-destination-parent regression passes. This
does not close the exhaustive post-check parent-substitution corpus, so the
TOCTOU row remains PARTIAL.

The recovered overlay was started on owned QMP/SSH endpoints, current ordinary
and integration release binaries were deployed separately, and the VM was
stopped through its owned QMP connection after evidence collection. A valid
synthetic corpus of 1,000 local packages was imported without applying any
package. The integration GUI loaded 1,015 authoritative records, emitted
`library_list`, filter and model timing markers, and produced 129 visible-card
bindings rather than eagerly constructing 1,015 card subtrees. Its sampled PSS
was 211,176 kB. This demonstrates the targeted virtualization behavior but is
not a performance PASS; 0/100/500 post-change profiles, scroll, preview-rich
workload, cache eviction and two-GUI aggregate memory were not executed.

The ordinary release binaries contain no timing hooks. The integration timing
log is `phase5g-library-timing-1000.log`; the GUI screenshot is
`screenshots/phase5g-library-1015.png`. The former pre-virtualized 1,000-record
ordinary run remains historical comparison evidence and is not relabeled as a
post-change ordinary measurement.

Decoder observation remains BLOCKED. The bounded disposable-VM feasibility
check found `nsenter` but no available `strace`, `perf` or `bpftrace`, and no
trusted active-loader barrier was established. No production sandbox, loader,
ordinary binary or distributed diagnostic component was weakened or changed;
the native Glycin equivalence, deadline and qualifying two-GUI cancellation
rows remain open.

Gate C remains **PARTIAL**. Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5E independent blocker closure (2026-12-05)

Package publication ENOSPC is now a current PASS for the defined transaction
boundary. The isolated test uses a private 4 MiB tmpfs and pauses after the
atomic package rename, then exhausts the filesystem during durable registry
publication. The previous version verifies cleanly; the new package is complete
on disk but has no registry record until normal repair finds it; repair is
idempotent and a subsequent version publishes and verifies successfully. This
does not claim that the directory rename itself failed with ENOSPC.

The export destination path also received a minimal production correction:
`Library::export` rejects pre-existing symlink ancestors before
`create_dir_all`, with a permanent regression proving that an outside target is
not created. This is a deterministic pre-existing-link check, not an exhaustive
race proof. Ordinary release builds retain the same security path; integration
hooks remain debug/test-only.

Current evidence:

- `phase5e-package-publication-enospc.txt` SHA-256
  `3e5ab28b9e3e675f47faaa74218c826880aeec91d81386158c5ea1f7742d7dc2`.
- `tests/phase4_enospc.rs` SHA-256
  `5475e6b801ad35ca80918d8e6a8e1efa790425513f685fa7d0c45a78cc7e041e`.
- `src/library/mod.rs` SHA-256
  `9ecc32a634d5c0b364b4dfdf3b4d4f4abda5446fe1b5c9e21b7bd6b4d32f9519`.

Gate C remains **PARTIAL**. The decoder-equivalence/deadline/two-GUI
blockers, authenticated source identity, exhaustive publication race corpus,
direct loader sentinels and the remaining performance measurements remain open.

## Phase 5E independent execution and performance (2026-12-05)

The isolated execution-boundary sentinel run is `PASS_WITH_SCOPE` and is
recorded in `phase5e-execution-sentinels.json`. The integration GUI performed
the real Discover download/confirmation workflow for
`gatec-execution-sentinel@1.0.0`; its archive verified successfully and the
harmless `exec-once` marker remained absent. The ordinary release rejected
the same loopback transport with the expected HTTPS-only error; this confirms
the ordinary/integration separation and is not TLS or Gate D evidence.

The current ordinary GUI performance run is `PARTIAL`: AT-SPI readiness took
7,850--8,269 ms across three runs, idle PSS was 185,282--192,819 kB, and the
1,000-record synthetic library was imported without applying any package.
Exact searches for `perf-0999` and `perf-0001` returned the expected single
records in 7,964 ms and 10,534 ms respectively. The post-import GUI PSS sample
was 403,014 kB. Installed Glycin loaders occupied 14,824,240 bytes. No PASS
is claimed for cache eviction, scroll latency, two-GUI aggregate footprint or
actual Glycin peak memory. Full measurements are in
`phase5e-performance.json`.

The loader-equivalence, production Glycin deadline and simultaneous two-GUI
cancellation blockers remain unchanged from Phase 5D; no diagnostic shortcut
or ordinary preview fallback was introduced.

## Phase 5F authenticated identity and performance diagnosis (2026-12-05)

The remote download path now performs an authenticated descriptor boundary after
the `package_verified` checkpoint. `open_verified_archive` checks regular-file
identity, exact expected size and SHA-256, rewinds the descriptor, and passes
that same descriptor to extraction. It therefore cannot silently authorize
different bytes merely because the archive pathname was replaced between the
first transport check and extraction. The permanent regression
`remote::archive::tests::rejects_authenticated_archive_replacement` replaces
the archive with different same-size bytes, requires explicit rejection, and
verifies an outside sentinel is unchanged. The source-import replacement test
remains containment-only and is not conflated with authenticated provenance.

Finite publication coverage remains scoped rather than exhaustive: existing
descriptor-relative package-copy, archive-entry, export preflight, package
publication/repair, archive publication and interruption tests are retained;
post-check parent substitution for every publication boundary still lacks a
qualifying deterministic race corpus. The unsupported adversary assumption is
that no uninstrumented attacker can mutate a parent between an ordinary path
check and an operation not protected by a descriptor-relative primitive. This
limitation is recorded in `toctou-security-tests.json` and is not promoted to a
full TOCTOU PASS.

Execution sentinels are reconciled independently from loader isolation:
local import, signed integration Discover/download, ordinary HTTPS fail-closed
behavior, bounded preview, manifest inspection and package verification are
recorded in `execution-boundary-tests.json` and
`phase5e-execution-sentinels.json`. Direct loader filesystem/network/IPC/FD
sentinels remain in the ISO matrix and are not inferred from workflow results.

The current 1,000-record diagnosis is recorded in
`performance-bottleneck-analysis.md`. Source inspection confirms that the GUI
materializes every record as a GTK card in a FlowBox, and the current ordinary
release run measured 7,850--8,269 ms AT-SPI readiness, 185,282--192,819 kB
idle PSS, 7,964--10,534 ms exact-search interactions and 403,014 kB post-import
PSS. These measurements identify a strong unvirtualized-widget hypothesis but
do not establish intrinsic core-search, scroll, cache-eviction, two-GUI or
Glycin peak-memory results. Performance remains PARTIAL.

The source-level trusted observation plan for Glycin 2.2.6 is recorded in
`decoder-observation-proposal.md`. No second short-lived-process diagnostic
mechanism was implemented, no production isolation was weakened, and the
native loader deadline and qualifying two-GUI cancellation remain open.

## Phase 5H current virtualization and integrity closure (2026-12-06)

The current ordinary and integration release binaries were rebuilt and
deployed separately in the authorized disposable overlay. The integration
Library page loaded 1,015 authoritative records while current runs observed
bounded visible-card binds (129, 129 and 120 for the largest profiles). The
recycled preview callback now binds results to package identity and generation
and ignores results after unbind/rebind. Current GUI evidence covers search,
favorite toggle/restore, refresh, navigation, review construction and QMP
scrolling. The current batch did not qualify native chooser selection, a
positive active-rice state, fresh graphical import, exact-version selection or
checkbox filter acceptance.

The three-run current PSS samples were materially variable and populated
first-visible markers were not consistently emitted, so performance remains
**PARTIAL** rather than PASS. The detailed raw evidence is in
`phase5h-virtualization-toctou.json`.

The descriptor-relative parent-substitution regressions passed (10 focused
filesystem tests) and the publication regression file passed 2/2. Same-inode
authenticated snapshot protection remains PASS. This is finite primitive
coverage; exhaustive post-check race injection at every export, archive,
package, cache, apply and rollback call site remains open and is not claimed.

No decoder packages were installed. No trusted active-loader barrier was
available, so the decoder observation remains **BLOCKED** and the proposal is
recorded separately. Gate C remains **PARTIAL** and Gate D remains
**SKIPPED / NOT STARTED**.

## Phase 5I authorized diagnostic and ordinary measurement update (2026-12-06)

The owner-authorized installation added only `strace 7.3-1` inside the
snapshot-protected disposable guest. One pre-armed trace captured the actual
ordinary preview helper, Bubblewrap fallback, Glycin loader exec, namespace
creation, seccomp argument, descriptor transfer and descendant cleanup. An
untraced control matched the successful 36-byte preview result. The traced
Bubblewrap startup emitted `Error setrlimit(RLIMIT_AS)`, so effective resource
limit equivalence is not claimed.

The trace is deterministic for process creation and lifecycle, but it cannot
pause a trusted active loader. Direct isolation sentinels, production decoder
deadline acceptance and qualifying two-GUI cancellation therefore remain
**PARTIAL/BLOCKED**. No additional diagnostic package was installed and no
security policy was changed.

The ordinary release GUI was independently measured for all five profiles,
three runs each, with a fixed stabilization interval. Its timing hooks are
compiled out; the separate PSS/RSS/readiness results are recorded without
borrowing integration hook values. Performance remains **PARTIAL**.

## Phase 5L deterministic diagnostic loader validation (2026-12-06)

The owner-authorized private loader was built from the inspected Glycin
protocol sources and deployed only in the snapshot-protected disposable VM.
The private `GLYCIN_DATA_DIR` configuration selected it for an
integration-only driver; ordinary release binaries retained the system loader
path and emitted no diagnostic markers. The exact source archive, guest
artifacts and raw traces are indexed by
`gatec-phase5l-diagnostic-validation-20261206.json`.

Status by blocker:

- Effective loader equivalence: **PARTIAL**. The common RiceKit
  Glycin/Bubblewrap boundary, namespace controls, descriptor protocol and
  resource limits were observed. The diagnostic executable and private loader
  bind add behavior that is not present in `glycin-image-rs`, so ordinary
  decoder equivalence is not claimed.
- Production-path deadline: **PASS_WITH_SCOPE**. The integration-only
  production preview helper returned `Timeout` at about 5.136 s while using
  the diagnostic loader; kill/wait cleanup completed, no cache was published,
  and a valid follow-up decode succeeded. This does not independently qualify
  the ordinary Glycin loader deadline.
- Two-GUI cancellation: **BLOCKED**. Worker-level simultaneous cancellation
  passed with one cancelled and one successful request, but two GUI-owned
  active decoders were not established because the VM accessibility session
  did not register the applications and input could not be targeted reliably.

The diagnostic probes rejected private-file access, network access, session
D-Bus access and an unrelated descriptor. The private-namespace write did not
escape to the guest filesystem. No product defect, ordinary-binary diagnostic
selector, host modification or security-policy weakening was demonstrated.
Gate C remains **PARTIAL** and Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5N — deterministic two-GUI acceptance attempt (2026-12-06)

This phase did not change production source, limits, loader selection or
security policy. The two integration GUI processes were independently
identified through AT-SPI PID ownership and Hyprland window addresses. The
current guest hashes were `ricekit=aaeb66ddf1c00865a7cda37e8c468af00454d6c78c0a735d86de954cc51b0290`,
integration `ricekit=6013906d8be7a22c368263b74c6e69e269a8504bfc0152e2dd51a173c4d9b54d`,
and diagnostic loader `a0f0e3ee7c47f5bbf01cf078f749424532c1f8efb8c2abaa37ffb8899a3b1393`.

One run established simultaneous activity with distinct parent chains for
`tokyo-night@1.0.0` and `nord-frost@1.0.0`. The real GUI navigation request to
cancel A did not produce a definitive result while the trees were active and
two Hyprland “Application Not Responding” dialogs appeared. The new matrix is
therefore `BLOCKED`, 0/3 qualifying repetitions, and does not claim a product
defect. The earlier short-lived/no-helper attempts remain excluded rather
than being upgraded.

The detailed deliverables are `diagnostic-loader-equivalence-report.md`,
`diagnostic-loader-isolation-tests.json`,
`diagnostic-loader-two-gui-tests.json`,
`diagnostic-loader-resource-report.md` and
`diagnostic-loader-packaging-report.md`. Raw evidence is archived at
`evidence/phase5n-two-gui-20261206.tar` with SHA-256
`bb048970b06df2fe1b26556d2d329c93e62155c7df78305dff98b39b16256658`.

Gate C remains **PARTIAL**. No Gate D work, public distribution or release
tag is authorized.
