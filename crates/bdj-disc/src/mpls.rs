//! Playlist (`*.mpls`) parser. All times are 45 kHz ticks on the referenced clip's own clock.

mod extension;
mod streams;

pub use extension::{HdrMetadata, MplsExtension, PipMetadata, PipPosition};
pub use streams::{MplsStream, MplsStreams};

use crate::bits::BitReader;
use crate::error::{Error, Result};
use crate::record::Record;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsAppInfo {
    /// 1 = sequential, 2 = random, 3 = shuffle.
    pub playback_type: u8,
    /// Playback count for types 2 and 3; zero for the others.
    pub playback_count: u16,
    /// The raw mask of forbidden user operations.
    pub uo_mask: [u8; 8],
    /// Whether the playlist may be seeked.
    pub random_access_flag: bool,
    pub audio_mix_flag: bool,
    /// Whether lossless audio may bypass the mixer.
    pub lossless_bypass_flag: bool,
    /// Whether the MVC base view is the right eye.
    pub mvc_base_view_r_flag: bool,
    pub sdr_conversion_notification_flag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsClip {
    /// Five-character base name of the `.clpi` and `.m2ts` files, e.g. `00800`.
    pub clip_id: String,
    /// `M2TS` or `FMTS`.
    pub codec_id: String,
    /// The STC sequence of the clip that the times refer to.
    pub stc_id: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsPlayItem {
    /// The clip of angle 0.
    pub clip_id: String,
    /// `M2TS` or `FMTS`, for angle 0.
    pub codec_id: String,
    /// The STC sequence of angle 0.
    pub stc_id: u8,
    pub is_multi_angle: bool,
    /// At least 1.
    pub angle_count: u8,
    pub is_different_audio: bool,
    /// Whether angles may switch without a break in decoding.
    pub is_seamless_angle: bool,
    /// How this item joins the one before: 1 = not seamless, 5 or 6 = seamless. Other values are
    /// not rejected.
    pub connection_condition: u8,
    /// Start time in 45 kHz ticks.
    pub in_time: u32,
    /// End time in 45 kHz ticks.
    pub out_time: u32,
    /// The raw mask of forbidden user operations.
    pub uo_mask: [u8; 8],
    /// Whether the item may be seeked.
    pub random_access_flag: bool,
    /// The still after the item: 0 = none, 1 = for [`Self::still_time`], 2 = until the user or a
    /// menu moves on.
    pub still_mode: u8,
    /// Still time in seconds; zero unless [`Self::still_mode`] is 1.
    pub still_time: u16,
    /// The clips by angle, starting with angle 0.
    pub clips: Vec<MplsClip>,
    pub streams: MplsStreams,
}

impl MplsPlayItem {
    /// Length in 45 kHz ticks; zero when the end is before the start.
    pub fn duration(&self) -> u32 {
        self.out_time.saturating_sub(self.in_time)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsSubPlayItem {
    /// The first clip.
    pub clip_id: String,
    /// `M2TS` or `FMTS`, for the first clip.
    pub codec_id: String,
    /// The STC sequence of the first clip.
    pub stc_id: u8,
    /// How this item joins the one before, as in [`MplsPlayItem::connection_condition`].
    pub connection_condition: u8,
    pub is_multi_clip: bool,
    /// At least 1.
    pub clip_count: u8,
    /// Start time in 45 kHz ticks.
    pub in_time: u32,
    /// End time in 45 kHz ticks.
    pub out_time: u32,
    /// The main-path play item this one is synchronised to.
    pub sync_play_item_id: u16,
    /// The time in that play item at which this one starts, in 45 kHz ticks.
    pub sync_pts: u32,
    pub clips: Vec<MplsClip>,
}

impl MplsSubPlayItem {
    /// Length in 45 kHz ticks; zero when the end is before the start.
    pub fn duration(&self) -> u32 {
        self.out_time.saturating_sub(self.in_time)
    }
}

/// A path that plays beside the main path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsSubPath {
    /// The sub-path type: 2 = slideshow audio, 3 = interactive graphics,
    /// 4 = text subtitles, 5 = out-of-mux streams, 6 = asynchronous PiP,
    /// 7 = in-mux synchronous PiP, 8 = 3D dependent view, 10 = Dolby Vision.
    pub kind: u8,
    pub is_repeat: bool,
    /// In play order.
    pub sub_play_items: Vec<MplsSubPlayItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MplsMark {
    /// 1 = entry mark (a chapter), 2 = link point.
    pub mark_type: u8,
    /// Index of the main-path play item the mark is in.
    pub play_item_ref: u16,
    /// Mark time in 45 kHz ticks.
    pub time: u32,
    pub entry_es_pid: u16,
    /// Mark duration in 45 kHz ticks.
    pub duration: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MplsPlaylist {
    /// The version as four ASCII digits, e.g. `0x3032_3030` for `0200`.
    pub version: u32,
    /// Byte offset of the play item list.
    pub list_pos: u32,
    /// Byte offset of the mark table; 0 means no marks.
    pub mark_pos: u32,
    /// Byte offset of the extension data; 0 means none.
    pub ext_pos: u32,
    pub app_info: MplsAppInfo,
    /// The main path, in play order.
    pub play_items: Vec<MplsPlayItem>,
    pub sub_paths: Vec<MplsSubPath>,
    /// In file order.
    pub marks: Vec<MplsMark>,
    pub extension: MplsExtension,
}

impl MplsPlaylist {
    /// Number of main-path clips, counting angle 0 only.
    pub fn clip_count(&self) -> usize {
        self.play_items.len()
    }

    /// Number of marks of every type.
    pub fn mark_count(&self) -> usize {
        self.marks.len()
    }

    /// Length of the main path in 45 kHz ticks.
    pub fn duration(&self) -> u32 {
        self.play_items.iter().map(MplsPlayItem::duration).sum()
    }

    /// The base name of a playlist file, e.g. `00800`.
    pub fn file_name(playlist: u32) -> String {
        format!("{playlist:05}")
    }

    /// The number of a playlist name such as `00800`; `None` unless it is five ASCII digits.
    pub fn parse_name(name: &str) -> Option<u32> {
        if name.len() == 5 && name.bytes().all(|c| c.is_ascii_digit()) {
            name.parse().ok()
        } else {
            None
        }
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let (file, version) = Record::open(data, b"MPLS")?;
        let [list_pos, mark_pos, ext_pos] = [file.u32(8)?, file.u32(12)?, file.u32(16)?];
        let paths = file.block(list_pos as usize)?;
        let [item_count, sub_path_count] = [paths.u16(2)?, paths.u16(4)?];
        let mut rest = paths.from(6)?;
        Ok(MplsPlaylist {
            version,
            list_pos,
            mark_pos,
            ext_pos,
            app_info: MplsAppInfo::decode(file.block(40)?)?,
            play_items: (0..item_count).map(|_| MplsPlayItem::take(&mut rest)).collect::<Result<_>>()?,
            sub_paths: (0..sub_path_count).map(|_| MplsSubPath::take(&mut rest)).collect::<Result<_>>()?,
            marks: match mark_pos {
                0 => Vec::new(),
                at => MplsMark::table(file.block(at as usize)?)?,
            },
            extension: MplsExtension::parse(data, ext_pos),
        })
    }
}

impl MplsAppInfo {
    fn decode(info: Record<'_>) -> Result<Self> {
        let playback_type = info.u8(1)?;
        let flags = info.u8(12)?;
        Ok(Self {
            playback_type,
            playback_count: if matches!(playback_type, 2 | 3) { info.u16(2)? } else { 0 },
            uo_mask: info.array(4)?,
            random_access_flag: flags & 0x80 != 0,
            audio_mix_flag: flags & 0x40 != 0,
            lossless_bypass_flag: flags & 0x20 != 0,
            mvc_base_view_r_flag: flags & 0x10 != 0,
            sdr_conversion_notification_flag: flags & 8 != 0,
        })
    }
}

/// The next item of a path: a 16-bit length and that many bytes, of which the first `fixed` are
/// always there. The result runs on past the item's end, as the streams of some discs do.
fn next_item<'a>(rest: &mut Record<'a>, fixed: usize) -> Result<Record<'a>> {
    let len = rest.take(2)?.u16(0)?.into();
    if len < fixed {
        return Err(Error::format("mpls: an item is too short"));
    }
    let item = *rest;
    rest.take(len)?;
    Ok(item)
}

/// The item's own clip and the `more` listed ones that start at `list`.
fn clips(item: Record<'_>, own_stc: u8, more: u8, list: usize) -> Result<Vec<MplsClip>> {
    let clip = |entry: Record<'_>, stc_id| -> Result<MplsClip> {
        Ok(MplsClip { clip_id: entry.text(0, 5)?, codec_id: entry.text(5, 4)?, stc_id })
    };
    let mut clips = vec![clip(item, own_stc)?];
    for entry in item.from(list)?.entries::<10>(more.into())? {
        clips.push(clip(Record::new(entry), entry[9])?);
    }
    Ok(clips)
}

impl MplsPlayItem {
    const FIXED: usize = 32;

    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let item = next_item(rest, Self::FIXED)?;
        let joining = item.u8(10)?;
        let is_multi_angle = joining & 0x10 != 0;
        let (angle_count, angle_flags) = match is_multi_angle {
            true => (item.u8(Self::FIXED)?.max(1), item.u8(Self::FIXED + 1)?),
            false => (1, 0),
        };
        let angles_at = Self::FIXED + if is_multi_angle { 2 } else { 0 };
        let clips = clips(item, item.u8(11)?, angle_count - 1, angles_at)?;
        let streams_at = angles_at + 10 * (clips.len() - 1);
        let still_mode = item.u8(29)?;
        Ok(Self {
            clip_id: clips[0].clip_id.clone(),
            codec_id: clips[0].codec_id.clone(),
            stc_id: clips[0].stc_id,
            is_multi_angle,
            angle_count,
            is_different_audio: angle_flags & 2 != 0,
            is_seamless_angle: angle_flags & 1 != 0,
            connection_condition: joining & 0xf,
            in_time: item.u32(12)?,
            out_time: item.u32(16)?,
            uo_mask: item.array(20)?,
            random_access_flag: item.u8(28)? & 0x80 != 0,
            still_mode,
            still_time: if still_mode == 1 { item.u16(30)? } else { 0 },
            clips,
            streams: MplsStreams::parse(&mut BitReader::new(item.from(streams_at)?.bytes()))?,
        })
    }
}

impl MplsSubPath {
    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let len = rest.take(4)?.u32(0)?;
        let path = *rest;
        rest.take(len as usize)?;
        let mut items = path.from(6)?;
        Ok(Self {
            kind: path.u8(1)?,
            is_repeat: path.u8(3)? & 1 != 0,
            sub_play_items: (0..path.u8(5)?)
                .map(|_| MplsSubPlayItem::take(&mut items))
                .collect::<Result<_>>()?,
        })
    }
}

impl MplsSubPlayItem {
    const FIXED: usize = 28;

    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let item = next_item(rest, Self::FIXED)?;
        let joining = item.u8(12)?;
        let is_multi_clip = joining & 1 != 0;
        let clip_count = if is_multi_clip { item.u8(Self::FIXED)?.max(1) } else { 1 };
        let clips_at = Self::FIXED + usize::from(is_multi_clip);
        let clips = clips(item, item.u8(13)?, clip_count - 1, clips_at)?;
        Ok(Self {
            clip_id: clips[0].clip_id.clone(),
            codec_id: clips[0].codec_id.clone(),
            stc_id: clips[0].stc_id,
            connection_condition: joining >> 1 & 0xf,
            is_multi_clip,
            clip_count,
            in_time: item.u32(14)?,
            out_time: item.u32(18)?,
            sync_play_item_id: item.u16(22)?,
            sync_pts: item.u32(24)?,
            clips,
        })
    }
}

impl MplsMark {
    fn table(mut table: Record<'_>) -> Result<Vec<Self>> {
        let count = table.take(2)?.u16(0)?;
        let marks = table.entries::<14>(count.into())?.iter().map(|mark| {
            let mark = Record::new(mark);
            Ok(Self {
                mark_type: mark.u8(1)?,
                play_item_ref: mark.u16(2)?,
                time: mark.u32(4)?,
                entry_es_pid: mark.u16(8)?,
                duration: mark.u32(10)?,
            })
        });
        marks.collect()
    }
}
