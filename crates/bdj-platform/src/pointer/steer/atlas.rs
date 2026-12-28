//! The pages seen so far.

use std::collections::{HashMap, HashSet};

use crate::awt2d::geom::Rect;

use super::boxes::{group, JOIN};
use super::eye::Eye;
use super::key::Key;
use super::page::{Given, Page, Place, Step};
use super::scroll::{self, Shift};

/// How many pages are remembered; each takes about half a megabyte.
const PAGES: usize = 24;

/// Everything learned about a disc's menus.
#[derive(Default)]
pub struct Atlas {
    // Most recently used first.
    pages: Vec<Page>,
    next_id: u64,
    // The item each page was opened with, on the page behind it.
    openers: HashMap<u64, Place>,
    // The pages the popup key does not close.
    stubborn: HashSet<u64>,
    // Whether what is behind a page stays when the popup key closes that page.
    steady: HashMap<u64, bool>,
}

impl Atlas {
    pub fn page(&self, id: u64) -> Option<&Page> {
        self.pages.iter().find(|p| p.id == id)
    }

    pub fn pages(&self) -> impl Iterator<Item = &Page> {
        self.pages.iter()
    }

    pub fn page_mut(&mut self, id: u64) -> Option<&mut Page> {
        self.pages.iter_mut().find(|p| p.id == id)
    }

    /// The place the plane shows, if it was seen before.
    pub fn find(&mut self, eye: &Eye) -> Option<Place> {
        let at = (0..self.pages.len()).find_map(|i| Some((i, self.pages[i].find(eye)?)))?;
        let page = self.pages.remove(at.0);
        let place = Place { page: page.id, view: at.1 };
        self.pages.insert(0, page);
        Some(place)
    }

    pub fn shows(&self, place: Place, eye: &Eye) -> bool {
        self.page(place.page).is_some_and(|p| place.view < p.views().len() && p.shows(place.view, eye))
    }

    /// Remember a look that was not reached by an arrow.
    pub fn arrive(&mut self, eye: &Eye) -> Place {
        self.join(eye, |p, view, _| p.is_moved(view, eye))
    }

    /// The same for one that an arrow led to, which may not have been painted to the end.
    pub fn turn(&mut self, eye: &Eye) -> Place {
        self.join(eye, |_, _, misfits| misfits * 10 <= eye.cells().len())
    }

    fn join(&mut self, eye: &Eye, is_it: impl Fn(&Page, usize, usize) -> bool) -> Place {
        let near = self.pages.iter().position(|p| {
            p.nearest(eye).is_some_and(|(view, misfits)| is_it(p, view, misfits) && !p.is_other(view, eye))
        });
        match near {
            Some(i) => {
                let page = &mut self.pages[i];
                Place { page: page.id, view: page.add(eye) }
            }
            None => self.open(eye),
        }
    }

    /// Take note that an item led to the page the plane shows, if that opened in front of the item's.
    pub fn note_opening(&mut self, item: Place, page: u64, eye: &Eye) {
        let is_behind = self.page(item.page).is_some_and(|p| p.is_behind(item.view, eye));
        let is_new = self.page(item.page).is_some_and(|p| p.is_covered(item.view, eye));
        if item.page != page && is_behind && is_new && !self.behind(item.page).any(|p| p.page == page) {
            self.openers.insert(page, item);
        }
    }

    /// Find out what a page was opened with that was reached another way, such as from its own tabs:
    /// a page known to open others is still drawn behind it, with the item it was opened with in a
    /// colour of its own.
    pub fn recall_opening(&mut self, page: u64, eye: &Eye) {
        if self.openers.contains_key(&page) {
            return;
        }
        let is_marked = |item: &Place| {
            self.page(item.page).is_some_and(|p| {
                p.is_behind(item.view, eye) && p.regions()[item.view].as_ref().is_some_and(|r| !r.is_unlit(eye))
            })
        };
        let known = self.openers.values().copied();
        let known = known.filter(|item| item.page != page && !self.behind(item.page).any(|p| p.page == page));
        if let Some(item) = known.filter(is_marked).max_by_key(|item| (item.page, item.view)) {
            self.openers.insert(page, item);
        }
    }

    /// The items that led to a page, the last one first.
    fn behind(&self, page: u64) -> impl Iterator<Item = Place> + '_ {
        std::iter::successors(self.openers.get(&page), |p| self.openers.get(&p.page)).copied()
    }

    /// Where the item is that a page was opened with.
    pub fn opener(&self, page: u64) -> Option<Rect> {
        let item = self.openers.get(&page)?;
        self.page(item.page)?.regions()[item.view].as_ref().map(|r| r.rect)
    }

    /// The item with which it all began, on a page that was not opened from another.
    pub fn root(&self, page: u64) -> Option<Place> {
        self.behind(page).last().filter(|p| self.page(p.page).is_some())
    }

    /// Remember that the popup key does not close a page.
    pub fn keep_open(&mut self, page: u64) {
        self.stubborn.insert(page);
    }

    /// Remember whether the page behind stays when a page is closed.
    pub fn keep_behind(&mut self, page: u64, stays: bool) {
        self.steady.insert(page, stays);
    }

    pub fn stays_behind(&self, page: u64) -> Option<bool> {
        self.steady.get(&page).copied()
    }

    /// Whether any page took what is behind it along.
    pub fn closes_all(&self) -> bool {
        self.steady.values().any(|stays| !stays)
    }

    pub fn stays_open(&self, page: u64) -> bool {
        self.stubborn.contains(&page)
    }

    /// Forget all but the page that what is shown was opened from, which is known by other means.
    pub fn behind_only(mut self, eye: &Eye) -> Atlas {
        let root = self.find(eye).and_then(|here| Some((here.page, self.root(here.page)?)));
        let mut rest = Atlas { next_id: self.next_id, ..Atlas::default() };
        if let Some((page, item)) = root {
            self.pages.retain(|p| p.id == item.page);
            self.pages.iter_mut().for_each(Page::stay);
            rest.pages = self.pages;
            rest.openers.insert(page, item);
            rest.steady = self.steady;
        }
        rest
    }

    /// Drop a look that was only on the way to another page.
    pub fn forget(&mut self, place: Place) {
        if let Some(page) = self.page_mut(place.page) {
            page.forget(place.view);
            self.openers.retain(|_, item| *item != place);
        }
    }

    fn open(&mut self, eye: &Eye) -> Place {
        self.next_id += 1;
        self.pages.insert(0, Page::new(self.next_id, eye));
        self.pages.truncate(PAGES);
        Place { page: self.next_id, view: 0 }
    }

    /// Remember the new look an arrow led to; `before` are the pixels it was pressed on.
    pub fn follow(&mut self, from: Place, key: Key, before: &[i32], eye: &Eye) -> (Place, Option<Shift>) {
        let Some(page) = self.page_mut(from.page) else { return (self.arrive(eye), None) };
        let moved: Vec<u32> = (0..eye.cells().len() as u32)
            .filter(|t| eye.cell(*t) != page.cell(from.view, *t) && !page.is_restless(from.view, *t))
            .collect();
        let area = group(moved.clone(), eye.cols(), (JOIN, JOIN))
            .into_iter()
            .max_by_key(|g| g.tiles.len())
            .map_or(Rect::default(), |g| g.rect);
        let shift = scroll::detect(before, eye, area, key);
        let replaced = moved.len() * 4 > eye.cells().len() || page.is_replaced(from.view, eye);
        if shift.is_none() && page.is_uncovered(from.view, eye, &moved) {
            return (self.arrive(eye), None);
        }
        if shift.is_none() && !replaced {
            let view = page.add(eye);
            return (Place { page: from.page, view }, None);
        }
        if shift.is_none() {
            return (self.turn(eye), None);
        }
        let place = self.open(eye);
        if let Some(shift) = &shift {
            if let Some((old, new)) = scroll::highlight(before, eye, shift, key) {
                self.give(from, old.translate(-shift.by.0, -shift.by.1), shift.area);
                self.give(place, new, shift.area);
            }
        }
        (place, shift)
    }

    fn give(&mut self, place: Place, rect: Rect, list: Rect) {
        self.give_item(place, Given { rect, is_marker: rect.intersect(list).is_empty() });
    }

    /// Remember where the highlight of a place is, when it was not found by comparing views.
    pub fn give_item(&mut self, place: Place, given: Given) {
        if let Some(page) = self.page_mut(place.page) {
            page.give(place.view, given);
            page.refresh();
        }
    }

    /// Remember whether a new look had more taken away than drawn.
    pub fn set_partial(&mut self, place: Place, is_partial: bool) {
        if let Some(page) = self.page_mut(place.page) {
            page.set_partial(place.view, is_partial);
        }
    }

    /// Whether any page has a view that may not have been complete.
    pub fn has_gaps(&self) -> bool {
        self.pages.iter().any(Page::has_gaps)
    }

    pub fn learn(&mut self, from: Place, key: Key, step: Step) {
        if let Some(page) = self.page_mut(from.page) {
            page.learn(from.view, key, step);
            page.refresh();
        }
    }
}
