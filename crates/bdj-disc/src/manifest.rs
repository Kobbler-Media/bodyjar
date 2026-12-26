//! Parses `META-INF/MANIFEST.MF` and `.SF` files, after the "Manifest Specification" and "Signed JAR
//! File" parts of the JAR File Specification.

use std::ops::Range;

use crate::{Error, Result};

#[derive(Debug, Clone)]
pub struct ManifestSection {
    /// The value of the `Name:` line; `None` for the main attributes.
    pub name: Option<String>,
    /// The bytes that `.SF` digests cover: the section with the blank line that ends it.
    pub digest_range: Range<usize>,
    /// The attributes, with continuation lines joined. The last value wins for a repeated name.
    /// `Name:` is not included.
    pub attrs: Vec<(String, String)>,
}

impl ManifestSection {
    /// The value of attribute `key`; the case of names does not matter.
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v.as_str())
    }
}

/// A parsed `META-INF/MANIFEST.MF` or `.SF` file.
#[derive(Debug, Clone)]
pub struct ParsedManifest {
    /// The sections in file order; the first holds the main attributes.
    pub sections: Vec<ManifestSection>,
}

impl ParsedManifest {
    /// Parses a whole file. Fails on a section without a `Name:` line or a line without `: `. A last
    /// section whose last line has no end is left out, as nothing can be signed in it.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let mut sections = Vec::new();
        let mut at = 0;
        while let Some((lines, end)) = section_lines(bytes, at) {
            sections.push(read_section(bytes, &lines, at..end, sections.is_empty())?);
            at = end;
            while let Some(blank) = line_at(bytes, at).filter(|l| l.text.is_empty()) {
                at = blank.end;
            }
        }
        if sections.is_empty() {
            return Err(Error::format("manifest has no main-attributes section"));
        }
        Ok(Self { sections })
    }

    pub fn main(&self) -> &ManifestSection {
        &self.sections[0]
    }

    pub fn section(&self, name: &str) -> Option<&ManifestSection> {
        self.sections.iter().find(|s| s.name.as_deref() == Some(name))
    }
}

struct Line {
    text: Range<usize>,
    /// Behind the line's CR LF, LF or CR.
    end: usize,
}

fn line_at(bytes: &[u8], start: usize) -> Option<Line> {
    let rest = bytes.get(start..).filter(|rest| !rest.is_empty())?;
    let length = rest.iter().position(|b| matches!(b, b'\r' | b'\n')).unwrap_or(rest.len());
    let terminator = match &rest[length..] {
        [b'\r', b'\n', ..] => 2,
        [] => 0,
        _ => 1,
    };
    Some(Line { text: start..start + length, end: start + length + terminator })
}

/// The lines of the section at `start` and the index behind its blank line, which the end of the file
/// can stand for.
fn section_lines(bytes: &[u8], start: usize) -> Option<(Vec<Range<usize>>, usize)> {
    let mut lines = Vec::new();
    let mut at = start;
    while let Some(line) = line_at(bytes, at) {
        if line.end == line.text.end {
            return None;
        }
        at = line.end;
        if line.text.is_empty() {
            return Some((lines, at));
        }
        lines.push(line.text);
    }
    (!lines.is_empty()).then_some((lines, at))
}

fn read_section(bytes: &[u8], lines: &[Range<usize>], range: Range<usize>, main: bool) -> Result<ManifestSection> {
    let error = |what: &str| Error::format(format!("manifest section at byte {}: {what}", range.start));
    // Joined as bytes: a wrap may split a character.
    let mut headers: Vec<Vec<u8>> = Vec::new();
    for line in lines {
        match (&bytes[line.clone()], headers.last_mut()) {
            ([b' ', more @ ..], Some(header)) => header.extend_from_slice(more),
            ([b' ', ..], None) => return Err(error("starts with a continuation line")),
            (header, _) => headers.push(header.to_vec()),
        }
    }
    let mut section = ManifestSection { name: None, digest_range: range.clone(), attrs: Vec::new() };
    for (i, header) in headers.iter().enumerate() {
        let colon = header.iter().position(|b| *b == b':').filter(|colon| *colon > 0);
        let (key, value) = colon
            .and_then(|colon| Some((&header[..colon], header[colon + 1..].strip_prefix(b" ")?)))
            .ok_or_else(|| error("line without ': '"))?;
        let (key, value) = (String::from_utf8_lossy(key), String::from_utf8_lossy(value).into_owned());
        if i == 0 && !main {
            if !key.eq_ignore_ascii_case("Name") {
                return Err(error("no Name: line"));
            }
            section.name = Some(value);
        } else if let Some(known) = section.attrs.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(&key)) {
            known.1 = value;
        } else {
            section.attrs.push((key.into_owned(), value));
        }
    }
    Ok(section)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_sections_digest_ranges_and_continuations() {
        let manifest = b"Manifest-Version: 1.0\r\n\r\nName: a.class\r\nSHA-256-Digest: AAAA\r\n\x20BBBB\r\n\r\n";
        let parsed = ParsedManifest::parse(manifest).unwrap();
        assert_eq!(parsed.sections.len(), 2);
        assert!(parsed.main().name.is_none());
        assert_eq!(
            &manifest[parsed.main().digest_range.clone()],
            b"Manifest-Version: 1.0\r\n\r\n"
        );
        let entry = parsed.section("a.class").unwrap();
        assert_eq!(
            &manifest[entry.digest_range.clone()],
            b"Name: a.class\r\nSHA-256-Digest: AAAA\r\n BBBB\r\n\r\n"
        );
        assert_eq!(entry.attr("SHA-256-Digest"), Some("AAAABBBB"));
    }

    #[test]
    fn wrapped_name_lines_are_rejoined() {
        let manifest = b"M-V: 1.0\r\n\r\nName: very-long/entry\r\n path.class\r\nSHA-1-Digest: x\r\n\r\n";
        let parsed = ParsedManifest::parse(manifest).unwrap();
        let entry = parsed.section("very-long/entrypath.class").unwrap();
        assert_eq!(entry.attr("SHA-1-Digest"), Some("x"));
    }

    #[test]
    fn malformed_manifests_are_clean_errs() {
        assert!(ParsedManifest::parse(b"").is_err());
        assert!(ParsedManifest::parse(b"no colon line\r\n\r\n").is_err());
        assert!(ParsedManifest::parse(b"Name: a\r\n\r\nNOT-A-HEADER\r\n\r\n").is_err());
        assert!(ParsedManifest::parse(b"M-V: 1.0\r\n\r\nName: a\r\nBadLine\r\n\r\n").is_err());
        assert!(ParsedManifest::parse(b"M-V: 1.0\r\n\r\nName: a\r\nKey:X\r\n\r\n").is_err());
    }

    #[test]
    fn attribute_names_ignore_case() {
        let parsed = ParsedManifest::parse(b"m-v: 1.0\nM-V: 2.0\n\nNAME: a\nsha-256-DIGEST: x\n\n").unwrap();
        assert_eq!(parsed.main().attr("M-v"), Some("2.0"));
        assert_eq!(parsed.section("a").unwrap().attr("SHA-256-Digest"), Some("x"));
    }
}
