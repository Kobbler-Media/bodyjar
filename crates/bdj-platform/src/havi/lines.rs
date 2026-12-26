//! Breaking an entry's text into lines.

/// One line of text as a range of UTF-16 units; the terminating newline is left out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub start: usize,
    /// One past the last unit.
    pub end: usize,
    /// Whether the line starts because the previous one was full.
    pub soft: bool,
}

const NEWLINE: u16 = 10;
const SPACE: u16 = 32;

/// Break at newlines, and at the last space (or anywhere) where a line gets too wide.
pub fn wrap(text: &[u16], width: i32, measure: impl Fn(&[u16]) -> i32) -> Vec<Line> {
    let mut lines = Vec::new();
    let (mut start, mut soft) = (0, false);
    let mut i = 0;
    while i < text.len() {
        if text[i] == NEWLINE {
            lines.push(Line { start, end: i, soft });
            (start, soft) = (i + 1, false);
        } else if i > start && text[i] != SPACE && measure(&text[start..=i]) > width {
            let space = text[start..i].iter().rposition(|u| *u == SPACE);
            let next = space.map_or(i, |s| start + s + 1);
            lines.push(Line { start, end: next, soft });
            (start, soft) = (next, true);
        }
        i += 1;
    }
    lines.push(Line { start, end: text.len(), soft });
    lines
}

/// The line the caret is on; at a soft break that is the later one.
pub fn line_of(lines: &[Line], caret: usize) -> usize {
    lines.iter().rposition(|l| l.start <= caret).unwrap_or(0)
}

/// The caret position in another line that lies closest to the column of the current one.
pub fn moved(lines: &[Line], caret: usize, to: usize, x_of: impl Fn(Line, usize) -> i32) -> usize {
    let from = lines[line_of(lines, caret)];
    let x = x_of(from, caret.min(from.end));
    let line = lines[to];
    let next_is_soft = lines.get(to + 1).is_some_and(|n| n.soft);
    let last = if next_is_soft { line.end.max(line.start + 1) - 1 } else { line.end };
    (line.start..=last).min_by_key(|p| (x_of(line, *p) - x).abs()).unwrap_or(line.start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(text: &str, width: i32) -> Vec<Line> {
        let units: Vec<u16> = text.encode_utf16().collect();
        wrap(&units, width, |u| u.len() as i32)
    }

    #[test]
    fn lines_break_at_newlines_spaces_and_full_lines() {
        for (text, width, want) in [
            ("", 5, vec![(0, 0, false)]),
            ("abc", 5, vec![(0, 3, false)]),
            ("abc\ndef", 5, vec![(0, 3, false), (4, 7, false)]),
            ("ab cd ef", 5, vec![(0, 6, false), (6, 8, true)]),
            ("abcdefg", 3, vec![(0, 3, false), (3, 6, true), (6, 7, true)]),
            ("ab\n", 5, vec![(0, 2, false), (3, 3, false)]),
            ("abc", 0, vec![(0, 1, false), (1, 2, true), (2, 3, true)]),
        ] {
            let got: Vec<_> =
                wrapped(text, width).iter().map(|l| (l.start, l.end, l.soft)).collect();
            assert_eq!(got, want, "{text:?}");
        }
    }

    #[test]
    fn the_caret_keeps_its_column_between_lines() {
        let lines = wrapped("abcd\nxy\n12345", 9);
        let column = |l: Line, p: usize| (p - l.start) as i32;
        for (caret, to, want) in [(3, 1, 7), (1, 1, 6), (7, 2, 10), (12, 0, 4), (13, 1, 7)] {
            assert_eq!(moved(&lines, caret, to, column), want, "{caret} -> {to}");
        }
        let soft = wrapped("abcdef", 3);
        assert_eq!(line_of(&soft, 3), 1);
        assert_eq!(moved(&soft, 6, 0, column), 2);
    }
}
