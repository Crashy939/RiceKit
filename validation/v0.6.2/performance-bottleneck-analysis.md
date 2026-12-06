# Gate C Performance Bottleneck Analysis

Date: 2026-12-05

## Decision

The 1,000-record workload is a measured performance failure against the
current practical targets, not a completed optimization acceptance. The
current evidence identifies the dominant GUI cost as unvirtualized record and
widget materialization, but it does not justify a speculative redesign in this
security-closure batch. Gate C remains PARTIAL.

## Measured observations

The ordinary release GUI was exercised in the disposable Wayland/Hyprland
session. AT-SPI readiness took 7,850 ms, 8,061 ms and 8,269 ms. Idle GUI PSS
was 192,819 kB, 185,282 kB and 187,724 kB. After importing exactly 1,000
synthetic records, the GUI PSS sample was 403,014 kB. Exact searches returned
the expected single records in 7,964 ms (`perf-0999`) and 10,534 ms
(`perf-0001`). The authoritative library count was 1,000 and no package was
applied. These values include the graphical readiness and AT-SPI observation
path; they are not intrinsic GTK timings.

The structured measurement is in `phase5e-performance.json`. No qualifying
scroll-latency, cache-eviction, complete two-GUI aggregate, or actual Glycin
peak-memory measurement was obtained. Those items remain open rather than
being inferred from the measurements above.

## Source-supported bottleneck ranking

1. `library_page` creates a GTK card subtree for every record in the returned
   library list and inserts every card into a `FlowBox`. There is no visible
   window virtualization or lazy card construction. This is confirmed by
   source inspection and is the strongest explanation for the post-import PSS
   increase.
2. Search currently walks the existing child set and toggles visibility for
   every card. The core predicate is therefore O(N), while the measured
   7.9--10.5 second interaction also includes the AT-SPI helper reacquiring and
   traversing a large accessibility tree. The core search duration was not
   independently timed, so the full latency must not be attributed to the
   predicate alone.
3. Cards that have preview paths create a worker and a GTK polling timeout per
   preview task. The synthetic 1,000-record corpus used for the current timing
   did not contain preview images, so this fan-out is a confirmed source-level
   risk but not a measured contributor to the recorded run.
4. Leaving and returning to the Library page removes and reconstructs the page
   and its cards. Repeated search changes do not reconstruct cards, but page
   navigation and sorting can.
5. Repeated registry parsing, filesystem scans, and manifest verification were
   not separately instrumented in this run. They remain hypotheses, not
   findings.

## Required next measurement

Before changing the GUI model, add integration-only timing markers around
`Library::list`, record-to-model conversion, card construction, the first
visible GTK frame, `apply_filters`, and AT-SPI observation. Repeat with zero,
100, 500 and 1,000 records, with and without previews. Measure widget counts,
GUI PSS, scroll latency, cache eviction and two-GUI aggregate PSS separately.
Keep those markers out of ordinary release binaries. This proposal is not a
performance pass and no target is waived.

## Current classification

| Area | Result |
| --- | --- |
| 1,000-record search | PARTIAL: result correctness observed; latency target not met and core/AT-SPI costs are not separated |
| GUI memory | PARTIAL: current PSS is measured and above target; retained-vs-transient allocation is not separated |
| Scroll and virtualization | NOT QUALIFIED |
| Cache eviction and budgets | NOT QUALIFIED |
| Two-GUI aggregate footprint | NOT QUALIFIED |
| Glycin peak decoder memory | NOT QUALIFIED |

## Phase 5G targeted virtualization measurement (2026-12-05)

The previously measured 1,000-record ordinary release run is retained as the
pre-change comparison: it recorded 403,014 kB post-import GUI PSS and was
performed before the Library page was virtualized. The current source replaces
the eager `FlowBox` card tree with a `gio::ListStore` plus GTK4 `GridView` and
`SignalListItemFactory`. The model stores `LibraryRecord` values; visible list
items construct cards on bind and cancel their preview work on unbind. Core
library, filter, sort, favorite, active-state and package identity logic is
unchanged.

In the recovered disposable Wayland/Hyprland VM, a valid synthetic corpus of
1,000 new packages was imported through the ordinary CLI without applying any
package. The integration GUI then loaded 1,015 authoritative records. The
integration-only timing log recorded `Library::list` and filter/model input of
1,015 records, 129 visible card bindings during initial layout, a first-visible
marker 5,617.505 ms after `library_list_start`, and a GUI PSS sample of
211,176 kB. This is a qualifying post-change observation of bounded
visible-card materialization, not an ordinary-release performance PASS. The
timing markers are compiled only for debug/integration builds; the ordinary
release build has the no-op implementation. Raw evidence is
`phase5g-library-timing-1000.log` and `screenshots/phase5g-library-1015.png`.

The requested post-change 0, 100 and 500 record profiles, preview-populated
profile, scroll latency, cache eviction behavior and two-GUI aggregate memory
were not executed. The old 500 ms warm-start and 80 MiB idle-PSS targets remain
unmet or unqualified. No performance PASS is claimed and Gate C remains
PARTIAL.

## Phase 5H current virtualization measurement (2026-12-06)

The current ordinary and integration binaries were rebuilt from the current
source snapshot and deployed separately in the disposable VM. The current
integration GUI loaded 0, 100, 500 and 1,000-record synthetic profiles and
recorded model sizes of 0, 100, 500 and 1,000 respectively. Initial bind counts
were 0, 100, 129, 129 and 120 for the preview-rich 1,000-record profile. These
observations support bounded visible-card materialization and recycled-list
binding, but they do not by themselves establish a memory or latency target.

Three runs per profile recorded PSS in KiB as follows: 0 records
`181191/180832/179240`; 100 records `141756/50087/128146`; 500 records
`53958/44235/130372`; 1,000 records `54404/47095/113436`; and 1,000 records
with previews `46060/43847/47129`. The first-visible marker was not emitted
consistently for the populated profiles. Because PSS and frame capture were
not stable enough for a controlled comparison, no memory-reduction or
first-frame PASS is claimed. Raw measurements are indexed by
`phase5h-current3-r*-{profile}-{timing,metrics,gui}.log` and summarized in
`phase5h-virtualization-toctou.json`.

Current graphical checks with the ordinary release GUI positively exercised
search, favorite toggle/restore, refresh, navigation, review construction and
QMP page scrolling. A legacy-config fixture was safely rejected without file
mutation. Native chooser selection, sort/filter checkbox acceptance, positive
active-rice identification, fresh graphical import, and exact-version
selection were not qualified in this batch and remain separate from retained
historical evidence.

Result: **PARTIAL**. The implementation has bounded model binding evidence,
but controlled performance acceptance remains open.

## Phase 5I ordinary-release comparison (2026-12-06)

The current ordinary release GUI was measured separately from the
instrumented integration GUI using the same five isolated profiles, three
runs per profile, exact executable identity and a fixed 3-second stabilization
interval after AT-SPI readiness. The ordinary GUI hash was
`fba3b4f085b5e7f16fc14e66b989b82db53cd50d3cfdd1ce203c5bf5a63f8ab6`.

| Profile | Ready ms (3 runs) | PSS KiB (3 runs) | RSS KiB (3 runs) |
|---|---:|---:|---:|
| 0 | 11237, 8475, 4904 | 175373, 172977, 173443 | 250100, 249696, 250344 |
| 100 | 9254, 10631, 8472 | 194741, 194290, 194512 | 272568, 272060, 272120 |
| 500 | 10799, 11789, 12737 | 199620, 199752, 199423 | 277520, 277500, 277428 |
| 1000 | 14160, 10814, 10982 | 201139, 201149, 200820 | 278868, 278856, 278568 |
| 1000-preview | 18242, 9660, 12796 | 214125, 200575, 201955 | 292928, 278444, 277864 |

The ordinary binary intentionally exposes no model/bind timing hooks, so card
counts and instrumented first-visible-frame timings are recorded as
unavailable rather than inferred. The corresponding integration measurements
remain separately identified in the Phase 5H section. Performance acceptance
therefore remains **PARTIAL**.

