//! Taps on menus that only know arrow keys.
//!
//! Presses an arrow, sees where the highlight went, and repeats until it is on the tapped item.
//! Only then ENTER follows. What is learned is kept for the next tap.

use std::collections::{HashMap, HashSet};

use crate::awt2d::geom::Rect;

mod aim;
mod atlas;
mod boxes;
mod eye;
mod fill;
mod finger;
mod glow;
#[cfg(test)]
mod heads;
mod key;
mod kinds;
#[cfg(test)]
mod languages;
mod leave;
mod lone;
mod motion;
mod names;
mod page;
mod pace;
mod plan;
mod region;
mod resume;
#[cfg(test)]
mod rooms;
mod scroll;
#[cfg(test)]
mod nested;
#[cfg(test)]
mod sim;
#[cfg(test)]
mod slides;
mod stage;
#[cfg(test)]
mod tests;
mod turn;

pub use eye::Eye;
pub use key::Key;
pub use stage::{Cancelled, Stage};

use atlas::Atlas;
use motion::Motion;
use pace::{Pace, QUIET};
use eye::has_edge;
use glow::Glow;
use page::{Page, Place, Step, PART, SPECKS};
use plan::Plan;
use resume::Sent;

/// How long a tap may take on a quick machine, and in how many typical steps on a slow one.
const DEADLINE: u64 = 3000;
const STEPS: u64 = 40;
/// Keys in a row that may do nothing.
const DEAD: u32 = 6;
/// How long to wait at least for the rest when more was taken away than drawn, and how many times
/// longer than the menu takes to begin.
const PARTIAL: u64 = 120;
const REST: u64 = 4;
/// How long a page may stay after the highlight has left it, before it turns to the next.
const LINGERS: u64 = 120;
/// How long a menu that never stops painting is watched after a key.
const RESTLESS: u64 = 450;
/// The same once it is known to be such a menu, after the time it usually takes to react.
const LIVELY: u64 = 160;
/// How long much of a page may keep moving where nothing moved by itself before: it slides in, and
/// comes to rest.
const SLIDES: u64 = 1500;
/// How long to wait for what follows when a key only took the highlight away.
const OPENS: u64 = 700;
/// How often to begin again after learning something wrong.
const TRIES: u32 = 4;
/// Explorations in a row that may fail to get closer.
const DETOURS: u32 = 5;
/// The same where only the highlight is drawn, once all arrows around the point are known.
const UNSEEN: u32 = 2;

/// How many pages in a row may turn up without what was tapped.
const LOST: u32 = 2;
/// How often the page may turn while what was tapped stays, without anything lighting it.
const TURNS: u32 = 4;
/// How often a tap may come by the same view before it counts as going round in circles.
const VISITS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The item in this rectangle was selected.
    Selected(Rect),
    /// The row that ends at the point was turned to its next items.
    Turned,
    /// There is no item at that point.
    Nothing,
    /// The menu reacts to arrows in no way that tells where its highlight is.
    Unsure,
    TooSlow,
}

/// The step before, in case its effect was not complete.
struct Last {
    at: u64,
    from: Place,
    key: Key,
    // A view that was new and may not have been painted to the end, or `from` when the arrow seemed
    // to do nothing.
    place: Place,
}

pub struct Steering {
    eye: Eye,
    atlas: Atlas,
    pace: Pace,
    glow: Glow,
    last: Option<Last>,
    // Where ENTER was pressed last, until it is known what that led to.
    entered: Option<Place>,
    // When the arrow before was pressed, if it seemed to do nothing.
    ignored: Option<u64>,
    // The key before, until it is known what came of it.
    sent: Option<Sent>,
    // How long to wait for something most views show.
    slack: u64,
}

impl Steering {
    pub fn new(width: i32, height: i32) -> Steering {
        Steering {
            eye: Eye::new(width, height),
            atlas: Atlas::default(),
            pace: Pace::default(),
            glow: Glow::default(),
            last: None,
            entered: None,
            ignored: None,
            sent: None,
            slack: OPENS,
        }
    }

    pub fn tap(&mut self, stage: &mut dyn Stage, at: (i32, i32)) -> Result<Outcome, Cancelled> {
        let mut relearned = false;
        for _ in 0..TRIES {
            match self.attempt(stage, at)? {
                Some(o @ (Outcome::Selected(_) | Outcome::Turned)) => return Ok(o),
                Some(o) if stage.is_late() => return Ok(o),
                // Perhaps because of a look that never was finished. That is worth one more try.
                Some(_) if self.may_have_gaps() => self.slack = 3 * OPENS,
                Some(_) if !relearned && self.is_muddled() => relearned = true,
                Some(outcome) => return Ok(outcome),
                // A half-painted look was taken for a finished one. Now it is known how long to wait.
                None => {}
            }
            self.learn_anew();
        }
        Ok(Outcome::Unsure)
    }

    /// Something learned is wrong. What the page was opened from came of other keys, and stays known.
    fn learn_anew(&mut self) {
        self.atlas = std::mem::take(&mut self.atlas).behind_only(&self.eye);
        self.sent = None;
    }

    /// Somebody else pressed keys since the last tap, so what is on the plane did not come of ours.
    pub fn was_overtaken(&mut self) {
        self.last = None;
        self.entered = None;
        self.ignored = None;
        self.sent = None;
    }

    fn may_have_gaps(&self) -> bool {
        self.slack == OPENS && self.pace.pause() > QUIET && self.atlas.has_gaps()
    }

    /// Whether more than one view of the page does not tell what is highlighted, though others do. An
    /// item may have another text since then, and with it all that is known of the page is out of date.
    fn is_muddled(&mut self) -> bool {
        let Some(here) = self.atlas.find(&self.eye) else { return false };
        self.atlas.page(here.page).is_some_and(|p| !p.lively && p.known() > 1 && p.views().len() > p.known() + 1)
    }

    /// When to give up. What a slow machine needs for a step it needs for every step.
    fn limit(&self) -> u64 {
        DEADLINE.max(STEPS * (self.pace.usual().unwrap_or(0) + self.pace.quiet()))
    }

    /// Do it with what is known; `None` if that turned out to be wrong.
    fn attempt(&mut self, stage: &mut dyn Stage, at: (i32, i32)) -> Result<Option<Outcome>, Cancelled> {
        stage.show(&mut self.eye);
        self.catch_up(stage, at)?;
        let around = Rect::new(at.0 - aim::REACH, at.1 - aim::REACH, at.0 + aim::REACH, at.1 + aim::REACH);
        if !self.eye.is_drawn(around) {
            // The menu may be about to draw itself, or in the middle of it.
            let until = stage.now() + self.pace.patience();
            while !self.eye.is_drawn(self.eye.bounds()) && stage.now() < until {
                stage.wait(until)?;
                stage.show(&mut self.eye);
            }
            if self.eye.is_drawn(self.eye.bounds()) {
                self.settle(stage)?;
            }
            if !self.eye.is_drawn(around) && !self.eye.shows_one_item() {
                return Ok(Some(Outcome::Nothing));
            }
        }
        let mut origin = self.settle(stage)?;
        let at = finger::meant(&self.eye, at);
        if let Some(item) = self.entered.take() {
            self.atlas.note_opening(item, origin.page, &self.eye);
        }
        self.atlas.recall_opening(origin.page, &self.eye);
        let left = self.leave(stage, origin, at)?;
        match left {
            Some((_, Some(place))) => origin = place,
            Some((_, None)) => return Ok(Some(Outcome::Nothing)),
            None => {}
        }
        let mut here = origin;
        let mut trail = Vec::new();
        let mut begun = stage.now();
        let surprises = self.pace.surprises();
        let (mut nearest, mut detours, mut dead) = (i32::MAX, 0, 0);
        let (mut lost, mut turned) = (0, 0);
        let mut pages = HashSet::from([origin.page]);
        let mut visits: HashMap<Place, u32> = HashMap::new();
        let outcome = loop {
            if stage.is_late() || stage.now() >= begun + self.limit() {
                break Outcome::TooSlow;
            }
            stage.show(&mut self.eye);
            if !self.atlas.shows(here, &self.eye) {
                let is_late = self.last.as_ref().is_some_and(|l| l.place == here);
                let now = self.settle(stage)?;
                // The screen changed, and not because of the key before.
                if !pages.contains(&now.page) && !(is_late && self.last.is_none()) {
                    return Err(Cancelled);
                }
                here = now;
            }
            if self.pace.surprises() > surprises {
                return Ok(None);
            }
            if let Some(to) = self.single_out(stage, here, at)? {
                here = to;
            }
            let order = self.pace.order();
            let walk = if turned > 0 { self.along((origin, at), here) } else { None };
            let (key, explores) = match plan::next(&self.atlas, &self.eye, here, (origin, at), &order, walk) {
                Plan::Select(_) if !self.is_proven(here) => {
                    let page = self.atlas.page(here.page);
                    let Some((_, key)) = page.and_then(|p| p.neighbours(here.view).first().copied()) else {
                        break Outcome::Unsure;
                    };
                    here = self.prove(stage, here, key)?;
                    continue;
                }
                Plan::Select(rect) if self.select(stage, here)? => return Ok(Some(Outcome::Selected(rect))),
                Plan::Select(_) => continue,
                Plan::Press(_, true) if here.page == origin.page && self.is_bare(here, at) => break self.nothing(here),
                Plan::Press(_, true) if detours >= UNSEEN && self.is_unseen(here, at) => break self.nothing(here),
                Plan::Turn(key) => {
                    if self.step(stage, here, key)? != here {
                        return Ok(Some(Outcome::Turned));
                    }
                    break self.nothing(here);
                }
                Plan::Press(key, explores) => (key, explores),
                Plan::GiveUp => break self.nothing(here),
            };
            let visits = visits.entry(here).or_default();
            *visits += 1;
            if *visits > VISITS {
                break Outcome::Unsure;
            }
            let lit = self.lit(here);
            let mut to = self.step(stage, here, key)?;
            if to.page != here.page {
                (nearest, detours) = (i32::MAX, 0);
                if pages.len() == 1 && !pages.contains(&to.page) {
                    begun = stage.now();
                }
            }
            let now = self.lit(to);
            if turn::is_turn(&self.atlas, (origin, at), (here, lit), key, (to, now)) {
                return Ok(Some(Outcome::Turned));
            }
            if plan::stays_in_turn(&self.atlas, (origin, at), here, to) {
                turned += 1;
                if turned > TURNS {
                    here = to;
                    trail.push(key);
                    break self.nothing(here);
                }
            }
            // The arrow opened something in front of the tapped item.
            let (was, is) = (self.item(here).or(lit), self.item(to).or(now));
            let is_same_row = was.zip(is).is_some_and(|(was, is)| turn::is_in_row(was, is));
            if !is_same_row && self.is_in_front(to, here) {
                if let Some((_, place)) = self.leave_for(stage, to, here, at)? {
                    // As a way to anything on this page it is a dead end.
                    self.atlas.learn(here, key, Step::Stuck);
                    pages.insert(to.page);
                    to = match place {
                        Some(place) => place,
                        None => self.settle(stage)?,
                    };
                }
            }
            if to != here {
                trail.push(key);
                pages.insert(to.page);
                dead = 0;
            } else {
                dead += 1;
                if dead > DEAD {
                    break self.nothing(here);
                }
            }
            if to.page != here.page && !plan::is_there(&self.atlas, origin, at, to) {
                lost += 1;
                if lost > LOST {
                    here = to;
                    break Outcome::Unsure;
                }
            }
            here = to;
            if explores {
                let remaining = self.remaining(here, at);
                detours = if remaining < nearest { 0 } else { detours + 1 };
                nearest = nearest.min(remaining);
                if detours > DETOURS && self.is_understood(here) || detours > 3 * DETOURS {
                    if self.along((origin, at), here).is_none() {
                        break self.nothing(here);
                    }
                    turned = turned.max(1);
                }
            }
        };
        let was = left.map_or(origin, |(opener, _)| opener);
        let here = self.restore(stage, here, was, trail)?;
        if left.is_some() && here == was {
            self.select(stage, here)?;
        }
        Ok(Some(outcome))
    }

    /// The rectangles known to be selectable on the page the plane shows.
    pub fn targets(&mut self, stage: &mut dyn Stage) -> Vec<Rect> {
        stage.show(&mut self.eye);
        let Some(here) = self.atlas.find(&self.eye) else { return Vec::new() };
        let regions = self.atlas.page(here.page).map(|p| p.regions()).unwrap_or_default();
        let mut rects: Vec<Rect> = regions.iter().flatten().map(|r| r.rect).collect();
        rects.sort_by_key(|r| (r.y0, r.x0, r.x1, r.y1));
        rects.dedup();
        rects
    }

    /// Press a key that is not an arrow and see whether the menu reacts.
    pub fn poke(&mut self, stage: &mut dyn Stage, key: Key) -> Result<bool, Cancelled> {
        stage.show(&mut self.eye);
        self.eye.begin();
        stage.press(key, &mut self.eye, &mut |_| true)?;
        (self.sent, self.last) = (None, None);
        let until = stage.now() + self.pace.patience();
        while self.eye.changed().is_empty() && stage.now() < until {
            stage.wait(until)?;
            stage.show(&mut self.eye);
        }
        Ok(!self.eye.changed().is_empty())
    }

    fn item(&self, place: Place) -> Option<Rect> {
        self.atlas.page(place.page)?.regions()[place.view].as_ref().map(|r| r.rect)
    }

    fn along(&self, tapped: (Place, (i32, i32)), here: Place) -> Option<Key> {
        turn::along(&self.atlas, tapped, here, self.lit(here))
    }

    /// What has the colour of the highlight, where the page does not tell which item it is on.
    fn lit(&self, here: Place) -> Option<Rect> {
        if self.item(here).is_some() { None } else { self.glow.only(&self.eye) }
    }

    fn is_unseen(&self, here: Place, at: (i32, i32)) -> bool {
        self.eye.shows_one_item() && self.atlas.page(here.page).is_some_and(|p| aim::is_encircled(p, at))
    }

    fn is_understood(&self, here: Place) -> bool {
        self.atlas.page(here.page).is_some_and(|p| p.known() > 1 || p.views()[here.view].given.is_some())
    }

    fn is_bare(&self, here: Place, at: (i32, i32)) -> bool {
        self.atlas.page(here.page).is_some_and(|p| aim::is_bare(&self.eye, p, at))
    }

    fn nothing(&self, here: Place) -> Outcome {
        if self.is_understood(here) { Outcome::Nothing } else { Outcome::Unsure }
    }

    fn remaining(&self, here: Place, tap: (i32, i32)) -> i32 {
        let region = self.atlas.page(here.page).and_then(|p| p.regions()[here.view].as_ref());
        region.map_or(i32::MAX, |r| aim::distance(tap, r.rect))
    }

    /// Wait for the plane to rest and find out what it shows.
    fn settle(&mut self, stage: &mut dyn Stage) -> Result<Place, Cancelled> {
        stage.show(&mut self.eye);
        let start = stage.now();
        if let Some(place) = self.atlas.find(&self.eye) {
            self.attribute(start, place);
            return Ok(place);
        }
        self.eye.begin();
        let mut last = start;
        let quiet = self.pace.quiet().max(QUIET);
        let is_lively = self.atlas.pages().any(|p| p.lively);
        while stage.now() < last + quiet && stage.now() < start + self.restless(is_lively).max(quiet * 2) {
            stage.wait(last + quiet)?;
            let seen = self.eye.changed().len();
            stage.show(&mut self.eye);
            if self.eye.changed().len() > seen || self.changed_at() > last {
                last = stage.now();
            }
        }
        let place = match self.atlas.find(&self.eye) {
            Some(place) => place,
            None => match self.correct(start) {
                Some(place) => place,
                None if self.last.is_some() => self.atlas.turn(&self.eye),
                None => self.atlas.arrive(&self.eye),
            },
        };
        self.attribute(start, place);
        if stage.now() < last + quiet {
            let seen = motion::sort(&self.eye, stage.now(), &|_| false);
            self.note_motion(place, &seen);
        }
        Ok(place)
    }

    fn is_recent(&self, last: &Last, now: u64) -> bool {
        now < last.at + self.pace.patience().max(OPENS)
    }

    /// Take an unexpected look for the late effect of the step before.
    fn correct(&mut self, now: u64) -> Option<Place> {
        let last = self.last.take()?;
        if !self.is_recent(&last, now) {
            return None;
        }
        let page = self.atlas.page_mut(last.place.page)?;
        if page.strays(&self.eye).is_none() || page.is_replaced(last.place.view, &self.eye) {
            self.last = Some(last);
            return None;
        }
        if last.place != last.from {
            // Otherwise it may just as well be something that moves by itself.
            if page.views()[last.place.view].partial {
                self.pace.surprised(now - last.at + self.pace.quiet());
            }
            page.amend(last.place.view, &self.eye);
            return Some(last.place);
        }
        let to = Place { page: page.id, view: page.add(&self.eye) };
        self.atlas.learn(last.from, last.key, Step::To(to, None));
        self.pace.reacted(last.key, now - last.at + self.pace.patience());
        Some(to)
    }

    /// If the key before opened another page after a while, that is where it leads.
    fn attribute(&mut self, now: u64, place: Place) {
        let Some(last) = self.last.take_if(|l| l.place.page != place.page) else { return };
        if self.is_recent(&last, now) {
            self.atlas.learn(last.from, last.key, Step::To(place, None));
            if last.place != last.from {
                self.atlas.forget(last.place);
                self.entered.take_if(|item| *item == last.place);
            }
        } else {
            self.last = Some(last);
        }
    }

    fn changed_at(&self) -> u64 {
        self.eye.changed().iter().map(|t| self.eye.history(*t).1).max().unwrap_or(0)
    }

    fn note_motion(&mut self, place: Place, seen: &Motion) {
        let Some(page) = self.atlas.page_mut(place.page) else { return };
        page.crossed |= page.lively && page.is_new_to(place.view, &seen.passing);
        page.lively = true;
        page.flickers(place.view, &seen.passing, &seen.pulse);
        page.refresh();
    }

    fn step(
        &mut self,
        stage: &mut dyn Stage,
        here: Place,
        key: Key,
    ) -> Result<Place, Cancelled> {
        stage.show(&mut self.eye);
        let before = self.eye.pixels().to_vec();
        self.eye.begin();
        stage.press(key, &mut self.eye, &mut |_| true)?;
        self.sent = Some(Sent { key, from: here, at: stage.now(), before });
        self.watch(stage)
    }

    /// See what comes of the arrow pressed last.
    fn watch(&mut self, stage: &mut dyn Stage) -> Result<Place, Cancelled> {
        let Some(&Sent { key, from: here, at: pressed, .. }) = self.sent.as_ref() else { return self.settle(stage) };
        let known = self
            .atlas
            .page(here.page)
            .and_then(|p| p.views()[here.view].steps[key.index()]);
        let is_lively = self.atlas.page(here.page).is_some_and(|p| p.lively);
        let unruly = self.atlas.page(here.page).is_some_and(|p| p.crossed || p.pulses(here.view));
        let patience = if self.is_untried(here, key) { self.pace.patience().max(OPENS) } else { self.pace.patience() };
        // What keeps moving elsewhere too leaves only the clock to tell when a key had its effect.
        let watched = self.pace.usual().filter(|_| unruly).map(|t| pressed + t + LIVELY);
        let mut first: Option<u64> = None;
        let mut last = pressed;
        let mut busy = None;
        let rested = loop {
            if let Some(Step::To(to, _)) = known {
                if first.is_some() && self.atlas.shows(to, &self.eye) && !self.is_missing(to) {
                    self.last = None;
                    self.sent = None;
                    return Ok(to);
                }
            }
            let now = stage.now();
            // A highlight that pulses never leaves for good.
            let is_due = first.is_some() && now >= last + self.quiet(here, key);
            let is_opening = first.is_none_or(|f| now < f + OPENS) && (self.only_left(here) || is_due && self.is_unlit(here));
            let quiet = if is_opening { OPENS.max(self.pace.quiet()) } else { self.quiet(here, key) };
            let restless = self.restless(is_lively).max(quiet * 3);
            if first.is_some() && !is_opening {
                busy = busy.or(Some(now));
            }
            match first {
                _ if watched.is_some_and(|t| now >= t) => break false,
                None if now >= pressed + patience => break true,
                Some(_) if watched.is_none() && now >= last + quiet => break true,
                Some(_) if busy.is_some_and(|b| now >= b + restless) => break false,
                _ => {}
            }
            let until = match (first, busy) {
                (None, _) => pressed + patience,
                (_, None) => last + quiet,
                (_, Some(b)) => (last + quiet).min(b + restless),
            };
            stage.wait(watched.unwrap_or(until))?;
            stage.show(&mut self.eye);
            if let Some(at) = self.last_change(here) {
                if first.is_some() && at > last {
                    self.pace.paused(at - last);
                }
                first = first.or(Some(at));
                last = last.max(at);
            }
        };
        let before = self.sent.take().map(|s| s.before).unwrap_or_default();
        let page = self.atlas.page(here.page);
        let pulsed = |t: u32| page.is_some_and(|p| p.views()[here.view].pulse.contains(&t));
        let motion = (!rested).then(|| motion::sort(&self.eye, stage.now(), &pulsed));
        let calm = motion.as_ref().map(|m| self.calm(here, m));
        if let Some(m) = &motion {
            first = m.settled;
        }
        let is_partial = self.is_partial(here);
        let eye = calm.as_ref().unwrap_or(&self.eye);
        let arrived = if first.is_none() { Some(here) } else { self.atlas.find(eye) };
        self.last = None;
        let (to, shift) = match arrived {
            Some(to) => (to, self.known_shift(here, key, to, &before)),
            None => {
                let (place, shift) = self.atlas.follow(here, key, &before, eye);
                self.atlas.set_partial(place, is_partial);
                self.last = Some(Last { at: stage.now(), from: here, key, place });
                (place, shift)
            }
        };
        if to == here {
            self.last = Some(Last { at: stage.now(), from: here, key, place: here });
            self.pace.ignored(key);
            self.ignored = Some(pressed);
            self.atlas.learn(here, key, Step::Stuck);
        } else {
            self.ignored = None;
            self.pace.reacted(key, first.unwrap_or(pressed).saturating_sub(pressed));
            self.atlas.learn(here, key, Step::To(to, shift));
            if to.page != here.page && shift.is_none() {
                self.pace.left_page(key);
            }
            self.atlas.note_opening(here, to.page, &self.eye);
            let (from, came) = (self.item(here), self.item(to));
            if let (true, Some(from), Some(came)) = (to.page == here.page, from, came) {
                self.glow.learn(&before, &self.eye, from, came);
            } else if to.page == here.page {
                self.name_items(&before, (here, from), (to, came));
            }
            if let (Some(from), None, false) = (from, self.item(to), plan::is_same(&self.atlas, here, to)) {
                self.name_turned(&before, from, to);
            }
        }
        // A page may fade in or slide in; if it really keeps moving, the next key will tell.
        if let Some(m) = motion.as_ref().filter(|_| to.page == here.page) {
            self.note_motion(to, m);
            // What passed was already there, or not yet, when the view before was recorded.
            self.note_motion(here, &Motion { passing: m.passing.clone(), pulse: Vec::new(), settled: None });
        }
        Ok(to)
    }

    /// Whether nothing is known yet of what an arrow does on a page. It may open something, which
    /// takes longer than moving a highlight.
    fn is_untried(&self, here: Place, key: Key) -> bool {
        let page = self.atlas.page(here.page);
        page.is_some_and(|p| p.views().iter().all(|v| v.steps[key.index()].is_none()))
    }

    /// The plane without what only passes by.
    fn calm(&self, here: Place, motion: &Motion) -> Eye {
        let page = self.atlas.page(here.page);
        self.eye.with(motion.passing.iter().filter_map(|t| Some((*t, page?.cell(here.view, *t)))))
    }

    /// A list that scrolls back shows an old page again; how far it moved still matters.
    fn known_shift(&self, from: Place, key: Key, to: Place, before: &[i32]) -> Option<scroll::Shift> {
        if from.page == to.page {
            return None;
        }
        let moved: Vec<u32> = self.eye.changed().to_vec();
        let area = boxes::group(moved, self.eye.cols(), (boxes::JOIN, boxes::JOIN))
            .into_iter()
            .max_by_key(|g| g.tiles.len())?
            .rect;
        scroll::detect(before, &self.eye, area, key)
    }

    /// The tiles that changed since the key, other than by known decorations.
    fn moved<'a>(&'a self, here: Place, page: &'a Page) -> impl Iterator<Item = u32> + 'a {
        let changed = self.eye.changed().iter().copied();
        changed
            .filter(move |t| !page.is_noise(*t) && self.eye.cell(*t) != page.cell(here.view, *t))
            .filter(move |t| !page.is_restless(here.view, *t))
    }

    fn last_change(&self, here: Place) -> Option<u64> {
        let page = self.atlas.page(here.page)?;
        self.moved(here, page).map(|t| self.eye.history(t).1).max()
    }

    /// How long painting must pause before what came of a key counts as finished.
    fn quiet(&self, here: Place, key: Key) -> u64 {
        let least = if self.is_partial(here) {
            let least = if self.is_closing(here) {
                self.pace.usual().map_or(2 * OPENS, |t| (2 * REST * t).clamp(PARTIAL, 2 * OPENS))
            } else if self.lacks_usual(here) {
                self.slack
            } else {
                PARTIAL
            };
            self.pace.usual().map_or(OPENS, |t| least.max(REST * t))
        } else if self.may_have_left(here) {
            LINGERS
        } else if self.is_wide() || self.is_astray(here, key) {
            // Other pages are painted less swiftly than a highlight moves.
            QUIET
        } else {
            0
        };
        self.pace.quiet().max(least)
    }

    /// How long to watch something move before taking it for a decoration.
    fn restless(&self, is_lively: bool) -> u64 {
        if is_lively || !self.is_wide() { RESTLESS } else { SLIDES }
    }

    /// Whether more changed than an item or two.
    fn is_wide(&self) -> bool {
        self.eye.changed().len() * 40 > self.eye.cells().len()
    }

    /// Whether nothing changed where an arrow points to from the highlight, or it is not known where
    /// that is. The highlight may have gone round, or this may be the beginning of a new page.
    fn is_astray(&self, here: Place, key: Key) -> bool {
        let Some(page) = self.atlas.page(here.page) else { return true };
        let Some(region) = &page.regions()[here.view] else { return true };
        let is_ahead = |t: u32| aim::points_at(region.rect, key.direction(), boxes::centre(boxes::tile_rect(t, self.eye.cols())));
        !self.moved(here, page).any(is_ahead)
    }

    /// Whether more was taken away than drawn, as when a repaint begins by clearing the place.
    fn is_partial(&self, here: Place) -> bool {
        let (mut gone, mut drawn) = (0, 0);
        let Some(page) = self.atlas.page(here.page) else { return false };
        for t in self.moved(here, page) {
            match (has_edge(page.cell(here.view, t)), has_edge(self.eye.cell(t))) {
                (true, false) => gone += 1,
                (false, true) => drawn += 1,
                _ => {}
            }
        }
        gone > drawn * 2 + SPECKS
    }

    /// Whether all of a panel is gone, or not drawn again yet.
    fn is_closing(&self, here: Place) -> bool {
        let Some(page) = self.atlas.page(here.page) else { return false };
        page.is_uncovered(here.view, &self.eye, &self.moved(here, page).collect::<Vec<_>>())
    }

    /// Whether something is gone that most views of the page show, and not just the one before.
    fn lacks_usual(&self, here: Place) -> bool {
        let Some(page) = self.atlas.page(here.page) else { return false };
        let is_gone = |t: &u32| !has_edge(self.eye.cell(*t)) && page.is_usual(*t);
        self.moved(here, page).filter(is_gone).count() > PART
    }

    /// Whether a good part of what a place shows is not there yet.
    fn is_missing(&self, place: Place) -> bool {
        let Some(page) = self.atlas.page(place.page) else { return false };
        let is_gone = |t: &u32| has_edge(page.cell(place.view, *t)) && !has_edge(self.eye.cell(*t));
        self.eye.changed().iter().filter(|t| !page.is_restless(place.view, **t) && is_gone(t)).count() > PART
    }

    /// Whether the highlight left its item and did not appear elsewhere, as when the key opens a
    /// page that takes a while to load.
    fn only_left(&self, here: Place) -> bool {
        let Some(page) = self.atlas.page(here.page) else { return false };
        let rect = match &page.regions()[here.view] {
            Some(region) => (!region.tiles.is_empty()).then_some(region.rect),
            None => region::guess(page, here.view).map(|(rect, _)| rect),
        };
        let Some(rect) = rect else { return false };
        let mut moved = self.moved(here, page).peekable();
        moved.peek().is_some() && moved.all(|t| rect.contains(boxes::tile_rect(t, self.eye.cols())))
    }

    /// Whether nothing has the colour of the highlight any more since the key before.
    fn is_unlit(&self, here: Place) -> bool {
        let is_crossed = self.atlas.page(here.page).is_some_and(|p| p.crossed);
        !is_crossed && self.sent.as_ref().is_some_and(|s| !s.before.is_empty() && self.glow.is_gone(&s.before, &self.eye))
    }

    /// Whether only one thing changed, which may be the highlight that left or the one that came: it is
    /// not known where it was.
    fn may_have_left(&self, here: Place) -> bool {
        let Some(page) = self.atlas.page(here.page).filter(|p| p.regions()[here.view].is_none()) else { return false };
        boxes::group(self.moved(here, page).collect(), self.eye.cols(), (boxes::JOIN, boxes::JOIN)).len() == 1
    }

    fn is_proven(&self, here: Place) -> bool {
        self.atlas.page(here.page).is_none_or(|p| !p.crossed || p.views()[here.view].proven)
    }

    /// Where decorations cross the menu one of them may have been taken for the highlight. That
    /// shows when the highlight goes away and comes back: only the item itself follows.
    fn prove(&mut self, stage: &mut dyn Stage, here: Place, key: Key) -> Result<Place, Cancelled> {
        let went = self.step(stage, here, key)?;
        let region = self.atlas.page(here.page).and_then(|p| p.regions()[here.view].as_ref());
        let gone = region.is_some_and(|r| r.is_unlit(&self.eye));
        let back = plan::leads(&self.atlas, went, here).unwrap_or(key.reverse());
        let came = self.step(stage, went, back)?;
        // Ending up elsewhere proves nothing either way.
        if went != here && came == here {
            let proven = gone && self.atlas.shows(here, &self.eye);
            if let Some(page) = self.atlas.page_mut(here.page) {
                page.prove(here.view, proven);
            }
        }
        Ok(came)
    }

    /// Press ENTER if the highlight is where it is thought to be.
    fn select(&mut self, stage: &mut dyn Stage, here: Place) -> Result<bool, Cancelled> {
        // A key that seemed to do nothing may still be waiting, and ENTER would come after it. Where
        // there is one item only, it has nowhere to go.
        let is_lone = self.atlas.page(here.page).is_some_and(|p| p.is_lone() && p.views()[here.view].given.is_some());
        while let Some(until) = self.ignored.filter(|_| !is_lone).map(|at| at + 2 * self.pace.patience()).filter(|t| stage.now() < *t) {
            stage.wait(until)?;
            stage.show(&mut self.eye);
            if !self.atlas.shows(here, &self.eye) {
                return Ok(false);
            }
        }
        let atlas = &self.atlas;
        self.eye.begin();
        let pressed = stage.press(Key::Enter, &mut self.eye, &mut |eye| atlas.shows(here, eye))?;
        if pressed {
            self.last = None;
        }
        self.entered = pressed.then_some(here);
        self.sent = pressed.then(|| Sent { key: Key::Enter, from: here, at: stage.now(), before: Vec::new() });
        Ok(pressed)
    }

    fn restore(
        &mut self,
        stage: &mut dyn Stage,
        mut here: Place,
        origin: Place,
        mut trail: Vec<Key>,
    ) -> Result<Place, Cancelled> {
        for _ in 0..trail.len() + DEAD as usize {
            if here == origin {
                break;
            }
            let back = trail.pop().map(Key::reverse);
            let Some(key) = plan::towards(&self.atlas, here, origin).or(back) else { break };
            here = self.step(stage, here, key)?;
        }
        Ok(here)
    }
}
