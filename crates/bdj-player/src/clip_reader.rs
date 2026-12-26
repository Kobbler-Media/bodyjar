//! Reads one segment's packets from its clip file.

use bdj_disc::DiscSource;

use crate::disc::Disc;
use crate::error::{Error, Result};
use crate::pts_window::PtsWindow;
use crate::timeline::Segment;
use crate::ts::{Packet, SourcePacket, SOURCE_PACKET};

/// Packets per aligned unit, the granularity discs are written in.
const UNIT: u32 = 32;
/// The PCR has the highest PID among the program tables.
const LAST_TABLE_PID: u16 = 0x1001;
/// Scrambled units in a row before the stream is taken to be encrypted.
const MAX_SCRAMBLED: u32 = 10;

pub(crate) struct ClipReader {
    file: Box<dyn DiscSource>,
    file_packets: u32,
    end: u32,
    stop: Option<u32>,
    window: PtsWindow,
    unit: Vec<SourcePacket>,
    /// Clip packet of the unit's first packet.
    unit_start: u32,
    cursor: u32,
    /// End of the loaded packets; loading resumes here.
    loaded: u32,
    include_tables: bool,
    scrambled: u32,
}

pub(crate) enum Load {
    Ready,
    /// Data was unusable or missing and has been skipped.
    Damaged,
    End,
}

impl ClipReader {
    /// Open `segment` at its start. `pids` are the streams to trim to the
    /// segment's times, primary video first.
    pub fn open(
        disc: &Disc,
        segment: &Segment,
        pids: impl IntoIterator<Item = u16>,
    ) -> Result<Self> {
        let clip = segment
            .clip
            .as_ref()
            .ok_or_else(|| Error::ClipMissing(segment.clip_id.clone()))?;
        let file = disc.open_stream(segment)?;
        let pcr_pid = clip
            .stc_sequence(segment.stc_id)
            .map_or(LAST_TABLE_PID, |s| s.pcr_pid);
        let times = (
            u64::from(segment.in_time) * 2,
            u64::from(segment.out_time) * 2,
        );
        Ok(Self {
            file_packets: (file.len() / SOURCE_PACKET as u64)
                .try_into()
                .unwrap_or(u32::MAX),
            file,
            end: segment.end_packet,
            stop: None,
            window: PtsWindow::new(pids, times.0, times.1, pcr_pid),
            unit: vec![[0; SOURCE_PACKET]; UNIT as usize],
            unit_start: 0,
            cursor: segment.start_packet,
            loaded: segment.start_packet,
            include_tables: false,
            scrambled: 0,
        })
    }

    /// Continue from `packet`, an access point. The program tables written
    /// just ahead of it are included, so a demuxer can start there.
    pub fn seek(&mut self, packet: u32) {
        self.cursor = packet;
        self.loaded = packet;
        self.include_tables = true;
        self.window.reset();
    }

    /// End early, at `packet`, or at the segment's end again.
    pub fn stop_at(&mut self, packet: Option<u32>) {
        self.stop = packet;
    }

    /// The clip packet to be taken next.
    pub fn position(&self) -> u32 {
        self.cursor
    }

    pub fn latest_pts(&self) -> Option<u64> {
        self.window.latest_pts()
    }

    /// Loaded packets not yet taken.
    pub fn packets(&self) -> &[SourcePacket] {
        let offset = |packet: u32| (packet - self.unit_start) as usize;
        match self.cursor < self.loaded {
            true => &self.unit[offset(self.cursor)..offset(self.loaded)],
            false => &[],
        }
    }

    pub fn take(&mut self, packets: u32) {
        self.cursor += packets;
    }

    /// Load the next unit, once all loaded packets are taken.
    pub fn load(&mut self) -> Result<Load> {
        let end = self.stop.unwrap_or(self.end).min(self.end);
        if self.loaded >= end || self.window.past_out() {
            return Ok(Load::End);
        }
        if self.loaded >= self.file_packets {
            self.end = self.loaded;
            return Ok(Load::Damaged);
        }
        self.unit_start = self.loaded / UNIT * UNIT;
        let unit_end = (self.unit_start + UNIT).min(self.file_packets);
        let unit = &mut self.unit[..(unit_end - self.unit_start) as usize];
        self.file.read_at(
            u64::from(self.unit_start) * SOURCE_PACKET as u64,
            unit.as_flattened_mut(),
        )?;
        self.loaded = unit_end.min(end);

        if !unit.iter().take(4).all(|p| Packet::new(p).has_sync()) {
            // Encryption leaves the first 16 bytes of a unit readable.
            self.scrambled = if Packet::new(&unit[0]).has_sync() {
                self.scrambled + 1
            } else {
                0
            };
            if self.scrambled > MAX_SCRAMBLED {
                return Err(Error::Encrypted);
            }
            self.cursor = self.loaded;
            return Ok(Load::Damaged);
        }
        self.scrambled = 0;
        for packet in unit {
            self.window.apply(packet);
        }
        if std::mem::take(&mut self.include_tables) {
            self.rewind_to_tables();
        }
        Ok(Load::Ready)
    }

    fn rewind_to_tables(&mut self) {
        while self.cursor > self.unit_start {
            let previous = &self.unit[(self.cursor - 1 - self.unit_start) as usize];
            if Packet::new(previous).pid() > LAST_TABLE_PID {
                break;
            }
            self.cursor -= 1;
        }
    }
}
