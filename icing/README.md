# icing

A Mac look on top of [iced](https://github.com/iced-rs/iced): the colours, the
type and the controls of a native window, in the dark and in the light.

![Two windows side by side, one dark and one light, each with a sidebar, a capsule switch, a settings box and a row of buttons](pictures/gallery.webp)

[Stocrates](https://github.com/deepdesert/stocrates) is drawn with it.

## Use it

<!-- x-release-please-start-version -->
```toml
iced = "0.14"
icing = { git = "https://github.com/deepdesert/crates", tag = "icing-v0.1.0" }
```
<!-- x-release-please-end -->

```rust
use icing::{Colors, Press, push_button};

fn view<'a>(colors: Colors) -> iced::Element<'a, Message> {
    push_button("Save", Press::Default, Some(Message::Save), colors)
}
```

To see all of it, run the gallery:

```sh
cargo run -p icing --example gallery
```

## What is in it

*   **`Colors`**, for the dark and for the light. Take them as they are, or change
    the few that are your own, such as the accent.
*   **Controls**: sidebar items and headings, toolbar buttons with hints, push
    buttons, switches, a capsule, segments, boxes, lines and scrolling panes.
*   **`style`**, the same looks for iced's own widgets.
*   **Words** in the system's sizes, and cut with an ellipsis where they have no
    room.
*   **Icons** as small line drawings: give yours the `Glyph` trait.
*   **The menu bar**, with the feature `menu`: About, Settings, Hide, Quit and the
    Window menu, which iced cannot make by itself.

A control finds its colours through the `Paint` trait. `Colors` are a paint. If
your theme already says whether it is dark, give a type of your own the trait, and
your views need not pass colours on.

## Where it works

It is made for the Mac and has been used nowhere else. The fonts are San Francisco
and Helvetica Neue, which every Mac has.

## License

[MIT](../LICENSE), copyright © 2026 Haris Khan.
