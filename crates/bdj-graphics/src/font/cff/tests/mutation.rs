use super::cff1::{cid_font, HALF_SCALE};
use crate::font::cff::testfont::{cs, TestFont};
use crate::font::FontDb;

#[test]
fn mutated_fonts_never_panic() {
    let mut seac = TestFont::new(&[
        "33 1 2 hstemhm 3 4 hintmask #80 0 hmoveto 50 60 70 80 9 hvcurveto endchar",
        "0 hmoveto -107 callgsubr endchar",
        "100 200 65 200 endchar",
    ]);
    seac.charset = Some(vec![0, 0, 34, 0, 131, 0, 200]);
    seac.global_subrs = vec![cs("20 20 -20 hlineto return")];
    seac.matrix = Some(HALF_SCALE);
    let cid = cid_font(vec![3, 0, 2, 0, 0, 0, 0, 2, 1, 0, 3]);
    let exercise = |bytes: Vec<u8>| {
        // Skips reading the bundled names, which would dominate the run time.
        let mut db = FontDb::default();
        if let Ok(face) = db.add_face(bytes) {
            for ch in 'A'..='C' {
                db.glyph(&face, 12, ch);
            }
        }
    };
    let mut variable = TestFont::new(&[
        "0 0 rmoveto -107 callsubr",
        "1 vsindex 1 2 3 4 hstemhm 5 hintmask #80 0 0 rmoveto -107 callsubr",
        "0 0 rmoveto 50 60 70 80 9 1 1 blend hvcurveto",
    ]);
    variable.fds[0].local_subrs = vec![cs("200 200 -200 1 1 blend hlineto")];
    let variable = variable.build_cff2(&[1, 2]);
    for bytes in [seac.build(), cid.build(), variable] {
        for at in 0..bytes.len() {
            exercise(bytes[..at].to_vec());
            for value in [
                0,
                1,
                14,
                0x7f,
                0x80,
                0xff,
                bytes[at] ^ 1,
                bytes[at].wrapping_add(1),
            ] {
                let mut mutated = bytes.clone();
                mutated[at] = value;
                exercise(mutated);
            }
        }
    }
}
