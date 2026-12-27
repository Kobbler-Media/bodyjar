//! A page with a single item, such as one that holds nothing but the way back.

use super::page::{Given, Step};
use super::{Cancelled, Key, Place, Stage, Steering};
use crate::awt2d::geom::Rect;

/// Slack around the item.
const EDGE: i32 = 8;

impl Steering {
    /// If the tapped point is on the only thing that has the colour of the highlight, see that an
    /// arrow moves nothing, and take it for the item then. Returns where the highlight is
    /// after that, or `None` if there was nothing to find out.
    pub(super) fn single_out(&mut self, stage: &mut dyn Stage, here: Place, (x, y): (i32, i32)) -> Result<Option<Place>, Cancelled> {
        let Some(page) = self.atlas.page(here.page).filter(|p| p.is_lone()) else { return Ok(None) };
        if page.views()[here.view].given.is_some() {
            return Ok(None);
        }
        let Some(r) = self.glow.only(&self.eye) else { return Ok(None) };
        if !Rect::new(r.x0 - EDGE, r.y0 - EDGE, r.x1 + EDGE, r.y1 + EDGE).contains(Rect::xywh(x, y, 1, 1)) {
            return Ok(None);
        }
        // Up and down more often leave a page, and it may be impossible to come back.
        match page.views()[here.view].steps[Key::Right.index()] {
            None => {
                let to = self.step(stage, here, Key::Right)?;
                if to != here {
                    return Ok(Some(to));
                }
            }
            Some(Step::Stuck) => {}
            Some(_) => return Ok(None),
        }
        self.atlas.give_item(here, Given { rect: r, is_marker: false });
        Ok(Some(here))
    }
}
