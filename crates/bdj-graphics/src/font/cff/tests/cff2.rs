use crate::font::cff::testfont::{cs, Fd, TestFont};
use crate::font::outline::glyph_contours;
use crate::font::{Contour, FontDb, FontError};

fn contours(file: Vec<u8>, gid: u32) -> Result<Vec<Contour>, FontError> {
    let face = FontDb::new().add_face(file)?;
    glyph_contours(&face, gid, 100)
}

/// The same drawing as a CFF 1 charstring.
fn plain(charstring: &str) -> Vec<Contour> {
    contours(
        TestFont::new(&[&format!("{charstring} endchar")]).build(),
        1,
    )
    .unwrap()
}

const SQUARE: &str = "0 0 rmoveto 200 200 -200 hlineto";

#[test]
fn blends_keep_the_default_instance() {
    let cases = [
        ("no variation", SQUARE, SQUARE),
        ("one value, two regions", "0 0 rmoveto 200 50 -60 1 blend 200 -200 hlineto", SQUARE),
        (
            "several values under others",
            "0 0 rmoveto 200 200 -200 11 12 21 22 2 blend hlineto",
            SQUARE,
        ),
        ("another entry", "1 vsindex 0 0 rmoveto 200 7 8 9 1 blend 200 -200 hlineto", SQUARE),
        (
            "an entry without regions",
            "2 vsindex 0 200 1 blend rmoveto 5 hlineto",
            "0 200 rmoveto 5 hlineto",
        ),
        ("no values", "0 0 rmoveto 200 200 -200 0 blend hlineto", SQUARE),
        (
            "hints",
            "1 2 3 4 1 1 2 2 3 3 4 4 4 blend hstemhm 5 6 hintmask #c0 0 0 rmoveto 200 200 -200 hlineto",
            SQUARE,
        ),
        ("subroutines", "0 0 rmoveto -107 callsubr -107 callgsubr", SQUARE),
        ("fractions", "0 0 rmoveto 200.0 1.5 2.5 1 blend 200 -200 hlineto", SQUARE),
    ];
    for (name, charstring, expected) in cases {
        let mut font = TestFont::new(&[charstring]);
        font.global_subrs = vec![cs("200 -200 hlineto")];
        font.fds[0].local_subrs = vec![cs("200 3 4 1 blend")];
        let drawn = contours(font.build_cff2(&[2, 3, 0]), 1).expect(name);
        assert_eq!(drawn, plain(expected), "{name}");
    }
}

#[test]
fn a_blend_may_fill_the_larger_stack() {
    let ones = "1 ".repeat(511);
    let font = TestFont::new(&[&format!("0 0 rmoveto {ones} 1 blend hlineto")]);
    assert_eq!(
        contours(font.build_cff2(&[510]), 1).unwrap(),
        plain("0 0 rmoveto 1 hlineto")
    );
}

#[test]
fn font_dicts_bring_their_own_subroutines_matrix_and_entry() {
    let glyph = "0 0 rmoveto -107 callsubr";
    let mut font = TestFont::new(&[glyph, glyph]);
    let half = Some(["0.0005", "0", "0", "0.0005", "0", "0"]);
    font.fds = vec![
        Fd {
            local_subrs: vec![cs("200 9 1 blend 200 -200 hlineto")],
            matrix: None,
            vsindex: 0,
        },
        Fd {
            local_subrs: vec![cs("400 9 9 1 blend 400 -400 hlineto")],
            matrix: half,
            vsindex: 1,
        },
    ];
    let selects = [
        ("format 0", vec![0, 0, 0, 1]),
        ("format 3", vec![3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 3]),
        (
            "format 4",
            vec![
                4, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 0, 0, 3,
            ],
        ),
    ];
    for (name, select) in selects {
        font.fd_select = Some(select);
        for gid in [1, 2] {
            let drawn = contours(font.build_cff2(&[1, 2]), gid).expect(name);
            assert_eq!(drawn, plain(SQUARE), "{name} glyph {gid}");
        }
    }
}

#[test]
fn malformed_cff2_glyphs_are_errors() {
    let cases = [
        ("blend without a count", "blend"),
        ("blend short of deltas", "0 0 rmoveto 1 2 1 blend hlineto"),
        ("negative blend", "0 0 rmoveto 1 -1 blend hlineto"),
        (
            "missing entry",
            "9 vsindex 0 0 rmoveto 1 1 1 1 blend hlineto",
        ),
        ("vsindex without an operand", "vsindex"),
        ("endchar", "0 0 rmoveto 1 hlineto endchar"),
        ("a width", "50 0 0 rmoveto 1 hlineto"),
    ];
    for (name, charstring) in cases {
        let font = TestFont::new(&[charstring]);
        assert!(contours(font.build_cff2(&[2]), 1).is_err(), "{name}");
    }
    let no_store = TestFont::new(&["0 0 rmoveto 1 1 blend hlineto"]);
    assert!(
        contours(no_store.build_cff2(&[]), 1).is_err(),
        "no variation store"
    );
    let cff1 = TestFont::new(&["0 0 rmoveto 1 0 blend hlineto endchar"]);
    assert!(contours(cff1.build(), 1).is_err(), "blend in CFF 1");
}
