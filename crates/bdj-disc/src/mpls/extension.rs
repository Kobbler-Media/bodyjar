//! Playlist extension blocks: PiP placement, extra sub-paths (3D), HDR.

use super::MplsSubPath;
use crate::bits::BitReader;
use crate::error::Result;
use crate::extension::extension_blocks;
use crate::record::Record;

/// The extension blocks a player acts on; absent or damaged ones are empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MplsExtension {
    /// Additional sub-paths; the 3D dependent view is one of kind 8.
    pub sub_paths: Vec<MplsSubPath>,
    pub pip_metadata: Vec<PipMetadata>,
    pub hdr_metadata: Vec<HdrMetadata>,
}

/// Placement of one secondary video stream during one play item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipMetadata {
    pub play_item: u16,
    pub secondary_video: u8,
    /// 1 = synchronous to the main path, 2 = asynchronous on sub-path time,
    /// 3 = asynchronous on main-path time.
    pub timeline_type: u8,
    /// Pixels at or below this luma are transparent, when set.
    pub luma_key: Option<u8>,
    /// Whether the PiP stays visible during trick play.
    pub trick_play: bool,
    /// In time order.
    pub positions: Vec<PipPosition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PipPosition {
    /// Clip time from which this applies (45 kHz).
    pub time: u32,
    pub x: u16,
    pub y: u16,
    /// 1 = unscaled, 2 = 1/2, 3 = 1/4, 4 = 3/2, 5 = full screen.
    pub scale: u8,
}

/// SMPTE ST 2086 / CTA-861.3 static metadata, in the units of those specs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdrMetadata {
    /// 1 = HDR10, 2 = Dolby Vision.
    pub dynamic_range: u8,
    /// Mastering display primaries as (x, y), in green, blue, red order.
    pub display_primaries: [(u16, u16); 3],
    pub white_point: (u16, u16),
    pub max_luminance: u16,
    pub min_luminance: u16,
    pub max_cll: u16,
    pub max_fall: u16,
}

impl MplsExtension {
    pub(crate) fn parse(data: &[u8], addr: u32) -> Self {
        let mut extension = MplsExtension::default();
        for (id1, id2, body) in extension_blocks(data, addr) {
            match (id1, id2) {
                (1, 1) => extension.pip_metadata = parse_pip(body).unwrap_or_default(),
                (2, 2) => extension.sub_paths = parse_sub_paths(body).unwrap_or_default(),
                (3, 5) => extension.hdr_metadata = parse_hdr(body).unwrap_or_default(),
                _ => {}
            }
        }
        extension
    }
}

fn parse_sub_paths(body: &[u8]) -> Result<Vec<MplsSubPath>> {
    let mut rest = Record::new(body);
    let count = rest.take(6)?.u16(4)?;
    (0..count).map(|_| MplsSubPath::take(&mut rest)).collect()
}

fn parse_pip(body: &[u8]) -> Result<Vec<PipMetadata>> {
    let mut r = BitReader::new(body);
    r.skip(32)?;
    let count = r.read(16)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let play_item = r.read(16)? as u16;
        let secondary_video = r.read(8)? as u8;
        r.skip(8)?;
        let timeline_type = r.read(4)? as u8;
        let has_luma_key = r.read(1)? == 1;
        let trick_play = r.read(1)? == 1;
        r.skip(10 + 8)?;
        let luma_key = r.read(8)? as u8;
        r.skip(16)?;
        let data_at = r.read(32)? as usize;
        out.push(PipMetadata {
            play_item,
            secondary_video,
            timeline_type,
            luma_key: has_luma_key.then_some(luma_key),
            trick_play,
            positions: parse_pip_positions(body, data_at)?,
        });
    }
    Ok(out)
}

fn parse_pip_positions(body: &[u8], at: usize) -> Result<Vec<PipPosition>> {
    let mut r = BitReader::new(body);
    r.seek_byte(at)?;
    let count = r.read(16)?;
    (0..count)
        .map(|_| {
            let position = PipPosition {
                time: r.read(32)?,
                x: r.read(12)? as u16,
                y: r.read(12)? as u16,
                scale: r.read(4)? as u8,
            };
            r.skip(4)?;
            Ok(position)
        })
        .collect()
}

fn parse_hdr(body: &[u8]) -> Result<Vec<HdrMetadata>> {
    let mut r = BitReader::new(body);
    r.skip(32)?;
    let count = r.read(8)?;
    r.skip(24)?;
    let mut out = Vec::new();
    for _ in 0..count {
        let dynamic_range = r.read(4)? as u8;
        r.skip(28)?;
        let mut pair = || -> Result<(u16, u16)> { Ok((r.read(16)? as u16, r.read(16)? as u16)) };
        let display_primaries = [pair()?, pair()?, pair()?];
        let white_point = pair()?;
        let (max_luminance, min_luminance) = pair()?;
        let (max_cll, max_fall) = pair()?;
        out.push(HdrMetadata {
            dynamic_range,
            display_primaries,
            white_point,
            max_luminance,
            min_luminance,
            max_cll,
            max_fall,
        });
    }
    Ok(out)
}
