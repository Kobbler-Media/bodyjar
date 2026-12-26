#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn new(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    pub fn is_empty(&self) -> bool {
        self.w == 0 || self.h == 0
    }

    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x - self.x < self.w && y - self.y < self.h
    }

    pub fn intersect(&self, other: &Rect) -> Rect {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = (self.x + self.w).min(other.x + other.w);
        let bottom = (self.y + self.h).min(other.y + other.h);
        Rect::new(x, y, right.saturating_sub(x), bottom.saturating_sub(y))
    }

    fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = (self.x + self.w).max(other.x + other.w);
        let bottom = (self.y + self.h).max(other.y + other.h);
        Rect::new(x, y, right - x, bottom - y)
    }
}

/// The menu overlay at the disc's graphics size, as `0xAARRGGBB` with straight alpha. A host that
/// blends premultiplied pixels must multiply them itself. Fully transparent pixels are always 0.
#[derive(Clone, Debug, Default)]
pub struct Canvas {
    width: u32,
    height: u32,
    pixels: Vec<u32>,
    dirty: Vec<Rect>,
}

impl Canvas {
    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Row-major pixels, `width` per row.
    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    /// The areas changed since the last call, non-overlapping.
    pub fn take_dirty(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.dirty)
    }

    /// Copies `rect` into a caller-owned plane of `stride` pixels per row,
    /// replacing what is there. Parts outside either plane are skipped.
    pub fn copy_rect_to(&self, rect: Rect, dst: &mut [u32], stride: usize) {
        let r = rect.intersect(&self.bounds());
        let w = (r.w as usize).min(stride.saturating_sub(r.x as usize));
        for y in r.y as usize..(r.y + r.h) as usize {
            let from = y * self.width as usize + r.x as usize;
            let to = y * stride + r.x as usize;
            if let Some(row) = dst.get_mut(to..to + w) {
                row.copy_from_slice(&self.pixels[from..from + w]);
            }
        }
    }

    pub(crate) fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if (width, height) != (self.width, self.height) {
            self.width = width;
            self.height = height;
            self.pixels = vec![0; width as usize * height as usize];
            self.dirty = vec![self.bounds()];
        }
    }

    pub(crate) fn clear(&mut self, rect: Rect) {
        self.for_rows(rect, |row| row.fill(0));
    }

    pub(crate) fn fill_run(&mut self, clip: &Rect, x: u32, y: u32, len: u32, argb: u32) {
        let run = Rect::new(x, y, len, 1).intersect(clip);
        self.for_rows(run, |row| row.fill(argb));
    }

    fn for_rows(&mut self, rect: Rect, mut f: impl FnMut(&mut [u32])) {
        let r = rect.intersect(&self.bounds());
        for y in r.y as usize..(r.y + r.h) as usize {
            let start = y * self.width as usize + r.x as usize;
            f(&mut self.pixels[start..start + r.w as usize]);
        }
    }

    pub(crate) fn repaint(&mut self) {
        self.mark_dirty(self.bounds());
    }

    pub(crate) fn mark_dirty(&mut self, rect: Rect) {
        let rect = rect.intersect(&self.bounds());
        add_merged(&mut self.dirty, rect);
    }
}

/// Adds `rect` to a list of disjoint rects, merging it with those it overlaps.
pub(crate) fn add_merged(rects: &mut Vec<Rect>, mut rect: Rect) {
    if rect.is_empty() {
        return;
    }
    while let Some(i) = rects.iter().position(|r| !r.intersect(&rect).is_empty()) {
        rect = rect.union(&rects.swap_remove(i));
    }
    rects.push(rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_dirty_rects_merge_and_disjoint_ones_stay_apart() {
        let mut c = Canvas::default();
        c.resize(100, 100);
        c.take_dirty();
        c.mark_dirty(Rect::new(0, 0, 10, 10));
        c.mark_dirty(Rect::new(50, 50, 10, 10));
        c.mark_dirty(Rect::new(5, 5, 10, 10));
        c.mark_dirty(Rect::new(95, 95, 20, 20));
        let mut dirty = c.take_dirty();
        dirty.sort_by_key(|r| r.x);
        assert_eq!(
            dirty,
            [Rect::new(0, 0, 15, 15), Rect::new(50, 50, 10, 10), Rect::new(95, 95, 5, 5)]
        );
        assert!(c.take_dirty().is_empty());
    }

    #[test]
    fn copy_rect_to_clips_against_both_planes() {
        let mut c = Canvas::default();
        c.resize(4, 4);
        c.fill_run(&c.bounds(), 0, 1, 4, 7);
        let mut dst = vec![1u32; 3 * 2];
        c.copy_rect_to(Rect::new(1, 0, 9, 9), &mut dst, 3);
        assert_eq!(dst, [1, 0, 0, 1, 7, 7]);
    }
}
