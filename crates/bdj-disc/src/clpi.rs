//! Parser for clip information files (`*.clpi`). Clip marks are not read; chapters are in the
//! playlist ([`crate::mpls::MplsMark`]).

mod cpi;
mod lookup;
mod program;

pub use cpi::{EpEntry, EpMap};
pub use program::{ClipProgram, ClipStream};

use crate::bits::BitReader;
use crate::error::Result;
use crate::extension::extension_blocks;
use crate::record::Record;

/// Application type of a text subtitle clip.
const TEXT_SUBTITLES: u8 = 6;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClpiClipInfo {
    pub clip_stream_type: u8,
    /// 6 is a text subtitle clip.
    pub application_type: u8,
    /// Whether the clip has a table of ATC deltas.
    pub is_atc_delta: bool,
    /// Bytes per second.
    pub ts_recording_rate: u32,
    /// Size of the clip in 192-byte source packets.
    pub num_source_packets: u32,
    /// The deltas themselves are not kept.
    pub atc_delta_count: u8,
}

/// A stretch of a clip with one continuous system time clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StcSequence {
    /// PID of the stream that carries the clock.
    pub pcr_pid: u16,
    pub spn_stc_start: u32,
    /// Presentation time of the start, in 45 kHz units.
    pub presentation_start_time: u32,
    /// Presentation time of the end, in 45 kHz units.
    pub presentation_end_time: u32,
}

/// A stretch of a clip with one continuous arrival time clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtcSequence {
    pub spn_atc_start: u32,
    pub num_stc_seq: u8,
    /// STC id of this sequence's first STC sequence.
    pub offset_stc_id: u8,
    pub stc_sequences: Vec<StcSequence>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClpiClip {
    /// BDMV version as four ASCII digits: `0x30323030` is version 2.
    pub version: u32,
    /// Byte offset of the sequence info.
    pub sequence_info_start_addr: u32,
    /// Byte offset of the program info, 0 if absent.
    pub program_info_start_addr: u32,
    /// Byte offset of the characteristic point information, 0 if absent.
    pub cpi_start_addr: u32,
    /// Byte offset of the clip marks, which are not parsed.
    pub clip_mark_start_addr: u32,
    /// Byte offset of the extension data, 0 if absent.
    pub ext_data_start_addr: u32,
    pub clip_info: ClpiClipInfo,
    pub sequences: Vec<AtcSequence>,
    pub programs: Vec<ClipProgram>,
    /// Random-access points, one map per indexed stream.
    pub ep_maps: Vec<EpMap>,
    /// Font file ids (`BDMV/AUXDATA/<id>.otf`) of a text-subtitle clip.
    pub text_fonts: Vec<String>,
    /// Source packets where this clip's extents start inside its
    /// interleaved (`.ssif`) 3D file.
    pub extent_starts: Vec<u32>,
    pub dependent_programs: Vec<ClipProgram>,
    pub dependent_ep_maps: Vec<EpMap>,
}

impl ClpiClip {
    /// Time from the first STC sequence's start to the last one's end, in 45 kHz units. 0 without
    /// sequences.
    pub fn presentation_span(&self) -> u32 {
        let Some(first) = self
            .sequences
            .first()
            .and_then(|a| a.stc_sequences.first())
        else {
            return 0;
        };
        let Some(last) = self
            .sequences
            .last()
            .and_then(|a| a.stc_sequences.last())
        else {
            return 0;
        };
        last.presentation_end_time.saturating_sub(first.presentation_start_time)
    }

    pub fn file_name(clip_id: &str) -> String {
        format!("{clip_id}.clpi")
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let (file, version) = Record::open(data, b"HDMV")?;
        let [sequences_at, programs_at, cpi_at] = [file.u32(8)?, file.u32(12)?, file.u32(16)?];
        let ext_data_start_addr = file.u32(24)?;
        let mut clip = ClpiClip {
            version,
            sequence_info_start_addr: sequences_at,
            program_info_start_addr: programs_at,
            cpi_start_addr: cpi_at,
            clip_mark_start_addr: file.u32(20)?,
            ext_data_start_addr,
            clip_info: ClpiClipInfo::default(),
            sequences: AtcSequence::table(file.from(sequences_at as usize)?)?,
            programs: optional_block(file, programs_at, program::parse_programs)?,
            ep_maps: optional_block(file, cpi_at, cpi::parse_cpi)?,
            text_fonts: Vec::new(),
            extent_starts: Vec::new(),
            dependent_programs: Vec::new(),
            dependent_ep_maps: Vec::new(),
        };
        clip.read_clip_info(file.from(40)?)?;
        for (id1, id2, body) in extension_blocks(data, ext_data_start_addr) {
            let mut r = BitReader::new(body);
            match (id1, id2) {
                (2, 4) => clip.extent_starts = parse_extent_starts(&mut r).unwrap_or_default(),
                (2, 5) => clip.dependent_programs = program::parse_programs(&mut r).unwrap_or_default(),
                (2, 6) => clip.dependent_ep_maps = cpi::parse_cpi(&mut r).unwrap_or_default(),
                _ => {}
            }
        }
        Ok(clip)
    }

    /// The fixed fields, then three parts that may be missing: a description of the transport
    /// stream, the ATC deltas and the fonts of a text subtitle clip.
    fn read_clip_info(&mut self, mut rest: Record<'_>) -> Result<()> {
        let fixed = rest.take(148)?;
        let is_atc_delta = fixed.u8(11)? & 1 != 0;
        let stream_type_len = rest.take(2)?.u16(0)?;
        rest.take(stream_type_len.into())?;
        let atc_delta_count = if is_atc_delta { rest.take(2)?.u8(1)? } else { 0 };
        rest.entries::<14>(atc_delta_count.into())?;
        self.clip_info = ClpiClipInfo {
            clip_stream_type: fixed.u8(6)?,
            application_type: fixed.u8(7)?,
            is_atc_delta,
            ts_recording_rate: fixed.u32(12)?,
            num_source_packets: fixed.u32(16)?,
            atc_delta_count,
        };
        if self.clip_info.application_type == TEXT_SUBTITLES {
            let count = rest.take(2)?.u8(1)?;
            for font in rest.entries::<6>(count.into())? {
                self.text_fonts.push(Record::new(font).text(0, 5)?);
            }
        }
        Ok(())
    }
}

/// Parses the block at `at`, where 0 means that the clip has none.
fn optional_block<T>(
    file: Record<'_>,
    at: u32,
    parse: fn(&mut BitReader<'_>) -> Result<Vec<T>>,
) -> Result<Vec<T>> {
    match at {
        0 => Ok(Vec::new()),
        at => parse(&mut BitReader::new(file.from(at as usize)?.bytes())),
    }
}

fn parse_extent_starts(r: &mut BitReader<'_>) -> Result<Vec<u32>> {
    r.skip(32)?;
    let count = r.read(32)?;
    (0..count).map(|_| r.read(32)).collect()
}

impl AtcSequence {
    fn table(mut rest: Record<'_>) -> Result<Vec<Self>> {
        let count = rest.take(6)?.u8(5)?;
        (0..count).map(|_| Self::take(&mut rest)).collect()
    }

    fn take(rest: &mut Record<'_>) -> Result<Self> {
        let head = rest.take(6)?;
        let num_stc_seq = head.u8(4)?;
        let clocks = rest.entries::<14>(num_stc_seq.into())?;
        Ok(Self {
            spn_atc_start: head.u32(0)?,
            num_stc_seq,
            offset_stc_id: head.u8(5)?,
            stc_sequences: clocks.iter().map(StcSequence::decode).collect::<Result<_>>()?,
        })
    }
}

impl StcSequence {
    fn decode(clock: &[u8; 14]) -> Result<Self> {
        let clock = Record::new(clock);
        Ok(Self {
            pcr_pid: clock.u16(0)?,
            spn_stc_start: clock.u32(2)?,
            presentation_start_time: clock.u32(6)?,
            presentation_end_time: clock.u32(10)?,
        })
    }
}
