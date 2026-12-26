//! `index.bdmv`: which object plays first play, the top menu and each title.

use crate::error::{Error, Result};
use crate::record::Record;

/// Object id of an HDMV entry that plays nothing.
const NO_OBJECT: u16 = 0xffff;

#[derive(Debug, Clone)]
pub struct AppInfo {
    /// Whether to start in 3D output.
    pub initial_output_mode_preference: bool,
    /// Whether the disc has 3D content.
    pub content_exist_flag: bool,
    /// The dynamic range to start in: 0 is SDR.
    pub initial_dynamic_range_type: u8,
    /// Video format code: 1 = 480i, 2 = 576i, 3 = 480p, 4 = 1080i, 5 = 720p, 6 = 1080p, 7 = 576p.
    pub video_format: u8,
    /// Frame rate code: 1 = 23.976, 2 = 24, 3 = 25, 4 = 29.97, 6 = 50, 7 = 59.94.
    pub frame_rate: u8,
    /// Free-form data from the disc's provider.
    pub user_data: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackType {
    Movie,
    /// A menu: 1 for HDMV, 3 for BD-J.
    Interactive,
}

/// What first play or the top menu runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayItem {
    /// The object type as stored: 1 for HDMV, 2 for BD-J.
    pub object_type: u8,
    pub object: ObjectRef,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ObjectRef {
    Hdmv(HdmvRef),
    Bdj(BdjRef),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HdmvRef {
    pub playback_type: PlaybackType,
    /// Index into [`MovieObjectFile::objects`].
    pub object_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BdjRef {
    pub playback_type: PlaybackType,
    /// The BDJO file's five-character name, for [`Bdmv::bdjo`].
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct IndexFile {
    /// BDMV version as four ASCII digits: `0x30323030` is version 2.
    pub version: u32,
    /// Byte offset of the index table.
    pub index_start: u32,
    /// Byte offset of the extension data, 0 if absent.
    pub extension_data_start: u32,
    pub app_info: AppInfo,
    pub first_play: PlayItem,
    pub top_menu: PlayItem,
    pub titles: Vec<IndexTitle>,
}

#[derive(Debug, Clone)]
pub struct IndexTitle {
    pub access: TitleAccess,
    pub object: ObjectRef,
}

/// Title accessibility; the default is a title that may be shown and jumped to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TitleAccess {
    /// The user may not jump into the title.
    pub prohibited: bool,
    /// A UI does not show the title's number.
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct Title {
    /// The title number, from 1. The top menu counts as title 0.
    pub number: u16,
    pub access: TitleAccess,
    pub kind: TitleKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TitleKind {
    Hdmv {
        playback_type: PlaybackType,
        /// Index into [`MovieObjectFile::objects`].
        object_id: u16,
    },
    Bdj {
        playback_type: PlaybackType,
        /// The BDJO file's five-character name.
        bdjo_name: String,
    },
}

impl From<ObjectRef> for TitleKind {
    fn from(object: ObjectRef) -> Self {
        match object {
            ObjectRef::Hdmv(h) => TitleKind::Hdmv {
                playback_type: h.playback_type,
                object_id: h.object_id,
            },
            ObjectRef::Bdj(b) => TitleKind::Bdj {
                playback_type: b.playback_type,
                bdjo_name: b.name,
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct TitleSet {
    pub app_info: AppInfo,
    pub first_play: PlayItem,
    pub top_menu: PlayItem,
    pub titles: Vec<Title>,
}

impl TitleSet {
    /// Titles a player should offer: neither hidden nor prohibited.
    pub fn accessible(&self) -> impl Iterator<Item = &Title> {
        self.titles
            .iter()
            .filter(|t| t.access == TitleAccess::default())
    }

    pub fn bdj_titles(&self) -> impl Iterator<Item = &Title> {
        self.titles
            .iter()
            .filter(|t| matches!(t.kind, TitleKind::Bdj { .. }))
    }
}

impl IndexFile {
    pub fn parse(data: &[u8]) -> Result<Self> {
        let (file, version) = Record::open(data, b"INDX")?;
        let index_start = file.u32(8)?;
        let mut table = file.block(index_start as usize)?;
        let [first_play, top_menu] = table.entries::<12>(2)? else {
            unreachable!("two entries were asked for");
        };
        let count = table.take(2)?.u16(0)?;
        let titles = table.entries(count.into())?;
        let titles = titles.iter().map(Entry::decode).collect::<Result<Vec<_>>>()?;
        let [first_play, top_menu] = [Entry::decode(first_play)?, Entry::decode(top_menu)?];
        if titles.is_empty() && first_play.is_unused() && top_menu.is_unused() {
            return Err(Error::format("index.bdmv: empty index"));
        }
        Ok(Self {
            version,
            index_start,
            extension_data_start: file.u32(12)?,
            app_info: AppInfo::decode(file.from(44)?)?,
            first_play: first_play.into(),
            top_menu: top_menu.into(),
            titles: titles.into_iter().map(IndexTitle::from).collect(),
        })
    }
}

impl AppInfo {
    fn decode(info: Record<'_>) -> Result<Self> {
        let [modes, video] = info.array(0)?;
        Ok(Self {
            initial_output_mode_preference: modes & 0x40 != 0,
            content_exist_flag: modes & 0x20 != 0,
            initial_dynamic_range_type: modes & 0xf,
            video_format: video >> 4,
            frame_rate: video & 0xf,
            user_data: info.array(2)?,
        })
    }
}

/// One line of the index table. First play and the top menu leave the access bits zero.
struct Entry {
    object_type: u8,
    access: TitleAccess,
    object: ObjectRef,
}

impl Entry {
    fn decode(bytes: &[u8; 12]) -> Result<Self> {
        let entry = Record::new(bytes);
        let head = entry.u8(0)?;
        // The upper of the two bits only repeats the object type.
        let playback_type = match entry.u8(4)? & 0x40 {
            0 => PlaybackType::Movie,
            _ => PlaybackType::Interactive,
        };
        let object_type = head >> 6;
        let object = match object_type {
            1 => ObjectRef::Hdmv(HdmvRef { playback_type, object_id: entry.u16(6)? }),
            2 => ObjectRef::Bdj(BdjRef { playback_type, name: entry.text(6, 5)? }),
            other => return Err(Error::format(format!("index.bdmv: object type {other}"))),
        };
        let access = TitleAccess { prohibited: head & 0x10 != 0, hidden: head & 0x20 != 0 };
        Ok(Self { object_type, access, object })
    }

    fn is_unused(&self) -> bool {
        matches!(self.object, ObjectRef::Hdmv(HdmvRef { object_id: NO_OBJECT, .. }))
    }
}

impl From<Entry> for PlayItem {
    fn from(entry: Entry) -> Self {
        Self { object_type: entry.object_type, object: entry.object }
    }
}

impl From<Entry> for IndexTitle {
    fn from(entry: Entry) -> Self {
        Self { access: entry.access, object: entry.object }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_access_bits_of_a_title_are_kept() {
        for (bits, prohibited, hidden) in [(0, false, false), (1, true, false), (2, false, true), (3, true, true)] {
            let entry = [0x40 | bits << 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            assert_eq!(Entry::decode(&entry).unwrap().access, TitleAccess { prohibited, hidden }, "{bits}");
        }
    }
}
