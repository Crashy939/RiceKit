# RiceKit v0.6.2 — Gate C Content Performance

Status: partial; host helper smoke timing is available, but acceptance measurements require the disposable graphical environment.

The release helper decoded the three 16x16 synthetic formats in 14.87ms (PNG), 15.18ms (JPEG) and 15.92ms (static WebP) in isolated single-process host smoke runs. These are not GUI latency or peak-memory measurements and no performance target is claimed from them.

The following measurements remain required: cold and warm GUI startup, idle GUI PSS, decoder peak memory, concurrent thumbnails, cache memory/disk usage, 1,000-record browsing, scrolling with thumbnails, cancellation responsiveness and installed sandbox runtime footprint. Measurements must be taken with the disposable validation environment and must not run concurrently with expensive host compilation. An initial QEMU attempt stopped at GRUB, but the later snapshot-overlay VM booted and supplied the helper/loader namespace observation; GUI/PSS and peak-memory measurements are still open.

## Phase 3 observation

The updated ordinary GUI completed valid preview rendering in both Library and Discover and remained responsive enough for bounded AT-SPI probing. At the initial Phase 3 checkpoint, no qualifying PSS/peak-memory or concurrent-thumbnail measurement had been completed. Phase 3B adds initial idle-PSS, two-helper peak-tree and cache-size observations below; cold/warm GUI latency, full descendant sampling and the remaining performance targets are still open. The adversarial 5001x5001 and 4096x4096 fixtures produced zero output and loader resource failures; these are safety observations, not performance acceptance.

## Phase 3B measurements (2026-12-04)

The disposable guest supplied idle GUI PSS samples of 168,376 kB (PID 578), 165,468 kB (PID 64786) and 164,908 kB (PID 65090). Two concurrent real helper processes decoding a valid 512x512 PNG both returned status 0 with 1,048,608-byte output; the sampled aggregate process-tree PSS peak was 10,841 kB, with per-tree peaks of 4,266 kB and 6,575 kB. The cache root was mode 0700 and contained 1,052 bytes in this observation. The result does not establish cold/warm GUI latency, full descendant peak capture, two-GUI aggregate footprint, scroll/cancellation latency, 1,000-record browsing or installed sandbox footprint, so the performance section remains partial.

## Phase 3C measurements and limits (2026-12-04)

The current ordinary GUI hash is `db1a7ab77a93ff3b3cbd1fecc123e29f1c25ca8a349baa2e4e3d6af3ee0bcf8a`. The 5001x5001 WebP GUI observation covered a bounded sample window rather than a benchmark: the GUI stayed alive, no oversized cache record was published, the fixture was restored, and a subsequent valid refresh produced a 1,052-byte RPC1 cache record. Exact cold/warm GUI latency and full descendant PSS were not measured in this batch and no performance target is claimed. The single-GUI navigation/close/scroll observations provide safety evidence only; the two-GUI aggregate cancellation and full performance matrix remain partial. Evidence: `preview-phase3c-large-allocation.json`, `preview-phase3c-cancellation.json`.

## Phase 5 status (2026-12-04)

No new GUI or Wayland performance measurements were executed because the
disposable VM was stopped and SSH port 2222 was unavailable. The retained
helper timings, guest PSS samples and concurrent-helper observations remain
historical/partial evidence; no cold/warm GUI, two-GUI aggregate, full
descendant or cache-browsing target is claimed from them.

The current source adds one controlled decoder-boundary test: an active helper
process group was terminated within the 5-second deadline and was absent after
cleanup. This is a safety-boundary result, not a performance measurement and
not evidence of an actual Glycin-loader timeout. Evidence is recorded in
`preview-resource-tests.json` as `RES-11`.

## Phase 5B native guest measurements (2026-12-04)

The current ordinary release sizes were 6,030,720 bytes for `ricectl`,
4,757,344 bytes for `ricekit` and 320,952 bytes for `ricekit-preview`. The
CLI and GUI size targets therefore passed. A fresh ordinary GUI reached the
AT-SPI readiness sentinel in 6,081 ms and a second run in 6,101 ms. These
figures include the disposable VM and AT-SPI readiness path; they do not claim
intrinsic GTK startup latency and do not meet the 500 ms warm-readiness target.

The measured idle GUI PSS was 192,573 kB, above the practical 80 MiB target.
The private preview cache contained 32 bytes of valid protocol data plus its
lock during the final observation. A valid 36-byte helper protocol response
was produced after restoring the adversarial fixture. The retained two-helper
observation measured 10,841 kB aggregate process-tree PSS, but full descendant
sampling was not repeated in Phase 5B.

The 1,000-record browsing/search workload, scroll-latency benchmark, complete
two-GUI aggregate footprint and installed sandbox-runtime footprint were not
executed. No performance PASS is inferred for those items. Detailed raw
measurements and the native-runtime status are in
`gatec-phase5b-native-runtime.json`.

## Phase 5C status (2026-12-05)

No new claim is made for the 1,000-record workload, intrinsic cold/warm GUI
latency, complete two-GUI aggregate memory, cache eviction, cancellation
latency or installed sandbox footprint. The current ordinary binary sizes,
guest startup/PSS observations and prior two-helper PSS remain retained. The
4096x4096 adversarial GUI observation is a safety result: the GUI stayed alive
with `No preview` and no oversized cache record, but it is not a performance
benchmark. See `gatec-phase5c-native-closure.json`.

## Phase 5E current ordinary-release measurements (2026-12-05)

The current ordinary release GUI was measured in the disposable snapshot VM
with the existing tester Wayland/Hyprland session and the AT-SPI readiness
sentinel. Three sequential readiness runs were 7,850 ms, 8,061 ms and 8,269
ms. Idle GUI PSS samples were 192,819 kB, 185,282 kB and 187,724 kB. These
figures include the actual graphical session and readiness path; the 500 ms
warm-readiness and 80 MiB practical idle-PSS targets are not met.

A synthetic library corpus of exactly 1,000 packages (`perf-0000` through
`perf-0999`) was imported with the ordinary CLI. No package was applied and
the authoritative library count was 1,000. The GUI then returned the exact
`perf-0999` and `perf-0001` records after actual editable search input in
7,964 ms and 10,534 ms respectively. The post-import GUI PSS sample was
403,014 kB. The installed Glycin loader directory occupied 14,824,240 bytes;
the ordinary validation binaries occupied 11,109,848 bytes and the private
preview cache 3,310 bytes.

This run does not claim scroll-latency, cache-eviction, complete two-GUI
aggregate footprint, actual Glycin peak decoder memory or production-loader
deadline performance. The complete structured record is
`phase5e-performance.json`, and the current result remains PARTIAL.

## Phase 5F diagnosis (2026-12-05)

The current ordinary release measurements were separated from source-level
diagnosis. `performance-bottleneck-analysis.md` records the measured values and
the limits of the observation. Source inspection confirms that the Library page
materializes every returned record as a GTK card in a FlowBox, without window
virtualization or lazy card construction. Search toggles visibility across the
existing child set; the measured AT-SPI interaction also includes accessibility
tree traversal and is not an intrinsic core-search timing. Preview worker/timer
fan-out is a source-level risk for records with preview images but was not
exercised by the no-preview synthetic corpus.

The current classification remains PARTIAL. No scroll, cache-eviction,
two-GUI aggregate, or actual Glycin peak-memory result was fabricated, and no
performance redesign was applied in this security-closure batch.

## Phase 5G targeted virtualization (2026-12-05)

A localized GTK4 virtualization change was implemented after the Phase 5F
source diagnosis. The Library page now keeps immutable records in a
`gio::ListStore`, filters and sorts the model, and uses `GridView` list-item
recycling. Card widgets and preview cancellation tokens are created for bound
items and cancelled on unbind; the existing card actions and shared engine
APIs remain in use. No ordinary-release timing hook or preview fallback was
added.

The recovered VM accepted 1,000 new synthetic local imports, producing 1,015
authoritative records without applying a rice. The integration release GUI
loaded all 1,015 model records but emitted 129 initial card-bind events and
remained alive. Its sampled PSS was 211,176 kB. This is positive evidence for
bounded visible-card materialization and a lower memory sample than the
historical pre-change 403,014 kB ordinary GUI sample, but the binaries,
profiles and measurement paths differ, so it is not a controlled performance
PASS.

Post-change 0/100/500 profiles, preview-rich records, scroll latency, cache
eviction and complete two-GUI aggregate memory remain open. The detailed raw
record is `phase5g-integrity-performance.json`; Gate C remains PARTIAL.

## Phase 5H current validation (2026-12-06)

The current integration GUI was measured against 0, 100, 500 and 1,000-record
synthetic libraries, plus a 1,000-record preview-rich profile. Model sizes
matched the requested corpus sizes. Initial visible-card binds were bounded at
0, 100, 129, 129 and 120. The GUI remained responsive during the recorded
search, refresh, navigation and QMP scroll interactions, and stale preview
results are rejected when a recycled card's package/generation key no longer
matches.

PSS varied materially between repeated runs and the populated first-visible
marker was absent from the current logs. Consequently the results are
evidence of bounded binding, not a controlled memory, frame-latency, scroll,
cache-budget or two-GUI performance PASS. The full current measurements are in
`phase5h-virtualization-toctou.json`; raw logs use the `phase5h-current3-`
prefix.

Current ordinary GUI workflow evidence is limited to search, favorite
toggle/restore, refresh, navigation, review construction and QMP scrolling.
The invalid legacy-config fixture was rejected safely. Native chooser
selection, fresh current-binary graphical import, exact-version selection and
positive active-rice identification were not qualified in this batch; no
historical result is relabeled as current evidence.

Gate C remains **PARTIAL**.

## Phase 5I ordinary-release comparison (2026-12-06)

Three stabilized runs per profile were executed with the current ordinary
release GUI, hash
`fba3b4f085b5e7f16fc14e66b989b82db53cd50d3cfdd1ce203c5bf5a63f8ab6`, using
the same isolated 0, 100, 500, 1,000 and 1,000-preview fixture roots as the
integration measurement. AT-SPI readiness and post-stabilization PSS/RSS were
captured independently. The raw records are under
`phase5h-ordinary-current3/`.

The ordinary release has timing hooks compiled out, so model size, resident
card count, bind events and instrumented first-visible-frame timing are not
available from this binary. They are not substituted with integration values.
The combined result remains **PARTIAL**: the current implementation shows
bounded integration bindings, while ordinary memory/readiness measurements
remain variable and do not establish the requested performance target.

## Phase 5J ordinary-release resource profiles (2026-12-06)

The stabilized ordinary-release medians, measured independently from AT-SPI
readiness and first-visible-frame instrumentation, are:

| Synthetic library profile | Median GUI PSS |
| --- | ---: |
| 0 records | 169.4 MiB |
| 100 records | 189.9 MiB |
| 500 records | 194.9 MiB |
| 1,000 records | 196.4 MiB |
| 1,000 records with previews | 197.2 MiB |

The historical pre-virtualization observation was 393.6 MiB. The approximately
50% difference is indicative historical context only, not a controlled causal
benchmark: the binaries, workload, stabilization and measurement path are not
identical. AT-SPI readiness is reported separately from first-visible-frame
latency, and no new GUI architecture change was made in this batch. The
performance acceptance remains **PARTIAL**.
