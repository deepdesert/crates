//! The controls that every part of a window is built from.

use crate::colors::{Of, Paint, Shade};
use crate::glyph::Glyph;
pub use crate::style::{Knob, Press, Segments};
use crate::words::{figure, label};
use crate::{font, style};
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{
    Column, Container, Row, Scrollable, button, container, row, scrollable, space, svg, text,
    toggler, tooltip,
};
use iced::{Center, Element, Fill, Theme};
use std::borrow::Cow;
use std::time::Duration;

/// How long the pointer rests on a control before it says what it does.
const MOMENT: Duration = Duration::from_millis(500);

/// An icon, at a size and in a colour.
pub fn icon<'a, Message: 'a>(
    which: impl Glyph,
    size: f32,
    shade: impl Shade,
) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(which.bytes()))
        .width(size)
        .height(size)
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(shade.color(theme)),
        })
        .into()
}

/// An item of the sidebar: an icon, a name, and a count at the right when there
/// is one. The chosen item sits on a rounded bar. Without a message it is grey
/// and cannot be pressed.
pub fn side_item<'a, Message: Clone + 'a>(
    which: impl Glyph,
    name: &'a str,
    count: Option<usize>,
    chosen: bool,
    message: Option<Message>,
    paint: impl Paint,
) -> Element<'a, Message> {
    let (picture, words) = if message.is_some() {
        (
            Of(paint, |colors| colors.side_icon),
            Of(paint, |colors| colors.ink),
        )
    } else {
        (
            Of(paint, |colors| colors.ink3),
            Of(paint, |colors| colors.ink3),
        )
    };
    let mut line = row![
        icon(which, 15.0, picture),
        label(name, font::TEXT, words),
        space().width(Fill)
    ]
    .spacing(8)
    .align_y(Center);
    if let Some(count) = count.filter(|count| *count > 0) {
        let grey = Of(paint, |colors| colors.ink2);
        line = line.push(figure(count.to_string(), 12.0, grey));
    }
    button(line)
        .padding([6, 9])
        .width(Fill)
        .on_press_maybe(message)
        .style(style::row_item(chosen, paint))
        .into()
}

/// A heading in the sidebar.
pub fn side_heading<'a, Message: 'a>(name: &'a str, paint: impl Paint) -> Element<'a, Message> {
    let grey = Of(paint, |colors| colors.ink3);
    container(label(name, font::SMALL, grey).font(font::STRONG))
        .padding([4, 9])
        .into()
}

/// A control with words that show beside it once the pointer has rested on it.
pub fn hint<'a, Message: 'a>(
    control: impl Into<Element<'a, Message>>,
    says: impl text::IntoFragment<'a>,
    side: tooltip::Position,
    paint: impl Paint,
) -> Element<'a, Message> {
    let words = label(says, font::SMALL, Of(paint, |colors| colors.ink));
    tooltip(
        control,
        container(words).padding([4, 8]).style(style::tip(paint)),
        side,
    )
    .gap(4)
    .delay(MOMENT)
    .into()
}

/// A button in the toolbar: an icon with no border, which lights up under the
/// pointer and says what it does after a moment.
pub fn tool_button<'a, Message: Clone + 'a>(
    which: impl Glyph,
    says: &'a str,
    message: Option<Message>,
    paint: impl Paint,
) -> Element<'a, Message> {
    let ink = if message.is_some() {
        Of(paint, |colors| colors.ink)
    } else {
        Of(paint, |colors| colors.ink3)
    };
    let face = button(icon(which, 16.0, ink))
        .padding([6, 8])
        .on_press_maybe(message)
        .style(style::tool(paint));
    hint(face, says, tooltip::Position::Bottom, paint)
}

/// A push button, in the shape and size the system gives one.
pub fn push_button<'a, Message: Clone + 'a>(
    name: impl text::IntoFragment<'a>,
    press: Press,
    message: Option<Message>,
    paint: impl Paint,
) -> Element<'a, Message> {
    let weight = if press == Press::Default {
        font::MEDIUM
    } else {
        font::BODY
    };
    button(text(name).size(font::TEXT).font(weight))
        .padding([4, 14])
        .on_press_maybe(message)
        .style(style::push(press, paint))
        .into()
}

/// The system's switch for something that is on or off. Without a message it
/// cannot be moved.
pub fn switch<'a, Message: 'a>(
    on: bool,
    message: Option<impl Fn(bool) -> Message + 'a>,
    knob: Knob,
    paint: impl Paint,
) -> Element<'a, Message> {
    toggler(on)
        .size(17)
        .on_toggle_maybe(message)
        .style(style::switch(knob, paint))
        .into()
}

/// One side of a capsule.
#[derive(Debug, Clone)]
pub struct Side<'a, T> {
    pub value: T,
    pub name: Cow<'a, str>,
    /// Drawn fainter: there is nothing behind this side.
    pub faint: bool,
    /// A word or two under the name.
    pub note: Option<&'a str>,
}

impl<'a, T> Side<'a, T> {
    pub fn new(value: T, name: impl Into<Cow<'a, str>>) -> Self {
        Self {
            value,
            name: name.into(),
            faint: false,
            note: None,
        }
    }
}

/// A switch between choices in the shape of a capsule: black, with the chosen
/// side in white. `beside` is the room at each side of a name.
pub fn island<'a, T: PartialEq, Message: Clone + 'a>(
    sides: impl IntoIterator<Item = Side<'a, T>>,
    current: &T,
    beside: f32,
    message: impl Fn(T) -> Message,
    paint: impl Paint,
) -> Element<'a, Message> {
    let mut all = Row::new().spacing(2).align_y(Center);
    for side in sides {
        let on = side.value == *current;
        let name = text(side.name).size(12).font(font::MEDIUM);
        // The capsule keeps its height: a side with a note has less room around
        // its words.
        let face = match side.note {
            None => button(name).padding([5.0, beside]),
            Some(note) => button(
                Column::new()
                    .align_x(Center)
                    .push(name)
                    .push(text(note).size(9).line_height(1.0)),
            )
            .padding([0.0, beside - 2.0]),
        };
        all = all.push(
            face.on_press(message(side.value))
                .style(style::island_side(on, side.faint)),
        );
    }
    container(all).padding(3).style(style::island(paint)).into()
}

/// A choice between a few words, in the shape the system gives one: a bar with
/// the chosen one lit. Without a message it only shows what is chosen.
pub fn segmented<'a, T: Copy + PartialEq, Message: Clone + 'a, Words: text::IntoFragment<'a>>(
    choices: impl IntoIterator<Item = (T, Words)>,
    current: T,
    message: Option<impl Fn(T) -> Message>,
    look: Segments,
    paint: impl Paint,
) -> Element<'a, Message> {
    let mut all = Row::new().spacing(look.spacing);
    for (choice, words) in choices {
        let on = choice == current;
        let weight = if on { font::MEDIUM } else { font::BODY };
        let words = text(words)
            .size(12)
            .font(weight)
            .wrapping(text::Wrapping::None);
        all = all.push(
            button(words)
                .padding(look.padding)
                .on_press_maybe(message.as_ref().map(|message| message(choice)))
                .style(style::segment(on, look, paint)),
        );
    }
    container(all)
        .padding(2)
        .style(style::segments(paint))
        .into()
}

/// A box that groups things in a pane.
pub fn group<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    paint: impl Paint,
) -> Container<'a, Message> {
    container(content).style(style::group(paint))
}

/// A line across, one pixel thick.
pub fn separator<'a, Message: 'a>(paint: impl Paint) -> Element<'a, Message> {
    container(space())
        .width(Fill)
        .height(1)
        .style(style::line(paint))
        .into()
}

/// A line down, one pixel thick.
pub fn divider<'a, Message: 'a>(paint: impl Paint) -> Element<'a, Message> {
    container(space())
        .width(1)
        .height(Fill)
        .style(style::line(paint))
        .into()
}

fn thin() -> Scrollbar {
    Scrollbar::new().width(6).scroller_width(6).margin(2)
}

/// A pane that scrolls up and down on its own.
pub fn scroll<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    paint: impl Paint,
) -> Scrollable<'a, Message> {
    scrollable(content)
        .direction(Direction::Vertical(thin()))
        .style(style::scroll(paint))
        .width(Fill)
}

/// A pane that scrolls both ways on its own.
pub fn scroll_both<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    paint: impl Paint,
) -> Scrollable<'a, Message> {
    scroll(content, paint).direction(Direction::Both {
        vertical: thin(),
        horizontal: thin(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::colors::Colors;
    use crate::glyph::drawings;
    use iced::widget::column;

    #[derive(Debug, Clone, PartialEq)]
    enum Asked {
        Home,
        Save,
        Side(u8),
        Choice(u8),
    }

    fn window<'a>(ready: bool) -> Element<'a, Asked> {
        let colors = Colors::DARK;
        let sides = [Side::new(1, "Left"), Side::new(2, "Right")];
        let choices = [(1, "One"), (2, "Two")];
        let look = Segments::RAISED;
        column![
            side_heading("Places", colors),
            side_item(
                drawings::REFRESH,
                "Home",
                Some(3),
                true,
                ready.then_some(Asked::Home),
                colors
            ),
            push_button("Save", Press::Default, ready.then_some(Asked::Save), colors),
            island(sides, &1, 14.0, Asked::Side, colors),
            segmented(choices, 1, Some(Asked::Choice), look, colors),
        ]
        .into()
    }

    /// What pressing these words asks for.
    fn pressed(ready: bool, words: &str) -> Vec<Asked> {
        let mut screen = iced_test::simulator(window(ready));
        screen.click(words).expect("the words are on the screen");
        screen.into_messages().collect()
    }

    #[test]
    fn a_press_asks_for_what_the_control_is_for() {
        assert_eq!(pressed(true, "Home"), [Asked::Home]);
        assert_eq!(pressed(true, "Save"), [Asked::Save]);
        assert_eq!(pressed(true, "Right"), [Asked::Side(2)]);
        assert_eq!(pressed(true, "Two"), [Asked::Choice(2)]);
    }

    #[test]
    fn a_control_without_a_message_cannot_be_pressed() {
        assert!(pressed(false, "Home").is_empty());
        assert!(pressed(false, "Save").is_empty());
    }

    #[test]
    fn a_count_of_none_is_not_shown() {
        let item = |count| -> Element<'_, Asked> {
            side_item(drawings::STOP, "Home", count, false, None, Colors::LIGHT)
        };
        assert!(iced_test::simulator(item(Some(7))).find("7").is_ok());
        assert!(iced_test::simulator(item(Some(0))).find("0").is_err());
    }
}
