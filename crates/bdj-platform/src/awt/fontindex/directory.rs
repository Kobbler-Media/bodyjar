//! The `<font>` entries of a font directory and how a request picks one.

use super::markup::{attribute, Token, Tokens};

/// One `<font>`. Without styles it stands for every style.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    names: Vec<String>,
    /// The font file, relative to the directory.
    pub file: String,
    styles: Vec<i32>,
    min_size: i32,
    max_size: i32,
}

/// Parse a directory. Unknown elements are ignored, and so are entries without a
/// name or a file.
pub fn parse(xml: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut entry = Entry::default();
    let mut text = String::new();
    for token in Tokens(xml) {
        match token {
            Token::Open { name, attributes } => {
                text.clear();
                if name.eq_ignore_ascii_case("font") {
                    entry = Entry::default();
                } else if name.eq_ignore_ascii_case("size") {
                    entry.set_sizes(attributes);
                }
            }
            Token::Text(part) => text.push_str(&part),
            Token::Close { name } => {
                let content = text.split_whitespace().collect::<Vec<_>>().join(" ");
                text.clear();
                match name.to_ascii_lowercase().as_str() {
                    "name" if !content.is_empty() => entry.names.push(content),
                    "filename" => entry.file = content,
                    "style" => entry.styles.extend(styles(&content)),
                    "font" => {
                        let done = std::mem::take(&mut entry);
                        if !done.names.is_empty() && !done.file.is_empty() {
                            entries.push(done);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    entries
}

/// The entry for a name and style. A size outside every range still gets a font,
/// and so does a name in the wrong case, but an exact entry goes first.
pub fn find<'e>(entries: &'e [Entry], name: &str, style: i32, size: i32) -> Option<&'e Entry> {
    entries
        .iter()
        .filter(|e| e.styles.is_empty() || e.styles.contains(&style))
        .filter(|e| e.names.iter().any(|n| n.eq_ignore_ascii_case(name)))
        .min_by_key(|e| {
            let exact = e.names.iter().any(|n| n == name);
            let in_range = (e.min_size..=e.max_size).contains(&size);
            (!exact, !in_range, e.styles.is_empty())
        })
}

fn styles(content: &str) -> impl Iterator<Item = i32> + '_ {
    let words = content.split([' ', ',', '|']);
    words.filter_map(|word| match word.to_ascii_uppercase().replace('-', "_").as_str() {
        "PLAIN" => Some(0),
        "BOLD" => Some(1),
        "ITALIC" => Some(2),
        "BOLD_ITALIC" => Some(3),
        _ => None,
    })
}

impl Entry {
    pub fn name(&self) -> &str {
        &self.names[0]
    }

    /// The file's name without its extension, which is how a BDJO refers to it.
    pub fn stem(&self) -> &str {
        self.file.split('.').next().unwrap_or_default()
    }

    fn set_sizes(&mut self, attributes: &str) {
        let number = |name| attribute(attributes, name).and_then(|v| v.trim().parse().ok());
        self.min_size = number("min").unwrap_or(0);
        // The DTD's default is the word "maxint".
        self.max_size = number("max").unwrap_or(i32::MAX);
    }
}

impl Default for Entry {
    fn default() -> Entry {
        let (names, styles) = (Vec::new(), Vec::new());
        Entry { names, file: String::new(), styles, min_size: 0, max_size: i32::MAX }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(names: &[&str], file: &str, styles: &[i32], sizes: (i32, i32)) -> Entry {
        Entry {
            names: names.iter().map(|n| n.to_string()).collect(),
            file: file.into(),
            styles: styles.to_vec(),
            min_size: sizes.0,
            max_size: sizes.1,
        }
    }

    const ANY: (i32, i32) = (0, i32::MAX);

    #[test]
    fn entries_read_however_they_are_written() {
        let cases = [
            (
                r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE fontdirectory PUBLIC "-//DVB//DTD Font Directory 1.0//EN" "x.dtd">
<fontdirectory>
  <font><name>Menu Sans</name><fontformat>OTF</fontformat><filename>00001.otf</filename>
        <style>BOLD_ITALIC</style><size min="1" max="255"/></font>
  <font><name>Body</name><fontformat>OTF</fontformat><filename>00002.otf</filename></font>
</fontdirectory>"#,
                vec![
                    entry(&["Menu Sans"], "00001.otf", &[3], (1, 255)),
                    entry(&["Body"], "00002.otf", &[], ANY),
                ],
            ),
            (
                "<FontDirectory><FONT ><Name>\r\n  Menu\n\tSans </NAME><FileName> 00001.otf\n</filename >\
                 <Style> bold </style><SIZE MIN = '8' MAX='maxint'></SIZE></Font></FontDirectory>",
                vec![entry(&["Menu Sans"], "00001.otf", &[1], (8, i32::MAX))],
            ),
            (
                "<font><name>A</name><name>B &amp; C</name><filename>1.otf</filename>\
                 <style>PLAIN</style><style>ITALIC</style></font>\
                 <font><name>D</name><filename>2.otf</filename><style>PLAIN, Bold-Italic</style></font>",
                vec![
                    entry(&["A", "B & C"], "1.otf", &[0, 2], ANY),
                    entry(&["D"], "2.otf", &[0, 3], ANY),
                ],
            ),
            (
                "<font><!-- <name>Old</name> --><name>A<!-- b --></name><filename>1.otf</filename>\
                 <extra><deep/></extra><style>HEAVY</style></font><!--<font><name>X</name></font>-->",
                vec![entry(&["A"], "1.otf", &[], ANY)],
            ),
            ("<font><name>broken</name></font><font><filename>1.otf</filename></font>", vec![]),
            ("<font><name></name><filename>1.otf</filename></font>", vec![]),
            ("<font><name>x", vec![]),
            ("", vec![]),
        ];
        for (xml, expected) in cases {
            assert_eq!(parse(xml), expected, "{xml}");
        }
    }

    #[test]
    fn requests_find_the_entry_that_fits_best() {
        let entries = [
            entry(&["Menu"], "small", &[], (1, 20)),
            entry(&["Menu"], "large", &[], (21, 99)),
            entry(&["Menu", "Heavy"], "bold", &[1, 3], (1, 20)),
            entry(&["menu"], "lower", &[], ANY),
        ];
        for (name, style, size, file) in [
            ("Menu", 0, 12, Some("small")),
            ("Menu", 0, 40, Some("large")),
            ("Menu", 0, 400, Some("small")),
            ("Menu", 1, 12, Some("bold")),
            ("Menu", 1, 40, Some("large")),
            ("menu", 3, 12, Some("lower")),
            ("MENU", 0, 40, Some("large")),
            ("Heavy", 3, 12, Some("bold")),
            ("Heavy", 0, 12, None),
            ("Other", 0, 12, None),
        ] {
            let found = find(&entries, name, style, size);
            assert_eq!(found.map(|e| e.file.as_str()), file, "{name} {style} {size}");
        }
    }
}
