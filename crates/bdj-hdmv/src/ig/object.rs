//! The Object Definition Segment and its run-length coding.

use super::reader::Reader;
use super::IgError;

/// A palette-indexed bitmap. It stays run-length coded in memory, because a
/// menu can hold hundreds of full-screen animation frames.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IgObject {
    pub id: u16,
    pub version: u8,
    pub width: u16,
    pub height: u16,
    rle: Box<[u8]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Run {
    pub x: u32,
    pub y: u32,
    pub len: u32,
    pub color: u8,
}

impl IgObject {
    /// Byte offset of the sequence descriptor within the segment body.
    pub(crate) const SEQUENCE_AT: usize = 3;

    /// Parses a whole body whose fragments have been joined.
    pub(crate) fn parse(body: &[u8]) -> Result<Self, IgError> {
        let mut r = Reader::new(body);
        let id = r.u16()?;
        let version = r.u8()?;
        let _sequence = r.u8()?;
        let declared = r.u24()? as usize;
        let data = r.rest();
        if declared != data.len() {
            return Err(IgError::Length { declared, actual: data.len() });
        }
        let mut r = Reader::new(data);
        let (width, height) = (r.u16()?, r.u16()?);
        let object = Self { id, version, width, height, rle: r.rest().into() };
        if !object.runs(|_| {}) {
            return Err(IgError::BadRle { id, width, height });
        }
        Ok(object)
    }

    /// Visits the runs in raster order. Returns whether they filled the bitmap
    /// exactly, with a line cut short by an end-of-line code counting as full.
    pub(crate) fn runs(&self, mut visit: impl FnMut(Run)) -> bool {
        let (width, height) = (u32::from(self.width), u32::from(self.height));
        if width == 0 || height == 0 {
            return false;
        }
        let mut codes = self.rle.iter().map(|&b| u32::from(b));
        let (mut x, mut y) = (0, 0);
        while let Some(first) = codes.next() {
            let Some((mut len, color)) = decode_run(first, &mut codes) else { return false };
            if len == 0 && x > 0 {
                x = 0;
                y += 1;
            }
            while len > 0 {
                if y >= height {
                    return false;
                }
                let part = len.min(width - x);
                visit(Run { x, y, len: part, color });
                len -= part;
                x += part;
                if x == width {
                    x = 0;
                    y += 1;
                }
            }
        }
        x == 0 && y == height
    }
}

/// Decodes one code to `(length, color)`. Length 0 ends the line.
fn decode_run(first: u32, codes: &mut impl Iterator<Item = u32>) -> Option<(u32, u8)> {
    if first != 0 {
        return Some((1, first as u8));
    }
    let flags = codes.next()?;
    let mut len = flags & 0x3f;
    if flags & 0x40 != 0 {
        len = len << 8 | codes.next()?;
    }
    let color = if flags & 0x80 != 0 { codes.next()? as u8 } else { 0 };
    Some((len, color))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(width: u16, height: u16, rle: &[u8]) -> IgObject {
        IgObject { id: 1, version: 0, width, height, rle: rle.into() }
    }

    fn pixels(o: &IgObject) -> Option<Vec<u8>> {
        let mut out = vec![0xee; o.width as usize * o.height as usize];
        let ok = o.runs(|r| {
            let at = (r.y * u32::from(o.width) + r.x) as usize;
            out[at..at + r.len as usize].fill(r.color);
        });
        ok.then_some(out)
    }

    #[test]
    fn decodes_every_code_form() {
        type Case = (&'static str, u16, u16, &'static [u8], Option<Vec<u8>>);
        let cases: [Case; 9] = [
            ("literals", 3, 1, &[1, 2, 3, 0, 0], Some(vec![1, 2, 3])),
            ("short transparent run", 4, 1, &[0, 0x04, 0, 0], Some(vec![0; 4])),
            ("long transparent run", 300, 1, &[0, 0x41, 0x2c, 0, 0], Some(vec![0; 300])),
            ("short color run", 5, 1, &[0, 0x85, 9, 0, 0], Some(vec![9; 5])),
            ("long color run", 300, 1, &[0, 0xc1, 0x2c, 9, 0, 0], Some(vec![9; 300])),
            ("run wraps over lines", 2, 2, &[0, 0x84, 9], Some(vec![9; 4])),
            ("too many pixels", 2, 1, &[1, 2, 3, 0, 0], None),
            ("missing line", 2, 2, &[1, 2, 0, 0], None),
            ("cut inside a code", 2, 1, &[1, 2, 0], None),
        ];
        for (name, w, h, rle, want) in cases {
            assert_eq!(pixels(&object(w, h, rle)), want, "{name}");
        }
    }
}
