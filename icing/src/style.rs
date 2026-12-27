//! The looks of the controls, for iced's own widgets.

use crate::colors::{Colors, Paint, rgb, rgba};
use iced::widget::{button, container, scrollable, toggler};
use iced::{Background, Color, Shadow, Theme, Vector, border};

/// Whether the pointer is on a button.
pub fn over(status: button::Status) -> bool {
    matches!(status, button::Status::Hovered | button::Status::Pressed)
}

/// A colour half as strong again, for a control under the pointer.
pub fn stronger(color: Color) -> Color {
    Color {
        a: (color.a * 1.5).min(1.0),
        ..color
    }
}

/// A row that is chosen by pressing it: an item of the sidebar, or a row of a
/// list. The chosen one sits on a rounded bar.
pub fn row_item(
    chosen: bool,
    paint: impl Paint,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        button::Style {
            background: if chosen {
                Some(Background::Color(colors.select))
            } else if over(status) {
                Some(Background::Color(colors.hover))
            } else {
                None
            },
            text_color: colors.ink,
            border: border::rounded(6.0),
            ..button::Style::default()
        }
    }
}

/// A button that is an icon with no border, which lights up under the pointer.
pub fn tool(paint: impl Paint) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        button::Style {
            background: over(status).then_some(Background::Color(colors.hover)),
            text_color: colors.ink,
            border: border::rounded(7.0),
            ..button::Style::default()
        }
    }
}

/// How a push button looks: the default one of a part, which takes the accent,
/// or any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Default,
    Plain,
    /// It takes something away.
    Danger,
}

/// A push button, in the shape the system gives one.
pub fn push(press: Press, paint: impl Paint) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        let enabled = status != button::Status::Disabled;
        let (fill, ink) = match press {
            Press::Default if enabled => (
                if over(status) {
                    Color {
                        a: 0.88,
                        ..colors.accent
                    }
                } else {
                    colors.accent
                },
                colors.on_accent,
            ),
            Press::Danger if enabled => (
                if over(status) {
                    colors.danger_hover
                } else {
                    colors.danger
                },
                Color::WHITE,
            ),
            _ => (
                if over(status) && enabled {
                    stronger(colors.control)
                } else {
                    colors.control
                },
                if enabled { colors.ink } else { colors.ink3 },
            ),
        };
        button::Style {
            background: Some(Background::Color(fill)),
            text_color: ink,
            border: border::rounded(6.0),
            ..button::Style::default()
        }
    }
}

/// The knob of a switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Knob {
    /// White, as the system's own. For an accent that is a strong colour.
    White,
    /// Grey until the switch is on, with a line around the switch. For an
    /// accent that is grey itself, and would not tell on from off alone.
    Grey,
}

/// A switch that is on or off.
pub fn switch(knob: Knob, paint: impl Paint) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        let (on, fixed) = match status {
            toggler::Status::Active { is_toggled } | toggler::Status::Hovered { is_toggled } => {
                (is_toggled, false)
            }
            toggler::Status::Disabled { is_toggled } => (is_toggled, true),
        };
        let fill = if on { colors.accent } else { colors.control };
        let plain = toggler::Style {
            background: Background::Color(fill),
            background_border_width: 0.0,
            background_border_color: Color::TRANSPARENT,
            foreground: Background::Color(Color {
                a: if fixed { 0.35 } else { 1.0 },
                ..Color::WHITE
            }),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: None,
            border_radius: None,
            padding_ratio: 0.1,
        };
        match knob {
            Knob::White => plain,
            Knob::Grey => {
                let there = if fixed { 0.45 } else { 1.0 };
                let face = if on { colors.on_accent } else { colors.ink3 };
                toggler::Style {
                    background: Background::Color(fill.scale_alpha(there)),
                    background_border_width: 1.0,
                    background_border_color: if on { Color::TRANSPARENT } else { colors.edge },
                    foreground: Background::Color(face.scale_alpha(there)),
                    padding_ratio: 0.12,
                    ..plain
                }
            }
        }
    }
}

/// One side of a capsule: black, with the chosen side in white. A faint side is
/// one with nothing behind it.
pub fn island_side(on: bool, faint: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| button::Style {
        background: Some(Background::Color(if on {
            Color::WHITE
        } else if over(status) {
            rgb(0x2A2A2C)
        } else {
            Color::TRANSPARENT
        })),
        text_color: if on {
            Color::BLACK
        } else if faint {
            rgb(0x7E7E84)
        } else {
            rgb(0xC9C9CE)
        },
        border: border::rounded(999.0),
        ..button::Style::default()
    }
}

/// The capsule that the sides sit in.
pub fn island(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    move |theme| container::Style {
        background: Some(Background::Color(Color::BLACK)),
        border: border::rounded(999.0)
            .color(if paint.colors(theme).dark {
                rgba(0xFFFFFF, 0.16)
            } else {
                Color::TRANSPARENT
            })
            .width(1.0),
        ..container::Style::default()
    }
}

/// How a row of choices is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segments {
    /// The room above and beside the words of a choice.
    pub padding: [f32; 2],
    /// The room between two choices.
    pub spacing: f32,
    /// How bright the chosen one is in the dark, from 0 to 1.
    pub lit: f32,
    /// Whether the chosen one stands out from the bar: it throws a shadow in
    /// the light, and the words of the others step back.
    pub raised: bool,
}

impl Segments {
    /// As in a settings row of the system.
    pub const RAISED: Segments = Segments {
        padding: [3.0, 14.0],
        spacing: 2.0,
        lit: 0.24,
        raised: true,
    };
    /// Quieter, for a toolbar.
    pub const FLAT: Segments = Segments {
        padding: [4.0, 11.0],
        spacing: 1.0,
        lit: 0.18,
        raised: false,
    };
}

/// One choice of a row of them: lit when it is the one that is on.
pub fn segment(
    on: bool,
    look: Segments,
    paint: impl Paint,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        button::Style {
            background: if on {
                Some(Background::Color(if colors.dark {
                    rgba(0xFFFFFF, look.lit)
                } else {
                    rgb(0xFFFFFF)
                }))
            } else if over(status) {
                Some(Background::Color(colors.hover))
            } else {
                None
            },
            text_color: if on || !look.raised {
                colors.ink
            } else {
                colors.ink2
            },
            border: border::rounded(5.0),
            shadow: if on && look.raised && !colors.dark {
                Shadow {
                    color: rgba(0x000000, 0.16),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 2.0,
                }
            } else {
                Shadow::default()
            },
            ..button::Style::default()
        }
    }
}

/// The bar that the choices sit in.
pub fn segments(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    filled(paint, |colors| colors.control, 7.0)
}

/// The sidebar.
pub fn sidebar(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    filled(paint, |colors| colors.sidebar, 0.0)
}

/// A line one pixel thick, across or down.
pub fn line(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    filled(paint, |colors| colors.separator, 0.0)
}

/// A box filled with one of the colours, with corners that round.
fn filled(
    paint: impl Paint,
    which: fn(Colors) -> Color,
    radius: f32,
) -> impl Fn(&Theme) -> container::Style {
    move |theme| container::Style {
        background: Some(Background::Color(which(paint.colors(theme)))),
        border: border::rounded(radius),
        ..container::Style::default()
    }
}

/// A box that groups things in a pane.
pub fn group(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let colors = paint.colors(theme);
        container::Style {
            background: Some(Background::Color(colors.group)),
            border: border::rounded(10.0).color(colors.edge).width(1.0),
            ..container::Style::default()
        }
    }
}

/// What a control says about itself after the pointer has rested on it.
pub fn tip(paint: impl Paint) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let colors = paint.colors(theme);
        container::Style {
            background: Some(Background::Color(colors.sidebar)),
            border: border::rounded(5.0).color(colors.edge).width(1.0),
            shadow: Shadow {
                color: rgba(0x000000, 0.3),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
            ..container::Style::default()
        }
    }
}

/// The scroll bar: thin, and faint until the pointer is on it.
pub fn scroll(paint: impl Paint) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let colors = paint.colors(theme);
        let over = match status {
            scrollable::Status::Hovered {
                is_horizontal_scrollbar_hovered,
                is_vertical_scrollbar_hovered,
                ..
            } => is_horizontal_scrollbar_hovered || is_vertical_scrollbar_hovered,
            scrollable::Status::Dragged { .. } => true,
            scrollable::Status::Active { .. } => false,
        };
        let rail = scrollable::Rail {
            background: None,
            border: border::rounded(4.0),
            scroller: scrollable::Scroller {
                background: Background::Color(if over { colors.ink3 } else { colors.control }),
                border: border::rounded(4.0),
            },
        };
        let mut style = scrollable::default(theme, status);
        style.container = container::Style::default();
        style.vertical_rail = rail;
        style.horizontal_rail = rail;
        style
    }
}
