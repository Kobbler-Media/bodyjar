//! Telling by its colour which item the highlight is on.

use super::boxes::tile_rect;
use super::glow::RIM;
use super::page::{Given, Place, SPECKS};
use super::Steering;
use crate::awt2d::geom::Rect;

impl Steering {
    /// Views do not always tell which item is highlighted in which. The colour of the highlight does, if
    /// nothing changed but the item it left and the one it came to.
    pub(super) fn name_items(&mut self, before: &[i32], from: (Place, Option<Rect>), to: (Place, Option<Rect>)) {
        let Some((left, came)) = self.glow.moved(before, &self.eye) else { return };
        let is_it = |known: Option<Rect>, seen: Rect| known.is_none_or(|r| !r.intersect(seen).is_empty());
        if !is_it(from.1, left) || !is_it(to.1, came) || !self.only_moved(from.0, left, came) {
            return;
        }
        for ((place, known), rect) in [(from, left), (to, came)] {
            if known.is_none() {
                self.atlas.give_item(place, Given { rect, is_marker: false });
            }
        }
    }

    /// The same where a row turned, and more changed than two items: its colour marked the item before.
    pub(super) fn name_turned(&mut self, before: &[i32], from: Rect, to: Place) {
        let Some((left, came)) = self.glow.both(before, &self.eye) else { return };
        if !left.intersect(from).is_empty() {
            self.atlas.give_item(to, Given { rect: came, is_marker: false });
        }
    }

    /// Whether nothing changed but two items.
    fn only_moved(&self, here: Place, a: Rect, b: Rect) -> bool {
        let is_beside = |t: &u32| {
            let tile = tile_rect(*t, self.eye.cols());
            ![a, b].iter().any(|r| Rect::new(r.x0 - RIM, r.y0 - RIM, r.x1 + RIM, r.y1 + RIM).contains(tile))
        };
        self.atlas.page(here.page).is_some_and(|p| self.moved(here, p).filter(is_beside).count() <= SPECKS)
    }
}
