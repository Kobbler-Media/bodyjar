//! Line breaking and placement for `DVBTextLayoutManager`, without Java or fonts.
//!
//! Positions are computed along a line and across lines, then mapped to x and y, so both
//! line orientations and all four start corners share one path.

use super::markup::Styled;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    /// The side the text starts from.
    Start,
    End,
    Center,
}

/// The layout manager's settings.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub horizontal: Align,
    pub vertical: Align,
    /// Whether lines run top to bottom.
    pub columns: bool,
    pub from_right: bool,
    pub from_bottom: bool,
    pub wrap: bool,
    /// The distance between baselines; the font height when not positive.
    pub line_space: i32,
    /// Extra space after each character, in 1/256 pixel.
    pub letter_space: i32,
    pub tab: i32,
}

pub struct Font<'a> {
    /// Pixels above the baseline.
    pub ascent: i32,
    /// Ascent plus descent.
    pub height: i32,
    pub advance: &'a dyn Fn(char) -> i32,
}

/// Text to draw with its baseline at a point.
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub text: String,
    pub x: i32,
    /// The baseline.
    pub y: i32,
    /// 0xRRGGBB, or `None` for the default colour.
    pub color: Option<i32>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Layout {
    pub runs: Vec<Run>,
    pub over_width: bool,
    pub over_height: bool,
}

struct Glyph {
    styled: Styled,
    at: i64,
    advance: i64,
}

#[derive(Default)]
struct Line {
    glyphs: Vec<Glyph>,
    length: i64,
}

pub fn lay_out(text: &[Styled], (w, h): (i32, i32), o: &Options, font: &Font<'_>) -> Layout {
    let (along, across) = if o.columns { (h, w) } else { (w, h) };
    let (along, across) = (i64::from(along), i64::from(across));
    let (mut lines, cut) = break_lines(text, along, o, font);
    let widest = |l: &Line| l.glyphs.iter().map(|g| i64::from((font.advance)(g.styled.ch))).max();
    let thickness = if o.columns {
        lines.iter().filter_map(widest).max().unwrap_or(0)
    } else {
        i64::from(font.height)
    };
    let pitch = if o.line_space > 0 { i64::from(o.line_space) } else { i64::from(font.height) };
    // The first line is drawn even when it is too tall.
    let fitting = 1 + ((across - thickness).max(0) / pitch.max(1)) as usize;
    let dropped = lines.len() > fitting || thickness > across;
    lines.truncate(fitting);

    let (line_align, block_align) = if o.columns { (o.vertical, o.horizontal) } else { (o.horizontal, o.vertical) };
    let (turn_along, turn_across) =
        if o.columns { (o.from_bottom, o.from_right) } else { (o.from_right, o.from_bottom) };
    let block = thickness + pitch * (lines.len() as i64 - 1);
    let first = offset(across, block, block_align);

    let mut out = Layout::default();
    (out.over_width, out.over_height) = if o.columns { (dropped, cut) } else { (cut, dropped) };
    for (i, line) in lines.iter().enumerate() {
        let start = offset(along, line.length, line_align);
        let mut v = first + pitch * i as i64;
        if turn_across {
            v = across - v - thickness;
        }
        for g in &line.glyphs {
            let mut u = start + g.at;
            if turn_along {
                u = along - u - g.advance;
            }
            let (x, y) = if o.columns {
                (v + (thickness - i64::from((font.advance)(g.styled.ch))) / 2, u)
            } else {
                (u, v)
            };
            push(&mut out.runs, g, x, y + i64::from(font.ascent), font);
        }
    }
    out.runs.retain(|r| !r.text.trim().is_empty());
    out
}

fn offset(space: i64, size: i64, align: Align) -> i64 {
    match align {
        Align::Start => 0,
        Align::End => space - size,
        Align::Center => (space - size) / 2,
    }
}

/// Append a glyph, extending the last run when it follows on directly.
fn push(runs: &mut Vec<Run>, g: &Glyph, x: i64, y: i64, font: &Font<'_>) {
    let px = |v: i64| v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
    let (x, y) = (px(x), px(y));
    if let Some(last) = runs.last_mut().filter(|r| r.y == y && r.color == g.styled.color) {
        let end = last.text.chars().fold(last.x, |x, ch| x.saturating_add((font.advance)(ch)));
        if end == x {
            last.text.push(g.styled.ch);
            return;
        }
    }
    runs.push(Run { text: g.styled.ch.to_string(), x, y, color: g.styled.color });
}

fn breaks_after(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '-' | '\u{2E80}'..='\u{D7FF}' | '\u{F900}'..='\u{FAFF}')
}

/// Split into lines; the flag tells whether characters were cut off.
fn break_lines(text: &[Styled], space: i64, o: &Options, font: &Font<'_>) -> (Vec<Line>, bool) {
    let mut lines = Vec::new();
    let mut cut = false;
    let mut chars: Vec<Styled> = Vec::with_capacity(text.len());
    for (i, s) in text.iter().enumerate() {
        match s.ch {
            '\n' if i > 0 && text[i - 1].ch == '\r' => {}
            '\n' | '\r' => {
                paragraph(&chars, space, o, font, &mut lines, &mut cut);
                chars.clear();
            }
            _ => chars.push(*s),
        }
    }
    paragraph(&chars, space, o, font, &mut lines, &mut cut);
    (lines, cut)
}

fn paragraph(
    mut text: &[Styled],
    space: i64,
    o: &Options,
    font: &Font<'_>,
    lines: &mut Vec<Line>,
    cut: &mut bool,
) {
    loop {
        let (line, fits) = measure(text, space, o, font);
        if fits == text.len() {
            lines.push(line);
            return;
        }
        if !o.wrap {
            *cut = true;
            lines.push(line);
            return;
        }
        // Spaces may hang over the edge, so a word that just fits stays on its line.
        let spaces = text[fits..].iter().take_while(|s| s.ch == ' ').count();
        let end = if spaces > 0 {
            fits + spaces
        } else {
            text[..fits].iter().rposition(|s| breaks_after(s.ch)).map_or(fits.max(1), |i| i + 1)
        };
        *cut |= fits == 0;
        let mut shown = end;
        while shown > 0 && text[shown - 1].ch == ' ' {
            shown -= 1;
        }
        lines.push(measure(&text[..shown], i64::MAX, o, font).0);
        text = &text[end..];
        if text.is_empty() {
            return;
        }
    }
}

/// Place characters until the space is used up; returns the line and how many fit.
fn measure(text: &[Styled], space: i64, o: &Options, font: &Font<'_>) -> (Line, usize) {
    let mut line = Line::default();
    let (mut at, mut spacing) = (0i64, 0i64);
    for (i, s) in text.iter().enumerate() {
        if s.ch == '\t' {
            let tab = i64::from(o.tab.max(1));
            at = (at + spacing / 256).div_euclid(tab) * tab + tab;
            spacing = 0;
            if at > space {
                return (line, i);
            }
            line.length = at;
            continue;
        }
        let advance = i64::from(if o.columns { font.height } else { (font.advance)(s.ch) });
        let pen = at + spacing / 256;
        if pen + advance > space {
            return (line, i);
        }
        line.glyphs.push(Glyph { styled: *s, at: pen, advance });
        line.length = pen + advance;
        at += advance;
        spacing += i64::from(o.letter_space);
    }
    let count = text.len();
    (line, count)
}

#[cfg(test)]
mod tests {
    use super::super::markup::parse;
    use super::*;

    const BASE: Options = Options {
        horizontal: Align::Start,
        vertical: Align::Start,
        columns: false,
        from_right: false,
        from_bottom: false,
        wrap: true,
        line_space: 12,
        letter_space: 0,
        tab: 50,
    };

    fn lines(text: &str, area: (i32, i32), o: Options) -> (Vec<String>, bool, bool) {
        let font = Font { ascent: 8, height: 10, advance: &|_| 10 };
        let l = lay_out(&parse(text), area, &o, &font);
        let show = |r: &Run| format!("{}@{},{}", r.text, r.x, r.y);
        (l.runs.iter().map(show).collect(), l.over_width, l.over_height)
    }

    /// Text, area and options, then the lines with their places and what was cut off.
    type Case = (&'static str, (i32, i32), Options, &'static [&'static str], bool, bool);

    #[test]
    fn wraps_aligns_and_truncates() {
        let end = Options { horizontal: Align::End, vertical: Align::End, ..BASE };
        let centre = Options { horizontal: Align::Center, vertical: Align::Center, ..BASE };
        let single = Options { wrap: false, ..BASE };
        let cases: &[Case] = &[
            ("one two", (100, 40), BASE, &["one two@0,8"], false, false),
            ("one two", (50, 40), BASE, &["one@0,8", "two@0,20"], false, false),
            ("one two", (30, 40), BASE, &["one@0,8", "two@0,20"], false, false),
            ("abcdef", (40, 40), BASE, &["abcd@0,8", "ef@0,20"], false, false),
            ("a-bcd", (40, 40), BASE, &["a-@0,8", "bcd@0,20"], false, false),
            ("a\n\nb", (40, 40), BASE, &["a@0,8", "b@0,32"], false, false),
            ("a\r\nb", (40, 40), BASE, &["a@0,8", "b@0,20"], false, false),
            ("a b c", (10, 30), BASE, &["a@0,8", "b@0,20"], false, true),
            ("abcdef", (40, 40), single, &["abcd@0,8"], true, false),
            ("ab", (5, 40), BASE, &["a@0,8", "b@0,20"], true, false),
            ("ab", (40, 5), BASE, &["ab@0,8"], false, true),
            ("ab cd", (40, 40), end, &["ab@20,26", "cd@20,38"], false, false),
            ("ab", (40, 40), centre, &["ab@10,23"], false, false),
            ("a\tb", (100, 40), BASE, &["a@0,8", "b@50,8"], false, false),
        ];
        for (text, area, o, want, wide, tall) in cases {
            let want: Vec<String> = want.iter().map(|s| s.to_string()).collect();
            assert_eq!(lines(text, *area, *o), (want, *wide, *tall), "{text:?} in {area:?}");
        }
    }

    #[test]
    fn letter_spacing_separates_characters() {
        let o = Options { letter_space: 512, ..BASE };
        assert_eq!(lines("abc", (100, 40), o).0, ["a@0,8", "b@12,8", "c@24,8"]);
        assert_eq!(lines("abc", (33, 40), o).0, ["a@0,8", "b@12,8", "c@0,20"]);
    }

    #[test]
    fn corners_and_columns_turn_the_text() {
        let right = Options { from_right: true, ..BASE };
        assert_eq!(lines("ab\nc", (40, 40), right).0, ["a@30,8", "b@20,8", "c@30,20"]);
        let up = Options { from_bottom: true, ..BASE };
        assert_eq!(lines("ab\nc", (40, 40), up).0, ["ab@0,38", "c@0,26"]);
        let columns = Options { columns: true, from_right: true, ..BASE };
        assert_eq!(lines("ab\nc", (40, 40), columns).0, ["a@30,8", "b@30,18", "c@18,8"]);
        assert_eq!(lines("abcde", (10, 40), columns), (vec!["a@0,8".into(), "b@0,18".into(), "c@0,28".into(), "d@0,38".into()], true, false));
    }

    #[test]
    fn colour_changes_split_runs() {
        let font = Font { ascent: 8, height: 10, advance: &|_| 10 };
        let l = lay_out(&parse("a\u{1B}C\u{4}\u{FF}\0\0\0b"), (100, 40), &BASE, &font);
        let got: Vec<_> = l.runs.iter().map(|r| (r.text.as_str(), r.x, r.color)).collect();
        assert_eq!(got, [("a", 0, None), ("b", 10, Some(0xFF0000))]);
    }
}
