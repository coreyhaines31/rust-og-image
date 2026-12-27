//! Writes 1200x630 Open Graph PNG cards from a title, an optional subtitle and colors.

pub mod color;
pub mod font;
mod font_data;
pub mod layout;
pub mod render;

pub use color::{contrast, parse_color, readable_on, BadColor, Rgb, DARK, LIGHT, MIN_CONTRAST};
pub use layout::{fit, wrap, Layout};
pub use render::{draw, Align, Card, Drawn, HEIGHT, WIDTH};
