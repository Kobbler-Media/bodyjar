//! Which views of a page show the same apart from the highlight.
//!
//! A row of pictures may turn to the next few while all around it stays. A highlight changes an
//! item's colours, or puts something behind or around it; another picture has its edges elsewhere.

use super::page::Page;

/// What part of the plane may be drawn anew when a highlight moves between small items.
pub const SMALL: usize = 300;

/// Where a view has edges, one bit per tile.
pub struct Edges(Vec<u64>);

impl Edges {
    pub fn new(tiles: usize, has_edge: impl Fn(u32) -> bool) -> Edges {
        let mut bits = vec![0; tiles.div_ceil(64)];
        for t in (0..tiles as u32).filter(|t| has_edge(*t)) {
            bits[t as usize / 64] |= 1 << (t % 64);
        }
        Edges(bits)
    }

    /// In how many tiles this has an edge and another view has none, and the other way round.
    pub fn came_and_went(&self, before: &Edges) -> (u32, u32) {
        let count = |a: &Edges, b: &Edges| a.0.iter().zip(&b.0).map(|(a, b)| (a & !b).count_ones()).sum();
        (count(self, before), count(before, self))
    }
}

/// How much was drawn anew between two views: edges came and others went.
fn redrawn(page: &Page, a: usize, b: usize) -> usize {
    let (ea, eb) = (&page.views()[a].edges.0, &page.views()[b].edges.0);
    let (mut gone, mut new) = (0, 0);
    for (i, (x, y)) in ea.iter().zip(eb).enumerate() {
        let mut differing = x ^ y;
        while differing != 0 {
            let bit = differing.trailing_zeros();
            differing &= differing - 1;
            let tile = i as u32 * 64 + bit;
            if page.is_restless(a, tile) || page.is_restless(b, tile) {
                continue;
            }
            if x >> bit & 1 == 1 { gone += 1 } else { new += 1 }
        }
    }
    gone.min(new)
}

/// For each view a number that it shares with those that show the same.
pub fn sort(page: &Page) -> Vec<usize> {
    let n = page.views().len();
    if n < 3 {
        return vec![0; n];
    }
    let mut apart = vec![0; n * n];
    for a in 0..n {
        for b in 0..a {
            let d = redrawn(page, a, b);
            (apart[a * n + b], apart[b * n + a]) = (d, d);
        }
    }
    // What moving the highlight takes: most views have another one that shows the same.
    let mut nearest: Vec<usize> = (0..n).filter_map(|a| (0..n).filter(|b| *b != a).map(|b| apart[a * n + b]).min()).collect();
    nearest.sort_unstable();
    let most = (page.size() / SMALL).max(2 * nearest[(n - 1) / 2]);
    // An item without a description is like those on either side that have different ones.
    let mut kinds: Vec<usize> = (0..n).collect();
    for a in 0..n {
        for b in 0..a {
            let (from, to) = (kinds[a].max(kinds[b]), kinds[a].min(kinds[b]));
            if from != to && apart[a * n + b] <= most {
                kinds.iter_mut().filter(|k| **k == from).for_each(|k| *k = to);
            }
        }
    }
    kinds
}
