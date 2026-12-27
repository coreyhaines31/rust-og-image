//! Lookup and sampling for the embedded Spleen 32x64 bitmap font.

pub use crate::font_data::{CELL_H, CELL_W, GLYPHS};
use crate::font_data::{CODEPOINTS, ROWS};

/// Glyph drawn for characters the font lacks.
pub const FALLBACK: char = '?';

/// Returns the glyph slot for `c`, or `None` when the font lacks it.
pub fn index_of(c: char) -> Option<usize> {
    CODEPOINTS.binary_search(&u32::from(c)).ok()
}

/// Reports whether the font has a glyph for `c`.
pub fn has(c: char) -> bool {
    index_of(c).is_some()
}

/// Returns the glyph slot for `c`, falling back to `?`.
pub fn slot(c: char) -> usize {
    index_of(c).or_else(|| index_of(FALLBACK)).unwrap_or(0)
}

/// Reports whether font pixel (`x`, `y`) of glyph `slot` is set. With `bold`, the pixel also
/// counts as set when one of the two pixels to its left is, which thickens vertical strokes.
pub fn pixel(slot: usize, x: usize, y: usize, bold: bool) -> bool {
    if x >= CELL_W || y >= CELL_H || slot >= GLYPHS {
        return false;
    }
    // Pixel x is bit 31 - x, so pixels x - 1 and x - 2 are the next two bits up.
    let bits: u64 = if bold { 7 } else { 1 };
    (u64::from(ROWS[slot * CELL_H + y]) & (bits << (31 - x))) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(slot: usize, bold: bool) -> usize {
        (0..CELL_H).flat_map(|y| (0..CELL_W).map(move |x| (x, y))).filter(|&(x, y)| pixel(slot, x, y, bold)).count()
    }

    #[test]
    fn finds_ascii_latin1_and_typographic_glyphs() {
        assert_eq!(index_of(' '), Some(0));
        assert_eq!(index_of('A'), Some(0x41 - 0x20));
        assert!(has('é'));
        assert!(has('\u{2019}'));
        assert!(!has('中'));
        assert_eq!(slot('中'), slot('?'));
    }

    #[test]
    fn space_is_blank_and_capital_i_has_ink_in_its_middle() {
        assert_eq!(ink(slot(' '), false), 0);
        let i = slot('I');
        assert!((0..CELL_W).any(|x| pixel(i, x, 32, false)));
    }

    #[test]
    fn bold_adds_ink_to_the_right_of_each_stroke() {
        let l = slot('l');
        assert!(ink(l, true) > ink(l, false));
    }

    #[test]
    fn out_of_cell_pixels_are_blank() {
        let m = slot('M');
        assert!(!pixel(m, CELL_W, 0, true));
        assert!(!pixel(m, 0, CELL_H, true));
    }
}
