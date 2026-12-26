//! Clipped single-colour span output shared by the shape rasterisers.

use super::composite::{fill_span, Composite, Rule};
use super::geom::Rect;
use super::raster::Raster;

pub(super) struct Painter<'a> {
    pixels: &'a mut [i32],
    stride: usize,
    /// The caller's clip within the raster; empty when nothing can change.
    pub(super) clip: Rect,
    touched: Rect,
    color: i32,
    comp: Composite,
}

impl<'a> Painter<'a> {
    pub(super) fn new(dst: &'a mut Raster, clip: Rect, color: i32, comp: Composite) -> Self {
        let mut clip = clip.intersect(dst.bounds());
        if comp.rule == Rule::Dst {
            clip = Rect::default();
        }
        let (color, comp) = comp.fold(color);
        let stride = dst.width as usize;
        // An empty clip must not trigger the copy-on-write.
        let pixels = if clip.is_empty() {
            &mut [][..]
        } else {
            dst.pixels_mut()
        };
        Painter {
            pixels,
            stride,
            clip,
            touched: Rect::default(),
            color,
            comp,
        }
    }

    pub(super) fn span(&mut self, y: i64, x0: i64, x1: i64) {
        let Some((y, x0, x1)) = clip_span(self.clip, y, x0, x1) else {
            return;
        };
        let row = y as usize * self.stride;
        fill_span(
            &mut self.pixels[row + x0 as usize..row + x1 as usize],
            self.color,
            self.comp,
        );
        self.touched = self.touched.union(Rect::new(x0, y, x1, y + 1));
    }

    /// The clipped rows of `y..y + h`, relative to `y`.
    pub(super) fn rows(&self, y: i64, h: i64) -> std::ops::Range<i64> {
        (i64::from(self.clip.y0) - y).max(0)..(i64::from(self.clip.y1) - y).min(h)
    }

    pub(super) fn finish(self) -> Rect {
        self.touched
    }
}

pub(super) fn clip_span(clip: Rect, y: i64, x0: i64, x1: i64) -> Option<(i32, i32, i32)> {
    let x0 = x0.max(i64::from(clip.x0));
    let x1 = x1.min(i64::from(clip.x1));
    let visible = x0 < x1 && y >= i64::from(clip.y0) && y < i64::from(clip.y1);
    visible.then_some((y as i32, x0 as i32, x1 as i32))
}
