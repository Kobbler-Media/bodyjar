use crate::font::sfnt::{u16_at, u8_at, FontError};

/// The predefined ISOAdobe charset, where glyph `n` is SID `n`.
const ISO_ADOBE: usize = 0;
const EXPERT_SUBSET: usize = 2;

/// StandardEncoding as (first code, last code, first SID) runs.
const STANDARD_ENCODING: [(u8, u8, u16); 14] = [
    (32, 126, 1),
    (161, 175, 96),
    (177, 180, 111),
    (182, 189, 115),
    (191, 191, 123),
    (193, 200, 124),
    (202, 203, 132),
    (205, 208, 134),
    (225, 225, 138),
    (227, 227, 139),
    (232, 235, 140),
    (241, 241, 144),
    (245, 245, 145),
    (248, 251, 146),
];

/// The glyph a `seac` component code names.
pub fn glyph_for_standard_code(
    table: &[u8],
    charset: usize,
    glyph_count: usize,
    code: u8,
) -> Result<usize, FontError> {
    let missing = || FontError(format!("CFF seac code {code} has no glyph"));
    let sid = STANDARD_ENCODING
        .iter()
        .find(|(first, last, _)| (*first..=*last).contains(&code))
        .map(|(first, _, sid)| sid + u16::from(code - first))
        .ok_or_else(missing)?;
    if charset == ISO_ADOBE {
        return Ok(usize::from(sid));
    }
    if charset <= EXPERT_SUBSET {
        return Err(missing());
    }
    custom_charset_glyph(table, charset, glyph_count, sid)?.ok_or_else(missing)
}

fn custom_charset_glyph(
    table: &[u8],
    charset: usize,
    glyph_count: usize,
    sid: u16,
) -> Result<Option<usize>, FontError> {
    let format = u8_at(table, charset)?;
    let mut at = charset + 1;
    let mut gid = 1;
    while gid < glyph_count {
        let first = u16_at(table, at)?;
        let (left, len) = match format {
            0 => (0, 2),
            1 => (u16::from(u8_at(table, at + 2)?), 3),
            2 => (u16_at(table, at + 2)?, 4),
            _ => return Err(FontError(format!("CFF charset format {format}"))),
        };
        if sid >= first && sid - first <= left {
            return Ok(Some(gid + usize::from(sid - first)));
        }
        gid += usize::from(left) + 1;
        at += len;
    }
    Ok(None)
}
