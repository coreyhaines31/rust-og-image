//! Draws an Open Graph card into RGBA pixels.

use crate::color::{mix, mix_channel, Rgb};
use crate::font;
use crate::layout::{advance, block_gap, block_height, columns, ellipsize, fit, line_gap, line_width, wrap};

/// Open Graph image width in pixels.
pub const WIDTH: usize = 1200;
/// Open Graph image height in pixels.
pub const HEIGHT: usize = 630;
/// Left and right margin.
pub const PAD_X: usize = 80;
/// Top and bottom margin.
pub const PAD_Y: usize = 72;
/// Cell height of the footer label.
pub const LABEL_SIZE: usize = 32;
/// Height of the accent bar along the top edge.
pub const ACCENT_HEIGHT: usize = 12;

/// Samples per axis for anti-aliasing; each pixel averages `SS * SS` font samples.
const SS: usize = 4;

/// How each line sits between the side margins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
}

/// Everything that goes on one card. `fg` is the resolved title color.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub subtitle: String,
    pub label: String,
    pub bg: Rgb,
    pub fg: Rgb,
    pub accent: Option<Rgb>,
    pub align: Align,
}

/// A drawn card: straight RGBA pixels, `WIDTH * HEIGHT * 4` bytes, top row first.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub pixels: Vec<u8>,
    /// Some text did not fit and was cut with an ellipsis.
    pub truncated: bool,
    pub title_size: usize,
}

impl Drawn {
    /// The color of pixel (`x`, `y`).
    pub fn rgb_at(&self, x: usize, y: usize) -> Rgb {
        let i = (y * WIDTH + x) * 4;
        Rgb { r: self.pixels[i], g: self.pixels[i + 1], b: self.pixels[i + 2] }
    }
}

struct Canvas {
    px: Vec<u8>,
}

impl Canvas {
    fn new(bg: Rgb) -> Self {
        let mut c = Canvas { px: vec![0; WIDTH * HEIGHT * 4] };
        c.fill_rect(0, 0, WIDTH, HEIGHT, bg);
        c
    }

    fn fill_rect(&mut self, x0: usize, y0: usize, w: usize, h: usize, c: Rgb) {
        for y in y0..(y0 + h).min(HEIGHT) {
            for x in x0..(x0 + w).min(WIDTH) {
                let i = (y * WIDTH + x) * 4;
                self.px[i..i + 4].copy_from_slice(&[c.r, c.g, c.b, 255]);
            }
        }
    }

    /// Draws glyph `slot` with its cell's top-left corner at (`x0`, `y0`), `size` pixels tall
    /// and `size / 2` wide, blending `c` over what is already there by coverage.
    fn draw_glyph(&mut self, slot: usize, x0: usize, y0: usize, size: usize, c: Rgb, bold: bool) {
        let cw = size / 2;
        for py in 0..size {
            let y = y0 + py;
            if y >= HEIGHT {
                break;
            }
            for pxl in 0..cw {
                let x = x0 + pxl;
                if x >= WIDTH {
                    break;
                }
                let mut hits = 0;
                for j in 0..SS {
                    // Sample at the center of each sub-pixel, mapped into the 32x64 font cell.
                    let fy = ((py * SS + j) * 2 + 1) * font::CELL_H / (size * SS * 2);
                    for i in 0..SS {
                        let fx = ((pxl * SS + i) * 2 + 1) * font::CELL_W / (cw * SS * 2);
                        if font::pixel(slot, fx, fy, bold) {
                            hits += 1;
                        }
                    }
                }
                if hits == 0 {
                    continue;
                }
                let t = (hits * 256 / (SS * SS)) as u32;
                let k = (y * WIDTH + x) * 4;
                self.px[k] = mix_channel(self.px[k], c.r, t);
                self.px[k + 1] = mix_channel(self.px[k + 1], c.g, t);
                self.px[k + 2] = mix_channel(self.px[k + 2], c.b, t);
            }
        }
    }

    fn draw_line(&mut self, line: &[char], y: usize, size: usize, c: Rgb, bold: bool, align: Align) {
        let x = line_x(line.len(), size, align);
        for (i, &ch) in line.iter().enumerate() {
            if ch != ' ' {
                self.draw_glyph(font::slot(ch), x + i * advance(size), y, size, c, bold);
            }
        }
    }
}

fn line_x(len: usize, size: usize, align: Align) -> usize {
    match align {
        Align::Left => PAD_X,
        Align::Center => WIDTH.saturating_sub(line_width(len, size)) / 2,
    }
}

/// Draws `card` at 1200x630.
pub fn draw(card: &Card) -> Drawn {
    let mut canvas = Canvas::new(card.bg);
    if let Some(a) = card.accent {
        canvas.fill_rect(0, 0, WIDTH, ACCENT_HEIGHT, a);
    }
    let muted = mix(card.fg, card.bg, 72);
    let content_w = WIDTH - 2 * PAD_X;
    let content_h =
        if card.label.trim_ascii().is_empty() { HEIGHT - 2 * PAD_Y } else { HEIGHT - 2 * PAD_Y - 2 * LABEL_SIZE };
    let l = fit(&card.title, &card.subtitle, content_w, content_h);
    let mut truncated = l.truncated;
    let mut used = block_height(l.title.len(), l.title_size);
    if !l.subtitle.is_empty() {
        used += block_gap(l.title_size) + block_height(l.subtitle.len(), l.subtitle_size);
    }
    let mut y = PAD_Y + (content_h - used.min(content_h)) / 2;
    for line in &l.title {
        canvas.draw_line(line, y, l.title_size, card.fg, true, card.align);
        y += l.title_size + line_gap(l.title_size);
    }
    if !l.subtitle.is_empty() {
        y = y - line_gap(l.title_size) + block_gap(l.title_size);
        for line in &l.subtitle {
            canvas.draw_line(line, y, l.subtitle_size, muted, false, card.align);
            y += l.subtitle_size + line_gap(l.subtitle_size);
        }
    }
    let label_cols = columns(content_w, LABEL_SIZE);
    let label_lines = wrap(&card.label, label_cols);
    if let Some(first) = label_lines.first() {
        let line = if label_lines.len() > 1 {
            truncated = true;
            ellipsize(first, label_cols)
        } else {
            first.clone()
        };
        canvas.draw_line(&line, HEIGHT - PAD_Y - LABEL_SIZE, LABEL_SIZE, muted, false, card.align);
    }
    Drawn { pixels: canvas.px, truncated, title_size: l.title_size }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{parse_color, readable_on, DARK, LIGHT};

    fn card(title: &str, bg: &str) -> Card {
        let bg = parse_color(bg).unwrap();
        Card { title: title.into(), bg, fg: readable_on(bg), ..Card::default() }
    }

    /// Bounding box (min x, max x, min y, max y) of pixels that differ from `bg`.
    fn ink_box(d: &Drawn, bg: Rgb) -> (usize, usize, usize, usize) {
        let mut b = (WIDTH, 0, HEIGHT, 0);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                if d.rgb_at(x, y) != bg {
                    b = (b.0.min(x), b.1.max(x), b.2.min(y), b.3.max(y));
                }
            }
        }
        b
    }

    fn count(d: &Drawn, c: Rgb) -> usize {
        d.pixels.chunks_exact(4).filter(|p| p[..3] == [c.r, c.g, c.b]).count()
    }

    #[test]
    fn pixels_are_opaque_and_sized_for_open_graph() {
        let d = draw(&card("Ship faster with fewer meetings", "#0f172a"));
        assert_eq!(d.pixels.len(), WIDTH * HEIGHT * 4);
        assert!(d.pixels.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn different_titles_draw_differently_and_the_same_title_the_same() {
        let a = draw(&card("Pricing that scales with you", "#1e40af"));
        let b = draw(&card("Pricing that scales with your team", "#1e40af"));
        let a2 = draw(&card("Pricing that scales with you", "#1e40af"));
        assert_ne!(a.pixels, b.pixels);
        assert_eq!(a.pixels, a2.pixels);
    }

    #[test]
    fn draws_the_background_the_accent_bar_and_text_in_the_chosen_color() {
        let bg = parse_color("#14532d").unwrap();
        let fg = parse_color("#fef08a").unwrap();
        let accent = parse_color("#f97316").unwrap();
        let d = draw(&Card { title: "MMMM".into(), bg, fg, accent: Some(accent), ..Card::default() });
        assert_eq!(d.rgb_at(0, HEIGHT - 1), bg);
        assert_eq!(d.rgb_at(WIDTH / 2, 3), accent);
        assert_eq!(d.rgb_at(WIDTH / 2, ACCENT_HEIGHT - 1), accent);
        assert_eq!(d.rgb_at(WIDTH / 2, ACCENT_HEIGHT), bg);
        assert!(count(&d, fg) > 1000);
    }

    #[test]
    fn auto_text_color_is_dark_on_a_light_background() {
        let d = draw(&card("Light mode", "#f8fafc"));
        assert!(count(&d, DARK) > 0);
    }

    #[test]
    fn subtitle_and_label_use_the_muted_color() {
        let bg = parse_color("#000000").unwrap();
        let d = draw(&Card {
            title: "T".into(),
            subtitle: "sub".into(),
            label: "x.dev".into(),
            bg,
            fg: LIGHT,
            ..Card::default()
        });
        let muted = mix(LIGHT, bg, 72);
        assert!(count(&d, muted) > 100);
        // The label sits in the footer band.
        let footer = (HEIGHT - PAD_Y - LABEL_SIZE..HEIGHT - PAD_Y).any(|y| (0..WIDTH).any(|x| d.rgb_at(x, y) == muted));
        assert!(footer);
    }

    #[test]
    fn a_long_title_wraps_inside_the_margins_instead_of_running_off_the_edge() {
        let bg = parse_color("#000000").unwrap();
        let title = "The complete guide to writing landing page headlines that convert visitors into customers without sounding like every other SaaS homepage";
        let d = draw(&Card {
            title: title.into(),
            subtitle: "With 40 before and after examples".into(),
            label: "example.com/blog".into(),
            bg,
            fg: LIGHT,
            ..Card::default()
        });
        assert!(!d.truncated);
        let (min_x, max_x, min_y, max_y) = ink_box(&d, bg);
        assert!(min_x >= PAD_X && max_x < WIDTH - PAD_X);
        assert!(min_y >= PAD_Y && max_y < HEIGHT - PAD_Y);
    }

    #[test]
    fn centered_lines_are_symmetric_about_the_middle() {
        let bg = parse_color("#000000").unwrap();
        let d = draw(&Card { title: "HH".into(), bg, fg: LIGHT, align: Align::Center, ..Card::default() });
        let (min_x, max_x, _, _) = ink_box(&d, bg);
        let right = WIDTH - 1 - max_x;
        assert!(min_x.abs_diff(right) <= 8);
    }

    #[test]
    fn text_that_cannot_fit_is_reported_as_truncated() {
        assert!(draw(&card(&"words ".repeat(90), "#222222")).truncated);
    }

    #[test]
    fn a_label_longer_than_one_line_is_cut_and_reported() {
        let mut c = card("Hi", "#222222");
        c.label = "label ".repeat(40);
        assert!(draw(&c).truncated);
        c.label = "example.com".into();
        assert!(!draw(&c).truncated);
    }
}
