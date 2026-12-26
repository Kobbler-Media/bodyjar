//! The consumer side of the plane: change notifications and pixel access.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::frame::Frame;
use crate::rect::DirtyRect;
use crate::surface::PlaneView;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct PlaneStats {
    pub opened: u64,
    /// Dirty presents on an open plane.
    pub presented: u64,
    pub closed: u64,
    /// Pixel bytes copied into the presented plane.
    pub bytes_copied: u64,
}

#[derive(Default)]
pub(crate) struct Presented {
    pub(crate) open: bool,
    pub(crate) pixels: Vec<i32>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) version: u64,
    pub(crate) stats: PlaneStats,
}

impl Presented {
    fn view(&self) -> Option<PlaneView<'_>> {
        self.open.then_some(PlaneView {
            pixels: &self.pixels,
            width: self.width,
            height: self.height,
            version: self.version,
        })
    }
}

#[derive(Default)]
pub(crate) struct Shared {
    state: Mutex<Presented>,
    observer: Mutex<Option<Arc<dyn PlaneObserver>>>,
}

impl Shared {
    // A consumer's `with_*` closure may panic under the lock; it only had shared
    // access, so the plane is still intact.
    pub(crate) fn state(&self) -> MutexGuard<'_, Presented> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with_view<R>(&self, read: impl FnOnce(&PlaneView<'_>) -> R) -> Option<R> {
        self.state().view().as_ref().map(read)
    }

    pub(crate) fn notify(&self, update: &PlaneUpdate<'_>) {
        let observer = self.observer.lock().unwrap_or_else(PoisonError::into_inner).clone();
        if let Some(observer) = observer {
            observer.plane_update(update);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UpdateKind {
    /// It opened, or reopened at a new size: every pixel is new.
    Open,
    Dirty,
    /// It closed: there are no pixels any more.
    Closed,
}

pub struct PlaneUpdate<'a> {
    pub kind: UpdateKind,
    pub width: u32,
    pub height: u32,
    /// The changed regions, clipped to the plane and never empty: the whole
    /// plane on open, none on close.
    pub dirty: &'a [DirtyRect],
    /// The producer's version of the content.
    pub version: u64,
    pub(crate) shared: &'a Shared,
}

impl PlaneUpdate<'_> {
    /// Borrow the plane's pixels (stride `width`); `None` once it is closed. The
    /// plane is locked while `read` runs, so `read` must not touch the plane.
    pub fn with_pixels<R>(&self, read: impl FnOnce(&[i32]) -> R) -> Option<R> {
        self.shared.with_view(|view| read(view.pixels))
    }

    /// Copy one region out; see [`PlaneView::copy_region`]. `false` once closed.
    pub fn copy_region(&self, rect: DirtyRect, dst: &mut [i32], dst_stride: usize) -> bool {
        self.shared.with_view(|view| view.copy_region(rect, dst, dst_stride)).unwrap_or(false)
    }
}

pub trait PlaneObserver: Send + Sync {
    /// Called on the presenting thread with no compositor-state lock held. The
    /// surface itself may still be locked, so do not present from here.
    fn plane_update(&self, update: &PlaneUpdate<'_>);
}

/// The consumer's handle on the plane. Its samples are SDR BT.709 on every disc,
/// HDR ones included; converting them is up to whoever composites.
#[derive(Clone)]
pub struct PlaneReadout {
    pub(crate) shared: Arc<Shared>,
}

impl PlaneReadout {
    /// The version on show, or `None` while closed.
    pub fn presented_version(&self) -> Option<u64> {
        self.shared.with_view(|view| view.version)
    }

    /// Borrow the plane; `None` while closed. The plane is locked while `read`
    /// runs, so `read` must not touch the plane.
    pub fn with_presented<R>(&self, read: impl FnOnce(&PlaneView<'_>) -> R) -> Option<R> {
        self.shared.with_view(read)
    }

    /// Copy one region out; see [`PlaneView::copy_region`]. `false` while closed.
    pub fn copy_region(&self, rect: DirtyRect, dst: &mut [i32], dst_stride: usize) -> bool {
        self.shared.with_view(|view| view.copy_region(rect, dst, dst_stride)).unwrap_or(false)
    }

    /// Copy the whole plane, for PNG capture and tests; `None` while closed.
    pub fn snapshot(&self) -> Option<Frame> {
        self.shared
            .with_view(|view| Frame::new(view.pixels.to_vec(), view.width, view.height, view.version))
    }

    /// Install the observer, replacing any previous one; `None` removes it.
    pub fn set_observer(&self, observer: Option<Arc<dyn PlaneObserver>>) {
        *self.shared.observer.lock().unwrap_or_else(PoisonError::into_inner) = observer;
    }

    /// Counts since the plane was built.
    pub fn stats(&self) -> PlaneStats {
        self.shared.state().stats
    }

    /// Never blocks.
    pub fn state_lock_free(&self) -> bool {
        self.shared.state.try_lock().is_ok()
    }
}
