//! A small PNG encoder for captured frames: 8-bit RGBA, no scanline filters. The same pixels always
//! give the same bytes.

use std::io::Write;

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::frame::Frame;

const MAGIC: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn level() -> Compression {
    Compression::default()
}

/// # Panics
/// If `rgba.len() != width * height * 4`.
pub fn encode_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(
        rgba.len(),
        (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .expect("the raster size overflows"),
        "the raster must be width*height*4 bytes"
    );
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC);
    // Bit depth 8, colour type 6 (RGBA), then default compression, filter and interlace.
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    // Every scanline starts with filter type 0.
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in 0..height as usize {
        raw.push(0u8);
        raw.extend_from_slice(&rgba[row * stride..(row + 1) * stride]);
    }
    let mut zlib = ZlibEncoder::new(Vec::new(), level());
    zlib.write_all(&raw).expect("in-memory write");
    let idat = zlib.finish().expect("in-memory write");
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    out
}

pub fn frame_to_png(frame: &Frame) -> Vec<u8> {
    let (w, h) = (frame.width(), frame.height());
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    for px in frame.as_slice() {
        let argb = (*px) as u32;
        rgba.extend_from_slice(&[
            ((argb >> 16) & 0xFF) as u8,
            ((argb >> 8) & 0xFF) as u8,
            (argb & 0xFF) as u8,
            ((argb >> 24) & 0xFF) as u8,
        ]);
    }
    encode_rgba(w, h, &rgba)
}

/// The CRC covers the type and the data, not the length.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32(buf: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in buf {
        crc = CRC_TABLE[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

const fn crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320u32 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

static CRC_TABLE: [u32; 256] = crc_table();

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        encode_rgba(
            2,
            2,
            &[
                0xFF, 0x00, 0x00, 0xFF, // red, opaque
                0x00, 0xFF, 0x00, 0xFF, // green, opaque
                0x00, 0x00, 0xFF, 0x80, // blue, half
                0x00, 0x00, 0x00, 0x00, // black, clear
            ],
        )
    }

    #[test]
    fn structure() {
        let png = fixture();
        assert_eq!(&png[..8], &MAGIC, "the PNG signature mutated");
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 2);
        assert_eq!(png[24], 8, "bit depth");
        assert_eq!(png[25], 6, "colour type (RGBA)");
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND", "IEND tail");
        assert_eq!(u32::from_be_bytes(png[png.len() - 4..].try_into().unwrap()), crc32(b"IEND"));
    }

    #[test]
    fn deterministic_and_mutation_sensitive() {
        let a = fixture();
        let b = fixture();
        assert_eq!(a, b, "the encoder must be deterministic");
        let mutated = encode_rgba(
            2,
            2,
            &[
                0xFF, 0x00, 0x00, 0xFF,
                0x00, 0xFF, 0x00, 0xFF,
                0x00, 0x00, 0xFF, 0x81,
                0x00, 0x00, 0x00, 0x00,
            ],
        );
        assert_ne!(a, mutated, "the encoder must be mutation-sensitive");
    }

    #[test]
    fn golden_checksum() {
        let png = fixture();
        let mut sum = 0u64;
        for (i, b) in png.iter().enumerate() {
            sum = sum.wrapping_mul(131).wrapping_add(*b as u64 + i as u64);
        }
        assert_eq!(sum, GOLDEN_SUM, "the PNG golden moved (record the change)");
    }

    const GOLDEN_SUM: u64 = 13345889541535704033;

    #[test]
    fn frame_round_trip_shape() {
        let frame = Frame::new(vec![0xFFFF_0000u32 as i32; 4], 2, 2, 1);
        let png = frame_to_png(&frame);
        assert_eq!(&png[..8], &MAGIC);
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
    }
}