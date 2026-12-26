//! The charsets `String` and the `java.io` readers and writers convert with.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    Ascii,
    Latin1,
    /// The default.
    Utf8,
    /// UTF-16 with an optional byte-order mark, written big-endian with one.
    Utf16,
    Utf16Be,
    Utf16Le,
}

const REPLACEMENT: u16 = 0xfffd;

impl Charset {
    /// The charset for a name or common alias, in any case.
    pub fn named(name: &str) -> Option<Charset> {
        Some(match name.to_ascii_uppercase().as_str() {
            "US-ASCII" | "ASCII" | "ISO646-US" | "ISO_646.IRV:1991" | "646" => Charset::Ascii,
            "ISO-8859-1" | "ISO8859_1" | "ISO8859-1" | "ISO_8859-1" | "ISO_8859_1" | "LATIN1" | "L1"
            | "8859_1" | "CP819" => Charset::Latin1,
            "UTF-8" | "UTF8" => Charset::Utf8,
            "UTF-16" | "UTF16" | "UTF_16" | "UNICODE" => Charset::Utf16,
            "UTF-16BE" | "UTF_16BE" | "UNICODEBIGUNMARKED" | "ISO-10646-UCS-2" => Charset::Utf16Be,
            "UTF-16LE" | "UTF_16LE" | "UNICODELITTLEUNMARKED" => Charset::Utf16Le,
            _ => return None,
        })
    }

    /// The historical name `InputStreamReader.getEncoding` reports.
    pub fn historical_name(self) -> &'static str {
        match self {
            Charset::Ascii => "ASCII",
            Charset::Latin1 => "ISO8859_1",
            Charset::Utf8 => "UTF8",
            Charset::Utf16 => "UTF-16",
            Charset::Utf16Be => "UnicodeBigUnmarked",
            Charset::Utf16Le => "UnicodeLittleUnmarked",
        }
    }

    /// Bytes to UTF-16 units; malformed input becomes U+FFFD.
    pub fn decode(self, bytes: &[u8]) -> Vec<u16> {
        match self {
            Charset::Ascii => bytes
                .iter()
                .map(|&b| if b < 0x80 { u16::from(b) } else { REPLACEMENT })
                .collect(),
            Charset::Latin1 => bytes.iter().map(|&b| u16::from(b)).collect(),
            Charset::Utf8 => String::from_utf8_lossy(bytes).encode_utf16().collect(),
            Charset::Utf16 => match bytes {
                [0xfe, 0xff, rest @ ..] => decode16(rest, u16::from_be_bytes),
                [0xff, 0xfe, rest @ ..] => decode16(rest, u16::from_le_bytes),
                _ => decode16(bytes, u16::from_be_bytes),
            },
            Charset::Utf16Be => decode16(bytes, u16::from_be_bytes),
            Charset::Utf16Le => decode16(bytes, u16::from_le_bytes),
        }
    }

    /// UTF-16 units to bytes; what the charset cannot carry becomes `?`.
    pub fn encode(self, units: &[u16]) -> Vec<u8> {
        match self {
            Charset::Ascii => encode8(units, 0x80),
            Charset::Latin1 => encode8(units, 0x100),
            Charset::Utf8 => char::decode_utf16(units.iter().copied())
                .map(|r| r.unwrap_or('?'))
                .collect::<String>()
                .into_bytes(),
            Charset::Utf16 if units.is_empty() => Vec::new(),
            Charset::Utf16 => std::iter::once(0xfeff)
                .chain(units.iter().copied())
                .flat_map(u16::to_be_bytes)
                .collect(),
            Charset::Utf16Be => units.iter().flat_map(|u| u.to_be_bytes()).collect(),
            Charset::Utf16Le => units.iter().flat_map(|u| u.to_le_bytes()).collect(),
        }
    }
}

fn encode8(units: &[u16], limit: u32) -> Vec<u8> {
    char::decode_utf16(units.iter().copied())
        .map(|r| match r {
            Ok(c) if u32::from(c) < limit => u32::from(c) as u8,
            _ => b'?',
        })
        .collect()
}

fn decode16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Vec<u16> {
    let mut units: Vec<u16> = bytes.as_chunks().0.iter().map(|p| unit(*p)).collect();
    if bytes.len() % 2 == 1 {
        units.push(REPLACEMENT);
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_charset_round_trips_what_it_can_carry() {
        for (name, text) in [
            ("us-ascii", "plain"),
            ("ISO-8859-1", "caf\u{e9}"),
            ("utf-8", "\u{20ac}\u{1f600}"),
            ("UTF-16", "\u{20ac}\u{1f600}"),
            ("UTF-16BE", "\u{20ac}"),
            ("UTF-16LE", "\u{20ac}"),
        ] {
            let cs = Charset::named(name).expect(name);
            let units: Vec<u16> = text.encode_utf16().collect();
            assert_eq!(cs.decode(&cs.encode(&units)), units, "{name}");
        }
        assert_eq!(Charset::named("EBCDIC"), None);
    }

    #[test]
    fn unmappable_text_and_bytes_are_replaced() {
        let units: Vec<u16> = "a\u{e9}\u{1f600}".encode_utf16().collect();
        assert_eq!(Charset::Ascii.encode(&units), b"a??");
        assert_eq!(Charset::Latin1.encode(&units), b"a\xe9?");
        assert_eq!(Charset::Ascii.decode(&[b'a', 0xe9]), [97, 0xfffd]);
        assert_eq!(Charset::Utf8.encode(&[0xd800]), b"?");
        assert_eq!(Charset::Utf16.decode(&[0xff, 0xfe, 0x61, 0]), [0x61]);
    }
}
