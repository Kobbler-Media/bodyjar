//! What a disc's metadata answers to Java: its titles, playlists and BDJOs.
//!
//! Titles are in the order of libbluray's `getTitleInfosN`: Top Menu, index titles, First Playback.
//! An unknown playlist answers with playlist 0, which the player turns into
//! `InvalidPlayListException`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use bdj_disc::bdmv::{Bdmv, IndexFile, ObjectRef};
use bdj_disc::mpls::MplsPlaylist;
use bdj_disc::{BdjoFile, Error, Result};

use crate::navigator::{BdjoAppEntry, BdjoData, PlaylistInfoData, TitleInfoData};

/// One main-path play item's span, in 45 kHz units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemGeometry {
    pub in_time: u32,
    pub out_time: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkGeometry {
    /// The mark type (0 = chapter, 1 = UO menu call, 2 = top menu).
    pub mark_type: u8,
    pub play_item_ref: u16,
    /// In the play item's own 45 kHz timebase, not relative to the playlist.
    pub time: u32,
}

/// One playlist's play items and marks, in table order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlaylistGeometry {
    pub playlist: i32,
    pub items: Vec<ItemGeometry>,
    pub marks: Vec<MarkGeometry>,
}

impl PlaylistGeometry {
    /// Where each item starts, in 45 kHz ticks from the playlist's start.
    pub fn item_positions(&self) -> Vec<u64> {
        let ends = self.items.iter().scan(0, |end, item| {
            *end += item.length();
            Some(*end)
        });
        std::iter::once(0).chain(ends).take(self.items.len()).collect()
    }

    /// Where each mark is, counted as the items are.
    pub fn mark_positions(&self) -> Vec<u64> {
        let starts = self.item_positions();
        let position = |mark: &MarkGeometry| {
            let item = usize::from(mark.play_item_ref);
            let start = starts.get(item)?;
            Some(start + u64::from(mark.time.saturating_sub(self.items[item].in_time)))
        };
        self.marks.iter().map(|mark| position(mark).unwrap_or(self.length())).collect()
    }

    /// The length of all items.
    pub fn length(&self) -> u64 {
        self.items.iter().map(ItemGeometry::length).sum()
    }

    /// The item that plays at `position` and its clip's time there.
    pub fn item_at(&self, position: u64) -> (usize, u32) {
        let starts = self.item_positions();
        let item = starts.iter().rposition(|start| *start <= position).unwrap_or(0);
        let in_time = self.items.get(item).map_or(0, |item| item.in_time);
        (item, in_time + (position - starts.get(item).unwrap_or(&0)) as u32)
    }
}

impl ItemGeometry {
    fn length(&self) -> u64 {
        self.out_time.saturating_sub(self.in_time).into()
    }
}

#[derive(Debug, Clone, Default)]
pub struct DiscStructure {
    titles: Vec<TitleInfoData>,
    playlists: HashMap<i32, PlaylistInfoData>,
    /// The BDJOs by 5-character base name (`"00001"`).
    bdjos: HashMap<String, BdjoData>,
    /// Each playlist's main-path clip ids, in play-item order.
    clip_names: HashMap<i32, Vec<String>>,
    geometry: HashMap<i32, PlaylistGeometry>,
}

/// `None` for a file the disc lacks or that does not parse; transport errors stay errors.
fn undamaged<T>(read: Result<T>) -> Result<Option<T>> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(Error::NotFound(_) | Error::Format(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

impl DiscStructure {
    /// Reads the index, the BDJOs it names and the playlists they give access to.
    /// A damaged or missing BDJO or playlist is left out, because the disc may never use it.
    pub fn from_bdmv(bdmv: &Bdmv<'_>) -> Result<DiscStructure> {
        let index = bdmv.index()?;
        let objects = [&index.first_play.object, &index.top_menu.object];
        let mut bdjos = BTreeMap::new();
        for object in objects.into_iter().chain(index.titles.iter().map(|t| &t.object)) {
            let ObjectRef::Bdj(bdj) = object else { continue };
            if bdjos.contains_key(&bdj.name) {
                continue;
            }
            if let Some(bdjo) = undamaged(bdmv.bdjo(&bdj.name))? {
                bdjos.insert(bdj.name.clone(), bdjo);
            }
        }
        let accessible = || bdjos.values().map(|b: &BdjoFile| &b.accessible_playlists);
        let mut names: Vec<String> = accessible().flat_map(|a| a.playlists.clone()).collect();
        if accessible().any(|a| a.access_to_all) {
            names.extend(bdmv.playlist_files()?);
        }
        let numbers: BTreeSet<u32> = names.iter().filter_map(|n| MplsPlaylist::parse_name(n)).collect();
        let mut playlists = BTreeMap::new();
        for n in numbers {
            if let Some(playlist) = undamaged(bdmv.mpls(&MplsPlaylist::file_name(n)))? {
                playlists.insert(n, playlist);
            }
        }
        DiscStructure::from_parts(&index, &bdjos, &playlists)
    }

    pub fn from_parts(
        index: &IndexFile,
        bdjos: &BTreeMap<String, BdjoFile>,
        playlists: &BTreeMap<u32, MplsPlaylist>,
    ) -> Result<DiscStructure> {
        let mut playlist_meta = HashMap::new();
        let mut clip_names = HashMap::new();
        let mut geometry = HashMap::new();
        for (n, pl) in playlists {
            let n = *n as i32;
            playlist_meta.insert(
                n,
                PlaylistInfoData {
                    playlist: n,
                    clip_count: pl.clip_count() as i32,
                    mark_count: pl.mark_count() as i32,
                },
            );
            clip_names.insert(
                n,
                pl.play_items.iter().map(|pi| pi.clip_id.clone()).collect(),
            );
            geometry.insert(
                n,
                PlaylistGeometry {
                    playlist: n,
                    items: pl
                        .play_items
                        .iter()
                        .map(|pi| ItemGeometry {
                            in_time: pi.in_time,
                            out_time: pi.out_time,
                        })
                        .collect(),
                    marks: pl
                        .marks
                        .iter()
                        .map(|m| MarkGeometry {
                            mark_type: m.mark_type,
                            play_item_ref: m.play_item_ref,
                            time: m.time,
                        })
                        .collect(),
                },
            );
        }

        let mut bdjo_table = HashMap::new();
        for (name, b) in bdjos {
            bdjo_table.insert(
                name.clone(),
                BdjoData {
                    name: format!("{name}.bdjo"),
                    apps: b
                        .apps
                        .iter()
                        .map(|a| BdjoAppEntry {
                            oid: a.org_id,
                            aid: u32::from(a.app_id),
                            xlet_class: a.initial_class.clone(),
                            base_dir: a.base_dir.clone(),
                        })
                        .collect(),
                },
            );
        }

        let resolve = |object: &ObjectRef| -> Vec<i32> {
            let ObjectRef::Bdj(bdj) = object else {
                return Vec::new();
            };
            let Some(b) = bdjos.get(&bdj.name) else {
                return Vec::new();
            };
            let ap = &b.accessible_playlists;
            if ap.access_to_all {
                let mut all: Vec<i32> = playlist_meta.keys().copied().collect();
                all.sort_unstable();
                return all;
            }
            ap.playlists
                .iter()
                .filter_map(|name| MplsPlaylist::parse_name(name))
                .map(|n| n as i32)
                .collect()
        };
        let mut titles = Vec::new();
        titles.push(TitleInfoData {
            title_number: 0,
            playlists: resolve(&index.top_menu.object),
        });
        for (i, t) in index.titles.iter().enumerate() {
            titles.push(TitleInfoData {
                title_number: i as i32 + 1,
                playlists: resolve(&t.object),
            });
        }
        titles.push(TitleInfoData {
            title_number: index.titles.len() as i32 + 1,
            playlists: resolve(&index.first_play.object),
        });

        Ok(DiscStructure {
            titles,
            playlists: playlist_meta,
            bdjos: bdjo_table,
            clip_names,
            geometry,
        })
    }

    /// The names `bdjo()` knows, sorted.
    pub fn bdjo_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.bdjos.keys().cloned().collect();
        names.sort();
        names
    }

    /// All titles: Top Menu, index titles, First Playback.
    pub fn title_infos(&self) -> Vec<TitleInfoData> {
        self.titles.clone()
    }

    /// One playlist's info; an unknown one answers with playlist 0.
    pub fn playlist_info(&self, playlist: i32) -> PlaylistInfoData {
        self.playlists.get(&playlist).cloned().unwrap_or_default()
    }

    /// One BDJO by its 5-character base name.
    pub fn bdjo(&self, name: &str) -> Option<BdjoData> {
        self.bdjos.get(name).cloned()
    }

    /// The playlists that could be read, sorted.
    pub fn playlist_numbers(&self) -> Vec<i32> {
        let mut ns: Vec<i32> = self.playlists.keys().copied().collect();
        ns.sort_unstable();
        ns
    }

    pub fn clip_names(&self, playlist: i32) -> Option<&Vec<String>> {
        self.clip_names.get(&playlist)
    }

    pub fn playlist_geometry(&self, playlist: i32) -> Option<&PlaylistGeometry> {
        self.geometry.get(&playlist)
    }
}