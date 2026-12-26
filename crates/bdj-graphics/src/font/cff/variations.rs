use super::MAX_CFF2_STACK;
use crate::font::sfnt::{u16_at, u32_at, FontError};

/// How many regions each variation data entry of a CFF2 table blends. Only the default instance is
/// drawn: every region's scalar is 0 there, so `blend` keeps the defaults and drops the deltas.
#[derive(Debug, Default)]
pub struct Variations(Vec<usize>);

impl Variations {
    /// Read the variation store, which follows a 16-bit length.
    pub fn parse(table: &[u8], at: usize) -> Result<Variations, FontError> {
        let store = table.get(at + 2..).unwrap_or_default();
        (0..usize::from(u16_at(store, 6)?))
            .map(|i| {
                let entry = u32_at(store, 8 + i * 4)? as usize;
                u16_at(store, entry.saturating_add(4)).map(usize::from)
            })
            .collect::<Result<_, _>>()
            .map(Variations)
    }

    pub fn blend(&self, entry: usize, stack: &mut Vec<f64>) -> Result<(), FontError> {
        let regions = *self
            .0
            .get(entry)
            .ok_or_else(|| FontError(format!("CFF2 variation data {entry} missing")))?;
        let count = stack
            .pop()
            .filter(|n| (0.0..=MAX_CFF2_STACK as f64).contains(n))
            .ok_or_else(|| FontError("CFF2 blend count".into()))? as usize;
        let deltas = count * regions;
        if stack.len() < count + deltas {
            return Err(FontError("CFF2 blend operand count".into()));
        }
        stack.truncate(stack.len() - deltas);
        Ok(())
    }
}
