//! Half-open integer rectangles.

/// A rectangle covering `x0..x1` by `y0..y1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub const fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Rect {
        Rect { x0, y0, x1, y1 }
    }

    /// A rectangle from origin and size, saturating; a non-positive size is empty.
    pub fn xywh(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect::new(x, y, x.saturating_add(w.max(0)), y.saturating_add(h.max(0)))
    }

    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    /// Never negative, saturating.
    pub fn width(&self) -> i32 {
        self.x1.saturating_sub(self.x0).max(0)
    }

    /// Never negative, saturating.
    pub fn height(&self) -> i32 {
        self.y1.saturating_sub(self.y0).max(0)
    }

    /// The common area, or the default rectangle when there is none.
    pub fn intersect(self, other: Rect) -> Rect {
        let r = Rect::new(
            self.x0.max(other.x0),
            self.y0.max(other.y0),
            self.x1.min(other.x1),
            self.y1.min(other.y1),
        );
        if r.is_empty() {
            Rect::default()
        } else {
            r
        }
    }

    /// The bounding box of both; an empty operand is ignored.
    pub fn union(self, other: Rect) -> Rect {
        match (self.is_empty(), other.is_empty()) {
            (true, true) => Rect::default(),
            (true, false) => other,
            (false, true) => self,
            (false, false) => Rect::new(
                self.x0.min(other.x0),
                self.y0.min(other.y0),
                self.x1.max(other.x1),
                self.y1.max(other.y1),
            ),
        }
    }

    /// The rectangle moved by `(dx, dy)`, saturating.
    pub fn translate(self, dx: i32, dy: i32) -> Rect {
        Rect::new(
            self.x0.saturating_add(dx),
            self.y0.saturating_add(dy),
            self.x1.saturating_add(dx),
            self.y1.saturating_add(dy),
        )
    }

    /// Whether `other` lies entirely inside; an empty rectangle always does.
    pub fn contains(&self, other: Rect) -> bool {
        other.is_empty()
            || (self.x0 <= other.x0
                && self.y0 <= other.y0
                && self.x1 >= other.x1
                && self.y1 >= other.y1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: fn(i32, i32, i32, i32) -> Rect = Rect::new;

    #[test]
    fn xywh_saturates_and_empties() {
        for (args, want, empty) in [
            ((1, 2, 3, 4), R(1, 2, 4, 6), false),
            ((1, 2, -3, 4), R(1, 2, 1, 6), true),
            ((1, 2, 0, 0), R(1, 2, 1, 2), true),
            (
                (i32::MAX, 0, i32::MAX, 1),
                R(i32::MAX, 0, i32::MAX, 1),
                true,
            ),
            (
                (i32::MIN, 0, i32::MIN, 1),
                R(i32::MIN, 0, i32::MIN, 1),
                true,
            ),
            ((5, 5, i32::MAX, 1), R(5, 5, i32::MAX, 6), false),
        ] {
            let r = Rect::xywh(args.0, args.1, args.2, args.3);
            assert_eq!((r, r.is_empty()), (want, empty), "{args:?}");
        }
        assert_eq!(R(i32::MIN, 0, i32::MAX, 1).width(), i32::MAX);
        assert_eq!(R(3, 0, 1, -1).height(), 0);
    }

    #[test]
    fn set_operations() {
        let empty = Rect::default();
        for (a, b, both, either) in [
            (R(0, 0, 4, 4), R(2, 2, 6, 6), R(2, 2, 4, 4), R(0, 0, 6, 6)),
            (R(0, 0, 2, 2), R(2, 0, 4, 2), empty, R(0, 0, 4, 2)),
            (R(0, 0, 2, 2), R(9, 9, 9, 12), empty, R(0, 0, 2, 2)),
            (R(5, 5, 5, 5), R(1, 1, 2, 2), empty, R(1, 1, 2, 2)),
        ] {
            assert_eq!((a.intersect(b), a.union(b)), (both, either));
            assert_eq!((b.intersect(a), b.union(a)), (both, either));
        }
    }

    #[test]
    fn translate_and_contains() {
        assert_eq!(R(0, 0, 2, 2).translate(-1, 3), R(-1, 3, 1, 5));
        assert!(R(3, 0, 5, 2).translate(i32::MAX, 0).is_empty());
        assert_eq!(R(-5, 0, 2, 2).translate(i32::MIN, 0).x0, i32::MIN);
        let r = R(0, 0, 4, 4);
        assert!(r.contains(r) && r.contains(R(1, 1, 2, 2)) && r.contains(R(9, 9, 9, 9)));
        assert!(!r.contains(R(1, 1, 5, 2)));
    }
}
