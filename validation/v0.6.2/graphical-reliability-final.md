# RiceKit v0.6.2 — Gate A graphical reliability

Status: **PASS_WITH_ACCEPTED_RESIDUAL_RISK — owner accepted 2026-12-04**

Date: 2026-12-02

## Tested identity

- Source `HEAD`: `1de6e8a8210ed629e5b8a6109731fc1167a83b77`.
- Tracked source working-tree diff SHA-256 (excluding this report and revision metadata): `2392cd961353ca349893c9fa7f5534b2e119e8c7545159e4c502fe08d1c1c3b6`.
- Untracked `src/core/confirmation.rs` SHA-256: `a55e62523c04b0e0b597a0e6e4bb6130f29b6e5f1603143618bd64c5333ed5a0`.
- Reconstructible source snapshot archive: `validation/v0.6.2/gate-a-source-snapshot.tar`, SHA-256 `54dcbe15743672bc76e9de1467e8f294f27bc1f00513cbe2f040978c8331c7eb`.
- Current ordinary release CLI: `fa0e3c9cc5daffc6d693c67d84805a966d7a469b149abf7465cab7e437ff3155`.
- Current ordinary release GUI: `60f6bd6482964c3f887b2e62e0b11846cc9c6fc496ef0795113359ad90873324`.
- Previous ordinary release hashes remain retained evidence only: CLI `8aba9184bbd11602c7521c0a441fee66a335166a6040ab327e15acf471619d7e`, GUI `a21b39e8ca065b31486cbfc2da8f45d18cdccfdcde6a398734d826875da73550`.
- Isolated integration release CLI: `2065e59341ba108afc073afc2d7e72307dd60babd60f404c77d03bdbe72ceff5` — packaging guard rejected.
- Isolated integration release GUI: `9ac31ade5b9d8fdcf2d840c34a32b21954d757d11c6bbc17b7a82bf8de79923e` — packaging guard rejected.
- VM GUI used for the signed repository: `/tmp/ricekit-integration-gui`, SHA-256 `4f4e420cb1c7650cb22b9229834e1042ad0344a8308d3613990388f9986879a4`.
- VM GUI used for the transaction checkpoint: `/tmp/ricekit-integration-gui`, SHA-256 `c9f1114ff29605d3606fceed85232a0403ddfca2b5d0af6de926d1f3befa6f9d`.
- VM GUI used for the new CON-02/04/06/12 overlap runs: `/tmp/ricekit-integration-gui`, SHA-256 `5c1421f742744b33452e7a061830cf9f0e9e6f3bcb76c4d375284341c9f4fc56`.
- VM GUI used for the new CON-07 recovery overlap: `/tmp/ricekit-integration-gui`, SHA-256 `d09b448c9255c42d9f4d870e339ddca5b03a8bdf25c481cbf9e4b02951115695`.
- VM integration CLI used for the CON-07 recovery overlap: `/tmp/ricectl-integration`, SHA-256 `b0849b55f1f57968e7cb75781e4abcf118fc829598985609129dc46cf7fc4657`.
- Current integration GUI: `/home/tester/ricekit-validation/bin/integration/ricekit`, SHA-256 `891005da4a13f4b1f4fe39be957d0af6bab797c7dc1e8d30346d757817f6bf3d`; integration CLI: `ee58b5a13b4942879a7826fefc4c5bdbf7b3e6ebc334fa95d1b261c0fd6698cd`.
- VM GUI used for path-entry workflows: `/tmp/ricekit-path-gui`, SHA-256 `050a2983e31bcf385b19ddb5745f364eeb12a2043f321d717c757d7e9bea6e00`.
- VM debug CLI used only for the loopback fixture: `/tmp/ricectl-integration-debug`, SHA-256 `19e2da3514e270f9eec5f304ddff69bf2aa2c0184a6be4fc29a17ab30df7c479`.
- Ordinary build features: default; no real-install or unattended-rotation capability.
- Reproducible VM interaction helper `validation/v0.6.2/vm-scripts/click_button.py` SHA-256: `ebe60688271f97e70a16dbda9d340ffc09d09a3fc43508156dd167ff8bc28f69`.
- Reusable concurrency harness `validation/v0.6.2/concurrency_harness.py` SHA-256: `89fe9721696f67dd37460402db9a1d4b9a25ae85a5cddc00545f81d62a548299`.
- Resume deployment: ordinary CLI `/home/tester/ricekit-validation/bin/ordinary/ricectl` SHA-256 `8aba9184bbd11602c7521c0a441fee66a335166a6040ab327e15acf471619d7e`; ordinary GUI `/home/tester/ricekit-validation/bin/ordinary/ricekit` SHA-256 `a21b39e8ca065b31486cbfc2da8f45d18cdccfdcde6a398734d826875da73550`; integration CLI `/home/tester/ricekit-validation/bin/integration/ricectl` SHA-256 `b0849b55f1f57968e7cb75781e4abcf118fc829598985609dc46cf7fc4657`; integration GUI `/home/tester/ricekit-validation/bin/integration/ricekit` SHA-256 `d09b448c9255c42d9f4d870e339ddca5b03a8bdf25c481cbf9e4b02951115695`.
- Resume validation helper `run_persistent_session.sh` uses the existing tester Wayland/AT-SPI buses and configurable persistent executable paths; it does not replace `/opt/ricekit`.
- Signed fixture setup `validation/v0.6.2/vm-scripts/setup_signed_repo_fixture.sh` SHA-256: `cfd16c97ee01271e223f060b5da779ec299db249ba59cb181cf802b35497d047`; teardown SHA-256: `db4c8e46e2da3bea1f4fcd1e73b1609a7d5df3d85a3f538f576794f68bb93bca`.
- Qualifying harness smoke record `validation/v0.6.2/concurrency-smoke-results.json` SHA-256: `138bc72e90e8d91ab06a22d4dbb2be8d1a31ae2b955688daa67629232b611600`.
- VM hold wrapper `validation/v0.6.2/vm-scripts/run_gui_apply_hold.sh` SHA-256: `cb7f4f3bbbc74cc7673e2fdf8993bfd74466a76b79fcc39b487d326e88f2bd31`.
- VM: existing QEMU PID 6273, `arch-gateb-final5.qcow2`, Hyprland native Wayland, tester UID 1000, SSH port 2222. No second VM was started. Persistent ordinary and integration binaries were deployed under `/home/tester/ricekit-validation/bin/`; `/opt/ricekit` was not replaced.

## Implementation corrections

### Current repository-identity correction batch

- Investigation traced the obsolete `gatea-fixture-*` selection to cached
  catalog files left after repository removal. `remote::resolver::search_cached`
  and unqualified package resolution enumerated cache filenames instead of the
  currently configured repositories. The GUI card and download callback then
  correctly preserved that obsolete cache-derived ID.
- Corrected search, unqualified resolution, and update discovery to use only
  configured and enabled repositories. Explicit downloads from removed or
  disabled repositories are rejected. Historical operation-result text remains
  visible but is not used as input for new operations.
- Added regression test
  `cached_catalogs_from_removed_repositories_are_not_searchable`.
- The focused regression passed, and the full workspace rerun passed **181
  tests, 0 failed, 0 ignored** (180 prior baseline plus this regression).
- New isolated ordinary release hashes: CLI
  `4501c5946c21be01170f35a25f475fe9047bdce7984c10d9de5f2412ef913d1e`, GUI
  `bb77526786e8c0284d6d7f509bfc48fb8997f490f7e395e523a9e6d996bd2782`.
  The packaging guard accepted both. New isolated integration hashes: CLI
  `b6af78eeb4b7bd5160c683bd6215651c9da0ca30b3f29d6c080181511bcef840`, GUI
  `370d39a7c576e6573366804ed53b42104943382774f37e21cef1458d4bc2dbe4`;
  the packaging guard rejected both as required.
- Updated source snapshot archive:
  `gate-a-source-snapshot.tar` SHA-256
  `f35f19ddfa95639493fdf1e245c33418e917729aef0f77dfeeb5ac27847f7f79`.
- `cargo fmt --all -- --check`: PASS; `cargo clippy --workspace
  --all-targets --all-features --locked -- -D warnings`: PASS.
- The updated snapshot was extracted into `/tmp/ricekit-snapshot-check.H0l6kR`
  and `cargo check --workspace --locked` completed successfully.

- Added accessible explicit absolute-path entries, with explicit continuation buttons, for local import, export destination, and public-key selection. They reject empty, relative, nonexistent, and shell-like input; they do not execute or expand text. They reuse the existing validation, confirmation, worker, and engine paths. Existing native Browse controls remain present.
- Added explicit public-key fingerprint review before authorization.
- Corrected the library search predicate to inspect the actual card child rather than the FlowBox wrapper; added a regression test.
- Corrected repository archive publication to remove `./` path components before packaging; strict archive extraction no longer rejects packages generated by `ricectl repo build`; added a regression test.
- Kept result text visible after authoritative refresh instead of replacing it with a generic refresh message.
- Added accessible buttons for existing Overview, Library, Trust, Rotation, History, and Backups pages while retaining the sidebar; each button switches the existing stack page and uses the same page builders.
- Extended only the integration fault harness with a bounded `RICEKIT_TEST_FAULT_TIMEOUT_SECS` value (1–300 seconds, 20-second default) so deterministic graphical checkpoints can outlive AT-SPI latency. Ordinary builds remain no-ops.
- Corrected the GUI Verify worker to acquire the same `LibraryLock` used by CLI library mutations. CON-06 then produced the expected concurrent `library.lock` rejection instead of hanging behind an unprotected read.
- Added the same shared lock to the GUI dependency-inspection worker and a permanent GUI-worker regression test for Verify versus a held library lock.
- Exposed the existing recovery control as an accessibility action so the GUI recovery worker can be exercised after a persisted interruption.
- Corrected the concurrency hold wrappers to distinguish hook `.release` markers from fault `.done` markers, remove stale markers before each run, reacquire AT-SPI objects after widget reconstruction, and close competitor stdin explicitly.
- Corrected apply confirmation fingerprints to include every concrete destination in the reviewed plan, including files not yet present in the managed inventory. This prevents an external first-apply destination change from bypassing locked `STALE_PLAN` revalidation. Added `destination_digest_tracks_planned_file_changes` regression coverage.
- Extended destination fingerprints to include file type, permission bits, size, content hash, and symlink target, with regression coverage for permission and symlink substitution.
- Corrected graphical publisher authorization to revalidate the reviewed repository/key authorization state under `LibraryLock`; a revocation during review now rejects stale approval instead of re-adding the key.
- Added reusable disposable repository fixture setup/teardown scripts. The fixture generates a new Ed25519 key, two `gatea-theme` archives, a signed catalog, and a VM-local loopback server under `/tmp`; private signing material is root-only and is never placed in tracked source or packages.

### Current download trust correction batch

- Fixed a real stale-trust defect: download previously trusted only cached
  `RemoteState` and could proceed after the repository publisher key had been
  revoked. The download path now rechecks the current repository-scoped
  `TrustStore`, matches the current key ID to the verified remote state, and
  holds `LibraryLock` through download and import.
- Added permanent regression test
  `revoked_publisher_cannot_authorize_download_from_cached_verified_state`.
- The focused regression and full workspace rerun passed **182 tests, 0
  failed, 0 ignored**. Formatting and Clippy also pass.
- Current ordinary release hashes are the two values recorded above. The
  isolated integration release was rebuilt separately but was not deployed or
  distributed: CLI `3dd3713b9a9751a518f7a64b9a44549edf51c1366ad3fb8175751c7889a5af57`,
  GUI `714ab3bdcf7c794d7ba7b04ea64b3408bc86476674306aa8a569ad352e4ca49e`.
  Its embedded deterministic-fault markers confirm integration-only behavior;
  no integration binary was distributed.
- No graphical publisher-trust result is counted for this correction: the
  disposable VM became inaccessible before the corrected GUI could be run.

### Recovered-VM publisher validation batch (new)

- Owner-authorized recovery created disposable overlay
  `/home/Isaac/rk-vm/gatea-recovered-auth.20261202.qcow2` from
  `arch-sequence-checkpoint.qcow2`. Original QCOW2 files were preserved and
  `qemu-img check` passed. The overlay was run alone on host port 2222;
  overlay SHA-256 is `3fb5b9be973187552b82716af9d605dfcb8811afe9469ff987c0220dd0fe6b1b`.
- Guest access was restored only on the disposable overlay with dedicated
  validation accounts; temporary authentication material is intentionally
  redacted from this report and was not committed or copied into the project.
  Hyprland, native Wayland, the tester D-Bus session, AT-SPI, and managed
  Waybar were verified. The recovery procedure is reproducible from the
  derived overlay but is not applied to the original checkpoint.
- Current isolated integration-debug binaries used for this batch were GUI
  `df2fb14fcb87f61c4a128ec9dec6e6a52afcbfe0005b45de2f5532ebe9167cae` and CLI
  `0ae5c9780218ba85891fdc8ecdd5fdc930883c8a7202750abacd549319808949`.
- GUI-16: PASS. The GUI reviewed fingerprint
  `af070f53a33f1775c257f6b4dc0421cb7c166b72c4e4f99f7d678657f1a032c3` for
  `gatea-validation`, displayed the explicit confirmation, and persisted the
  repository-scoped authorization.
- GUI-17: PASS. The GUI `Refresh Catalogs` action synchronized the reachable
  signed catalog and displayed `Synchronized: gatea-validation: VERIFIED`.
- GUI-18: PASS. Discover displayed signed `gatea-theme` versions `2.0.0` and
  `1.0.0` as `VERIFIED · AVAILABLE`.
- GUI-19: PASS. The GUI reviewed and confirmed
  `gatea-validation/gatea-theme@2.0.0`; the result was `Imported
  gatea-validation/gatea-theme`, and `ricectl verify` reported 3 files
  verified.
- GUI-23: retained GUI revoke evidence remains applicable; the current batch
  additionally revoked the same authorization externally to exercise the
  corrected stale-trust path.
- Publisher-trust stale confirmation: PASS. After the signed catalog was
  verified and the package review was shown, the publisher key was revoked
  externally and kept revoked through confirmation. The GUI produced
  `publisher trust changed for repository 'gatea-validation'; reauthorize the
  publisher key`; no new transaction or unauthorized desktop/library change
  occurred. The previously imported package remained the only library entry.

### Final recovered-environment batch

- The recovered overlay remained the sole writable guest, with the ordinary,
  release-integration, and debug-integration binaries still separated and
  hash-verified. The signed fixture was recreated as `gatea-validation` and
  synchronized as `VERIFIED` after removing only its stale ephemeral remote
  state.
- A CON-09 attempt opened the graphical download review and launched the CLI
  publisher-key revocation while the review was active. The CLI process
  overlapped the GUI process and revoked the key, but the AT-SPI session lost
  the GUI registration before the confirmation result could be collected.
  This attempt is **NOT COUNTED**: no checkpoint, complete overlap record, or
  authoritative final-state record was produced. It does not replace the
  remaining three qualifying CON-09 repetitions.
- No new CON-01/03/05/06/07/09/10/11 outcome was promoted from that earlier
  batch. Its acceptance total remained 19 complete outcomes of 36; the
  unresolved requirements remained open rather than being inferred from setup
  or partial overlap.

### CON-09 independent re-assessment

- Retained guest evidence confirms that the GUI process was alive and the
  actual Download control was activated for `gatea-theme 2.0.0`; the CLI
  competitor independently removed the authorized publisher key while the
  review was active.
- After the AT-SPI registration disappeared, the authoritative transaction
  journal contained no new download transaction after the prior committed
  download, and the library registry remained unchanged. This distinguishes
  an accessibility-session loss from an observed GUI crash or an unauthorized
  import.
- The worker completion/result page and a checkpoint-bound lock observation
  were not captured. Therefore CON-09 remains **NOT COUNTED**, not PASS. The
  independent evidence is useful diagnosis but does not satisfy the complete
  concurrency acceptance requirement.

### Focused acceptance execution (current)

- The recovered overlay was restarted alone as
  `/home/Isaac/rk-vm/gatea-recovered-auth.20261202.qcow2`; original QCOW2
  images were not modified. After reboot, the tester session was restored with
  native Wayland `wayland-1`, D-Bus, `at-spi-dbus-bus.service`,
  `at-spi2-registryd`, and a tester-owned Waybar process. The user service
  unit itself is inactive because this recovered session does not activate
  `graphical-session.target`; the manually launched process was verified
  separately. The deployed ordinary and integration-debug binaries matched
  the current hashes in `revision.txt`.
- The existing `a11y_reacquire.py` helper was corrected to reacquire buttons
  from reconstructed GTK card/table-cell descendants. This changed only the
  validation harness, not production GUI code. QMP pointer input was used only
  to activate visible production controls when the helper stalled; outcomes
  were verified independently through checkpoints, locks, journals, and state.
- CON-06 repetition 4: **PASS / qualifying**. GUI Verify for `Path Import`
  reached `lock_acquired`; the overlapping CLI removal received `another
  RiceKit operation is already in progress` while `library.lock` was held.
  The final state had no active rice, no managed files, and no unauthorized
  desktop modification. Evidence: `concurrency-con06-results-recovered-r4.json`.
- A prior CON-06 retry reached the checkpoint but the competitor remained at
  the interactive removal prompt and was excluded. CON-03 repetition 3 was
  rerun with the coordinator armed before GUI activation and a unique marker:
  the checkpoint was observed, the GUI worker returned successfully, the
  overlapping CLI apply returned the shared `library.lock` rejection, and the
  post-cleanup state was restored to no active rice and zero managed files.
  This is **PASS / qualifying** and is recorded in
  `concurrency-con03-results-recovered-r3.json`.
- CON-01 repetition 2 also reached its marker with process overlap, but the
  held GUI never returned (`held_exit=null`, `TIMEOUT`) while the competing GUI
  reached an applied state. It is **NOT COUNTED**; the raw and normalized
  records are retained in `concurrency-con01-results-recovered-r2.json`.
  The harness classification was corrected so a marker plus overlap cannot
  qualify unless both participant processes return.
- The retained CON-01 record was audited against the guest transaction files.
  There was exactly one new apply transaction during that attempt,
  `20261203-072112-1637-18edad642f07da0a`, from `07:21:12Z` through
  `07:21:15Z`, ending `COMMITTED`. The earlier
  `20261203-071615-838-18edad1f24635f98` transaction belongs to the preceding
  CON-03 run. No second apply commit, stale-plan execution, pending
  transaction, or overlapping managed-file mutation was found. The evidence
  therefore indicates a coordinator/AT-SPI wrapper lifecycle failure rather
  than a confirmed LibraryLock defect. The detailed audit is recorded in
  `concurrency-con01-audit-r2.json`.
- A fresh CON-01 repetition 3 was armed with a unique marker, but the
  dedicated card activation did not complete through the available AT-SPI/QMP
  path. It is **NOT COUNTED** and did not mutate the authoritative state.
- This focused batch adds seven complete qualifying executions: three manual
  CON-05 GUI/CLI import repetitions, three CON-11 GUI/CLI collection
  repetitions, and the earlier retained CON-06/CON-03 additions. The current
  total is **31 complete outcomes of 36**, plus one retained partial timeout;
  Historical interim record: 5 complete outcomes remained at that point. The
  current matrix is reconciled below; Gate A remains
  **PARTIAL**.
- CON-05 local GUI-import versus CLI-import was attempted with three unique
  synthetic local package directories. Repetition 1 reached the production
  `Import from path` activation through AT-SPI, but no `lock_acquired` marker,
  transaction, or participant outcome became observable before the wrapper
  exited. It is recorded as **NOT COUNTED** in
  `concurrency-con05-attempt-20261203.json`; no remote fixture or compositor
  restart was involved, and the authoritative state was restored unchanged.
- Standalone CON-05 import isolation then validated `/tmp/gatea-con05-r1`
  successfully with the ordinary CLI and launched the ordinary GUI. The
  production button was activated, but AT-SPI exposed the search control as
  the only editable `entry`; the visible `Rice directory path` control was
  exposed as a `text` node and remained empty. The GUI consequently showed
  `Invalid path / A path is required`; the worker, `LibraryLock`, transaction,
  and registry were not reached. This is recorded separately in
  `gui-import-isolation-20261203.json` and is not graphical or concurrency
  PASS evidence.
- The widget-level inspection confirms that production constructs the path
  control as `gtk::Entry` and the callback reads `entry.text()`. In the
  recovered GTK/AT-SPI session, however, the search box is the only usable
  `entry`; `Rice directory path` is exposed as a `text` node without a usable
  independent editable/focus path. Live AT-SPI state reported the node as
  editable, focusable, sensitive, showing and visible, but `grab_focus`
  returned an AT-SPI error and QMP pointer/keyboard input still failed to
  transfer focus to it. This remains an accessibility/session
  blocker before worker dispatch, not evidence of an import-engine or
  `LibraryLock` defect. Evidence: `gui-import-widget-inspection-20261203.json`.
- The disposable baseline was restored after the apply diagnosis with the
  ordinary CLI rollback: `No active rice`, `Managed files: 0`, and Hyprland
  still running. A tester-owned Waybar process remained available; the
  systemd-user Waybar unit is inactive because `graphical-session.target` is
  not active in this recovered SSH-launched session. This cleanup is not
  counted as an acceptance scenario.

## Newly executed graphical scenarios

| ID | Scenario | Result | Evidence |
| --- | --- | --- | --- |
| GUI-03 | Import package | PASS via explicit path entry | Current recovered-VM execution entered `/tmp/gatea-con05-r1` through the focused production field, activated `Import from path`, displayed `Imported gatea-con05-r1@1.0.0 (6 files)`, and `ricectl verify gatea-con05-r1` verified 6 files. Native chooser selection remains separately unverified. Evidence: `gui-import-success-20261203.json`. |
| GUI-04 | Search library | PASS | AT-SPI entered `remote-theme`; only `Remote Theme 2.0.0` remained visible after the corrected GTK/card filter. |
| GUI-07 | Exact version selection | PASS | Signed catalog displayed both versions; the `remote-theme 2.0.0` confirmation was reviewed and confirmed; the resulting registry entry was exactly `2.0.0`. |
| GUI-11 | Direct result inspection | PASS | AT-SPI activated `Inspect Result`; the result page displayed package, backup, runtime verification, SUCCESS, and the correlation ID. |
| GUI-14 | Interrupted transaction recovery | PASS | Integration GUI was force-killed at `BEFORE_TRANSACTION_COMMIT`; one `Committing` transaction persisted; ordinary GUI restart exposed `Recovery Required`; transaction inspection and graphical Recover completed successfully. |
| GUI-16 | Authorize public key | PASS via explicit path entry | AT-SPI entered `/home/tester/gatea-test.pub`; fingerprint review showed `53eacbe3b7c2c2997ff3824f645dd3947fd9b113e8e5fec789d9c40a0720c865`; Confirm was activated; `trust list` persisted the repository-scoped key. |
| GUI-17 | Synchronize signed catalog | PASS | Isolated integration GUI synchronized the reachable VM-local signed fixture and displayed `Synchronized: gatea: VERIFIED`. Ordinary TLS verification was not weakened. |
| GUI-18 | Browse catalog | PASS | Discover displayed `remote-theme 1.0.0` and `remote-theme 2.0.0`, both marked `gatea · VERIFIED · AVAILABLE`. |
| GUI-19 | Download package | PASS | GUI confirmed `gatea/remote-theme@2.0.0`; status displayed `Imported gatea/remote-theme`; `ricectl verify remote-theme@2.0.0` verified 5 files. |
| GUI-21 | Export and validate artifact | PASS via explicit path entry | AT-SPI entered `/tmp/rk-export-gui`; `Export to path` produced `/tmp/rk-export-gui/path-import/1.0.0`; `ricectl validate` returned Validation OK. |
| GUI-23 | Revoke trusted key | PASS | GUI Revoke removed the key; `trust list` reported no trusted keys; a subsequent isolated sync was rejected with `no authorized key for this repository`. |
| GUI-27 | Close during background operation | PASS | While the GUI worker was paused at `BEFORE_TRANSACTION_COMMIT`, Hyprland issued a normal close request through `hl.dsp.window.close()`. The GUI stayed alive with `Working: Executing confirmed operation`; after checkpoint release it completed successfully. This was separate from forced termination. |
| GUI-28 | Safe completion or recovery | PASS | Forced termination left a persistent recoverable transaction; ordinary GUI recovery rolled it back, then a GUI restart showed no recovery banner and no pending transaction. |

The native portal was investigated separately. Portal tracing showed a real `org.freedesktop.portal.Request::Response` cancellation with response code `1` and `uris=[]`; a successful selected-file response was not obtained. This is recorded as a native-control/automation limitation, not as successful native chooser validation. The production path-entry alternative was tested through the application UI and its normal workers.

### Latest focused GUI-03 execution

The recovered overlay did not contain the previously expected `/tmp/gatea-con05-r1` fixture, so a synthetic copy was recreated inside the disposable VM from `/home/tester/rices/rice-a`. With TigerVNC keyboard delivery unavailable, the operator focused the real Rice directory field using the mouse; the exact path was transferred through the enabled clipboard integration and pasted through the field's context menu. RiceKit visibly accepted the path and completed the normal graphical import. The authoritative ordinary CLI then reported `gatea-con05-r1 1.0.0 INSTALLED`, and `ricectl verify gatea-con05-r1` returned `6 files verified`. This is current GUI-03 PASS evidence.

### Hybrid CON-05 GUI/CLI import

Three qualifying manual repetitions were completed with fresh package identities
`gatea-con05-r5`, `gatea-con05-r6`, and `gatea-con05-r7`. For each run, the
owner focused the production path field and activated `Import from path`; the
integration GUI reached the pre-armed `lock_acquired` checkpoint before the
ordinary CLI competitor started. The CLI was rejected with `another RiceKit
operation is already in progress (lock file: .../library.lock)`. After release,
the GUI worker completed, each package was registered as `INSTALLED`, and
`ricectl verify` confirmed six files. The final authoritative state had no
active rice and zero managed files. Repetitions r2–r4 are retained as excluded
timeout/idempotent attempts and are not counted. Evidence:
`concurrency-con05-manual-r5-r7.json`.

## Resume execution record

The persistent-path resume attempted a new CON-01 run and did not produce a qualifying outcome. The GUI process started, but the original session wrapper created a private session bus while the VM already had several stale AT-SPI daemons; the helper therefore waited for the card action and no checkpoint was reached. The VM was then returned to `comp-a` with no pending transaction. A direct diagnostic using the existing tester session bus and `AT_SPI_BUS_ADDRESS` confirmed that the `ricekit` application and its accessible controls are present; the failure is in the AT-SPI session synchronization, not evidence of a successful operation. The attempt is excluded from the 19/36 complete total.

The persistent concurrency harness now queries status and transactions through the deployed ordinary CLI instead of `/tmp/ricectl`. The persistent-session helper is included in the source snapshot. The current watcher run added CON-03 repetition 3 as a qualifying result; the concurrent CON-01 repetition 2 is retained but excluded because its held worker timed out.

The session-stabilization smoke test passed with the persistent integration GUI identified as the exact executable PID through AT-SPI. The helper now reuses `/run/user/1000/bus` and `/run/user/1000/at-spi/bus`, bounds readiness, and cleans only the exact GUI path it launched. A bounded AT-SPI probe showed the current library cards as `table cell` objects; `a11y_reacquire.py` was corrected to reacquire those objects instead of assuming `label` roles. A subsequent checkpoint launch remained intermittent: the GUI process stayed alive but was not registered in AT-SPI before the bounded readiness window, so it produced no qualifying concurrency outcome.

The original parallel managed-file-switch failure was preserved in `/tmp/ricekit-full-test.out`; the isolated test passed, and three repeated parallel `v011_regression` runs with ten test threads each passed. This supports an intermittent timing/environment interaction, not a verified product fix; no source-product change was made for it.

## Hybrid QMP input

The existing QEMU instance exposes virtio-keyboard and virtio-tablet devices. QMP `input-send-event` accepted a real Ctrl+R sequence (`ctrl` down, `r` down/up, `ctrl` up) while the ordinary persistent GUI was registered as PID 5801. RiceKit displayed `State refreshed.` after the event, and the authoritative CLI still reported `comp-a` with no pending transaction. This is a PASS for actual keyboard shortcut execution. Pointer coordinates were not promoted to evidence: the headless Wayland/AT-SPI component reported zero screen origin, so no blind pointer click was sent. No input was sent to the primary desktop.

## Complete 28-scenario index

| ID | Result | ID | Result |
| --- | --- | --- | --- |
| GUI-01 | PASS retained | GUI-15 | PASS retained |
| GUI-02 | PASS retained | GUI-16 | PASS |
| GUI-03 | PASS | GUI-17 | PASS |
| GUI-04 | PASS | GUI-18 | PASS |
| GUI-05 | PASS retained | GUI-19 | PASS |
| GUI-06 | PASS retained | GUI-20 | PASS retained |
| GUI-07 | PASS | GUI-21 | PASS |
| GUI-08 | PASS retained | GUI-22 | PASS retained |
| GUI-09 | PASS retained | GUI-23 | PASS |
| GUI-10 | PASS retained | GUI-24 | PASS retained |
| GUI-11 | PASS retained | GUI-25 | PASS retained |
| GUI-12 | PASS retained | GUI-26 | PASS retained |
| GUI-13 | PASS retained | GUI-27 | PASS |
| GUI-14 | PASS | GUI-28 | PASS |

Totals generated from the individual records above: **28 PASS, 0 NOT EXECUTED, 0 fabricated PASS**. The native chooser limitation is not converted into a PASS by the explicit-path results.

## Retained Gate A scenarios

Previously executed evidence remains applicable for launch, navigation, plan binding, locked revalidation, stale-plan rejection, GUI/GUI serialization, review cancellation, graphical rollback, package verification, repository creation, dependency inspection, collection management, manual rotation, and inactive-package removal. GUI-22 and GUI-24 were not repeated.

## Concurrency and stale-confirmation matrix

| Scenario | Result | Evidence status |
| --- | --- | --- |
| CON-01 GUI apply vs GUI apply | PASS, 3 qualifying repetitions | The retained run plus current r2/r3 used exact GUI PID and Hyprland-window targeting. In both current runs GUI B reached a definitive shared-lock rejection while GUI A held the lock; GUI A then completed one committed worker. No duplicate commit, stale-plan execution or unauthorized overlap was observed. The earlier timeout and mis-targeted attempts remain excluded. |
| CON-02 GUI apply vs GUI rollback | PASS, 3 qualifying repetitions | Each run reached the commit checkpoint with both GUI processes alive; the rollback competitor completed without an unauthorized concurrent commit. Final-state restoration to `comp-a` was attempted separately; the VM's unavailable Waybar caused a safe automatic rollback, recorded as an environment limitation. |
| CON-03 GUI apply vs CLI apply | PASS, three qualifying runs | Repetition 3 used pre-armed unique-marker observation; the GUI committed while the overlapping CLI apply was rejected by `library.lock`. |
| CON-04 GUI apply vs CLI rollback | PASS, 3 qualifying repetitions | Each run reached `lock_acquired`, observed real overlap, and CLI rollback received the shared `library.lock` rejection. |
| CON-05 GUI import vs CLI import | PASS, 3 qualifying manual repetitions | r5, r6 and r7 each reached `lock_acquired`; the overlapping ordinary CLI import was rejected by `library.lock`; each GUI import completed and `ricectl verify` confirmed 6 files. r2–r4 remain excluded due to timeout/idempotent completion. |
| CON-06 GUI verify vs CLI remove | PASS, 3 complete repetitions; 1 excluded retry | The corrected GUI Verify acquired the shared lock; repetitions 1, 2 and replacement 4 observed immediate CLI `library.lock` rejection. The earlier timeout and the interactive-prompt retry are retained but are not counted. |
| CON-07 GUI recovery vs CLI apply | PASS, 3 qualifying repetitions | r1–r3 held `during_recover`; each concurrent CLI apply received the shared `library.lock` rejection. Each pending transaction was then recovered graphically and cleared. r2/r3 used the hybrid manual Recover control; persistent GUI process lifetime was distinguished from worker completion. |
| CON-08 GUI download vs CLI repository removal | PASS, 3 qualifying repetitions | The GUI reached `package_downloaded` with a real loopback signed fixture; each concurrent repository removal received the shared `library.lock` rejection, and the final active state remained `comp-a`. |
| CON-09 GUI approval vs CLI trust revocation | PASS, 3 qualifying repetitions | r2–r4 opened the actual key-approval review, revoked the authorized key through CLI, and rejected the stale GUI approval under the shared lock. Trust remained empty and no transaction/import occurred. r1 is retained as the pre-correction defect evidence. |
| CON-10 GUI review vs external configuration modification | PASS, 3 qualifying repetitions (1 retained + 2 current) | Current r2/r3 reviewed a concrete plan, changed `hyprland.lua` externally, and received locked `STALE_PLAN` rejection with no apply transaction. The pre-correction binary attempt is retained separately and excluded. |
| CON-11 GUI collection modification vs CLI collection modification | PASS, 3 qualifying manual repetitions | r1–r3 each reached `lock_acquired`; GUI collection creation completed, CLI creation was rejected by `library.lock`, and final listings contained only the GUI-created collections. Evidence: `concurrency-con11-manual-r1-r3.json`. |
| CON-12 rapid repeated confirmations | PASS, 3 complete single-GUI repetitions | Each run sent two rapid AT-SPI activations to one Confirm Apply control, recorded exactly one `USER_CONFIRMED` event, and committed exactly one transaction. The earlier `concurrency-con12-results*.json` GUI/GUI records are retained but reclassified as `GUI_GUI_OVERLAP_NOT_CON12` and excluded from this total. |
| Exact-plan manual rotation binding | PASS retained | Manual rotation used the reviewed plan and scheduled execution remained disabled. |
| Active-package removal protection | PASS | Engine regression `remove_protects_the_active_rice` passed; the active card also exposed no Remove control. |
| Deterministic worker checkpoint | PASS | New integration GUI reached `BEFORE_TRANSACTION_COMMIT`; bounded timeout was 120 seconds for GUI observation; release and `.done` markers were recorded. |
| Forced interruption and graphical recovery | PASS | PID 28974 was force-terminated with a persisted `Committing` transaction; ordinary GUI PID 29312 recovered it; restart showed no pending recovery. |

The acceptance matrix currently has **36 complete qualifying outcomes of 36**. One earlier partial timeout remains retained separately and is not counted as a qualifying PASS. CON-09 repetitions 2–4 pass with the corrected graphical trust revalidation. CON-10 repetitions 2–3 pass with the corrected destination fingerprint. CON-01 current repetitions r2/r3 used exact instance targeting and both completed with safe shared-lock rejection/serialization; earlier timeout and mis-targeted attempts remain excluded. The old CON-12 GUI/GUI overlap records are excluded because they do not exercise rapid repeated confirmation in one GUI. The 12 CLI/CLI import repetitions remain engine-lock evidence only. No lock violation, duplicate transaction, unauthorized desktop modification, or unresolved transaction was observed in the complete runs.

### Gate A batch records

The following raw JSON records were written by the reusable harness against the VM's existing QEMU session. Each complete PASS record has `reached_checkpoint=true`, `actual_process_overlap=true`, both process exits recorded, and the expected lock or serialized outcome. The harness now also requires both recorded exits before setting `qualifies=true`.

For CON-08, the fixture setup created repository `gatea-fixture-20261202` at `http://127.0.0.1:8765/index.toml`, public-key fingerprint `63542eeaca7b52351e81d50489a5339e7bcc90cb13645c1255ab48070ab0b99e`, and signed `gatea-theme` versions `1.0.0` and `2.0.0`. The test-only private signing material remained isolated inside the disposable VM and was not copied to the host repository or distributed.

| Scenario | Repetitions executed in this batch | Complete results | Partial results | Raw records |
| --- | --- | --- | --- | --- |
| CON-02 GUI apply vs GUI rollback | 1–3 | 3 | 0 | `concurrency-con02-results-v4.json`, `concurrency-con02-results-r2.json`, `concurrency-con02-results-r3.json` |
| CON-04 GUI apply vs CLI rollback | 1–3 | 3 | 0 | `concurrency-con04-hook-results.json`, `concurrency-con04-results-r2.json`, `concurrency-con04-results-r3.json` |
| CON-03 GUI apply vs CLI apply | 3 | 1 new | 0 | `concurrency-con03-results-recovered-r3.json` |
| CON-01 GUI apply vs GUI apply | 2–3 | 2 | 0 | `concurrency-con01-manual-r2.json`, `concurrency-con01-manual-r3.json` |
| CON-06 GUI verify vs CLI remove | 1–3 | 2 | 1 competitor timeout | `concurrency-con06-results-final.json`, `concurrency-con06-results-r2.json`, `concurrency-con06-results-r3.json` |
| CON-06 GUI verify vs CLI remove | 4 replacement | 1 | 0 | `concurrency-con06-results-recovered-r4.json` |
| CON-07 GUI recovery vs CLI apply | 1–3 | 3 | 0 | `concurrency-con07-results.json`, `concurrency-con07-manual-r2.json`, `concurrency-con07-manual-r3.json` |
| CON-10 GUI review vs external configuration modification | 2–3 | 2 | 0 | `concurrency-con10-manual-r2-r3.json` |
| CON-09 GUI publisher approval vs CLI trust revocation | 2–4 | 3 | 0 | `concurrency-con09-manual-r2-r3.json`, `concurrency-con09-manual-r4.json` |
| CON-01 GUI apply vs GUI apply | prior attempts | 0 | excluded attempts retained | `concurrency-con01-final-r2-not-counted.json`, `concurrency-con01-results-recovered-r2.json` |
| CON-08 GUI download vs CLI repository removal | 1–3 | 3 | 0 | `concurrency-con08-results.json`, `concurrency-con08-results-r2.json`, `concurrency-con08-results-r3.json` |
| CON-12 rapid repeated confirmations in one GUI | 1–3 | 3 | 0 | `concurrency-con12-rapid-results.json` |

The timeout record is retained as evidence of process overlap but is not promoted to safe-operation PASS. CON-02/04/06 used `/tmp/ricekit-integration-gui` SHA-256 `5c1421f742744b33452e7a061830cf9f0e9e6f3bcb76c4d375284341c9f4fc56`; CON-07 used the rebuilt GUI SHA-256 `d09b448c9255c42d9f4d870e339ddca5b03a8bdf25c481cbf9e4b02951115695`; CON-12 rapid confirmation used the former 5c1421 binary. The corrected CON-06 runs specifically observed CLI output `error: another RiceKit operation is already in progress` while GUI verification held the lock.

### Stale-confirmation coverage

| Precondition | Result |
| --- | --- |
| Active rice changes | PASS retained |
| Destination file contents change | PASS retained |
| Package integrity changes | PASS |
| Package availability changes | PASS |
| Publisher trust changes | PASS | Current recovered-overlay run: cached VERIFIED catalog plus externally revoked key was rejected during locked download revalidation. |
| Managed component state changes | PASS | GUI review of `gatea-con05-r1@1.0.0` recorded fingerprint `98abde81585945ed2b477afa69754741d1670eaea8d302c4372ff7435d1c33b8`; the tester-owned Waybar process was terminated after review and locked revalidation rejected the plan with `STALE_PLAN_REJECTED`. No files or transaction were changed. Evidence: `stale-managed-component-r1.json`. |
| Required dependency state changes | PASS — integration-debug GUI reviewed `gatea-dep-stale@1.0.0` with required `bash` missing, the isolated fixture changed to installed `bash`, and locked revalidation rejected the stale plan without package-database or desktop mutation. Evidence: `stale-required-dependency-r1.json`. |
| Pending recovery state changes | PASS — GUI reviewed `comp-c@1.0.0` with fingerprint `1e0d74f0ab29452b068ee4a05412aa5d0aeb174ef609eb8c38d21e96ec3a1fed`; an integration CLI transaction was interrupted at `BEFORE_TRANSACTION_COMMIT`, the GUI rejected confirmation with `Application plan expired`/`STALE_PLAN_REJECTED`, and graphical Recover restored the transaction idempotently. Evidence: `stale-pending-recovery-r1.json`. |
| Target compositor session changes | PASS — the real Hyprland instance `11cbc6c577b84ffb1edf4df3fc5b6128c3ae6947_1796371404_1434633934`, `wayland-1`, and `/home/tester/.config/hypr/hyprland.lua` were reviewed; the integration-only observation changed while the GUI remained alive and revalidation rejected before writes, component operations or reload. Evidence: `stale-compositor-session-r1.json`. |
| Application / rollback / manual-rotation paths | Application retained; rollback stale rejection PASS; manual-rotation stale rejection and fresh valid rotation PASS; full-runtime graphical rollback PASS in 3/3 current release repetitions; historical SIGABRT remains unresolved and is tracked as residual risk |

### Cross-instance refresh

Two independent ordinary GUI instances were launched with the rebuilt GUI. GUI B changed trust state; before refresh, GUI A still displayed the trusted `gatea` fingerprint, and after A activated `Refresh` the key disappeared. A controlled collection created outside GUI A appeared as `refresh-probe — 0 pinned package(s)` after Refresh and disappeared after deletion plus a second Refresh. An external `comp-c` apply produced transaction `20261202-102416-33418-18ed68cd2e977202`; after Refresh, A displayed `Active: comp-c 1.0.0` and History showed that transaction as `Committed`. The accessible Backups page also refreshed and exposed its current restore controls. Active-rice, trust, collection-detail, history, and backup-page refresh are PASS. A new cross-instance favorite mutatioqn also passed: GUI B (PID 6027) marked `path-import` favorite, the ordinary CLI persisted `favorite: true`, and GUI A (PID 5801) activated Refresh and displayed `favorite=true`/`Unfavorite`. Ctrl+R was executed through QMP virtio-keyboard input and produced `State refreshed.`; it is recorded as a keyboard PASS under the hybrid-input section below.

## Regression and build results

### Newly executed stale confirmation

- Package integrity: PASS. GUI A reviewed the actual `path-import@1.0.0` plan and fingerprint; an external package-file modification was made before confirmation; the GUI rejected it with `STALE_PLAN` and `package integrity failed`, while `comp-a` and managed files remained unchanged. The fixture was restored and `ricectl verify path-import` returned `Package integrity verified`.
- Package availability: PASS. GUI A reviewed a fresh `path-import@1.0.0` plan; its package directory remained unavailable throughout locked revalidation; confirmation was rejected with `STALE_PLAN` and `package files are missing`; `comp-a` and managed files were unchanged. The directory was restored afterwards and `ricectl verify path-import` returned `Package integrity verified`. The earlier premature-restore attempt remains excluded.
- Managed component state: PASS. A fresh ordinary GUI reviewed `gatea-con05-r1@1.0.0` with Waybar managed and recorded fingerprint `98abde81585945ed2b477afa69754741d1670eaea8d302c4372ff7435d1c33b8`. The tester-owned Waybar process (PID 6916) was terminated externally before confirmation; locked revalidation emitted `STALE_PLAN_REJECTED`, with no transaction or file mutation. The disposable state was restored graphically.
- Rollback stale confirmation: NOT COUNTED. A graphical rollback review was opened and an external edit was made, but the edited path was not proven to belong to the selected backup's effective destination set; the rollback committed, so this is not evidence of safe stale rejection. Evidence is retained in `stale-rollback-r1-not-counted.json`.
- Rollback stale confirmation, corrected run: PASS. Backup `20261204-022420-6816-18edebc599562c7f` explicitly listed `hypr/hyprland.lua`; that exact destination was changed after review and the GUI rejected confirmation with `STALE_PLAN_REJECTED`. The external hash remained intact. Evidence: `stale-rollback-r2.json`.
- Manual rotation stale confirmation: PASS for stale rejection. The GUI reviewed `gatea-theme@2.0.0` from `gatea-manual-stale`; the collection entry was removed after review and the corrected fingerprint revalidation rejected confirmation without advancing rotation state or mutating the desktop. A fresh valid rotation was not completed because the disposable fixture became paused/ineligible after the stale attempt. Evidence: `stale-manual-rotation-r1.json`.
- Fresh valid manual rotation: PASS. After restoring a disposable collection with the exact approved `comp-c@1.0.0` entry, the ordinary GUI opened the real manual-rotation review and the operator activated its `Confirm` control. The GUI reported `Manual rotation completed: comp-c@1.0.0`; authoritative CLI state showed `comp-c` active with two managed files. Unattended rotation remained disabled. Evidence: `manual-rotation-valid-r1.json`.
- Fresh valid graphical rollback: NOT COUNTED — PRODUCT DEFECT CANDIDATE. The ordinary GUI opened and confirmed the real rollback review after a graphical apply. The GUI process (PID 8815) then terminated with SIGABRT during rollback; no clean graphical result was emitted, the transaction remained `RollingBack`, and ordinary `ricectl recover` was required. Recovery restored `hyprland.lua` and left the VM clean. This is not a rollback PASS and is not attributed to an AT-SPI-only observation gap. Evidence: `rollback-valid-r1-not-counted.json`, `rollback-valid-r1-crash-evidence.json`.
- Current diagnostic rollback: PASS — the unstripped development diagnostic GUI applied `comp-c@1.0.0`, created a backup, opened a fresh rollback review, and completed `Configuration files restored` without terminating. The final diagnostic CLI state was no active rice, 0 managed files, no pending transaction or recovery-required state, and latest transaction `RolledBack`. This is diagnostic evidence only; it does not replace the historical ordinary-release crash evidence. Evidence: `rollback-diagnostic-valid-r2.json`.
- Current original-release rollback: NOT REPRODUCED — the exact stripped release GUI completed two controlled apply/rollback repetitions (`Committed` then `RolledBack`) without terminating or creating a new core. This is not classified as a product fix; both current apply runs reported that no active Hyprland session could be verified for runtime activation. Evidence: `rollback-release-current-r1-r2.json`.
- Full-runtime original-release rollback: PASS — after preserving the stale external `hyprland.conf` and restoring the valid Lua-only fixture, the exact release GUI completed three independent apply/rollback repetitions with runtime verification `verified`, `RolledBack`, a live GUI, and no new core. Evidence: `rollback-release-full-runtime-r1.json`, `rollback-release-full-runtime-r2.json`, `rollback-release-full-runtime-r3.json`. The legacy Hyprlang Waybar fixture was rejected before writes because it is incompatible with the active Lua session; no compatibility bypass was used.
- Rollback crash investigation: `ROOT_CAUSE_UNRESOLVED`. The preserved core proves a self-generated `SIGABRT` (`SI_TKILL`, PID 8815), but the deployed release binary is stripped and the isolated symbol build could not complete in the available environment. No speculative correction was applied. Three current full-runtime release repetitions did not reproduce it; this remains residual risk, not a claimed fix. Details: `rollback-crash-root-cause.md`.
- Required dependency stale confirmation: PASS. The integration-debug GUI reviewed `gatea-dep-stale@1.0.0` with `bash` absent, the fixture changed to an installed observation, and locked revalidation emitted `STALE_PLAN_REJECTED` with no package-database, desktop or transaction mutation. Evidence: `stale-required-dependency-r1.json`.
- Target compositor session stale confirmation: PASS. The integration-debug GUI reviewed the verified native Hyprland instance/session/config tuple, the integration-only observation was changed while the GUI stayed alive, and locked revalidation emitted `STALE_PLAN_REJECTED` before any file write, component operation or reload. Evidence: `stale-compositor-session-r1.json`.
- Pending recovery stale confirmation: PASS. The exact ordinary GUI reviewed `comp-c@1.0.0`, a separate integration CLI was interrupted at `BEFORE_TRANSACTION_COMMIT`, and confirmation was rejected while transaction `20261204-080658-603-18edfe783521b6dc` remained `Committing`. The operator then used the graphical recovery banner; the transaction became `RolledBack`, with zero managed files and no pending recovery. Evidence: `stale-pending-recovery-r1.json`.

### Final current regression execution

The complete current workspace rerun executed **183 tests: 183 passed, 0 failed, 0 ignored**; rerun log SHA-256: `c2ce7e1ebddbfd61ce4b5173759cc0e1df02253d663beec045332cb5443cc884`. The release and isolated integration binaries were rebuilt separately and their hashes are recorded in `revision.txt`. Formatting, ordinary release build, isolated integration build, packaging guards and source-snapshot extraction/check passed. Integration binaries remained rejected by the ordinary packaging guard.
- Publisher trust: NOT COUNTED. The obsolete `gatea` and `gatea-fixture` registrations were removed, a stable `gatea-validation` repository was registered, its signed catalog synchronized as `VERIFIED`, and the new key was authorized graphically then revoked externally. The GUI still displayed a persisted operation result for `gatea-fixture-20261202` after refresh, so the attempted download did not prove the new repository identity and ended with `repository config missing`. The key is revoked, no package was downloaded, and no desktop/library change occurred. This remains a graphical persisted-state blocker, not a stale-confirmation result.

### Historical execution blocker and current state

The earlier QEMU/credential failure is retained as historical evidence only.
The current authorized overlay `/home/Isaac/rk-vm/gatea-recovered-auth.20261202.qcow2`
is operational alone on host port 2222. Current guest hashes match the
ordinary and integration-debug binaries recorded above; Hyprland, native
Wayland, D-Bus, AT-SPI and tester-managed Waybar were verified. No original
QCOW2 image was modified and no second VM was attached to the overlay.

- `cargo check --workspace --locked`: PASS.
- `cargo test --workspace --locked`: current rerun has **183 passed, 0 failed, 0 ignored**. The manual-rotation binding correction preserves the existing suite; no existing coverage was removed.
- `cargo fmt --all -- --check`: PASS.
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`: PASS.
- Ordinary release packaging guard: PASS for both rebuilt binaries.
- Integration release packaging guard: rejected both binaries as required because they contain integration fault hooks.
- Reproducibility check: the current source snapshot was extracted into `/tmp/ricekit-snapshot-stale-final.baPpDu` and `cargo check --workspace --locked` completed successfully from that extraction.
- No integration binary was distributed.
- Final disposable VM state after safe fixture restoration: no active rice, 0 managed files, no pending transactions, no recovery-required state; `hypr/hyprland.lua` matches the verified backup hash `28d32d7a15abded5e698a47bef97431aa9c55e19357a1f8df1bf9905374414c1`. Waybar has no active tester-owned process; the remaining PID was a zombie and was not counted as a running component.

## Rollback diagnostic build and guest status (current)

- Resource-constrained diagnostic build: PASS. One Cargo job completed with incremental compilation disabled, `debuginfo=1`, and stripping disabled. Executable: `/home/Isaac/ricekit/target/debug/ricekit`; SHA-256 `40b9f4d4f2b6d54d41b52c08a867763f95191586b95951f1187dc930eef817be`; Build ID `e4623ecc5afd865bfe4c34f294930ac6f70a04f0`.
- This diagnostic executable is not the original stripped release identity and has not been claimed as graphical rollback evidence.
- Authorized overlay: `/home/Isaac/rk-vm/gatea-recovered-auth.20261202.qcow2`; QMP reported `running=true`; SSH port 2222 completed key exchange.
- Historical guest-access blockage is retained only as prior evidence; the recovered disposable overlay was later accessed through the authorized validation procedure.
- Fresh native-Wayland rollback reproduction is represented by the current full-runtime records above; the historical SIGABRT source-level root cause remains unresolved because no compatible symbolized core was available.

## Remaining blockers

Gate A is accepted with residual risk by the project owner. The concurrency target is complete at 36/36 qualifying outcomes and the original stale-confirmation matrix is complete at **9/9**. Rollback stale rejection, manual-rotation stale rejection, fresh valid rotation, and three current full-runtime release rollbacks passed. The historical SIGABRT remains unresolved despite controlled non-reproduction; it is residual risk, not a claimed fix. The Overview recovery banner required Refresh to reconstruct a page created before the pending transaction; this remains a known issue. The native chooser remains unverified for successful selection, while the production explicit-path alternative is implemented and verified. Gate C is authorized for preparation; no v0.6.2 tag was created; the primary desktop was not modified.

### Final stale-closure and traceability record (2026-12-04)

- Required dependency stale: PASS; evidence `stale-required-dependency-r1.json`.
- Pending recovery stale: PASS; evidence `stale-pending-recovery-r1.json`.
- Target compositor-session stale: PASS; evidence `stale-compositor-session-r1.json`.
- Current workspace regression: **183 passed, 0 failed, 0 ignored**; log SHA-256 `a98dcbb94edbc0d608a1c6761830652fe39fe3200a1828cf0e7155e72422aaea`.
- Snapshot extraction and isolated `cargo check --workspace --locked`: PASS from `/tmp/ricekit-gate-a-final-snapshot.BZQF26`.
- Final current source hook SHA-256: `23c80ae896a6099e0a996914c38552e122fb391f0d9bfc3ab02488ad2081a751`.
- Final source snapshot SHA-256: `ede9b4cd7e55fe568c302fe5418e17e9e70168b992738f65f7415405b1bbcb4f`.
- Current ordinary release hashes: GUI `2634c69f2101655517fcf9daa7436cbc3a612e8ad5bd9fbf9b3593a025f566f8`; CLI `e560df235179c1b860c766511d8e7a8650988477d475c2659cf7f58342f56829`.
- Current integration-debug GUI used for the two new stale scenarios: `3e316faf8f74f0f4c11b499b89a22a5bca77198e8bc1b0a3387213edda4ab950`; its observation hook is debug-build-only and absent from ordinary release behavior.
- Gate A decision: **PASS_WITH_ACCEPTED_RESIDUAL_RISK**. The owner accepted the historical SIGABRT residual risk, native chooser limitation, and explicit-Refresh observation on 2026-12-04. Gate C preparation is authorized; Gate C execution and release tagging remain out of scope for this closure.

## Gate C Phase 3C targeted preview closure (2026-12-04)

The current workspace rerun is **199 passed, 0 failed, 0 ignored**; log SHA-256 is `4d23661e3ec4b705f10e88232bbc9c0547f38e26bba06d748953b9fbb8dfe1bc`. The current ordinary release binaries are CLI `4397eeba2feb79a65fc000bb32d8becb4cda40e4d961c9ac53a87f52bfef1dbd`, GUI `db1a7ab77a93ff3b3cbd1fecc123e29f1c25ca8a349baa2e4e3d6af3ee0bcf8a` and preview helper `05a2327a09e0241c6a7a1ae1f7c08ca5f0f2bce39a1712e4b8b5f04bdf075cee`. The isolated integration release binaries are CLI `bf80d72db3ed369ef0b5fe7682be172802925268ae6ba7a63dee8d769eb04ac0`, GUI `afb8e4cf2f45d59dfbf891afa1d3d27fc84afc8d4fde06dc771a89871ec4eb76` and helper `a4e776e57358828f75c18cf3bfe8db101d44e923275daffddabb54f3231c4c91`; integration CLI/GUI were rejected by the packaging guard and were not distributed.

The new production launch-boundary regression passed: an inherited descriptor visible to the positive-control helper was absent after the real `decode_uncached` launch boundary, while standard streams remained usable. The full Glycin-loader direct endpoint/IPC/FD probe remains open because that loader is short-lived; controlled Bubblewrap profile controls remain separately recorded.

The corrected GUI now cancels preview tasks when leaving Library and when closing. QMP-driven single-GUI navigation, close and rapid-scroll observations found no surviving helper tree or stale cache publication in the executed bounded windows; the two-GUI cancellation/reaping matrix remains open. A 5001x5001 WebP adversarial refresh left the GUI alive without publishing an oversized cache record, restored the fixture, and allowed a subsequent valid RPC1 cache regeneration. Clean graceful resource-failure diagnostics remain open. When Bubblewrap was temporarily absent in the disposable overlay, the helper-present ordinary GUI remained alive and published no cache record; the screenshot was page-level, so card-level placeholder rendering is not claimed.

Evidence: `preview-phase3c-fd-boundary.json`, `preview-phase3c-cancellation.json`, `preview-phase3c-sandbox-unavailable.json`, `preview-phase3c-large-allocation.json`, `screenshots/phase3c-navigation-cancelled.png`, `screenshots/phase3c-scroll.png`, `screenshots/phase3c-large-allocation.png` and `screenshots/phase3c-valid-after-large.png`. Gate C remains **PARTIAL**.
