//! Disc library metadata: the names and cover art in `BDMV/META/DL`.

use crate::error::{Error, Result};
use crate::files::DiscFiles;

const DIR: &str = "/BDMV/META/DL";

/// The metadata in one language (`bdmt_eng.xml`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscLibrary {
    /// ISO 639-2 code from the file name.
    pub language: String,
    pub file: String,
    pub name: String,
    /// Another name, often empty.
    pub alternative: String,
    /// Discs in the set.
    pub sets: u8,
    /// This disc's place in the set.
    pub set_number: u8,
    /// Names of index titles.
    pub titles: Vec<(u32, String)>,
    pub thumbnails: Vec<Thumbnail>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnail {
    /// File name, relative to the metadata directory.
    pub path: String,
    /// Pixels, 0 when not stated.
    pub width: u32,
    /// Pixels, 0 when not stated.
    pub height: u32,
}

impl DiscLibrary {
    /// Reads every language on the disc. A disc without metadata has none.
    pub fn load(files: &dyn DiscFiles) -> Result<Vec<Self>> {
        let entries = match files.list(DIR) {
            Err(Error::NotFound(_)) => return Ok(Vec::new()),
            entries => entries?,
        };
        let mut all = Vec::new();
        for entry in entries.iter().filter(|e| !e.is_dir) {
            let lower = entry.name.to_ascii_lowercase();
            let language = lower.strip_prefix("bdmt_").and_then(|n| n.strip_suffix(".xml"));
            if let Some(language) = language {
                let xml = files.read(&format!("{DIR}/{}", entry.name))?;
                let mut parsed = Self::parse(&String::from_utf8_lossy(&xml));
                (parsed.language, parsed.file) = (language.to_string(), entry.name.clone());
                all.push(parsed);
            }
        }
        all.sort_by(|a, b| a.language.cmp(&b.language));
        Ok(all)
    }

    fn parse(xml: &str) -> Self {
        let mut library = Self::default();
        for element in elements(xml) {
            let text = || unescape(element.text.trim());
            match element.name {
                "name" if library.name.is_empty() => library.name = text(),
                "alternative" => library.alternative = text(),
                "numSets" => library.sets = text().parse().unwrap_or(0),
                "setNumber" => library.set_number = text().parse().unwrap_or(0),
                "titleName" => {
                    let number = element.attribute("titleNumber").and_then(|n| n.parse().ok());
                    library.titles.push((number.unwrap_or(0), text()));
                }
                "thumbnail" => library.thumbnails.extend(element.attribute("href").map(|path| {
                    let size = element.attribute("size").unwrap_or_default();
                    let (width, height) = size.split_once(['x', 'X']).unwrap_or_default();
                    Thumbnail {
                        path,
                        width: width.trim().parse().unwrap_or(0),
                        height: height.trim().parse().unwrap_or(0),
                    }
                })),
                _ => {}
            }
        }
        library
    }
}

struct Element<'a> {
    /// Without its namespace prefix.
    name: &'a str,
    attributes: &'a str,
    /// Up to the next tag.
    text: &'a str,
}

impl Element<'_> {
    fn attribute(&self, wanted: &str) -> Option<String> {
        let mut rest = self.attributes;
        while let Some((name, after)) = rest.split_once('=') {
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (value, next) = after[1..].split_once(quote)?;
            if name.trim() == wanted {
                return Some(unescape(value));
            }
            rest = next;
        }
        None
    }
}

/// The start tags in document order. Nesting is ignored because the element names are enough.
fn elements(xml: &str) -> impl Iterator<Item = Element<'_>> {
    xml.split('<').skip(1).filter_map(|piece| {
        let (tag, text) = piece.split_once('>')?;
        if tag.starts_with(['/', '?', '!']) {
            return None;
        }
        let tag = tag.trim_end_matches('/');
        let (name, attributes) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let name = name.rsplit(':').next()?;
        Some(Element { name, attributes, text })
    })
}

fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('&') {
        out.push_str(before);
        let decoded = after.split_once(';').and_then(|(name, next)| {
            let code = |digits, radix| char::from_u32(u32::from_str_radix(digits, radix).ok()?);
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => match (name.strip_prefix("#x"), name.strip_prefix('#')) {
                    (Some(hex), _) => code(hex, 16)?,
                    (_, Some(digits)) => code(digits, 10)?,
                    _ => return None,
                },
            };
            Some((c, next))
        });
        let (c, next) = decoded.unwrap_or(('&', after));
        out.push(c);
        rest = next;
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_file_is_read_by_element_name() {
        let xml = r#"<?xml version="1.0"?>
            <disclib xmlns:di="urn:BDA:bdmv;discinfo"><di:discinfo>
            <di:title><di:name>Tom &amp; Jerry &#169;</di:name><di:alternative/>
            <di:numSets>2</di:numSets><di:setNumber>1</di:setNumber></di:title>
            <di:description><di:tableOfContents>
            <di:titleName titleNumber="3">The Film</di:titleName></di:tableOfContents>
            <di:thumbnail href="cover.jpg" size="416x240" />
            <di:thumbnail href='small.jpg'/></di:description></di:discinfo></disclib>"#;
        let thumbnail = |path: &str, width, height| Thumbnail { path: path.into(), width, height };
        let want = DiscLibrary {
            name: "Tom & Jerry ©".into(),
            sets: 2,
            set_number: 1,
            titles: vec![(3, "The Film".into())],
            thumbnails: vec![thumbnail("cover.jpg", 416, 240), thumbnail("small.jpg", 0, 0)],
            ..DiscLibrary::default()
        };
        assert_eq!(DiscLibrary::parse(xml), want);
    }

    #[test]
    fn unknown_entities_stay_as_they_are() {
        assert_eq!(unescape("a & b &nope; &#x41;&lt;"), "a & b &nope; A<");
    }
}
