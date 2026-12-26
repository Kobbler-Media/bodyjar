//! How the pixels of an image type round the colours stored in them.

use std::sync::Arc;

use super::geom::Rect;
use super::raster::Raster;

/// What an image can hold; rasters keep every colour as ARGB.
#[derive(Clone, Debug, Default)]
pub enum Format {
    #[default]
    Argb,
    Opaque,
    /// This many bits of red, green and blue, and no alpha.
    Packed([u32; 3]),
    /// This many steps of linear grey, and no alpha.
    Grey(f64),
    Indexed(Arc<[i32]>),
}

impl Format {
    pub fn store(&self, argb: i32) -> i32 {
        self.hold(argb, |value, bits| {
            let top = (1 << bits) - 1;
            (value * top * 2 + 255) / 510
        })
    }

    /// The colour an image holds after one was drawn: drawing drops low bits instead of rounding.
    pub fn draw(&self, argb: i32) -> i32 {
        self.hold(argb, |value, bits| value >> (8 - bits))
    }

    fn hold(&self, argb: i32, reduce: fn(i32, u32) -> i32) -> i32 {
        match self {
            Format::Argb => argb,
            Format::Opaque => argb | OPAQUE,
            Format::Packed(bits) => {
                let channel = |i: usize| {
                    let (shift, top) = (16 - 8 * i, (1 << bits[i]) - 1);
                    let value = reduce(argb >> shift & 0xFF, bits[i]);
                    ((value * 510 + top) / (2 * top)) << shift
                };
                OPAQUE | channel(0) | channel(1) | channel(2)
            }
            Format::Grey(steps) => {
                let light = |shift: u32| to_linear(f64::from(argb >> shift & 0xFF) / 255.0);
                let grey = 0.2125 * light(16) + 0.7154 * light(8) + 0.0721 * light(0);
                let grey = (from_linear((grey * steps).round() / steps) * 255.0).round() as i32;
                OPAQUE | grey << 16 | grey << 8 | grey
            }
            Format::Indexed(palette) => palette[nearest(palette, argb)],
        }
    }

    /// Turn the pixels of an area into colours the image holds, by [`Format::store`] or [`Format::draw`].
    pub fn settle(&self, r: &mut Raster, area: Rect, hold: fn(&Format, i32) -> i32) {
        let area = area.intersect(r.bounds());
        if matches!(self, Format::Argb) || area.is_empty() {
            return;
        }
        let w = r.width as usize;
        for row in r.pixels_mut().chunks_exact_mut(w).skip(area.y0 as usize).take(area.height() as usize) {
            for v in &mut row[area.x0 as usize..area.x1 as usize] {
                *v = hold(self, *v);
            }
        }
    }
}

const OPAQUE: i32 = 0xFF00_0000_u32 as i32;

fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn from_linear(v: f64) -> f64 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }
}

/// Anything invisible is as good as anything else invisible.
pub fn nearest(palette: &[i32], argb: i32) -> usize {
    if argb >> 24 == 0 {
        if let Some(clear) = palette.iter().position(|p| p >> 24 == 0) {
            return clear;
        }
    }
    let channel = |p: i32, shift: u32| p >> shift & 0xFF;
    let is_grey = |p: i32| p >> 24 == -1 && channel(p, 16) == channel(p, 8) && channel(p, 8) == channel(p, 0);
    if palette.iter().all(|p| is_grey(*p)) {
        let light = (channel(argb, 16) * 77 + channel(argb, 8) * 150 + channel(argb, 0) * 29 + 128) / 256;
        return (0..palette.len()).min_by_key(|i| (channel(palette[*i], 0) - light).abs()).unwrap_or(0);
    }
    let distance = |p: i32| -> i32 {
        [24, 16, 8, 0].into_iter().map(|shift| (channel(p, shift) - channel(argb, shift)).pow(2)).sum()
    };
    (0..palette.len()).min_by_key(|i| distance(palette[*i])).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_round_to_what_a_format_holds() {
        let palette: Arc<[i32]> = Arc::from([0xFF00_0000_u32 as i32, 0xFFFF_0000_u32 as i32, 0x0012_3456]);
        let cases: [(Format, u32, u32); 7] = [
            (Format::Argb, 0x1234_5678, 0x1234_5678),
            (Format::Opaque, 0x1234_5678, 0xFF34_5678),
            (Format::Packed([5, 6, 5]), 0xFFFF_8000, 0xFFFF_8200),
            (Format::Grey(255.0), 0xFFFF_FFFF, 0xFFFF_FFFF),
            (Format::Grey(255.0), 0xFF80_8080, 0xFF80_8080),
            (Format::Indexed(palette.clone()), 0xFFC0_1000, 0xFFFF_0000),
            (Format::Indexed(palette), 0x00FF_0000, 0x0012_3456),
        ];
        for (format, stored, held) in cases {
            assert_eq!(format.store(stored as i32) as u32, held, "{format:?} {stored:x}");
        }
        let packed = Format::Packed([5, 6, 5]);
        assert_eq!((packed.store(200 << 16), packed.draw(200 << 16)), (OPAQUE | 0xC5 << 16, OPAQUE | 0xCE << 16));
    }

    #[test]
    fn only_the_drawn_area_is_rounded() {
        let mut r = Raster::new(3, 2);
        Format::Opaque.settle(&mut r, Rect::new(1, 1, 9, 9), Format::draw);
        assert_eq!(r.pixels(), [0, 0, 0, 0, OPAQUE, OPAQUE]);
    }
}
