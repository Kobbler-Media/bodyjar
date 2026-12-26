//! DVB text markup: escape sequences inside a string that change its colour.

const ESCAPE: char = '\u{1B}';
const COLOUR: char = 'C';
const END_COLOUR: char = 'c';

/// A character and its colour; `None` is the default colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Styled {
    pub ch: char,
    /// 0xRRGGBB.
    pub color: Option<i32>,
}

/// Split marked-up text into characters. An opening sequence is ESC, a marker below 0x60,
/// a parameter count and that many parameters; a closing one is ESC and a marker from 0x60.
/// Unknown sequences are skipped.
pub fn parse(text: &str) -> Vec<Styled> {
    let mut out = Vec::new();
    let mut colours: Vec<i32> = Vec::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != ESCAPE {
            out.push(Styled { ch, color: colours.last().copied() });
            continue;
        }
        match chars.next() {
            Some(marker @ '\u{40}'..='\u{5F}') => {
                let count = chars.next().map_or(0, |n| n as usize);
                let params: Vec<i32> = chars.by_ref().take(count).map(|p| p as i32 & 0xFF).collect();
                if let (COLOUR, [r, g, b, ..]) = (marker, params.as_slice()) {
                    colours.push(r << 16 | g << 8 | b);
                }
            }
            Some(END_COLOUR) => {
                colours.pop();
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_nest_and_unknown_sequences_vanish() {
        let red = "\u{1B}C\u{4}\u{FF}\0\0\0";
        let blue = "\u{1B}C\u{4}\0\0\u{FF}\0";
        let text = format!("a{red}b{blue}c\u{1B}cd\u{1B}ce\u{1B}Z\u{2}xxf\u{1B}zg\u{1B}");
        let got: Vec<(char, Option<i32>)> = parse(&text).into_iter().map(|s| (s.ch, s.color)).collect();
        assert_eq!(
            got,
            [
                ('a', None),
                ('b', Some(0xFF0000)),
                ('c', Some(0x0000FF)),
                ('d', Some(0xFF0000)),
                ('e', None),
                ('f', None),
                ('g', None),
            ]
        );
    }
}
