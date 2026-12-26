//! A playlist laid out as one continuous run of packets and time.

use std::sync::Arc;

use bdj_disc::{ClpiClip, MplsClip, MplsMark, MplsPlaylist};

use crate::disc::Disc;
use crate::error::{Error, Result};
use crate::event::Still;
use crate::ticks::Ticks;

/// One angle of one playlist. Packet positions count 192-byte source packets.
#[derive(Debug, Clone)]
pub struct Timeline {
    pub playlist: u32,
    /// Zero-based.
    pub angle: u8,
    pub angle_count: u8,
    pub segments: Vec<Segment>,
    /// In file order, as navigation commands number them.
    pub marks: Vec<Mark>,
    pub chapters: Vec<Chapter>,
    pub packets: u64,
    pub duration: Ticks,
    pub mpls: Arc<MplsPlaylist>,
}

/// The part of a clip that one play item (or sub-play item) presents.
#[derive(Debug, Clone)]
pub struct Segment {
    pub clip_id: String,
    pub(crate) file: String,
    /// `None` when the disc lacks the clip info; such a segment has no packets.
    pub clip: Option<Arc<ClpiClip>>,
    pub stc_id: u8,
    /// Clip packets, end exclusive.
    pub start_packet: u32,
    pub end_packet: u32,
    /// Clip times, 45 kHz.
    pub in_time: u32,
    pub out_time: u32,
    pub title_packet: u64,
    pub title_time: Ticks,
    /// Whether decoding carries on from the previous segment without a reset.
    pub seamless: bool,
    pub still: Still,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    Chapter,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub kind: MarkKind,
    pub item: usize,
    pub clip_packet: u32,
    pub title_packet: u64,
    pub title_time: Ticks,
    pub duration: Ticks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// Index into [`Timeline::marks`].
    pub mark: usize,
    pub start: Ticks,
    pub duration: Ticks,
    pub title_packet: u64,
}

impl Timeline {
    pub(crate) fn build(disc: &Disc, playlist: u32, angle: u8) -> Result<Self> {
        let mpls = disc.playlist(playlist)?;
        let mut layout = Layout::default();
        for item in &mpls.play_items {
            let clip = item.clips.get(usize::from(angle)).unwrap_or(&item.clips[0]);
            let still = Still::from_play_item(item);
            layout.push(
                disc,
                clip,
                item.connection_condition,
                (item.in_time, item.out_time),
                still,
            )?;
        }
        if layout.segments.is_empty() {
            return Err(Error::PlaylistEmpty(playlist));
        }
        let angle_count = mpls
            .play_items
            .iter()
            .map(|i| i.angle_count)
            .max()
            .unwrap_or(1);
        if angle >= angle_count {
            return Err(Error::out_of_range("angle", angle));
        }
        let marks: Vec<_> = mpls
            .marks
            .iter()
            .map(|m| place_mark(&layout.segments, m))
            .collect();
        Ok(Self {
            playlist,
            angle,
            angle_count,
            chapters: chapters(&marks, layout.duration),
            marks,
            segments: layout.segments,
            packets: layout.packets,
            duration: layout.duration,
            mpls,
        })
    }

    /// The segment and clip packet to start from to present `time`.
    pub fn locate_time(&self, time: Ticks) -> Option<(usize, u32)> {
        let item = self
            .segments
            .iter()
            .position(|s| time < s.title_time + s.duration())?;
        let segment = &self.segments[item];
        let clip_time = segment.in_time + (time - segment.title_time).0 as u32;
        Some((item, segment.access_packet(clip_time)))
    }

    /// The segment and access point at or before title packet `packet`.
    pub fn locate_packet(&self, packet: u64) -> Option<(usize, u32)> {
        let item = self
            .segments
            .iter()
            .position(|s| packet < s.title_packet + s.packets())?;
        let segment = &self.segments[item];
        let clip_packet = segment.start_packet + (packet - segment.title_packet) as u32;
        let access = segment
            .clip
            .as_ref()
            .and_then(|c| c.access_point(clip_packet));
        Some((
            item,
            access.map_or(0, |e| e.packet).max(segment.start_packet),
        ))
    }

    /// The chapter playing at `title_packet`.
    pub fn chapter_at(&self, title_packet: u64) -> Option<usize> {
        let current = self
            .chapters
            .iter()
            .rposition(|c| c.title_packet <= title_packet);
        current.or((!self.chapters.is_empty()).then_some(0))
    }
}

impl Segment {
    pub fn packets(&self) -> u64 {
        u64::from(self.end_packet - self.start_packet)
    }

    pub fn duration(&self) -> Ticks {
        Ticks::from(self.out_time.saturating_sub(self.in_time))
    }

    /// What to subtract from this segment's PTS (90 kHz) to get title time.
    pub fn pts_offset(&self) -> i64 {
        2 * i64::from(self.in_time) - self.title_time.as_90k() as i64
    }

    pub(crate) fn title_packet_at(&self, clip_packet: u32) -> u64 {
        // A reader may start a few packets early to include the program tables.
        (self.title_packet + u64::from(clip_packet)).saturating_sub(u64::from(self.start_packet))
    }

    /// Title time of a clip time.
    pub(crate) fn title_time_at(&self, clip_time: u32) -> Ticks {
        let clip_time = clip_time.clamp(self.in_time, self.out_time.max(self.in_time));
        self.title_time + Ticks::from(clip_time - self.in_time)
    }

    /// Clip time of the access point at or before `clip_packet`.
    pub(crate) fn access_time(&self, clip_packet: u32) -> u32 {
        let access = self.clip.as_ref().and_then(|c| c.access_point(clip_packet));
        access.map_or(self.in_time, |e| e.time.max(self.in_time))
    }

    /// The access point from which `clip_time` can be presented.
    pub(crate) fn access_packet(&self, clip_time: u32) -> u32 {
        match &self.clip {
            Some(_) if clip_time >= self.out_time => self.end_packet,
            Some(clip) => clip
                .packet_at_or_before(clip_time, self.stc_id)
                .max(self.start_packet),
            None => self.start_packet,
        }
    }
}

/// Lays segments end to end.
#[derive(Default)]
pub(crate) struct Layout {
    pub segments: Vec<Segment>,
    pub packets: u64,
    pub duration: Ticks,
}

impl Layout {
    pub fn push(
        &mut self,
        disc: &Disc,
        reference: &MplsClip,
        connection: u8,
        (in_time, out_time): (u32, u32),
        still: Still,
    ) -> Result<()> {
        let seamless = matches!(connection, 5 | 6);
        let stc_id = reference.stc_id;
        let clip = match disc.clip(&reference.clip_id) {
            Ok(clip) => Some(clip),
            Err(Error::ClipMissing(_)) => None,
            Err(error) => return Err(error),
        };
        let (start_packet, end_packet) = clip.as_ref().map_or((0, 0), |clip| {
            let start = clip.packet_at_or_before(in_time, stc_id);
            // The tables ahead of a clip's first access point go with it.
            let has_earlier = start
                .checked_sub(1)
                .and_then(|packet| clip.access_point(packet))
                .is_some();
            let whole = seamless || self.segments.is_empty() && !has_earlier;
            let start = if whole { 0 } else { start };
            (start, clip.packet_after(out_time, stc_id).max(start))
        });
        let extension = if reference.codec_id == "FMTS" {
            "fmts"
        } else {
            "m2ts"
        };
        let segment = Segment {
            clip_id: reference.clip_id.clone(),
            file: format!("{}.{extension}", reference.clip_id),
            clip,
            stc_id,
            start_packet,
            end_packet,
            in_time,
            out_time,
            title_packet: self.packets,
            title_time: self.duration,
            seamless,
            still,
        };
        self.packets += segment.packets();
        self.duration = self.duration + segment.duration();
        self.segments.push(segment);
        Ok(())
    }
}

fn place_mark(segments: &[Segment], mark: &MplsMark) -> Mark {
    let item = usize::from(mark.play_item_ref);
    let item = if item < segments.len() { item } else { 0 };
    let segment = &segments[item];
    let clip_packet = segment.clip.as_ref().map_or(segment.start_packet, |clip| {
        clip.packet_at_or_before(mark.time, segment.stc_id)
            .max(segment.start_packet)
    });
    Mark {
        kind: if mark.mark_type == 1 {
            MarkKind::Chapter
        } else {
            MarkKind::Link
        },
        item,
        clip_packet,
        title_packet: segment.title_packet_at(clip_packet),
        title_time: segment.title_time_at(mark.time),
        duration: Ticks::from(mark.duration),
    }
}

/// Chapters run to the next chapter mark unless the disc says otherwise.
fn chapters(marks: &[Mark], end: Ticks) -> Vec<Chapter> {
    let entries: Vec<_> = marks
        .iter()
        .enumerate()
        .filter(|(_, m)| m.kind == MarkKind::Chapter)
        .collect();
    let mut chapters = Vec::with_capacity(entries.len());
    for (i, (index, mark)) in entries.iter().enumerate() {
        let next = entries.get(i + 1).map_or(end, |(_, next)| next.title_time);
        chapters.push(Chapter {
            mark: *index,
            start: mark.title_time,
            duration: if mark.duration == Ticks(0) {
                next - mark.title_time
            } else {
                mark.duration
            },
            title_packet: mark.title_packet,
        });
    }
    chapters
}
