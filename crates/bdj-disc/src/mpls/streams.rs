//! The stream-number table (STN) of a play item.

use crate::bits::BitReader;
use crate::error::{Error, Result};
use crate::stream_attributes::{Layout, StreamAttributes};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MplsStream {
    /// Where the stream lives: 1 = the play item's own clip, 2 = a separate
    /// sub-path clip, 3 = a sub-path muxed into the main clip, 4 = a Dolby
    /// Vision enhancement layer.
    pub stream_type: u8,
    pub pid: u16,
    /// The sub-path carrying the stream (types 2, 3 and 4).
    pub sub_path_id: Option<u8>,
    /// The clip within a multi-clip sub-play item (type 2).
    pub sub_clip_id: Option<u8>,
    pub attributes: StreamAttributes,
    /// Primary audio (for secondary audio) or secondary audio (for secondary
    /// video) stream numbers this stream may be combined with.
    pub audio_refs: Vec<u8>,
    /// PiP subtitle stream numbers a secondary video may be combined with.
    pub pip_pg_refs: Vec<u8>,
}

/// Every stream a play item declares, grouped as the player numbers them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MplsStreams {
    pub video: Vec<MplsStream>,
    pub audio: Vec<MplsStream>,
    /// Presentation graphics and text subtitles.
    pub pg: Vec<MplsStream>,
    pub pip_pg: Vec<MplsStream>,
    /// Interactive graphics (HDMV menus).
    pub ig: Vec<MplsStream>,
    /// Secondary (commentary/PiP) audio.
    pub secondary_audio: Vec<MplsStream>,
    pub secondary_video: Vec<MplsStream>,
    pub dolby_vision: Vec<MplsStream>,
}

impl MplsStreams {
    pub fn total(&self) -> usize {
        self.iter().count()
    }

    /// In table order.
    pub fn iter(&self) -> impl Iterator<Item = &MplsStream> {
        [
            &self.video,
            &self.audio,
            &self.pg,
            &self.pip_pg,
            &self.ig,
            &self.secondary_audio,
            &self.secondary_video,
            &self.dolby_vision,
        ]
        .into_iter()
        .flatten()
    }

    pub(crate) fn parse(r: &mut BitReader<'_>) -> Result<Self> {
        let len = r.read(16)? as usize;
        let end = r.byte_pos() + len;
        r.skip(16)?;
        let mut counts = [0u32; 8];
        for count in &mut counts {
            *count = r.read(8)?;
        }
        r.skip(32)?;
        let [video, audio, pg, ig, secondary_audio, secondary_video, pip_pg, dolby_vision] = counts;
        let mut group = |count: u32, refs: u8| -> Result<Vec<MplsStream>> {
            (0..count).map(|_| parse_stream(r, refs)).collect()
        };
        let streams = MplsStreams {
            video: group(video, 0)?,
            audio: group(audio, 0)?,
            pg: group(pg, 0)?,
            pip_pg: group(pip_pg, 0)?,
            ig: group(ig, 0)?,
            secondary_audio: group(secondary_audio, 1)?,
            secondary_video: group(secondary_video, 2)?,
            dolby_vision: group(dolby_vision, 0)?,
        };
        if r.byte_pos() > end {
            return Err(Error::format("mpls: stream entries run past their table"));
        }
        r.seek_byte(end)?;
        Ok(streams)
    }
}

fn parse_stream(r: &mut BitReader<'_>, ref_lists: u8) -> Result<MplsStream> {
    let len = r.read(8)? as usize;
    let end = r.byte_pos() + len;
    let mut stream = MplsStream {
        stream_type: r.read(8)? as u8,
        ..Default::default()
    };
    if matches!(stream.stream_type, 2..=4) {
        stream.sub_path_id = Some(r.read(8)? as u8);
    }
    if stream.stream_type == 2 {
        stream.sub_clip_id = Some(r.read(8)? as u8);
    }
    if matches!(stream.stream_type, 1..=4) {
        stream.pid = r.read(16)? as u16;
    }
    r.seek_byte(end)?;
    stream.attributes = StreamAttributes::parse(r, Layout::Playlist)?;
    if ref_lists > 0 {
        stream.audio_refs = parse_refs(r)?;
    }
    if ref_lists > 1 {
        stream.pip_pg_refs = parse_refs(r)?;
    }
    Ok(stream)
}

fn parse_refs(r: &mut BitReader<'_>) -> Result<Vec<u8>> {
    let count = r.read(8)?;
    r.skip(8)?;
    let refs = (0..count)
        .map(|_| r.read(8).map(|v| v as u8))
        .collect::<Result<_>>()?;
    if count % 2 == 1 {
        r.skip(8)?;
    }
    Ok(refs)
}
