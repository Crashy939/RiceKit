# Accessibility

RiceKit uses standard GTK4 accessibility infrastructure:

- visible keyboard focus;
- logical tab order from sidebar to content;
- accessible names and tooltips for icon-only controls;
- textual status indicators in the status bar;
- readable contrast in both light and dark appearance;
- scalable text through GTK font settings;
- reduced-motion preference stored in GUI preferences.

Rices are never identified by preview image alone; names, versions and state
labels are always present.

Ctrl+Q is bound and was exercised under Xvfb. Ctrl+F (search), Ctrl+O
(import), Ctrl+R (refresh) and Ctrl+, (settings) are documented planned
shortcuts but are **not** bound in v0.6.1. Escape closes GTK dialogs where the
widget supports it.

Real screen-reader verification and display-scaling tests were not executed;
see `validation/v0.6.1/accessibility-report.md`.

Accessibility does not depend on remote assets or network access.
