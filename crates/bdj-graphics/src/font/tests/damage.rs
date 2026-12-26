use std::hint::black_box;

use crate::font::testkit::{directory, Sfnt, BOLD, MONO, SANS, SERIF};
use crate::font::{FontDb, GlyphRaster};

fn raster(font: &Sfnt, ch: char) -> Option<GlyphRaster> {
    let mut db = FontDb::new();
    let face = db.add_face(font.build()).ok()?;
    db.glyph(&face, 24, ch)
}

#[test]
fn a_font_draws_without_the_tables_drawing_does_not_need() {
    let sans = Sfnt::read(SANS);
    let whole = raster(&sans, 'ä').unwrap();
    for tag in [b"post", b"OS/2", b"name", b"kern", b"GPOS", b"GSUB", b"GDEF", b"cvt ", b"fpgm"] {
        let name = String::from_utf8_lossy(tag);
        let font = sans.clone().with(tag, Vec::new());
        assert_eq!(raster(&font.clone().without(tag), 'ä').as_ref(), Some(&whole), "no {name}");
        for len in [0, 1, 7] {
            let cut = font.clone().with(tag, vec![0xff; len]);
            assert_eq!(raster(&cut, 'ä').as_ref(), Some(&whole), "{len} bytes of {name}");
        }
    }
}

#[test]
fn a_cut_table_costs_only_the_glyphs_past_the_cut() {
    let sans = Sfnt::read(SANS);
    let len = |tag| sans.clone().table_mut(tag).len();
    let whole = raster(&sans, 'A').unwrap();
    for tag in [b"glyf", b"loca", b"hmtx"] {
        let cut = sans.clone().cut(tag, len(tag) / 2);
        assert_eq!(raster(&cut, 'A').as_ref(), Some(&whole), "{}", String::from_utf8_lossy(tag));
    }
}

#[test]
fn variation_tables_leave_the_default_instance_alone() {
    let sans = Sfnt::read(SANS);
    let mut variable = sans.clone();
    for tag in [b"fvar", b"gvar", b"avar", b"HVAR", b"MVAR", b"STAT"] {
        variable = variable.with(tag, vec![0, 1, 0, 0, 0xff, 0xff, 0xff, 0xff]);
    }
    for ch in ['A', 'g', 'ä'] {
        assert_eq!(raster(&variable, ch), raster(&sans, ch), "{ch}");
    }
}

fn exercise(file: Vec<u8>) {
    // Skips reading the bundled names, which would dominate the run time.
    let mut db = FontDb::default();
    if let Ok(face) = db.add_face(file) {
        for ch in ['A', 'ä', '\u{f041}'] {
            black_box(db.glyph(&face, 12, ch));
        }
        black_box((db.line_px(&face, 12), db.string_advance(&face, 12, "Aä")));
    }
}

#[test]
fn damaged_files_never_panic() {
    for file in [SANS, BOLD, SERIF, MONO] {
        let tables = directory(file);
        let starts = tables.iter().map(|(_, range)| range.start);
        let cuts = (0..320).chain(starts.flat_map(|at| [at, at + 1, at + 9]));
        cuts.filter(|at| *at < file.len()).for_each(|at| exercise(file[..at].to_vec()));

        let read = tables.iter().filter(|(tag, _)| tag != b"glyf");
        let headers = read.flat_map(|(_, range)| range.clone().take(40).step_by(3));
        // An LCG, so a failure repeats.
        let mut seed = 0x2545_f491u32;
        for at in (0..12 + tables.len() * 16).chain(headers) {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut flipped = file.to_vec();
            flipped[at] ^= 1 << (seed >> 29);
            exercise(flipped);
        }
    }
}

#[test]
fn damaged_glyphs_never_panic() {
    let sans = Sfnt::read(SANS);
    let glyf = directory(SANS).into_iter().find(|(tag, _)| tag == b"glyf").unwrap().1;
    let mut db = FontDb::new();
    let face = db.add_face(sans.build()).unwrap();
    for ch in ['A', 'ä'] {
        let entry = face.glyf_glyph(face.glyph_for(ch).unwrap()).unwrap();
        let at = SANS[glyf.clone()].windows(entry.len()).position(|w| w == entry).unwrap();
        for i in 0..entry.len().min(80) {
            for value in [0, 0x7f, 0x80, 0xff, entry[i] ^ 0x20] {
                let mut damaged = SANS.to_vec();
                damaged[glyf.start + at + i] = value;
                exercise(damaged);
            }
        }
    }
}
