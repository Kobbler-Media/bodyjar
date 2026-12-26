use crate::font::testkit::{be, names, Sfnt};
use crate::font::FontDb;

fn face_of(font: Sfnt) -> (String, String, i32) {
    let face = FontDb::new().add_face(font.build()).unwrap();
    (face.family().into(), face.style().into(), face.style_bits())
}

#[test]
fn the_style_comes_from_the_flags_then_the_words() {
    let os2 = |selection: u16| be(&[&[0; 31][..], &[selection, 0, 0]].concat());
    let cases = [
        ("Regular", None, 0, 0),
        ("Bold", None, 0, 1),
        ("Bold Oblique", None, 0, 3),
        ("Fett", Some(0x20), 0, 1),
        ("Kursiv", Some(0x01), 0, 2),
        ("Schräg", Some(0x200), 0, 2),
        ("Fett Kursiv", None, 3, 3),
        ("Bold", Some(0x40), 0, 1),
    ];
    for (style, selection, mac, bits) in cases {
        let mut font = Sfnt::glyphs(&[]).with(b"name", names(&[(1, "Test"), (2, style)]));
        font.table_mut(b"head")[45] = mac;
        if let Some(selection) = selection {
            font = font.with(b"OS/2", os2(selection));
        }
        assert_eq!(face_of(font), ("Test".into(), style.into(), bits), "{style}");
    }
}

/// Records of (platform, encoding, language, id, bytes).
fn raw_names(records: &[(u16, u16, u16, u16, &[u8])]) -> Vec<u8> {
    let mut out = be(&[0, records.len() as u16, 6 + 12 * records.len() as u16]);
    let mut at = 0;
    for (platform, encoding, language, id, text) in records {
        out.extend(be(&[*platform, *encoding, *language, *id, text.len() as u16, at]));
        at += text.len() as u16;
    }
    out.extend(records.iter().flat_map(|r| r.4));
    out
}

#[test]
fn english_names_come_first_and_unreadable_ones_are_skipped() {
    let utf16 = |text: &str| be(&text.encode_utf16().collect::<Vec<_>>());
    let (japanese, english) = (utf16("明朝"), utf16(" Mincho\0"));
    let cases: [(&str, Vec<u8>, &str); 7] = [
        (
            "English after Japanese",
            raw_names(&[(3, 1, 0x411, 1, &japanese), (3, 1, 0x409, 1, &english)]),
            "Mincho",
        ),
        ("only Japanese", raw_names(&[(3, 1, 0x411, 1, &japanese)]), "明朝"),
        ("Mac Roman", raw_names(&[(1, 0, 0, 1, b"Caf\x8e")]), "Café"),
        ("symbol font", raw_names(&[(3, 0, 0x409, 1, &english)]), "Mincho"),
        (
            "typographic family",
            names(&[(1, "Test Black"), (16, "Test"), (2, "Regular"), (17, "Black")]),
            "Test",
        ),
        ("Shift JIS", raw_names(&[(3, 2, 0x411, 1, b"\x96\xbe"), (1, 0, 0, 1, b"M")]), "M"),
        ("cut strings", names(&[(16, "Y"), (1, "Test")])[..32].to_vec(), "Y"),
    ];
    for (name, table, family) in cases {
        assert_eq!(face_of(Sfnt::glyphs(&[]).with(b"name", table)).0, family, "{name}");
    }
}
