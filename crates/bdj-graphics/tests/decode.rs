//! Pictures of every kind a disc may carry. The pixels are written here by hand and by
//! `images/gen.py` into the files, or read off libjpeg's output for the JPEG ones.

use bdj_graphics::image::{decode, ImageBitmap, ImageError};

const CLEAR: u32 = 0;
const RED: u32 = 0xFFFF_0000;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFF00_00FF;
const YELLOW: u32 = 0xFFFF_FF00;
const BLACK: u32 = 0xFF00_0000;

macro_rules! picture {
    ($name:literal) => {
        decode(include_bytes!(concat!("images/", $name))).expect($name)
    };
}

fn pixels(picture: &ImageBitmap) -> Vec<u32> {
    picture.pixels().iter().map(|p| *p as u32).collect()
}

#[test]
fn lossless_pictures_decode_exactly() {
    let clear_green = 0x0000_FF00;
    let clear_gray = 0x0080_8080;
    let gray = |g: u32| 0xFF00_0000 | (g * 0x01_0101);
    let cases: &[(ImageBitmap, u32, &[u32])] = &[
        (
            picture!("palette8-trns.png"),
            4,
            &[RED, clear_green, BLUE, YELLOW, YELLOW, RED, clear_green, BLUE],
        ),
        (picture!("palette2.png"), 4, &[RED, GREEN, BLUE, YELLOW]),
        (picture!("gray8-trns.png"), 4, &[BLACK, clear_gray, gray(255), clear_gray]),
        (picture!("graya8.png"), 4, &[gray(10), 0x8050_5050, 0x40A0_A0A0, 0x00FF_FFFF]),
        (picture!("rgba8.png"), 2, &[RED, 0x8000_FF00, 0x4000_00FF, 0x00FF_FFFF]),
        (picture!("gray4.png"), 4, &[BLACK, gray(85), gray(170), gray(255)]),
        (picture!("sixteen-bit.png"), 2, &[0xFFFF_0012, 0xFF00_FF7F]),
        (picture!("interlaced.png"), 2, &[gray(9), gray(20), gray(30), gray(40)]),
        (picture!("offset.gif"), 4, &[CLEAR, RED & 0xFF_FFFF, GREEN, CLEAR, CLEAR, BLUE, YELLOW, CLEAR]),
    ];
    for (i, (picture, width, want)) in cases.iter().enumerate() {
        assert_eq!(picture.width(), *width, "case {i}");
        assert_eq!(pixels(picture), *want, "case {i}");
    }
}

#[test]
fn jpegs_decode_close_to_libjpeg() {
    const BLOCKS: &[(u32, u32, u32)] = &[
        (0, 0, 0xE1_1923),
        (1, 1, 0xD7_2315),
        (3, 3, 0xD9_190E),
        (4, 4, 0xE8_F11E),
        (6, 6, 0xF1_F324),
        (1, 4, 0x22_3CD7),
    ];
    type Spots = &'static [(u32, u32, u32)];
    let cases: [(&str, ImageBitmap, Spots); 4] = [
        ("baseline", picture!("jpeg-baseline.jpg"), BLOCKS),
        ("progressive", picture!("jpeg-progressive.jpg"), BLOCKS),
        ("gray", picture!("jpeg-gray.jpg"), &[(1, 1, 0x64_6464)]),
        ("cmyk", picture!("jpeg-cmyk.jpg"), &[(1, 1, 0xFF_0000)]),
    ];
    // Decoders round the inverse transform differently.
    const TOLERANCE: u8 = 12;
    for (name, picture, points) in cases {
        assert_eq!((picture.width(), picture.height()), (8, 8), "{name}");
        for &(x, y, want) in points {
            let [alpha, got @ ..] = picture.get(x, y).to_be_bytes();
            let [_, want @ ..] = want.to_be_bytes();
            let close = got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= TOLERANCE);
            assert!(alpha == 255 && close, "{name} at {x},{y}: {got:?}, not {want:?}");
        }
    }
}

#[test]
fn damaged_files_are_errors() {
    let png = include_bytes!("images/rgba8.png");
    let gif = include_bytes!("images/offset.gif");
    let jpeg = include_bytes!("images/jpeg-baseline.jpg");
    assert_eq!(decode(b"not a picture"), Err(ImageError::NotAnImage));
    assert_eq!(decode(b""), Err(ImageError::NotAnImage));
    for cut in [&png[..40], &png[..60], &gif[..10], &gif[..40], &jpeg[..2], &jpeg[..100]] {
        assert!(matches!(decode(cut), Err(ImageError::Damaged(_))), "{} bytes", cut.len());
    }
}
