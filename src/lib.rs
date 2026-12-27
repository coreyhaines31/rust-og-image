//! Writes 1200x630 Open Graph PNG cards from a title, an optional subtitle and colors.
//!
//! The Rust version of [blood-og-image](https://github.com/coreyhaines31/blood-og-image).
//! Drawing is deterministic: the same [`Card`] always gives the same pixels and PNG bytes.
//!
//! ```
//! use og_image::{draw, encode_png, parse_color, readable_on, Card};
//!
//! let bg = parse_color("#1e40af").unwrap();
//! let card = Card { title: "Launch week".into(), bg, fg: readable_on(bg), ..Card::default() };
//! let png = encode_png(&draw(&card).pixels);
//! assert_eq!(&png[1..4], b"PNG");
//! ```

pub mod cli;
pub mod color;
pub mod font;
mod font_data;
pub mod layout;
pub mod png;
pub mod render;

pub use color::{contrast, parse_color, readable_on, BadColor, Rgb, DARK, LIGHT, MIN_CONTRAST};
pub use layout::{fit, wrap, Layout};
pub use render::{draw, Align, Card, Drawn, HEIGHT, WIDTH};

/// Encodes pixels from [`draw`] as a 1200x630 PNG.
pub fn encode_png(pixels: &[u8]) -> Vec<u8> {
    png::encode_rgb(WIDTH as u32, HEIGHT as u32, pixels)
}
