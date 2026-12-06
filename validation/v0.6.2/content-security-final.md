# RiceKit v0.6.2 — Gate C Content Security

Status: **PARTIAL — implementation started; Gate C is not promoted**

## Current results

- Content threat model documented.
- Ordinary preview handling is fail-closed when no verified sandbox decoder is integrated.
- Phase 2 adds a separate Glycin 2.2.6 helper with an explicit Bubblewrap selector, bounded stdin protocol, process limits, cancellation and validated premultiplied-RGBA output; the GUI never decodes untrusted image bytes itself.
- Image policy limits, checked arithmetic, content-derived cache identity and private atomic thumbnail publication implemented and unit-tested.
- Archive extraction hardened for compressed size, empty staging, regular archive input, streamed byte accounting, duplicate/conflicting destinations, links, special files, special permission bits, path depth and no-follow publication.
- Existing filesystem and package publication regressions remain passing in the focused test runs.

## Open acceptance requirements

- Observe and verify actual Glycin/Bubblewrap isolation in the disposable graphical environment.
- Execute the complete image matrix, including sandbox, filesystem and network isolation.
- Execute the GUI Library/Discover preview, cancellation and cache-concurrency checks.
- Complete deterministic archive truncation, extended-header, file-count, ENOSPC and interruption fixtures.
- Complete TOCTOU race and execution-boundary sentinel tests.
- Measure content performance and resource budgets.

No unexecuted test is classified as PASS. Gate A and Gate B evidence remains retained; real-install, unattended rotation, public distribution and release tagging remain disabled.

## Historical Phase 1 verification (retained)

- `cargo check --workspace --locked`: PASS.
- `cargo test --workspace --locked`: **192 passed, 0 failed, 0 ignored**; the previously accepted 183-test baseline remains included; log SHA-256 `8890d403e792d72c1ccf224db5ae3675b9be53b76b18c2aa3dce45fced8d7995`.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: PASS.
- Ordinary release GUI SHA-256: `5160179250c2a5f3ae16f1bf75cc1ed7e7cb4e4d7be90841766b109643899bf0`.
- Ordinary release CLI SHA-256: `4397eeba2feb79a65fc000bb32d8becb4cda40e4d961c9ac53a87f52bfef1dbd`.
- Integration release GUI SHA-256: `e7caf3f9760aee03f22e927b21674f2f7ee18e3ee8b056788174deda803a7653`; packaging guard: REJECTED.
- Integration release CLI SHA-256: `bf80d72db3ed369ef0b5fe7682be172802925268ae6ba7a63dee8d769eb04ac0`; packaging guard: REJECTED.
- Ordinary packaging guards: PASS for both ordinary release executables.
- Source snapshot `gate-c-source-snapshot.tar` SHA-256: `f99ddb00f9d6692d93d35b33909d958bf11b9067989679a14300ba61985535cc`; no private keys or integration binaries present. Extracted-snapshot `cargo check --workspace --locked` passed; verification log SHA-256 `4cf86278c1e6d659943a46a3d7e3da429ac15be90f0f17742e24ef85228e7d3e`.
- Source identity: HEAD `1de6e8a8210ed629e5b8a6109731fc1167a83b77`; tracked source diff SHA-256 `45496726db6df50a32833750c744e61b58d693b384c2be6a3cf23d28f57e1d28`; `src/content.rs` SHA-256 `8aedf58cebb83be7d66c08b9460752ec33f397fa26e590594dea04f2271e9b1c`.

These results preserve the 183-test Gate A baseline and are retained as the Phase 1 record. They are superseded for current identity by the Phase 2 record below.

## Current Phase 2 verification (2026-12-04)

- `cargo fmt --all -- --check`: PASS.
- `cargo check --workspace --locked`: PASS.
- `cargo test --workspace --locked`: **195 passed, 0 failed, 0 ignored**; authoritative final log SHA-256 `86de84ed23e700c8b5fc6f546f5531f902ff3bbcda7a9a89bde19f06ba6552f1`.
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: PASS.
- Ordinary release build: PASS, one Cargo job.
- Ordinary release CLI SHA-256: `4397eeba2feb79a65fc000bb32d8becb4cda40e4d961c9ac53a87f52bfef1dbd`.
- Ordinary release GUI SHA-256: `29a187c082a771d7ffe470fc2e8660685f23aa62969d31fab1df0fa3cac64fc0`.
- Ordinary release helper SHA-256: `4ee8ca3d70bff1e6919cf93b9543f8f4a16f8ce4f2ece8e5ab2d0432323225bc`.
- Integration release CLI SHA-256: `bf80d72db3ed369ef0b5fe7682be172802925268ae6ba7a63dee8d769eb04ac0`.
- Integration release GUI SHA-256: `5f51de25fea5b67b4489a1842131ee36cdf94081869999e0027406cfd1c62a99`.
- Integration release helper SHA-256: `fe456f99c899c5a23baf99fe1c10a9ee0f2b4179d717580f8361acf012e65ef5`.
- Packaging guard: ordinary CLI/GUI/helper accepted; integration CLI/GUI rejected as required. The helper itself has no fault hooks.
- System dependencies observed: Glycin 2.2.6-2, glycin-gtk4 2.2.6-2, Bubblewrap 0.13.1-1.
- Host helper smoke: valid PNG, JPEG and static WebP decoded to validated 16x16 premultiplied-RGBA output; unsupported extension and truncated input rejected. Evidence: `preview-helper-smoke-20261204.json`.
- Source snapshot: `gate-c-source-snapshot.tar`, SHA-256 `143baa455d023640c2ffa82bce8e6876124db1f13d0c11d5b666718d6da019ed`; it includes the corrupt-cache regression; the current extracted snapshot passed `cargo check --workspace --locked` in a separate target.
- Current tracked diff SHA-256 excluding validation: `fdb217ffd4cb257a1541e9420bc7cd7216f88529d4a226127e988386c373bb4e`.
- Current HEAD remains `1de6e8a8210ed629e5b8a6109731fc1167a83b77`; it is not the complete tested source identity.
- Disposable VM: PASS for current access using the recovered overlay with `snapshot=on`; native Hyprland/Wayland and SSH/QMP were verified. GUI Library synthetic preview PASS and actual BWRAP/Glycin namespace observation are recorded. Waybar is absent in the overlay. Filesystem/network/session-bus sentinels, Discover/cancellation stress and GUI performance remain open.

Gate C remains **PARTIAL**. The implementation boundary, a real Library GUI preview and namespace observation are positive, but the complete sentinel matrix, cache integration cases, remaining image cases and performance measurements remain open.

## Phase 3 enforcement and adversarial validation (2026-12-04)

The helper trust boundary was tightened and regression-tested. `ricekit-preview` is now selected only beside the current executable from a regular, executable, non-group-writable file with trusted ownership and non-writable trusted ancestors; symlinks and unsafe helper locations fail closed. Launches clear inherited environment variables, fix system config/data paths, use `/` as the working directory and close non-standard inherited descriptors. Bubblewrap is checked as a root-owned system executable. Parent protocol capture is bounded before RKP1 parsing.

Current full workspace result after these corrections: **198 passed, 0 failed, 0 ignored**. Ordinary release packaging passed; integration CLI/GUI packaging was rejected as required. Updated ordinary hashes are recorded in `gate-results.json` and `revision.txt`.

The actual owned helper-to-loader chain in the disposable snapshot VM showed distinct mount/network/user namespaces, hidden private and session-bus sentinels, rejected outside-root writes, an empty loader route and inherited resource limits. This is meaningful process-specific evidence, but ISO-03 endpoint access, desktop IPC, explicit inherited-FD sentinel, missing-sandbox runtime behavior and complete loader-side diagnostic probes are still incomplete. The adversarial image matrix added oversized-input, dimension, animated-WebP/APNG and large-allocation results; the large-allocation case ended with zero output and a controlled resource failure, not a clean graceful PASS.

Library and Discover were revalidated with the corrected ordinary GUI: valid synthetic preview rendered, invalid/missing previews remained placeholders, the private cache was populated, and the GUI stayed alive. Cancellation, scroll stress, two-GUI cache concurrency, cache-hit binding and running-GUI corrupt-cache recovery remain open. Performance PSS/peak-memory and the remaining archive, ENOSPC, TOCTOU and execution-boundary matrices also remain open.

## Phase 3B targeted closure observations (2026-12-04)

The no-helper case was executed with the valid thumbnail cache entry present. A fresh GUI using the ordinary binary without a sibling helper displayed `No preview` and remained alive, confirming that a cached entry does not bypass the helper-availability policy. A running ordinary GUI discarded a corrupt cache record and regenerated `RPC1` through the real Refresh control. Two independent ordinary GUIs then activated Refresh concurrently against one corrupt record; both completed, the shared cache ended as a valid 1,052-byte `RPC1` record and both windows remained alive. The controlled Bubblewrap profile reached the outer guest endpoint but blocked the isolated endpoint, private sentinel and session bus. A direct profile probe retained an inherited descriptor; this remains separate from the production helper's `pre_exec` descriptor-closing path because the short-lived real loader could not be stopped in time for the same probe. Two real helpers decoded a valid 512x512 PNG concurrently, both completed successfully, and aggregate process-tree PSS was sampled. These are targeted positive observations, not completion of the remaining actual-loader, GUI cancellation or performance requirements.

Evidence: `preview-isolation-tests.json`, `preview-resource-tests.json`, `preview-cache-tests.json`, `gui-preview-phase3-20261204.json`, `gatec-phase3-bwrap-controls.txt`, `gatec-phase3-sentinel-probe.txt`, `gatec-phase3-resource-probe.txt`, `screenshots/phase3-no-helper-cache-present.png`, and `screenshots/phase3-cache-corrupt-recovered.png`. Gate C remains **PARTIAL**.

## Phase 3C targeted preview closure (2026-12-04)

The current workspace suite contains 199 passing tests. The production helper launch-boundary FD regression passed, and ordinary release packaging accepted the current CLI, GUI and helper while the isolated integration CLI/GUI were rejected. Single-GUI navigation, normal close and rapid-scroll cancellation observations were executed through QMP input and independently verified with process/cache state; the corrected GUI now cancels preview workers on Library exit and close. Two-GUI cancellation/reaping remains open.

The actual GUI large-allocation path stayed alive and did not publish an oversized cache record, then regenerated a valid cache after fixture restoration. The retained helper resource failure still prevents a clean graceful-resource PASS. The sandbox-unavailable condition was exercised by reversible removal of Bubblewrap in the disposable overlay; the GUI stayed alive and published no cache record, but the screenshot was not a card-level placeholder assertion. The direct short-lived Glycin-loader endpoint/IPC/FD probes remain open. Gate C remains **PARTIAL**.

Evidence: `preview-phase3c-fd-boundary.json`, `preview-phase3c-cancellation.json`, `preview-phase3c-sandbox-unavailable.json`, `preview-phase3c-large-allocation.json`, `gatec-phase3c-packaging-ordinary-current.txt`, `gatec-phase3c-packaging-integration-current.txt`.

Gate C remains **PARTIAL**. No Gate D work, public distribution or release tag was started.

## Phase 4 archive and filesystem security (2026-12-04)

The Phase 4 implementation added streamed compressed-byte enforcement and bounded archive entry/directory accounting. Focused archive tests passed for the 20,001-entry limit, excessive depth, truncation and PAX path escape. The compressed-reader over-limit boundary also passed without allocating the sparse input. The 1 GiB decompressed-expansion fixture, interruption extraction, isolated ENOSPC and publication-failure fixtures remain `NOT_EXECUTED`.

Package export now rejects stored-package symlinks and unsupported file types before copying. The deterministic source-replacement test kept the operation contained and preserved an outside sentinel. Four concurrent thumbnail publications produced complete cache records under the production cache lock. The local CLI execution-boundary test did not trigger a harmless configuration sentinel during import, information inspection or verification.

The historical Phase 4 workspace result was **208 passed, 0 failed, 0 ignored**. Current Phase 4B evidence is recorded in the section below; the historical focused log is `phase4-focused-current.txt` (SHA-256 `18cff5396b9f11c63cac1179c38cb5c1eefb2f53456fbd17391bd00503bbe7cf`), and the historical full regression log is `phase4-regression-full.txt` (SHA-256 `fb049cd3cba922fb4a519c4622fa477cd02113fc4a3a4fd9ae03671a1ddd43dc`). The historical reproducible Phase 4 source snapshot is `gate-c-phase4-source-snapshot.tar` (SHA-256 `43fa4a93f926bb71e99d9d118dbfb2dfe1a1f837ffe09c456544e72495e07c44`) and its extracted workspace check passed.

These results do not promote Gate C. Descriptor-relative TOCTOU containment, deterministic publication interruption, ENOSPC, remaining remote/download/GUI execution-boundary cases, short-lived actual-loader probes and complete performance/resource measurements remain open. The recovered VM was stopped during this batch; no guest deployment or guest filesystem result is claimed.

## Phase 4B filesystem and archive security (2026-12-04)

Phase 4B added and verified Linux descriptor-relative no-follow handling for the exercised package-copy and archive-entry paths, including rejection of a symlinked parent before outside creation. The local source-replacement fixture remains qualified: it validates containment and registry consistency for an unconfirmed local source, but does not silently substitute that source for an authenticated expected content digest.

The exact production archive expansion boundary passed: 1 GiB is accepted and 1 GiB plus one byte is rejected. Isolated private-tmpfs ENOSPC tests passed for archive extraction, library staging, cache publication and registry persistence; the last case was repaired and rerun idempotently. Two deterministic library publication interruptions also passed recovery and idempotence. Archive-extraction interruption and archive-specific publication failure remain open.

The current complete workspace execution is **218 passed, 0 failed, 0 ignored** (`phase4b-regression-final.txt`, SHA-256 `b66c04d19f12dca91a83a7b08ca0e01a7031f9dc1e26c5bae0dac3f50a8b5813`). Format, `cargo check` and Clippy pass. The ordinary release packaging guard passes; integration CLI/GUI are rejected as required. The isolated source snapshot rebuild passes (`gate-c-phase4b-source-snapshot-20261204.tar`, SHA-256 `3d5c266219c16edcc597e1725eea6f88689150ed18a450905e654ab3e56132ff`; check log SHA-256 `6d360b19c976db1eb044567ffeb6cd44284d58b48cf620ff396f1d5542c02d0b`).

Gate C remains **PARTIAL**. Remote/download/GUI execution sentinels, actual-loader endpoint/IPC/FD probes, decoder timeout/resource-failure acceptance, two-GUI cancellation, archive interruption and complete performance/resource measurements remain unexecuted or incomplete. No Gate D work was started.

## Phase 5 final security validation (2026-12-04)

The current workspace execution contains **221 passed, 0 failed, 0 ignored**
tests. New local evidence closes three bounded cases without overstating the
remaining matrix:

- `ARC-14`: actual checkpointed interruption during archive extraction left
  partial staging, ordinary cleanup removed it, and retry import plus verify
  succeeded.
- `LIB-PUB-FAIL-01`: package-file publication failed at the real destination
  rename under an isolated permission fault; the prior version and registry
  remained intact, and retry succeeded.
- `RES-11`: the controlled preview decoder boundary terminated an active
  process group within the configured deadline and left no process after
  cleanup. The actual Glycin-loader timeout remains open.

Ordinary release CLI, GUI and preview-helper binaries were rebuilt. Ordinary
packaging was accepted; integration CLI/GUI packaging was rejected as
required, and the integration helper contained no fault hooks. The current
source snapshot has 765 entries and rebuilds with an isolated workspace
`cargo check`.

The current disposable VM was not started in this batch. Therefore remote,
download, dedicated GUI execution-boundary sentinels, actual-loader endpoint /
IPC / FD probes, two-GUI cancellation, and guest performance measurements are
not current PASS results. Archive-specific publication failure, exhaustive
all-path TOCTOU race injection and graceful real-decoder resource-failure
acceptance also remain open. Gate C is **PARTIAL** and Gate D remains
**SKIPPED / NOT STARTED**.

## Phase 5H current acceptance record (2026-12-06)

Current source and executable identities, test logs, snapshot reconstruction,
virtualization measurements and finite filesystem regressions are indexed in
`phase5h-virtualization-toctou.json`. The current workspace suite passed 232
tests with zero failures; formatting, Clippy, ordinary release packaging and
integration-binary rejection also passed.

The current GUI run positively verified search, favorite toggle/restore,
refresh, navigation, review construction and QMP scrolling with the ordinary
release binary. A mismatched legacy configuration was rejected without
desktop mutation. Native chooser selection and several additional positive
workflow assertions were not qualified in this batch and remain explicitly
open rather than being inferred from historical evidence.

The virtualized model showed bounded visible-card binding across the requested
corpora, but repeated PSS and first-frame measurements were not stable enough
for a performance PASS. Parent-substitution coverage is PASS only within the
finite descriptor-relative corpus; exhaustive publication races remain open.
The decoder diagnostic remains BLOCKED because no trusted active-loader
observation barrier was available. No diagnostic package, host change,
security-policy weakening, original QCOW2 modification or public/integration
binary distribution was performed. Gate C remains **PARTIAL**; Gate D is not
started.

## Phase 5I authorized diagnostic update (2026-12-06)

The authorized diagnostic package was limited to `strace 7.3-1` inside the
existing QEMU snapshot overlay. One pre-armed observation captured the
production preview helper through `/usr/bin/bwrap` to `glycin-image-rs`,
including namespace clone flags, seccomp setup, descriptor handling and
descendant cleanup. The ordinary untraced control matched the successful
preview result. The trace exposed a Bubblewrap `RLIMIT_AS` warning, so no
effective-limit equivalence is claimed.

The observer does not supply a trusted active-loader barrier. Direct isolation
sentinels, the production decoder deadline and simultaneous two-GUI
cancellation remain **PARTIAL/BLOCKED**. No GDB, perf or bpftrace was
installed; no host or production security policy was modified.

The current ordinary GUI was also measured separately from the instrumented
integration GUI across all requested profiles. Ordinary timing hooks are
absent by design, and the raw PSS/RSS/readiness records are retained without
being conflated with integration bind counts. Gate C remains **PARTIAL** and
Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5G targeted integrity, virtualization and decoder diagnostics (2026-12-05)

Phase 5G added a bounded authenticated archive snapshot. The snapshot is
created while hashing the downloaded archive, is limited by the existing
512 MiB compressed-stream policy, and remains alive until extraction completes.
The new same-inode regression mutates the original pathname after
authentication and verifies extraction of the original authenticated bytes.
No unauthorized bytes were published in the covered same-inode or path-
replacement cases. Same-user mutation before snapshot completion can still
cause authentication failure or denial of service; that limitation is
documented rather than overstated.

The finite publication boundary was tightened without weakening ordinary
security: package directories use descriptor-relative `rename_directory_atomic`
with `RENAME_NOREPLACE`, archive files use `create_new_file_no_follow`, and
thumbnail lock creation rejects final symlinks with `O_NOFOLLOW`. The new
symlinked-parent regression passed. An exhaustive post-check parent-substitution
corpus was not run, so TOCTOU remains PARTIAL.

The recovered overlay was started safely, current ordinary and integration
release binaries were deployed to separate persistent validation directories,
and the VM was stopped through its owned QMP channel. A valid 1,000-package
synthetic corpus was imported only; final state had no active rice, zero
managed files, no pending transaction and no recovery requirement. The
integration GUI loaded 1,015 records and produced 129 initial card bindings
with 211,176 kB sampled PSS. This verifies the targeted `GridView` visible-card
materialization behavior, but not the 80 MiB/500 ms targets or a complete
performance matrix. Ordinary release timing instrumentation remained absent.

The decoder observer feasibility attempt is BLOCKED: the VM exposed only
`nsenter` among the checked observer tools, and no trusted active-loader barrier
could be established. No production isolation was changed, and no diagnostic
component entered a distributed binary. Native loader equivalence, actual
Glycin deadline termination and qualifying two-GUI cancellation remain open.

Current structured evidence is `phase5g-integrity-performance.json`.
Gate C remains **PARTIAL** and Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5F integrity closure and performance diagnosis (2026-12-05)

The remote download path now binds extraction to an authenticated file
descriptor. After the existing `package_verified` checkpoint,
`open_verified_archive` rechecks the expected SHA-256 and exact size, rewinds
the descriptor, and passes that descriptor directly to extraction. The
regression `remote::archive::tests::rejects_authenticated_archive_replacement`
replaces a same-size archive with different bytes and verifies explicit
rejection plus an unchanged outside sentinel. The local directory-import source
replacement test remains containment-only and is not represented as
authenticated provenance. This closes FS-04 for the defined remote archive
identity boundary with scope; exhaustive post-check parent races remain open.

Publication evidence is finite and scoped: package-copy, archive-entry, export
preflight, package publication/repair, archive publication, ENOSPC and
interruption paths were rerun or retained. The report does not claim that those
deterministic cases prove every possible parent substitution race.

EXEC-01 through EXEC-06 are reported independently from ISO: local import,
signed integration Discover/download, ordinary HTTPS fail-closed behavior,
bounded preview, manifest inspection and package verification are recorded in
`execution-boundary-tests.json`. The loopback transport remains integration-only
and is not TLS or Gate D evidence. Direct Glycin loader sentinels remain open.

The 1,000-record workload received a source-supported bottleneck diagnosis in
`performance-bottleneck-analysis.md`: the GUI constructs every record card in a
FlowBox and the current measurements include 7,850--8,269 ms AT-SPI readiness,
7,964--10,534 ms exact-search interactions and 403,014 kB post-import PSS.
Core search, widget construction, first visible frame, scroll, cache eviction,
two-GUI aggregate footprint and Glycin peak memory were not separately
measured, so performance remains PARTIAL.

`decoder-observation-proposal.md` records the source-level trusted observation
plan for Glycin 2.2.6/Bubblewrap 0.13.1. No second short-lived diagnostic
mechanism was implemented, production isolation was not weakened, and the
native Glycin deadline and qualifying two-GUI cancellation remain blocked or
partial under the existing matrix.

The Phase 5F full workspace run is **226 passed, 0 failed, 0 ignored** in
`phase5f-regression-full.txt`. Ordinary release binaries were rebuilt and
accepted by the packaging guard; integration CLI/GUI binaries were rejected as
required. The current source snapshot contains 184 files, excludes validation
credentials/private signing material/integration binaries, and passed isolated
workspace `cargo check` after extraction.

## Phase 5B native runtime validation (2026-12-04)

The recovered disposable overlay was started with `snapshot=on` and the
original QCOW2 remained untouched. Current ordinary binaries were deployed
under `/home/tester/ricekit-validation/bin/ordinary/`; current integration
debug binaries were kept separate. Native Hyprland 0.57.2, Wayland `wayland-1`,
SSH and AT-SPI were verified. Waybar was absent in this overlay and is recorded
as an environmental observation, not a decoder result.

The actual ordinary GUI imported and verified a new package containing a valid
`preview.webp`; the Library card rendered without `No preview`, and a valid
cache state was restored after adversarial testing. The integration GUI
performed a real signed Discover refresh and Download review against the
VM-local `gatea-validation` loopback fixture, confirmed the download, and the
package verified afterward. These remote results are integration-only evidence;
ordinary HTTPS/TLS behavior was not weakened and Gate D remains closed.

The actual ordinary GUI received a bounded 5001x5001 WebP. It stayed alive,
showed `No preview`, published no oversized cache record, and recovered a valid
preview after the fixture was restored. A direct ordinary helper invocation
through the real Glycin/Bubblewrap path returned zero output with a Glycin
allocation error before the five-second deadline; this is contained failure
evidence, not an actual decoder-timeout PASS. The controlled process-group
deadline regression remains separately PASS. Two ordinary GUI instances were
also exercised: a focused GUI was closed by QMP Ctrl+Q while its preview
descendants were present, the other GUI remained alive, and the helper,
Bubblewrap and Glycin descendants disappeared. Two independent active decoder
requests were not proven in the same sample window, so the full two-GUI
cancellation requirement remains open.

The current actual-loader process chain and namespace evidence remains useful,
but direct loader endpoint, desktop-IPC and arbitrary-FD probes were not closed
because the loader is short-lived. Archive-specific publication failure,
exhaustive all-path TOCTOU injection, complete resource-failure acceptance and
the 1,000-record performance run remain open.

Evidence: `gatec-phase5b-native-runtime.json`,
`preview-isolation-tests.json`, `preview-resource-tests.json`,
`preview-cancellation-tests.json`, `execution-boundary-tests.json`,
`archive-interruption-tests.json`, `filesystem-security-report.md` and
`content-performance-report.md`. Gate C remains **PARTIAL**; Gate D remains
**SKIPPED / NOT STARTED**.

## Phase 5C targeted native-runtime closure (2026-12-05)

The ordinary release helper was exercised against a deterministic 4096x4096
lossless WebP in the disposable snapshot-overlay VM. A live process capture
showed the production `ricekit-preview` process, Bubblewrap, the nested
Bubblewrap process and `glycin-image-rs`. The inner loader had distinct mount,
network, PID, user, IPC, UTS and cgroup namespaces, an empty route table,
`HOME=/tmp-home`, `--clearenv`, `--seccomp 10`, and the production resource
limits. Evidence hashes are recorded in
`gatec-phase5c-native-closure.json`. This closes a deterministic process-chain
observation, not the direct short-lived loader endpoint, desktop-IPC or
arbitrary-FD probes.

The same adversarial fixture was imported into two disposable library entries.
The ordinary GUI rendered `No preview` for both cards and remained alive; the
direct helper returned zero protocol output with a Glycin resource/I/O error,
and the private cache retained only the prior valid record and lock. This is a
contained resource-failure observation. It does not prove the actual Glycin
five-second timeout or graceful decoder-resource acceptance.

Two independent ordinary GUI processes were active. One GUI produced two live
preview-helper chains and the other produced two live chains in a separate
observation; the native close path and descendant cleanup remain covered by
the retained Phase 5B evidence. The new capture did not prove one active
decoder owned by each GUI in the same sample window, so two-GUI cancellation
remains **PARTIAL** and no completion is inferred.

The archive-file publication boundary now has a deterministic focused
regression: a permission failure at the real archive destination left no
partial archive, preserved the source, and a retry succeeded. This is recorded
by `tests/phase5_publication.rs` and is distinct from the earlier package-file
publication test.

The updated reproducible source snapshot is
`gate-c-phase5-source-snapshot-20261205.tar` (SHA-256
`7bfb8b73ddc2db157daaa819a5e7fd638ccf14b985ced4bc712651adac53a101`). It
contains `src/core/confirmation.rs` and the new focused regression; extraction
and isolated `cargo check --workspace --locked` passed. The current complete
workspace run is **222 passed, 0 failed, 0 ignored**. Ordinary packaging
guards passed; integration CLI/GUI guards were rejected as required. Gate C
remains **PARTIAL** because the direct loader probes, actual Glycin timeout,
qualifying two-GUI overlap/cancellation, complete remote/GUI execution
sentinels, exhaustive publication race coverage and the full performance
matrix remain open. Gate D remains **SKIPPED / NOT STARTED**.

## Deterministic acceptance reconciliation (2026-12-05)

The finite current acceptance matrix is recorded in
`gatec-acceptance-blockers-20261205.md`. It supersedes contradictory older
descriptions of archive publication status while preserving those older records
as historical evidence.

The archive interruption and archive-file publication requirements are now
current PASS results. The remaining Gate C blockers are narrower and explicit:
direct actual-loader endpoint/IPC/FD equivalence, an actual Glycin deadline
and graceful resource-failure result, synchronized two-GUI cancellation,
authenticated content identity during source replacement, exhaustive
publication race injection, the dedicated execution-boundary sentinel matrix,
and the unexecuted performance workload. These items remain PARTIAL or
BLOCKED; no omitted observation is promoted to PASS.

The current decision is **Option A: Gate C PARTIAL**. Option B, disabling
untrusted previews including cached reuse, is not applied without a revised
scope and explicit owner authorization. Gate D remains **SKIPPED / NOT
STARTED**.

## Phase 5D deterministic decoder assessment (2026-12-05)

The authorized snapshot overlay was reopened and the native session was
verified with Hyprland 0.57.2, Bubblewrap 0.13.1 and the deployed Glycin 2.2.6
loader. The production helper source and current ordinary preview executable
were inspected without changing production code.

The deployed Glycin C API exposes the sandbox selector but no trusted pause,
barrier or diagnostic-loader configuration. The real `glycin-image-rs` process
is short-lived; the VM has no GDB, strace or bpftrace observer. Adding a pause
controlled by package content, replacing the system loader, or changing the
production environment would not demonstrate the production boundary and was
not done. The existing process-chain, namespace, route, HOME, seccomp, limit
and production `close_range` observations remain valid, but direct actual-loader
endpoint, desktop-IPC and arbitrary-FD probes remain **BLOCKED**.

Consequently the production deadline remains **PARTIAL**: the helper process
group deadline regression is PASS, but an actual Glycin operation held beyond
five seconds was not demonstrated. Two-GUI cancellation remains **BLOCKED** for
the qualifying requirement because no same-instant, per-GUI active decoder
barrier was available; prior single-GUI cleanup and GUI-B-close/GUI-A-survival
evidence is preserved.

No product defect was demonstrated and no diagnostic component was added to
distributed binaries. Full details and hashes are in
`gatec-phase5d-diagnostic-assessment-20261205.json`. Gate C remains
**PARTIAL** and Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5E independent blocker closure (2026-12-05)

The package-publication ENOSPC boundary is now covered by
`tests/phase4_enospc.rs::isolated_package_publication_reports_enospc`. A
private 4 MiB tmpfs was exhausted only after the candidate package had been
atomically renamed into the library and while durable registry publication was
pending. The prior version remained valid, the candidate had no registry
record, normal repair registered the complete package idempotently, and a later
version published and verified successfully. This is a PASS for the defined
package-publication transaction boundary; it is not a claim that `rename(2)`
itself failed with ENOSPC. The focused log is
`phase5e-package-publication-enospc.txt` (SHA-256
`3e5ab28b9e3e675f47faaa74218c826880aeec91d81386158c5ea1f7742d7dc2`).

The export destination received a minimal containment correction: the library
now rejects pre-existing symlink ancestors before creating the user-selected
export tree. A permanent regression leaves the outside directory unchanged.
This closes the deterministic pre-existing-link case only; it does not promote
an exhaustive race claim.

The current isolated execution-boundary sentinel evidence is
`phase5e-execution-sentinels.json` (`PASS_WITH_SCOPE`). The integration GUI
performed a real signed loopback Discover download and verification of
`gatec-execution-sentinel@1.0.0`; the harmless execution marker remained
absent. The ordinary release rejected the same loopback URL with the expected
HTTPS-only error. This is integration-only evidence and does not establish
TLS or Gate D acceptance. The direct actual-loader sentinel matrix remains
open.

The current ordinary-release performance record is
`phase5e-performance.json` (`PARTIAL`). The disposable VM measured 7,850--8,269
ms AT-SPI readiness, 185,282--192,819 kB idle PSS, exact searches over a
1,000-record synthetic library, 403,014 kB post-import PSS and a 14,824,240
byte installed Glycin-loader footprint. The stated readiness and idle-memory
targets were not met; cache eviction, scroll latency, complete two-GUI
aggregate footprint and actual Glycin peak memory remain unmeasured.

The current full workspace regression is **224 passed, 0 failed, 0 ignored**
(`phase5e-regression-full.txt`, SHA-256
`d4d079aa8d3c2feecbb6090590205297ab7527277ffe980c491f1b7ac2d683ce`). Format
and Clippy pass. The final source snapshot is
`gate-c-phase5e-source-snapshot-20261205.tar` (SHA-256
`cfa0fb3d6f0a3c4c0ca188cea04e256910f0e26fc0b6051bde5db6bbaa55dffa`, 184
entries) and its isolated workspace check passed. Loader equivalence, the
actual Glycin deadline, qualifying two-GUI cancellation, authenticated source
identity, exhaustive publication races and the remaining performance matrix
remain open. Gate C remains **PARTIAL** and Gate D remains
**SKIPPED / NOT STARTED**.

## Phase 5J resource-limit diagnosis (2026-12-06)

The resource warning was resolved at the syscall and source level. In the
current ordinary preview run, RiceKit's helper sets equal soft/hard limits of
256 MiB address space, 6 seconds CPU, 160 MiB file size and 64 descriptors;
each helper call returns success. The subsequent Glycin sandbox-launch child
reads `/proc/meminfo` and requests 1,090,168,422 bytes for both soft and hard
`RLIMIT_AS` values immediately before `execve("/usr/bin/bwrap")`. The kernel
returns `EPERM` and the existing chain continues to produce a valid preview.

Published Glycin source confirms this is its Bubblewrap `pre_exec` memory-limit
path. The request attempts to raise a hard limit already lowered by RiceKit,
so the rejection is expected for an unprivileged process. It does not raise or
remove RiceKit's limit and does not demonstrate a RiceKit resource-policy
defect. No production source correction or rebuild was made. Direct live
loader limits were not dumped, so the inherited-limit conclusion remains
scoped evidence rather than a complete active-loader equivalence proof.

Structured evidence: `phase5j-resource-limits-20261206.json`. Raw evidence:
`decoder-strace-resource-20261206/` and `gatec-strace-resource.tar`.
Gate C remains **PARTIAL**: loader equivalence, actual Glycin deadline,
graceful decoder resource failure and qualifying two-GUI cancellation are not
closed. Gate D remains **SKIPPED / NOT STARTED**.

## Phase 5L deterministic decoder validation (2026-12-06)

The authorized disposable-VM run used a private, protocol-compatible Glycin
loader selected through a private `GLYCIN_DATA_DIR` configuration compiled
only into integration artifacts. The ordinary release control continued to
use `/usr/lib/glycin-loaders/2+/glycin-image-rs`; no ordinary selector,
system-loader replacement or host package installation was introduced.

The private loader reached the production RiceKit Glycin/Bubblewrap boundary.
The observed common controls and limits were useful evidence, and harmless
probes were contained: private-file, network, session-bus and unrelated-FD
access were rejected. A write marker created inside the loader namespace did
not persist outside it. Because the diagnostic executable and private bind
are themselves differences, this is **PARTIAL** equivalence evidence rather
than ordinary-loader proof.

The integration-only production preview driver demonstrated the existing
five-second deadline with an active diagnostic decode: `Timeout` at about
5.136 s, helper/descendant kill and reap, no cache publication, and a valid
follow-up decode. This is **PASS_WITH_SCOPE** for the RiceKit helper boundary;
ordinary `glycin-image-rs` deadline acceptance remains open.

Two worker requests were observed simultaneously. Cancelling A produced
`Cancelled`, B completed successfully, and no descendants remained. The
mandatory two-GUI criterion remains **BLOCKED** because the two visible GUI
instances were not reliably addressable through the guest accessibility/input
session, so one active decoder owned by each GUI was not proven. No product
defect was demonstrated. Gate C remains **PARTIAL**; Gate D remains
**SKIPPED / NOT STARTED**.

Structured result: `gatec-phase5l-diagnostic-validation-20261206.json`.
Raw evidence: `evidence/phase5l-20261206/`.

## Phase 5N two-GUI acceptance closure attempt (2026-12-06)

The private loader was re-used without source changes or additional packages.
Both integration GUIs were relaunched without the invalid `GTK_A11Y=atspi`
setting and registered independently in the real AT-SPI bus. PID and Hyprland
window ownership were distinct. A qualifying active observation then showed
one `ricekit-preview` and one diagnostic Bubblewrap/loader tree owned by each
GUI at the same timestamp. This closes the previous ownership-observation
limitation, but not cancellation.

The actual `Open Overview` navigation was attempted on GUI A while both trees
were active. It produced no definitive cancellation result; Hyprland emitted
two `Application Not Responding` dialogs and the required A-cancelled/B-success
outcome was not established. The run is therefore **BLOCKED**, with zero of
the required three two-GUI repetitions counted. No product defect is claimed
from this integration-only attempt. Raw records are in
`evidence/phase5n-20261206/phase5n-two-gui-r5/` and the archive
`evidence/phase5n-two-gui-20261206.tar` (SHA-256
`bb048970b06df2fe1b26556d2d329c93e62155c7df78305dff98b39b16256658`).

The diagnostic resource boundary remains **PASS_WITH_SCOPE** for the retained
5.136-second RiceKit helper deadline, descendant cleanup, no invalid cache
publication and valid follow-up. Ordinary `glycin-image-rs` deadline
equivalence, complete GUI aggregate resource measurement and three qualifying
two-GUI cancellation repetitions remain open. Gate C remains **PARTIAL**;
Gate D remains **SKIPPED / NOT STARTED**.
