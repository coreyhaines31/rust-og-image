//! Writes 1200x630 Open Graph PNG cards from a title, an optional subtitle and colors.

pub mod color;

pub use color::{contrast, parse_color, readable_on, BadColor, Rgb, DARK, LIGHT, MIN_CONTRAST};
