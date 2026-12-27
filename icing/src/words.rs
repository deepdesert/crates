//! Text in the sizes and colours of the window, and words cut to the room there
//! is.

use crate::colors::{Of, Paint, Shade};
use crate::font;
use iced::widget::{Text, responsive, text};
use iced::{Element, Font, Length, Theme};

/// How wide a letter of the system font is on average, as a share of the size
/// of the type.
const LETTER: f32 = 0.485;

/// Words in a size and a colour.
pub fn label<'a>(words: impl text::IntoFragment<'a>, size: f32, shade: impl Shade) -> Text<'a> {
    text(words)
        .size(size)
        .style(move |theme: &Theme| text::Style {
            color: Some(shade.color(theme)),
        })
}

/// Small print.
pub fn small<'a>(words: impl text::IntoFragment<'a>, paint: impl Paint) -> Text<'a> {
    label(words, font::SMALL, Of(paint, |colors| colors.ink2))
}

/// The head of a column.
pub fn head<'a>(words: impl text::IntoFragment<'a>, paint: impl Paint) -> Text<'a> {
    small(words, paint).font(font::MEDIUM)
}

/// The title of a part of a pane.
pub fn title<'a>(words: impl text::IntoFragment<'a>, paint: impl Paint) -> Text<'a> {
    label(words, font::TEXT, Of(paint, |colors| colors.ink)).font(font::STRONG)
}

/// A figure in a column, in the font whose digits share one width.
pub fn figure<'a>(words: impl text::IntoFragment<'a>, size: f32, shade: impl Shade) -> Text<'a> {
    label(words, size, shade).font(font::FIGURE)
}

/// Words that keep to one line and are cut at the edge of their cell.
pub fn one_line<'a>(words: impl text::IntoFragment<'a>, size: f32, shade: impl Shade) -> Text<'a> {
    label(words, size, shade).wrapping(text::Wrapping::None)
}

/// About how wide words are on one line.
pub fn width_of(words: &str, size: f32) -> f32 {
    words.chars().count() as f32 * size * LETTER
}

/// About how many letters fit in a width. It is never none.
pub fn letters_in(width: f32, size: f32) -> usize {
    (width / (size * LETTER)).floor().max(1.0) as usize
}

/// Words cut to a number of letters, ending in an ellipsis when some were cut.
pub fn cut_to(words: &str, letters: usize) -> String {
    if words.chars().count() <= letters {
        return words.to_string();
    }
    let mut cut: String = words.chars().take(letters.saturating_sub(1)).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    cut
}

/// As many of the words as about fit in a width.
pub fn cut(words: &str, size: f32, width: f32) -> String {
    cut_to(words, letters_in(width, size))
}

/// Words on one line that end in an ellipsis when the cell has no room for all
/// of them.
pub fn fit<'a, Message: 'a>(
    words: impl Into<String>,
    size: f32,
    font: Font,
    shade: impl Shade,
) -> Element<'a, Message> {
    let words = words.into();
    responsive(move |area| {
        one_line(cut(&words, size, area.width), size, shade)
            .font(font)
            .into()
    })
    .height(Length::Fixed((size * 1.35).ceil()))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_that_fit_are_left_alone_and_longer_ones_end_in_an_ellipsis() {
        assert_eq!(cut_to("Argo", 10), "Argo");
        assert_eq!(cut_to("Argo Aerospace", 14), "Argo Aerospace");
        assert_eq!(cut_to("Argo Aerospace", 9), "Argo Aer\u{2026}");
        // A space before the cut is dropped, so the ellipsis follows a letter.
        assert_eq!(cut_to("Argo Aerospace", 6), "Argo\u{2026}");
        assert_eq!(cut_to("Argo", 1), "\u{2026}");
    }

    #[test]
    fn the_room_for_letters_grows_with_the_width_and_is_never_nothing() {
        assert_eq!(letters_in(0.0, 13.0), 1);
        assert!(letters_in(200.0, 13.0) > letters_in(100.0, 13.0));
        assert!(letters_in(200.0, 11.0) > letters_in(200.0, 13.0));
        let words = "Argo Aerospace";
        assert_eq!(cut(words, 13.0, width_of(words, 13.0) + 1.0), words);
    }
}
