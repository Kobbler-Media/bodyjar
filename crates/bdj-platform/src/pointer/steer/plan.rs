//! Deciding on the next key.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::awt2d::geom::Rect;

use super::aim::{self, Hit, Side};
use super::atlas::Atlas;
use super::boxes::centre;
use super::eye::{has_edge, Cell, Eye, TILE};
use super::key::{Key, ARROWS};
use super::kinds::SMALL;
use super::page::{Page, Place, Step, PART};
use super::region;
use super::scroll::{Shift, Tap};
use super::turn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    Select(Rect),
    /// Press an arrow; the flag tells whether it is not known what it does.
    Press(Key, bool),
    /// Press the arrow that turns a row to its next items.
    Turn(Key),
    GiveUp,
}

/// Costs in pixels of remaining distance.
const PER_KEY: i32 = 60;
const SIDEWAYS: i32 = 400;
const AWAY: i32 = 800;
const ACROSS: i32 = 900;
const ASIDE: i32 = 10;
const ELSEWHERE: i32 = 600;
/// How many tiles around a point tell whether what is there stays.
const NEAR: i32 = 5;

struct Way {
    place: Place,
    first: Option<Key>,
    depth: i32,
}

fn steps(atlas: &Atlas, from: Place) -> impl Iterator<Item = (Key, Place, Option<Shift>)> + '_ {
    let view = atlas.page(from.page).map(|p| &p.views()[from.view]);
    ARROWS.into_iter().filter_map(move |key| match view?.steps[key.index()] {
        Some(Step::To(to, shift)) if atlas.page(to.page).is_some() => Some((key, to, shift)),
        _ => None,
    })
}

/// The places from which a key leads to a place.
fn steps_into(atlas: &Atlas, to: Place, key: Key) -> impl Iterator<Item = Place> + '_ {
    atlas.pages().flat_map(move |page| {
        let leads = move |v: &usize| {
            matches!(page.views()[*v].steps[key.index()], Some(Step::To(t, _)) if t == to)
        };
        (0..page.views().len()).filter(leads).map(|view| Place { page: page.id, view })
    })
}

/// The arrow known to lead directly from one place to another.
pub fn leads(atlas: &Atlas, from: Place, to: Place) -> Option<Key> {
    steps(atlas, from).find(|(_, place, _)| *place == to).map(|(key, ..)| key)
}

/// Every place known to be reachable, nearest first.
fn ways(atlas: &Atlas, here: Place) -> Vec<Way> {
    let mut seen = HashSet::from([here]);
    let mut out = vec![Way { place: here, first: None, depth: 0 }];
    let mut next = 0;
    while next < out.len() {
        let Way { place, first, depth } = out[next];
        for (key, to, _) in steps(atlas, place) {
            if seen.insert(to) {
                out.push(Way { place: to, first: first.or(Some(key)), depth: depth + 1 });
            }
        }
        next += 1;
    }
    out
}

/// Whether what was tapped in `origin` is still there.
pub fn is_there(atlas: &Atlas, origin: Place, at: (i32, i32), here: Place) -> bool {
    trace(atlas, origin, at).contains_key(&here)
}

/// Whether something is drawn around a point.
pub fn is_drawn(page: &Page, view: usize, at: (i32, i32)) -> bool {
    around(page, at, NEAR).any(|t| has_edge(page.cell(view, t)))
}

/// The same for what was tapped, unless it may be a decoration that crosses the menu.
pub fn is_shown(atlas: &Atlas, origin: Place, at: (i32, i32)) -> bool {
    atlas.page(origin.page).is_some_and(|p| {
        !p.crossed && around(p, at, aim::REACH / TILE).any(|t| has_edge(p.cell(origin.view, t)))
    })
}

/// Whether what was tapped in `origin` is drawn and stays where it is while the rest of a page turns.
pub fn stays_in_turn(atlas: &Atlas, (origin, at): (Place, (i32, i32)), from: Place, to: Place) -> bool {
    let (Some(a), Some(b)) = (atlas.page(from.page), atlas.page(to.page)) else { return false };
    let is_row = match (&a.regions()[from.view], &b.regions()[to.view]) {
        (Some(a), Some(b)) => turn::is_in_row(a.rect, b.rect),
        _ => !is_panel_between(a, from.view, b, to.view),
    };
    is_row && stays(atlas, (origin, at), from, to)
}

/// The same where the highlight is known to have stayed in its row.
pub fn stays(atlas: &Atlas, (origin, at): (Place, (i32, i32)), from: Place, to: Place) -> bool {
    let is_there = || trace(atlas, origin, at).get(&to).is_some_and(|t| t.at == at && !t.hidden);
    is_shown(atlas, origin, at) && !is_alike(atlas, from, to) && is_there()
}

/// Where the content tapped in `origin` is in each place reached from there.
fn trace(atlas: &Atlas, origin: Place, at: (i32, i32)) -> HashMap<Place, Tap> {
    let alike = (0..atlas.page(origin.page).map_or(0, |p| p.views().len())).map(|view| Place { view, ..origin });
    let mut queue: VecDeque<Place> = alike.filter(|p| is_same(atlas, origin, *p)).collect();
    let mut out: HashMap<Place, Tap> = queue.iter().map(|p| (*p, Tap { at, hidden: false })).collect();
    follow(atlas, &mut out, &mut queue);
    // The way there may have led through another page, or be unknown.
    if atlas.page(origin.page).is_some_and(|p| is_drawn(p, origin.view, at)) {
        for place in places(atlas).filter(|p| is_kept(atlas, origin, *p, at)) {
            out.entry(place).or_insert_with(|| {
                queue.push_back(place);
                Tap { at, hidden: false }
            });
        }
        follow(atlas, &mut out, &mut queue);
    }
    out
}

fn follow(atlas: &Atlas, out: &mut HashMap<Place, Tap>, queue: &mut VecDeque<Place>) {
    while let Some(from) = queue.pop_front() {
        let tap = out[&from];
        for (_, to, shift) in steps(atlas, from) {
            let there = match shift {
                Some(s) => s.follow(tap),
                None if !tap.hidden && is_kept(atlas, from, to, tap.at) => tap,
                None if is_same(atlas, from, to) => tap,
                None => continue,
            };
            out.entry(to).or_insert_with(|| {
                queue.push_back(to);
                there
            });
        }
    }
}

/// Every place that was seen.
pub fn places(atlas: &Atlas) -> impl Iterator<Item = Place> + '_ {
    atlas.pages().flat_map(|p| (0..p.views().len()).map(|view| Place { page: p.id, view }))
}

pub fn is_untried(atlas: &Atlas, place: Place, key: Key) -> bool {
    atlas.page(place.page).is_some_and(|p| p.views()[place.view].steps[key.index()].is_none())
}

/// The same as [`is_same`], also where one look was taken for two pages or the page is still new.
pub fn is_alike(atlas: &Atlas, a: Place, b: Place) -> bool {
    let (Some(p), Some(q)) = (atlas.page(a.page), atlas.page(b.page)) else { return false };
    if a.page == b.page && p.views().len() > 2 {
        return is_same(atlas, a, b);
    }
    let (new, gone) = q.views()[b.view].edges.came_and_went(&p.views()[a.view].edges);
    let redrawn = if a.page == b.page { new.min(gone) } else { new.max(gone) };
    redrawn as usize <= p.size() / SMALL
}

/// Whether two places show the same apart from the highlight.
pub fn is_same(atlas: &Atlas, a: Place, b: Place) -> bool {
    a.page == b.page && atlas.page(a.page).is_some_and(|p| p.kinds()[a.view] == p.kinds()[b.view])
}

/// Whether what is around a point stays the same between two places, if only in its outlines: the
/// item a page was opened with often has a colour of its own.
fn is_kept(atlas: &Atlas, from: Place, to: Place, at: (i32, i32)) -> bool {
    if is_same(atlas, from, to) {
        return true;
    }
    let (Some(a), Some(b)) = (atlas.page(from.page), atlas.page(to.page)) else { return false };
    let looks: Vec<(Cell, Cell)> = around(a, at, NEAR).map(|t| (a.cell(from.view, t), b.cell(to.view, t))).collect();
    looks.iter().all(|(a, b)| a == b)
        || looks.iter().any(|(a, _)| has_edge(*a)) && looks.iter().all(|(a, b)| has_edge(*a) == has_edge(*b))
        || is_panel_between(a, from.view, b, to.view) && {
            // The highlight may be on it in one of them.
            let count = |f: &dyn Fn(bool, bool) -> bool| looks.iter().filter(|(a, b)| f(has_edge(*a), has_edge(*b))).count();
            let (both, least) = (count(&|a, b| a && b), count(&|a, _| a).min(count(&|_, b| b)));
            least > 0 && both * 10 >= least * 9
        }
}

/// Whether one of two views shows all that the other does and something in front of it.
fn is_panel_between(a: &Page, from: usize, b: &Page, to: usize) -> bool {
    let (new, gone) = b.views()[to].edges.came_and_went(&a.views()[from].edges);
    new.max(gone) > PART as u32 && new.min(gone) * 4 < new.max(gone)
}

/// The tiles up to so many away from a point.
fn around(page: &Page, (x, y): (i32, i32), by: i32) -> impl Iterator<Item = u32> + '_ {
    let cols = page.cols();
    let (tx, ty) = (x / TILE, y / TILE);
    ((ty - by).max(0)..=ty + by)
        .flat_map(move |y| ((tx - by).max(0)..=(tx + by).min(cols - 1)).map(move |x| (y * cols + x) as u32))
        .filter(|t| page.has(*t))
}

/// How to get the item tapped at a point of `origin` under the highlight. `walk` is what to try before
/// anything else that is new.
pub fn next(
    atlas: &Atlas,
    eye: &Eye,
    here: Place,
    (origin, at): (Place, (i32, i32)),
    order: &[Key; 4],
    walk: Option<Key>,
) -> Plan {
    let ways = ways(atlas, here);
    let taps = trace(atlas, origin, at);
    let side = atlas.page(here.page).and_then(|p| Side::of(eye, p));
    let hits = ways.iter().filter_map(|w| {
        let page = atlas.page(w.place.page)?;
        let region = page.regions()[w.place.view].as_ref()?;
        let tap = taps.get(&w.place).filter(|t| !t.hidden)?;
        let hit = aim::hit(eye, region, side, tap.at)?;
        // Away from here the plane is not what would be between the point and the item.
        let is_close = matches!(hit, Hit::Beside(d) if d <= aim::CLOSE) && !region.is_marker;
        let sure = matches!(hit, Hit::On(_))
            || w.place.page == here.page && is_close
            || w.place.page == here.page
                && aim::is_surrounded(page, w.place.view, region.rect, tap.at)
                && (side.is_some() || is_nearest(page, region.rect, tap.at));
        Some((hit, w.depth, region.rect, w.first, sure))
    });
    // Something further away must not win only because more is known about it.
    if let Some((_, _, rect, first, true)) = hits.min_by_key(|h| (h.0, h.1)) {
        return first.map_or(Plan::Select(rect), |k| Plan::Press(k, false));
    }
    for w in &ways {
        if let Some(key) = turn::turns(atlas, (origin, at), w.place) {
            return w.first.map_or(Plan::Turn(key), |k| Plan::Press(k, false));
        }
    }
    if let Some(key) = walk {
        return Plan::Press(key, true);
    }
    explore(atlas, &ways, &taps, origin.page, order)
}

fn is_nearest(page: &Page, rect: Rect, at: (i32, i32)) -> bool {
    let d = aim::distance(at, rect);
    page.regions().iter().flatten().all(|r| aim::distance(at, r.rect) >= d)
}

fn explore(atlas: &Atlas, ways: &[Way], taps: &HashMap<Place, Tap>, tapped: u64, order: &[Key; 4]) -> Plan {
    let mut best: Option<(i32, Key, bool)> = None;
    for w in ways {
        let Some(page) = atlas.page(w.place.page) else { continue };
        let Some(tap) = taps.get(&w.place) else {
            // Keys left the page the tap was on; those against them may lead back.
            for key in ARROWS {
                if page.views()[w.place.view].steps[key.index()].is_some() {
                    continue;
                }
                let mut before = steps_into(atlas, w.place, key.reverse()).peekable();
                let came = before.peek().is_some();
                let is_next = before.any(|from| taps.contains_key(&from));
                let cost = (w.depth + if is_next { 0 } else { 1 }) * PER_KEY + AWAY;
                if came && best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, w.first.unwrap_or(key), w.first.is_none()));
                }
            }
            continue;
        };
        let region = page.regions()[w.place.view].as_ref().map(|r| r.rect);
        // It is not known where the highlight is, but that way it may leave the page.
        let is_back = |key: Key| {
            region.is_none() && atlas.opener(w.place.page).is_some_and(|r| aim::points_at(Rect::xywh(tap.at.0, tap.at.1, 1, 1), key.direction(), centre(r)) && key.is_vertical())
        };
        // A point just above the items of a row is on it all the same.
        let slack = if page.is_row() { aim::CLOSE } else { 0 };
        let guess = region.map_or_else(|| region::guess(page, w.place.view), |r| Some((r, None)));
        for (rank, key) in order.iter().enumerate() {
            if page.views()[w.place.view].steps[key.index()].is_some() {
                continue;
            }
            // While it is unknown where the highlight is, any key tells more.
            let far = guess.map_or(0, |(r, came)| {
                let r = Rect::new(r.x0, r.y0 - slack, r.x1, r.y1 + slack);
                match aim::distance(tap.at, r) {
                    // In a row, up and down more likely open something.
                    0 if key.is_vertical() && came.is_some_and(|k| !k.is_vertical()) => ASIDE,
                    0 => 0,
                    d => d + detour(r, *key, tap.at),
                }
            });
            // Going on the same way may leave the page.
            let is_ahead = guess.is_some_and(|(_, came)| came == Some(*key) && key.is_vertical());
            // Where the highlight is on another page is no better known than here.
            let elsewhere = if w.place.page != tapped && guess.is_none() { ELSEWHERE } else { 0 };
            let cost = w.depth * PER_KEY + far + elsewhere + rank as i32 + if is_ahead { 4 } else { 0 } + if is_back(*key) { AWAY } else { 0 };
            if best.is_none_or(|b| cost < b.0) {
                best = Some((cost, w.first.unwrap_or(*key), w.first.is_none()));
            }
        }
    }
    best.map_or(Plan::GiveUp, |(_, key, is_new)| Plan::Press(key, is_new))
}

/// What pressing an arrow costs that does not lead straight to the point.
fn detour(from: Rect, key: Key, tap: (i32, i32)) -> i32 {
    let (x, y) = centre(from);
    let (kx, ky) = key.direction();
    let is_level = if key.is_vertical() { from.y0 <= tap.1 && tap.1 < from.y1 } else { from.x0 <= tap.0 && tap.0 < from.x1 };
    if aim::points_at(from, (kx, ky), tap) {
        0
    } else if is_level {
        // It leaves the row or column the item is in, and may open something there.
        ACROSS
    } else if (tap.0 - x) * kx + (tap.1 - y) * ky < 0 {
        AWAY
    } else {
        SIDEWAYS
    }
}

/// The first key of the known way between two places.
pub fn towards(atlas: &Atlas, here: Place, to: Place) -> Option<Key> {
    ways(atlas, here).into_iter().find(|w| w.place == to)?.first
}

/// The same, or an untried key that likely leads back to where that way is known.
pub fn towards_or_back(atlas: &Atlas, here: Place, to: Place) -> Option<Key> {
    let leads_back = |k: &Key| {
        let mut before = steps_into(atlas, here, k.reverse());
        is_untried(atlas, here, *k) && before.any(|from| from == to || towards(atlas, from, to).is_some())
    };
    towards(atlas, here, to).or_else(|| ARROWS.into_iter().find(leads_back))
}
