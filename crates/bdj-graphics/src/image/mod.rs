//! Decodes the pictures applications load (PNG, JPEG and GIF) into ARGB bitmaps.

mod gif;
mod jpeg;
mod png;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Not a PNG, JPEG or GIF file.
    NotAnImage,
    /// The file is damaged, or uses something its decoder does not know.
    Damaged(String),
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::NotAnImage => write!(f, "not a PNG, JPEG or GIF file"),
            ImageError::Damaged(why) => write!(f, "{why}"),
        }
    }
}

impl std::error::Error for ImageError {}

fn damaged(why: impl std::fmt::Display) -> ImageError {
    ImageError::Damaged(why.to_string())
}

/// A decoded picture: rows of `0xAARRGGBB`, not premultiplied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageBitmap {
    width: u32,
    height: u32,
    pixels: Vec<i32>,
}

impl ImageBitmap {
    /// Wrap a decoded buffer of `width * height` pixels.
    pub fn new(width: u32, height: u32, pixels: Vec<i32>) -> ImageBitmap {
        debug_assert_eq!(pixels.len(), width as usize * height as usize);
        ImageBitmap { width, height, pixels }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row.
    pub fn pixels(&self) -> &[i32] {
        &self.pixels
    }

    pub fn into_pixels(self) -> Vec<i32> {
        self.pixels
    }

    /// # Panics
    /// If `(x, y)` is outside the picture.
    pub fn get(&self, x: u32, y: u32) -> i32 {
        self.pixels[y as usize * self.width as usize + x as usize]
    }
}

fn argb([r, g, b, a]: [u8; 4]) -> i32 {
    i32::from_be_bytes([a, r, g, b])
}

/// Decode a picture; its first bytes say which format it is in.
pub fn decode(bytes: &[u8]) -> Result<ImageBitmap, ImageError> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        png::decode(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        jpeg::decode(bytes)
    } else if bytes.starts_with(b"GIF8") {
        gif::decode(bytes)
    } else {
        Err(ImageError::NotAnImage)
    }
}
