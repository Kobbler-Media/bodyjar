//! A small set of disjoint dirty rectangles.

use super::geom::Rect;

const CAP: usize = 16;

/// Disjoint rectangles covering everything added, at most sixteen of them.
#[derive(Clone, Debug, Default)]
pub struct Region {
    rects: Vec<Rect>,
}

impl Region {
    pub fn new() -> Region {
        Region::default()
    }

    /// Adds a rectangle, merging it with any it overlaps or shares an edge with.
    pub fn add(&mut self, rect: Rect) {
        if rect.is_empty() {
            return;
        }
        self.absorb(rect);
        while self.rects.len() > CAP {
            let (i, j) = self.cheapest_pair();
            let b = self.rects.swap_remove(j);
            let a = self.rects.swap_remove(i);
            self.absorb(a.union(b));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.rects.is_empty()
    }

    pub fn bounds(&self) -> Rect {
        self.rects.iter().fold(Rect::default(), |a, &b| a.union(b))
    }

    /// In no particular order.
    pub fn rects(&self) -> &[Rect] {
        &self.rects
    }

    pub fn take(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.rects)
    }

    pub fn clear(&mut self) {
        self.rects.clear();
    }

    fn absorb(&mut self, mut rect: Rect) {
        while let Some(i) = self.rects.iter().position(|&r| touches(r, rect)) {
            rect = rect.union(self.rects.swap_remove(i));
        }
        self.rects.push(rect);
    }

    /// Indices `(i, j)`, `i < j`, of the pair whose union adds least area.
    fn cheapest_pair(&self) -> (usize, usize) {
        let mut best = (0, 1);
        let mut least = i64::MAX;
        for (j, &b) in self.rects.iter().enumerate() {
            for (i, &a) in self.rects[..j].iter().enumerate() {
                let waste = area(a.union(b)) - area(a) - area(b);
                if waste < least {
                    (best, least) = ((i, j), waste);
                }
            }
        }
        best
    }
}

fn area(r: Rect) -> i64 {
    i64::from(r.width()) * i64::from(r.height())
}

/// Overlapping, or sharing part of an edge (a shared corner is not enough).
fn touches(a: Rect, b: Rect) -> bool {
    let (x0, x1) = (a.x0.max(b.x0), a.x1.min(b.x1));
    let (y0, y1) = (a.y0.max(b.y0), a.y1.min(b.y1));
    x0 <= x1 && y0 <= y1 && (x0 < x1 || y0 < y1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: fn(i32, i32, i32, i32) -> Rect = Rect::new;

    #[test]
    fn merging() {
        let cases: [(&str, &[Rect], &[Rect]); 6] = [
            ("empty", &[R(3, 3, 3, 9)], &[]),
            ("overlap", &[R(0, 0, 4, 4), R(2, 2, 6, 6)], &[R(0, 0, 6, 6)]),
            ("edge", &[R(0, 0, 2, 2), R(2, 0, 4, 2)], &[R(0, 0, 4, 2)]),
            (
                "corner",
                &[R(0, 0, 2, 2), R(2, 2, 4, 4)],
                &[R(0, 0, 2, 2), R(2, 2, 4, 4)],
            ),
            (
                "apart",
                &[R(0, 0, 1, 1), R(5, 5, 6, 6)],
                &[R(0, 0, 1, 1), R(5, 5, 6, 6)],
            ),
            (
                "bridge",
                &[R(0, 0, 2, 2), R(4, 0, 6, 2), R(1, 0, 5, 1)],
                &[R(0, 0, 6, 2)],
            ),
        ];
        for (name, adds, want) in cases {
            let mut region = Region::new();
            adds.iter().for_each(|&r| region.add(r));
            assert_eq!(region.rects(), want, "{name}");
            assert_eq!(region.is_empty(), want.is_empty(), "{name}");
        }
    }

    #[test]
    fn over_the_cap_the_cheapest_pair_merges() {
        let mut region = Region::new();
        for i in 0..16 {
            region.add(Rect::xywh(i * 100, 0, 10, 10));
        }
        assert_eq!(region.rects().len(), 16);
        region.add(Rect::xywh(712, 0, 10, 10));
        assert_eq!(region.rects().len(), 16);
        assert!(region.rects().contains(&R(700, 0, 722, 10)));
        assert_eq!(region.bounds(), R(0, 0, 1510, 10));
    }

    #[test]
    fn take_and_clear_empty_it() {
        let mut region = Region::new();
        region.add(R(i32::MIN, i32::MIN, i32::MAX, i32::MAX));
        assert_eq!(region.take().len(), 1);
        assert!(region.is_empty() && region.bounds().is_empty());
        region.add(R(0, 0, 1, 1));
        region.clear();
        assert!(region.is_empty());
    }
}
