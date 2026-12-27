//! Recognising that a list scrolled, and where its highlight is now.
//!
//! Only edges are compared: the content of a list moves, the texture behind it does not.

use crate::awt2d::geom::Rect;

use super::boxes::{group, Group};
use super::eye::{luma, Eye, CONTRAST, TILE};
use super::key::Key;

/// How far the frame around an item, or a marker beside it, may lie outside of its text.
const FRAME: i32 = 8;
const BESIDE: i32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tap {
    pub at: (i32, i32),
    /// Whether it scrolled out of the list.
    pub hidden: bool,
}

/// A list that moved as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shift {
    pub area: Rect,
    pub by: (i32, i32),
}

impl Shift {
    /// Where a point of the content went.
    pub fn follow(&self, tap: Tap) -> Tap {
        let on = |(x, y): (i32, i32)| self.area.contains(Rect::xywh(x, y, 1, 1));
        if !tap.hidden && !on(tap.at) {
            return tap;
        }
        let at = (tap.at.0 + self.by.0, tap.at.1 + self.by.1);
        Tap { at, hidden: !on(at) }
    }
}

struct Lines {
    bits: Vec<u64>,
    words: usize,
    ones: Vec<u32>,
}

impl Lines {
    /// One bit per edge, a line per row (or per column) of the area.
    fn read(pixels: &[i32], width: i32, area: Rect, vertical: bool) -> Lines {
        let (lines, len) =
            if vertical { (area.height(), area.width()) } else { (area.width(), area.height()) };
        let words = (len as usize).div_ceil(64);
        let mut bits = vec![0u64; words * lines as usize];
        let mut ones = vec![0; lines as usize];
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let (line, at, nx, ny) = if vertical {
                    (y - area.y0, x - area.x0, x + 1, y)
                } else {
                    (x - area.x0, y - area.y0, x, y + 1)
                };
                if nx >= area.x1 || ny >= area.y1 {
                    continue;
                }
                let (a, b) = (pixels[(y * width + x) as usize], pixels[(ny * width + nx) as usize]);
                if a != b && (luma(a) - luma(b)).abs() >= CONTRAST {
                    bits[line as usize * words + at as usize / 64] |= 1 << (at % 64);
                    ones[line as usize] += 1;
                }
            }
        }
        Lines { bits, words, ones }
    }

    fn line(&self, i: usize) -> &[u64] {
        &self.bits[i * self.words..(i + 1) * self.words]
    }
}

/// How many edges a usual line has. A frame around the highlighted row does not move along and has
/// lines with far more; counting those no more than others keeps it from hiding the scroll.
fn usual(lines: &Lines) -> u32 {
    let mut ones: Vec<u32> = lines.ones.iter().copied().filter(|n| *n > 0).collect();
    ones.sort_unstable();
    ones.get(ones.len() / 2).copied().unwrap_or(0)
}

/// The share of edges that agree when `old` is moved by `d` lines, in thousandths.
fn agreement(old: &Lines, new: &Lines, most: u32, d: i32) -> u32 {
    let n = new.ones.len() as i32;
    let (mut total, mut wrong, mut all) = (0u32, 0u32, 0u32);
    for i in 0..n {
        all += new.ones[i as usize].min(most);
        let j = i - d;
        if j < 0 || j >= n {
            continue;
        }
        let (i, j) = (i as usize, j as usize);
        total += new.ones[i].max(old.ones[j]).min(most);
        let differing: u32 = new.line(i).iter().zip(old.line(j)).map(|(a, b)| (a ^ b).count_ones()).sum();
        wrong += differing.min(most);
    }
    if total == 0 || total * 5 < all * 2 {
        return 0;
    }
    1000 - (wrong * 1000 / total).min(1000)
}

/// How far the content of `area` moved along the axis of `key`, if it scrolled.
pub fn detect(before: &[i32], eye: &Eye, area: Rect, key: Key) -> Option<Shift> {
    // That is the highlight itself, coming round at the other end.
    if eye.shows_one_item() {
        return None;
    }
    let vertical = key.is_vertical();
    let width = eye.bounds().width();
    let old = Lines::read(before, width, area, vertical);
    let new = Lines::read(eye.pixels(), width, area, vertical);
    let reach = new.ones.len() as i32 * 3 / 4;
    let most = usual(&new);
    let still = agreement(&old, &new, most, 0);
    if still >= 970 {
        return None;
    }
    // Content moves against the key.
    let sign = -(key.direction().0 + key.direction().1);
    let (best, d) = (4..=reach).map(|d| (agreement(&old, &new, most, sign * d), sign * d)).max_by_key(|b| b.0)?;
    if best < 850 || best < still + 30 {
        return None;
    }
    Some(Shift { area, by: if vertical { (0, d) } else { (d, 0) } })
}

/// The highlight after a scroll: what is not simply the old content moved is the item that lost
/// the highlight and, further along the key, the one that got it. Returns where they are now.
pub fn highlight(before: &[i32], eye: &Eye, shift: &Shift, key: Key) -> Option<(Rect, Rect)> {
    // A frame that stays where it is while the list moves is not part of what changed.
    let a = shift.area.intersect(shift.area.translate(shift.by.0, shift.by.1));
    let (x, y) = if key.is_vertical() { (BESIDE, FRAME) } else { (FRAME, BESIDE) };
    let wider = Rect::new(a.x0 - x, a.y0 - y, a.x1 + x, a.y1 + y);
    // Both ends of a move have to be on the plane.
    let bounds = eye.bounds().intersect(eye.bounds().translate(shift.by.0, shift.by.1));
    [a, wider].into_iter().find_map(|a| highlight_in(a.intersect(bounds), before, eye, shift, key))
}

fn highlight_in(
    known: Rect,
    before: &[i32],
    eye: &Eye,
    shift: &Shift,
    key: Key,
) -> Option<(Rect, Rect)> {
    let (dx, dy) = shift.by;
    let width = eye.bounds().width();
    let mut odd = Vec::new();
    for ty in known.y0.div_euclid(TILE)..(known.y1 + TILE - 1) / TILE {
        for tx in known.x0.div_euclid(TILE)..(known.x1 + TILE - 1) / TILE {
            let r = Rect::xywh(tx * TILE, ty * TILE, TILE, TILE).intersect(known);
            let differing = (r.y0..r.y1)
                .flat_map(|y| (r.x0..r.x1).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let new = eye.pixels()[(y * width + x) as usize];
                    let old = before[((y - dy) * width + x - dx) as usize];
                    new != old && far(new, old)
                })
                .count();
            if differing >= 2 {
                odd.push((ty * eye.cols() + tx) as u32);
            }
        }
    }
    let groups = group(odd, eye.cols(), (i32::MAX, 0));
    let groups = if key.is_vertical() { groups } else { regroup(groups, eye.cols()) };
    let all = groups.iter().fold(Rect::default(), |a, g| a.union(g.rect));
    let (extent, step) =
        if key.is_vertical() { (all.height(), dy.abs()) } else { (all.width(), dx.abs()) };
    let size = extent - step;
    // A list moves by one item.
    if size < TILE || size * 2 > step * 3 {
        return None;
    }
    let (old, new) = match key {
        Key::Down => (
            Rect::new(all.x0, all.y0, all.x1, all.y0 + size),
            Rect::new(all.x0, all.y1 - size, all.x1, all.y1),
        ),
        Key::Up => (
            Rect::new(all.x0, all.y1 - size, all.x1, all.y1),
            Rect::new(all.x0, all.y0, all.x1, all.y0 + size),
        ),
        Key::Right => (
            Rect::new(all.x0, all.y0, all.x0 + size, all.y1),
            Rect::new(all.x1 - size, all.y0, all.x1, all.y1),
        ),
        _ => (
            Rect::new(all.x1 - size, all.y0, all.x1, all.y1),
            Rect::new(all.x0, all.y0, all.x0 + size, all.y1),
        ),
    };
    let fits = groups.iter().all(|g| near(g.rect, old) || near(g.rect, new) || g.rect == all);
    fits.then_some((old, new))
}

fn regroup(groups: Vec<Group>, cols: i32) -> Vec<Group> {
    group(groups.into_iter().flat_map(|g| g.tiles).collect(), cols, (0, i32::MAX))
}

fn near(part: Rect, whole: Rect) -> bool {
    Rect::new(whole.x0 - TILE, whole.y0 - TILE, whole.x1 + TILE, whole.y1 + TILE).contains(part)
}

fn far(a: i32, b: i32) -> bool {
    (0..4).any(|i| ((a >> (8 * i) & 0xFF) - (b >> (8 * i) & 0xFF)).abs() > CONTRAST)
}
