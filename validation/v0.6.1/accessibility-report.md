ACCESSIBILITY REPORT — v0.6.1

WHAT WAS CHECKED
- Standard GTK4 focus handling and tab order are present by construction.
- All controls have visible text labels; no icon-only buttons are used.
- Status indicators are textual ("Ready.", "Working: ...", "Error: ...",
  "ACTIVE", "INSTALLED") and never rely on color alone.
- Light and dark appearance were rendered and captured in
  `screenshots/overview.png` and `screenshots/overview-light.png`.
- A dark-appearance screenshot exists for all eleven pages.
- Ctrl+Q quit was exercised under Xvfb.

WHAT WAS NOT CHECKED
- Real screen-reader verification: SKIPPED.
- Different display scaling factors: SKIPPED.
- Text scaling at large sizes: SKIPPED.
- Automated tab-order traversal: SKIPPED.
- Ctrl+F, Ctrl+O, Ctrl+R and Ctrl+, are documented but not bound in code.

The absence of an icon-only control removes the need for icon descriptions in
this release. Accessibility does not depend on remote assets or network.
