# crates

[![Tests](https://github.com/deepdesert/crates/actions/workflows/tests.yml/badge.svg?branch=main)](https://github.com/deepdesert/crates/actions/workflows/tests.yml?query=branch%3Amain)
[![Coverage](https://codecov.io/gh/deepdesert/crates/branch/main/graph/badge.svg)](https://codecov.io/gh/deepdesert/crates)

Rust crates that the [deepdesert](https://github.com/deepdesert) apps share.

| Crate | What it is |
| ----- | ---------- |
| [icing](icing) | A Mac look on top of iced: the colours, the type and the controls of a native window |
| [mentat](mentat) | Claude Code, Codex and Antigravity for an app: their accounts, quotas and answers |

They are not on crates.io. An app takes one by its tag, as the README of each says.

## Releases

[release-please](https://github.com/googleapis/release-please) makes them. It reads
the titles of the commits on `main`:

*   `fix: ...` and `feat: ...` lead to the next patch version, such as 0.1.1.
*   `feat!: ...`, with the exclamation mark, stands for a change that breaks apps. It
    leads to the next minor version, such as 0.2.0.
*   `docs:`, `ci:`, `test:`, `refactor:` and `chore:` lead to no release.

It keeps one pull request open with the next versions and their changelogs. Merging
that makes the releases and their tags. A commit counts for the crate whose folder it
changes.

## License

[MIT](LICENSE), copyright © 2026 Haris Khan.
