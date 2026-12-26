//! Jumps within a playlist. Each lands on the random-access point at or
//! before its target, found through the clip's EP map without reading media.

use crate::error::{Error, Result};
use crate::event::PlaybackEvent;
use crate::registers::Psr;
use crate::selection;
use crate::ticks::Ticks;

use super::{open_clip, Phase, PlaylistReader, Position};

impl PlaylistReader {
    pub fn seek_time(&mut self, time: Ticks) -> Result<Position> {
        self.settle_angle_change()?;
        let (item, packet) = self
            .timeline
            .locate_time(time)
            .ok_or_else(|| Error::out_of_range("time", time.0))?;
        self.seek_to(item, packet)
    }

    /// `chapter` is zero-based.
    pub fn seek_chapter(&mut self, chapter: usize) -> Result<Position> {
        let mark = self.timeline.chapters.get(chapter).map(|c| c.mark);
        self.seek_mark(mark.ok_or_else(|| Error::out_of_range("chapter", chapter))?)
    }

    pub fn seek_mark(&mut self, mark: usize) -> Result<Position> {
        self.settle_angle_change()?;
        let target = self
            .timeline
            .marks
            .get(mark)
            .map(|m| (m.item, m.clip_packet));
        let (item, packet) = target.ok_or_else(|| Error::out_of_range("mark", mark))?;
        self.seek_to(item, packet)
    }

    pub fn seek_item(&mut self, item: usize) -> Result<Position> {
        self.settle_angle_change()?;
        let segment = self.timeline.segments.get(item);
        let packet = segment
            .ok_or_else(|| Error::out_of_range("play item", item))?
            .start_packet;
        self.seek_to(item, packet)
    }

    /// `byte` is an offset in the reader's own packet format.
    pub fn seek_byte(&mut self, byte: u64) -> Result<Position> {
        self.settle_angle_change()?;
        let (item, packet) = self
            .timeline
            .locate_packet(byte / self.format.packet_len() as u64)
            .ok_or_else(|| Error::out_of_range("byte", byte))?;
        self.seek_to(item, packet)
    }

    pub(super) fn seek_to(&mut self, item: usize, packet: u32) -> Result<Position> {
        if item != self.item {
            self.clip = open_clip(&self.disc, &self.timeline, item)?;
            self.item = item;
        }
        self.clip.seek(packet);
        self.restart()
    }

    /// Bring everything but the clip itself in line with a new position.
    pub(super) fn restart(&mut self) -> Result<Position> {
        self.phase = Phase::Playing;
        self.left_out = 0;
        self.partial.clear();
        self.deferred = None;
        self.reset_taps();
        // The jump makes undelivered events obsolete, except these. Items and
        // chapters the caller never heard of are announced afresh.
        self.events.retain(|event| match event {
            PlaybackEvent::PlaylistStarted { .. } | PlaybackEvent::AngleChanged { .. } => true,
            PlaybackEvent::ItemStarted { .. } => {
                self.announced_item = None;
                false
            }
            PlaybackEvent::ChapterStarted { .. } => {
                self.announced_chapter = None;
                false
            }
            _ => false,
        });

        let position = self.position();
        let landed = self.title_packet();
        let marks = &self.timeline.marks;
        self.next_mark = self
            .mark_order
            .partition_point(|&m| marks[m].title_packet <= landed);

        self.events.push_back(PlaybackEvent::Seeked {
            time: position.time,
        });
        if self.announced_item != Some(self.item) {
            selection::choose_defaults(&*self.registers, self.streams(), false);
            self.announce_item(false);
        }
        self.events.push_back(PlaybackEvent::Discontinuity {
            pts_offset: self.segment().pts_offset(),
            reset: true,
        });
        self.registers
            .write(Psr::TIME, self.segment().access_time(self.clip.position()));
        if let Some(chapter) = self.timeline.chapter_at(landed) {
            self.announce_chapter(chapter);
        }
        Ok(position)
    }
}
