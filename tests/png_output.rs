//! PNG output through the library API, checked with the independent decoder in `support`.

mod support;

use og_image::{draw, encode_png, parse_color, readable_on, Card};

fn card(title: &str, bg: &str) -> Card {
    let bg = parse_color(bg).unwrap();
    Card { title: title.into(), bg, fg: readable_on(bg), ..Card::default() }
}

fn png_of(title: &str, bg: &str) -> Vec<u8> {
    encode_png(&draw(&card(title, bg)).pixels)
}

#[test]
fn writes_a_valid_1200x630_png() {
    let png = png_of("Ship faster with fewer meetings", "#0f172a");
    assert_eq!(png[..8], [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']);
    assert_eq!(&png[8..16], b"\0\0\0\x0dIHDR");
    assert_eq!(&png[16..24], &[0, 0, 0x04, 0xb0, 0, 0, 0x02, 0x76]);
    assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    support::decode_card(&png);
}

#[test]
fn the_png_decodes_back_to_exactly_the_drawn_pixels() {
    let drawn = draw(&card("Round trip", "#fde047"));
    let decoded = support::decode_card(&encode_png(&drawn.pixels));
    let expected: Vec<u8> = drawn.pixels.chunks_exact(4).flat_map(|p| p[..3].to_vec()).collect();
    assert!(decoded.rgb == expected, "decoded pixels differ from drawn pixels");
}

#[test]
fn different_titles_produce_different_images_and_the_same_title_the_same_image() {
    let a = png_of("Pricing that scales with you", "#1e40af");
    let b = png_of("Pricing that scales with your team", "#1e40af");
    let a2 = png_of("Pricing that scales with you", "#1e40af");
    assert_ne!(a, b);
    assert_eq!(a, a2);
}

#[test]
fn checker_rejects_broken_files() {
    assert!(support::decode(b"not a png").is_err());
    let mut png = encode_png(&vec![255; 1200 * 630 * 4]);
    assert!(support::decode(&png).is_ok());
    let last = png.len() - 1;
    png[last] ^= 1;
    assert!(support::decode(&png).unwrap_err().contains("CRC"));
    assert!(support::decode(&png[..png.len() - 6]).is_err());
}
