use crate::font::testkit::{be, cmap, Sfnt};
use crate::font::FontDb;

fn format0(pairs: &[(u8, u8)]) -> Vec<u8> {
    let mut out = be(&[0, 262, 0]);
    out.extend([0; 256]);
    for (code, glyph) in pairs {
        out[6 + usize::from(*code)] = *glyph;
    }
    out
}

/// `segments` are (start, end, delta, range offset).
fn format4(segments: &[(u16, u16, u16, u16)], glyphs: &[u16], length: u16) -> Vec<u8> {
    let column = |pick: fn(&(u16, u16, u16, u16)) -> u16| -> Vec<u16> {
        segments.iter().map(pick).collect()
    };
    [
        be(&[4, length, 0, 2 * segments.len() as u16, 0, 0, 0]),
        be(&column(|s| s.1)),
        be(&[0]),
        be(&column(|s| s.0)),
        be(&column(|s| s.2)),
        be(&column(|s| s.3)),
        be(glyphs),
    ]
    .concat()
}

fn format6(first: u16, glyphs: &[u16]) -> Vec<u8> {
    [be(&[6, 0, 0, first, glyphs.len() as u16]), be(glyphs)].concat()
}

fn format12(groups: &[(u32, u32, u32)], count: u32) -> Vec<u8> {
    let mut out = be(&[12, 0]);
    for v in [0, 0, count] {
        out.extend(v.to_be_bytes());
    }
    for (first, last, glyph) in groups {
        out.extend([*first, *last, *glyph].iter().flat_map(|v| v.to_be_bytes()));
    }
    out
}

#[test]
fn characters_map_through_every_supported_subtable() {
    const END: (u16, u16, u16, u16) = (0xffff, 0xffff, 1, 0);
    let delta = |start, end, glyph: u16| (start, end, glyph.wrapping_sub(start), 0);
    type Case<'a> = (&'a str, Vec<(u16, u16, Vec<u8>)>, &'a [(char, Option<u32>)]);
    let cases: Vec<Case> = vec![
        (
            "format 0",
            vec![(1, 0, format0(&[(b'A', 1), (b'B', 2), (0xff, 3)]))],
            &[('A', Some(1)), ('B', Some(2)), ('C', None), ('\u{2c7}', Some(3)), ('ÿ', None)],
        ),
        (
            "format 0 on the Unicode platform",
            vec![(0, 3, format0(&[(b'A', 1), (0xe9, 2)]))],
            &[('A', Some(1)), ('é', Some(2)), ('Ā', None)],
        ),
        (
            "format 4 deltas",
            vec![(3, 1, format4(&[delta(65, 66, 1), delta(0x3042, 0x3042, 3), END], &[], 40))],
            &[('A', Some(1)), ('B', Some(2)), ('C', None), ('あ', Some(3)), ('@', None)],
        ),
        (
            "format 4 glyph array, delta and a wrong length",
            vec![(3, 1, format4(&[(65, 67, 1, 4), END], &[1, 0, 2], 0))],
            &[('A', Some(2)), ('B', None), ('C', Some(3))],
        ),
        (
            "format 4 out of order",
            vec![(3, 1, format4(&[delta(97, 97, 2), delta(65, 65, 1), END], &[], 40))],
            &[('A', Some(1)), ('a', Some(2))],
        ),
        (
            "format 6",
            vec![(3, 1, format6(65, &[2, 0, 1]))],
            &[('A', Some(2)), ('B', None), ('C', Some(1)), ('D', None), ('@', None)],
        ),
        (
            "format 12",
            vec![(3, 10, format12(&[(65, 66, 1), (0x1f600, 0x1f600, 3)], 2))],
            &[('B', Some(2)), ('😀', Some(3)), ('C', None)],
        ),
        (
            "format 12 with fewer groups than it says",
            vec![(0, 4, format12(&[(65, 66, 1)], u32::MAX))],
            &[('A', Some(1)), ('B', Some(2)), ('C', None)],
        ),
        (
            "symbol",
            vec![(3, 0, format4(&[delta(0xf041, 0xf042, 1), END], &[], 32))],
            &[('A', Some(1)), ('\u{f042}', Some(2)), ('C', None), ('Ł', None)],
        ),
        (
            "symbol without the offset",
            vec![(3, 0, format4(&[delta(65, 65, 1), END], &[], 32))],
            &[('A', Some(1)), ('\u{f041}', Some(1))],
        ),
        (
            "Unicode wins over Mac and symbol",
            vec![
                (1, 0, format0(&[(b'A', 3)])),
                (3, 0, format6(65, &[2])),
                (3, 1, format6(65, &[1])),
            ],
            &[('A', Some(1))],
        ),
        (
            "an unreadable subtable gives way to the next",
            vec![(1, 0, format0(&[(b'A', 3)])), (3, 1, be(&[4, 32])), (3, 10, be(&[99]))],
            &[('A', Some(3))],
        ),
        ("only unknown formats", vec![(3, 1, be(&[99, 0]))], &[('A', None)]),
        ("no subtables", vec![], &[('A', None)]),
    ];
    for (name, subtables, expected) in cases {
        let font = Sfnt::glyphs(&vec![Vec::new(); 4]).with(b"cmap", cmap(&subtables));
        let face = FontDb::new().add_face(font.build()).expect(name);
        for (ch, glyph) in expected {
            assert_eq!(face.glyph_for(*ch), *glyph, "{name}: {ch:?}");
        }
    }
}
