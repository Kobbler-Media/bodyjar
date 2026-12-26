//! The compositor owns the presented plane and updates it from dirty regions.

use std::sync::{Arc, Mutex};

use crate::buffers;
use crate::readout::{PlaneReadout, PlaneUpdate, Shared, UpdateKind};
use crate::rect::DirtyRect;
use crate::surface::{PlaneView, Surface, SurfaceSlot};

/// The [`Surface`] of a session's graphics plane.
pub struct PlaneCompositor {
    shared: Arc<Shared>,
    /// Kept for its allocation.
    dirty: Vec<DirtyRect>,
}

/// Both ends of a new plane.
pub struct PlaneHandles {
    /// The producer's end, for the session.
    pub slot: SurfaceSlot,
    /// The consumer's end.
    pub readout: PlaneReadout,
}

impl PlaneCompositor {
    /// A closed plane.
    pub fn build() -> PlaneHandles {
        let shared = Arc::new(Shared::default());
        PlaneHandles {
            slot: Arc::new(Mutex::new(PlaneCompositor {
                shared: Arc::clone(&shared),
                dirty: Vec::new(),
            })),
            readout: PlaneReadout { shared },
        }
    }
}

impl Surface for PlaneCompositor {
    fn present(&mut self, view: &PlaneView<'_>, dirty: &[DirtyRect]) {
        let (width, height) = (view.width, view.height);
        let len = width as usize * height as usize;
        if len == 0 || view.pixels.len() != len {
            return;
        }
        self.dirty.clear();
        let kind = {
            let mut st = self.shared.state();
            let kind = if st.open && (st.width, st.height) == (width, height) {
                self.dirty.extend(dirty.iter().filter_map(|r| r.clip(width, height)));
                if self.dirty.is_empty() {
                    return;
                }
                st.stats.presented += 1;
                UpdateKind::Dirty
            } else {
                self.dirty.push(DirtyRect::full(width, height));
                st.pixels = buffers::take(len);
                (st.open, st.width, st.height) = (true, width, height);
                st.stats.opened += 1;
                UpdateKind::Open
            };
            for rect in &self.dirty {
                copy_rect(view, *rect, &mut st.pixels);
                st.stats.bytes_copied += u64::from(rect.width) * u64::from(rect.height) * 4;
            }
            st.version = view.version;
            kind
        };
        self.shared.notify(&PlaneUpdate {
            kind,
            width,
            height,
            dirty: &self.dirty,
            version: view.version,
            shared: &self.shared,
        });
    }

    fn close(&mut self) {
        let (width, height, version) = {
            let mut st = self.shared.state();
            if !st.open {
                return;
            }
            st.open = false;
            buffers::give(std::mem::take(&mut st.pixels));
            st.stats.closed += 1;
            (st.width, st.height, st.version)
        };
        self.shared.notify(&PlaneUpdate {
            kind: UpdateKind::Closed,
            width,
            height,
            dirty: &[],
            version,
            shared: &self.shared,
        });
    }
}

fn copy_rect(view: &PlaneView<'_>, rect: DirtyRect, plane: &mut [i32]) {
    let (stride, columns) = (view.width as usize, rect.width as usize);
    let first = rect.y as usize * stride + rect.x as usize;
    for start in (first..).step_by(stride).take(rect.height as usize) {
        plane[start..start + columns].copy_from_slice(&view.pixels[start..start + columns]);
    }
}
