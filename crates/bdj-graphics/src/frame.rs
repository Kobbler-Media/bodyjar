//! An owned copy of the plane.

/// A full-plane snapshot (straight-alpha ARGB), for PNG capture and tests.
#[derive(Clone, Debug)]
pub struct Frame {
    pixels: Vec<i32>,
    width: u32,
    height: u32,
    version: u64,
}

impl Frame {
    /// # Panics
    /// If `pixels.len() != width * height`.
    pub fn new(pixels: Vec<i32>, width: u32, height: u32, version: u64) -> Frame {
        assert_eq!(
            pixels.len(),
            (width as usize) * (height as usize),
            "the frame buffer must match the geometry"
        );
        Frame { pixels, width, height, version }
    }

    /// The pixels, row-major with a stride of `width`.
    pub fn as_slice(&self) -> &[i32] {
        &self.pixels
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// The plane version this was taken at.
    pub fn version(&self) -> u64 {
        self.version
    }
}
