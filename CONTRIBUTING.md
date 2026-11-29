# Contributing to RiceKit

RiceKit is licensed under `GPL-3.0-or-later`. Contributions are accepted under
the same license unless a compatible upstream license applies to a specific
third-party component.

## Language policy

English is the official language of RiceKit. All project-authored content must
be written in clear technical English:

- CLI help, errors, warnings, prompts and progress messages
- Source comments, identifiers, module and type names
- Test names and descriptions
- README, CHANGELOG and all files under `docs/`
- Validation reports and final summaries
- Issue templates, pull request templates and commit messages

When changing the GUI, add or update headless presentation-model tests for any
new handling of untrusted package data, and record GUI evidence in the relevant
`validation/<version>/` directory. Do not describe a control as functional if
only its visual presence was checked.

Do not translate third-party rice names, descriptions, user-provided content,
files inside imported packages, raw output from external tools, or historical
Git commits. Do not introduce localization frameworks in this version.

Prefer centralized presentation messages over duplicated strings in core
modules so future interfaces can reuse the engine.

## Development rules

- Keep modules small and focused; separate CLI from business logic.
- Preserve backward compatibility with manifests from v0.1 onward.
- Add regression tests for every corrected defect.
- Never run tests against the user's real desktop or package database.
- Use isolated XDG directories and synthetic fixtures.
- Run `cargo fmt --all -- --check`, `cargo clippy --all-targets --all-features -- -D warnings`
  and `cargo test --locked` before opening a pull request.

## Safety gates

`real-install` and `unattended-rotation` are build-time capabilities. They are
disabled by default and must not be enabled for ordinary distribution builds
until the corresponding real-world verifications in `docs/technical-debt.md`
are complete.
