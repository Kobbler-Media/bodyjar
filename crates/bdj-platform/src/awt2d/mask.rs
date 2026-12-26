//! Mattes: opacity applied to pixels drawn apart.

use super::geom::Rect;
use super::raster::Raster;

/// How much of something drawn shows.
#[derive(Clone, Debug)]
pub enum Mask {
    /// The same opacity everywhere, out of 255.
    Flat(u8),
    /// The opacity of an image's pixels, with its corner at an offset from what is drawn.
    /// Everything around the image shows fully.
    Image(Raster, (i32, i32)),
}

impl Mask {
    pub fn is_opaque(&self) -> bool {
        matches!(self, Mask::Flat(255))
    }

    /// Fades the pixels of something whose corner is at `origin`.
    pub fn apply(&self, dst: &mut Raster, origin: (i32, i32)) {
        let (image, at) = match self {
            Mask::Flat(255) => return,
            Mask::Flat(a) => {
                dst.pixels_mut().iter_mut().for_each(|p| *p = fade(*p, u32::from(*a)));
                return;
            }
            Mask::Image(image, at) => (image, at),
        };
        let (dx, dy) = (origin.0.saturating_add(at.0), origin.1.saturating_add(at.1));
        let area = Rect::xywh(dx, dy, image.width, image.height).intersect(dst.bounds());
        let stride = dst.width as usize;
        for y in area.y0..area.y1 {
            let row = &mut dst.pixels_mut()[y as usize * stride..];
            for x in area.x0..area.x1 {
                let p = &mut row[x as usize];
                *p = fade(*p, image.get(x - dx, y - dy) as u32 >> 24);
            }
        }
    }
}

fn fade(p: i32, by: u32) -> i32 {
    let a = ((p as u32 >> 24) * by + 127) / 255;
    if a == 0 { 0 } else { (p as u32 & 0xFF_FFFF | a << 24) as i32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn opacity_multiplies() {
        let alphas = |a: [u32; 6]| {
            let px = a.map(|a| if a == 0 { 0 } else { (a << 24 | 0x123456) as i32 });
            Raster::from_pixels(3, 2, Arc::new(px.to_vec()))
        };
        let image = |at| Mask::Image(Raster::from_pixels(2, 1, Arc::new(vec![0, 0x80 << 24])), at);
        const MAX: i32 = i32::MAX;
        for (mask, origin, want) in [
            (Mask::Flat(255), (0, 0), [255, 255, 255, 200, 0, 1]),
            (Mask::Flat(128), (0, 0), [128, 128, 128, 100, 0, 1]),
            (Mask::Flat(0), (0, 0), [0; 6]),
            (image((0, 0)), (0, 0), [0, 128, 255, 200, 0, 1]),
            (image((1, 1)), (-1, -1), [0, 128, 255, 200, 0, 1]),
            (image((-1, 1)), (0, 0), [255, 255, 255, 100, 0, 1]),
            (image((MAX, MAX)), (MAX, 0), [255, 255, 255, 200, 0, 1]),
        ] {
            let mut r = alphas([255, 255, 255, 200, 0, 1]);
            mask.apply(&mut r, origin);
            assert_eq!(r.pixels(), alphas(want).pixels(), "{mask:?} {origin:?}");
        }
    }
}
