//! Everything a host shows about one playlist.

use bdj_disc::{HdrMetadata, MplsStreams, MplsSubPath};

use crate::disc::Disc;
use crate::error::Result;
use crate::event::Still;
use crate::ticks::Ticks;
use crate::timeline::{Chapter, Mark, Segment, Timeline};

#[derive(Debug, Clone)]
pub struct TitleInfo {
    pub playlist: u32,
    pub duration: Ticks,
    /// Length in packets; multiply by the packet size for bytes.
    pub packets: u64,
    pub angle_count: u8,
    pub chapters: Vec<Chapter>,
    pub marks: Vec<Mark>,
    pub clips: Vec<ClipInfo>,
    pub sub_paths: Vec<SubPathInfo>,
    /// Present when the playlist has a 3D version.
    pub stereo: Option<Stereo3d>,
    pub hdr: Vec<HdrMetadata>,
    /// The disc asks to be told when HDR is converted to SDR.
    pub sdr_conversion_notification: bool,
}

#[derive(Debug, Clone)]
pub struct ClipInfo {
    pub clip_id: String,
    pub packets: u64,
    pub title_time: Ticks,
    pub in_time: u32,
    pub out_time: u32,
    pub still: Still,
    pub streams: MplsStreams,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubPathInfo {
    pub kind: SubPathKind,
    pub clip_ids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubPathKind {
    SlideshowAudio,
    Menu,
    TextSubtitles,
    OutOfMuxStreams,
    AsyncPip,
    SyncPip,
    StereoDependentView,
    DolbyVision,
    Other(u8),
}

/// A 3D playlist: the main clips hold one eye, these the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stereo3d {
    /// Clips with the MVC dependent view, one per play item.
    pub dependent_clips: Vec<String>,
    /// Whether the main clips are the right eye.
    pub base_is_right_eye: bool,
    /// Whether every play item has an interleaved `.ssif` file.
    pub interleaved: bool,
}

impl SubPathKind {
    pub(crate) fn from_code(code: u8) -> Self {
        match code {
            2 => Self::SlideshowAudio,
            3 => Self::Menu,
            4 => Self::TextSubtitles,
            5 => Self::OutOfMuxStreams,
            6 => Self::AsyncPip,
            7 => Self::SyncPip,
            8 => Self::StereoDependentView,
            10 => Self::DolbyVision,
            other => Self::Other(other),
        }
    }

    /// Whether players load the whole clip up front instead of following the
    /// main path.
    pub(crate) fn is_preloaded(self) -> bool {
        matches!(self, Self::Menu | Self::TextSubtitles)
    }
}

impl Disc {
    pub fn title_info(&self, playlist: u32, angle: u8) -> Result<TitleInfo> {
        Ok(TitleInfo::new(self, self.timeline(playlist, angle)?))
    }
}

impl TitleInfo {
    fn new(disc: &Disc, timeline: Timeline) -> Self {
        let mpls = &timeline.mpls;
        let clips = timeline.segments.iter().zip(&mpls.play_items);
        let clips = clips
            .map(|(segment, item)| ClipInfo::new(segment, item.streams.clone()))
            .collect();
        let all_sub_paths = || mpls.sub_paths.iter().chain(&mpls.extension.sub_paths);
        let stereo = all_sub_paths().find(|p| p.kind == 8).map(|path| Stereo3d {
            dependent_clips: clip_ids(path),
            base_is_right_eye: mpls.app_info.mvc_base_view_r_flag,
            interleaved: has_interleaved_files(disc, &timeline),
        });
        Self {
            playlist: timeline.playlist,
            duration: timeline.duration,
            packets: timeline.packets,
            angle_count: timeline.angle_count,
            clips,
            sub_paths: all_sub_paths()
                .map(|path| SubPathInfo {
                    kind: SubPathKind::from_code(path.kind),
                    clip_ids: clip_ids(path),
                })
                .collect(),
            stereo,
            hdr: mpls.extension.hdr_metadata.clone(),
            sdr_conversion_notification: mpls.app_info.sdr_conversion_notification_flag,
            chapters: timeline.chapters,
            marks: timeline.marks,
        }
    }
}

impl ClipInfo {
    fn new(segment: &Segment, mut streams: MplsStreams) -> Self {
        // Only the clip info knows the aspect ratio.
        let in_clip = segment
            .clip
            .iter()
            .flat_map(|c| &c.programs)
            .flat_map(|p| &p.streams);
        for known in in_clip {
            let video = streams
                .video
                .iter_mut()
                .chain(&mut streams.secondary_video)
                .chain(&mut streams.dolby_vision);
            for stream in video.filter(|s| s.pid == known.pid) {
                stream.attributes.aspect = known.attributes.aspect;
            }
        }
        Self {
            clip_id: segment.clip_id.clone(),
            packets: segment.packets(),
            title_time: segment.title_time,
            in_time: segment.in_time,
            out_time: segment.out_time,
            still: segment.still,
            streams,
        }
    }
}

fn clip_ids(path: &MplsSubPath) -> Vec<String> {
    path.sub_play_items
        .iter()
        .map(|item| item.clip_id.clone())
        .collect()
}

fn has_interleaved_files(disc: &Disc, timeline: &Timeline) -> bool {
    let files = disc.files().list("/BDMV/STREAM/SSIF").unwrap_or_default();
    timeline.segments.iter().all(|segment| {
        let name = format!("{}.ssif", segment.clip_id);
        files.iter().any(|f| f.name.eq_ignore_ascii_case(&name))
    })
}
