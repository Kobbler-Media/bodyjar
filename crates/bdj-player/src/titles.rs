//! Listing a disc's playlists and guessing which one is the film.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bdj_disc::{MplsPlayItem, MplsPlaylist};

use crate::disc::Disc;
use crate::error::{Error, Result};
use crate::stream_info::{AudioCodec, VideoCodec};
use crate::ticks::Ticks;

/// Playlists that show the same stretch of a clip more often than this are
/// menu loops or decoys, not titles.
const MAX_REPEATS: usize = 2;
/// Playlists shuffling the same clips, beyond what alternate cuts explain.
const MANY_VARIANTS: usize = 4;

/// Which playlists to leave out of a listing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TitleFilter {
    pub min_duration: Ticks,
    /// Playlists identical to an earlier one.
    pub duplicates: bool,
    /// Playlists that repeat the same stretch of a clip over and over.
    pub loops: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleSummary {
    pub playlist: u32,
    pub duration: Ticks,
    pub items: usize,
    pub chapters: usize,
}

#[derive(Debug)]
pub struct TitleList {
    pub titles: Vec<TitleSummary>,
    /// The playlist that is most likely the main feature.
    pub main: Option<u32>,
    /// The main title is one of many that play the same clips in different
    /// orders. Which one is right is only known to the disc's own menus.
    pub main_is_ambiguous: bool,
    /// Playlist files that exist but could not be read.
    pub unreadable: Vec<(u32, Error)>,
}

struct Candidate {
    playlist: u32,
    mpls: Arc<MplsPlaylist>,
}

impl Disc {
    pub fn titles(&self, filter: TitleFilter) -> Result<TitleList> {
        let mut unreadable = Vec::new();
        let mut all = Vec::new();
        for playlist in self.playlists()? {
            match self.playlist(playlist) {
                Ok(mpls) => all.push(Candidate { playlist, mpls }),
                Err(error) => unreadable.push((playlist, error)),
            }
        }
        let duplicates = find_duplicates(&all);
        let is_duplicate = |c: &Candidate| duplicates.contains(&c.playlist);
        let titles = all
            .iter()
            .filter(|c| !(filter.duplicates && is_duplicate(c)))
            .filter(|c| !(filter.loops && c.is_loop()))
            .filter(|c| c.duration() >= filter.min_duration)
            .map(Candidate::summary)
            .collect();
        let films: Vec<_> = all
            .iter()
            .filter(|c| !is_duplicate(c) && !c.is_loop())
            .collect();
        let main = main_title(&films);
        Ok(TitleList {
            titles,
            main: main.map(|c| c.playlist),
            main_is_ambiguous: main.is_some_and(|main| {
                let clips = main.clip_set();
                clips.len() > 1
                    && films.iter().filter(|c| c.clip_set() == clips).count() >= MANY_VARIANTS
            }),
            unreadable,
        })
    }
}

impl Candidate {
    fn summary(&self) -> TitleSummary {
        TitleSummary {
            playlist: self.playlist,
            duration: self.duration(),
            items: self.mpls.play_items.len(),
            chapters: self.chapters(),
        }
    }

    fn duration(&self) -> Ticks {
        self.mpls
            .play_items
            .iter()
            .fold(Ticks(0), |sum, item| sum + item.duration().into())
    }

    fn chapters(&self) -> usize {
        self.mpls.marks.iter().filter(|m| m.mark_type == 1).count()
    }

    fn is_loop(&self) -> bool {
        let mut seen = HashMap::new();
        self.mpls.play_items.iter().any(|item| {
            let count = seen
                .entry((&item.clip_id, item.in_time, item.out_time))
                .or_insert(0);
            *count += 1;
            *count > MAX_REPEATS
        })
    }

    fn clip_set(&self) -> Vec<&str> {
        let mut clips: Vec<_> = self
            .mpls
            .play_items
            .iter()
            .map(|i| i.clip_id.as_str())
            .collect();
        clips.sort_unstable();
        clips
    }

    fn stream_score(&self) -> usize {
        let most = |count: fn(&MplsPlayItem) -> usize| {
            self.mpls.play_items.iter().map(count).max().unwrap_or(0)
        };
        2 * most(|i| i.streams.audio.len()) + most(|i| i.streams.pg.len())
    }

    /// (resolution class, codec generation) of the best video stream.
    fn video_rank(&self) -> (u8, u8) {
        let streams = self
            .mpls
            .play_items
            .first()
            .map(|i| &i.streams.video[..])
            .unwrap_or_default();
        let resolution = streams.iter().map(|s| match s.attributes.format {
            8 => 2,
            4 | 6 => 1,
            _ => 0,
        });
        let codec =
            streams.iter().map(
                |s| match VideoCodec::from_coding_type(s.attributes.coding_type) {
                    Some(VideoCodec::Hevc) => 2,
                    Some(VideoCodec::Mpeg1 | VideoCodec::Mpeg2) | None => 0,
                    Some(_) => 1,
                },
            );
        (resolution.max().unwrap_or(0), codec.max().unwrap_or(0))
    }

    fn has_lossless_audio(&self) -> bool {
        let streams = self
            .mpls
            .play_items
            .first()
            .map(|i| &i.streams.audio[..])
            .unwrap_or_default();
        let mut codecs = streams
            .iter()
            .filter_map(|s| AudioCodec::from_coding_type(s.attributes.coding_type));
        codecs.any(AudioCodec::is_lossless)
    }
}

/// Playlists whose content matches one with a lower number.
fn find_duplicates(all: &[Candidate]) -> HashSet<u32> {
    let mut first: HashMap<_, Vec<&Candidate>> = HashMap::new();
    let mut duplicates = HashSet::new();
    for candidate in all {
        let key = (candidate.duration(), candidate.clip_set());
        let similar = first.entry(key).or_default();
        if similar
            .iter()
            .any(|other| same_content(&other.mpls, &candidate.mpls))
        {
            duplicates.insert(candidate.playlist);
        } else {
            similar.push(candidate);
        }
    }
    duplicates
}

fn same_content(a: &MplsPlaylist, b: &MplsPlaylist) -> bool {
    let same_item = |(a, b): (&MplsPlayItem, &MplsPlayItem)| {
        a.clips == b.clips
            && a.in_time == b.in_time
            && a.out_time == b.out_time
            && a.streams == b.streams
    };
    a.play_items.len() == b.play_items.len()
        && a.marks == b.marks
        && a.sub_paths == b.sub_paths
        && a.extension == b.extension
        && a.play_items.iter().zip(&b.play_items).all(same_item)
}

/// The best picture among titles of feature length for this disc; then a
/// chaptered one, then the longest, then the one with the most to choose from.
fn main_title<'a>(films: &[&'a Candidate]) -> Option<&'a Candidate> {
    let longest = films.iter().map(|c| c.duration()).max()?;
    let rank = |c: &Candidate| {
        (
            c.video_rank(),
            c.chapters() > 1,
            c.duration(),
            c.has_lossless_audio(),
            c.stream_score(),
            std::cmp::Reverse(c.playlist),
        )
    };
    let feature_length = films.iter().filter(|c| c.duration().0 * 2 >= longest.0);
    feature_length.max_by_key(|c| rank(c)).copied()
}
