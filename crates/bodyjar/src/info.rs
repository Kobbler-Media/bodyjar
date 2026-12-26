//! What a disc says about itself.

use bdj_disc::bdmv::{IndexFile, ObjectRef, PlayItem, PlaybackType};
use bdj_disc::{DiscFiles, DiscLibrary};

const ID_PATHS: [&str; 2] = ["/CERTIFICATE/id.bdmv", "/CERTIFICATE/BACKUP/id.bdmv"];
const NO_OBJECT: u16 = 0xffff;

/// One entry of the disc's title table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TitleEntry {
    pub name: Option<String>,
    pub bdj: bool,
    pub interactive: bool,
    pub accessible: bool,
    pub hidden: bool,
    /// Movie object number, or BDJO file number.
    pub object: u32,
}

#[derive(Clone, Debug, Default)]
pub struct DiscInfo {
    /// The volume label of an image.
    pub volume_id: Option<String>,
    /// The name in the disc's metadata, in English if there is a choice.
    pub name: Option<String>,
    pub library: Vec<DiscLibrary>,
    pub index: Option<IndexFile>,
    pub first_play: Option<TitleEntry>,
    pub top_menu: Option<TitleEntry>,
    /// Title 1 comes first.
    pub titles: Vec<TitleEntry>,
    pub organisation_id: [u8; 4],
    pub disc_id: [u8; 16],
}

impl DiscInfo {
    pub(crate) fn read(files: &dyn DiscFiles, index: Option<IndexFile>, volume_id: Option<String>) -> Self {
        let library = DiscLibrary::load(files).unwrap_or_default();
        let preferred = library.iter().find(|l| l.language == "eng").or(library.first());
        let title_names = preferred.map(|l| l.titles.clone()).unwrap_or_default();
        let name = preferred.map(|l| l.name.clone()).filter(|n| !n.is_empty());
        let (organisation_id, disc_id) = ids(files).unwrap_or_default();
        let titles = index.iter().flat_map(|index| &index.titles).enumerate().map(|(i, title)| {
            let name = title_names.iter().find(|(n, _)| *n as usize == i + 1);
            TitleEntry {
                name: name.map(|(_, name)| name.clone()),
                accessible: !title.access.prohibited,
                hidden: title.access.hidden,
                ..entry(&title.object)
            }
        });
        Self {
            titles: titles.collect(),
            first_play: index.as_ref().and_then(|i| special(&i.first_play)),
            top_menu: index.as_ref().and_then(|i| special(&i.top_menu)),
            volume_id,
            name,
            library,
            index,
            organisation_id,
            disc_id,
        }
    }

    pub fn has_bdj(&self) -> bool {
        self.first_play.iter().chain(&self.top_menu).chain(&self.titles).any(|t| t.bdj)
    }
}

fn entry(object: &ObjectRef) -> TitleEntry {
    let (bdj, playback_type, object) = match object {
        ObjectRef::Hdmv(hdmv) => (false, hdmv.playback_type, hdmv.object_id.into()),
        ObjectRef::Bdj(bdj) => (true, bdj.playback_type, bdj.name.parse().unwrap_or(0)),
    };
    TitleEntry {
        name: None,
        bdj,
        interactive: playback_type == PlaybackType::Interactive,
        accessible: true,
        hidden: false,
        object,
    }
}

fn special(item: &PlayItem) -> Option<TitleEntry> {
    match &item.object {
        ObjectRef::Hdmv(hdmv) if hdmv.object_id == NO_OBJECT => None,
        object => Some(entry(object)),
    }
}

/// The organisation and disc numbers BD-J storage is named after.
fn ids(files: &dyn DiscFiles) -> Option<([u8; 4], [u8; 16])> {
    let data = ID_PATHS.iter().find_map(|path| files.read(path).ok())?;
    if !data.starts_with(b"BDID") {
        return None;
    }
    Some((*data.get(40..)?.first_chunk()?, *data.get(44..)?.first_chunk()?))
}
