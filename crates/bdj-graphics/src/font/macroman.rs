//! The Mac OS Roman characters above ASCII.

const HIGH: &str = "ÄÅÇÉÑÖÜáàâäãåçéèêëíìîïñóòôöõúùûü†°¢£§•¶ß®©™´¨≠ÆØ∞±≤≥¥µ∂∑∏π∫ªºΩæø\
                    ¿¡¬√ƒ≈∆«»…\u{a0}ÀÃÕŒœ–—“”‘’÷◊ÿŸ⁄€‹›ﬁﬂ‡·‚„‰ÂÊÁËÈÍÎÏÌÓÔ\u{f8ff}ÒÚÛÙıˆ˜¯˘˙˚¸˝˛ˇ";

pub fn encode(ch: char) -> Option<u8> {
    if ch.is_ascii() {
        return Some(ch as u8);
    }
    HIGH.chars().position(|c| c == ch).map(|i| 0x80 + i as u8)
}

pub fn decode(byte: u8) -> char {
    match byte.checked_sub(0x80) {
        Some(i) => HIGH.chars().nth(i.into()).unwrap_or(char::REPLACEMENT_CHARACTER),
        None => byte.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_round_trips() {
        assert_eq!(HIGH.chars().count(), 128);
        for byte in 0..=255 {
            assert_eq!(encode(decode(byte)), Some(byte));
        }
        for (byte, ch) in [(0x80, 'Ä'), (0x8e, 'é'), (0xa9, '©'), (0xca, '\u{a0}'), (0xff, 'ˇ')] {
            assert_eq!(decode(byte), ch, "{byte:#x}");
        }
        assert_eq!(encode('あ'), None);
    }
}
