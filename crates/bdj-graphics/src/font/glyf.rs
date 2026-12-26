//! TrueType outlines: simple and composite `glyf` entries.

use super::face::FaceModel;
use super::sfnt::{u16_at, u8_at, FontError};

/// An outline point in font units, and whether it is on the curve.
pub type Point = (i32, i32, bool);

const MAX_COMPONENT_DEPTH: usize = 8;
/// Bound nested composites, whose work grows exponentially with depth.
const MAX_COMPONENTS: usize = 1024;
const MAX_POINTS: usize = 1 << 18;

mod simple {
    pub const ON_CURVE: u8 = 0x01;
    pub const X_BYTE: u8 = 0x02;
    pub const Y_BYTE: u8 = 0x04;
    pub const REPEAT: u8 = 0x08;
    pub const X_SAME_OR_POSITIVE: u8 = 0x10;
    pub const Y_SAME_OR_POSITIVE: u8 = 0x20;
}

mod component {
    pub const WORDS: u16 = 0x0001;
    pub const OFFSETS: u16 = 0x0002;
    pub const SCALE: u16 = 0x0008;
    pub const MORE: u16 = 0x0020;
    pub const XY_SCALE: u16 = 0x0040;
    pub const TWO_BY_TWO: u16 = 0x0080;
    pub const SCALED_OFFSET: u16 = 0x0800;
}

/// The closed contours of a glyph.
#[derive(Default)]
pub struct Outline {
    points: Vec<Point>,
    /// Where each contour ends in `points`.
    ends: Vec<usize>,
}

impl Outline {
    pub fn read(face: &FaceModel, gid: u32) -> Result<Outline, FontError> {
        let mut components = 0;
        glyph(face, gid, 0, &mut components)
    }

    pub fn contours(&self) -> impl Iterator<Item = &[Point]> {
        let starts = std::iter::once(0).chain(self.ends.iter().copied());
        starts.zip(&self.ends).map(|(start, end)| &self.points[start..*end])
    }

    fn append(&mut self, other: Outline) -> Result<(), FontError> {
        let base = self.points.len();
        self.points.extend(other.points);
        self.ends.extend(other.ends.iter().map(|end| base + end));
        if self.points.len() > MAX_POINTS {
            return Err(FontError("composite glyph has too many points".into()));
        }
        Ok(())
    }
}

struct Reader<'g> {
    data: &'g [u8],
    at: usize,
}

impl Reader<'_> {
    fn u8(&mut self) -> Result<u8, FontError> {
        self.at += 1;
        u8_at(self.data, self.at - 1)
    }

    fn u16(&mut self) -> Result<u16, FontError> {
        self.at += 2;
        u16_at(self.data, self.at - 2)
    }

    fn i16(&mut self) -> Result<i32, FontError> {
        self.u16().map(|v| i32::from(v as i16))
    }

    fn f2dot14(&mut self) -> Result<f64, FontError> {
        self.i16().map(|v| f64::from(v) / 16384.0)
    }
}

fn glyph(
    face: &FaceModel,
    gid: u32,
    depth: usize,
    components: &mut usize,
) -> Result<Outline, FontError> {
    let Some(data) = face.glyf_glyph(gid) else {
        return Ok(Outline::default());
    };
    let mut entry = Reader { data, at: 0 };
    let contours = entry.i16()?;
    entry.at = 10;
    match usize::try_from(contours) {
        Ok(contours) => simple_glyph(&mut entry, contours),
        Err(_) if depth == MAX_COMPONENT_DEPTH => {
            Err(FontError("composite glyph nested too deeply".into()))
        }
        Err(_) => composite_glyph(face, &mut entry, depth, components),
    }
}

fn simple_glyph(entry: &mut Reader<'_>, contours: usize) -> Result<Outline, FontError> {
    if contours == 0 {
        return Ok(Outline::default());
    }
    let ends = (0..contours)
        .map(|_| entry.u16().map(|last| usize::from(last) + 1))
        .collect::<Result<Vec<_>, _>>()?;
    if !ends.is_sorted() {
        return Err(FontError("glyf contour ends out of order".into()));
    }
    let count = ends[contours - 1];
    let instructions = usize::from(entry.u16()?);
    entry.at += instructions;
    let mut flags = Vec::with_capacity(count);
    while flags.len() < count {
        let flag = entry.u8()?;
        let repeats = if flag & simple::REPEAT != 0 { entry.u8()? } else { 0 };
        flags.extend(std::iter::repeat_n(flag, usize::from(repeats) + 1));
    }
    flags.truncate(count);
    let xs = coordinates(entry, &flags, simple::X_BYTE, simple::X_SAME_OR_POSITIVE)?;
    let ys = coordinates(entry, &flags, simple::Y_BYTE, simple::Y_SAME_OR_POSITIVE)?;
    let on_curve = flags.iter().map(|flag| flag & simple::ON_CURVE != 0);
    let points = xs.into_iter().zip(ys).zip(on_curve).map(|((x, y), on)| (x, y, on)).collect();
    Ok(Outline { points, ends })
}

fn coordinates(
    entry: &mut Reader<'_>,
    flags: &[u8],
    byte: u8,
    same_or_positive: u8,
) -> Result<Vec<i32>, FontError> {
    let mut value = 0;
    flags
        .iter()
        .map(|flag| {
            value += match (flag & byte != 0, flag & same_or_positive != 0) {
                (true, true) => i32::from(entry.u8()?),
                (true, false) => -i32::from(entry.u8()?),
                (false, true) => 0,
                (false, false) => entry.i16()?,
            };
            Ok(value)
        })
        .collect()
}

fn composite_glyph(
    face: &FaceModel,
    entry: &mut Reader<'_>,
    depth: usize,
    components: &mut usize,
) -> Result<Outline, FontError> {
    let mut out = Outline::default();
    loop {
        *components += 1;
        if *components > MAX_COMPONENTS {
            return Err(FontError("composite glyph has too many components".into()));
        }
        let flags = entry.u16()?;
        let gid = u32::from(entry.u16()?);
        let args = arguments(entry, flags)?;
        let matrix = matrix(entry, flags)?;
        let mut part = glyph(face, gid, depth + 1, components)?;
        transform(&mut part.points, matrix, (0.0, 0.0));
        let offset = if flags & component::OFFSETS != 0 {
            offset(args, flags, matrix)
        } else {
            matched_offset(args, &out.points, &part.points)?
        };
        transform(&mut part.points, IDENTITY, offset);
        out.append(part)?;
        if flags & component::MORE == 0 {
            return Ok(out);
        }
    }
}

/// Signed offsets, or unsigned point indices.
fn arguments(entry: &mut Reader<'_>, flags: u16) -> Result<[i32; 2], FontError> {
    let words = flags & component::WORDS != 0;
    let signed = flags & component::OFFSETS != 0;
    let mut next = || match (words, signed) {
        (true, true) => entry.i16(),
        (true, false) => entry.u16().map(i32::from),
        (false, true) => entry.u8().map(|v| i32::from(v as i8)),
        (false, false) => entry.u8().map(i32::from),
    };
    Ok([next()?, next()?])
}

/// `x' = m0·x + m2·y`, `y' = m1·x + m3·y`.
type Matrix = [f64; 4];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0];

fn matrix(entry: &mut Reader<'_>, flags: u16) -> Result<Matrix, FontError> {
    let mut next = || entry.f2dot14();
    if flags & component::SCALE != 0 {
        let scale = next()?;
        Ok([scale, 0.0, 0.0, scale])
    } else if flags & component::XY_SCALE != 0 {
        Ok([next()?, 0.0, 0.0, next()?])
    } else if flags & component::TWO_BY_TWO != 0 {
        Ok([next()?, next()?, next()?, next()?])
    } else {
        Ok(IDENTITY)
    }
}

fn transform(points: &mut [Point], [a, b, c, d]: Matrix, (dx, dy): (f64, f64)) {
    for (x, y, _) in points {
        let (px, py) = (f64::from(*x), f64::from(*y));
        *x = (a * px + c * py + dx).round() as i32;
        *y = (b * px + d * py + dy).round() as i32;
    }
}

fn offset(args: [i32; 2], flags: u16, [a, b, c, d]: Matrix) -> (f64, f64) {
    let [dx, dy] = args.map(f64::from);
    if flags & component::SCALED_OFFSET != 0 {
        // FreeType's reading of the flag: each axis by the length of its matrix row.
        (dx * a.hypot(c), dy * b.hypot(d))
    } else {
        (dx, dy)
    }
}

/// The offset that puts point `args[1]` of the component on point `args[0]` of
/// the glyph so far.
fn matched_offset(
    args: [i32; 2],
    base: &[Point],
    part: &[Point],
) -> Result<(f64, f64), FontError> {
    let [to, from] = [(base, args[0]), (part, args[1])]
        .map(|(points, index)| points.get(index as usize).copied());
    let (Some(to), Some(from)) = (to, from) else {
        return Err(FontError("composite glyph matches a missing point".into()));
    };
    Ok((f64::from(to.0) - f64::from(from.0), f64::from(to.1) - f64::from(from.1)))
}
