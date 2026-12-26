use crate::font::sfnt::{u16_at, u32_at, u8_at, FontError};

/// Which font DICT each glyph uses.
#[derive(Debug)]
pub struct FdSelect {
    format: u8,
    at: usize,
}

impl FdSelect {
    pub fn parse(table: &[u8], at: usize) -> Result<FdSelect, FontError> {
        match u8_at(table, at)? {
            format @ (0 | 3 | 4) => Ok(FdSelect { format, at }),
            format => Err(FontError(format!("CFF FDSelect format {format}"))),
        }
    }

    pub fn font_dict(&self, table: &[u8], gid: usize) -> Result<usize, FontError> {
        let at = self.at + 1;
        let found = match self.format {
            0 => Some(usize::from(u8_at(table, at + gid)?)),
            3 => {
                let count = usize::from(u16_at(table, at)?);
                let glyph = |at| u16_at(table, at).map(usize::from);
                range_containing(gid, count, at + 2, 3, glyph)?
                    .map(|range| u8_at(table, range + 2).map(usize::from))
                    .transpose()?
            }
            _ => {
                let count = u32_at(table, at)? as usize;
                let glyph = |at| u32_at(table, at).map(|v| v as usize);
                range_containing(gid, count, at + 4, 6, glyph)?
                    .map(|range| u16_at(table, range + 4).map(usize::from))
                    .transpose()?
            }
        };
        found.ok_or_else(|| FontError(format!("CFF FDSelect does not cover glyph {gid}")))
    }
}

/// The offset of the range record holding `gid`. Each record starts with its
/// first glyph, and the next record's marks its end.
fn range_containing(
    gid: usize,
    count: usize,
    at: usize,
    record_size: usize,
    glyph: impl Fn(usize) -> Result<usize, FontError>,
) -> Result<Option<usize>, FontError> {
    for record in (0..count).map(|i| at + i * record_size) {
        if (glyph(record)?..glyph(record + record_size)?).contains(&gid) {
            return Ok(Some(record));
        }
    }
    Ok(None)
}
