//! The pixel buffer every operation reads and writes.

use std::sync::Arc;

use bdj_graphics::buffers;

use super::geom::Rect;

/// Larger requests give an empty raster rather than exhausting memory.
const MAX_PIXELS: i64 = 1 << 28;

/// Non-premultiplied ARGB pixels, copied on write when shared.
#[derive(Clone, Debug)]
pub struct Raster {
    pub width: i32,
    pub height: i32,
    pixels: Arc<Vec<i32>>,
}

impl Raster {
    /// A transparent raster; negative or absurdly large sizes give an empty one.
    pub fn new(width: i32, height: i32) -> Raster {
        let (width, height) = usable_size(width, height);
        let len = width as usize * height as usize;
        Raster {
            width,
            height,
            pixels: Arc::new(buffers::take(len)),
        }
    }

    /// Wraps row-major pixels, padding or truncating them to `width * height`.
    pub fn from_pixels(width: i32, height: i32, mut pixels: Arc<Vec<i32>>) -> Raster {
        let (width, height) = usable_size(width, height);
        let len = width as usize * height as usize;
        if pixels.len() != len {
            Arc::make_mut(&mut pixels).resize(len, 0);
        }
        Raster {
            width,
            height,
            pixels,
        }
    }

    /// The row-major pixels.
    pub fn pixels(&self) -> &[i32] {
        &self.pixels
    }

    /// A shared buffer is copied first.
    pub fn pixels_mut(&mut self) -> &mut [i32] {
        if Arc::strong_count(&self.pixels) > 1 {
            let mut copy = buffers::take(self.pixels.len());
            copy.copy_from_slice(&self.pixels);
            self.pixels = Arc::new(copy);
        }
        Arc::make_mut(&mut self.pixels).as_mut_slice()
    }

    /// Make every pixel transparent.
    pub fn clear(&mut self) {
        // Writing to a plane nothing was drawn on would make its memory resident.
        if self.pixels.iter().all(|p| *p == 0) {
            return;
        }
        match Arc::get_mut(&mut self.pixels) {
            Some(pixels) => pixels.fill(0),
            None => *self = Raster::new(self.width, self.height),
        }
    }

    pub fn share(&self) -> Arc<Vec<i32>> {
        Arc::clone(&self.pixels)
    }

    pub fn bounds(&self) -> Rect {
        Rect::xywh(0, 0, self.width, self.height)
    }

    /// One pixel, or transparent outside the raster.
    pub fn get(&self, x: i32, y: i32) -> i32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return 0;
        }
        self.pixels[y as usize * self.width as usize + x as usize]
    }
}

impl Drop for Raster {
    fn drop(&mut self) {
        if let Some(pixels) = Arc::get_mut(&mut self.pixels) {
            buffers::give(std::mem::take(pixels));
        }
    }
}

fn usable_size(width: i32, height: i32) -> (i32, i32) {
    let (width, height) = (width.max(0), height.max(0));
    if i64::from(width) * i64::from(height) > MAX_PIXELS {
        (0, 0)
    } else {
        (width, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_sanitised() {
        for (w, h, bounds, len) in [
            (3, 2, Rect::new(0, 0, 3, 2), 6),
            (-1, 5, Rect::new(0, 0, 0, 5), 0),
            (i32::MAX, i32::MAX, Rect::default(), 0),
        ] {
            let r = Raster::new(w, h);
            assert_eq!((r.bounds(), r.pixels().len()), (bounds, len), "{w}x{h}");
        }
        let padded = Raster::from_pixels(2, 2, Arc::new(vec![7; 3]));
        assert_eq!(padded.pixels(), [7, 7, 7, 0]);
    }

    #[test]
    fn clearing_does_not_reach_sharers() {
        for is_shared in [false, true] {
            let mut a = Raster::from_pixels(2, 1, Arc::new(vec![1, 2]));
            let shared = is_shared.then(|| a.share());
            a.clear();
            assert_eq!(a.pixels(), [0, 0]);
            assert!(shared.is_none_or(|s| s[..] == [1, 2]));
        }
    }

    #[test]
    fn writes_do_not_reach_sharers() {
        let mut a = Raster::from_pixels(2, 1, Arc::new(vec![1, 2]));
        let shared = a.share();
        a.pixels_mut()[0] = 9;
        assert_eq!((a.pixels(), &shared[..]), (&[9, 2][..], &[1, 2][..]));
        assert_eq!((a.get(1, 0), a.get(2, 0), a.get(0, -1)), (2, 0, 0));
    }
}
