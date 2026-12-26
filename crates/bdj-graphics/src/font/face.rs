//! One face of a font file.

use std::ops::Range;
use std::sync::Arc;

use super::cff::CffFont;
use super::cmap::Cmap;
use super::names::FaceNames;
use super::sfnt::{i16_at, u16_at, u32_at, FontError, Tables};

#[derive(Debug)]
enum Outlines {
    TrueType {
        loca: Range<usize>,
        long_offsets: bool,
        glyf: Range<usize>,
    },
    Cff {
        font: CffFont,
        table: Range<usize>,
    },
}

/// A parsed face. Outlines decode on demand from the file bytes; a variable
/// font shows its default instance, which is what the base tables hold.
#[derive(Debug)]
pub struct FaceModel {
    /// Tells faces apart in the raster cache.
    pub id: usize,
    /// The position in the file's collection; 0 for a single font.
    pub(super) index: usize,
    names: FaceNames,
    pub upem: u32,
    /// Font units above the baseline.
    pub ascender: i32,
    /// Font units below the baseline, negative.
    pub descender: i32,
    /// Font units between the lines.
    pub line_gap: i32,
    pub num_glyphs: u32,
    /// The `hmtx` offset and how many advances it holds.
    advances: (usize, usize),
    outlines: Outlines,
    cmap: Cmap,
    cmap_table: Range<usize>,
    file: Arc<Vec<u8>>,
}

impl FaceModel {
    pub fn parse(file: Arc<Vec<u8>>, index: usize, id: usize) -> Result<FaceModel, FontError> {
        let tables = Tables::read(&file, index)?;
        let head = &file[tables.require(b"head")?];
        let upem = u32::from(u16_at(head, 18)?);
        if upem == 0 {
            return Err(FontError("head.unitsPerEm is 0".into()));
        }
        let hhea = &file[tables.require(b"hhea")?];
        let [ascender, descender, line_gap] = vertical_metrics(hhea, tables.get(b"OS/2"))?;
        let hmtx = tables.require(b"hmtx")?;
        let advances = usize::from(u16_at(hhea, 34)?).min(hmtx.len() / 4);
        let num_glyphs = u32::from(u16_at(&file[tables.require(b"maxp")?], 4)?);
        let outlines = Outlines::parse(&file, &tables, head)?;
        let cmap = Cmap::parse(tables.get(b"cmap"));
        let cmap_table = tables.range(b"cmap").unwrap_or_default();
        let names = FaceNames::read(&tables);
        Ok(FaceModel {
            id,
            index,
            names,
            upem,
            ascender,
            descender,
            line_gap,
            num_glyphs,
            advances: (hmtx.start, advances),
            outlines,
            cmap,
            cmap_table,
            file,
        })
    }

    /// The family name; empty when the font does not say.
    pub fn family(&self) -> &str {
        &self.names.family
    }

    /// Such as `Bold Italic`.
    pub fn style(&self) -> &str {
        &self.names.style
    }

    pub fn style_bits(&self) -> i32 {
        self.names.style_bits
    }

    /// The advance width in font units; glyphs past the last metric share it.
    pub fn advance_units(&self, gid: u32) -> u16 {
        let (at, count) = self.advances;
        if gid >= self.num_glyphs || count == 0 {
            return 0;
        }
        u16_at(&self.file, at + (gid as usize).min(count - 1) * 4).unwrap_or(0)
    }

    pub fn glyph_for(&self, ch: char) -> Option<u32> {
        self.cmap.lookup(&self.file[self.cmap_table.clone()], ch)
    }

    /// The `glyf` entry of a glyph; `None` when it is empty or out of range.
    pub(super) fn glyf_glyph(&self, gid: u32) -> Option<&[u8]> {
        let Outlines::TrueType { loca, long_offsets, glyf } = &self.outlines else {
            return None;
        };
        if gid >= self.num_glyphs {
            return None;
        }
        let (loca, glyf) = (&self.file[loca.clone()], &self.file[glyf.clone()]);
        let offset = |i: usize| {
            let short = || u16_at(loca, i * 2).map(|v| usize::from(v) * 2);
            let long = || u32_at(loca, i * 4).map(|v| v as usize);
            if *long_offsets { long() } else { short() }.ok()
        };
        let start = offset(gid as usize)?;
        let end = offset(gid as usize + 1).unwrap_or(glyf.len()).min(glyf.len());
        glyf.get(start..end).filter(|entry| !entry.is_empty())
    }

    /// `None` for TrueType.
    pub(super) fn cff(&self) -> Option<(&CffFont, &[u8])> {
        match &self.outlines {
            Outlines::Cff { font, table } => Some((font, &self.file[table.clone()])),
            Outlines::TrueType { .. } => None,
        }
    }

    pub(super) fn file(&self) -> &Arc<Vec<u8>> {
        &self.file
    }
}

impl Outlines {
    fn parse(file: &[u8], tables: &Tables<'_>, head: &[u8]) -> Result<Outlines, FontError> {
        for tag in [b"CFF2", b"CFF "] {
            if let Some(table) = tables.range(tag) {
                let font = CffFont::parse(&file[table.clone()])?;
                return Ok(Outlines::Cff { font, table });
            }
        }
        Ok(Outlines::TrueType {
            loca: tables.require(b"loca")?,
            long_offsets: i16_at(head, 50)? != 0,
            glyf: tables.require(b"glyf")?,
        })
    }
}

/// The ascender, descender and line gap: `hhea`, or `OS/2` for fonts that leave it at 0.
fn vertical_metrics(hhea: &[u8], os2: &[u8]) -> Result<[i32; 3], FontError> {
    let signed = |table, at| i16_at(table, at).map_or(0, i32::from);
    let windows = |at| u16_at(os2, at).map_or(0, i32::from);
    let sources = [
        [i16_at(hhea, 4)?.into(), i16_at(hhea, 6)?.into(), signed(hhea, 8)],
        [signed(os2, 68), signed(os2, 70), signed(os2, 72)],
        [windows(74), -windows(76), 0],
    ];
    Ok(sources.into_iter().find(|v| v[..2] != [0, 0]).unwrap_or_default())
}
