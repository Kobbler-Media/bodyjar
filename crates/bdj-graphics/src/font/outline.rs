//! Glyph outlines as closed polylines in 26.6 pixels. TrueType outlines use integers for everything
//! after the composite transforms, so rendered output matches on every host.

use super::face::FaceModel;
use super::glyf::{Outline, Point};
use super::sfnt::FontError;

/// One flattened contour in 26.6 pixels: y grows down and the baseline is 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contour {
    /// The vertices; the closing edge runs from the last to the first.
    pub pts: Vec<(i32, i32)>,
}

fn round_div(num: i64, den: i64) -> i64 {
    if num >= 0 {
        (num + den / 2) / den
    } else {
        -((-num + den / 2) / den)
    }
}

/// Scale a font-unit coordinate to 26.6 pixels.
fn scale(v: i32, size: i32, upem: u32) -> i32 {
    let scaled = round_div(v as i64 * size as i64 * 64, upem as i64);
    scaled.clamp(-MAX_COORD, MAX_COORD) as i32
}

/// Largest 26.6 coordinate; the flattening and raster maths stay within `i32`.
pub(super) const MAX_COORD: i64 = 1 << 24;

/// Flattens a contour. Two consecutive off-curve points imply an on-curve one
/// halfway between them.
fn decompose_contour(raw: &[Point], size: i32, upem: u32) -> Option<Contour> {
    if raw.is_empty() {
        return None;
    }
    let mut pts: Vec<(i32, i32, bool)> = raw
        .iter()
        .map(|(x, y, on)| (scale(*x, size, upem), -scale(*y, size, upem), *on))
        .collect();
    // Start on the curve; without such a point, halfway from the last to the first.
    let start = match pts.iter().position(|p| p.2) {
        Some(i) => i,
        None => {
            let n = pts.len();
            pts.push((
                (pts[n - 1].0 + pts[0].0) / 2,
                (pts[n - 1].1 + pts[0].1) / 2,
                true,
            ));
            n
        }
    };
    let n = pts.len();
    let mut seq: Vec<(i32, i32, bool)> = Vec::with_capacity(n);
    seq.extend_from_slice(&pts[start..]);
    seq.extend_from_slice(&pts[..start]);
    let close = (seq[0].0, seq[0].1);
    let mut poly: Vec<(i32, i32)> = vec![close];
    let mut cur = close;
    let mut i = 0;
    while i < seq.len() {
        if !seq[i].2 {
            i += 1;
            continue;
        }
        let mut offs: Vec<(i32, i32)> = Vec::new();
        let mut next_on: Option<(i32, i32)> = None;
        let mut k = i + 1;
        while k < seq.len() {
            if seq[k].2 {
                next_on = Some((seq[k].0, seq[k].1));
                break;
            }
            offs.push((seq[k].0, seq[k].1));
            k += 1;
        }
        let end = next_on.unwrap_or(close);
        let mut prev = cur;
        for (idx, o) in offs.iter().enumerate() {
            let end_pt = if idx + 1 < offs.len() {
                ((o.0 + offs[idx + 1].0) / 2, (o.1 + offs[idx + 1].1) / 2)
            } else {
                end
            };
            flatten(prev, *o, end_pt, &mut poly, 0);
            prev = end_pt;
        }
        if offs.is_empty() && cur != end {
            poly.push(end);
        }
        cur = end;
        i = if next_on.is_some() { k } else { seq.len() };
    }
    if poly.len() > 1 && poly[0] == *poly.last().unwrap() {
        poly.pop();
    }
    if poly.len() >= 2 {
        Some(Contour { pts: poly })
    } else {
        None
    }
}

/// Halves the quadratic until `|2c - p0 - p2| < 256` on both axes, which keeps each chord within
/// one
/// pixel of the curve on each axis.
fn flatten(p0: (i32, i32), c: (i32, i32), p2: (i32, i32), poly: &mut Vec<(i32, i32)>, depth: usize) {
    let dx = 2 * c.0 - p0.0 - p2.0;
    let dy = 2 * c.1 - p0.1 - p2.1;
    if depth >= 12 || (dx.abs() < 256 && dy.abs() < 256) {
        poly.push(p2);
        return;
    }
    let m1 = ((p0.0 + c.0) / 2, (p0.1 + c.1) / 2);
    let m2 = ((c.0 + p2.0) / 2, (c.1 + p2.1) / 2);
    let m12 = ((m1.0 + m2.0) / 2, (m1.1 + m2.1) / 2);
    flatten(p0, m1, m12, poly, depth + 1);
    flatten(m12, m2, p2, poly, depth + 1);
}

/// The glyph's contours at `size` pixels per em; none for a blank glyph.
pub fn glyph_contours(face: &FaceModel, gid: u32, size: i32) -> Result<Vec<Contour>, FontError> {
    if gid >= face.num_glyphs {
        return Ok(Vec::new());
    }
    if let Some((cff, table)) = face.cff() {
        return cff.contours(table, gid, size, face.upem);
    }
    let outline = Outline::read(face, gid)?;
    Ok(outline.contours().filter_map(|c| decompose_contour(c, size, face.upem)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::font::testkit::SANS;
    use std::sync::Arc;

    fn sans() -> FaceModel {
        FaceModel::parse(Arc::new(SANS.to_vec()), 0, 0).expect("parse")
    }

    #[test]
    fn m_decomposes_into_contours() {
        let f = sans();
        let m = f.glyph_for('M').expect("M");
        let contours = glyph_contours(&f, m, 24).expect("contours");
        assert_eq!(contours.len(), 1);
        let pts = &contours[0].pts;
        assert!(pts.len() >= 8, "M has at least 8 vertices, got {}", pts.len());
        assert_eq!(pts, &glyph_contours(&f, m, 24).unwrap()[0].pts);
        let ymin = pts.iter().map(|p| p.1).min().unwrap();
        let ymax = pts.iter().map(|p| p.1).max().unwrap();
        let height_px = (ymax - ymin) as f64 / 64.0;
        assert!((10.0..20.0).contains(&height_px), "M's height at 24px: {height_px}");
    }

    #[test]
    fn every_bundled_glyph_decodes_or_fails_cleanly() {
        let f = sans();
        let mut decoded = 0;
        let mut failed = 0;
        for gid in 0..f.num_glyphs {
            match glyph_contours(&f, gid, 16) {
                Ok(_) => decoded += 1,
                Err(_) => failed += 1,
            }
        }
        assert_eq!(failed, 0, "the bundled Sans must decode cleanly");
        assert!(decoded > f.num_glyphs as usize / 2);
    }

    #[test]
    fn the_composites_recurse_into_their_components() {
        let f = sans();
        let ae = f.glyph_for('ä').expect("ä");
        let c = glyph_contours(&f, ae, 24).expect("ä contours");
        assert_eq!(c.len(), 4, "ä: a (2) + dieresis (2)");
        let ac = f.glyph_for('Á').expect("Á");
        let c = glyph_contours(&f, ac, 24).expect("Á contours");
        assert_eq!(c.len(), 3, "Á: A (2) + acute (1)");
    }

    #[test]
    fn the_l_glyph_pins_the_decode_golden() {
        // In font units 'L' spans x 168..1071 and y 0..1409; 24 px scales by 0.75.
        let f = sans();
        let l = f.glyph_for('L').expect("L");
        let c = glyph_contours(&f, l, 24).expect("L contours");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].pts.len(), 6, "L's six points");
        let xs: Vec<i32> = c[0].pts.iter().map(|p| p.0).collect();
        let ys: Vec<i32> = c[0].pts.iter().map(|p| p.1).collect();
        assert_eq!(
            (*xs.iter().min().unwrap(), *xs.iter().max().unwrap()),
            (126, 803),
            "L's x extents at 24px"
        );
        assert_eq!(
            (*ys.iter().min().unwrap(), *ys.iter().max().unwrap()),
            (-1057, 0),
            "L's y extents at 24px (cap height 1409 · 0.75)"
        );
    }

    #[test]
    fn oversized_coordinates_stay_in_the_raster_range() {
        for v in [i32::MIN, i32::MAX] {
            let raw = vec![(v, v, true), (-(v / 2), v, false), (v, 0, false)];
            assert!(decompose_contour(&raw, 4000, 1).is_some());
        }
    }

    #[test]
    fn space_is_empty_but_present() {
        let f = sans();
        let sp = f.glyph_for(' ').expect("space");
        let contours = glyph_contours(&f, sp, 24).expect("space contours");
        assert!(contours.is_empty());
    }
}