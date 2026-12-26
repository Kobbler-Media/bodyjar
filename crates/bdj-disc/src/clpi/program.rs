//! Program info: the elementary streams physically present in a clip.

use crate::bits::BitReader;
use crate::error::Result;
use crate::stream_attributes::{Layout, StreamAttributes};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipProgram {
    pub start_packet: u32,
    pub pmt_pid: u16,
    pub streams: Vec<ClipStream>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipStream {
    pub pid: u16,
    pub attributes: StreamAttributes,
}

pub(super) fn parse_programs(r: &mut BitReader<'_>) -> Result<Vec<ClipProgram>> {
    r.skip(40)?;
    let count = r.read(8)?;
    let mut programs = Vec::new();
    for _ in 0..count {
        let start_packet = r.read(32)?;
        let pmt_pid = r.read(16)? as u16;
        let stream_count = r.read(8)?;
        r.skip(8)?;
        let mut streams = Vec::new();
        for _ in 0..stream_count {
            streams.push(ClipStream {
                pid: r.read(16)? as u16,
                attributes: StreamAttributes::parse(r, Layout::ClipInfo)?,
            });
        }
        programs.push(ClipProgram {
            start_packet,
            pmt_pid,
            streams,
        });
    }
    Ok(programs)
}
