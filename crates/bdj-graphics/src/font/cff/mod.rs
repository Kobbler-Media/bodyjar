//! CFF outlines: version 1 (Adobe TN 5176 and TN 5177) and CFF2 at its default
//! instance (the OpenType `CFF2` table).

mod charstring;
mod dict;
mod encoding;
mod fd_select;
mod font_dict;
mod index;
mod path;
#[cfg(test)]
mod testfont;
#[cfg(test)]
mod tests;
mod variations;

use crate::font::outline::Contour;
use crate::font::sfnt::{u16_at, u8_at, FontError};
use charstring::Scope;
use dict::{op, Dict};
use fd_select::FdSelect;
use font_dict::{font_matrix, FontDict};
use index::Index;
use variations::Variations;

const MAX_CFF2_STACK: usize = 513;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Version {
    Cff1,
    Cff2,
}

/// A parsed CFF table. It holds offsets only, so every call takes the same
/// table bytes it was parsed from.
#[derive(Debug)]
pub struct CffFont {
    version: Version,
    char_strings: Index,
    global_subrs: Index,
    charset: usize,
    font_dicts: Vec<FontDict>,
    fd_select: Option<FdSelect>,
    variations: Variations,
}

impl CffFont {
    pub fn parse(table: &[u8]) -> Result<CffFont, FontError> {
        let header_size = usize::from(u8_at(table, 2)?);
        match u8_at(table, 0)? {
            1 => CffFont::parse_cff1(table, header_size),
            2 => CffFont::parse_cff2(table, header_size),
            major => Err(FontError(format!("CFF major version {major}"))),
        }
    }

    fn parse_cff1(table: &[u8], header_size: usize) -> Result<CffFont, FontError> {
        let version = Version::Cff1;
        let names = Index::parse(table, header_size, version)?;
        let top_dicts = Index::parse(table, names.end, version)?;
        let strings = Index::parse(table, top_dicts.end, version)?;
        let global_subrs = Index::parse(table, strings.end, version)?;
        let top = Dict::parse(top_dicts.get(table, 0)?)?;
        if top.offset(op::CHAR_STRING_TYPE)?.unwrap_or(2) != 2 {
            return Err(FontError("CFF charstrings are not Type 2".into()));
        }
        let (font_dicts, fd_select) = if top.get(op::ROS).is_some() {
            let fd_select = FdSelect::parse(table, required(&top, op::FD_SELECT)?)?;
            (font_dicts(table, &top, version)?, Some(fd_select))
        } else {
            (vec![FontDict::parse(table, &top, None, version)?], None)
        };
        Ok(CffFont {
            version,
            char_strings: Index::parse(table, required(&top, op::CHAR_STRINGS)?, version)?,
            global_subrs,
            charset: top.offset(op::CHARSET)?.unwrap_or(0),
            font_dicts,
            fd_select,
            variations: Variations::default(),
        })
    }

    fn parse_cff2(table: &[u8], header_size: usize) -> Result<CffFont, FontError> {
        let version = Version::Cff2;
        let top_end = header_size + usize::from(u16_at(table, 3)?);
        let top = table
            .get(header_size..top_end)
            .ok_or_else(|| FontError("CFF2 Top DICT out of bounds".into()))?;
        let top = Dict::parse(top)?;
        let fd_select = top
            .offset(op::FD_SELECT)?
            .map(|at| FdSelect::parse(table, at));
        let variations = top
            .offset(op::VARIATION_STORE)?
            .map(|at| Variations::parse(table, at));
        Ok(CffFont {
            version,
            char_strings: Index::parse(table, required(&top, op::CHAR_STRINGS)?, version)?,
            global_subrs: Index::parse(table, top_end, version)?,
            charset: 0,
            font_dicts: font_dicts(table, &top, version)?,
            fd_select: fd_select.transpose()?,
            variations: variations.transpose()?.unwrap_or_default(),
        })
    }

    /// Glyph `gid`'s flattened contours at `size` pixels per em.
    pub fn contours(
        &self,
        table: &[u8],
        gid: u32,
        size: i32,
        upem: u32,
    ) -> Result<Vec<Contour>, FontError> {
        let gid = gid as usize;
        let fd = match &self.fd_select {
            Some(select) => select.font_dict(table, gid)?,
            None => 0,
        };
        let font_dict = self
            .font_dicts
            .get(fd)
            .ok_or_else(|| FontError(format!("CFF font DICT {fd} missing")))?;
        let subpaths = charstring::interpret(
            &Scope {
                version: self.version,
                table,
                char_strings: self.char_strings,
                global_subrs: self.global_subrs,
                local_subrs: font_dict.local_subrs,
                variations: &self.variations,
                variation_entry: font_dict.variation_entry,
                seac_glyph: &|code| self.seac_glyph(table, code),
            },
            gid,
        )?;
        let em = 1.0 / f64::from(upem);
        let matrix = font_dict.matrix.unwrap_or([em, 0.0, 0.0, em, 0.0, 0.0]);
        subpaths
            .iter()
            .filter_map(|subpath| subpath.flatten(&matrix, size).transpose())
            .collect()
    }

    fn seac_glyph(&self, table: &[u8], code: u8) -> Result<usize, FontError> {
        if self.fd_select.is_some() {
            return Err(FontError("CFF seac in a CID-keyed font".into()));
        }
        encoding::glyph_for_standard_code(table, self.charset, self.char_strings.len(), code)
    }
}

fn font_dicts(table: &[u8], top: &Dict, version: Version) -> Result<Vec<FontDict>, FontError> {
    let dicts = Index::parse(table, required(top, op::FD_ARRAY)?, version)?;
    let top_matrix = font_matrix(top)?;
    (0..dicts.len())
        .map(|i| {
            let dict = Dict::parse(dicts.get(table, i)?)?;
            FontDict::parse(table, &dict, top_matrix, version)
        })
        .collect()
}

fn required(dict: &Dict, operator: u16) -> Result<usize, FontError> {
    dict.offset(operator)?
        .ok_or_else(|| FontError(format!("CFF DICT operator {operator:#x} missing")))
}
