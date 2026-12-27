//! Icons: small line drawings that take the colour they are given.

/// A drawing in SVG, on a square of 16 units.
pub trait Glyph: Copy + 'static {
    fn bytes(self) -> &'static [u8];
}

impl Glyph for &'static [u8] {
    fn bytes(self) -> &'static [u8] {
        self
    }
}

/// Makes a drawing out of the lines in it, which are drawn 1.35 units wide with
/// round ends.
///
/// ```
/// const PLUS: &[u8] = icing::drawing!(r#"<path d="M8 3.4v9.2M3.4 8h9.2"/>"#);
/// ```
#[macro_export]
macro_rules! drawing {
    ($lines:literal) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="#000" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round">"##,
            $lines,
            "</svg>"
        )
        .as_bytes()
    };
}

/// Drawings that most windows need.
pub mod drawings {
    /// A round arrow: ask again.
    pub const REFRESH: &[u8] = drawing!(
        r#"<path d="M13.3 8.2a5.3 5.3 0 1 1-1.7-4"/><polyline points="12.1,1.7 12.1,4.5 9.3,4.5"/>"#
    );
    /// A square: stop what is running.
    pub const STOP: &[u8] =
        drawing!(r#"<rect x="4.2" y="4.2" width="7.6" height="7.6" rx="1.4"/>"#);
    /// A cross: close, or take away.
    pub const CLOSE: &[u8] = drawing!(r#"<path d="M4.2 4.2l7.6 7.6M11.8 4.2l-7.6 7.6"/>"#);
    /// A triangle with a mark in it: this wants a look.
    pub const WARNING: &[u8] = drawing!(
        r#"<path d="M8 2.4 14.3 13H1.7z"/><path d="M8 6.6v3"/><path d="M8 11.2h.01" stroke-width="1.8"/>"#
    );
}
