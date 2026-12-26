//! Which part of the plane is the highlighted item of a view.
//!
//! An item's tiles look one way while it is highlighted and another way in all other views.

use crate::awt2d::geom::Rect;

use super::boxes::{centre, group, split, tile_rect, Group, JOIN};
use super::eye::{has_edge, Cell, Eye, TILE};
use super::fill::is_filled;
use super::key::{Key, ARROWS};
use super::page::{Given, Page, Step, Tiles};

#[derive(Clone, Debug)]
pub struct Region {
    pub rect: Rect,
    pub tiles: Vec<u32>,
    /// Whether the highlight is something drawn next to the item rather than the item itself.
    pub is_marker: bool,
    // What the tiles show while another item is highlighted.
    normal: Vec<Cell>,
}

impl Region {
    /// `None` if the tiles rather show that something is missing in the view.
    fn new(page: &Page, view: usize, other: usize, group: &Group) -> Option<Region> {
        let normal: Vec<Cell> = group.tiles.iter().map(|t| page.cell(other, *t)).collect();
        let edges = |cells: &mut dyn Iterator<Item = Cell>| cells.filter(|c| has_edge(*c)).count();
        let lit = edges(&mut group.tiles.iter().map(|t| page.cell(view, *t)));
        let unlit = edges(&mut normal.iter().copied());
        let is_drawn = lit * 3 >= unlit * 2 || is_filled(group, page.cols(), |t| page.cell(view, t));
        is_drawn.then(|| Region {
            rect: group.rect,
            tiles: group.tiles.clone(),
            is_marker: unlit * 10 < lit,
            normal,
        })
    }

    /// The tiles with what they show while another item is highlighted.
    pub fn looks(&self) -> impl Iterator<Item = (u32, Cell)> + '_ {
        self.tiles.iter().copied().zip(self.normal.iter().copied())
    }

    /// Whether the item does not look as it does without the highlight. Where it pulses or a
    /// decoration passed, comparing with the view alone would not tell.
    pub fn is_lit(&self, eye: &Eye) -> bool {
        self.lit(eye) * 2 > self.tiles.len()
    }

    /// Whether the item looks as it does without the highlight.
    pub fn is_unlit(&self, eye: &Eye) -> bool {
        self.lit(eye) * 5 < self.tiles.len()
    }

    fn lit(&self, eye: &Eye) -> usize {
        self.tiles.iter().zip(&self.normal).filter(|(t, n)| eye.cell(**t) != **n).count()
    }
}

type Votes = Tiles<Vec<(Cell, u16)>>;

/// The highlighted item of each view, where the evidence allows only one answer.
pub fn find(page: &Page) -> Vec<Option<Region>> {
    let n = page.views().len();
    let mut groups: Vec<Vec<Group>> = vec![Vec::new(); n];
    for kind in 0..page.kinds().iter().max().map_or(0, |k| k + 1) {
        let views: Vec<usize> = (0..n).filter(|v| page.kinds()[*v] == kind).collect();
        let votes = votes(page, &views);
        let own = views.iter().map(|v| group(own_tiles(page, &votes, &views, *v), page.cols(), (JOIN, JOIN))).collect();
        for (v, g) in views.iter().zip(without_details(page, &votes, views.len(), own)) {
            groups[*v] = g;
        }
    }
    let mut found: Vec<Option<Region>> =
        (0..n).map(|v| single_out(page, &groups, v).and_then(|(g, o)| Region::new(page, v, o, g))).collect();
    for (found, view) in found.iter_mut().zip(page.views()) {
        if let (None, Some(Given { rect, is_marker })) = (&found, view.given) {
            *found = Some(Region { rect, tiles: Vec::new(), is_marker, normal: Vec::new() });
        }
    }
    for v in 0..n {
        for key in ARROWS {
            let Some(Step::To(to, None)) = page.views()[v].steps[key.index()] else { continue };
            if to.page != page.id || to.view == v || page.kinds()[v] != page.kinds()[to.view] {
                continue;
            }
            match (&found[v], &found[to.view]) {
                (None, None) => {
                    if let Some((a, b)) = tell_apart(page, v, to.view, key) {
                        found[v] = Some(a);
                        found[to.view] = Some(b);
                    }
                }
                (Some(a), None) => found[to.view] = the_other(page, v, a.rect, to.view),
                (None, Some(b)) => found[v] = the_other(page, to.view, b.rect, v),
                _ => {}
            }
        }
    }
    found
}

/// Drop what describes the highlighted item instead of being it: an item looks one of two ways,
/// a description different for every item.
fn without_details(page: &Page, votes: &Votes, views: usize, groups: Vec<Vec<Group>>) -> Vec<Vec<Group>> {
    let area = |r: Rect| i64::from(r.width()) * i64::from(r.height());
    let varied = votes.iter().filter(|(_, listed)| {
        let in_delta: usize = listed.iter().map(|(_, n)| usize::from(*n)).sum();
        listed.len() + usize::from(in_delta < views) > 2
    });
    let details = group(varied.map(|(t, _)| *t).collect(), page.cols(), (JOIN, TILE));
    let is_detail = |g: &Group| {
        details.iter().any(|d| {
            let both = area(d.rect.intersect(g.rect));
            both * 2 > area(g.rect)
        })
    };
    let keep = |of: Vec<Group>| of.into_iter().filter(|g| !is_detail(g)).collect();
    groups.into_iter().map(keep).collect()
}

fn votes(page: &Page, views: &[usize]) -> Votes {
    let mut votes = Votes::default();
    for v in views {
        for (t, c) in &page.views()[*v].delta {
            if page.is_restless(*v, *t) {
                continue;
            }
            let of = votes.entry(*t).or_default();
            match of.iter_mut().find(|(cell, _)| cell == c) {
                Some((_, n)) => *n += 1,
                None => of.push((*c, 1)),
            }
        }
    }
    votes
}

/// The tiles only this view shows this way, while its neighbours show what most views do.
fn own_tiles(page: &Page, votes: &Votes, views: &[usize], view: usize) -> Vec<u32> {
    let neighbours = page.neighbours(view);
    let Some((first, _)) = neighbours.first() else { return Vec::new() };
    if views.len() < 3 {
        return Vec::new();
    }
    let pulse = &page.views()[view].pulse;
    let mut tiles: Vec<u32> = page.diff(view, *first);
    tiles.extend(pulse);
    tiles.sort_unstable();
    tiles.dedup();
    tiles.retain(|t| {
        if page.is_noise(*t) {
            return false;
        }
        let pulsing = pulse.contains(t);
        let mine = page.cell(view, *t);
        let normal = page.cell(*first, *t);
        if neighbours.iter().any(|(n, _)| page.is_restless(*n, *t) || page.cell(*n, *t) != normal) {
            return false;
        }
        let none = Vec::new();
        let listed = votes.get(t).unwrap_or(&none);
        let resting = views.iter().filter(|v| !page.is_restless(**v, *t)).count();
        let in_delta: usize = listed.iter().map(|(_, n)| usize::from(*n)).sum();
        let count = |c: Cell| {
            let own = listed.iter().find(|(cell, _)| *cell == c).map_or(0, |(_, n)| usize::from(*n));
            own + if page.base_is(*t, c) { resting - in_delta } else { 0 }
        };
        let (own, others) = if pulsing { (0, resting) } else { (count(mine), resting - 1) };
        own <= 1 && (pulsing || mine != normal) && others >= 2 && count(normal) * 5 >= others * 3
    });
    tiles
}

/// The one group of a view's tiles that is the item, and a view in which it is not highlighted.
fn single_out<'a>(page: &Page, groups: &'a [Vec<Group>], view: usize) -> Option<(&'a Group, usize)> {
    let neighbours = page.neighbours(view);
    let chosen = match &groups[view][..] {
        [] => return None,
        [one] => one,
        several => {
            let mut chosen: Option<usize> = None;
            for (n, key) in &neighbours {
                let [theirs] = &groups[*n][..] else { continue };
                let Some(i) = nearest(several, theirs.rect, *key) else { continue };
                if chosen.is_some_and(|c| c != i) {
                    return None;
                }
                chosen = Some(i);
            }
            &several[chosen?]
        }
    };
    let supported = neighbours.iter().any(|(n, _)| {
        groups[*n].iter().any(|g| g.rect.intersect(chosen.rect).is_empty())
    });
    let swallows = groups.iter().enumerate().any(|(v, g)| {
        let [one] = &g[..] else { return false };
        let (x, y) = centre(one.rect);
        v != view && page.kinds()[v] == page.kinds()[view] && chosen.rect.contains(Rect::xywh(x, y, 1, 1))
    });
    (supported && !swallows).then_some((chosen, neighbours[0].0))
}

/// The group from which `key` most directly leads to `to`.
fn nearest(groups: &[Group], to: Rect, key: Key) -> Option<usize> {
    let (kx, ky) = key.direction();
    let (x, y) = centre(to);
    groups
        .iter()
        .enumerate()
        .filter_map(|(i, g)| {
            let (gx, gy) = centre(g.rect);
            let along = (x - gx) * kx + (y - gy) * ky;
            let across = ((x - gx) * ky).abs() + ((y - gy) * kx).abs();
            // The items of a menu are about as high as each other.
            let unlike = (g.rect.height() - to.height()).abs() * 4;
            (along > 0 && across <= along * 2 + 100).then_some((along + across + unlike, i))
        })
        .min()
        .map(|(_, i)| i)
}

/// Tells which of two views highlights which of two items, knowing only them.
/// The arrow from `a` to `b` points from one item to the other, unless the menu wraps around.
fn tell_apart(page: &Page, a: usize, b: usize, key: Key) -> Option<(Region, Region)> {
    let stuck = |v: usize, k: Key| matches!(page.views()[v].steps[k.index()], Some(Step::Stuck));
    if !stuck(b, key) && !stuck(a, key.reverse()) {
        return None;
    }
    let (kx, ky) = key.direction();
    let tiles: Vec<u32> = page
        .diff(a, b);
    let (low, high) = split(&tiles, page.cols(), key.is_vertical())?;
    let (behind, ahead) = if kx + ky > 0 { (low, high) } else { (high, low) };
    let one = |tiles: Vec<u32>| {
        let mut g = group(tiles, page.cols(), (JOIN, JOIN));
        (g.len() == 1).then(|| g.remove(0))
    };
    let (behind, ahead) = (one(behind)?, one(ahead)?);
    // Items are about as high as each other; a description and both items are not.
    let (a_height, b_height) = (behind.rect.height(), ahead.rect.height());
    if a_height.min(b_height) * 2 < a_height.max(b_height) {
        return None;
    }
    if !is_on_pulse(page, a, &behind) || !is_on_pulse(page, b, &ahead) {
        return None;
    }
    Some((Region::new(page, a, b, &behind)?, Region::new(page, b, a, &ahead)?))
}

/// Whether a group is where the highlight of a view pulses, if it does.
fn is_on_pulse(page: &Page, view: usize, group: &Group) -> bool {
    let mut pulse = page.views()[view].pulse.iter().peekable();
    pulse.peek().is_none() || pulse.any(|t| group.rect.contains(tile_rect(*t, page.cols())))
}

/// Where the highlight of a view probably is, going by a key that led to it, and that key. Menus
/// that wrap around make this wrong at times.
pub fn guess(page: &Page, view: usize) -> Option<(Rect, Option<Key>)> {
    page.views().iter().enumerate().find_map(|(from, v)| {
        let key = ARROWS.into_iter().find(|k| {
            matches!(v.steps[k.index()], Some(Step::To(to, None)) if to.page == page.id && to.view == view)
        })?;
        let (low, high) = split(&page.diff(from, view), page.cols(), key.is_vertical())?;
        let (kx, ky) = key.direction();
        let ahead = group(if kx + ky > 0 { high } else { low }, page.cols(), (JOIN, JOIN));
        let largest = ahead.into_iter().max_by_key(|g| g.tiles.len())?;
        (from != view).then_some((largest.rect, Some(key)))
    })
}

/// The item of view `b`, when that of view `a` next to it is known.
fn the_other(page: &Page, a: usize, known: Rect, b: usize) -> Option<Region> {
    let kind = page.kinds()[a];
    if page.kinds().iter().filter(|k| **k == kind).count() > 2 {
        return None;
    }
    let mut changed = group(page.diff(a, b), page.cols(), (0, 0));
    changed.retain(|g| g.rect.intersect(known).is_empty());
    let joined = group(changed.into_iter().flat_map(|g| g.tiles).collect(), page.cols(), (JOIN, JOIN));
    let [one] = &joined[..] else { return None };
    Region::new(page, b, a, one)
}
