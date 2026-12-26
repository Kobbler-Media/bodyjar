//! `HFontCapabilities`: which Unicode blocks a font covers.

use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{font, list};
use crate::gui::focus::opt_ref;
use crate::natutil::{int_arg, ref_arg};
use crate::session::Session;
use crate::table::{int, nop, prot, stat, ClassDef};

pub static CLASSES: [ClassDef; 1] =
    [ClassDef::class("org/havi/ui/HFontCapabilities", "java/lang/Object")
        .fields(&[
            int("BASIC_LATIN", 1),
            int("LATIN_1_SUPPLEMENT", 2),
            int("LATIN_EXTENDED_A", 3),
            int("LATIN_EXTENDED_B", 4),
            int("IPA_EXTENSIONS", 5),
            int("SPACING_MODIFIER_LETTERS", 6),
            int("COMBINING_DIACRITICAL_MARKS", 7),
            int("BASIC_GREEK", 8),
            int("GREEK_SYMBOLS_AND_COPTIC", 9),
            int("CYRILLIC", 10),
            int("ARMENIAN", 11),
            int("BASIC_HEBREW", 12),
            int("HEBREW_EXTENDED", 13),
            int("BASIC_ARABIC", 14),
            int("ARABIC_EXTENDED", 15),
            int("DEVANAGARI", 16),
            int("BENGALI", 17),
            int("GURMUKHI", 18),
            int("GUJARATI", 19),
            int("ORIYA", 20),
            int("TAMIL", 21),
            int("TELUGU", 22),
            int("KANNADA", 23),
            int("MALAYALAM", 24),
            int("THAI", 25),
            int("LAO", 26),
            int("BASIC_GEORGIAN", 27),
            int("GEORGIAN_EXTENDED", 28),
            int("HANGUL_JAMO", 29),
            int("LATIN_EXTENDED_ADDITIONAL", 30),
            int("GREEK_EXTENDED", 31),
            int("GENERAL_PUNCTUATION", 32),
            int("SUPERSCRIPTS_AND_SUBSCRIPTS", 33),
            int("CURRENCY_SYMBOLS", 34),
            int("COMBINING_DIACTRICAL_MARKS_FOR_SYMBOLS", 35),
            int("LETTERLIKE_SYMBOLS", 36),
            int("NUMBER_FORMS", 37),
            int("ARROWS", 38),
            int("MATHEMATICAL_OPERATORS", 39),
            int("MISCELLANEOUS_TECHNICAL", 40),
            int("CONTROL_PICTURES", 41),
            int("OPTICAL_CHARACTER_RECOGNITION", 42),
            int("ENCLOSED_ALPHANUMERICS", 43),
            int("BOX_DRAWING", 44),
            int("BLOCK_ELEMENTS", 45),
            int("GEOMETRICAL_SHAPES", 46),
            int("MISCELLANEOUS_SYMBOLS", 47),
            int("DINGBATS", 48),
            int("CJK_SYMBOLS_AND_PUNCTUATION", 49),
            int("HIRAGANA", 50),
            int("KATAKANA", 51),
            int("BOPOMOFO", 52),
            int("HANGUL_COMPATIBILITY_JAMO", 53),
            int("CJK_MISCELLANEOUS", 54),
            int("ENCLOSED_CJK_LETTERS_AND_MONTHS", 55),
            int("CJK_COMPATIBILITY", 56),
            int("HANGUL", 57),
            int("HANGUL_SUPPLEMENTARY_A", 58),
            int("HANGUL_SUPPLEMENTARY_B", 59),
            int("CJK_UNIFIED_IDEOGRAPHS", 60),
            int("PRIVATE_USE_AREA", 61),
            int("CJK_COMPATIBILITY_IDEOGRAPHS", 62),
            int("ALPHABETIC_PRESENTATION_FORMS_A", 63),
            int("ARABIC_PRESENTATION_FORMS_A", 64),
            int("COMBINING_HALF_MARKS", 65),
            int("CJK_COMPATIBILITY_FORMS", 66),
            int("SMALL_FORM_VARIANTS", 67),
            int("ARABIC_PRESENTATION_FORMS_B", 68),
            int("HALFWIDTH_AND_FULLWIDTH_FORMS", 69),
            int("SPECIALS", 70),
        ])
        .methods(&[
            prot("<init>", "()V", nop),
            stat("getSupportedCharacterRanges", "(Ljava/awt/Font;)[I", |a, c, s| {
                let mut covered = Vec::new();
                for (i, probe) in PROBES.iter().enumerate() {
                    if has_glyph(a, c, s, *probe)? {
                        covered.push(i as i32 + 1);
                    }
                }
                if covered.is_empty() {
                    return Ok(opt_ref(None));
                }
                Ok(Some(Value::Ref(list::new_int_array(c.machine(), &covered)?)))
            }),
            stat("isCharAvailable", "(Ljava/awt/Font;C)Z", |a, c, s| {
                let has = has_glyph(a, c, s, int_arg(a, 1) as u32)?;
                Ok(Some(Value::Int(has as i32)))
            }),
        ])];

/// A common character of each block, in the order of the constants.
const PROBES: [u32; 70] = [
    0x0041, 0x00E9, 0x0101, 0x0192, 0x0259, 0x02C6, 0x0301, 0x03B1, 0x03D1, 0x0416,
    0x0531, 0x05D0, 0x0591, 0x0627, 0x0679, 0x0905, 0x0985, 0x0A05, 0x0A85, 0x0B05,
    0x0B85, 0x0C05, 0x0C85, 0x0D05, 0x0E01, 0x0E81, 0x10D0, 0x10A0, 0x1100, 0x1E80,
    0x1F00, 0x2019, 0x2070, 0x20AC, 0x20D0, 0x2122, 0x2153, 0x2190, 0x2212, 0x2302,
    0x2400, 0x2440, 0x2460, 0x2500, 0x2588, 0x25A0, 0x2605, 0x2701, 0x3001, 0x3042,
    0x30A2, 0x3105, 0x3131, 0x3190, 0x3200, 0x3300, 0xAC00, 0xB000, 0xC000, 0x4E00,
    0xE000, 0xF900, 0xFB01, 0xFB50, 0xFE20, 0xFE30, 0xFE50, 0xFE70, 0xFF01, 0xFFFD,
];

fn has_glyph(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    ch: u32,
) -> Result<bool, JavaFault> {
    if ref_arg(a, 0).is_null() {
        return Ok(false);
    }
    let (face, _) = font::resolve(c.machine(), s, ref_arg(a, 0))?;
    Ok(char::from_u32(ch).and_then(|ch| face.glyph_for(ch)).is_some_and(|g| g != 0))
}
