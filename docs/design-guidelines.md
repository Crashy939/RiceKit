# Design guidelines

The GUI is minimal, modern and consistent. Prefer standard GTK4 widgets over
custom-drawn controls.

Palette proposal:

| Role | Color |
| --- | --- |
| Background | #111318 |
| Sidebar | #171920 |
| Surface | #1C1F27 |
| Border | #353843 |
| Primary text | #F4F4F5 |
| Secondary text | #A1A1AA |
| Accent | #A78BFA |
| Success | #86EFAC |
| Warning | #FBBF24 |
| Error | #F87171 |

Use strong hierarchy, comfortable spacing, large previews and restrained
animation. State must never rely on color alone: use labels such as Active,
Damaged, Missing Dependencies and Incompatible.

Default window size is 1100x760, but all layouts use GTK constraints and
scrolling so smaller windows remain usable.
