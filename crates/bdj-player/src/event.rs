use std::time::Duration;

use bdj_disc::MplsPlayItem;

use crate::selection::StreamSelection;
use crate::ticks::Ticks;
use crate::timeline::MarkKind;

/// What happens at one point of the byte stream. An event applies to the
/// bytes that follow it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackEvent {
    PlaylistStarted {
        playlist: u32,
    },
    ItemStarted {
        item: usize,
        clip_id: String,
    },
    /// Timestamps change meaning: title time (90 kHz) becomes `pts - pts_offset`. With `reset`,
    /// demuxers
    /// and decoders must also be flushed, because the data does not continue what came before.
    Discontinuity {
        pts_offset: i64,
        reset: bool,
    },
    /// Playback jumped here; `time` is where presentation resumes.
    Seeked {
        time: Ticks,
    },
    /// Zero-based.
    ChapterStarted {
        chapter: usize,
    },
    MarkReached {
        mark: usize,
        kind: MarkKind,
    },
    /// Zero-based.
    AngleChanged {
        angle: u8,
    },
    StreamsSelected(StreamSelection),
    /// Hold the last picture; reading continues after
    /// [`PlaylistReader::skip_still`](crate::PlaylistReader::skip_still) or a
    /// seek. Never carries [`Still::None`].
    Still(Still),
    /// Damaged data was skipped.
    DataLost {
        item: usize,
        clip_packet: u32,
    },
    EndOfPlaylist,
}

/// Whether playback pauses on the last picture of a play item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Still {
    #[default]
    None,
    For(Duration),
    Forever,
}

impl Still {
    pub(crate) fn from_play_item(item: &MplsPlayItem) -> Self {
        match item.still_mode {
            1 => Still::For(Duration::from_secs(item.still_time.into())),
            2 => Still::Forever,
            _ => Still::None,
        }
    }
}
