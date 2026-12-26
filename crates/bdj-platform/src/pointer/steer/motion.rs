//! Telling what moves by itself from what a key changed.

use super::boxes::{group, JOIN};
use super::eye::Eye;
use super::pace::QUIET;

/// Changes closer together than this belong to one repaint.
const REPAINT: u64 = 10;
/// A menu that takes the old highlight away first shows the new one within this time.
const SECOND: u64 = 100;
/// How often a tile changes at least while a pulsing highlight is watched.
const PULSES: u16 = 3;
/// How far a decoration spoils what is next to it, in tiles.
const TOUCH: i32 = 2;
/// Fewer tiles than this are no highlight.
const SPECK: usize = 3;

/// What happened on the plane since [`Eye::begin`].
pub struct Motion {
    /// Tiles a decoration passed.
    pub passing: Vec<u32>,
    /// Tiles that never stop changing, as those of a pulsing highlight do.
    pub pulse: Vec<u32>,
    /// When something else changed, if anything did.
    pub settled: Option<u64>,
}

/// Sorts what changed. A key repaints once, or twice when the old highlight goes first.
/// Anything else is a decoration, and so is what touches it.
/// `pulsed` knows the tiles that pulsed before the key.
pub fn sort(eye: &Eye, now: u64, pulsed: &dyn Fn(u32) -> bool) -> Motion {
    let changes = |t: u32| eye.history(t);
    let (once, often): (Vec<u32>, Vec<u32>) =
        eye.changed().iter().partition(|t| changes(**t).1 < changes(**t).0 + REPAINT);
    let (pulse, passing): (Vec<u32>, Vec<u32>) = often.iter().partition(|t| {
        let (_, last, times) = changes(**t);
        times >= PULSES && last + QUIET > now
    });
    // Where the pulse stopped, the highlight went away.
    let (stopped, passing): (Vec<u32>, Vec<u32>) = passing.into_iter().partition(|t| pulsed(*t));
    let went = stopped.iter().map(|t| changes(*t).1).max();
    // A decoration can paint more than the key does, so only what is apart from it tells when.
    let repaints = repaints(eye, &touching(eye, once.clone(), &often).1);
    let (by_key, late): (Vec<u32>, Vec<u32>) = once.into_iter().partition(|t| {
        let at = changes(*t).0;
        repaints.iter().any(|r| at >= *r && at < r + REPAINT)
    });
    let passing = [passing, late].concat();
    let (spoilt, settled) = touching(eye, by_key, &passing);
    let first = settled.iter().map(|t| changes(*t).0).min();
    let is_seen = group(settled, eye.cols(), (JOIN, JOIN)).iter().any(|g| g.tiles.len() >= SPECK);
    Motion {
        passing: [passing, spoilt].concat(),
        pulse,
        settled: first.filter(|_| is_seen).or(went.filter(|_| stopped.len() >= SPECK)),
    }
}

/// Split tiles into those next to one of `others` and the rest.
fn touching(eye: &Eye, tiles: Vec<u32>, others: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let cols = eye.cols();
    let mut marked = vec![false; eye.cells().len()];
    for t in others {
        marked[*t as usize] = true;
    }
    tiles.into_iter().partition(|t| {
        let (x, y) = (*t as i32 % cols, *t as i32 / cols);
        (y - TOUCH..=y + TOUCH).any(|ny| {
            (x - TOUCH..=x + TOUCH).any(|nx| {
                nx >= 0 && nx < cols && ny >= 0 && marked.get((ny * cols + nx) as usize) == Some(&true)
            })
        })
    })
}

/// The moment, or the two moments, at which most of the tiles changed.
fn repaints(eye: &Eye, tiles: &[u32]) -> Vec<u64> {
    let mut times: Vec<u64> = tiles.iter().map(|t| eye.history(*t).0).collect();
    times.sort_unstable();
    let mut groups: Vec<(usize, u64)> = Vec::new();
    for t in times {
        match groups.last_mut() {
            Some((n, at)) if t < *at + REPAINT => *n += 1,
            _ => groups.push((1, t)),
        }
    }
    groups.sort_unstable_by_key(|g| std::cmp::Reverse(g.0));
    let Some((_, main)) = groups.first().copied() else { return Vec::new() };
    groups.truncate(2);
    groups.into_iter().map(|(_, at)| at).filter(|at| at.abs_diff(main) < SECOND).collect()
}
