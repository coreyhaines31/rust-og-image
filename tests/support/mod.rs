//! An independent PNG checker and decoder for the tests. It shares no code with the encoder in
//! `src/png.rs`: it has its own CRC, handles every row filter and checks the layout the way
//! `tests/check_png.py` does in blood-og-image.

#![allow(dead_code)]

use std::path::PathBuf;

/// A decoded image: straight RGB pixels, top row first.
#[derive(Debug)]
pub struct Decoded {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

fn be32(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = ((p - i16::from(a)).abs(), (p - i16::from(b)).abs(), (p - i16::from(c)).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// Checks the signature, every chunk CRC, that IHDR comes first and IEND last, that the image
/// is 8-bit RGB or RGBA and not interlaced, and that IDAT inflates to exactly the bytes the
/// header implies. Returns the pixels as RGB.
pub fn decode(data: &[u8]) -> Result<Decoded, String> {
    if data.len() < 8 || data[..8] != [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'] {
        return Err("bad signature".into());
    }
    let mut pos = 8;
    let mut chunks: Vec<(&[u8], &[u8])> = Vec::new();
    while pos < data.len() {
        if pos + 12 > data.len() {
            return Err("truncated chunk".into());
        }
        let len = be32(&data[pos..]) as usize;
        if pos + 12 + len > data.len() {
            return Err("truncated chunk".into());
        }
        let kind = &data[pos + 4..pos + 8];
        let body = &data[pos + 8..pos + 8 + len];
        if crc32(&data[pos + 4..pos + 8 + len]) != be32(&data[pos + 8 + len..]) {
            return Err(format!("bad CRC in {}", String::from_utf8_lossy(kind)));
        }
        chunks.push((kind, body));
        pos += 12 + len;
    }
    match (chunks.first(), chunks.last()) {
        (Some((b"IHDR", _)), Some((b"IEND", _))) => {}
        _ => return Err("IHDR is not first or IEND is not last".into()),
    }
    let ihdr = chunks[0].1;
    if ihdr.len() != 13 {
        return Err("IHDR is not 13 bytes".into());
    }
    let (w, h) = (be32(ihdr) as usize, be32(&ihdr[4..]) as usize);
    let (depth, color, comp, filt, interlace) = (ihdr[8], ihdr[9], ihdr[10], ihdr[11], ihdr[12]);
    if depth != 8 || !(color == 2 || color == 6) || comp != 0 || filt != 0 || interlace != 0 {
        return Err(format!("unexpected format depth={depth} color={color} interlace={interlace}"));
    }
    let idat: Vec<u8> = chunks.iter().filter(|c| c.0 == b"IDAT").flat_map(|c| c.1.iter().copied()).collect();
    let raw =
        miniz_oxide::inflate::decompress_to_vec_zlib(&idat).map_err(|e| format!("IDAT does not inflate: {e:?}"))?;
    let bpp = if color == 2 { 3 } else { 4 };
    let stride = w * bpp;
    if raw.len() != h * (1 + stride) {
        return Err(format!("pixel data is {} bytes, want {}", raw.len(), h * (1 + stride)));
    }
    let mut prev = vec![0u8; stride];
    let mut rgb = Vec::with_capacity(w * h * 3);
    for row in raw.chunks_exact(1 + stride) {
        let mut line = row[1..].to_vec();
        for i in 0..stride {
            let a = if i >= bpp { line[i - bpp] } else { 0 };
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            let b = prev[i];
            let pred = match row[0] {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => paeth(a, b, c),
                f => return Err(format!("bad row filter type {f}")),
            };
            line[i] = line[i].wrapping_add(pred);
        }
        for p in line.chunks_exact(bpp) {
            rgb.extend_from_slice(&p[..3]);
        }
        prev = line;
    }
    Ok(Decoded { width: w, height: h, rgb })
}

/// Decodes `data` and checks that it is 1200x630.
pub fn decode_card(data: &[u8]) -> Decoded {
    let d = decode(data).unwrap_or_else(|e| panic!("invalid PNG: {e}"));
    assert_eq!((d.width, d.height), (1200, 630), "card size");
    d
}

/// A fresh, empty directory under Cargo's per-target temporary directory.
pub fn temp_dir(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
