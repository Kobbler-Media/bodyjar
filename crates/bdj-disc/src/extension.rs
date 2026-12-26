//! The extension-data directory shared by `.mpls` and `.clpi` files.

use crate::bits::BitReader;
use crate::error::Result;

/// Every readable block of the directory at `addr` as `(id1, id2, body)`. Damaged blocks are
/// skipped, because the rest of the file is still usable.
pub(crate) fn extension_blocks(data: &[u8], addr: u32) -> Vec<(u16, u16, &[u8])> {
    if addr == 0 {
        return Vec::new();
    }
    read_blocks(data, addr as usize).unwrap_or_default()
}

fn read_blocks(data: &[u8], base: usize) -> Result<Vec<(u16, u16, &[u8])>> {
    let mut r = BitReader::new(data);
    r.seek_byte(base)?;
    if r.read(32)? == 0 {
        return Ok(Vec::new());
    }
    r.skip(32 + 24)?;
    let count = r.read(8)?;
    let mut blocks = Vec::new();
    for _ in 0..count {
        let id1 = r.read(16)? as u16;
        let id2 = r.read(16)? as u16;
        let start = base.saturating_add(r.read(32)? as usize);
        let end = start.saturating_add(r.read(32)? as usize);
        if let Some(body) = data.get(start..end) {
            blocks.push((id1, id2, body));
        }
    }
    Ok(blocks)
}
