//! Fills outlines into 8-bit coverage bitmaps with 4x4 samples per pixel and the nonzero winding
//! rule. All arithmetic is on integers, so the output is the same on every host.

use crate::font::outline::Contour;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlyphRaster {
    /// The advance in pixels ([`crate::font::db::advance_px`]).
    pub advance: i32,
    /// The left bearing in pixels, like FreeType's `bitmap_left`.
    pub left: i32,
    /// Rows above the baseline, like FreeType's `bitmap_top`.
    pub top: i32,
    pub width: u32,
    pub height: u32,
    /// Coverage from 0 to 255, row-major, `width * height` long. Empty for a glyph without an
    /// outline.
    pub alpha: Vec<u8>,
}

/// Rounds towards negative infinity: rows above the baseline are negative.
fn floor_div(a: i32, b: i32) -> i32 {
    if a >= 0 {
        a / b
    } else {
        -((-a + b - 1) / b)
    }
}

fn round_div(num: i64, den: i64) -> i64 {
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// The largest glyph bitmap side, in pixels.
const MAX_SIDE: i32 = 4096;

/// Whether the outline's bitmap is small enough to allocate; a malformed font
/// can ask for gigabytes.
pub fn fits_bitmap(contours: &[Contour]) -> bool {
    let points = || contours.iter().flat_map(|c| &c.pts);
    let fits = |axis: fn(&(i32, i32)) -> i32| {
        let min = points().map(axis).min().unwrap_or(0);
        let max = points().map(axis).max().unwrap_or(0);
        i64::from(max) - i64::from(min) <= i64::from(MAX_SIDE) * 64
    };
    fits(|p| p.0) && fits(|p| p.1)
}

/// Rasterise contours in 26.6 pixels, y down, baseline at 0. `advance` is copied to the result.
pub fn rasterize(contours: &[Contour], advance: i32) -> GlyphRaster {
    let mut xmin = i32::MAX;
    let mut xmax = i32::MIN;
    let mut ymin = i32::MAX;
    let mut ymax = i32::MIN;
    for c in contours {
        for &(x, y) in &c.pts {
            xmin = xmin.min(x);
            xmax = xmax.max(x);
            ymin = ymin.min(y);
            ymax = ymax.max(y);
        }
    }
    if xmin > xmax {
        return GlyphRaster {
            advance,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            alpha: Vec::new(),
        };
    }
    let left = floor_div(xmin, 64);
    // Spans are half-open, so the last pixel is the one that holds `max - 1`.
    let right = floor_div(xmax.saturating_sub(1), 64);
    let r0 = floor_div(ymin, 64);
    let r1 = floor_div(ymax.saturating_sub(1), 64);
    let width = (right - left + 1) as u32;
    let height = (r1 - r0 + 1) as u32;
    let top = -r0;
    let mut cov = vec![0u16; (width * height) as usize];
    // Sample centres within a pixel, in 26.6.
    const SUBS: [i32; 4] = [8, 24, 40, 56];
    for r in r0..=r1 {
        for &sy_off in &SUBS {
            let sy = r * 64 + sy_off;
            let mut cross: Vec<(i64, i32)> = Vec::new();
            for c in contours {
                let n = c.pts.len();
                for i in 0..n {
                    let (ax, ay) = c.pts[i];
                    let (bx, by) = c.pts[(i + 1) % n];
                    // Opposite directions must cancel, so that a contour wound the other way cuts a
                    // hole.
                    let (y0, x0, y1, x1, d) = if ay <= sy && by > sy {
                        (ay, ax, by, bx, 1)
                    } else if by <= sy && ay > sy {
                        (by, bx, ay, ax, -1)
                    } else {
                        continue;
                    };
                    let x = x0 as i64
                        + round_div((sy - y0) as i64 * (x1 - x0) as i64, (y1 - y0) as i64);
                    cross.push((x, d));
                }
            }
            if cross.is_empty() {
                continue;
            }
            cross.sort();
            let mut wind = 0i32;
            let mut prev: Option<i64> = None;
            for &(x, d) in &cross {
                if wind != 0 {
                    if let Some(px) = prev {
                        let c0 = floor_div(px as i32, 64);
                        let c1 = floor_div((x - 1) as i32, 64);
                        let row_base = (r - r0) as usize * width as usize;
                        for c in c0..=c1 {
                            let col = c - left;
                            if col < 0 || col >= width as i32 {
                                continue;
                            }
                            for &off in &SUBS {
                                let sx = c as i64 * 64 + off as i64;
                                if sx >= px && sx < x {
                                    cov[row_base + col as usize] += 1;
                                }
                            }
                        }
                    }
                }
                wind += d;
                prev = Some(x);
            }
        }
    }
    let alpha = cov
        .iter()
        .map(|c| ((*c as u32 * 255) / 16) as u8)
        .collect();
    GlyphRaster {
        advance,
        left,
        top,
        width,
        height,
        alpha,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unit_square_covers_exactly() {
        let sq = Contour {
            pts: vec![(0, 0), (64, 0), (64, 64), (0, 64)],
        };
        let r = rasterize(&[sq], 100);
        assert_eq!((r.width, r.height, r.left, r.top), (1, 1, 0, 0));
        assert_eq!(r.alpha, vec![255]);
        assert_eq!(r.advance, 100);
    }

    #[test]
    fn a_half_covered_pixel_counts_eight() {
        let sq = Contour {
            pts: vec![(0, 0), (32, 0), (32, 64), (0, 64)],
        };
        let r = rasterize(&[sq], 0);
        // 8 of the 16 samples.
        assert_eq!(r.alpha, vec![127u8]);
    }

    #[test]
    fn a_hole_keeps_nonzero_winding_out() {
        let outer = Contour {
            pts: vec![(0, 0), (0, 192), (192, 192), (192, 0)],
        };
        let inner = Contour {
            pts: vec![(64, 64), (128, 64), (128, 128), (64, 128)],
        };
        let r = rasterize(&[outer, inner], 0);
        assert_eq!((r.width, r.height), (3, 3));
        assert_eq!(r.alpha[0], 255, "the top-left corner stays covered");
        assert_eq!(r.alpha[4], 0, "the hole pixel is hollow");
        assert_eq!(r.alpha[8], 255, "the bottom-right corner stays covered");
    }

    #[test]
    fn only_glyphs_up_to_the_bitmap_limit_fit() {
        for (width, height, fits) in [(4096, 1, true), (4097, 1, false), (1, 4097, false)] {
            let corner = Contour {
                pts: vec![(0, 0), (width * 64, 0), (0, -height * 64)],
            };
            assert_eq!(fits_bitmap(&[corner]), fits, "{width}x{height}");
        }
    }

    #[test]
    fn an_empty_glyph_is_advance_only() {
        let r = rasterize(&[], 42);
        assert_eq!(r.advance, 42);
        assert_eq!((r.width, r.height), (0, 0));
        assert!(r.alpha.is_empty());
    }
}