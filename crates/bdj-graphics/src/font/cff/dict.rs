use crate::font::sfnt::{i16_at, u32_at, u8_at, FontError};

/// Two-byte operators are `0x0c00 | second byte`.
pub mod op {
    pub const CHARSET: u16 = 15;
    pub const CHAR_STRINGS: u16 = 17;
    pub const PRIVATE: u16 = 18;
    pub const SUBRS: u16 = 19;
    pub const VSINDEX: u16 = 22;
    pub const VARIATION_STORE: u16 = 24;
    pub const CHAR_STRING_TYPE: u16 = 0x0c06;
    pub const FONT_MATRIX: u16 = 0x0c07;
    pub const ROS: u16 = 0x0c1e;
    pub const FD_ARRAY: u16 = 0x0c24;
    pub const FD_SELECT: u16 = 0x0c25;
}

/// The CFF2 limit; CFF 1 allows 48.
const MAX_OPERANDS: usize = 513;
const MAX_REAL_LEN: usize = 64;

pub struct Dict(Vec<(u16, Vec<f64>)>);

impl Dict {
    pub fn parse(data: &[u8]) -> Result<Dict, FontError> {
        let mut entries = Vec::new();
        let mut operands = Vec::new();
        let mut at = 0;
        while at < data.len() {
            let b0 = data[at];
            // CFF2 adds operators 22 to 24. `blend` (23) is stored as its own entry, which empties
            // the hint
            // values it applies to. Nothing reads those.
            if b0 <= 24 {
                let mut operator = u16::from(b0);
                at += 1;
                if b0 == 12 {
                    operator = 0x0c00 | u16::from(u8_at(data, at)?);
                    at += 1;
                }
                entries.push((operator, std::mem::take(&mut operands)));
                continue;
            }
            if operands.len() == MAX_OPERANDS {
                return Err(FontError("CFF DICT operand overflow".into()));
            }
            let (value, len) = number(data, at)?;
            operands.push(value);
            at += len;
        }
        Ok(Dict(entries))
    }

    pub fn get(&self, operator: u16) -> Option<&[f64]> {
        let entry = self.0.iter().find(|(op, _)| *op == operator)?;
        Some(&entry.1)
    }

    pub fn offset(&self, operator: u16) -> Result<Option<usize>, FontError> {
        Ok(self.offsets::<1>(operator)?.map(|[offset]| offset))
    }

    /// The operands of `operator` as `N` offsets or sizes.
    pub fn offsets<const N: usize>(&self, operator: u16) -> Result<Option<[usize; N]>, FontError> {
        let Some(operands) = self.get(operator) else {
            return Ok(None);
        };
        let valid = |v: &f64| (0.0..=f64::from(i32::MAX)).contains(v) && v.fract() == 0.0;
        if operands.len() != N || !operands.iter().all(valid) {
            return Err(FontError(format!(
                "CFF DICT operator {operator:#x} operands"
            )));
        }
        Ok(Some(std::array::from_fn(|i| operands[i] as usize)))
    }
}

/// The number at `at` and its encoded length.
fn number(data: &[u8], at: usize) -> Result<(f64, usize), FontError> {
    match data[at] {
        28 => Ok((f64::from(i16_at(data, at + 1)?), 3)),
        29 => Ok((f64::from(u32_at(data, at + 1)? as i32), 5)),
        30 => real(&data[at + 1..]).map(|(value, len)| (value, len + 1)),
        b0 => small_int(b0, data.get(at + 1).copied()).map(|(v, len)| (f64::from(v), len)),
    }
}

/// The one- and two-byte integer forms that DICTs and charstrings share.
pub fn small_int(b0: u8, b1: Option<u8>) -> Result<(i32, usize), FontError> {
    let high = i32::from(b0);
    let low = || {
        b1.map(i32::from)
            .ok_or_else(|| FontError("CFF number truncated".into()))
    };
    match b0 {
        32..=246 => Ok((high - 139, 1)),
        247..=250 => Ok(((high - 247) * 256 + low()? + 108, 2)),
        251..=254 => Ok((-(high - 251) * 256 - low()? - 108, 2)),
        _ => Err(FontError(format!("CFF reserved byte {b0}"))),
    }
}

fn real(data: &[u8]) -> Result<(f64, usize), FontError> {
    let mut text = String::new();
    for (i, nibble) in data.iter().flat_map(|b| [b >> 4, b & 15]).enumerate() {
        match nibble {
            0..=9 => text.push(char::from(b'0' + nibble)),
            10 => text.push('.'),
            11 => text.push('E'),
            12 => text.push_str("E-"),
            14 => text.push('-'),
            15 => {
                let value = text.parse().ok().filter(|v: &f64| v.is_finite());
                return value
                    .map(|v| (v, i / 2 + 1))
                    .ok_or_else(|| FontError(format!("CFF real {text:?}")));
            }
            _ => break,
        }
        if text.len() > MAX_REAL_LEN {
            break;
        }
    }
    Err(FontError("CFF real malformed".into()))
}
