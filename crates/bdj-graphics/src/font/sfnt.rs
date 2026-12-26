//! The sfnt container: single fonts, collections and big-endian reads.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontError(pub String);

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "font: {}", self.0)
    }
}

impl std::error::Error for FontError {}

fn bytes_at<const N: usize>(data: &[u8], off: usize) -> Result<[u8; N], FontError> {
    data.get(off..)
        .and_then(|tail| tail.first_chunk())
        .copied()
        .ok_or_else(|| FontError(format!("truncated at {off:#x}")))
}

pub fn u8_at(data: &[u8], off: usize) -> Result<u8, FontError> {
    bytes_at::<1>(data, off).map(|[b]| b)
}

pub fn u16_at(data: &[u8], off: usize) -> Result<u16, FontError> {
    bytes_at(data, off).map(u16::from_be_bytes)
}

pub fn i16_at(data: &[u8], off: usize) -> Result<i16, FontError> {
    bytes_at(data, off).map(i16::from_be_bytes)
}

pub fn u32_at(data: &[u8], off: usize) -> Result<u32, FontError> {
    bytes_at(data, off).map(u32::from_be_bytes)
}

const COLLECTION: &[u8] = b"ttcf";
const COLLECTION_HEADER: usize = 12;

/// How many faces the file holds; anything but a collection counts as one.
pub fn face_count(file: &[u8]) -> usize {
    if !file.starts_with(COLLECTION) {
        return 1;
    }
    let present = file.len().saturating_sub(COLLECTION_HEADER) / 4;
    u32_at(file, 8).map_or(0, |count| present.min(count as usize))
}

/// The table directory of one face.
pub struct Tables<'f> {
    file: &'f [u8],
    records: Vec<([u8; 4], Range<usize>)>,
}

impl<'f> Tables<'f> {
    /// Real discs carry wrong checksums and cut files: checksums are ignored,
    /// and a table running past the end keeps the bytes that are there.
    pub fn read(file: &'f [u8], face: usize) -> Result<Tables<'f>, FontError> {
        if face >= face_count(file) {
            return Err(FontError(format!("the collection has no face {face}")));
        }
        let at = if file.starts_with(COLLECTION) {
            u32_at(file, COLLECTION_HEADER + face * 4)? as usize
        } else {
            0
        };
        match &bytes_at(file, at)? {
            [0, 1, 0, 0] | b"OTTO" | b"true" => {}
            tag => return Err(FontError(format!("not an sfnt (tag {tag:x?})"))),
        }
        let count = usize::from(u16_at(file, at + 4)?);
        let records = (0..count)
            .map_while(|i| {
                let record = at + 12 + i * 16;
                let tag = bytes_at(file, record).ok()?;
                let start = u32_at(file, record + 8).ok()? as usize;
                let len = u32_at(file, record + 12).ok()? as usize;
                Some((tag, start..start.saturating_add(len).min(file.len())))
            })
            .filter(|(_, range)| range.start <= range.end)
            .collect();
        Ok(Tables { file, records })
    }

    pub fn range(&self, tag: &[u8; 4]) -> Option<Range<usize>> {
        let record = self.records.iter().find(|(t, _)| t == tag)?;
        Some(record.1.clone())
    }

    /// An absent table is empty.
    pub fn get(&self, tag: &[u8; 4]) -> &'f [u8] {
        self.range(tag).map_or(&[], |range| &self.file[range])
    }

    pub fn require(&self, tag: &[u8; 4]) -> Result<Range<usize>, FontError> {
        self.range(tag).ok_or_else(|| {
            FontError(format!("{} table missing", String::from_utf8_lossy(tag)))
        })
    }
}
