//! The colours of a window, and where a control finds them.

use iced::{Color, Theme};

/// A colour as it is written in hexadecimal, such as `0x1E1E1E`.
pub const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The same, let through by so much: 0 cannot be seen, and 1 is solid.
pub const fn rgba(hex: u32, alpha: f32) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, alpha)
}

/// The colours of one appearance. The dark and the light one were each chosen,
/// and neither is the other turned over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Colors {
    pub dark: bool,
    /// The window, behind the panes.
    pub window: Color,
    pub sidebar: Color,
    /// A box that groups things in a pane.
    pub group: Color,
    /// The edge of a box.
    pub edge: Color,
    /// The line between two rows or two parts.
    pub separator: Color,
    /// A row or a control under the pointer.
    pub hover: Color,
    /// The bar behind the chosen item of the sidebar.
    pub select: Color,
    /// A push button, and the bar that segments sit in.
    pub control: Color,
    /// The default button and a switch that is on, and what is drawn on them.
    pub accent: Color,
    pub on_accent: Color,
    /// The icons of the sidebar.
    pub side_icon: Color,
    /// A button that takes something away, and the same under the pointer.
    pub danger: Color,
    pub danger_hover: Color,
    /// Text: what is read, what explains it, and what can be skipped.
    pub ink: Color,
    pub ink2: Color,
    pub ink3: Color,
}

impl Colors {
    pub const DARK: Colors = Colors {
        dark: true,
        window: rgb(0x1E1E1E),
        sidebar: rgb(0x2A2A2C),
        group: rgb(0x262628),
        edge: rgba(0xFFFFFF, 0.09),
        separator: rgba(0xFFFFFF, 0.10),
        hover: rgba(0xFFFFFF, 0.06),
        select: rgba(0xFFFFFF, 0.11),
        control: rgba(0xFFFFFF, 0.13),
        accent: rgb(0x2B8CFF),
        on_accent: rgb(0xFFFFFF),
        side_icon: rgb(0x2B8CFF),
        danger: rgb(0xC23B39),
        danger_hover: rgb(0xEF5350),
        ink: rgb(0xE8E8EA),
        ink2: rgb(0xA0A0A6),
        ink3: rgb(0x7E7E84),
    };

    pub const LIGHT: Colors = Colors {
        dark: false,
        window: rgb(0xFFFFFF),
        sidebar: rgb(0xEEEEF0),
        group: rgb(0xF5F5F7),
        edge: rgba(0x000000, 0.08),
        separator: rgba(0x000000, 0.10),
        hover: rgba(0x000000, 0.045),
        select: rgba(0x000000, 0.08),
        control: rgba(0x000000, 0.07),
        accent: rgb(0x0A70E8),
        on_accent: rgb(0xFFFFFF),
        side_icon: rgb(0x0A70E8),
        danger: rgb(0xC23B39),
        danger_hover: rgb(0xD9413F),
        ink: rgb(0x1D1D1F),
        ink2: rgb(0x66666B),
        ink3: rgb(0x86868B),
    };
}

/// Where a control gets its colours from when it is drawn.
///
/// `Colors` are a paint themselves. An app whose theme says which appearance is
/// on gives a type of its own this trait, and its views then pass no colours on.
pub trait Paint: Copy + 'static {
    fn colors(self, theme: &Theme) -> Colors;
}

impl Paint for Colors {
    fn colors(self, _theme: &Theme) -> Colors {
        self
    }
}

/// The colour of some words or of an icon: a colour, or a way to find one when
/// the theme is known.
pub trait Shade: Copy + 'static {
    fn color(self, theme: &Theme) -> Color;
}

impl Shade for Color {
    fn color(self, _theme: &Theme) -> Color {
        self
    }
}

/// One of a paint's colours.
#[derive(Clone, Copy)]
pub(crate) struct Of<P>(pub P, pub fn(Colors) -> Color);

impl<P: Paint> Shade for Of<P> {
    fn color(self, theme: &Theme) -> Color {
        (self.1)(self.0.colors(theme))
    }
}
