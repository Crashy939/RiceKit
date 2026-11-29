# GUI testing

## Test layers

| Layer | Location | What it proves |
| --- | --- | --- |
| Engine unit tests | `src/`, `tests/` | shared transactional engine behavior |
| Presentation-model tests | `crates/ricekit-gui/src/lib.rs` | preview limits, metadata sanitization |
| Scripted Xvfb checks | `validation/v0.6.1/run_gui_tests.py` | launch, page visibility, screenshot capture, Ctrl+Q |
| Screenshot evidence | `validation/v0.6.1/screenshots/` | visual state of populated pages |
| Real Wayland integration | not executed | requires a disposable Hyprland desktop |

A screenshot is evidence that a page rendered. It is **not** evidence that the
button's underlying action worked. Likewise, an engine test is not a GUI test.
The two categories are reported separately.

## Presentation-model tests

`lib.rs` contains headless tests for the security boundaries used by widgets:

- `preview_rejects_unsupported_and_oversized_files` — rejects SVG, missing
  files and files above the 16 MiB compressed limit before decoding.
- `metadata_is_rendered_as_inert_plain_text` — removes control characters and
  flattens newlines so package metadata cannot inject markup.
- `metadata_length_is_bounded` — bounds untrusted text to 4096 characters.

## Scripted Xvfb checks

`run_gui_tests.py` populates an isolated library from the two example rices,
seeds a trusted local catalog repository, then launches each page in turn and
records time-to-visible-window, Ctrl+Q behavior and a root-window screenshot.
These checks use the release binary and a real GTK4 widget tree, but run on
Xvfb/X11, not Wayland.

## Not yet automated

The following interactions have no automated widget test in v0.6.1: favorite
management, version selection, export destination flow, apply-plan inspection
dialog, recovery execution, trust key authorization/revocation, download
cancellation, and dependency planning. They are listed in
`validation/v0.6.1/gui-tests.json` with their actual status.

GUI-TEST-001..030 from the release request are mapped in that file. Tests that
could not be executed are marked `SKIPPED` with a reason rather than inferred
from screenshots.

## Running

```sh
cargo test --workspace --locked
python3 validation/v0.6.1/run_gui_tests.py
```
