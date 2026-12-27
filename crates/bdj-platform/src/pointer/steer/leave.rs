//! Tapping something behind the page that is open, such as the bar it was opened from.
//!
//! Arrows may lead there too, but often through the whole page. The popup key closes it at once.

use crate::awt2d::geom::Rect;

use super::eye::{has_edge, TILE};
use super::page::Place;
use super::resume::Sent;
use super::{Cancelled, Key, Stage, Steering, OPENS};

/// How far around the tapped point the plane must look as it does without the page.
pub(super) const AROUND: i32 = 12;

impl Steering {
    /// If a point belongs to what the page at `here` was opened from, close the page. Returns the
    /// item that had opened it and where the highlight is now, or `None` if nothing was done.
    pub(super) fn leave(
        &mut self,
        stage: &mut dyn Stage,
        here: Place,
        at: (i32, i32),
    ) -> Result<Option<(Place, Option<Place>)>, Cancelled> {
        match self.atlas.root(here.page) {
            Some(opener) => self.leave_for(stage, here, opener, at),
            None => Ok(None),
        }
    }

    /// The same for a page known to have been opened from `opener`.
    pub(super) fn leave_for(
        &mut self,
        stage: &mut dyn Stage,
        here: Place,
        opener: Place,
        at: (i32, i32),
    ) -> Result<Option<(Place, Option<Place>)>, Cancelled> {
        let is_there = self.atlas.page(opener.page).is_some_and(|p| p.is_behind(opener.view, &self.eye));
        if !is_there || self.atlas.stays_open(here.page) || !self.is_behind(here, opener, at) {
            return Ok(None);
        }
        // Some discs close all of the menu, and open it at its start when asked again.
        for is_first in [true, false] {
            let Some(there) = self.close(stage, here, opener.page, is_first)? else { break };
            match there {
                Some(place) => return Ok(Some((opener, Some(place)))),
                None if self.eye.is_drawn(self.eye.bounds()) => {
                    // The highlight may be where it was never seen on the page behind.
                    let place = self.settle(stage)?;
                    return Ok(Some((opener, Some(place).filter(|p| p.page == opener.page))));
                }
                None => {}
            }
        }
        if self.atlas.shows(here, &self.eye) {
            self.atlas.keep_open(here.page);
            return Ok(None);
        }
        Ok(Some((opener, None)))
    }

    /// Whether an arrow that led from one place to another opened a page rather than closing one.
    pub(super) fn is_in_front(&self, to: Place, from: Place) -> bool {
        let (Some(front), Some(behind)) = (self.atlas.page(to.page), self.atlas.page(from.page)) else { return false };
        let (new, gone) = front.views()[to.view].edges.came_and_went(&behind.views()[from.view].edges);
        // Where as much went as came, the page turned to the next of its kind.
        to.page != from.page && new > 2 * gone
    }

    /// Whether the item at a point is one of the page behind.
    fn is_behind(&self, here: Place, opener: Place, (x, y): (i32, i32)) -> bool {
        let point = Rect::xywh(x, y, 1, 1);
        let is_on = |page: u64| {
            let regions = self.atlas.page(page).map(|p| p.regions()).unwrap_or_default();
            regions.iter().flatten().any(|r| r.rect.contains(point))
        };
        let Some(behind) = self.atlas.page(opener.page).filter(|_| !is_on(here.page)) else { return false };
        let opened = behind.regions()[opener.view].as_ref();
        if opened.is_some_and(|r| r.rect.contains(point)) {
            return true;
        }
        let mut is_drawn = false;
        for ty in (y - AROUND)..=(y + AROUND) {
            for tx in (x - AROUND)..=(x + AROUND) {
                if ty % TILE != 0 || tx % TILE != 0 {
                    continue;
                }
                let Some(tile) = self.eye.tile_at(tx, ty) else { continue };
                // The item a page was opened with often gets a colour of its own.
                if has_edge(self.eye.cell(tile)) != has_edge(behind.cell(opener.view, tile)) {
                    return false;
                }
                is_drawn |= self.eye.edge_at(tx, ty);
            }
        }
        is_drawn
    }

    /// Whether the page behind stays, now that the one in front of it is closed. Some discs close all
    /// of the menu one after the other. If so, wait until it is gone.
    fn is_steady(&mut self, stage: &mut dyn Stage, closed: u64) -> Result<bool, Cancelled> {
        let until = match self.atlas.stays_behind(closed) {
            Some(true) => return Ok(true),
            // It takes longer now and then.
            Some(false) => stage.now() + 3 * OPENS,
            None if self.atlas.closes_all() => stage.now() + 2 * OPENS,
            None => stage.now() + OPENS,
        };
        while stage.now() < until {
            stage.wait(until)?;
            stage.show(&mut self.eye);
            if !self.eye.is_drawn(self.eye.bounds()) {
                self.atlas.keep_behind(closed, false);
                return Ok(false);
            }
        }
        if self.atlas.stays_behind(closed).is_none() {
            self.atlas.keep_behind(closed, true);
        }
        Ok(true)
    }

    /// Press the popup key and wait for the page behind. `None` if nothing happened,
    /// `Some(None)` if something else came of it.
    fn close(&mut self, stage: &mut dyn Stage, here: Place, behind: u64, is_open: bool) -> Result<Option<Option<Place>>, Cancelled> {
        stage.show(&mut self.eye);
        self.eye.begin();
        self.last = None;
        stage.press(Key::Popup, &mut self.eye, &mut |_| true)?;
        self.sent = Some(Sent { key: Key::Popup, from: here, at: stage.now(), before: Vec::new() });
        let until = stage.now() + OPENS;
        loop {
            stage.show(&mut self.eye);
            if !self.eye.changed().is_empty() {
                if let Some(place) = self.atlas.find(&self.eye).filter(|p| p.page == behind) {
                    let is_there = !is_open || self.is_steady(stage, here.page)?;
                    self.sent = None;
                    return Ok(Some(is_there.then_some(place)));
                }
            }
            if stage.now() >= until {
                self.sent = None;
                return Ok((!self.eye.changed().is_empty()).then_some(None));
            }
            stage.wait(until)?;
        }
    }
}
