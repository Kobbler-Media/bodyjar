use crate::font::cff::testfont::{cs, Fd, TestFont};
use crate::font::outline::glyph_contours;
use crate::font::{Contour, FontDb, FontError};

pub const HALF_SCALE: [&str; 6] = ["0.0005", "0", "0", "0.0005", "0", "0"];
const NOMINAL: [&str; 6] = ["0.001", "0", "0", "0.001", "0", "0"];
const IDENTITY: [&str; 6] = ["1", "0", "0", "1", "0", "0"];

fn contours(font: &TestFont, gid: u32) -> Result<Vec<Contour>, FontError> {
    let face = FontDb::new().add_face(font.build())?;
    glyph_contours(&face, gid, 100)
}

fn outline(charstring: &str) -> Result<Vec<Contour>, FontError> {
    contours(&TestFont::new(&[charstring]), 1)
}

fn square(side: i32) -> Vec<Contour> {
    outline(&format!(
        "0 0 rmoveto {side} {side} -{side} hlineto endchar"
    ))
    .unwrap()
}

#[test]
fn rectangles_and_curves_rasterise_to_the_authored_coverage() {
    let cases: [(&str, i32, i32, u32, &[u8]); 3] = [
        (
            "100 0 rmoveto 250 200 -250 hlineto endchar",
            1,
            2,
            3,
            &[255, 255, 127, 255, 255, 127],
        ),
        (
            "0 -100 rmoveto 300 300 -300 hlineto 100 -200 rmoveto 100 100 -100 vlineto endchar",
            0,
            2,
            3,
            &[255, 255, 255, 255, 0, 255, 255, 255, 255],
        ),
        // A quarter disc of radius 3.6 px: samples with x^2 + y^2 < 3.6^2.
        (
            "0 0 rmoveto 360 hlineto 199 -161 161 -199 vhcurveto endchar",
            0,
            4,
            4,
            &[
                127, 63, 0, 0, 255, 255, 159, 0, 255, 255, 255, 63, 255, 255, 255, 127,
            ],
        ),
    ];
    for (charstring, left, top, width, alpha) in cases {
        let mut db = FontDb::new();
        let face = db.add_face(TestFont::new(&[charstring]).build()).unwrap();
        let glyph = db.glyph(&face, 10, 'A').unwrap();
        assert_eq!(
            (glyph.left, glyph.top, glyph.width),
            (left, top, width),
            "{charstring}"
        );
        assert_eq!(glyph.alpha, alpha, "{charstring}");
        assert_eq!(glyph.advance, 6, "{charstring}");
    }
}

#[test]
fn metrics_come_from_the_sfnt_tables() {
    let mut db = FontDb::new();
    let face = db
        .add_face(TestFont::new(&["endchar", "endchar"]).build())
        .unwrap();
    assert_eq!(
        (face.family(), face.upem, face.num_glyphs),
        ("Test", 1000, 3)
    );
    let line = db.line_px(&face, 20);
    assert_eq!((line.ascent, line.descent), (16, 4));
    assert_eq!(db.string_advance(&face, 20, "AB"), 12 + 14);
    let blank = db.glyph(&face, 20, 'B').unwrap();
    assert_eq!((blank.advance, blank.width), (14, 0));
}

#[test]
fn operators_match_their_expanded_form() {
    let cases = [
        ("10 20 30 hlineto", "10 0 0 20 30 0 rlineto"),
        ("10 20 30 vlineto", "0 10 20 0 0 30 rlineto"),
        ("10 20 30 40 hvcurveto", "10 0 20 30 0 40 rrcurveto"),
        ("10 20 30 40 5 hvcurveto", "10 0 20 30 5 40 rrcurveto"),
        (
            "10 20 30 40 50 60 70 80 9 hvcurveto",
            "10 0 20 30 0 40 0 50 60 70 80 9 rrcurveto",
        ),
        ("10 20 30 40 vhcurveto", "0 10 20 30 40 0 rrcurveto"),
        ("10 20 30 40 5 vhcurveto", "0 10 20 30 40 5 rrcurveto"),
        (
            "7 10 20 30 40 11 21 31 41 vvcurveto",
            "7 10 20 30 0 40 0 11 21 31 0 41 rrcurveto",
        ),
        (
            "7 10 20 30 40 11 21 31 41 hhcurveto",
            "10 7 20 30 40 0 11 0 21 31 41 0 rrcurveto",
        ),
        (
            "1 2 30 4 5 60 70 80 rcurveline",
            "1 2 30 4 5 60 rrcurveto 70 80 rlineto",
        ),
        (
            "70 80 1 2 30 4 5 60 rlinecurve",
            "70 80 rlineto 1 2 30 4 5 60 rrcurveto",
        ),
        (
            "10 20 30 40 50 60 70 hflex",
            "10 0 20 30 40 0 50 0 60 -30 70 0 rrcurveto",
        ),
        (
            "1 2 30 4 5 60 7 80 9 10 11 90 50 flex",
            "1 2 30 4 5 60 7 80 9 10 11 90 rrcurveto",
        ),
        (
            "10 5 20 30 40 50 60 -20 70 hflex1",
            "10 5 20 30 40 0 50 0 60 -20 70 -15 rrcurveto",
        ),
        (
            "10 1 20 2 30 3 40 4 50 5 60 flex1",
            "10 1 20 2 30 3 40 4 50 5 60 -15 rrcurveto",
        ),
        (
            "1 10 2 20 3 30 4 40 5 50 60 flex1",
            "1 10 2 20 3 30 4 40 5 50 -15 60 rrcurveto",
        ),
    ];
    for (compact, expanded) in cases {
        let with = |ops: &str| outline(&format!("10 20 rmoveto {ops} endchar")).unwrap();
        assert!(!with(compact).is_empty(), "{compact}");
        assert_eq!(with(compact), with(expanded), "{compact}");
    }
}

#[test]
fn every_number_encoding_decodes() {
    let points = outline("50 -50 rmoveto 1.5 200 -300 2000 rlineto endchar").unwrap();
    // 6.4 units of 26.6 pixels per font unit at size 100, y down.
    assert_eq!(points[0].pts, [(320, 320), (330, -960), (-1590, -13760)]);
}

#[test]
fn widths_and_hints_do_not_move_the_outline() {
    let body = "200 200 -200 hlineto endchar";
    let prefixes = [
        "33 0 0 rmoveto",
        "33 0 hmoveto",
        "33 0 vmoveto",
        "33 1 2 hstem 3 4 vstem 0 hmoveto",
        "1 2 hstemhm 3 4 hintmask #0e 0 hmoveto",
        "33 1 2 hstemhm 3 4 vstemhm hintmask #15 0 hmoveto",
        "1 1 1 1 1 1 1 1 1 1 hstemhm 1 1 1 1 1 1 1 1 cntrmask #0e #0e 0 hmoveto",
    ];
    for prefix in prefixes {
        assert_eq!(
            outline(&format!("{prefix} {body}")).unwrap(),
            square(200),
            "{prefix}"
        );
    }
}

#[test]
fn subroutine_bias_follows_the_index_size() {
    for (count, bias) in [(1, 107), (1239, 107), (1240, 1131)] {
        let subrs = || {
            let mut subrs = vec![cs("return"); count];
            subrs[count - 1] = cs("200 200 -200 hlineto return");
            subrs
        };
        let last = count as i32 - 1 - bias;
        for op in ["callsubr", "callgsubr"] {
            let mut font = TestFont::new(&[&format!("0 hmoveto {last} {op} endchar")]);
            match op {
                "callsubr" => font.fds[0].local_subrs = subrs(),
                _ => font.global_subrs = subrs(),
            }
            assert_eq!(contours(&font, 1).unwrap(), square(200), "{count} {op}");
        }
    }
}

#[test]
fn endchar_inside_a_subroutine_ends_the_glyph() {
    let mut font = TestFont::new(&["0 hmoveto -107 callgsubr"]);
    font.global_subrs = vec![cs("200 200 -200 hlineto endchar")];
    assert_eq!(contours(&font, 1).unwrap(), square(200));
}

#[test]
fn seac_composes_base_and_offset_accent() {
    // Standard codes 65 (A, SID 34), 200 (dieresis, SID 131), 245 (dotlessi, SID 145).
    let base =
        "33 1 1 1 1 1 1 1 1 1 1 1 1 1 1 hstemhm hintmask #80 0 hmoveto 50 50 -50 hlineto endchar";
    let accent = "1 1 1 1 hstemhm hintmask #80 0 hmoveto 20 20 -20 hlineto endchar";
    let expected =
        outline("0 hmoveto 50 50 -50 hlineto 100 150 rmoveto 20 20 -20 hlineto endchar").unwrap();
    let charsets: [(&str, Vec<u8>); 3] = [
        ("format 0", vec![0, 0, 34, 0, 131, 0, 200]),
        ("format 1", vec![1, 0, 34, 0, 0, 131, 0, 0, 200, 0]),
        ("format 2", vec![2, 0, 34, 0, 0, 0, 131, 0, 0, 0, 200, 0, 0]),
    ];
    for (name, charset) in charsets {
        for width in ["", "44 "] {
            let composed = format!("{width}100 200 65 200 endchar");
            let mut font = TestFont::new(&[base, accent, &composed]);
            font.charset = Some(charset.clone());
            assert_eq!(contours(&font, 3).unwrap(), expected, "{name} {width}");
        }
    }

    let mut glyphs = vec!["endchar"; 146];
    glyphs[130] = accent;
    glyphs[144] = base;
    glyphs[145] = "100 200 245 200 endchar";
    assert_eq!(
        contours(&TestFont::new(&glyphs), 146).unwrap(),
        expected,
        "ISOAdobe"
    );
}

#[test]
fn font_matrix_scales_the_outline() {
    let glyph = "0 hmoveto 400 400 -400 hlineto endchar";
    let sheared = ["0.001", "0", "0.0005", "0.001", "0.1", "0"];
    let cases = [
        ("absent", 1000, None, square(400)),
        ("absent follows head", 2000, None, square(200)),
        ("nominal follows head", 2000, Some(NOMINAL), square(200)),
        ("half", 1000, Some(HALF_SCALE), square(200)),
        ("matching head", 2000, Some(HALF_SCALE), square(200)),
        (
            "sheared and translated",
            1000,
            Some(sheared),
            outline("100 hmoveto 400 0 200 400 -400 0 rlineto endchar").unwrap(),
        ),
    ];
    for (name, upem, matrix, expected) in cases {
        let mut font = TestFont::new(&[glyph]);
        font.upem = upem;
        font.matrix = matrix;
        assert_eq!(contours(&font, 1).unwrap(), expected, "{name}");
    }
}

/// Glyph 1 uses FD 0 (a 200-unit square), glyph 2 uses FD 1 (400 units).
pub fn cid_font(fd_select: Vec<u8>) -> TestFont {
    let glyph = "0 hmoveto -107 callsubr endchar";
    let mut font = TestFont::new(&[glyph, glyph]);
    font.fds = [200, 400]
        .map(|side| Fd {
            local_subrs: vec![cs(&format!("{side} {side} -{side} hlineto return"))],
            ..Fd::default()
        })
        .to_vec();
    font.fd_select = Some(fd_select);
    font
}

#[test]
fn cid_glyphs_use_their_own_font_dict() {
    let selects = [
        ("format 0", vec![0, 0, 0, 1]),
        ("format 3", vec![3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 3]),
    ];
    let matrices = [
        ("no matrix", None, None, 400),
        ("font dict only", None, Some(HALF_SCALE), 200),
        ("both", Some(NOMINAL), Some(IDENTITY), 400),
        (
            "concatenated",
            Some(HALF_SCALE),
            Some(["0.5", "0", "0", "0.5", "0", "0"]),
            100,
        ),
    ];
    for (format, select) in &selects {
        for (name, top, fd, side) in matrices {
            let mut font = cid_font(select.clone());
            font.matrix = top;
            font.fds[1].matrix = fd;
            assert_eq!(contours(&font, 2).unwrap(), square(side), "{format} {name}");
        }
        assert_eq!(
            contours(&cid_font(select.clone()), 1).unwrap(),
            square(200),
            "{format}"
        );
    }
}

#[test]
fn malformed_charstrings_are_errors() {
    let overflow = format!("0 hmoveto {} rlineto endchar", "1 ".repeat(49));
    let cases = [
        ("missing endchar", "0 hmoveto 10 hlineto"),
        ("line before moveto", "10 hlineto endchar"),
        ("odd rlineto", "0 hmoveto 1 2 3 rlineto endchar"),
        ("short curve", "0 hmoveto 1 2 3 rrcurveto endchar"),
        ("short flex", "0 hmoveto 1 2 3 flex endchar"),
        ("empty moveto", "rmoveto endchar"),
        ("stack overflow", &overflow),
        ("truncated number", "0 hmoveto #1c #00"),
        ("truncated mask", "1 2 hstemhm hintmask"),
        ("reserved operator", "#02 endchar"),
        ("unknown escape", "#0c #ff endchar"),
        ("no local subrs", "0 callsubr endchar"),
        ("callsubr without index", "callsubr endchar"),
        ("endless recursion", "-107 callgsubr endchar"),
        ("exponential calls", "-106 callgsubr endchar"),
        ("seac to a missing glyph", "0 0 65 66 endchar"),
        ("seac to an unencoded code", "0 0 0 0 endchar"),
        ("seac to itself", "0 0 32 32 endchar"),
    ];
    for (name, charstring) in cases {
        let mut font = TestFont::new(&[charstring]);
        font.global_subrs = vec![cs("-107 callgsubr return")];
        for next in -105..=-98 {
            font.global_subrs
                .push(cs(&format!("{next} callgsubr ").repeat(60)));
        }
        font.global_subrs.push(cs("return"));
        let face = FontDb::new().add_face(font.build()).expect(name);
        assert!(glyph_contours(&face, 1, 100).is_err(), "{name}");
    }
}

#[test]
fn a_malformed_matrix_or_table_rejects_the_face() {
    let zero = ["0", "0", "0", "0", "0", "0"];
    let mut singular = TestFont::new(&["endchar"]);
    singular.matrix = Some(zero);
    let good = TestFont::new(&["endchar"]);
    let cases = [
        ("singular matrix", singular.build()),
        ("empty CFF", good.build_with_cff(&[])),
        ("CFF 2 header", good.build_with_cff(&[2, 0, 5, 0, 0])),
        ("unknown FDSelect", cid_font(vec![9, 0, 0, 0]).build()),
    ];
    for (name, bytes) in cases {
        assert!(FontDb::new().add_face(bytes).is_err(), "{name}");
    }
}

#[test]
fn registered_faces_are_isolated() {
    let mut db = FontDb::new();
    let families = db.families();
    let small = db
        .add_face(TestFont::new(&["0 hmoveto 200 200 -200 hlineto endchar"]).build())
        .unwrap();
    let large = db
        .add_face(TestFont::new(&["0 hmoveto 400 400 -400 hlineto endchar"]).build())
        .unwrap();
    let bundled = db.default_face();
    let widths = [&small, &large, &bundled].map(|face| db.glyph(face, 10, 'A').unwrap().width);
    assert_eq!(widths[..2], [2, 4]);
    assert_eq!(
        [&small, &large, &bundled].map(|face| db.glyph(face, 10, 'A').unwrap().width),
        widths
    );
    assert_ne!(small.id, large.id);
    assert_ne!(large.id, bundled.id);
    assert_eq!(db.families(), families);
    assert_eq!(db.face("Test", 0).family(), "Liberation Sans");
}
