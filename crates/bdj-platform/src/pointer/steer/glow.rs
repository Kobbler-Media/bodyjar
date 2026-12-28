//! The colours of a disc's highlight.
//!
//! On a page with a single item no arrow moves the highlight, so nothing shows where it is. If it has
//! a colour there that marked it on other pages, and nothing else has, that tells.

use std::collections::{HashMap, HashSet};

use crate::awt2d::geom::Rect;

use super::boxes::{group, JOIN};
use super::eye::{Eye, TILE};

/// How many pixels of a colour an item has at least when it is part of the highlight.
const ENOUGH: usize = 24;
/// How far a highlight may reach beyond the box of its item.
pub const RIM: i32 = 8;

#[derive(Default)]
pub struct Glow {
    colours: Vec<i32>,
}

impl Glow {
    /// Remember a colour that left one item with the highlight and came to another.
    pub fn learn(&mut self, before: &[i32], eye: &Eye, from: Rect, to: Rect) {
        let (had, dark) = (count(before, eye, from), count(before, eye, to));
        let is_opaque = |p: i32| p as u32 >> 24 == 0xFF;
        let came = count(eye.pixels(), eye, to).into_iter();
        let came = came.filter(|(p, n)| *n >= ENOUGH && is_opaque(*p) && had.contains_key(p) && !dark.contains_key(p));
        if let Some((colour, _)) = came.max_by_key(|(p, n)| (*n, *p)).filter(|(p, _)| !self.colours.contains(p)) {
            self.colours.push(colour);
        }
    }

    /// The one thing on the plane that has such a colour.
    pub fn only(&self, eye: &Eye) -> Option<Rect> {
        self.only_in(eye.pixels(), eye)
    }

    /// The two items a highlight left and came to, if nothing else had such a colour before and has now.
    pub fn moved(&self, before: &[i32], eye: &Eye) -> Option<(Rect, Rect)> {
        self.both(before, eye).filter(|(from, to)| from.intersect(*to).is_empty())
    }

    /// The one thing that had such a colour before, and the one that has it now.
    pub fn both(&self, before: &[i32], eye: &Eye) -> Option<(Rect, Rect)> {
        Some((self.only_in(before, eye)?, self.only(eye)?))
    }

    /// Whether one thing had such a colour before, and nothing has now.
    pub fn is_gone(&self, before: &[i32], eye: &Eye) -> bool {
        self.lit(eye.pixels(), eye).is_empty() && self.only_in(before, eye).is_some()
    }

    fn only_in(&self, pixels: &[i32], eye: &Eye) -> Option<Rect> {
        // The words of a text may be far apart.
        self.lit(pixels, eye).into_iter().reduce(Rect::union).filter(|r| eye.is_item(*r))
    }

    /// Everything that has such a colour and is no larger than an item.
    fn lit(&self, pixels: &[i32], eye: &Eye) -> Vec<Rect> {
        if self.colours.is_empty() {
            return Vec::new();
        }
        let mut lit = HashSet::new();
        for (y, row) in (0..).zip(pixels.chunks(eye.bounds().width() as usize)) {
            let mut from = 0;
            for run in row.chunk_by(|a, b| a == b) {
                let x = from;
                from += run.len();
                // Lines and the frame of a page may have the same colour.
                if self.colours.contains(&run[0]) && eye.is_item(Rect::xywh(x as i32, y, run.len() as i32, 1)) {
                    lit.extend((x as i32 / TILE..=(from as i32 - 1) / TILE).map(|tx| (y / TILE * eye.cols() + tx) as u32));
                }
            }
        }
        let small = group(lit.into_iter().collect(), eye.cols(), (0, 0)).into_iter().filter(|g| eye.is_item(g.rect));
        group(small.flat_map(|g| g.tiles).collect(), eye.cols(), (JOIN, JOIN)).into_iter().map(|g| g.rect).collect()
    }
}

fn around(eye: &Eye, item: Rect) -> Rect {
    Rect::new(item.x0 - RIM, item.y0 - RIM, item.x1 + RIM, item.y1 + RIM).intersect(eye.bounds())
}

/// How often each colour is in and around the box of an item.
fn count(pixels: &[i32], eye: &Eye, item: Rect) -> HashMap<i32, usize> {
    let r = around(eye, item);
    let mut found = HashMap::new();
    for y in r.y0..r.y1 {
        let row = (y * eye.bounds().width()) as usize;
        for p in &pixels[row + r.x0 as usize..row + r.x1 as usize] {
            *found.entry(*p).or_default() += 1;
        }
    }
    found
}
