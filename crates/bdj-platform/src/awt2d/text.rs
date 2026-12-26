//! Anti-aliased text from the font database's glyph rasters.

use std::sync::Arc;

use bdj_graphics::font::{FaceModel, FontDb};

use super::composite::{cover_span, Composite, Rule};
use super::geom::Rect;
use super::raster::Raster;

/// Larger sizes would need glyph bitmaps of many megabytes; nothing is drawn.
const MAX_SIZE: i32 = 2048;
/// Ink is assumed to stay within this many ems of the pen.
const REACH_EMS: i64 = 16;

/// Draws one line of text with the pen starting at `(x, baseline)`. Characters
/// the face cannot supply are skipped without advancing.
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    dst: &mut Raster,
    clip: Rect,
    fonts: &mut FontDb,
    face: &Arc<FaceModel>,
    size: i32,
    text: &str,
    x: i32,
    baseline: i32,
    color: i32,
    comp: Composite,
) -> Rect {
    let clip = clip.intersect(dst.bounds());
    let mut touched = Rect::default();
    if clip.is_empty() || !(1..=MAX_SIZE).contains(&size) || comp.rule == Rule::Dst {
        return touched;
    }
    let (left, right) = (i64::from(clip.x0), i64::from(clip.x1));
    let (top, bottom) = (i64::from(clip.y0), i64::from(clip.y1));
    let reach = REACH_EMS * i64::from(size);
    let baseline = i64::from(baseline);
    if baseline + reach <= top || baseline - reach >= bottom {
        return touched;
    }

    let (color, comp) = comp.fold(color);
    let stride = dst.width as usize;
    let mut pen = i64::from(x);
    for ch in text.chars() {
        if pen - reach >= right {
            break;
        }
        if pen + reach <= left {
            pen += i64::from(fonts.advance(face, size, ch).unwrap_or(0));
            continue;
        }
        let Some(glyph) = fonts.glyph(face, size, ch) else {
            continue;
        };
        let gx = pen + i64::from(glyph.left);
        let gy = baseline - i64::from(glyph.top);
        pen += i64::from(glyph.advance);
        let (x0, x1) = (gx.max(left), (gx + i64::from(glyph.width)).min(right));
        let (y0, y1) = (gy.max(top), (gy + i64::from(glyph.height)).min(bottom));
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let width = (x1 - x0) as usize;
        let pixels = dst.pixels_mut();
        for y in y0..y1 {
            let mask = (y - gy) as usize * glyph.width as usize + (x0 - gx) as usize;
            let out = y as usize * stride + x0 as usize;
            cover_span(
                &mut pixels[out..out + width],
                color,
                &glyph.alpha[mask..mask + width],
                comp,
            );
        }
        touched = touched.union(Rect::new(x0 as i32, y0 as i32, x1 as i32, y1 as i32));
    }
    touched
}

#[cfg(test)]
mod tests {
    use super::*;
    use bdj_graphics::source_over;

    const INK: i32 = 0xC0FF_8040u32 as i32;
    const GROUND: i32 = 0xFF10_2030u32 as i32;

    fn canvas() -> Raster {
        let mut r = Raster::new(80, 30);
        r.pixels_mut().fill(GROUND);
        r
    }

    /// The per-pixel placement rule: bitmap at (pen + left, baseline - top).
    fn reference(fonts: &mut FontDb, face: &FaceModel, text: &str, x: i32, base: i32) -> Raster {
        let mut r = canvas();
        let mut pen = x;
        for g in text.chars().filter_map(|c| fonts.glyph(face, 20, c)) {
            for (i, &a) in g.alpha.iter().enumerate() {
                let (col, row) = (i as i32 % g.width as i32, i as i32 / g.width as i32);
                let (px, py) = (pen + g.left + col, base - g.top + row);
                let alpha = 0xC0 * u32::from(a) / 255;
                if alpha != 0 && (0..80).contains(&px) && (0..30).contains(&py) {
                    let at = (py * 80 + px) as usize;
                    let ink = (INK as u32 & 0xFF_FFFF | alpha << 24) as i32;
                    r.pixels_mut()[at] = source_over(ink, r.get(px, py));
                }
            }
            pen += g.advance;
        }
        r
    }

    #[test]
    fn matches_the_glyph_placement_rule() {
        let mut fonts = FontDb::new();
        let face = fonts.default_face();
        for (text, x, base) in [
            ("Play gj", 3, 20),
            ("Play", -7, 5),
            ("wide enough to leave the canvas", 10, 28),
            ("skip\u{10FFFF}ped", 0, 20),
        ] {
            let want = reference(&mut fonts, &face, text, x, base);
            let mut got = canvas();
            let all = got.bounds();
            let comp = Composite::default();
            let touched = draw_text(
                &mut got, all, &mut fonts, &face, 20, text, x, base, INK, comp,
            );
            assert_eq!(got.pixels(), want.pixels(), "{text}");
            assert!(all.contains(touched) && !touched.is_empty());

            let clip = Rect::new(12, 8, 30, 18);
            let mut part = canvas();
            let touched = draw_text(
                &mut part, clip, &mut fonts, &face, 20, text, x, base, INK, comp,
            );
            assert!(clip.contains(touched));
            for y in 0..30 {
                for x in 0..80 {
                    let inside = clip.contains(Rect::xywh(x, y, 1, 1));
                    let want = if inside { want.get(x, y) } else { GROUND };
                    assert_eq!(part.get(x, y), want, "{text} at {x},{y}");
                }
            }
        }
    }

    #[test]
    fn nothing_visible() {
        let mut fonts = FontDb::new();
        let face = fonts.default_face();
        const MAX: i32 = i32::MAX;
        for (text, size, x, base) in [
            ("", 20, 0, 20),
            ("   ", 20, 0, 20),
            ("A", 0, 0, 20),
            ("A", -5, 0, 20),
            ("A", MAX, 0, 20),
            ("A", 20, MAX, 20),
            ("A", 20, i32::MIN, 20),
            ("A", 20, 0, MAX),
            ("A", 20, 0, i32::MIN),
        ] {
            let mut r = canvas();
            let all = r.bounds();
            let comp = Composite::default();
            let touched = draw_text(
                &mut r, all, &mut fonts, &face, size, text, x, base, INK, comp,
            );
            assert_eq!(touched, Rect::default(), "{text:?} {size} {x} {base}");
            assert!(r.pixels().iter().all(|&p| p == GROUND));
        }
    }
}
