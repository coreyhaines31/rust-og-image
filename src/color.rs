//! Colors: hex parsing, WCAG 2 contrast and picking a readable text color.

use std::fmt;

/// An opaque sRGB color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Text that is not a `#rgb` or `#rrggbb` hex color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BadColor;

impl fmt::Display for BadColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a #rgb or #rrggbb hex color")
    }
}

impl std::error::Error for BadColor {}

/// Light text used on dark backgrounds.
pub const LIGHT: Rgb = Rgb { r: 0xff, g: 0xff, b: 0xff };
/// Dark text used on light backgrounds.
pub const DARK: Rgb = Rgb { r: 0x11, g: 0x11, b: 0x11 };

/// The contrast ratio WCAG 2 asks for in normal-size text (AA).
pub const MIN_CONTRAST: f64 = 4.5;

fn hex_digit(c: u8) -> Result<u8, BadColor> {
    match c {
        b'0'..=b'9' => Ok(c - b'0'),
        b'a'..=b'f' => Ok(c - b'a' + 10),
        b'A'..=b'F' => Ok(c - b'A' + 10),
        _ => Err(BadColor),
    }
}

/// Parses `#rgb` or `#rrggbb`; the `#` is optional and surrounding ASCII whitespace is ignored.
pub fn parse_color(text: &str) -> Result<Rgb, BadColor> {
    let t = text.trim_ascii();
    let digits = t.strip_prefix('#').unwrap_or(t).as_bytes();
    let d = |i: usize| hex_digit(digits[i]);
    match digits.len() {
        3 => Ok(Rgb { r: d(0)? * 17, g: d(1)? * 17, b: d(2)? * 17 }),
        6 => Ok(Rgb { r: d(0)? * 16 + d(1)?, g: d(2)? * 16 + d(3)?, b: d(4)? * 16 + d(5)? }),
        _ => Err(BadColor),
    }
}

impl Rgb {
    /// Formats the color as lowercase `#rrggbb`.
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

fn channel_luminance(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2 relative luminance, from 0 (black) to 1 (white).
pub fn luminance(c: Rgb) -> f64 {
    0.2126 * channel_luminance(c.r) + 0.7152 * channel_luminance(c.g) + 0.0722 * channel_luminance(c.b)
}

/// WCAG 2 contrast ratio between two colors, from 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let la = luminance(a);
    let lb = luminance(b);
    if la > lb {
        (la + 0.05) / (lb + 0.05)
    } else {
        (lb + 0.05) / (la + 0.05)
    }
}

/// Picks [`LIGHT`] or [`DARK`], whichever contrasts more with `bg`.
pub fn readable_on(bg: Rgb) -> Rgb {
    if contrast(LIGHT, bg) >= contrast(DARK, bg) {
        LIGHT
    } else {
        DARK
    }
}

/// Blends `a` toward `b`: `t = 0` gives `a`, `t = 256` gives `b`.
pub fn mix(a: Rgb, b: Rgb, t: u32) -> Rgb {
    Rgb { r: mix_channel(a.r, b.r, t), g: mix_channel(a.g, b.g, t), b: mix_channel(a.b, b.b, t) }
}

/// Blends one channel: `t = 0` gives `a`, `t = 256` gives `b`, rounding to nearest.
pub fn mix_channel(a: u8, b: u8, t: u32) -> u8 {
    ((u32::from(a) * (256 - t) + u32::from(b) * t + 128) / 256) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_long_and_short_hex_colors_with_or_without_hash() {
        assert_eq!(parse_color("#1e40af"), Ok(Rgb { r: 0x1e, g: 0x40, b: 0xaf }));
        assert_eq!(parse_color("FFaa00"), Ok(Rgb { r: 0xff, g: 0xaa, b: 0x00 }));
        assert_eq!(parse_color("#0f8"), Ok(Rgb { r: 0x00, g: 0xff, b: 0x88 }));
        assert_eq!(parse_color(" #ABC ").unwrap().to_hex(), "#aabbcc");
    }

    #[test]
    fn rejects_text_that_is_not_a_hex_color() {
        for bad in ["", "#", "#12345", "#1234567", "#12345g", "blue", "##fff", "#ééé"] {
            assert_eq!(parse_color(bad), Err(BadColor), "{bad:?}");
        }
    }

    #[test]
    fn contrast_matches_wcag_reference_values() {
        let black = Rgb { r: 0, g: 0, b: 0 };
        let white = Rgb { r: 255, g: 255, b: 255 };
        assert!(contrast(black, white) > 20.99 && contrast(black, white) < 21.01);
        assert_eq!(contrast(white, white), 1.0);
        // #777777 on white is 4.48:1, just under AA.
        let gray = Rgb { r: 0x77, g: 0x77, b: 0x77 };
        assert!(contrast(gray, white) > 4.47 && contrast(gray, white) < 4.49);
    }

    #[test]
    fn picks_light_text_on_dark_or_saturated_backgrounds_and_dark_text_on_light_ones() {
        let on = |hex| readable_on(parse_color(hex).unwrap());
        assert_eq!(on("#0f172a"), LIGHT);
        assert_eq!(on("#1e40af"), LIGHT);
        assert_eq!(on("#ffffff"), DARK);
        assert_eq!(on("#fde047"), DARK);
        // Mid orange: dark text wins (about 7.6:1 against 2.5:1 for white).
        assert_eq!(on("#f97316"), DARK);
    }

    #[test]
    fn mix_blends_between_endpoints() {
        let a = Rgb { r: 0, g: 100, b: 255 };
        let b = Rgb { r: 255, g: 100, b: 0 };
        assert_eq!(mix(a, b, 0), a);
        assert_eq!(mix(a, b, 256), b);
        assert_eq!(mix(a, b, 128), Rgb { r: 128, g: 100, b: 128 });
    }
}
