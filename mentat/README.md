# mentat

The AI programs on a Mac, for an app that wants to use them: Claude Code, Codex
and Antigravity, with their accounts, quotas and answers.

In Dune a mentat is a person who does the work of a computer. A house keeps one,
asks it, and has to look after it. This crate does that for the programs.
[Stocrates](https://github.com/deepdesert/stocrates) uses it.

## Use it

<!-- x-release-please-start-version -->
```toml
mentat = { git = "https://github.com/deepdesert/crates", tag = "mentat-v0.2.1" }
```
<!-- x-release-please-end -->

```rust
use mentat::{App, Provider, Tool};

let app = App::new("my-app", "My App", "1.0.0", folder);
if let Some(file) = mentat::here(Provider::Claude) {
    let claude = Tool::new(Provider::Claude, file, &app, None);
    if let Some(look) = claude.look().await {
        println!("signed in: {}, {:?}", look.login.signed_in, look.usage);
    }
}
```

To see what it finds on your Mac, and to have a program answer:

```sh
cargo run -p mentat --example quotas
cargo run -p mentat --example ask -- claude "What is a mentat?"
```

## What is in it

*   **Finding the programs**, also for an app that was opened from the Finder and
    knows nothing of the folders that installers use.
*   **Quotas**: how much of each limit is used, and when it starts again. Asking
    costs nothing.
*   **Accounts**: several for each program, kept apart in a folder of their own.
    The login that a program has outside your app stays as it is.
*   **Signing in**: the program does it. You get the link to show.
*   **Models**: the ones the plan has, and how hard each can be told to think.
*   **Chat**: a conversation in which the answer comes piece by piece, with what
    was looked up. The program has the web and the tools you give it. It runs no
    commands and opens no files. One that ends by itself is started again with
    the next question, and is told what was said before.
*   **Answers in a form**: give a JSON Schema and get JSON.

It reads no password and no token. Everything that has to do with a login is left
to the programs.

| | Quota | Accounts | Sign-in | Chat |
| --- | --- | --- | --- | --- |
| Claude Code | yes | yes | with the feature `claude-sign-in` | yes |
| Codex | yes | yes | yes | yes |
| Antigravity | yes | one for the whole Mac | no | not yet |

## What the makers allow

Read their pages before you ship an app. They change, and this is not legal
advice.

*   **Anthropic** asks developers to use API keys. It lets no other developer offer
    a login to Claude in an app, or send requests through the plans of its users.
    People may sign in to the unmodified Claude Code with a plan of their own. That
    is why `claude-sign-in` is off. See
    [Legal and compliance](https://code.claude.com/docs/en/legal-and-compliance).
*   **OpenAI** offers `codex app-server` for building Codex into a product, and
    wants to know which one it is. The name you give `App` tells it. See
    [Codex App Server](https://developers.openai.com/codex/app-server).
*   **Google** allows other software to run the unmodified Antigravity CLI. It
    forbids using its login anywhere else. See its
    [FAQ](https://antigravity.google/docs/faq).

None of the three has a part in this crate. Their names belong to them.

## Where it works

It is made for the Mac and has been used nowhere else. The programs change often,
and what they say is read in the form it had with Claude Code 2.1.358 and Codex
0.171.0. Antigravity was only tested with made-up answers.

## License

[MIT](../LICENSE), copyright © 2026 Haris Khan.
