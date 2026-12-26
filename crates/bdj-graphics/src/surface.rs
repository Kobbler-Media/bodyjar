//! The presentation seam between the GUI's paint buffer and the plane.

use std::sync::{Arc, Mutex};

use crate::rect::DirtyRect;

/// A borrowed look at a whole plane: straight-alpha ARGB, row-major, with a
/// stride of `width`. Pixels nothing was drawn on are transparent (0).
#[derive(Clone, Copy, Debug)]
pub struct PlaneView<'a> {
    pub pixels: &'a [i32],
    pub width: u32,
    pub height: u32,
    /// The producer's monotonic stamp for this content.
    pub version: u64,
}

impl PlaneView<'_> {
    /// Copy `rect` into `dst`, whose first element receives the rect's top-left pixel and whose
    /// rows are
    /// `dst_stride` pixels apart. Returns `false`, leaving `dst` alone, if the rect is empty or not
    /// wholly inside the plane, or if `dst` cannot hold it.
    pub fn copy_region(&self, rect: DirtyRect, dst: &mut [i32], dst_stride: usize) -> bool {
        let (columns, rows) = (rect.width as usize, rect.height as usize);
        if rect.clip(self.width, self.height) != Some(rect) || dst_stride < columns {
            return false;
        }
        let needed = dst_stride.checked_mul(rows - 1).and_then(|n| n.checked_add(columns));
        if needed.is_none_or(|n| n > dst.len()) {
            return false;
        }
        let stride = self.width as usize;
        let first = rect.y as usize * stride + rect.x as usize;
        for (src, dst) in self.pixels[first..].chunks(stride).zip(dst.chunks_mut(dst_stride)).take(rows) {
            dst[..columns].copy_from_slice(&src[..columns]);
        }
        true
    }
}

/// Where the GUI presents its paint buffer.
pub trait Surface: Send {
    /// Show `view`, of which only `dirty` changed since the last present. The
    /// first present after creation or [`close`](Surface::close) opens the plane
    /// and treats all of it as dirty.
    fn present(&mut self, view: &PlaneView<'_>, dirty: &[DirtyRect]);

    /// Take the plane down. Closing a closed plane does nothing.
    fn close(&mut self);
}

/// The session's shared surface.
pub type SurfaceSlot = Arc<Mutex<dyn Surface + Send>>;
