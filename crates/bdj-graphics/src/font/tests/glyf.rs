use crate::font::outline::glyph_contours;
use crate::font::testkit::{be, Sfnt};
use crate::font::{FontDb, FontError};

const WORDS: u16 = 0x0001;
const OFFSETS: u16 = 0x0002;
const SCALE: u16 = 0x0008;
const MORE: u16 = 0x0020;
const XY_SCALE: u16 = 0x0040;
const TWO_BY_TWO: u16 = 0x0080;
const SCALED_OFFSET: u16 = 0x0800;
const ONE: u16 = 0x4000;
const MINUS_ONE: u16 = 0xc000;
const HALF: u16 = 0x2000;
const MINUS_TWO: u16 = 0x8000;

type Points<'a> = &'a [(i32, i32)];

fn simple(contours: &[Points]) -> Vec<u8> {
    let points: Vec<_> = contours.concat();
    let mut out = be(&[contours.len() as u16, 0, 0, 0, 0]);
    let mut end = 0;
    for contour in contours {
        end += contour.len() as u16;
        out.extend(be(&[end - 1]));
    }
    out.extend([0, 0]);
    out.extend(vec![1; points.len()]);
    for axis in [|p: &(i32, i32)| p.0, |p: &(i32, i32)| p.1] {
        let mut last = 0;
        for point in &points {
            out.extend(be(&[(axis(point) - last) as u16]));
            last = axis(point);
        }
    }
    out
}

/// `parts` are the raw component words.
fn composite(parts: &[&[u16]]) -> Vec<u8> {
    be(&[&[0xffff, 0, 0, 0, 0], &parts.concat()[..]].concat())
}

fn outline(glyphs: &[Vec<u8>], gid: u32) -> Result<Vec<Vec<(i32, i32)>>, FontError> {
    let face = FontDb::new().add_face(Sfnt::glyphs(glyphs).build())?;
    let contours = glyph_contours(&face, gid, 1)?;
    let up = |(x, y): (i32, i32)| (x, -y);
    Ok(contours.into_iter().map(|c| c.pts.into_iter().map(up).collect()).collect())
}

const BASE: Points = &[(0, 0), (40, 0), (40, 20)];
const MARK: Points = &[(2, 4), (12, 4), (12, 24)];

#[test]
fn components_are_placed_scaled_and_matched() {
    type Case<'a> = (&'a str, Vec<&'a [u16]>, Vec<Points<'a>>);
    let cases: Vec<Case> = vec![
        ("byte offsets", vec![&[OFFSETS, 1, 0x05fd]], vec![&[(5, -3), (45, -3), (45, 17)]]),
        (
            "word offsets",
            vec![&[OFFSETS | WORDS, 1, 300, 0xfed4]],
            vec![&[(300, -300), (340, -300), (340, -280)]],
        ),
        (
            "scale leaves the offset alone",
            vec![&[OFFSETS | SCALE, 1, 0x0a14, HALF]],
            vec![&[(10, 20), (30, 20), (30, 30)]],
        ),
        (
            "scaled offset",
            vec![&[OFFSETS | SCALE | SCALED_OFFSET, 1, 0x0a14, HALF]],
            vec![&[(5, 10), (25, 10), (25, 20)]],
        ),
        (
            "x and y scale",
            vec![&[OFFSETS | XY_SCALE, 1, 0, HALF, MINUS_TWO]],
            vec![&[(0, 0), (20, 0), (20, -40)]],
        ),
        (
            "quarter turn",
            vec![&[OFFSETS | TWO_BY_TWO, 1, 0, 0, ONE, MINUS_ONE, 0]],
            vec![&[(0, 0), (0, 40), (-20, 40)]],
        ),
        (
            "points matched across contours",
            vec![
                &[OFFSETS | MORE, 1, 0],
                &[OFFSETS | MORE, 2, 0],
                &[0, 2, 0x0501],
            ],
            vec![BASE, MARK, &[(2, 24), (12, 24), (12, 44)]],
        ),
        (
            "points matched after scaling, word indices",
            vec![&[OFFSETS | MORE, 1, 0], &[SCALE | WORDS, 2, 1, 2, HALF]],
            vec![BASE, &[(35, -10), (40, -10), (40, 0)]],
        ),
        ("an empty component", vec![&[OFFSETS | MORE, 0, 0], &[OFFSETS, 1, 0]], vec![BASE]),
        ("nested", vec![&[OFFSETS, 3, 0x0101]], vec![&[(2, 2), (42, 2), (42, 22)]]),
    ];
    for (name, parts, expected) in cases {
        let nested = composite(&[&[OFFSETS, 1, 0x0101]]);
        let glyphs = [Vec::new(), simple(&[BASE]), simple(&[MARK]), nested, composite(&parts)];
        assert_eq!(outline(&glyphs, 4).expect(name), expected, "{name}");
    }
}

#[test]
fn broken_composites_are_errors() {
    let cases: [(&str, Vec<&[u16]>); 6] = [
        ("point past the base", vec![&[OFFSETS | MORE, 1, 0], &[0, 1, 0x0300]]),
        ("point past the component", vec![&[OFFSETS | MORE, 1, 0], &[0, 1, 0x0003]]),
        ("itself", vec![&[OFFSETS, 2, 0]]),
        ("itself many times", vec![&[OFFSETS | MORE, 2, 0]; 200]),
        ("truncated matrix", vec![&[OFFSETS | TWO_BY_TWO, 1, 0, ONE]]),
        ("no components", vec![]),
    ];
    for (name, parts) in cases {
        let glyphs = [Vec::new(), simple(&[BASE]), composite(&parts)];
        assert!(outline(&glyphs, 2).is_err(), "{name}");
    }
}

#[test]
fn glyphs_without_an_outline_are_blank() {
    let cases: [(&str, Vec<u8>); 3] =
        [("zero length", vec![]), ("zero contours", vec![0; 10]), ("one point", simple(&[&[(5, 5)]]))];
    for (name, glyph) in cases {
        let font = Sfnt::glyphs(&[Vec::new(), glyph, simple(&[BASE])]);
        let mut db = FontDb::new();
        let face = db.add_face(font.build()).unwrap();
        let raster = db.glyph(&face, 32, 'A').expect(name);
        assert_eq!((raster.advance, raster.width), (32, 0), "{name}");
        assert!(db.glyph(&face, 32, 'B').unwrap().width > 0, "{name}");
    }
}

#[test]
fn malformed_simple_glyphs_are_errors() {
    let glyph = |ends: &[u16]| {
        let header = be(&[ends.len() as u16, 0, 0, 0, 0]);
        [header, be(ends), vec![0, 0], vec![0x31; 8]].concat()
    };
    assert_eq!(outline(&[glyph(&[1, 3])], 0), Ok(vec![]));
    for ends in [&[3, 0, 3][..], &[2, 1, 0, 3], &[9]] {
        assert!(outline(&[glyph(ends)], 0).is_err(), "{ends:?}");
    }
    assert!(outline(&[be(&[1])], 0).is_err(), "only a contour count");
}
