# crates

Rust crates that the [deepdesert](https://github.com/deepdesert) apps share.

| Crate | What it is |
| ----- | ---------- |
| [icing](icing) | A Mac look on top of iced: the colours, the type and the controls of a native window |
| [mentat](mentat) | Claude Code, Codex and Antigravity for an app: their accounts, quotas and answers |

They are not on crates.io. An app takes one by its tag:

```toml
icing = { git = "https://github.com/deepdesert/crates", tag = "icing-v0.1.0" }
```

## License

[MIT](LICENSE), copyright © 2026 Haris Khan.
