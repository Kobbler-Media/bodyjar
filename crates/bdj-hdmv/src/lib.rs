//! HDMV menus: the movie-object VM, the Interactive Graphics decoder and the menu controller,
//! driven
//! through [`HdmvSession`]. Bitmap subtitles, which share the graphics coding, are in [`pg`].
//!
//! The crate does no I/O and reads no clock. The host feeds it demuxed IG PES payloads, time and
//! input, and acts on the [`SessionEvent`]s it returns. Times are 90 kHz ticks unless named
//! otherwise.

#![forbid(unsafe_code)]

pub mod canvas;
pub mod ig;
pub mod menu;
pub mod pg;
pub mod registers;
pub mod session;
pub mod uo;
pub mod vm;

pub use canvas::{Canvas, Rect};
pub use menu::{Key, MenuButton};
pub use session::{HdmvSession, IgTiming, PlayFrom, SessionEvent};
