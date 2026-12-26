//! The frames of a synchronous animation: drawn ahead by the application, shown on time.

use std::sync::Arc;

use crate::awt2d::raster::Raster;
use crate::gui::pixels::Pixels;

/// A frame the application is drawing.
pub struct Drawing {
    pub frame: i64,
    pub pixels: Arc<Pixels>,
}

pub struct Buffers {
    size: (i32, i32),
    holds: Vec<u64>,
    drawing: Option<Drawing>,
    // Finished and not yet replaced by a newer shown frame, oldest first.
    ready: Vec<(i64, Raster)>,
    last: Raster,
    last_finished: i64,
    shown: Raster,
}

impl Buffers {
    /// `count` buffers; frame `n` stays up `repeats[n % count]` extra ticks.
    pub fn new(size: (i32, i32), count: usize, repeats: &[i32]) -> Buffers {
        let hold = |i: usize| repeats.get(i).map_or(1, |r: &i32| (*r).max(0) as u64 + 1);
        Buffers {
            size,
            holds: (0..count.max(1)).map(hold).collect(),
            drawing: None,
            ready: Vec::new(),
            last: Raster::new(size.0, size.1),
            last_finished: -1,
            shown: Raster::new(size.0, size.1),
        }
    }

    /// Forget all frames; numbering starts over.
    pub fn clear(&mut self) {
        self.drawing = None;
        self.ready.clear();
        self.last_finished = -1;
    }

    pub fn tick_of(&self, frame: i64) -> u64 {
        let (n, count) = (frame.max(0) as u64, self.holds.len() as u64);
        let round: u64 = self.holds.iter().sum();
        (n / count).saturating_mul(round) + self.holds[..(n % count) as usize].iter().sum::<u64>()
    }

    pub fn frame_at(&self, tick: u64) -> i64 {
        let round: u64 = self.holds.iter().sum();
        let mut left = tick % round;
        let mut at = 0;
        while left >= self.holds[at] {
            left -= self.holds[at];
            at += 1;
        }
        (tick / round * self.holds.len() as u64) as i64 + at as i64
    }

    /// Whether a frame needs a buffer that is still in use at a tick.
    pub fn is_too_early(&self, frame: i64, tick: u64) -> bool {
        frame - self.frame_at(tick) >= self.holds.len() as i64
    }

    /// Start a frame from the picture of the one before; `None` when another one is being
    /// drawn or a later one is finished.
    pub fn begin(&mut self, frame: i64) -> Option<Arc<Pixels>> {
        if frame < 0 || frame <= self.last_finished || self.drawing.is_some() {
            return None;
        }
        let copy = Raster::from_pixels(self.size.0, self.size.1, self.last.share());
        let pixels = Pixels::ready(copy);
        self.drawing = Some(Drawing { frame, pixels: Arc::clone(&pixels) });
        Some(pixels)
    }

    pub fn is_drawing(&self) -> bool {
        self.drawing.is_some()
    }

    /// Finish the frame being drawn; false when `frame` is not that one.
    pub fn finish(&mut self, frame: i64) -> bool {
        if self.drawing.as_ref().map(|d| d.frame) != Some(frame) {
            return false;
        }
        if let Some(r) = self.drawing.take().and_then(|d| d.pixels.snapshot()) {
            self.last = Raster::from_pixels(r.width, r.height, r.share());
            self.ready.push((frame, r));
        }
        self.last_finished = frame;
        true
    }

    /// The newest finished frame that is due, if it has not been taken before.
    pub fn take_due(&mut self, tick: u64) -> Option<Raster> {
        let due = self.frame_at(tick);
        let count = self.ready.iter().take_while(|(n, _)| *n <= due).count();
        let (_, r) = self.ready.drain(..count).next_back()?;
        self.shown = Raster::from_pixels(r.width, r.height, r.share());
        Some(r)
    }

    pub fn shown(&self) -> Raster {
        Raster::from_pixels(self.shown.width, self.shown.height, self.shown.share())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_map_to_ticks_and_back() {
        let b = Buffers::new((1, 1), 3, &[1, 0, 2]);
        for (frame, tick) in [(0, 0), (1, 2), (2, 3), (3, 6), (4, 8), (5, 9)] {
            assert_eq!(b.tick_of(frame), tick, "frame {frame}");
            assert_eq!(b.frame_at(tick), frame, "tick {tick}");
        }
        assert_eq!((b.frame_at(1), b.frame_at(5)), (0, 2));
        assert!(b.is_too_early(3, 1) && !b.is_too_early(3, 2));
    }

    #[test]
    fn frames_are_drawn_in_order_and_shown_when_due() {
        let mut b = Buffers::new((1, 1), 2, &[]);
        let px = b.begin(0).expect("first frame");
        assert!(b.begin(1).is_none(), "one drawing at a time");
        if let crate::gui::pixels::Content::Ready(r) = &mut *px.lock() {
            r.pixels_mut()[0] = 7;
        }
        assert!(!b.finish(1) && b.finish(0));
        assert!(b.begin(0).is_none(), "already finished");
        let next = b.begin(1).and_then(|p| p.snapshot()).expect("second frame");
        assert_eq!(next.get(0, 0), 7, "starts from the previous picture");
        assert!(b.finish(1));
        assert_eq!(b.take_due(0).map(|r| r.get(0, 0)), Some(7));
        assert!(b.take_due(0).is_none());
        assert!(b.take_due(9).is_some());
    }
}
