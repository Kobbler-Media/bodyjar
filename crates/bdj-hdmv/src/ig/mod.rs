//! Interactive Graphics decoding: PES payloads in, complete display sets out.

mod assembler;
mod composition;
mod fragments;
mod object;
mod palette;
mod reader;

pub(crate) use assembler::segments;
pub(crate) use fragments::Joiner;
pub(crate) use reader::Reader;
pub use assembler::{Assembler, DisplaySet, Decoded};
pub use composition::{
    Bog, Button, Composition, CompositionObject, CompositionState, Effect, Frames, Page, UiModel,
    NO_BUTTON,
};
pub use object::IgObject;
pub use palette::{ColorMatrix, Lut, Palette};

/// A segment that could not be decoded. The rest of the stream stays usable.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IgError {
    #[error("IG segment is truncated")]
    Truncated,
    #[error("unknown IG segment type 0x{0:02x}")]
    UnknownSegment(u8),
    #[error("IG segment declares {declared} bytes of data but carries {actual}")]
    Length { declared: usize, actual: usize },
    #[error("IG fragment continues a segment that never started")]
    OrphanFragment,
    #[error("IG object {id}: run-length data does not fill {width}x{height}")]
    BadRle { id: u16, width: u16, height: u16 },
}
