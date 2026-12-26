//! The Unicode properties behind `java.lang.Character`, as the JDK reports them
//! (`java/unicode/Unicode.java` writes the table).

use std::sync::OnceLock;

static TABLE: &[u8] = include_bytes!("unicode.bin");

/// `Character.getType`'s values that are named here.
pub mod category {
    pub const UPPERCASE: u8 = 1;
    pub const LOWERCASE: u8 = 2;
    pub const TITLECASE: u8 = 3;
    pub const OTHER_LETTER: u8 = 5;
    pub const NON_SPACING_MARK: u8 = 6;
    pub const COMBINING_MARK: u8 = 8;
    pub const DIGIT: u8 = 9;
    pub const LETTER_NUMBER: u8 = 10;
    pub const SPACE: u8 = 12;
    pub const PARAGRAPH_SEPARATOR: u8 = 14;
    pub const FORMAT: u8 = 16;
    pub const CONNECTOR: u8 = 23;
    pub const CURRENCY: u8 = 26;
}

/// Code points from `start` to `last`, `stride` apart, whose value is their own plus `offset`.
struct Run {
    start: u32,
    last: u32,
    stride: u32,
    offset: i32,
}

struct Tables {
    /// Where each run of equal properties starts, and those properties.
    properties: Vec<(u32, u16)>,
    numeric: Vec<Run>,
    upper: Vec<Run>,
    lower: Vec<Run>,
    /// Only where it is not the upper case.
    title: Vec<Run>,
}

struct Reader(std::iter::Copied<std::slice::Iter<'static, u8>>);

impl Reader {
    /// Seven bits a byte, the low ones first.
    fn number(&mut self) -> u32 {
        let mut value = 0;
        for (shift, byte) in (0..32).step_by(7).zip(&mut self.0) {
            value |= u32::from(byte & 127) << shift;
            if byte < 128 {
                break;
            }
        }
        value
    }

    fn runs(&mut self) -> Vec<Run> {
        let mut start = 0;
        (0..self.number())
            .map(|_| {
                start += self.number();
                let span = self.number();
                let offset = self.number();
                Run {
                    start,
                    last: start + (span >> 1),
                    stride: (span & 1) + 1,
                    offset: (offset >> 1) as i32 ^ -((offset & 1) as i32),
                }
            })
            .collect()
    }
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut bytes = Reader(TABLE.iter().copied());
        let mut start = 0;
        let properties = (0..bytes.number())
            .map(|_| {
                start += bytes.number();
                (start, bytes.number() as u16)
            })
            .collect();
        Tables {
            properties,
            numeric: bytes.runs(),
            upper: bytes.runs(),
            lower: bytes.runs(),
            title: bytes.runs(),
        }
    })
}

fn find(runs: &[Run], c: u32) -> Option<i32> {
    // Runs with a stride of 2 can interleave with their neighbour's.
    let end = runs.partition_point(|r| r.start <= c);
    runs[end.saturating_sub(2)..end]
        .iter()
        .find(|r| c <= r.last && (c - r.start).is_multiple_of(r.stride))
        .map(|r| c as i32 + r.offset)
}

/// Zero, for unassigned, past the last code point.
fn properties(c: u32) -> u16 {
    if c > 0x10_FFFF {
        return 0;
    }
    let runs = &tables().properties;
    runs[runs.partition_point(|(start, _)| *start <= c) - 1].1
}

/// `Character.getType`.
pub fn category(c: u32) -> u8 {
    (properties(c) & 31) as u8
}

/// `Character.isMirrored`.
pub fn mirrored(c: u32) -> bool {
    properties(c) & 32 != 0
}

/// `Character.getDirectionality`, -1 if undefined.
pub fn directionality(c: u32) -> i32 {
    i32::from(properties(c) >> 6) - 1
}

/// `Character.getNumericValue`: -1 for none, -2 for a fraction.
pub fn numeric_value(c: u32) -> i32 {
    find(&tables().numeric, c).unwrap_or(-1)
}

/// `Character.toUpperCase`.
pub fn upper(c: u32) -> u32 {
    if c < 128 {
        return u32::from((c as u8).to_ascii_uppercase());
    }
    find(&tables().upper, c).map_or(c, |u| u as u32)
}

/// `Character.toLowerCase`.
pub fn lower(c: u32) -> u32 {
    if c < 128 {
        return u32::from((c as u8).to_ascii_lowercase());
    }
    find(&tables().lower, c).map_or(c, |u| u as u32)
}

/// `Character.toTitleCase`.
pub fn title(c: u32) -> u32 {
    find(&tables().title, c).map_or_else(|| upper(c), |t| t as u32)
}
