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

#[cfg(test)]
mod tests {
    use super::*;
    use button::Status::{Active, Disabled, Hovered, Pressed};

    const THEME: Theme = Theme::Dark;
    const DARK: Colors = Colors::DARK;
    const LIGHT: Colors = Colors::LIGHT;

    fn fill(style: button::Style) -> Option<Color> {
        match style.background {
            Some(Background::Color(color)) => Some(color),
            _ => None,
        }
    }

    #[test]
    fn a_push_button_shows_what_it_is_for_and_whether_it_can_be_pressed() {
        let look = |press, status| push(press, DARK)(&THEME, status);
        assert_eq!(fill(look(Press::Default, Active)), Some(DARK.accent));
        assert_eq!(look(Press::Default, Active).text_color, DARK.on_accent);
        assert_eq!(fill(look(Press::Danger, Active)), Some(DARK.danger));
        assert_eq!(fill(look(Press::Danger, Hovered)), Some(DARK.danger_hover));
        assert_eq!(fill(look(Press::Plain, Active)), Some(DARK.control));
        for press in [Press::Default, Press::Plain, Press::Danger] {
            // Each changes under the pointer, and all look alike when they are off.
            assert_ne!(fill(look(press, Hovered)), fill(look(press, Active)));
            assert_eq!(fill(look(press, Hovered)), fill(look(press, Pressed)));
            let off = look(press, Disabled);
            assert_eq!((fill(off), off.text_color), (Some(DARK.control), DARK.ink3));
        }
    }

    #[test]
    fn a_chosen_row_keeps_its_bar_whatever_the_pointer_does() {
        for status in [Active, Hovered, Pressed] {
            let chosen = row_item(true, LIGHT)(&THEME, status);
            assert_eq!(fill(chosen), Some(LIGHT.select));
        }
        assert_eq!(fill(row_item(false, LIGHT)(&THEME, Active)), None);
        let over = row_item(false, LIGHT)(&THEME, Hovered);
        assert_eq!(fill(over), Some(LIGHT.hover));
        assert_eq!(fill(tool(LIGHT)(&THEME, Active)), None);
        assert_eq!(fill(tool(LIGHT)(&THEME, Pressed)), Some(LIGHT.hover));
    }

    #[test]
    fn a_colour_gets_stronger_and_never_more_than_solid() {
        assert_eq!(stronger(rgba(0xFFFFFF, 0.2)).a, 0.3);
        assert_eq!(stronger(rgba(0xFFFFFF, 0.9)).a, 1.0);
    }

    #[test]
    fn a_switch_tells_on_from_off_and_whether_it_can_be_moved() {
        use toggler::Status;
        let look = |knob, status| switch(knob, DARK)(&THEME, status);
        let on = Status::Active { is_toggled: true };
        let off = Status::Hovered { is_toggled: false };
        let fixed = Status::Disabled { is_toggled: true };
        for knob in [Knob::White, Knob::Grey] {
            assert_eq!(look(knob, on).background, DARK.accent.into());
            assert_ne!(look(knob, on).background, look(knob, off).background);
            assert_ne!(look(knob, fixed).foreground, look(knob, on).foreground);
        }
        // The grey one has a line around it as long as it is off.
        assert_eq!(look(Knob::Grey, off).background_border_color, DARK.edge);
        let line = look(Knob::Grey, on).background_border_color;
        assert_eq!(line, Color::TRANSPARENT);
        assert_eq!(look(Knob::White, off).background_border_width, 0.0);
    }

    #[test]
    fn a_capsule_is_black_with_the_chosen_side_in_white() {
        let side = |on, faint, status| island_side(on, faint)(&THEME, status);
        assert_eq!(fill(side(true, false, Hovered)), Some(Color::WHITE));
        assert_eq!(side(true, true, Active).text_color, Color::BLACK);
        assert_eq!(fill(side(false, false, Active)), Some(Color::TRANSPARENT));
        assert_ne!(fill(side(false, false, Hovered)), Some(Color::TRANSPARENT));
        let faint = side(false, true, Active).text_color;
        assert_ne!(faint, side(false, false, Active).text_color);
        // On a dark window its edge has to be seen.
        assert!(island(DARK)(&THEME).border.color.a > 0.0);
        assert_eq!(island(LIGHT)(&THEME).border.color.a, 0.0);
    }

    #[test]
    fn a_choice_stands_out_only_where_the_look_says_so() {
        let look = |on, look, colors: Colors| segment(on, look, colors)(&THEME, Active);
        let (raised, flat) = (Segments::RAISED, Segments::FLAT);
        // A shadow is seen in the light alone.
        assert!(look(true, raised, LIGHT).shadow.color.a > 0.0);
        assert_eq!(look(true, raised, DARK).shadow, Shadow::default());
        assert_eq!(look(true, flat, LIGHT).shadow, Shadow::default());
        assert_eq!(look(false, raised, DARK).text_color, DARK.ink2);
        assert_eq!(look(false, flat, DARK).text_color, DARK.ink);
        assert_eq!(fill(look(false, flat, DARK)), None);
        let over = segment(false, flat, DARK)(&THEME, Hovered);
        assert_eq!(fill(over), Some(DARK.hover));
        let lit = fill(look(true, raised, DARK)).unwrap().a;
        assert!(lit > fill(look(true, flat, DARK)).unwrap().a);
    }

    #[test]
    fn a_box_is_filled_with_the_colour_of_what_it_is() {
        let of = |style: container::Style| match style.background {
            Some(Background::Color(color)) => color,
            _ => Color::TRANSPARENT,
        };
        assert_eq!(of(segments(DARK)(&THEME)), DARK.control);
        assert_eq!(of(sidebar(DARK)(&THEME)), DARK.sidebar);
        assert_eq!(of(line(DARK)(&THEME)), DARK.separator);
        assert_eq!(of(group(DARK)(&THEME)), DARK.group);
        assert_eq!(of(tip(DARK)(&THEME)), DARK.sidebar);
        assert!(tip(DARK)(&THEME).shadow.color.a > 0.0);
    }

    #[test]
    fn the_scroll_bar_is_faint_until_the_pointer_is_on_it() {
        use scrollable::Status;
        let bar = |status| {
            let style = scroll(DARK)(&THEME, status);
            style.vertical_rail.scroller.background
        };
        let still = Status::Active {
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        let on_it = |vertical| Status::Hovered {
            is_horizontal_scrollbar_hovered: false,
            is_vertical_scrollbar_hovered: vertical,
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        let held = Status::Dragged {
            is_horizontal_scrollbar_dragged: false,
            is_vertical_scrollbar_dragged: true,
            is_horizontal_scrollbar_disabled: false,
            is_vertical_scrollbar_disabled: false,
        };
        assert_eq!(bar(still), DARK.control.into());
        assert_eq!(bar(on_it(false)), DARK.control.into());
        assert_eq!(bar(on_it(true)), DARK.ink3.into());
        assert_eq!(bar(held), DARK.ink3.into());
    }
}
