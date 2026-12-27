//! A Mac look on top of [iced](https://github.com/iced-rs/iced).
//!
//! A window drawn with it looks as a Mac app does: the system font at 13 points,
//! a sidebar at the left that runs up under the window's three buttons, panes
//! that scroll on their own, and controls in the shapes the system uses.
//!
//! *   [`Colors`] holds the colours of one appearance. Take [`Colors::DARK`] and
//!     [`Colors::LIGHT`] as they are, or change the few that are your own.
//! *   The controls take a [`Paint`], which is where they get their colours from:
//!     a `Colors`, or something of your own that looks at the theme.
//! *   [`style`] has the same looks for iced's own widgets.
//! *   Icons are drawings on a square of 16 units. Give yours the [`Glyph`] trait,
//!     and make them with [`drawing!`].
//! *   `menu`, with the feature of that name, fills the menu bar.
//!
//! ```
//! use icing::{Colors, Press, push_button};
//!
//! #[derive(Debug, Clone)]
//! enum Message {
//!     Save,
//! }
//!
//! fn view<'a>(colors: Colors) -> iced::Element<'a, Message> {
//!     push_button("Save", Press::Default, Some(Message::Save), colors)
//! }
//! ```

mod colors;
mod controls;
mod glyph;
#[cfg(feature = "menu")]
pub mod menu;
pub mod style;
mod words;

pub mod font;

pub use colors::{Colors, Paint, Shade, rgb, rgba};
pub use controls::{
    Knob, Press, Segments, Side, divider, group, hint, icon, island, push_button, scroll,
    scroll_both, segmented, separator, side_heading, side_item, switch, tool_button,
};
pub use glyph::{Glyph, drawings};
pub use words::{
    cut, cut_to, figure, fit, head, label, letters_in, one_line, small, title, width_of,
};
