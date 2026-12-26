//! Turns ARGB areas into a palette and runs of its entries.

use bodyjar::Rect;

use crate::types::{PaletteEntry, Run};

const COLOURS: usize = 256;
/// The entry discs use for "nothing here" too.
const TRANSPARENT: u8 = 0xff;
/// Planes at least this high use the HD colour matrix.
const HD_LINES: u32 = 577;

pub struct Picture {
    pub palette: [PaletteEntry; COLOURS],
    /// Row by row; every row ends with a run of length 0.
    pub runs: Vec<Run>,
}

/// `None` if the area has more colours than a palette.
pub fn encode(pixels: &[u32], width: u32, area: Rect, plane_height: u32) -> Option<Picture> {
    let mut colours: Vec<u32> = Vec::new();
    let mut runs = Vec::new();
    for y in area.y..area.y + area.h {
        let start = (y * width + area.x) as usize;
        let row = &pixels[start..start + area.w as usize];
        for same in row.chunk_by(|a, b| a == b || (a | b) >> 24 == 0) {
            let index = match same[0] {
                colour if colour >> 24 == 0 => TRANSPARENT,
                // Neighbouring runs share few colours, so the last ones are the likely ones.
                colour => match colours.iter().rposition(|c| *c == colour) {
                    Some(index) => index as u8,
                    None if colours.len() == usize::from(TRANSPARENT) => return None,
                    None => {
                        colours.push(colour);
                        (colours.len() - 1) as u8
                    }
                },
            };
            runs.push(Run { len: same.len() as u16, color: index.into() });
        }
        runs.push(Run { len: 0, color: 0 });
    }
    let mut palette = [PaletteEntry { y: 16, cr: 128, cb: 128, t: 0 }; COLOURS];
    for (entry, colour) in palette.iter_mut().zip(colours) {
        *entry = to_ycbcr(colour, plane_height);
    }
    Some(Picture { palette, runs })
}

fn to_ycbcr(argb: u32, plane_height: u32) -> PaletteEntry {
    let (kr, kb) = if plane_height >= HD_LINES { (0.2126, 0.0722) } else { (0.299, 0.114) };
    let [alpha, r, g, b] = argb.to_be_bytes();
    let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.0);
    let y = kr * r + (1.0 - kr - kb) * g + kb * b;
    let chroma = |c: f32, k: f32| (128.0 + 224.0 * (c - y) / (2.0 * (1.0 - k))).round() as u8;
    PaletteEntry { y: (16.0 + 219.0 * y).round() as u8, cr: chroma(r, kr), cb: chroma(b, kb), t: alpha }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_convert_to_video_levels() {
        let entry = |y, cr, cb, t| PaletteEntry { y, cr, cb, t };
        let cases = [
            (0xffff_ffff, 1080, entry(235, 128, 128, 255)),
            (0x8000_0000, 1080, entry(16, 128, 128, 128)),
            (0xffff_0000, 1080, entry(63, 240, 102, 255)),
            (0xffff_0000, 480, entry(81, 240, 90, 255)),
            (0xff00_00ff, 1080, entry(32, 118, 240, 255)),
        ];
        for (argb, height, want) in cases {
            assert_eq!(to_ycbcr(argb, height), want, "{argb:x} at {height}");
        }
    }

    #[test]
    fn rows_become_runs() {
        const A: u32 = 0xff00_0000;
        const B: u32 = 0xffff_ffff;
        let pixels = [9, 0, 7, 9, 9, A, A, 9, 9, B, A, 9];
        let picture = encode(&pixels, 4, Rect::new(1, 0, 2, 3), 1080).unwrap();
        let runs: Vec<_> = picture.runs.iter().map(|r| (r.len, r.color)).collect();
        assert_eq!(runs, [(2, 255), (0, 0), (2, 0), (0, 0), (1, 1), (1, 0), (0, 0)]);
        assert_eq!((picture.palette[0].y, picture.palette[1].y, picture.palette[255].t), (16, 235, 0));
    }

    #[test]
    fn too_many_colours_do_not_fit() {
        let pixels: Vec<u32> = (0..256).map(|i| 0xff00_0000 | i).collect();
        assert!(encode(&pixels, 256, Rect::new(0, 0, 256, 1), 1080).is_none());
        assert!(encode(&pixels, 256, Rect::new(0, 0, 255, 1), 1080).is_some());
    }
}
