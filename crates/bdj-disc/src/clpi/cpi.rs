//! Characteristic point information: the EP map of random-access points.

use crate::bits::BitReader;
use crate::error::{Error, Result};

/// One random-access point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpEntry {
    /// The source packet the access unit starts at.
    pub packet: u32,
    /// Presentation time in 45 kHz units, rounded down to a multiple of 256.
    pub time: u32,
    /// Whether another angle's clip can take over here.
    pub angle_change: bool,
}

/// The random-access points of one elementary stream, in packet order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpMap {
    pub pid: u16,
    /// 1 = video, 2 = VC-1 video, 3/4 = audio, 6 = PG, 7 = IG.
    pub stream_type: u8,
    pub entries: Vec<EpEntry>,
}

pub(super) fn parse_cpi(r: &mut BitReader<'_>) -> Result<Vec<EpMap>> {
    if r.read(32)? == 0 {
        return Ok(Vec::new());
    }
    r.skip(16)?;
    let base = r.byte_pos();
    r.skip(8)?;
    let count = r.read(8)?;
    let mut headers = Vec::new();
    for _ in 0..count {
        let pid = r.read(16)? as u16;
        r.skip(10)?;
        let stream_type = r.read(4)? as u8;
        let coarse = r.read(16)? as usize;
        let fine = r.read(18)? as usize;
        headers.push((pid, stream_type, coarse, fine, base + r.read(32)? as usize));
    }
    headers
        .into_iter()
        .map(|(pid, stream_type, coarse, fine, at)| {
            Ok(EpMap {
                pid,
                stream_type,
                entries: parse_entries(r, at, coarse, fine)?,
            })
        })
        .collect()
}

/// Each fine entry carries the low bits of time and packet number; the coarse
/// entry covering it supplies the high bits.
fn parse_entries(
    r: &mut BitReader<'_>,
    at: usize,
    coarse_count: usize,
    fine_count: usize,
) -> Result<Vec<EpEntry>> {
    r.seek_byte(at)?;
    let fine_at = at + r.read(32)? as usize;
    if r.avail_bytes() < coarse_count * 8 {
        return Err(Error::format("clpi: EP map runs past EOF"));
    }
    let mut coarse = Vec::with_capacity(coarse_count);
    for _ in 0..coarse_count {
        coarse.push((r.read(18)? as usize, r.read(14)?, r.read(32)?));
    }
    r.seek_byte(fine_at)?;
    if r.avail_bytes() < fine_count * 4 {
        return Err(Error::format("clpi: EP map runs past EOF"));
    }
    let mut entries = Vec::with_capacity(fine_count);
    let mut current = 0;
    for i in 0..fine_count {
        while coarse.get(current + 1).is_some_and(|next| next.0 <= i) {
            current += 1;
        }
        let Some((_, coarse_time, coarse_packet)) = coarse.get(current) else {
            return Err(Error::format("clpi: EP map has no coarse entries"));
        };
        let angle_change = r.read(1)? == 1;
        r.skip(3)?;
        // The two time fields overlap by one bit; the fine one wins.
        let time = ((coarse_time & !1) << 18) + (r.read(11)? << 8);
        let packet = (coarse_packet & !0x1FFFF) + r.read(17)?;
        entries.push(EpEntry {
            packet,
            time,
            angle_change,
        });
    }
    Ok(entries)
}
