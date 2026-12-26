//! The simple case mappings, one UTF-16 unit to one; a unit whose mapping is longer stays as it is.

use crate::unicode;

/// `Character.toUpperCase(char)`.
pub fn simple_upper(c: u16) -> u16 {
    unicode::upper(u32::from(c)) as u16
}

/// `Character.toLowerCase(char)`.
pub fn simple_lower(c: u16) -> u16 {
    unicode::lower(u32::from(c)) as u16
}

/// `String.toUpperCase`, one character to many included.
pub fn upper_case(units: &[u16]) -> Vec<u16> {
    convert(units, str::to_uppercase)
}

/// `String.toLowerCase`, final sigma included.
pub fn lower_case(units: &[u16]) -> Vec<u16> {
    convert(units, str::to_lowercase)
}

fn convert(units: &[u16], change: fn(&str) -> String) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut text = String::new();
    for c in char::decode_utf16(units.iter().copied()) {
        match c {
            Ok(c) => text.push(c),
            Err(lone) => {
                out.extend(change(&std::mem::take(&mut text)).encode_utf16());
                out.push(lone.unpaired_surrogate());
            }
        }
    }
    out.extend(change(&text).encode_utf16());
    out
}

/// `String.equalsIgnoreCase`; an unpaired surrogate matches only itself.
pub fn equals_ignore_case_utf16(a: &[u16], b: &[u16]) -> bool {
    if a.len() != b.len() { return false; }
    if a == b { return true; }
    fn decode(units: &[u16]) -> Vec<u32> {
        let mut out = Vec::with_capacity(units.len());
        let mut i = 0usize;
        while i < units.len() {
            let u = u32::from(units[i]);
            if (0xD800..=0xDBFF).contains(&u) && i + 1 < units.len() {
                let v = u32::from(units[i + 1]);
                if (0xDC00..=0xDFFF).contains(&v) {
                    out.push(0x10000 + ((u - 0xD800) << 10) + (v - 0xDC00));
                    i += 2;
                    continue;
                }
            }
            out.push(u);
            i += 1;
        }
        out
    }
    let a = decode(a);
    let b = decode(b);
    if a.len() != b.len() { return false; }
    for (&x, &y) in a.iter().zip(b.iter()) {
        if x == y { continue; }
        if (0xD800..=0xDFFF).contains(&x) || (0xD800..=0xDFFF).contains(&y) {
            return false;
        }
        let ux = unicode::upper(x);
        let uy = unicode::upper(y);
        if ux == uy || unicode::lower(ux) == unicode::lower(uy) {
            continue;
        }
        return false;
    }
    true
}

#[cfg(test)]
mod full_case_tests {
    use super::equals_ignore_case_utf16;

    fn units(value: &str) -> Vec<u16> {
        value.encode_utf16().collect()
    }

    #[test]
    fn jdk_simple_case_specials_and_supplementary_pairs() {
        for (a, b) in [("ß", "ẞ"), ("İ", "i"), ("ς", "Σ"), ("\u{1F80}", "\u{1F88}"), ("\u{10400}", "\u{10428}")] {
            assert!(equals_ignore_case_utf16(&units(a), &units(b)), "{a:?} / {b:?}");
        }
        assert!(!equals_ignore_case_utf16(&units("ß"), &units("SS")));
        assert!(!equals_ignore_case_utf16(&units("ä"), &units("ö")));
    }

    #[test]
    fn unpaired_surrogates_are_not_case_folded_or_rejected() {
        assert!(equals_ignore_case_utf16(&[0xD800], &[0xD800]));
        assert!(!equals_ignore_case_utf16(&[0xD800], &[0xD801]));
        assert!(!equals_ignore_case_utf16(&[0xD800], &units("a")));
    }
}
