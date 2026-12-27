//! The key a tap pressed last. Another tap may cut that one short before the menu has answered, and
//! what it shows until then is out of date.

use crate::awt2d::geom::Rect;

use super::eye::{has_edge, TILE};
use super::leave::AROUND;
use super::page::Place;
use super::{Cancelled, Key, Stage, Steering, OPENS};

pub(super) struct Sent {
    pub key: Key,
    pub from: Place,
    pub at: u64,
    /// The plane at that moment.
    pub before: Vec<i32>,
}

impl Steering {
    /// See what came of that key before a tap is acted on. It is cancelled if what was tapped is
    /// not there any more, or is the very item that was just selected.
    pub(super) fn catch_up(&mut self, stage: &mut dyn Stage, tapped: (i32, i32)) -> Result<(), Cancelled> {
        let Some(sent) = &mut self.sent else { return Ok(()) };
        let (key, from) = (sent.key, sent.from);
        let is_answered = !self.eye.changed().is_empty();
        if key.direction() != (0, 0) {
            // The clock of the tap before may have run slower than this one's.
            if !is_answered {
                sent.at = stage.now();
            }
            return self.watch(stage).map(drop);
        }
        let until = sent.at + OPENS;
        if self.has_answered(from) || stage.now() >= until {
            self.sent = None;
            return Ok(());
        }
        let item = self.atlas.page(from.page).and_then(|p| p.regions()[from.view].as_ref());
        if key == Key::Enter && item.is_some_and(|r| r.rect.contains(Rect::xywh(tapped.0, tapped.1, 1, 1))) {
            return Err(Cancelled);
        }
        let seen = self.edges_around(tapped);
        while !self.has_answered(from) && stage.now() < until {
            stage.wait(until)?;
            stage.show(&mut self.eye);
        }
        self.sent = None;
        if key == Key::Enter && self.has_answered(from) {
            self.settle(stage)?;
            if seen != self.edges_around(tapped) {
                return Err(Cancelled);
            }
        }
        Ok(())
    }

    /// Which tiles around a point have something drawn on them, whatever its colour.
    fn edges_around(&self, (x, y): (i32, i32)) -> Vec<bool> {
        let tiles = |at: i32| (at - AROUND..=at + AROUND).step_by(TILE as usize);
        let around = tiles(y).flat_map(|ty| tiles(x).map(move |tx| (tx, ty)));
        around.map(|(tx, ty)| self.eye.tile_at(tx, ty).is_some_and(|t| has_edge(self.eye.cell(t)))).collect()
    }

    /// Whether more happened than that the item itself looks different.
    fn has_answered(&self, from: Place) -> bool {
        match self.atlas.page(from.page) {
            Some(page) => self.moved(from, page).next().is_some() && !self.only_left(from),
            None => !self.eye.changed().is_empty(),
        }
    }
}
