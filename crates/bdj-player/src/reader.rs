//! Streams a playlist as transport-stream packets.

mod angle;
mod seek;

use std::collections::VecDeque;
use std::io::Read;
use std::sync::Arc;

use bdj_disc::{MplsStream, MplsStreams};

use crate::clip_reader::{ClipReader, Load};
use crate::disc::Disc;
use crate::error::{Error, Result};
use crate::event::{PlaybackEvent, Still};
use crate::pes::{PesAssembler, PesPacket};
use crate::registers::{PlayerRegisters, Psr, RegisterFile};
use crate::selection::{self, DefaultStreams, StreamSelection};
use crate::ticks::Ticks;
use crate::timeline::{MarkKind, Segment, Timeline};
use crate::ts::{SourcePacket, SOURCE_PACKET, TS_PACKET};

use self::angle::AngleChange;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PacketFormat {
    /// 192-byte source packets, as in `.m2ts` files.
    #[default]
    M2ts,
    /// Plain 188-byte transport-stream packets.
    Ts,
}

impl PacketFormat {
    pub fn packet_len(self) -> usize {
        match self {
            PacketFormat::M2ts => SOURCE_PACKET,
            PacketFormat::Ts => TS_PACKET,
        }
    }

    pub(crate) fn encode(self, source_packet: &SourcePacket) -> &[u8] {
        &source_packet[SOURCE_PACKET - self.packet_len()..]
    }
}

pub struct ReaderOptions {
    pub format: PacketFormat,
    /// Zero-based.
    pub angle: u8,
    pub default_streams: DefaultStreams,
    /// Share these with the menu side; by default the reader has its own.
    pub registers: Arc<dyn PlayerRegisters>,
}

impl Default for ReaderOptions {
    fn default() -> Self {
        Self {
            format: PacketFormat::default(),
            angle: 0,
            default_streams: DefaultStreams::default(),
            registers: Arc::new(RegisterFile::default()),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ReadOutcome {
    /// This many bytes were written to the buffer.
    Data(usize),
    Event(PlaybackEvent),
    /// Holding a still; see [`PlaylistReader::skip_still`].
    Still(Still),
    /// Nothing left. Seeking back is possible.
    End,
}

/// The reader's place in the playlist.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// Offset in the byte stream, in the reader's packet format.
    pub byte: u64,
    /// The same, but moving only by what was read, until the next jump. An item can be over before its last packet,
    /// and a player must not take the packets left out for a jump.
    pub read: u64,
    pub item: usize,
    pub time: Ticks,
}

/// Reads one playlist as a continuous byte stream. Events arrive in band, so each one marks an
/// exact
/// position in the bytes.
pub struct PlaylistReader {
    disc: Arc<Disc>,
    format: PacketFormat,
    registers: Arc<dyn PlayerRegisters>,
    timeline: Arc<Timeline>,
    item: usize,
    clip: ClipReader,
    phase: Phase,
    events: VecDeque<PlaybackEvent>,
    /// Indexes into the timeline's marks, by position.
    mark_order: Vec<usize>,
    next_mark: usize,
    /// The rest of a packet that did not fit the caller's buffer.
    partial: Vec<u8>,
    deferred: Option<Error>,
    taps: Vec<Tap>,
    angle_change: Option<AngleChange>,
    /// Packets left out at the ends of items since the last jump.
    left_out: u64,
    selection: StreamSelection,
    /// The last item and chapter an event was queued for.
    announced_item: Option<usize>,
    announced_chapter: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Playing,
    Still(Still),
    Ended,
}

struct Tap {
    assembler: PesAssembler,
    sink: Box<dyn FnMut(PesPacket) + Send>,
}

impl PlaylistReader {
    pub fn open(disc: &Arc<Disc>, playlist: u32, options: ReaderOptions) -> Result<Self> {
        let timeline = Arc::new(disc.timeline(playlist, options.angle)?);
        let first = &timeline.segments[0];
        let mut clip = open_clip(disc, &timeline, 0)?;
        clip.seek(first.start_packet);
        let mut reader = Self {
            disc: disc.clone(),
            format: options.format,
            registers: options.registers,
            item: 0,
            clip,
            phase: Phase::Playing,
            events: VecDeque::from([PlaybackEvent::PlaylistStarted { playlist }]),
            mark_order: mark_order(&timeline),
            next_mark: 0,
            timeline,
            partial: Vec::new(),
            deferred: None,
            taps: Vec::new(),
            angle_change: None,
            left_out: 0,
            selection: StreamSelection::default(),
            announced_item: None,
            announced_chapter: None,
        };
        reader.registers.write(Psr::PLAYLIST, playlist);
        reader
            .registers
            .write(Psr::ANGLE, u32::from(options.angle) + 1);
        reader.registers.write(Psr::CHAPTER, 0xFFFF);
        reader.announce_item(true);
        let by_language = options.default_streams == DefaultStreams::ByLanguage;
        selection::choose_defaults(&*reader.registers, reader.streams(), by_language);
        if let Some(chapter) = reader.timeline.chapter_at(reader.title_packet()) {
            reader.announce_chapter(chapter);
        }
        Ok(reader)
    }

    /// Fill `buf` up to the next event, or return that event.
    pub fn read(&mut self, buf: &mut [u8]) -> Result<ReadOutcome> {
        let mut done = self.drain_partial(buf);
        loop {
            if done == buf.len() && done > 0 {
                return Ok(ReadOutcome::Data(done));
            }
            self.queue_due_events();
            let blocked =
                !self.events.is_empty() || self.deferred.is_some() || self.phase != Phase::Playing;
            if blocked && done > 0 {
                return Ok(ReadOutcome::Data(done));
            }
            if let Some(event) = self.events.pop_front() {
                return Ok(ReadOutcome::Event(event));
            }
            if let Some(error) = self.deferred.take() {
                return Err(error);
            }
            match self.phase {
                Phase::Playing if buf.is_empty() => return Ok(ReadOutcome::Data(0)),
                Phase::Playing => {}
                Phase::Still(still) => return Ok(ReadOutcome::Still(still)),
                Phase::Ended => return Ok(ReadOutcome::End),
            }
            if self.clip.packets().is_empty() {
                if let Err(error) = self.advance() {
                    self.deferred = Some(error);
                }
            } else {
                done += self.copy_packets(&mut buf[done..]);
            }
        }
    }

    /// The playlist as plain bytes. Stills are passed over; every event goes
    /// to `on_event` just before the bytes it applies to.
    pub fn bytes<F: FnMut(PlaybackEvent)>(&mut self, on_event: F) -> ByteStream<'_, F> {
        ByteStream {
            reader: self,
            on_event,
        }
    }

    /// Move on from a still, whatever its length; true if there was one.
    pub fn skip_still(&mut self) -> Result<bool> {
        if !matches!(self.phase, Phase::Still(_)) {
            return Ok(false);
        }
        self.phase = Phase::Playing;
        self.next_item()?;
        Ok(true)
    }

    pub fn timeline(&self) -> &Arc<Timeline> {
        &self.timeline
    }

    /// The length of the byte stream.
    pub fn len(&self) -> u64 {
        self.timeline.packets * self.format.packet_len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.timeline.packets == 0
    }

    pub fn position(&self) -> Position {
        let segment = self.segment();
        let clip_time = match self.clip.latest_pts() {
            Some(pts) => (pts / 2) as u32,
            None => segment.access_time(self.clip.position()),
        };
        let packet_len = self.format.packet_len() as u64;
        let byte = self.title_packet() * packet_len - self.partial.len() as u64;
        Position {
            byte,
            read: byte.saturating_sub(self.left_out * packet_len),
            item: self.item,
            time: segment.title_time_at(clip_time),
        }
    }

    /// The highest PTS read from the current clip since it was entered.
    pub fn latest_pts(&self) -> Option<u64> {
        self.clip.latest_pts()
    }

    /// Report the PTS (90 kHz) on screen, which menus read as the current
    /// time. The reader itself runs ahead by whatever the host buffers.
    pub fn report_presented(&self, pts: u64) {
        self.registers.write(Psr::TIME, (pts / 2) as u32);
    }

    /// Receive every complete PES packet of `pid` as it is read.
    pub fn add_tap(&mut self, pid: u16, sink: impl FnMut(PesPacket) + Send + 'static) {
        self.taps.push(Tap {
            assembler: PesAssembler::new(pid),
            sink: Box::new(sink),
        });
    }

    pub fn remove_taps(&mut self, pid: u16) {
        self.taps.retain(|tap| tap.assembler.pid() != pid);
    }

    /// The current play item's stream table.
    pub fn streams(&self) -> &MplsStreams {
        &self.timeline.mpls.play_items[self.item].streams
    }

    pub fn selection(&self) -> StreamSelection {
        StreamSelection::read(&*self.registers, self.streams())
    }

    pub fn selected_audio(&self) -> Option<&MplsStream> {
        self.selection().audio.map(|i| &self.streams().audio[i])
    }

    pub fn selected_subtitle(&self) -> Option<&MplsStream> {
        self.selection().subtitle.map(|i| &self.streams().pg[i])
    }

    pub fn select_audio(&mut self, index: usize) -> Result<()> {
        if index >= self.streams().audio.len() {
            return Err(Error::out_of_range("audio stream", index));
        }
        selection::select_audio(&*self.registers, index);
        Ok(())
    }

    /// Show a subtitle stream, or none.
    pub fn select_subtitle(&mut self, index: Option<usize>) -> Result<()> {
        match index {
            Some(index) if index >= self.streams().pg.len() => {
                return Err(Error::out_of_range("subtitle stream", index));
            }
            Some(index) => selection::select_subtitle(&*self.registers, index, true),
            None => selection::hide_subtitles(&*self.registers),
        }
        Ok(())
    }

    fn segment(&self) -> &Segment {
        &self.timeline.segments[self.item]
    }

    fn title_packet(&self) -> u64 {
        self.segment().title_packet_at(self.clip.position())
    }

    fn drain_partial(&mut self, buf: &mut [u8]) -> usize {
        let n = self.partial.len().min(buf.len());
        buf[..n].copy_from_slice(&self.partial[..n]);
        self.partial.drain(..n);
        n
    }

    /// Copy loaded packets up to the next mark, keeping back what is left of
    /// a packet that only partly fits.
    fn copy_packets(&mut self, buf: &mut [u8]) -> usize {
        let size = self.format.packet_len();
        let to_mark = match self.mark_order.get(self.next_mark) {
            Some(&mark) => self.timeline.marks[mark].title_packet - self.title_packet(),
            None => u64::MAX,
        };
        let packets = self.clip.packets();
        let wanted = buf.len().div_ceil(size).min(packets.len());
        let count = (wanted as u64).min(to_mark) as usize;
        let mut done = 0;
        for packet in &packets[..count] {
            let packet = self.format.encode(packet);
            let n = size.min(buf.len() - done);
            buf[done..done + n].copy_from_slice(&packet[..n]);
            self.partial.extend_from_slice(&packet[n..]);
            done += n;
        }
        self.clip.take(count as u32);
        done
    }

    /// Load more of the current clip, or move past its end.
    fn advance(&mut self) -> Result<()> {
        match self.clip.load()? {
            Load::Ready => {
                let packets = self.clip.packets();
                for tap in &mut self.taps {
                    tap.assembler.push(packets, &mut tap.sink);
                }
            }
            Load::Damaged => {
                self.reset_taps();
                self.events.push_back(PlaybackEvent::DataLost {
                    item: self.item,
                    clip_packet: self.clip.position(),
                });
            }
            Load::End if self.angle_change.is_some() => self.finish_angle_change()?,
            Load::End => self.finish_item()?,
        }
        Ok(())
    }

    fn finish_item(&mut self) -> Result<()> {
        self.flush_taps();
        match self.segment().still {
            Still::None => self.next_item(),
            still => {
                self.phase = Phase::Still(still);
                self.events.push_back(PlaybackEvent::Still(still));
                Ok(())
            }
        }
    }

    fn next_item(&mut self) -> Result<()> {
        if self.item + 1 == self.timeline.segments.len() {
            self.phase = Phase::Ended;
            self.events.push_back(PlaybackEvent::EndOfPlaylist);
            return Ok(());
        }
        let previous_offset = self.segment().pts_offset();
        let clip = open_clip(&self.disc, &self.timeline, self.item + 1)?;
        self.left_out += u64::from(self.segment().end_packet.saturating_sub(self.clip.position()));
        self.item += 1;
        self.clip = clip;
        let segment = self.segment();
        let discontinuous = !segment.seamless || segment.pts_offset() != previous_offset;
        selection::choose_defaults(&*self.registers, self.streams(), false);
        self.announce_item(discontinuous);
        Ok(())
    }

    fn announce_item(&mut self, discontinuous: bool) {
        let segment = self.segment();
        let clip_id = segment.clip_id.clone();
        let discontinuity = PlaybackEvent::Discontinuity {
            pts_offset: segment.pts_offset(),
            reset: !segment.seamless,
        };
        self.registers.write(Psr::PLAY_ITEM, self.item as u32);
        self.registers.write(Psr::TIME, segment.in_time);
        self.announced_item = Some(self.item);
        self.events.push_back(PlaybackEvent::ItemStarted {
            item: self.item,
            clip_id,
        });
        if discontinuous {
            self.events.push_back(discontinuity);
        }
    }

    fn announce_chapter(&mut self, chapter: usize) {
        self.registers.write(Psr::CHAPTER, chapter as u32 + 1);
        if self.announced_chapter.replace(chapter) != Some(chapter) {
            self.events
                .push_back(PlaybackEvent::ChapterStarted { chapter });
        }
    }

    /// Queue the events that belong at the current position.
    fn queue_due_events(&mut self) {
        if self.phase != Phase::Playing || !self.partial.is_empty() {
            return;
        }
        let selection = self.selection();
        if selection != self.selection {
            self.selection = selection;
            self.events
                .push_back(PlaybackEvent::StreamsSelected(selection));
        }
        // At the end of a unit the position may already belong to the next
        // item, which has to be announced before its marks.
        if self.clip.packets().is_empty() {
            return;
        }
        let position = self.title_packet();
        while let Some(&mark) = self.mark_order.get(self.next_mark) {
            let kind = self.timeline.marks[mark].kind;
            if self.timeline.marks[mark].title_packet > position {
                break;
            }
            self.next_mark += 1;
            self.events
                .push_back(PlaybackEvent::MarkReached { mark, kind });
            if kind == MarkKind::Chapter {
                if let Some(chapter) = self.timeline.chapters.iter().position(|c| c.mark == mark) {
                    self.announce_chapter(chapter);
                }
            }
        }
    }

    fn flush_taps(&mut self) {
        for tap in &mut self.taps {
            tap.assembler.flush(&mut tap.sink);
        }
    }

    fn reset_taps(&mut self) {
        for tap in &mut self.taps {
            tap.assembler.reset();
        }
    }
}

fn open_clip(disc: &Disc, timeline: &Timeline, item: usize) -> Result<ClipReader> {
    let streams = &timeline.mpls.play_items[item].streams;
    let in_main_clip = streams.iter().filter(|s| s.stream_type != 2).map(|s| s.pid);
    ClipReader::open(disc, &timeline.segments[item], in_main_clip)
}

fn mark_order(timeline: &Timeline) -> Vec<usize> {
    let mut order: Vec<_> = (0..timeline.marks.len()).collect();
    order.sort_by_key(|&i| timeline.marks[i].title_packet);
    order
}

/// See [`PlaylistReader::bytes`].
pub struct ByteStream<'a, F> {
    reader: &'a mut PlaylistReader,
    on_event: F,
}

impl<F: FnMut(PlaybackEvent)> Read for ByteStream<'_, F> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            match self.reader.read(buf).map_err(std::io::Error::other)? {
                ReadOutcome::Data(n) => return Ok(n),
                ReadOutcome::Event(event) => (self.on_event)(event),
                ReadOutcome::Still(_) => {
                    self.reader.skip_still().map_err(std::io::Error::other)?;
                }
                ReadOutcome::End => return Ok(0),
            }
        }
    }
}
