use std::sync::Arc;

use crate::font::testkit::{collection, names, Sfnt, BOLD, MONO, SANS, SERIF};
use crate::font::FontDb;

fn bundled() -> Vec<u8> {
    collection(&[SANS, BOLD, SERIF, MONO].map(Sfnt::read))
}

#[test]
fn the_wanted_name_and_style_pick_the_face() {
    let cases = [
        ("Liberation Sans", 0, "Liberation Sans", "Regular"),
        ("liberation sans", 1, "Liberation Sans", "Bold"),
        ("Liberation Sans Bold", 0, "Liberation Sans", "Bold"),
        ("Liberation Serif", 0, "Liberation Serif", "Regular"),
        ("Liberation Mono", 3, "Liberation Mono", "Regular"),
        ("Menu", 0, "Liberation Sans", "Regular"),
        ("Menu", 1, "Liberation Sans", "Bold"),
        ("Menu", 2, "Liberation Sans", "Regular"),
    ];
    let mut db = FontDb::new();
    for (name, style, family, style_name) in cases {
        let face = db.add_closest_face(bundled(), name, style).unwrap();
        assert_eq!((face.family(), face.style()), (family, style_name), "{name} {style}");
        let mut alone = FontDb::new();
        let same = alone.face(family, face.style_bits());
        assert_eq!(db.glyph(&face, 24, 'g'), alone.glyph(&same, 24, 'g'), "{name} {style}");
    }
}

#[test]
fn siblings_answer_only_to_their_own_name_and_style() {
    let cases = [
        ("Liberation Sans", 0, Some(0)),
        ("Liberation Sans", 1, Some(1)),
        ("Liberation Sans Bold", 0, Some(1)),
        ("LiberationMono", 0, Some(3)),
        ("Liberation Sans", 2, None),
        ("Liberation Sans Bold", 2, None),
        ("Menu", 0, None),
    ];
    let mut db = FontDb::new();
    let first = db.add_face(bundled()).unwrap();
    for (name, style, index) in cases {
        let sibling = db.sibling(&first, name, style);
        assert_eq!(sibling.map(|face| face.index), index, "{name} {style}");
    }
}

#[test]
fn a_face_registers_once() {
    let mut db = FontDb::new();
    let first = db.add_face(bundled()).unwrap();
    let bold = db.add_closest_face(bundled(), "Liberation Sans", 1).unwrap();
    assert_ne!(first.id, bold.id);
    assert!(Arc::ptr_eq(first.file(), bold.file()));
    assert!(Arc::ptr_eq(&first, &db.add_face(bundled()).unwrap()));
    assert!(Arc::ptr_eq(&bold, &db.sibling(&first, "Liberation Sans", 1).unwrap()));
    assert!(!Arc::ptr_eq(&first, &db.add_face(SANS.to_vec()).unwrap()));
}

#[test]
fn damaged_collections_use_what_is_left() {
    let broken = Sfnt::read(SANS).without(b"head");
    let half = collection(&[broken.clone(), Sfnt::read(MONO)]);
    let mut db = FontDb::new();
    assert_eq!(db.add_closest_face(half, "x", 0).unwrap().family(), "Liberation Mono");
    let whole = bundled();
    let cases = [
        ("no faces", collection(&[])),
        ("every face broken", collection(&[broken])),
        ("only the header", whole[..12].to_vec()),
        ("cut offsets", whole[..14].to_vec()),
        ("cut directory", whole[..40].to_vec()),
    ];
    for (name, file) in cases {
        assert!(db.add_face(file.clone()).is_err(), "{name}");
        assert!(db.add_closest_face(file, "x", 0).is_err(), "{name}");
    }
}

#[test]
fn mutated_collections_never_panic() {
    let file = collection(&["One", "Two"].map(|family| {
        Sfnt::glyphs(&[vec![], vec![0; 10], vec![]]).with(b"name", names(&[(1, family)]))
    }));
    assert_eq!(FontDb::default().add_closest_face(file.clone(), "Two", 0).unwrap().family(), "Two");
    for at in 0..file.len() {
        for value in [0, 1, 0x7f, 0xff] {
            let mut mutated = file.clone();
            mutated[at] = value;
            let mut db = FontDb::default();
            if let Ok(face) = db.add_closest_face(mutated, "Two", 0) {
                db.glyph(&face, 12, 'A');
                db.sibling(&face, "One", 0);
            }
        }
        let _ = FontDb::default().add_closest_face(file[..at].to_vec(), "Two", 0);
    }
}

#[test]
fn an_unnamed_font_answers_to_any_name() {
    let unnamed = Sfnt::read(SANS).without(b"name").build();
    let mut db = FontDb::new();
    let face = db.add_face(unnamed).unwrap();
    assert_eq!(face.family(), "");
    assert!(db.sibling(&face, "Menu", 1).is_some());
    let named = Sfnt::read(SANS).with(b"name", names(&[(1, "Other")])).build();
    let face = db.add_face(named).unwrap();
    assert!(db.sibling(&face, "Menu", 0).is_none());
}
