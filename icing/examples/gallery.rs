//! Every control, in the dark and in the light.
//!
//! ```sh
//! cargo run -p icing --example gallery
//! cargo run -p icing --example gallery -- --picture gallery.png
//! ```
//!
//! The second makes a picture of it without opening a window.

use iced::widget::{column, container, row, space};
use iced::{Center, Element, Fill, Size, Theme};
use icing::{
    Colors, Glyph, Knob, Press, Segments, Side, divider, drawing, drawings, figure, font, group,
    head, island, label, push_button, segmented, separator, side_heading, side_item, small, style,
    switch, title, tool_button,
};

const SIZE: Size = Size::new(1240.0, 430.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Icon {
    Home,
    List,
    Refresh,
}

impl Glyph for Icon {
    fn bytes(self) -> &'static [u8] {
        match self {
            Icon::Home => {
                drawing!(r#"<path d="M2.4 7.4 8 2.6l5.6 4.800M4 6.400v6.800h8V6.400"/>"#)
            }
            Icon::List => drawing!(
                r#"<path d="M5.600 4h8.400M5.600 8h8.400M5.600 12h8.400"/><path d="M2.400 4h.1M2.400 8h.1M2.400 12h.1" stroke-width="1.900"/>"#
            ),
            Icon::Refresh => drawings::REFRESH,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    Place(Icon),
    Side(u8),
    Look(u8),
    Turn(bool),
    Nothing,
}

struct Gallery {
    place: Icon,
    side: u8,
    look: u8,
    on: bool,
}

impl Default for Gallery {
    fn default() -> Self {
        Self {
            place: Icon::Home,
            side: 1,
            look: 2,
            on: true,
        }
    }
}

impl Gallery {
    fn update(&mut self, message: Message) {
        match message {
            Message::Place(place) => self.place = place,
            Message::Side(side) => self.side = side,
            Message::Look(look) => self.look = look,
            Message::Turn(on) => self.on = on,
            Message::Nothing => {}
        }
    }

    fn view(&self) -> Element<'_, Message> {
        row![self.window(Colors::DARK), self.window(Colors::LIGHT)].into()
    }

    /// One window, in one appearance.
    fn window(&self, colors: Colors) -> Element<'_, Message> {
        let place = |icon: Icon, name: &'static str, count: Option<usize>| {
            let go = Some(Message::Place(icon));
            side_item(icon, name, count, self.place == icon, go, colors)
        };
        let side = column![
            space().height(36),
            side_heading("Places", colors),
            place(Icon::Home, "Home", None),
            place(Icon::List, "Holdings", Some(12)),
            side_item(drawings::STOP, "Not yet", None, false, None, colors),
        ]
        .spacing(1);
        let toolbar = row![
            title("Home", colors),
            space().width(Fill),
            island(
                [Side::new(1, "By weight"), Side::new(2, "By change")],
                &self.side,
                14.0,
                Message::Side,
                colors
            ),
            space().width(Fill),
            tool_button(Icon::Refresh, "Ask again", Some(Message::Nothing), colors),
        ]
        .align_y(Center);
        let line = |name: &'static str, about: &'static str, control| {
            row![
                column![
                    label(name, font::TEXT, colors.ink).font(font::MEDIUM),
                    small(about, colors)
                ]
                .spacing(2)
                .width(Fill),
                control
            ]
            .align_y(Center)
            .padding([10, 14])
        };
        let settings = group(
            column![
                line(
                    "Prices",
                    "A source that is off is never asked.",
                    switch(self.on, Some(Message::Turn), Knob::White, colors)
                ),
                container(separator(colors)).padding([0, 14]),
                line(
                    "Appearance",
                    "As the system is set, or always the same.",
                    segmented(
                        [(1, "System"), (2, "Light"), (3, "Dark")],
                        self.look,
                        Some(Message::Look),
                        Segments::RAISED,
                        colors
                    )
                ),
            ],
            colors,
        );
        let figures = row![
            column![head("Holding", colors), small("Argo Aerospace", colors)].spacing(4),
            space().width(Fill),
            column![
                head("Weight", colors),
                figure("14.09%", 13.0, colors.ink),
                figure("10.11%", 13.0, colors.ink2)
            ]
            .spacing(4),
        ];
        let buttons = row![
            space().width(Fill),
            push_button("Remove", Press::Danger, Some(Message::Nothing), colors),
            push_button("Later", Press::Plain, None, colors),
            push_button("Cancel", Press::Plain, Some(Message::Nothing), colors),
            push_button("Save", Press::Default, Some(Message::Nothing), colors),
        ]
        .spacing(8);
        let main = column![toolbar, settings, figures, space().height(Fill), buttons]
            .spacing(18)
            .padding(18);
        container(row![
            container(side)
                .width(170)
                .height(Fill)
                .padding([8, 10])
                .style(style::sidebar(colors)),
            divider(colors),
            main
        ])
        .width(Fill)
        .height(Fill)
        .style(move |_theme: &Theme| container::background(colors.window))
        .into()
    }
}

fn main() -> iced::Result {
    let words: Vec<String> = std::env::args().collect();
    if let [_, option, file] = words.as_slice()
        && option == "--picture"
    {
        let gallery = Gallery::default();
        let settings = iced::Settings {
            default_font: font::BODY,
            ..iced::Settings::default()
        };
        let mut screen = iced_test::Simulator::with_size(settings, SIZE, gallery.view());
        let picture = screen.snapshot(&Theme::Dark).expect("a picture");
        picture.matches_image(file).expect("a file");
        return Ok(());
    }
    iced::application(Gallery::default, Gallery::update, Gallery::view)
        .title("icing")
        .window_size(SIZE)
        .default_font(font::BODY)
        .run()
}
