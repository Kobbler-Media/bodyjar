//! Image drawing and area copies.

use bdj_graphics::source_over;

use super::composite::{Blender, Composite, Rule};
use super::geom::Rect;
use super::raster::Raster;
use super::sample::{bilinear, nearest, row, Axis};

/// How to place part of an image on a raster.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImageDraw {
    /// A different size from `src` scales.
    pub dst: Rect,
    /// Parts outside the image draw nothing.
    pub src: Rect,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Colour placed under the image's transparent pixels.
    pub background: Option<i32>,
    pub composite: Composite,
    /// Bilinear instead of nearest-neighbour scaling.
    pub smooth: bool,
}

impl ImageDraw {
    /// Builds the request for the `java.awt` eight-corner form, where swapped
    /// corners mirror the image.
    #[allow(clippy::too_many_arguments)]
    pub fn from_corners(
        dx1: i32,
        dy1: i32,
        dx2: i32,
        dy2: i32,
        sx1: i32,
        sy1: i32,
        sx2: i32,
        sy2: i32,
    ) -> ImageDraw {
        let ordered = |x1: i32, y1: i32, x2: i32, y2: i32| {
            Rect::new(x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2))
        };
        ImageDraw {
            dst: ordered(dx1, dy1, dx2, dy2),
            src: ordered(sx1, sy1, sx2, sy2),
            flip_x: (dx1 > dx2) != (sx1 > sx2),
            flip_y: (dy1 > dy2) != (sy1 > sy2),
            background: None,
            composite: Composite::default(),
            smooth: false,
        }
    }
}

/// Returns the area drawn.
pub fn draw_image(dst: &mut Raster, clip: Rect, src: &Raster, op: &ImageDraw) -> Rect {
    let area = op.dst.intersect(clip).intersect(dst.bounds());
    if area.is_empty() || op.src.is_empty() || op.composite.rule == Rule::Dst {
        return Rect::default();
    }
    let xs = Axis::new((op.src.x0, op.src.x1), (op.dst.x0, op.dst.x1), op.flip_x);
    let ys = Axis::new((op.src.y0, op.src.y1), (op.dst.y0, op.dst.y1), op.flip_y);
    let (left, top) = (i64::from(op.dst.x0), i64::from(op.dst.y0));
    let (i0, i1) = xs.visible(
        i64::from(area.x0) - left,
        i64::from(area.x1) - left,
        src.width.into(),
    );
    let (j0, j1) = ys.visible(
        i64::from(area.y0) - top,
        i64::from(area.y1) - top,
        src.height.into(),
    );
    if i0 >= i1 || j0 >= j1 {
        return Rect::default();
    }

    let width = (i1 - i0) as usize;
    let unscaled = xs.unscaled() && ys.unscaled();
    let direct = unscaled && !op.flip_x && op.background.is_none();
    let smooth = op.smooth && !unscaled;
    let mut scratch = vec![0; if direct { 0 } else { width }];
    let mut scratch_y = None;
    let blender = Blender::new(op.composite);
    let stride = dst.width as usize;
    let first = (top + j0) as usize * stride + (left + i0) as usize;
    let pixels = dst.pixels_mut();
    for j in j0..j1 {
        let start = first + (j - j0) as usize * stride;
        let out = &mut pixels[start..start + width];
        let y = ys.texel(j);
        if direct {
            let x = xs.texel(i0) as usize;
            blender.span(out, &row(src, y)[x..x + width]);
            continue;
        }
        // Enlarged nearest-neighbour rows repeat; resample only on change.
        if smooth || scratch_y != Some(y) {
            if smooth {
                bilinear(&mut scratch, src, &xs, &ys, i0, j);
            } else {
                nearest(&mut scratch, row(src, y), &xs, i0);
            }
            if let Some(background) = op.background {
                scratch
                    .iter_mut()
                    .for_each(|p| *p = source_over(*p, background));
            }
            scratch_y = Some(y);
        }
        blender.span(out, &scratch);
    }
    Rect::new(
        (left + i0) as i32,
        (top + j0) as i32,
        (left + i1) as i32,
        (top + j1) as i32,
    )
}

/// Draws a raster onto itself, reading the pixels as they were before the call.
pub fn copy_within_self(dst: &mut Raster, clip: Rect, op: &ImageDraw) -> Rect {
    let before = dst.clone();
    draw_image(dst, clip, &before, op)
}

/// Copies `area` by `(dx, dy)` as if through a temporary; only the destination
/// is clipped. Returns the area written.
pub fn copy_area(dst: &mut Raster, clip: Rect, area: Rect, dx: i32, dy: i32) -> Rect {
    let to = area
        .intersect(dst.bounds())
        .translate(dx, dy)
        .intersect(clip)
        .intersect(dst.bounds());
    if to.is_empty() {
        return to;
    }
    let stride = dst.width as usize;
    let from_x = (i64::from(to.x0) - i64::from(dx)) as usize;
    let width = to.width() as usize;
    let pixels = dst.pixels_mut();
    let mut copy_row = |y: i32| {
        let from = (i64::from(y) - i64::from(dy)) as usize * stride + from_x;
        pixels.copy_within(from..from + width, y as usize * stride + to.x0 as usize);
    };
    if dy > 0 {
        (to.y0..to.y1).rev().for_each(&mut copy_row);
    } else {
        (to.y0..to.y1).for_each(&mut copy_row);
    }
    to
}

#[cfg(test)]
#[path = "blit_tests.rs"]
mod tests;
