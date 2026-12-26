//! Plane-space rectangles.

/// A region of the plane that changed.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct DirtyRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl DirtyRect {
    pub const fn full(width: u32, height: u32) -> DirtyRect {
        DirtyRect { x: 0, y: 0, width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// The part inside a `width` × `height` plane, or `None` when nothing is.
    pub fn clip(self, width: u32, height: u32) -> Option<DirtyRect> {
        let clipped = DirtyRect {
            width: self.width.min(width.saturating_sub(self.x)),
            height: self.height.min(height.saturating_sub(self.y)),
            ..self
        };
        (!clipped.is_empty()).then_some(clipped)
    }

    /// The smallest rect covering both; an empty rect contributes nothing.
    pub fn union(self, other: DirtyRect) -> DirtyRect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = self.x.saturating_add(self.width).max(other.x.saturating_add(other.width));
        let bottom = self.y.saturating_add(self.height).max(other.y.saturating_add(other.height));
        DirtyRect { x, y, width: right - x, height: bottom - y }
    }
}
