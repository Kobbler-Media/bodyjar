//! One arrangement of a menu, and what it looks like with each of its items highlighted.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use crate::awt2d::geom::Rect;

use super::boxes::{group, tile_rect, Group, JOIN};
use super::eye::{has_edge, Cell, Eye, TILE};
use super::key::{Key, ARROWS};
use super::kinds::{self, Edges};
use super::region::{self, Region};
use super::scroll::Shift;

/// Tiles hash well enough by multiplication.
#[derive(Default)]
pub struct TileHasher(u64);

impl Hasher for TileHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0100_0000_01B3);
        }
    }
    fn write_u32(&mut self, v: u32) {
        self.0 = u64::from(v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
}

type Build = BuildHasherDefault<TileHasher>;
pub type Tiles<T> = HashMap<u32, T, Build>;
pub type TileSet = HashSet<u32, Build>;

/// A look of a page: which page, and which of its views.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub page: u64,
    pub view: usize,
}

/// What an arrow does in a view.
#[derive(Clone, Copy, Debug)]
pub enum Step {
    Stuck,
    /// Leads to another view, possibly scrolling a list.
    To(Place, Option<Shift>),
}

/// The highlight as scrolling gave it away.
#[derive(Clone, Copy, Debug)]
pub struct Given {
    pub rect: Rect,
    /// Whether it is beside the item.
    pub is_marker: bool,
}

/// The page with one item highlighted.
pub struct View {
    /// The tiles that differ from the page's base.
    pub delta: Tiles<Cell>,
    pub edges: Edges,
    /// Tiles that keep changing by themselves while this view is shown.
    pub flicker: TileSet,
    /// Those of them that never stop, as a pulsing highlight does.
    pub pulse: TileSet,
    /// What each of [`ARROWS`] does, as far as it was tried.
    pub steps: [Option<Step>; 4],
    /// Whether the highlight was seen to leave its item and to come back.
    pub proven: bool,
    /// Whether more was taken away than drawn when it was new.
    pub partial: bool,
    /// The highlight, when a scroll led here.
    pub given: Option<Given>,
}

impl View {
    fn new(delta: Tiles<Cell>, eye: &Eye) -> View {
        let edges = Edges::new(eye.cells().len(), |t| has_edge(eye.cell(t)));
        View { delta, edges, flicker: TileSet::default(), pulse: TileSet::default(), steps: [None; 4], proven: false, partial: false, given: None }
    }
}

/// How far a look may stray from a view that is known to be this one: small things such as a tick
/// next to the chosen language change without the menu being another one.
const CONTEXT: usize = 400;
/// The same while it is not known where the view's highlight is, which these might be.
pub const SPECKS: usize = 6;
/// So many tiles are more than a tick or another small thing that may have moved.
pub const PART: usize = 60;
/// The same on a page with moving decorations.
const LIVELY_CONTEXT: usize = 2500;
/// The least part of the plane a panel covers that comes and goes as a whole.
const PANEL: usize = 25;

/// One arrangement of a menu with the views seen of it.
pub struct Page {
    pub id: u64,
    /// Whether decorations keep moving.
    pub lively: bool,
    /// Whether decorations move across the plane instead of staying in place.
    pub crossed: bool,
    cols: i32,
    base: Vec<Cell>,
    views: Vec<View>,
    // Changes by themselves whatever is highlighted.
    noise: TileSet,
    // Which views show the same apart from the highlight.
    kinds: Vec<usize>,
    regions: Vec<Option<Region>>,
    // Tiles of any region.
    marked: TileSet,
}

impl Page {
    pub fn new(id: u64, eye: &Eye) -> Page {
        Page {
            id,
            lively: false,
            crossed: false,
            cols: eye.cols(),
            base: eye.cells().to_vec(),
            views: vec![View::new(Tiles::default(), eye)],
            noise: TileSet::default(),
            kinds: vec![0],
            regions: vec![None],
            marked: TileSet::default(),
        }
    }

    pub fn cols(&self) -> i32 {
        self.cols
    }

    pub fn views(&self) -> &[View] {
        &self.views
    }

    /// For each view a number shared by those that show the same apart from the highlight.
    pub fn kinds(&self) -> &[usize] {
        &self.kinds
    }

    /// The item each view highlights, where that is certain.
    pub fn regions(&self) -> &[Option<Region>] {
        &self.regions
    }

    /// The number of items whose place is certain.
    pub fn known(&self) -> usize {
        self.regions.iter().flatten().count()
    }

    pub fn cell(&self, view: usize, tile: u32) -> Cell {
        self.views[view].delta.get(&tile).copied().unwrap_or(self.base[tile as usize])
    }

    /// The number of tiles.
    pub fn size(&self) -> usize {
        self.base.len()
    }

    pub fn has(&self, tile: u32) -> bool {
        (tile as usize) < self.base.len()
    }

    pub fn base_is(&self, tile: u32, cell: Cell) -> bool {
        self.base[tile as usize] == cell
    }

    /// Whether a tile's look says nothing about a view.
    pub fn is_restless(&self, view: usize, tile: u32) -> bool {
        self.noise.contains(&tile) || self.views[view].flicker.contains(&tile)
    }

    pub fn pulses(&self, view: usize) -> bool {
        let region = self.regions[view].as_ref();
        region.is_some_and(|r| r.tiles.iter().any(|t| self.views[view].pulse.contains(t)))
    }

    /// Whether something moves where nothing did before while this view was shown.
    pub fn is_new_to(&self, view: usize, moving: &[u32]) -> bool {
        moving.iter().filter(|t| !self.is_restless(view, **t)).count() > SPECKS
    }

    /// Whether the plane still shows the items of this page, apart from the one of a view.
    pub fn is_behind(&self, view: usize, eye: &Eye) -> bool {
        let others = self.regions.iter().enumerate().filter(|(v, _)| *v != view);
        let (told, named): (Vec<&Region>, Vec<&Region>) = others.filter_map(|(_, r)| r.as_ref()).partition(|r| !r.tiles.is_empty());
        // Items that are part of the film but for their highlight look the same when they are gone.
        if told.iter().any(|r| r.looks().any(|(_, normal)| has_edge(normal))) {
            return told.iter().all(|r| r.is_unlit(eye));
        }
        // Of an item named by its colour only its place is known, and how it looks in this view.
        let tiles: Vec<u32> = named.iter().flat_map(|r| self.tiles_in(r.rect)).filter(|t| !self.is_restless(view, *t)).collect();
        tiles.iter().any(|t| has_edge(self.cell(view, *t))) && tiles.iter().all(|t| self.cell(view, *t) == eye.cell(*t))
    }

    fn tiles_in(&self, r: Rect) -> impl Iterator<Item = u32> + '_ {
        let rows = r.y0 / TILE..r.y1 / TILE;
        rows.flat_map(move |y| (r.x0 / TILE..r.x1 / TILE).map(move |x| (y * self.cols + x) as u32)).filter(|t| self.has(*t))
    }

    /// Whether more was drawn than taken away since a view, and not just another text of its item.
    pub fn is_covered(&self, view: usize, eye: &Eye) -> bool {
        let Some(own) = self.regions.get(view).map(|r| r.as_ref().map(|r| r.rect)) else { return false };
        let (mut new, mut gone) = (0, 0);
        for t in (0..eye.cells().len() as u32).filter(|t| own.is_none_or(|r| !r.contains(tile_rect(*t, self.cols)))) {
            match (has_edge(self.cell(view, t)), has_edge(eye.cell(t))) {
                (false, true) => new += 1,
                (true, false) => gone += 1,
                _ => {}
            }
        }
        new > PART.max(2 * gone)
    }

    /// Whether no arrow is known to move the highlight on this page.
    pub fn is_lone(&self) -> bool {
        let moves = |s: &Option<Step>| matches!(s, Some(Step::To(to, _)) if to.page == self.id);
        !self.views.iter().any(|v| v.steps.iter().any(moves))
    }

    /// Whether arrows are known to move the highlight sideways only.
    pub fn is_row(&self) -> bool {
        let moves = |k: &Key| {
            self.views.iter().any(|v| matches!(v.steps[k.index()], Some(Step::To(to, _)) if to.page == self.id))
        };
        let (up_or_down, sideways): (Vec<Key>, Vec<Key>) = ARROWS.iter().partition(|k| k.is_vertical());
        sideways.iter().any(moves) && !up_or_down.iter().any(moves)
    }

    /// Whether most views have something drawn in a tile.
    pub fn is_usual(&self, tile: u32) -> bool {
        let shown = (0..self.views.len()).filter(|v| has_edge(self.cell(*v, tile))).count();
        shown > 1 && shown * 2 > self.views.len()
    }

    /// Whether a view lacks something that most others have, and may not have been complete.
    pub fn has_gaps(&self) -> bool {
        self.views.iter().filter(|v| v.partial).any(|v| {
            v.delta.iter().filter(|(t, c)| !has_edge(**c) && self.is_usual(**t)).count() > PART
        })
    }

    /// Whether a tile changes by itself in every view.
    pub fn is_noise(&self, tile: u32) -> bool {
        self.noise.contains(&tile)
    }

    /// The tiles in which two views reliably differ.
    pub fn diff(&self, a: usize, b: usize) -> Vec<u32> {
        let (va, vb) = (&self.views[a], &self.views[b]);
        va.delta
            .keys()
            .chain(vb.delta.keys().filter(|t| !va.delta.contains_key(t)))
            .copied()
            .filter(|t| self.cell(a, *t) != self.cell(b, *t))
            .filter(|t| !self.is_restless(a, *t) && !self.is_restless(b, *t))
            .collect()
    }

    /// The tiles in which the plane differs from the page's base; `None` when it is another page.
    pub fn strays(&self, eye: &Eye) -> Option<Vec<u32>> {
        let mut out = Vec::new();
        for (t, (a, b)) in self.base.iter().zip(eye.cells()).enumerate() {
            if a != b {
                out.push(t as u32);
            }
        }
        (out.len() * 4 <= self.base.len()).then_some(out)
    }

    fn misfits(&self, view: usize, eye: &Eye, strays: &[u32]) -> Vec<u32> {
        let v = &self.views[view];
        strays
            .iter()
            .filter(|t| !v.delta.contains_key(t))
            .chain(v.delta.iter().filter(|(t, c)| eye.cell(**t) != **c).map(|(t, _)| t))
            .copied()
            .filter(|t| !self.is_restless(view, *t))
            .collect()
    }

    /// Whether the plane may well be this page with the highlight elsewhere than in a view: nothing
    /// looks different but the item that lost it and the one that has it now. A page that is merely
    /// similar differs in more places.
    pub fn is_moved(&self, view: usize, eye: &Eye) -> bool {
        let Some(strays) = self.strays(eye) else { return false };
        let misfits = self.misfits(view, eye, &strays);
        if misfits.len() * 10 > eye.cells().len() {
            return false;
        }
        // An item with another text makes out of date what is known of the others too.
        if self.like(view).any(|v| self.novel(v, eye) > SPECKS) {
            return false;
        }
        let own = self.regions[view].as_ref();
        let is_drawn_anew = |t: &u32| {
            has_edge(self.cell(view, *t)) != has_edge(eye.cell(*t))
                && own.is_none_or(|r| !r.rect.contains(tile_rect(*t, self.cols)))
        };
        let places = group(misfits.into_iter().filter(is_drawn_anew).collect(), self.cols, (JOIN, JOIN));
        let places: Vec<Rect> = places.iter().filter(|g| g.tiles.len() > SPECKS).map(|g| g.rect).collect();
        // Of a frame there may be nothing but its sides.
        places.iter().copied().reduce(Rect::union).is_none_or(|r| eye.is_item(r))
            || own.is_none() && places.len() == 2 && places.iter().all(|r| eye.is_item(*r))
    }

    /// Whether `moved` is a panel that opened on the plane or closed, rather than a highlight going
    /// from one item to another: much is drawn there now and nothing was before, or the other way round.
    pub fn is_uncovered(&self, view: usize, eye: &Eye, moved: &[u32]) -> bool {
        let (mut gone, mut new) = (0, 0);
        for t in moved {
            match (has_edge(self.cell(view, *t)), has_edge(eye.cell(*t))) {
                (true, false) => gone += 1,
                (false, true) => new += 1,
                _ => {}
            }
        }
        let is_one_sided = gone.max(new) > PART && gone.min(new) * 4 < gone.max(new);
        let is_panel = |g: &Group| {
            let area = (g.rect.width() / TILE * (g.rect.height() / TILE)) as usize;
            g.tiles.len() * PANEL > self.size() && g.tiles.len() * 10 >= area * 7
        };
        // The item of a page behind it changes with it. Two of them are a highlight that moved.
        let groups = group(moved.to_vec(), self.cols, (JOIN, JOIN));
        let is_empty = !eye.cells().iter().any(|c| has_edge(*c));
        is_one_sided && (is_empty || groups.len() <= 2 && groups.iter().any(is_panel))
    }

    /// The view most like the plane, and in how many tiles they differ; `None` when this clearly is
    /// another page.
    pub fn nearest(&self, eye: &Eye) -> Option<(usize, usize)> {
        let strays = self.strays(eye)?;
        (0..self.views.len()).map(|v| (v, self.misfits(v, eye, &strays).len())).min_by_key(|(_, n)| *n)
    }

    /// The tiles in which the plane differs from a view, if it does show that view.
    fn fit(&self, view: usize, eye: &Eye, strays: &[u32]) -> Option<Vec<u32>> {
        let misfits = self.misfits(view, eye, strays);
        let Some(region) = self.regions[view].as_ref().filter(|r| !r.tiles.is_empty()) else {
            let near = self
                .neighbours(view)
                .into_iter()
                .map(|(n, _)| self.diff(view, n).len())
                .min()
                .unwrap_or(0);
            return (misfits.len() <= SPECKS && misfits.len() * 4 <= near).then_some(misfits);
        };
        let marked = misfits.iter().filter(|t| self.marked.contains(t)).count();
        let context = if self.lively { LIVELY_CONTEXT } else { CONTEXT };
        let fits = marked * 50 <= region.tiles.len()
            && misfits.len() - marked <= context
            && region.is_lit(eye);
        fits.then_some(misfits)
    }

    /// Which view the plane shows. Small differences are taken over as the view's new look.
    pub fn find(&mut self, eye: &Eye) -> Option<usize> {
        let strays = self.strays(eye)?;
        let (view, misfits) = (0..self.views.len())
            .filter_map(|v| self.fit(v, eye, &strays).map(|m| (v, m)))
            .min_by_key(|(_, m)| m.len())?;
        self.absorb(view, eye, &misfits);
        Some(view)
    }

    pub fn shows(&self, view: usize, eye: &Eye) -> bool {
        self.strays(eye).is_some_and(|s| self.fit(view, eye, &s).is_some())
    }

    // The same view looked different before, so these tiles say nothing about what is highlighted.
    fn absorb(&mut self, view: usize, eye: &Eye, misfits: &[u32]) {
        let moved: Vec<u32> = misfits.iter().copied().filter(|t| !self.marked.contains(t)).collect();
        for t in &moved {
            self.noise.insert(*t);
            self.views[view].delta.insert(*t, eye.cell(*t));
        }
        if !moved.is_empty() {
            self.refresh();
        }
    }

    pub fn add(&mut self, eye: &Eye) -> usize {
        let delta = self
            .base
            .iter()
            .zip(eye.cells())
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(t, (_, b))| (t as u32, *b))
            .collect();
        self.views.push(View::new(delta, eye));
        self.regions.push(None);
        self.kinds.push(self.kinds[0]);
        self.views.len() - 1
    }

    /// Replace a view that had not finished painting.
    pub fn amend(&mut self, view: usize, eye: &Eye) {
        let fresh = self.add(eye);
        let new = self.views.swap_remove(fresh);
        self.regions.pop();
        self.kinds.pop();
        self.views[view].delta = new.delta;
        self.views[view].edges = new.edges;
        self.refresh();
    }

    pub fn forget(&mut self, view: usize) {
        if view > 0 && view + 1 == self.views.len() {
            self.views.pop();
            self.refresh();
        }
    }

    pub fn set_partial(&mut self, view: usize, is_partial: bool) {
        self.views[view].partial = is_partial;
    }

    pub fn learn(&mut self, view: usize, key: Key, step: Step) {
        self.views[view].steps[key.index()] = Some(step);
    }

    /// Forget which keys led to other pages.
    pub fn stay(&mut self) {
        let id = self.id;
        let leaves = |s: &Step| matches!(s, Step::To(to, _) if to.page != id);
        self.views.iter_mut().flat_map(|v| &mut v.steps).filter(|s| s.as_ref().is_some_and(leaves)).for_each(|s| *s = None);
    }

    /// Remember whether a view's item is what it seemed to be. If not its tiles say nothing.
    pub fn prove(&mut self, view: usize, proven: bool) {
        self.views[view].proven = proven;
        if proven {
            return;
        }
        if let Some(region) = self.regions[view].take() {
            self.noise.extend(region.tiles);
            self.refresh();
        }
    }

    pub fn give(&mut self, view: usize, given: Given) {
        self.views[view].given = Some(given);
    }

    /// Remember tiles that change without a key being pressed.
    pub fn flickers(&mut self, view: usize, passing: &[u32], pulse: &[u32]) {
        self.views[view].pulse.extend(pulse);
        for t in passing.iter().chain(pulse) {
            let elsewhere =
                self.views.iter().enumerate().any(|(i, v)| i != view && v.flicker.contains(t));
            if elsewhere {
                self.noise.insert(*t);
            } else {
                self.views[view].flicker.insert(*t);
            }
        }
    }

    /// The views one plain move away, with the arrow that leads there from `view`.
    pub fn neighbours(&self, view: usize) -> Vec<(usize, Key)> {
        let mut out = Vec::new();
        for (from, v) in self.views.iter().enumerate() {
            for key in ARROWS {
                let Some(Step::To(to, None)) = v.steps[key.index()] else { continue };
                if to.page != self.id || to.view == from {
                    continue;
                }
                if self.kinds[from] != self.kinds[to.view] {
                    continue;
                }
                if from == view {
                    out.push((to.view, key));
                } else if to.view == view {
                    out.push((from, key.reverse()));
                }
            }
        }
        out
    }

    /// Work out again which item each view highlights.
    pub fn refresh(&mut self) {
        self.kinds = kinds::sort(self);
        self.regions = region::find(self);
        self.marked = self.regions.iter().flatten().flat_map(|r| r.tiles.iter().copied()).collect();
    }

    /// Whether the plane shows new content where other items of this page were: another page then,
    /// however alike.
    pub fn is_replaced(&self, from: usize, eye: &Eye) -> bool {
        self.like(from).any(|v| v != from && self.is_redrawn(v, eye))
    }

    /// The same when no arrow led there from the view it resembles, whose item may be drawn anew too.
    pub fn is_other(&self, like: usize, eye: &Eye) -> bool {
        self.like(like).any(|v| self.is_redrawn(v, eye))
    }

    fn like(&self, view: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.views.len()).filter(move |v| self.kinds[*v] == self.kinds[view])
    }

    /// Whether the item of a view looks neither as it does with the highlight nor as without.
    fn is_redrawn(&self, view: usize, eye: &Eye) -> bool {
        self.regions[view].as_ref().is_some_and(|r| self.novel(view, eye) * 10 > r.tiles.len() * 3)
    }

    /// How many tiles of a view's item look neither as they do with the highlight nor as without.
    fn novel(&self, view: usize, eye: &Eye) -> usize {
        let is_novel = |(t, normal): &(u32, Cell)| {
            let now = eye.cell(*t);
            now != self.cell(view, *t) && now != *normal && !self.is_restless(view, *t)
        };
        self.regions[view].iter().flat_map(|r| r.looks()).filter(is_novel).count()
    }
}
