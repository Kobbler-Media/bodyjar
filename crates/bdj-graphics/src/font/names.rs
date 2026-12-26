//! What a face calls itself (`name`, `OS/2` and `head`).

use super::macroman;
use super::sfnt::{u16_at, FontError, Tables};

/// The AWT style bits.
const BOLD: i32 = 1;
const ITALIC: i32 = 2;

const FAMILY: u16 = 1;
const SUBFAMILY: u16 = 2;
const FULL: u16 = 4;
const POSTSCRIPT: u16 = 6;
const TYPOGRAPHIC_FAMILY: u16 = 16;
const TYPOGRAPHIC_SUBFAMILY: u16 = 17;

#[derive(Debug)]
pub struct FaceNames {
    /// The family, in English where there is a choice; empty when unnamed.
    pub family: String,
    /// Such as `Bold Italic`.
    pub style: String,
    pub style_bits: i32,
    /// Every family name, in any language.
    families: Vec<String>,
    /// The full and PostScript names.
    full: Vec<String>,
}

struct Record {
    id: u16,
    /// 0 for US English, then what is likeliest to be Latin.
    distance: u8,
    text: String,
}

impl FaceNames {
    pub fn read(tables: &Tables<'_>) -> FaceNames {
        let records = records(tables.get(b"name"));
        let best = |id| {
            let named = records.iter().filter(|r| r.id == id);
            named.min_by_key(|r| r.distance).map(|r| r.text.clone())
        };
        let all = |ids: [u16; 2]| {
            let named = records.iter().filter(|r| ids.contains(&r.id));
            named.map(|r| r.text.clone()).collect()
        };
        let style = best(TYPOGRAPHIC_SUBFAMILY).or(best(SUBFAMILY));
        let words = best(SUBFAMILY).or(style.clone()).unwrap_or_default();
        FaceNames {
            family: best(TYPOGRAPHIC_FAMILY).or(best(FAMILY)).unwrap_or_default(),
            style: style.unwrap_or_else(|| "Regular".into()),
            style_bits: style_bits(tables, &words),
            families: all([FAMILY, TYPOGRAPHIC_FAMILY]),
            full: all([FULL, POSTSCRIPT]),
        }
    }

    pub fn is_family(&self, name: &str) -> bool {
        contains(&self.families, name)
    }

    /// How far the face is from a wanted name and AWT style: whether the name
    /// differs, then whether the style does.
    pub fn distance(&self, name: &str, style: i32) -> (bool, bool) {
        let same_style = self.style_bits == style;
        if self.is_family(name) && same_style {
            return (false, false);
        }
        // A full name already says "Bold", so callers often ask for it as plain.
        if contains(&self.full, name) && (same_style || style == 0) {
            return (false, false);
        }
        (!self.is_family(name) && !contains(&self.full, name), !same_style)
    }

    /// Whether `name` and `style` ask for this face. An unnamed face answers to
    /// any name.
    pub fn answers_to(&self, name: &str, style: i32) -> bool {
        let unnamed = self.families.is_empty() && self.full.is_empty();
        unnamed || self.distance(name, style) == (false, false)
    }
}

fn contains(names: &[String], name: &str) -> bool {
    names.iter().any(|n| n.eq_ignore_ascii_case(name))
}

/// The first of `OS/2`, `head` and the style name that says bold or italic.
fn style_bits(tables: &Tables<'_>, words: &str) -> i32 {
    let flags = |bold, italic| i32::from(bold) * BOLD + i32::from(italic) * ITALIC;
    let bits = |table, at, bold: u16, italic: u16| {
        let word = u16_at(tables.get(table), at).unwrap_or(0);
        flags(word & bold != 0, word & italic != 0)
    };
    let words = words.to_ascii_lowercase();
    let says = |word| words.contains(word);
    let named = flags(says("bold"), says("italic") || says("oblique"));
    [bits(b"OS/2", 62, 0x20, 0x201), bits(b"head", 44, 1, 2), named]
        .into_iter()
        .find(|bits| *bits != 0)
        .unwrap_or(0)
}

fn records(table: &[u8]) -> Vec<Record> {
    let count = usize::from(u16_at(table, 2).unwrap_or(0));
    (0..count)
        .map_while(|i| record(table, 6 + i * 12).ok())
        .flatten()
        .filter(|r| !r.text.is_empty())
        .collect()
}

fn record(table: &[u8], at: usize) -> Result<Option<Record>, FontError> {
    let field = |i: usize| u16_at(table, at + i * 2);
    let (platform, encoding, language) = (field(0)?, field(1)?, field(2)?);
    let distance = match (platform, encoding, language) {
        (3, 0 | 1 | 10, 0x409) => 0,
        (1, 0, 0) => 1,
        (0, ..) => 2,
        (3, 0 | 1 | 10, _) => 3,
        _ => return Ok(None),
    };
    let start = usize::from(u16_at(table, 4)?) + usize::from(field(5)?);
    let Some(bytes) = table.get(start..start + usize::from(field(4)?)) else {
        return Ok(None);
    };
    let text: String = if platform == 1 {
        bytes.iter().map(|b| macroman::decode(*b)).collect()
    } else {
        let units: Vec<u16> =
            bytes.as_chunks().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        String::from_utf16_lossy(&units)
    };
    let blank = |c: char| c.is_whitespace() || c == '\0';
    Ok(Some(Record { id: field(3)?, distance, text: text.trim_matches(blank).to_string() }))
}
