//! Playlist playback: opens a disc, describes its titles and streams any
//! playlist as transport-stream bytes with in-band navigation events.
//!
//! Start at [`Disc`], then [`PlaylistReader`]. Menus attach from outside,
//! through [`PlayerRegisters`], [`PlaybackEvent`] and PES taps.

#![forbid(unsafe_code)]

mod cache;
mod clip_reader;
mod disc;
mod error;
mod event;
mod pes;
mod pts_window;
mod reader;
mod registers;
mod selection;
mod stream_info;
mod sub_path;
mod ticks;
mod timeline;
mod title_info;
mod titles;
mod ts;

pub use cache::{CacheConfig, CacheStats, CachedSource};
pub use disc::Disc;
pub use error::{Error, Result};
pub use event::{PlaybackEvent, Still};
pub use pes::{PesAssembler, PesPacket};
pub use reader::{ByteStream, PacketFormat, PlaylistReader, Position, ReadOutcome, ReaderOptions};
pub use registers::{PlayerRegisters, Psr, RegisterFile};
pub use selection::{DefaultStreams, StreamSelection};
pub use stream_info::{AudioCodec, AudioLayout, DynamicRange, StreamInfo, VideoCodec};
pub use sub_path::SubPathReader;
pub use ticks::Ticks;
pub use timeline::{Chapter, Mark, MarkKind, Segment, Timeline};
pub use title_info::{ClipInfo, Stereo3d, SubPathInfo, SubPathKind, TitleInfo};
pub use titles::{TitleFilter, TitleList, TitleSummary};
