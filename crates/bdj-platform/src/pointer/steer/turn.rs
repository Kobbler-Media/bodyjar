//! What is drawn at the end of a row to show that it goes on there, such as the head of an arrow.
//!
//! No arrow key lights it. The key towards it turns the row to its next items while it stays.

use crate::awt2d::geom::Rect;

use super::aim;
use super::atlas::Atlas;
use super::eye::TILE;
use super::key::{Key, ARROWS};
use super::page::{Place, Step};
use super::plan;

/// Whether two items are as high and level with each other, or as wide and below each other.
pub fn is_in_row(a: Rect, b: Rect) -> bool {
    let is_near = |a: i32, b: i32| (a - b).abs() <= 2 * TILE;
    is_near(a.y0, b.y0) && is_near(a.y1, b.y1) || is_near(a.x0, b.x0) && is_near(a.x1, b.x1)
}

/// The key from an item straight towards a point.
fn straight(r: Rect, at: (i32, i32)) -> Option<Key> {
    let is_level = |k: &Key| {
        if k.is_vertical() { r.x0 <= at.0 && at.0 < r.x1 } else { r.y0 <= at.1 && at.1 < r.y1 }
    };
    ARROWS.into_iter().find(|k| is_level(k) && aim::points_at(r, k.direction(), at))
}

/// The key from the item lit in a place straight towards a point.
fn towards(atlas: &Atlas, place: Place, at: (i32, i32)) -> Option<Key> {
    straight(item(atlas, place)?, at)
}

fn item(atlas: &Atlas, place: Place) -> Option<Rect> {
    atlas.page(place.page)?.regions()[place.view].as_ref().map(|r| r.rect)
}

/// The key from an item straight towards a point, if no other item of its row is nearer to it.
fn last(atlas: &Atlas, (place, r): (Place, Rect), at: (i32, i32)) -> Option<Key> {
    let page = atlas.page(place.page)?;
    let key = straight(r, at)?;
    let shown = (0..page.views().len()).filter(|v| page.kinds()[*v] == page.kinds()[place.view]);
    let mut row = shown.filter_map(|v| page.regions()[v].as_ref()).filter(|r| straight(r.rect, at) == Some(key));
    row.all(|other| aim::distance(at, other.rect) >= aim::distance(at, r)).then_some(key)
}

/// The next key on the way along a row to what was tapped beyond its end, until it is known what the
/// last item's arrow does. `lit` is what has the colour of the highlight now.
pub fn along(atlas: &Atlas, (origin, at): (Place, (i32, i32)), here: Place, lit: Option<Rect>) -> Option<Key> {
    if !plan::is_shown(atlas, origin, at) {
        return None;
    }
    let places = plan::places(atlas).filter(|p| plan::is_alike(atlas, origin, *p));
    let key_at = |p: Place| towards(atlas, p, at).or_else(|| straight(lit.filter(|_| p == here)?, at));
    let untried = places.filter_map(|p| Some((p, key_at(p)?))).filter(|(p, k)| plan::is_untried(atlas, *p, *k));
    let nearest = |p: Place| item(atlas, p).map(|r| aim::distance(at, r));
    let ways = untried.filter_map(|(p, key)| Some((nearest(p), if p == here { key } else { plan::towards_or_back(atlas, here, p)? })));
    ways.min_by_key(|(d, _)| *d).map(|(_, key)| key)
}

/// Whether an arrow from the item next to what was tapped in `origin` turned the row there. What has the
/// colour of the highlight before and after counts where the page does not tell the items.
pub fn is_turn(
    atlas: &Atlas,
    (origin, at): (Place, (i32, i32)),
    (from, was): (Place, Option<Rect>),
    key: Key,
    (to, is): (Place, Option<Rect>),
) -> bool {
    let (Some(was), Some(is)) = (item(atlas, from).or(was), item(atlas, to).or(is)) else { return false };
    // The highlight begins again at the other end.
    let is_away = aim::distance(at, is) >= aim::distance(at, was);
    is_away
        && is_in_row(was, is)
        && plan::is_alike(atlas, origin, from)
        && last(atlas, (from, was), at) == Some(key)
        && plan::stays(atlas, (origin, at), from, to)
}

/// The key that is known to turn the row, pressed in a place.
pub fn turns(atlas: &Atlas, tapped: (Place, (i32, i32)), place: Place) -> Option<Key> {
    let key = last(atlas, (place, item(atlas, place)?), tapped.1)?;
    match atlas.page(place.page)?.views()[place.view].steps[key.index()] {
        Some(Step::To(to, _)) if is_turn(atlas, tapped, (place, None), key, (to, None)) => Some(key),
        _ => None,
    }
}
