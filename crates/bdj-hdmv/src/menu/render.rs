//! Painting the current menu state, touching only what changed.

use std::sync::Arc;

use super::state::{animation_step, Look};
use super::{Active, Menu};
use crate::canvas::{add_merged, Canvas, Rect};
use crate::ig::{IgObject, Lut};

/// One bitmap placed on the plane.
#[derive(Clone, Debug)]
pub(super) struct Layer {
    object: Arc<IgObject>,
    lut: Arc<Lut>,
    x: u32,
    y: u32,
    /// The part of the object that shows.
    crop: Rect,
}

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.object, &other.object)
            && (self.x, self.y, self.crop) == (other.x, other.y, other.crop)
            && (Arc::ptr_eq(&self.lut, &other.lut) || self.lut == other.lut)
    }
}

impl Layer {
    fn area(&self) -> Rect {
        Rect::new(self.x, self.y, self.crop.w, self.crop.h)
    }

    /// Objects replace the pixels below them, transparent ones included.
    fn paint(&self, canvas: &mut Canvas, clip: &Rect) {
        let clip = self.area().intersect(clip);
        if clip.is_empty() {
            return;
        }
        self.object.runs(|run| {
            let part = Rect::new(run.x, run.y, run.len, 1).intersect(&self.crop);
            if !part.is_empty() {
                let x = self.x + part.x - self.crop.x;
                let y = self.y + part.y - self.crop.y;
                canvas.fill_run(&clip, x, y, part.w, self.lut[run.color as usize]);
            }
        });
    }
}

impl Menu {
    /// Brings the canvas up to date.
    pub fn render(&mut self) {
        let now = self.now;
        let visible = self.is_visible();
        let layers = match &mut self.active {
            Some(active) if visible => {
                active.refresh_looks(now);
                active.layers(now)
            }
            _ => Vec::new(),
        };

        let mut changed = Vec::new();
        for i in 0..layers.len().max(self.drawn.len()) {
            let (new, old) = (layers.get(i), self.drawn.get(i));
            if new != old {
                for layer in [new, old].into_iter().flatten().flatten() {
                    add_merged(&mut changed, layer.area());
                }
            }
        }
        for rect in changed {
            self.canvas.clear(rect);
            for layer in layers.iter().flatten() {
                layer.paint(&mut self.canvas, &rect);
            }
            self.canvas.mark_dirty(rect);
        }
        self.drawn = layers;
    }
}

impl Active {
    /// What to show, one slot per overlap group so that slots stay comparable
    /// between frames.
    fn layers(&self, now: i64) -> Vec<Option<Layer>> {
        if let Some(effect) = self.effects.front() {
            let lut = self.luts.get(&effect.palette);
            return effect
                .objects
                .iter()
                .map(|o| self.layer(o.object, lut?, o.x, o.y, o.crop))
                .collect();
        }
        let page = self.page();
        let lut = self.luts.get(&page.palette);
        page.bogs
            .iter()
            .zip(&self.bogs)
            .map(|(bog, state)| {
                let button = bog.button(state.enabled)?;
                let frames = match state.shown?.1 {
                    Look::Normal => &button.normal,
                    Look::Selected => &button.selected,
                    Look::Activated => &button.activated,
                };
                let step = animation_step(now - state.since, self.set.composition.frame_rate, page);
                self.layer(frames.at(step)?, lut?, button.x, button.y, None)
            })
            .collect()
    }

    fn layer(
        &self,
        object: u16,
        lut: &Arc<Lut>,
        x: u16,
        y: u16,
        crop: Option<Rect>,
    ) -> Option<Layer> {
        let object = self.set.objects.get(&object)?.clone();
        let whole = Rect::new(0, 0, object.width.into(), object.height.into());
        let crop = crop.map_or(whole, |c| c.intersect(&whole));
        Some(Layer { object, lut: lut.clone(), x: x.into(), y: y.into(), crop })
    }
}
