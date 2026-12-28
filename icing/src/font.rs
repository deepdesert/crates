//! The type: the system's own font for words, and one with even digits for
//! figures.

use iced::Font;
use iced::font::{Family, Stretch, Style, Weight};

const fn of(name: &'static str, weight: Weight) -> Font {
    Font {
        family: Family::Name(name),
        weight,
        stretch: Stretch::Normal,
        style: Style::Normal,
    }
}

const SYSTEM: &str = ".SF NS";
const EVEN: &str = "Helvetica Neue";

/// The system font, for everything that is read as words.
pub const BODY: Font = of(SYSTEM, Weight::Normal);
pub const MEDIUM: Font = of(SYSTEM, Weight::Medium);
pub const STRONG: Font = of(SYSTEM, Weight::Semibold);
/// Figures in columns. The system font's digits differ in width, so a column of
/// them would not line up. Helvetica Neue's all share one.
pub const FIGURE: Font = of(EVEN, Weight::Normal);
pub const FIGURE_MEDIUM: Font = of(EVEN, Weight::Medium);

/// The size of most text, and of small print.
pub const TEXT: f32 = 13.0;
pub const SMALL: f32 = 11.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_and_figures_have_fonts_of_their_own() {
        assert_eq!(of(SYSTEM, Weight::Medium), MEDIUM);
        assert_eq!(of(EVEN, Weight::Medium), FIGURE_MEDIUM);
        for words in [BODY, MEDIUM, STRONG] {
            assert_ne!(words.family, FIGURE.family);
        }
    }
}
