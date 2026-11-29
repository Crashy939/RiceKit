# Preview security

All preview images imported from a rice or received from a remote catalog are
treated as untrusted input.

## Enforced limits

| Limit | Value | Where |
| --- | --- | --- |
| Maximum compressed preview | 16 MiB | `ricekit_gui::preview_allowed` |
| Allowed formats | PNG, WebP, JPEG | `ricekit_gui::preview_allowed` |
| SVG from packages | rejected | `ricekit_gui::preview_allowed` |
| Untrusted metadata length | 4096 chars | `ricekit_gui::plain_text` |
| Control characters | removed | `ricekit_gui::plain_text` |
| Markup interpretation | never used for package content | `gtk::Label::set_text` |

The pre-check runs in the presentation-model helper before a path is handed to
`gtk::Picture`, so oversized or unsupported files never reach a texture loader.
Project-owned SVG assets (for example `assets/ricekit.svg`) are trusted and are
not subject to the package-preview rule.

## Limits not yet implemented

The following proposed limits from the release request are **not** enforced in
v0.6.1:

- decoded dimension limit (8192x8192);
- decoded pixel limit (25 million);
- decoded memory limit (128 MiB);
- bounded decoder concurrency (2);
- cancellation and decoding timeouts;
- thumbnail generation at 640 px;
- bounded memory cache (32 MiB) and disk cache (128 MiB).

GTK's `Picture` widget performs its own decoding after the file-size/extension
gate. Until a sandboxed decoder such as Glycin is integrated with explicit
allocation limits, oversized-but-small compressed images could still consume
more memory than intended. This is recorded as a known limitation and blocks
the public-distribution gate for community packages.

## Metadata safety

Package name, author, license, tags and description are passed through
`plain_text` before display. Labels use `set_text`, never `set_markup`, so
markup injection from a manifest cannot alter the trusted dialog. No links,
commands or scripts from package metadata are executed.
