use super::Version;
use crate::font::sfnt::{u16_at, u32_at, u8_at, FontError};

#[derive(Debug, Clone, Copy, Default)]
pub struct Index {
    count: usize,
    offset_size: usize,
    offsets_at: usize,
    /// The byte before the first object: INDEX offsets are 1-based.
    base: usize,
    pub end: usize,
}

impl Index {
    pub fn parse(table: &[u8], at: usize, version: Version) -> Result<Index, FontError> {
        let (count, header) = match version {
            Version::Cff1 => (usize::from(u16_at(table, at)?), at + 2),
            Version::Cff2 => (u32_at(table, at)? as usize, at + 4),
        };
        if count == 0 {
            return Ok(Index {
                end: header,
                ..Index::default()
            });
        }
        if count > table.len() {
            return Err(FontError(format!("CFF INDEX count {count}")));
        }
        let offset_size = usize::from(u8_at(table, header)?);
        if !(1..=4).contains(&offset_size) {
            return Err(FontError(format!("CFF INDEX offset size {offset_size}")));
        }
        let offsets_at = header + 1;
        let mut index = Index {
            count,
            offset_size,
            offsets_at,
            base: offsets_at + (count + 1) * offset_size - 1,
            end: 0,
        };
        index.end = index.object_at(table, count)?;
        if index.end > table.len() {
            return Err(FontError("CFF INDEX data truncated".into()));
        }
        Ok(index)
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn get<'t>(&self, table: &'t [u8], i: usize) -> Result<&'t [u8], FontError> {
        if i >= self.count {
            return Err(FontError(format!("CFF INDEX has no object {i}")));
        }
        table
            .get(self.object_at(table, i)?..self.object_at(table, i + 1)?)
            .ok_or_else(|| FontError(format!("CFF INDEX object {i} out of bounds")))
    }

    fn object_at(&self, table: &[u8], i: usize) -> Result<usize, FontError> {
        let at = self.offsets_at + i * self.offset_size;
        let bytes = table
            .get(at..at + self.offset_size)
            .ok_or_else(|| FontError("CFF INDEX offsets truncated".into()))?;
        let offset = bytes.iter().fold(0u32, |v, b| v << 8 | u32::from(*b));
        self.base
            .checked_add(offset as usize)
            .filter(|_| offset > 0)
            .ok_or_else(|| FontError(format!("CFF INDEX offset {offset}")))
    }
}
