//! Text layout: word wrapping and picking the largest font size that fits the card.

/// One line of text, as Unicode scalars.
pub type Line = Vec<char>;

/// Title cell heights to try, largest first. Glyph cells are half as wide as they are tall.
pub const TITLE_SIZES: [usize; 7] = [96, 88, 80, 72, 64, 56, 48];
/// Smallest subtitle cell height.
pub const MIN_SUBTITLE_SIZE: usize = 32;
/// The ellipsis drawn at the end of a cut line.
pub const ELLIPSIS: char = '\u{2026}';

/// Where text goes and how big it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub title_size: usize,
    pub subtitle_size: usize,
    pub title: Vec<Line>,
    pub subtitle: Vec<Line>,
    /// Text was cut because it could not fit even at the smallest size.
    pub truncated: bool,
}

/// Gap between lines of one block, for a cell height of `size`.
pub fn line_gap(size: usize) -> usize {
    size / 8
}

/// Gap between the title and the subtitle.
pub fn block_gap(title_size: usize) -> usize {
    title_size / 3
}

/// Subtitle cell height that goes with a title cell height.
pub fn subtitle_size_for(title_size: usize) -> usize {
    MIN_SUBTITLE_SIZE.max(title_size / 2)
}

/// Height of `lines` lines of cell height `size`, with gaps between them.
pub fn block_height(lines: usize, size: usize) -> usize {
    if lines == 0 {
        return 0;
    }
    lines * size + (lines - 1) * line_gap(size)
}

/// Distance from one glyph to the next at cell height `size`. Spleen cells carry wide side
/// bearings, so glyphs advance by 7/8 of the cell width.
pub fn advance(size: usize) -> usize {
    size * 7 / 16
}

/// Pixel width of `n` glyphs at cell height `size`.
pub fn line_width(n: usize, size: usize) -> usize {
    if n == 0 {
        return 0;
    }
    (n - 1) * advance(size) + size / 2
}

/// How many glyphs of cell height `size` fit in `width` pixels (at least one).
pub fn columns(width: usize, size: usize) -> usize {
    if width < size / 2 {
        return 1;
    }
    (width - size / 2) / advance(size) + 1
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\u{a0}')
}

/// Wraps `text` into lines of at most `cols` scalars. Breaks at spaces, keeps `\n` as a hard
/// break, collapses runs of spaces and splits words longer than a line.
///
/// # Panics
///
/// Panics when `cols` is zero.
pub fn wrap(text: &str, cols: usize) -> Vec<Line> {
    assert!(cols > 0, "wrap needs at least one column");
    let mut lines = Vec::new();
    let mut line: Line = Vec::new();
    let mut word: Line = Vec::new();
    for c in text.chars().chain(std::iter::once('\n')) {
        if c != '\n' && !is_space(c) {
            word.push(c);
            continue;
        }
        if !word.is_empty() {
            if !line.is_empty() && line.len() + 1 + word.len() <= cols {
                line.push(' ');
            } else if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            for w in word.drain(..) {
                if line.len() == cols {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(w);
            }
        }
        if c == '\n' && !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
    }
    lines
}

/// Cuts `line` to at most `cols` scalars ending in an ellipsis.
///
/// # Panics
///
/// Panics when `cols` is zero.
pub fn ellipsize(line: &[char], cols: usize) -> Line {
    assert!(cols > 0, "ellipsize needs at least one column");
    let mut out: Line = line[..line.len().min(cols - 1)].to_vec();
    // Drop trailing spaces so the ellipsis sits against the last word.
    while out.last() == Some(&' ') {
        out.pop();
    }
    out.push(ELLIPSIS);
    out
}

fn total_height(title_lines: usize, title_size: usize, subtitle_lines: usize, subtitle_size: usize) -> usize {
    let h = block_height(title_lines, title_size);
    if subtitle_lines == 0 {
        return h;
    }
    h + block_gap(title_size) + block_height(subtitle_lines, subtitle_size)
}

/// Lays out `title` and `subtitle` in a `width` by `height` pixel box, using the largest title
/// size in [`TITLE_SIZES`] at which every line fits. When none fits, uses the smallest size,
/// drops subtitle lines and then title lines, ends the last kept line with an ellipsis and sets
/// `truncated`.
pub fn fit(title: &str, subtitle: &str, width: usize, height: usize) -> Layout {
    let wrap_at = |size: usize| {
        let sub_size = subtitle_size_for(size);
        let t = wrap(title, columns(width, size));
        let s = wrap(subtitle, columns(width, sub_size));
        (sub_size, t, s)
    };
    for size in TITLE_SIZES {
        let (sub_size, t, s) = wrap_at(size);
        if total_height(t.len(), size, s.len(), sub_size) <= height {
            return Layout { title_size: size, subtitle_size: sub_size, title: t, subtitle: s, truncated: false };
        }
    }
    let size = TITLE_SIZES[TITLE_SIZES.len() - 1];
    let (sub_size, mut t, mut s) = wrap_at(size);
    let mut truncated = false;
    while !s.is_empty() && total_height(t.len(), size, s.len(), sub_size) > height {
        s.pop();
        truncated = true;
    }
    if truncated {
        if let Some(last) = s.pop() {
            s.push(ellipsize(&last, columns(width, sub_size)));
        }
    }
    let mut cut_title = false;
    while t.len() > 1 && total_height(t.len(), size, s.len(), sub_size) > height {
        t.pop();
        cut_title = true;
    }
    if cut_title {
        if let Some(last) = t.pop() {
            t.push(ellipsize(&last, columns(width, size)));
        }
        truncated = true;
    }
    Layout { title_size: size, subtitle_size: sub_size, title: t, subtitle: s, truncated }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lines: &[Line]) -> Vec<String> {
        lines.iter().map(|l| l.iter().collect()).collect()
    }

    #[test]
    fn wraps_at_spaces_without_exceeding_the_column_limit() {
        let lines = texts(&wrap("The quick brown fox jumps over the lazy dog", 10));
        assert_eq!(lines, ["The quick", "brown fox", "jumps over", "the lazy", "dog"]);
    }

    #[test]
    fn a_word_that_exactly_fills_the_line_stays_on_it() {
        assert_eq!(texts(&wrap("abcde fghij", 5)), ["abcde", "fghij"]);
        assert_eq!(texts(&wrap("ab cd", 5)), ["ab cd"]);
    }

    #[test]
    fn splits_words_longer_than_a_line_instead_of_clipping_them() {
        assert_eq!(texts(&wrap("supercalifragilistic", 8)), ["supercal", "ifragili", "stic"]);
        assert_eq!(texts(&wrap("hi supercalifragilistic", 8)), ["hi", "supercal", "ifragili", "stic"]);
    }

    #[test]
    fn collapses_spaces_and_honors_newlines() {
        assert_eq!(texts(&wrap("  one   two  ", 20)), ["one two"]);
        assert_eq!(texts(&wrap("one\ntwo three", 20)), ["one", "two three"]);
        assert_eq!(texts(&wrap("one\n\n\ttwo", 20)), ["one", "two"]);
        assert!(wrap("", 20).is_empty());
        assert!(wrap(" \n \u{a0}", 20).is_empty());
    }

    #[test]
    fn wraps_by_characters_not_bytes() {
        assert_eq!(texts(&wrap("café crème brûlée", 10)), ["café crème", "brûlée"]);
    }

    #[test]
    fn ellipsize_keeps_the_line_within_the_limit() {
        let cut = ellipsize(&wrap("hello world", 20)[0], 7);
        assert_eq!(cut.iter().collect::<String>(), "hello…");
        assert!(cut.len() <= 7);
        assert_eq!(ellipsize(&['a', 'b'], 1), [ELLIPSIS]);
    }

    #[test]
    fn short_titles_get_the_largest_size() {
        let l = fit("Launch week", "", 1040, 486);
        assert_eq!(l.title_size, 96);
        assert!(!l.truncated);
        assert_eq!(l.title.len(), 1);
    }

    #[test]
    fn long_titles_shrink_and_wrap_but_keep_every_word() {
        let title = "How we cut our onboarding time in half by deleting three steps from the signup flow and moving billing after the first project";
        let l = fit(title, "A short case study", 1040, 486);
        assert!(!l.truncated);
        assert!(l.title_size < 96);
        assert!(l.title.len() > 1);
        assert_eq!(texts(&l.title).join(" "), title);
        for line in &l.title {
            assert!(line.len() <= columns(1040, l.title_size));
        }
    }

    #[test]
    fn text_too_long_for_the_smallest_size_is_cut_with_an_ellipsis_and_flagged() {
        let title = "overflow ".repeat(80);
        let l = fit(&title, "subtitle", 1040, 486);
        assert!(l.truncated);
        assert_eq!(l.title_size, 48);
        assert_eq!(l.title.last().and_then(|line| line.last()), Some(&ELLIPSIS));
        assert!(block_height(l.title.len(), 48) <= 486);
    }

    #[test]
    fn a_long_subtitle_is_cut_before_the_title() {
        let l = fit("Short title", &"subtitle words ".repeat(120), 1040, 486);
        assert!(l.truncated);
        assert_eq!(texts(&l.title), ["Short title"]);
        assert_eq!(l.subtitle.last().and_then(|line| line.last()), Some(&ELLIPSIS));
        assert!(total_height(l.title.len(), l.title_size, l.subtitle.len(), l.subtitle_size) <= 486);
    }

    #[test]
    fn columns_is_the_most_glyphs_whose_ink_box_fits_the_width() {
        for size in TITLE_SIZES {
            let n = columns(1040, size);
            assert!(line_width(n, size) <= 1040);
            assert!(line_width(n + 1, size) > 1040);
        }
        assert_eq!(columns(10, 96), 1);
    }
}
