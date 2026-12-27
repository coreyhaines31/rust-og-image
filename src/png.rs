//! A minimal PNG encoder for opaque cards: 8-bit RGB, one IDAT chunk, no interlacing.

use std::sync::OnceLock;

const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
/// Zlib compression level. Cards are mostly flat color, so the best level stays fast.
const LEVEL: u8 = 9;

fn crc_table() -> &'static [u32; 256] {
    static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

/// CRC-32 (ISO 3309), as PNG uses over each chunk's type and data.
pub fn crc32(bytes: &[u8]) -> u32 {
    let t = crc_table();
    !bytes.iter().fold(!0u32, |c, &b| t[((c ^ u32::from(b)) & 0xff) as usize] ^ (c >> 8))
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).expect("PNG chunk larger than 4 GiB");
    out.extend_from_slice(&len.to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Encodes straight RGBA pixels (`width * height * 4` bytes, top row first) as an RGB PNG.
/// Alpha is dropped, since cards are always opaque. Each row uses the Up filter, which turns
/// the many rows that repeat the one above into zeros. The same pixels always give the same
/// bytes.
///
/// # Panics
///
/// Panics when `rgba` is not `width * height * 4` bytes long.
pub fn encode_rgb(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    assert_eq!(rgba.len(), w * h * 4, "pixel buffer does not match {width}x{height}");
    let mut raw = Vec::with_capacity(h * (1 + w * 3));
    let mut above = vec![0u8; w * 3];
    for row in rgba.chunks_exact(w * 4) {
        raw.push(2); // Up: each byte minus the byte above it.
        for (x, p) in row.chunks_exact(4).enumerate() {
            for ch in 0..3 {
                let up = &mut above[x * 3 + ch];
                raw.push(p[ch].wrapping_sub(*up));
                *up = p[ch];
            }
        }
    }
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit depth, RGB, deflate, adaptive, no interlace
    let mut out = SIGNATURE.to_vec();
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, LEVEL));
    chunk(&mut out, b"IEND", &[]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_matches_the_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(crc32(b"IEND"), 0xae42_6082);
    }

    #[test]
    fn writes_signature_header_and_end_chunk() {
        let px: Vec<u8> = (0..3 * 2 * 4).map(|i| i as u8).collect();
        let png = encode_rgb(3, 2, &px);
        assert_eq!(png[..8], SIGNATURE);
        assert_eq!(&png[8..16], b"\0\0\0\x0dIHDR");
        assert_eq!(&png[16..29], &[0, 0, 0, 3, 0, 0, 0, 2, 8, 2, 0, 0, 0]);
        assert_eq!(&png[png.len() - 12..], b"\0\0\0\0IEND\xae\x42\x60\x82");
    }

    #[test]
    #[should_panic(expected = "does not match")]
    fn refuses_a_buffer_of_the_wrong_size() {
        encode_rgb(2, 2, &[0; 15]);
    }
}
