use super::dict::{op, Dict};
use super::index::Index;
use super::path::Matrix;
use super::Version;
use crate::font::sfnt::FontError;

/// What a glyph takes from its font DICT and Private DICT.
#[derive(Debug)]
pub struct FontDict {
    pub local_subrs: Index,
    /// Font units to ems; `None` leaves the scale to `head.unitsPerEm`.
    pub matrix: Option<Matrix>,
    /// The variation data entry charstrings start with (CFF2).
    pub variation_entry: usize,
}

impl FontDict {
    pub fn parse(
        table: &[u8],
        dict: &Dict,
        parent: Option<Matrix>,
        version: Version,
    ) -> Result<FontDict, FontError> {
        let matrix = match (font_matrix(dict)?, parent) {
            (Some(own), Some(parent)) => Some(concat(&own, &parent)),
            (own, parent) => own.or(parent),
        };
        let mut font_dict = FontDict {
            local_subrs: Index::default(),
            matrix: matrix.filter(|m| !is_nominal(m)),
            variation_entry: 0,
        };
        if let Some([len, at]) = dict.offsets(op::PRIVATE)? {
            let private = table
                .get(at..)
                .and_then(|tail| tail.get(..len))
                .ok_or_else(|| FontError("CFF Private DICT out of bounds".into()))?;
            let private = Dict::parse(private)?;
            if let Some(offset) = private.offset(op::SUBRS)? {
                font_dict.local_subrs = Index::parse(table, at + offset, version)?;
            }
            font_dict.variation_entry = private.offset(op::VSINDEX)?.unwrap_or(0);
        }
        Ok(font_dict)
    }
}

pub fn font_matrix(dict: &Dict) -> Result<Option<Matrix>, FontError> {
    let Some(operands) = dict.get(op::FONT_MATRIX) else {
        return Ok(None);
    };
    let matrix: Matrix = operands
        .try_into()
        .map_err(|_| FontError("CFF FontMatrix operand count".into()))?;
    let [a, b, c, d, ..] = matrix;
    if a * d - b * c == 0.0 {
        return Err(FontError("CFF FontMatrix is singular".into()));
    }
    Ok(Some(matrix))
}

/// `inner` followed by `outer`.
fn concat(inner: &Matrix, outer: &Matrix) -> Matrix {
    let [a, b, c, d, e, f] = *inner;
    let [oa, ob, oc, od, oe, of] = *outer;
    [
        a * oa + b * oc,
        a * ob + b * od,
        c * oa + d * oc,
        c * ob + d * od,
        e * oa + f * oc + oe,
        e * ob + f * od + of,
    ]
}

/// The default 1/1000 matrix defers to `head.unitsPerEm`, as FreeType does:
/// 2048-unit fonts often leave it unset.
fn is_nominal(matrix: &Matrix) -> bool {
    let nominal = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];
    matrix
        .iter()
        .zip(nominal)
        .all(|(v, n)| (v - n).abs() < 1e-9)
}
