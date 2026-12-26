//! Opening, leaving and moving around in playlists.

use std::sync::Arc;

use bdj_hdmv::registers::psr;
use bdj_platform::navigator::BdjEvent;
use bdj_player::{
    DefaultStreams, PacketFormat, PlaybackEvent, PlaylistReader, ReadOutcome, ReaderOptions, Ticks,
};

use super::{Core, Landing, TitleKind};
use crate::clock::{Cue, Epoch};
use crate::error::{Error, Result};
use crate::event::{self, Event};
use crate::registers::ReaderRegisters;
use crate::uo::{Restriction, UserOperation, UserOperations};

/// Leaving a playlist with no more than this many packets to go counts as
/// having finished it.
const ALMOST_DONE: u64 = 100;

impl Core {
    /// Opens a playlist on the angle (from zero) and shows its start.
    pub fn open_playlist(&mut self, playlist: u32, angle: u8) -> Result<()> {
        if self.closed {
            return Err(Error::Closed);
        }
        self.close_playlist();
        let menus_choose = self.kind != TitleKind::None;
        let options = ReaderOptions {
            format: PacketFormat::M2ts,
            angle,
            default_streams: if menus_choose { DefaultStreams::Keep } else { DefaultStreams::ByLanguage },
            registers: Arc::new(ReaderRegisters(self.registers.clone())),
        };
        self.reader = Some(PlaylistReader::open(&self.disc, playlist, options)?);
        self.ended = false;
        self.end_told = false;
        self.settle_reader();
        // A new demuxer needs these even if they stay the same.
        self.tell(Event::AudioStream(self.registers.psr_read(psr::PRIMARY_AUDIO)));
        if self.announced {
            let events = &mut self.events;
            event::subtitles(self.registers.psr_read(psr::PG_STREAM), |e| events.push_back(e));
        }
        Ok(())
    }

    pub fn close_playlist(&mut self) {
        let Some(reader) = self.reader.take() else { return };
        self.prepared = false;
        if self.ended {
            self.clock.forget_cues();
        } else {
            let left = reader.len() - reader.position().byte;
            if left > ALMOST_DONE * PacketFormat::M2ts.packet_len() as u64 {
                self.tell(Event::PlaylistStop);
            }
            self.clock.flush();
        }
        self.drop_streams();
        self.paint();
        self.playlist_operations = UserOperations::default();
    }

    pub fn reader(&self) -> Result<&PlaylistReader> {
        self.reader.as_ref().ok_or(Error::NothingPlaying)
    }

    /// Runs one of the reader's jumps and tells everyone where it landed.
    pub fn jump(
        &mut self,
        to: impl FnOnce(&mut PlaylistReader) -> bdj_player::Result<()>,
    ) -> Result<()> {
        to(self.reader.as_mut().ok_or(Error::NothingPlaying)?)?;
        self.ended = false;
        self.end_told = false;
        self.settle_reader();
        Ok(())
    }

    pub fn seek_time(&mut self, time: Ticks) -> Result<()> {
        self.jump(|r| r.seek_time(time).map(drop))
    }

    /// Checks the disc's mask for an operation of the host's.
    pub fn check(&mut self, operation: UserOperation, from: Restriction) -> Result<()> {
        if self.kind != TitleKind::None
            && self.restriction >= from
            && self.operations().forbids(operation)
        {
            self.tell_java(BdjEvent::UoMasked, operation as i32);
            return Err(Error::Forbidden(operation));
        }
        Ok(())
    }

    /// Takes the events of an open or a jump, which need no reading.
    pub(super) fn settle_reader(&mut self) {
        while let Some(reader) = &mut self.reader {
            match reader.read(&mut []) {
                Ok(ReadOutcome::Event(event)) => self.on_reader_event(event),
                _ => break,
            }
        }
        self.publish_writes();
    }

    pub(super) fn on_reader_event(&mut self, event: PlaybackEvent) {
        match event {
            PlaybackEvent::PlaylistStarted { .. } => self.landing = Landing::Opened,
            PlaybackEvent::ItemStarted { item, .. } => {
                if self.landing == Landing::Jumped {
                    self.clock.flush();
                }
                self.begin_epoch(item, None);
            }
            PlaybackEvent::Seeked { time } => {
                self.tell(Event::Seek(time.0 as u32));
                self.tell_java(BdjEvent::Seek, time.0 as i32);
                self.landing = Landing::Jumped;
                self.clock.flush();
                self.restart_graphics();
                if let Some(position) = self.reader.as_ref().map(|r| r.position()) {
                    self.begin_epoch(position.item, Some(position.time));
                }
            }
            PlaybackEvent::Discontinuity { pts_offset, reset } => {
                if reset && self.landing == Landing::Continuing {
                    self.tell(Event::Discontinuity { clip_time: self.in_time() });
                }
                self.landing = Landing::Continuing;
                self.tell(Event::Timestamps { pts_offset, reset });
                if let Some(epoch) = self.clock.reading_mut() {
                    epoch.reset |= reset;
                }
            }
            PlaybackEvent::MarkReached { mark, .. } => {
                self.tell(Event::PlayMark(mark as u32));
                self.cue_mark(mark);
            }
            PlaybackEvent::DataLost { .. } => self.tell(Event::ReadError),
            PlaybackEvent::ChapterStarted { .. }
            | PlaybackEvent::AngleChanged { .. }
            | PlaybackEvent::StreamsSelected(_)
            | PlaybackEvent::Still(_)
            | PlaybackEvent::EndOfPlaylist => {}
        }
        self.publish_writes();
    }

    fn in_time(&self) -> u32 {
        let segment = self.reader.as_ref().map(|r| (r.timeline(), r.position().item));
        segment.map_or(0, |(timeline, item)| timeline.segments[item].in_time)
    }

    fn begin_epoch(&mut self, item: usize, time: Option<Ticks>) {
        let now = self.now();
        let Some(reader) = &self.reader else { return };
        let timeline = reader.timeline().clone();
        let segment = &timeline.segments[item];
        let landing = time.map_or(segment.in_time, |time| {
            segment.in_time + (time - segment.title_time).0 as u32
        });
        self.clock.begin(Epoch::new(item, segment, landing, false), now);
        self.playlist_operations = UserOperations::from_bytes(timeline.mpls.app_info.uo_mask)
            | UserOperations::from_bytes(timeline.mpls.play_items[item].uo_mask);
        self.follow_streams();
    }

    fn cue_mark(&mut self, mark: usize) {
        if self.kind != TitleKind::Bdj {
            return;
        }
        let Some(reader) = &self.reader else { return };
        let timeline = reader.timeline();
        let segment = &timeline.segments[timeline.marks[mark].item];
        let time = timeline.marks[mark].title_time - segment.title_time;
        let pts = 2 * (i64::from(segment.in_time) + time.0 as i64);
        if let Some(epoch) = self.clock.reading_mut() {
            epoch.cues.push_back(Cue::Mark { index: mark as u32, pts });
        }
    }

    /// The title time on screen.
    pub fn shown_time(&self) -> Ticks {
        self.clock.title_time(self.now()).unwrap_or_default()
    }
}
