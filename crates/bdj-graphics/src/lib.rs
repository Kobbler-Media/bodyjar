//! The graphics plane of a BD-J player: presenting and compositing, fonts, and reading
//! and writing pictures.
#![forbid(unsafe_code)]

pub mod blend;
pub mod buffers;
pub mod compositor;
pub mod font;
pub mod frame;
pub mod image;
pub mod png;
pub mod readout;
pub mod rect;
pub mod surface;

pub use blend::{quotient, source_over};
pub use compositor::{PlaneCompositor, PlaneHandles};
pub use frame::Frame;
pub use readout::{PlaneObserver, PlaneReadout, PlaneStats, PlaneUpdate, UpdateKind};
pub use rect::DirtyRect;
pub use surface::{PlaneView, Surface, SurfaceSlot};
