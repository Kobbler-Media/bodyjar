//! Drawing a component apart from the screen so that its matte can fade it.

use std::sync::Arc;

use crate::awt::graphics;
use crate::awt2d::blit::{draw_image, ImageDraw};
use crate::awt2d::composite::Composite;
use crate::awt2d::geom::Rect;
use crate::awt2d::mask::Mask;
use crate::awt2d::raster::Raster;
use crate::session::Session;

use super::gstate::GState;
use super::pixels::{Content, Pixels};

/// Pixels waiting to be faded into what lies below.
pub struct Layer {
    below: GState,
    pixels: Arc<Pixels>,
    mask: Mask,
    /// Where the pixels go in the target below.
    area: Rect,
}

impl Layer {
    /// A layer over the drawable part of a component's state.
    pub fn open(below: GState, mask: Mask) -> Arc<Layer> {
        let area = below.device_clip();
        let pixels = Pixels::ready(Raster::new(area.width(), area.height()));
        Arc::new(Layer { below, pixels, mask, area })
    }

    /// The state for drawing into the layer. When `children_apart`, painting a container's
    /// children goes back to the target below.
    pub fn state(self: &Arc<Self>, children_apart: bool) -> GState {
        let mut g = self.below.clone();
        g.target = Arc::clone(&self.pixels);
        g.screen = false;
        g.origin = self.origin();
        g.bounds = Rect::xywh(0, 0, self.area.width(), self.area.height());
        g.clip = Some(g.bounds);
        g.shape = None;
        g.limit = None;
        g.layer = children_apart.then(|| Arc::clone(self));
        g
    }

    /// A state of this layer turned into one of the target below.
    pub fn lower(&self, mut g: GState) -> GState {
        let (dx, dy) = (self.area.x0, self.area.y0);
        g.target = Arc::clone(&self.below.target);
        g.screen = self.below.screen;
        g.origin = (g.origin.0.saturating_add(dx), g.origin.1.saturating_add(dy));
        g.bounds = g.bounds.translate(dx, dy);
        g.clip = g.clip.map(|c| c.translate(dx, dy));
        g.limit = self.below.device_shape().cloned();
        g.shape = g.shape.map(|s| {
            let s = Arc::unwrap_or_clone(s).translate(dx, dy);
            Arc::new(g.limit.as_ref().map(|l| s.intersect(l)).unwrap_or(s))
        });
        g.layer = None;
        g
    }

    /// Fade what was drawn so far into the target below and start afresh.
    pub fn flush(&self, s: &Session) {
        let mut drawn = match &mut *self.pixels.lock() {
            Content::Ready(r) => {
                let empty = Raster::new(r.width, r.height);
                std::mem::replace(r, empty)
            }
            _ => return,
        };
        self.mask.apply(&mut drawn, self.origin());
        let op = ImageDraw {
            dst: self.area,
            src: drawn.bounds(),
            flip_x: false,
            flip_y: false,
            background: None,
            composite: Composite::default(),
            smooth: false,
        };
        graphics::apply(s, &self.below, |r, _, clip| draw_image(r, clip, &drawn, &op));
    }

    fn origin(&self) -> (i32, i32) {
        let (x, y) = self.below.origin;
        (x.saturating_sub(self.area.x0), y.saturating_sub(self.area.y0))
    }
}
