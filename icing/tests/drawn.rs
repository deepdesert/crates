//! The controls as they are drawn, in both appearances: the colours that the
//! words on them do not tell. Nothing opens a window.

use iced::mouse::Cursor;
use iced::time::{Duration, Instant};
use iced::widget::{column, container, row, tooltip};
use iced::{Color, Element, Fill, Font, Point, Rectangle, Size, Theme, mouse};
use iced_test::core::renderer::{Headless, Style};
use iced_test::core::{Event, clipboard};
use iced_test::renderer::Renderer;
use iced_test::runtime::{UserInterface, user_interface::Cache};
use icing::{
    Colors, Knob, Paint, Press, Segments, Side, cut, divider, drawings, figure, fit, font, group,
    head, hint, icon, island, one_line, push_button, scroll, scroll_both, segmented, separator,
    side_heading, side_item, small, switch, title, tool_button,
};

const SIZE: (f32, f32) = (700.0, 560.0);

/// Takes the colours from the theme, as an app does that has two of them.
#[derive(Clone, Copy)]
struct ByTheme;

impl Paint for ByTheme {
    fn colors(self, theme: &Theme) -> Colors {
        if theme.extended_palette().is_dark {
            Colors::DARK
        } else {
            Colors::LIGHT
        }
    }
}

/// Every control there is.
fn window<'a>(ready: bool) -> Element<'a, u8> {
    let paint = ByTheme;
    let message = |n: u8| ready.then_some(n);
    let sides = [
        Side::new(1, "Left"),
        Side {
            faint: true,
            note: Some("none"),
            ..Side::new(2, "Right")
        },
    ];
    let choices = || [(1, "One"), (2, "Two")];
    let turn = |_: bool| 9;
    let sidebar = container(column![
        side_heading("Places", paint),
        side_item(drawings::REFRESH, "Home", Some(3), true, message(1), paint),
        side_item(drawings::STOP, "Away", None, false, message(2), paint),
    ])
    .width(180)
    .height(Fill)
    .style(icing::style::sidebar(paint));
    let buttons = row![
        push_button("Save", Press::Default, message(3), paint),
        push_button("Cancel", Press::Plain, message(4), paint),
        push_button("Delete", Press::Danger, message(5), paint),
        tool_button(drawings::CLOSE, "Close it", message(6), paint),
        hint(
            icon(drawings::WARNING, 14.0, Color::WHITE),
            "Look",
            tooltip::Position::Top,
            paint
        ),
    ];
    let switches = row![
        switch(true, Some(turn), Knob::White, paint),
        switch(false, Some(turn), Knob::Grey, paint),
        switch(true, None::<fn(bool) -> u8>, Knob::Grey, paint),
        switch(false, None::<fn(bool) -> u8>, Knob::White, paint),
    ];
    let words = column![
        title("A part", paint),
        head("Column", paint),
        small("Small print", paint),
        figure("1,234.50", font::TEXT, Color::WHITE),
        one_line(cut("A long line of words", 13.0, 60.0), 13.0, Color::WHITE),
        fit(
            "Words that end where the room does",
            13.0,
            font::BODY,
            Color::WHITE
        ),
    ];
    let pane = column![
        buttons.spacing(8),
        switches.spacing(8),
        island(sides, &1, 14.0, |side| side, paint),
        segmented(choices(), 1, Some(|n| n), Segments::RAISED, paint),
        segmented(choices(), 2, None::<fn(u8) -> u8>, Segments::FLAT, paint),
        separator(paint),
        row![container(words).width(120), divider(paint)].height(120),
        group("In a box", paint).padding(8),
        container(scroll(container("Long").height(400), paint)).height(50),
        container(scroll_both(
            container("Wide").width(2000).height(400),
            paint
        ))
        .height(50),
    ];
    row![sidebar, container(pane.spacing(8)).padding(10)].into()
}

struct Picture(Vec<u8>);

impl Picture {
    fn at(&self, spot: Point) -> [u8; 3] {
        let from = (spot.y as usize * SIZE.0 as usize + spot.x as usize) * 4;
        [self.0[from], self.0[from + 1], self.0[from + 2]]
    }

    fn differs(&self, other: &Picture) -> usize {
        let dots = |of: &'_ Picture| of.0.as_chunks::<4>().0.to_vec();
        let both = dots(self).into_iter().zip(dots(other));
        both.filter(|(a, b)| a != b).count()
    }
}

/// Draws the controls, with the pointer somewhere on them for so long.
fn draw(theme: &Theme, ready: bool, pointer: Option<(Point, Duration)>) -> Picture {
    let new = Renderer::new(Font::default(), 16.0.into(), None);
    let mut renderer = iced_test::futures::futures::executor::block_on(new).unwrap();
    let size = Size::new(SIZE.0, SIZE.1);
    let mut window = UserInterface::build(window(ready), size, Cache::default(), &mut renderer);
    let cursor = pointer.map_or(Cursor::Unavailable, |(spot, _)| Cursor::Available(spot));
    let mut happens = |event: Event| {
        let _ = window.update(
            &[event],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
    };
    if let Some((position, rests)) = pointer {
        happens(Event::Mouse(mouse::Event::CursorMoved { position }));
        std::thread::sleep(rests);
    }
    let now = Instant::now();
    happens(Event::Window(iced::window::Event::RedrawRequested(now)));
    let base = iced::theme::Base::base(theme);
    let style = Style {
        text_color: base.text_color,
    };
    window.draw(&mut renderer, theme, &style, cursor);
    let dots = Size::new(SIZE.0 as u32, SIZE.1 as u32);
    Picture(renderer.screenshot(dots, 1.0, base.background_color))
}

/// Where some words stand.
fn place(words: &str) -> Rectangle {
    let mut screen =
        iced_test::Simulator::with_size(iced_test::core::Settings::default(), SIZE, window(true));
    screen.find(words).unwrap().visible_bounds().unwrap()
}

/// A spot of a button beside its words.
fn beside(words: &str) -> Point {
    let place = place(words);
    Point::new(place.x - 4.0, place.center_y())
}

fn near(found: [u8; 3], color: Color) -> bool {
    let wanted = color.into_rgba8();
    (0..3).all(|i| found[i].abs_diff(wanted[i]) <= 6)
}

const LOOKS: [(Theme, Colors); 2] = [(Theme::Dark, Colors::DARK), (Theme::Light, Colors::LIGHT)];

#[test]
fn the_controls_take_their_colours_from_the_theme() {
    for (theme, colors) in LOOKS {
        let picture = draw(&theme, true, None);
        assert!(near(picture.at(Point::new(60.0, 500.0)), colors.sidebar));
        assert!(near(picture.at(beside("Save")), colors.accent));
        assert!(near(picture.at(beside("Delete")), colors.danger));
        // The chosen side of a capsule is white, and the other one is black.
        assert!(near(picture.at(beside("Left")), Color::WHITE));
        assert!(near(picture.at(beside("Right")), Color::BLACK));
    }
}

#[test]
fn a_control_that_cannot_be_pressed_has_no_strong_colour() {
    for (theme, colors) in LOOKS {
        let picture = draw(&theme, false, None);
        for (words, color) in [("Save", colors.accent), ("Delete", colors.danger)] {
            assert!(!near(picture.at(beside(words)), color), "{words}");
        }
    }
}

#[test]
fn a_control_under_the_pointer_lights_up_and_says_what_it_does() {
    let theme = Theme::Dark;
    let still = draw(&theme, true, None);
    for words in ["Save", "Cancel", "Delete", "Away", "Right", "Two"] {
        let spot = beside(words);
        let lit = draw(&theme, true, Some((spot, Duration::ZERO)));
        assert_ne!(lit.at(spot), still.at(spot), "{words}");
    }
    // The button that is an icon stands right of "Delete". Its words come on a
    // box of their own, which is larger than the light on the button.
    let delete = place("Delete");
    let spot = Point::new(
        delete.x + delete.width + 14.0 + 8.0 + 16.0,
        delete.center_y(),
    );
    let lit = draw(&theme, true, Some((spot, Duration::ZERO)));
    let said = draw(&theme, true, Some((spot, Duration::from_millis(600))));
    assert!(lit.differs(&still) > 300);
    assert!(said.differs(&lit) > 300, "{}", said.differs(&lit));
}
