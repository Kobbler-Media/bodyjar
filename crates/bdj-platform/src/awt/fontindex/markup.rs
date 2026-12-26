//! The little XML a font directory needs: tags, attributes and text, with
//! declarations, comments and DOCTYPE left out.

use std::borrow::Cow;

#[derive(Debug, PartialEq)]
pub enum Token<'x> {
    Open { name: &'x str, attributes: &'x str },
    Close { name: &'x str },
    Text(Cow<'x, str>),
}

/// Reads markup front to back; an unterminated construct ends it.
pub struct Tokens<'x>(pub &'x str);

impl<'x> Iterator for Tokens<'x> {
    type Item = Token<'x>;

    fn next(&mut self) -> Option<Token<'x>> {
        loop {
            let Some(markup) = self.0.strip_prefix('<') else {
                if self.0.is_empty() {
                    return None;
                }
                let end = self.0.find('<').unwrap_or(self.0.len());
                return Some(Token::Text(unescape(self.take(end, 0))));
            };
            if markup.starts_with("!--") {
                self.until("-->")?;
            } else if markup.starts_with("![CDATA[") {
                let section = self.until("]]>")?;
                return Some(Token::Text(Cow::Borrowed(&section["<![CDATA[".len()..])));
            } else if markup.starts_with('?') {
                self.until("?>")?;
            } else if markup.starts_with('!') {
                self.take(declaration_end(self.0)?, 1);
            } else {
                let tag = self.take(tag_end(self.0)?, 1)[1..].trim();
                return Some(match tag.strip_prefix('/') {
                    Some(name) => Token::Close { name: name.trim() },
                    None => {
                        let tag = tag.strip_suffix('/').unwrap_or(tag);
                        let (name, attributes) =
                            tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
                        Token::Open { name, attributes }
                    }
                });
            }
        }
    }
}

impl<'x> Tokens<'x> {
    /// Takes `len` bytes and drops the `skip` after them.
    fn take(&mut self, len: usize, skip: usize) -> &'x str {
        let taken = &self.0[..len];
        self.0 = &self.0[len + skip..];
        taken
    }

    fn until(&mut self, end: &str) -> Option<&'x str> {
        let len = self.0.find(end)?;
        Some(self.take(len, end.len()))
    }
}

/// The `>` that ends a tag, past any in quotes.
fn tag_end(tag: &str) -> Option<usize> {
    let mut quote = None;
    tag.bytes().position(|b| {
        match (quote, b) {
            (Some(open), _) if open == b => quote = None,
            (None, b'"' | b'\'') => quote = Some(b),
            (None, b'>') => return true,
            _ => {}
        }
        false
    })
}

/// The `>` that ends a DOCTYPE, past its internal subset.
fn declaration_end(text: &str) -> Option<usize> {
    let end = tag_end(text)?;
    match text[..end].find('[') {
        Some(subset) => {
            let close = subset + text[subset..].find(']')?;
            Some(close + text[close..].find('>')?)
        }
        None => Some(end),
    }
}

/// The value of an attribute, whatever the case of its name.
pub fn attribute<'x>(attributes: &'x str, wanted: &str) -> Option<&'x str> {
    let mut rest = attributes;
    loop {
        let (name, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        if name.trim().eq_ignore_ascii_case(wanted) {
            return Some(value);
        }
        rest = next;
    }
}

fn unescape(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut parts = text.split('&');
    out.extend(parts.next());
    for part in parts {
        match part.split_once(';').and_then(|(name, rest)| Some((entity(name)?, rest))) {
            Some((ch, rest)) => {
                out.push(ch);
                out.push_str(rest);
            }
            None => {
                out.push('&');
                out.push_str(part);
            }
        }
    }
    Cow::Owned(out)
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let code = name.strip_prefix('#')?;
            let code = match code.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => code.parse(),
            };
            char::from_u32(code.ok()?)
        }
    }
}

/// The text of an XML file: UTF-16, Latin-1 or UTF-8 by its byte-order mark or
/// declaration.
pub fn decode(bytes: &[u8]) -> String {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().map(|pair| unit(*pair)).collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0, b'<', ..] => utf16(bytes, u16::from_be_bytes),
        [b'<', 0, ..] => utf16(bytes, u16::from_le_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ if is_latin1(bytes) => bytes.iter().copied().map(char::from).collect(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

fn is_latin1(bytes: &[u8]) -> bool {
    let line = bytes.split(|b| *b == b'>').next().unwrap_or_default();
    let declaration = String::from_utf8_lossy(line);
    let Some(attributes) = declaration.trim_start().strip_prefix("<?xml") else {
        return false;
    };
    let encoding = attribute(attributes, "encoding").unwrap_or_default().to_ascii_lowercase();
    ["iso-8859-1", "latin1", "windows-1252"].contains(&encoding.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declarations_are_skipped_and_text_is_unescaped() {
        let xml = "<?xml version='1.0'?><!DOCTYPE a [<!ELEMENT a (b>c)> <!-- it's -->]>\
                   <a  x='>' Y = \"2\"><!-- <b> --> A &amp; B &#x41;&#66; &no; & <![CDATA[<c>]]></ a ><b/>";
        let open = |name, attributes| Token::Open { name, attributes };
        let text = |t: &'static str| Token::Text(t.into());
        let tokens: Vec<_> = Tokens(xml).collect();
        assert_eq!(
            tokens,
            [
                open("a", " x='>' Y = \"2\""),
                text(" A & B AB &no; & "),
                text("<c>"),
                Token::Close { name: "a" },
                open("b", ""),
            ]
        );
        assert_eq!(attribute(" x='>' Y = \"2\"", "y"), Some("2"));
        for (attributes, name) in [("x='1'", "y"), ("x=1", "x"), ("x", "x"), ("x='1", "x"), ("", "x")] {
            assert_eq!(attribute(attributes, name), None, "{attributes}");
        }
    }

    #[test]
    fn cut_markup_ends_quietly() {
        let xml = "<?xml?><!DOCTYPE a [<!ENTITY b 'c'>]><!--é--><a b='é'>&#x20;é<![CDATA[é]]></a>";
        for end in (0..xml.len()).filter(|end| xml.is_char_boundary(*end)) {
            assert!(Tokens(&xml[..end]).count() <= 4, "{end}");
        }
    }

    #[test]
    fn the_byte_order_mark_or_declaration_names_the_encoding() {
        let utf16 = |text: &str, unit: fn(u16) -> [u8; 2]| -> Vec<u8> {
            text.encode_utf16().flat_map(unit).collect()
        };
        let latin1 = b"<?xml version=\"1.0\" encoding='ISO-8859-1'?>\xe9".to_vec();
        for (name, bytes, end) in [
            ("UTF-8", "<a>é".into(), "<a>é"),
            ("UTF-8 with a mark", "\u{feff}<a>é".into(), "<a>é"),
            ("UTF-16BE with a mark", utf16("\u{feff}<a>é", u16::to_be_bytes), "<a>é"),
            ("UTF-16LE with a mark", utf16("\u{feff}<a>é", u16::to_le_bytes), "<a>é"),
            ("UTF-16BE", utf16("<a>é", u16::to_be_bytes), "<a>é"),
            ("UTF-16LE", utf16("<a>é", u16::to_le_bytes), "<a>é"),
            ("Latin-1", latin1, "?>é"),
        ] {
            assert!(decode(&bytes).ends_with(end), "{name}: {}", decode(&bytes));
        }
        assert_eq!(decode(b""), "");
    }
}
