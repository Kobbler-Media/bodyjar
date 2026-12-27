//! What is on the plane, tile by tile.

use crate::awt2d::geom::Rect;

use super::boxes::{group, tile_rect};

/// The tile size in pixels: fine enough to keep two list rows apart.
pub const TILE: i32 = 4;

/// The luminance or alpha step between two pixels that counts as an edge of something drawn,
/// rather than of a background texture.
pub const CONTRAST: i32 = 48;

/// Letters and words of one item are this close to each other at least.
const APART: i32 = 16;

/// What one tile shows: a hash of its pixels, whose lowest bit tells whether it holds an edge.
pub type Cell = u32;

pub fn has_edge(cell: Cell) -> bool {
    cell & 1 != 0
}

#[derive(Clone, Copy, Default)]
struct Mark {
    first: u64,
    last: u64,
    times: u16,
}

#[derive(Clone)]
/// A copy of the plane that knows which tiles changed since [`Eye::begin`].
pub struct Eye {
    width: i32,
    height: i32,
    cols: i32,
    pixels: Vec<i32>,
    cells: Vec<Cell>,
    marks: Vec<Mark>,
    changed: Vec<u32>,
}

impl Eye {
    /// A transparent plane.
    pub fn new(width: i32, height: i32) -> Eye {
        let cols = (width + TILE - 1) / TILE;
        let rows = (height + TILE - 1) / TILE;
        let tiles = (cols * rows) as usize;
        Eye {
            width,
            height,
            cols,
            pixels: vec![0; (width * height) as usize],
            cells: vec![hash(&[0; 16]); tiles],
            marks: vec![Mark::default(); tiles],
            changed: Vec::new(),
        }
    }

    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    /// The pixels as last seen.
    pub fn pixels(&self) -> &[i32] {
        &self.pixels
    }

    pub fn row(&self, y: i32) -> &[i32] {
        let at = (y * self.width) as usize;
        &self.pixels[at..at + self.width as usize]
    }

    /// Whether something is as small as an item rather than a whole page.
    pub fn is_item(&self, r: Rect) -> bool {
        r.width() * 2 < self.width && r.height() * 5 < self.height
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn cell(&self, tile: u32) -> Cell {
        self.cells[tile as usize]
    }

    pub fn cols(&self) -> i32 {
        self.cols
    }

    pub fn begin(&mut self) {
        for t in self.changed.drain(..) {
            self.marks[t as usize] = Mark::default();
        }
    }

    /// The tiles that changed since [`Eye::begin`], whatever they show now.
    pub fn changed(&self) -> &[u32] {
        &self.changed
    }

    /// When a tile first and last changed, and how often.
    pub fn history(&self, tile: u32) -> (u64, u64, u16) {
        let m = self.marks[tile as usize];
        (m.first, m.last, m.times)
    }

    pub fn look(&mut self, plane: &[i32], painted: &[Rect], now: u64) {
        for r in painted {
            let r = r.intersect(self.bounds());
            if r.is_empty() {
                continue;
            }
            let (tx0, tx1) = (r.x0 / TILE, (r.x1 + TILE - 1) / TILE);
            for ty in r.y0 / TILE..(r.y1 + TILE - 1) / TILE {
                if self.row_differs(plane, ty, tx0 * TILE, (tx1 * TILE).min(self.width)) {
                    for tx in tx0..tx1 {
                        self.refresh(plane, tx, ty, now);
                    }
                }
            }
        }
    }

    fn row_differs(&self, plane: &[i32], ty: i32, x0: i32, x1: i32) -> bool {
        (ty * TILE..((ty + 1) * TILE).min(self.height)).any(|y| {
            let at = (y * self.width) as usize;
            let span = at + x0 as usize..at + x1 as usize;
            plane[span.clone()] != self.pixels[span]
        })
    }

    fn refresh(&mut self, plane: &[i32], tx: i32, ty: i32, now: u64) {
        let (x0, x1) = (tx * TILE, ((tx + 1) * TILE).min(self.width));
        let mut px = [0i32; 16];
        let mut differs = false;
        for (i, y) in (ty * TILE..((ty + 1) * TILE).min(self.height)).enumerate() {
            let at = (y * self.width) as usize;
            let span = at + x0 as usize..at + x1 as usize;
            differs |= plane[span.clone()] != self.pixels[span.clone()];
            px[i * 4..i * 4 + span.len()].copy_from_slice(&plane[span.clone()]);
            self.pixels[span.clone()].copy_from_slice(&plane[span]);
        }
        if !differs {
            return;
        }
        let tile = (ty * self.cols + tx) as usize;
        self.cells[tile] = hash(&px);
        let m = &mut self.marks[tile];
        if m.times == 0 {
            m.first = now;
            self.changed.push(tile as u32);
        }
        m.last = now;
        m.times = m.times.saturating_add(1);
    }

    /// The same plane with other looks for some of its tiles.
    pub fn with(&self, looks: impl Iterator<Item = (u32, Cell)>) -> Eye {
        let mut out = self.clone();
        for (tile, cell) in looks {
            out.cells[tile as usize] = cell;
        }
        out
    }

    pub fn is_drawn(&self, area: Rect) -> bool {
        let a = area.intersect(self.bounds());
        (a.y0..a.y1).any(|y| {
            let at = (y * self.width) as usize;
            self.pixels[at + a.x0 as usize..at + a.x1 as usize].iter().any(|p| (*p as u32) >> 24 != 0)
        })
    }

    /// Whether nothing but one thing of an item's size is drawn. That may be the highlight of a menu
    /// that is part of the film otherwise.
    pub fn shows_one_item(&self) -> bool {
        let tiles = (0..self.cells.len() as u32).filter(|t| self.is_drawn(tile_rect(*t, self.cols))).collect();
        match group(tiles, self.cols, (APART, APART)).as_slice() {
            [one] => self.is_item(one.rect),
            _ => false,
        }
    }

    pub fn tile_at(&self, x: i32, y: i32) -> Option<u32> {
        (x >= 0 && y >= 0 && x < self.width && y < self.height)
            .then(|| (y / TILE * self.cols + x / TILE) as u32)
    }

    pub fn edge_at(&self, x: i32, y: i32) -> bool {
        self.tile_at(x, y).is_some_and(|t| has_edge(self.cell(t)))
    }
}

/// A pixel's visible luminance: transparent is as dark as black.
pub fn luma(p: i32) -> i32 {
    let p = p as u32;
    let sum = (p >> 16 & 0xFF) * 77 + (p >> 8 & 0xFF) * 150 + (p & 0xFF) * 29;
    ((sum >> 8) * (p >> 24) / 255) as i32
}

fn hash(px: &[i32; 16]) -> Cell {
    let mut h = 0x811C_9DC5u32;
    for p in px {
        h = (h ^ *p as u32).wrapping_mul(0x9E37_79B1).rotate_left(13);
    }
    h ^= h >> 15;
    let edge = px.iter().any(|p| *p != px[0]) && {
        let span = |f: &dyn Fn(i32) -> i32| {
            let (lo, hi) = px.iter().fold((i32::MAX, 0), |(lo, hi), p| (lo.min(f(*p)), hi.max(f(*p))));
            hi - lo
        };
        span(&luma) >= CONTRAST || span(&|p| (p as u32 >> 24) as i32) >= 2 * CONTRAST
    };
    h & !1 | edge as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_tiles_that_differ_count_as_changed() {
        let mut eye = Eye::new(40, 20);
        let mut plane = vec![0; 800];
        plane[5 * 40 + 9] = -1;
        eye.look(&plane, &[Rect::new(0, 0, 40, 20)], 7);
        assert_eq!(eye.changed(), [12]);
        assert_eq!(eye.history(12), (7, 7, 1));
        assert!(eye.edge_at(9, 5) && !eye.edge_at(0, 0));
        eye.look(&plane, &[Rect::new(0, 0, 40, 20)], 8);
        assert_eq!(eye.history(12), (7, 7, 1));
        eye.begin();
        assert!(eye.changed().is_empty());
        assert!(eye.is_drawn(Rect::new(8, 4, 12, 8)) && !eye.is_drawn(Rect::new(12, 4, 40, 20)));
    }

    #[test]
    fn a_faint_texture_has_no_edges() {
        let mut px = [0xFF80_4020u32 as i32; 16];
        px[3] = 0xFF88_4828u32 as i32;
        assert!(!has_edge(hash(&px)));
        px[3] = -1;
        assert!(has_edge(hash(&px)));
    }
}
