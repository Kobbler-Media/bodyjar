//! Character to glyph mapping (`cmap` formats 0, 4, 6 and 12).

use super::macroman;
use super::sfnt::{u16_at, u32_at, u8_at, FontError};

/// Where symbol fonts keep their 8-bit codes.
const SYMBOL_BASE: u32 = 0xf000;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Charset {
    Unicode,
    Symbol,
    MacRoman,
}

#[derive(Debug)]
struct Run {
    first: u32,
    last: u32,
    glyphs: Glyphs,
}

/// How a run turns the distance from its first code into a glyph.
#[derive(Debug)]
enum Glyphs {
    /// Consecutive glyphs from this one.
    From(u32),
    /// The same, wrapping at 16 bits.
    Wrapping(u16),
    /// Bytes at this subtable offset.
    Bytes(usize),
    /// 16-bit words at this subtable offset, each but 0 moved by `delta`.
    Words { at: usize, delta: u16 },
}

/// The best subtable of a face.
#[derive(Debug)]
pub struct Cmap {
    charset: Charset,
    /// The subtable's offset in the `cmap` table.
    at: usize,
    /// Ordered by `last`.
    runs: Vec<Run>,
}

impl Cmap {
    /// The subtable that covers Unicode best; an unreadable one is passed over.
    pub fn parse(table: &[u8]) -> Cmap {
        let count = usize::from(u16_at(table, 2).unwrap_or(0));
        let mut found: Vec<_> = (0..count)
            .map_while(|i| candidate(table, 4 + i * 8).ok())
            .flatten()
            .collect();
        found.sort_by_key(|(rank, ..)| *rank);
        found
            .into_iter()
            .map(|(_, charset, at)| Cmap { charset, at, runs: runs(&table[at..]) })
            .find(|cmap| !cmap.runs.is_empty())
            .unwrap_or(Cmap { charset: Charset::Unicode, at: 0, runs: Vec::new() })
    }

    /// The glyph for `ch`, unless it is missing or `.notdef`.
    pub fn lookup(&self, table: &[u8], ch: char) -> Option<u32> {
        let subtable = table.get(self.at..)?;
        let glyph = |code| self.glyph(subtable, code).filter(|glyph| *glyph != 0);
        let code = u32::from(ch);
        match self.charset {
            Charset::Unicode => glyph(code),
            Charset::MacRoman => glyph(macroman::encode(ch)?.into()),
            Charset::Symbol => glyph(code).or_else(|| match code {
                0..=0xff => glyph(SYMBOL_BASE + code),
                SYMBOL_BASE..=0xf0ff => glyph(code - SYMBOL_BASE),
                _ => None,
            }),
        }
    }

    fn glyph(&self, subtable: &[u8], code: u32) -> Option<u32> {
        let run = self.runs.get(self.runs.partition_point(|run| run.last < code))?;
        let index = code.checked_sub(run.first)?;
        match run.glyphs {
            Glyphs::From(glyph) => glyph.checked_add(index),
            Glyphs::Wrapping(glyph) => Some(glyph.wrapping_add(index as u16).into()),
            Glyphs::Bytes(at) => u8_at(subtable, at + index as usize).ok().map(u32::from),
            Glyphs::Words { at, delta } => match u16_at(subtable, at + index as usize * 2).ok()? {
                0 => None,
                glyph => Some(glyph.wrapping_add(delta).into()),
            },
        }
    }
}

/// The (preference, charset, offset) of the subtable a record names; the lowest
/// preference wins.
fn candidate(table: &[u8], record: usize) -> Result<Option<(u8, Charset, usize)>, FontError> {
    let platform = u16_at(table, record)?;
    let encoding = u16_at(table, record + 2)?;
    let at = u32_at(table, record + 4)? as usize;
    let Ok(format) = u16_at(table, at) else {
        return Ok(None);
    };
    let (rank, charset) = match (platform, encoding) {
        (0, _) | (3, 10) if format == 12 => (0, Charset::Unicode),
        (3, 1 | 10) => (1, Charset::Unicode),
        (0, _) => (2, Charset::Unicode),
        (3, 0) => (3, Charset::Symbol),
        (1, 0) => (4, Charset::MacRoman),
        _ => return Ok(None),
    };
    Ok(Some((rank, charset, at)))
}

/// The readable runs of a subtable. The declared length is ignored: large
/// format 4 tables overflow it.
fn runs(subtable: &[u8]) -> Vec<Run> {
    let mut runs = match u16_at(subtable, 0) {
        Ok(0) => vec![Run { first: 0, last: 255, glyphs: Glyphs::Bytes(6) }],
        Ok(4) => segments(subtable),
        Ok(6) => trimmed(subtable).into_iter().collect(),
        Ok(12) => groups(subtable),
        _ => Vec::new(),
    };
    runs.sort_by_key(|run| run.last);
    runs
}

fn segments(subtable: &[u8]) -> Vec<Run> {
    let columns = usize::from(u16_at(subtable, 6).unwrap_or(0) / 2) * 2;
    let word = |at| u16_at(subtable, at).ok();
    let segment = |i: usize| {
        let end = 14 + i * 2;
        let start = end + columns + 2;
        let offset_at = start + 2 * columns;
        let (first, last) = (word(start)?, word(end)?);
        let (delta, offset) = (word(start + columns)?, word(offset_at)?);
        let glyphs = match offset {
            0 => Glyphs::Wrapping(first.wrapping_add(delta)),
            // The offset counts from its own position.
            _ => Glyphs::Words { at: offset_at + usize::from(offset), delta },
        };
        Some(Run { first: first.into(), last: last.into(), glyphs })
    };
    (0..columns / 2).map_while(segment).collect()
}

fn trimmed(subtable: &[u8]) -> Option<Run> {
    let first = u32::from(u16_at(subtable, 6).ok()?);
    let count = u32::from(u16_at(subtable, 8).ok()?);
    let last = first + count.checked_sub(1)?;
    Some(Run { first, last, glyphs: Glyphs::Words { at: 10, delta: 0 } })
}

fn groups(subtable: &[u8]) -> Vec<Run> {
    let count = u32_at(subtable, 12).unwrap_or(0) as usize;
    let group = |i: usize| {
        let word = |n: usize| u32_at(subtable, 16 + i * 12 + n * 4).ok();
        Some(Run { first: word(0)?, last: word(1)?, glyphs: Glyphs::From(word(2)?) })
    };
    (0..count).map_while(group).collect()
}
