//! Reads Blu-ray disc structures: UDF images, `BDMV` control files, JARs and their signature
//! blocks.
//!
//! All parsers read through a [`DiscSource`]. Discs must already be decrypted; there is no AACS or
//! BD+ support.

#![forbid(unsafe_code)]

pub mod bdmv;
pub mod bits;
pub mod clpi;
pub mod disclib;
pub mod error;
mod extension;
pub mod files;
pub mod jar;
pub mod manifest;
pub mod mpls;
pub mod profile;
mod record;
pub mod signing;
pub mod sound;
pub mod source;
pub mod stream_attributes;
pub mod udf;

pub use bdmv::{
    AccessiblePlaylists, AppCacheItem, AppInfo, AppProfile, BdjoApp, BdjoFile, Bdmv, HdmvCommand,
    IndexFile, IndexTitle, KeyInterest, MovieObject, MovieObjectFile, ObjectRef, PlayItem,
    PlaybackType, TerminalInfo, Title, TitleAccess, TitleKind, TitleSet,
};
pub use clpi::{
    AtcSequence, ClipProgram, ClipStream, ClpiClip, ClpiClipInfo, EpEntry, EpMap, StcSequence,
};
pub use disclib::{DiscLibrary, Thumbnail};
pub use error::{Error, Result};
pub use files::{DiscFiles, FolderFiles};
pub use jar::{JarEntry, JarFile};
pub use manifest::{ManifestSection, ParsedManifest};
pub use mpls::{
    HdrMetadata, MplsAppInfo, MplsClip, MplsExtension, MplsMark, MplsPlayItem, MplsPlaylist,
    MplsStream, MplsStreams, MplsSubPath, MplsSubPlayItem, PipMetadata, PipPosition,
};
pub use profile::{
    disc_open_registers, player_profile, PlayerProfile,
    PSR31_PROFILE_2_V2_0, PSR31_PROFILE_5_V2_4, PSR31_PROFILE_6_V3_1,
};
pub use signing::{
    base64_decode, parse_pkcs7, ParsedCertificate, ParsedPkcs7, ParsedSigner,
};
pub use sound::SoundEffect;
pub use source::{DiscSource, HttpRangeSource, LocalDiscSource, MemorySource, SECTOR_SIZE};
pub use stream_attributes::StreamAttributes;
pub use udf::{DirEntry, UdfFile, UdfImage};