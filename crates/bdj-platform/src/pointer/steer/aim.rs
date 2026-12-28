//! Which view highlights the item at a point.

use crate::awt2d::geom::Rect;

use super::boxes::{centre, gap};
use super::eye::{Eye, TILE};
use super::key::ARROWS;
use super::page::{Page, Step};
use super::region::Region;

/// How far beside an item a tap still counts, in pixels.
pub const REACH: i32 = 40;
/// So close to an item that none can be in between, seen or not.
pub const CLOSE: i32 = 12;
/// Slack around an item's exact box.
pub const EDGE: i32 = 4;

/// How a view's item relates to a point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hit {
    /// The point is on it; the number is the distance from its centre in thousandths of its size.
    On(i32),
    /// The point is this far beside it, with nothing else in between.
    Beside(i32),
}

pub fn distance((x, y): (i32, i32), r: Rect) -> i32 {
    let (dx, dy) = gap(Rect::xywh(x, y, 1, 1), r);
    f64::from(dx).hypot(f64::from(dy)) as i32
}

/// Whether, and how well, a region answers to a point. `side` is where markers have their items.
pub fn hit(eye: &Eye, region: &Region, side: Option<Side>, at: (i32, i32)) -> Option<Hit> {
    let r = region.rect;
    let (x, y) = at;
    if grown(r, EDGE).contains(Rect::xywh(x, y, 1, 1)) {
        let (cx, cy) = centre(r);
        let off = ((x - cx).abs() * 2000 / r.width().max(1)).max((y - cy).abs() * 2000 / r.height().max(1));
        return Some(Hit::On(off));
    }
    let d = distance(at, r);
    let near = match side.filter(|_| region.is_marker) {
        Some(side) => side.belongs(eye, r, at),
        // The item cannot be seen, nor what is between it and the point.
        None if region.is_marker => d <= CLOSE,
        None => d <= REACH && is_clear(eye, at, r),
    };
    near.then_some(Hit::Beside(d))
}

/// Where the text or picture is that a marker stands next to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Side(i32, i32);

/// The furthest a marker may be from its item.
const MARKER_GAP: i32 = 64;

impl Side {
    /// The side on which the markers of a page have something drawn closest to them.
    pub fn of(eye: &Eye, page: &Page) -> Option<Side> {
        let markers: Vec<Rect> =
            page.regions().iter().flatten().filter(|r| r.is_marker).map(|r| r.rect).collect();
        let total = |s: &Side| -> i32 { markers.iter().map(|m| s.gap(eye, *m)).sum() };
        // Where the items are part of the film, next to a highlight there is another one at best.
        let is_usual = |s: &Side| markers.iter().filter(|m| s.gap(eye, **m) < MARKER_GAP).count() * 2 > markers.len();
        [Side(1, 0), Side(-1, 0), Side(0, -1), Side(0, 1)].into_iter().min_by_key(total).filter(is_usual)
    }

    /// The lines of the plane next to a marker on this side, from near to far.
    fn lines(self, marker: Rect) -> impl Iterator<Item = Rect> {
        let m = marker;
        let slack = |a: i32, b: i32| if b - a < 32 { 8 } else { 0 };
        let (sx, sy) = (slack(m.x0, m.x1), slack(m.y0, m.y1));
        (0..).map(move |i| match self {
            Side(1, _) => Rect::xywh(m.x1 + EDGE + i * TILE, m.y0 - sy, TILE, m.height() + 2 * sy),
            Side(-1, _) => Rect::xywh(m.x0 - EDGE - (i + 1) * TILE, m.y0 - sy, TILE, m.height() + 2 * sy),
            Side(_, 1) => Rect::xywh(m.x0 - sx, m.y1 + EDGE + i * TILE, m.width() + 2 * sx, TILE),
            _ => Rect::xywh(m.x0 - sx, m.y0 - EDGE - (i + 1) * TILE, m.width() + 2 * sx, TILE),
        })
    }

    fn gap(self, eye: &Eye, marker: Rect) -> i32 {
        let empty = self.lines(marker).take_while(|l| !has_edges(eye, *l) && eye.bounds().contains(*l));
        (empty.take((MARKER_GAP / TILE) as usize).count() as i32) * TILE
    }

    /// Whether a point is on a marker's item: on what is drawn from there on without a wide break.
    fn belongs(self, eye: &Eye, marker: Rect, (x, y): (i32, i32)) -> bool {
        let own = self.gap(eye, marker);
        if own >= MARKER_GAP {
            return false;
        }
        let mut empty = 0;
        for (i, line) in self.lines(marker).enumerate() {
            let at = i as i32 * TILE;
            if at >= own {
                empty = if has_edges(eye, line) { 0 } else { empty + TILE };
            }
            if empty > 20 || !eye.bounds().contains(line) {
                return false;
            }
            if line.contains(Rect::xywh(x, y, 1, 1)) {
                return true;
            }
        }
        false
    }
}

fn has_edges(eye: &Eye, area: Rect) -> bool {
    (area.y0..area.y1)
        .step_by(TILE as usize)
        .any(|y| (area.x0..area.x1).step_by(TILE as usize).any(|x| eye.edge_at(x, y)))
}

/// Whether it is known which item every arrow from a view towards a point leads to, so that a nearer
/// one would be known.
pub fn is_surrounded(page: &Page, view: usize, rect: Rect, at: (i32, i32)) -> bool {
    ARROWS.iter().all(|k| {
        let is_known = match page.views()[view].steps[k.index()] {
            Some(Step::To(to, _)) => page.lively || to.page != page.id || page.regions()[to.view].is_some(),
            step => step.is_some(),
        };
        is_known || !points_at(rect, k.direction(), at)
    })
}

/// Whether a point is further from anything drawn than any part of an item of this page is.
pub fn is_bare(eye: &Eye, page: &Page, (x, y): (i32, i32)) -> bool {
    let is_far = |x: i32, y: i32| !has_edges(eye, Rect::new(x - REACH, y - REACH, x + REACH, y + REACH));
    let items: Vec<Rect> = page.regions().iter().flatten().filter(|r| !r.tiles.is_empty()).map(|r| r.rect).collect();
    let is_full = |r: &Rect| (r.x0..r.x1).step_by(REACH as usize).all(|x| !is_far(x, centre(*r).1));
    items.len() > 1 && is_far(x, y) && items.iter().all(is_full)
}

/// Whether all arrows are known that may lead from the items around a point to something there that
/// cannot be seen.
pub fn is_encircled(page: &Page, at: (i32, i32)) -> bool {
    let items = || page.regions().iter().enumerate().filter_map(|(v, r)| Some((v, r.as_ref()?.rect)));
    let Some(nearest) = items().map(|(_, r)| distance(at, r)).min() else { return false };
    let around = items().filter(|(_, r)| distance(at, *r) <= nearest + CLOSE);
    let is_known = |v: usize, r: Rect| {
        ARROWS.iter().filter(|k| points_at(r, k.direction(), at)).all(|k| match page.views()[v].steps[k.index()] {
            Some(Step::To(to, _)) => to.page == page.id && page.regions()[to.view].is_some(),
            step => step.is_some(),
        })
    };
    around.into_iter().all(|(v, r)| is_known(v, r))
}

pub fn points_at(rect: Rect, (kx, ky): (i32, i32), (x, y): (i32, i32)) -> bool {
    (kx > 0 && x >= rect.x1)
        || (kx < 0 && x < rect.x0)
        || (ky > 0 && y >= rect.y1)
        || (ky < 0 && y < rect.y0)
}

fn grown(r: Rect, by: i32) -> Rect {
    Rect::new(r.x0 - by, r.y0 - by, r.x1 + by, r.y1 + by)
}

/// Whether nothing else is drawn nearer to a point than a box is.
fn is_clear(eye: &Eye, at: (i32, i32), r: Rect) -> bool {
    let d = distance(at, r);
    let (x, y) = (at.0 / TILE * TILE, at.1 / TILE * TILE);
    let steps = || (-d / TILE - 1..=d / TILE + 1).map(|i| i * TILE);
    steps().all(|dy| {
        steps().all(|dx| {
            let tile = Rect::xywh(x + dx, y + dy, TILE, TILE);
            distance(at, tile) >= d || grown(r, EDGE + TILE).contains(tile) || !eye.edge_at(tile.x0, tile.y0)
        })
    })
}
