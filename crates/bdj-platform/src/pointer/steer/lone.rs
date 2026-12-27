//! A page with a single item, such as one that holds nothing but the way back.

use super::page::Given;
use super::{Cancelled, Key, Place, Stage, Steering};
use crate::awt2d::geom::Rect;

/// Slack around the item.
const EDGE: i32 = 8;

impl Steering {
    /// If the tapped point is on the only thing that has the colour of the highlight, see that the
    /// arrows beside it move nothing, and take it for the item then. Returns where the highlight is
    /// after that, or `None` if there was nothing to find out.
    pub(super) fn single_out(&mut self, stage: &mut dyn Stage, here: Place, (x, y): (i32, i32)) -> Result<Option<Place>, Cancelled> {
        let Some(page) = self.atlas.page(here.page).filter(|p| p.views().len() == 1) else { return Ok(None) };
        if page.views()[here.view].given.is_some() {
            return Ok(None);
        }
        let Some(r) = self.glow.only(&self.eye) else { return Ok(None) };
        if !Rect::new(r.x0 - EDGE, r.y0 - EDGE, r.x1 + EDGE, r.y1 + EDGE).contains(Rect::xywh(x, y, 1, 1)) {
            return Ok(None);
        }
        // Up and down more often leave a page, and it may be impossible to come back.
        for key in [Key::Right, Key::Left] {
            match self.atlas.page(here.page).map(|p| p.views()[here.view].steps[key.index()]) {
                Some(None) => {
                    let to = self.step(stage, here, key)?;
                    if to != here {
                        return Ok(Some(to));
                    }
                }
                Some(Some(super::page::Step::Stuck)) => {}
                _ => return Ok(None),
            }
        }
        self.atlas.give_item(here, Given { rect: r, is_marker: false });
        Ok(Some(here))
    }
}
