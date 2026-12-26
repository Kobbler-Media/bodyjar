//! `HSinglelineEntryLook` and `HMultilineEntryLook`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{component, list};
use crate::natutil::{fget_i32, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Ret};

use super::draw::{self, align, Metrics};
use super::entry::{self, ENTRY};
use super::fields::is_a;
use super::lines::{line_of, moved, wrap, Line};
use super::look;
use super::navigate::is_on;

pub const LOOK: &str = "org/havi/ui/HSinglelineEntryLook";
pub const MULTILINE: &str = "org/havi/ui/HMultilineEntryLook";
const POSITION: &str = "(Lorg/havi/ui/HVisible;)I";
const POSITIONS: &str = "(Lorg/havi/ui/HVisible;)[I";
const CARET_WIDTH: i32 = 1;

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::class(LOOK, "java/lang/Object")
        .implements(&["org/havi/ui/HExtendedLook"])
        .with(&[&look::BASE])
        .methods(&[
            m("fillBackground", look::DRAW, look::fill_all),
            m("renderVisible", look::DRAW, render_line),
        ]),
    ClassDef::class(MULTILINE, LOOK).with(&[&look::BASE]).methods(&[
        m("fillBackground", look::DRAW, look::fill_all),
        m("renderVisible", look::DRAW, render_lines),
        m("getCaretPositionNextLine", POSITION, |a, c, s| {
            caret_in(a, c, s, |line, last| (line + 1).min(last))
        }),
        m("getCaretPositionPreviousLine", POSITION, |a, c, s| {
            caret_in(a, c, s, |line, _| line.saturating_sub(1))
        }),
        m("getCaretCharPositionForLine", "(Lorg/havi/ui/HVisible;I)I", |a, c, s| {
            let Some(e) = Entry::read(a, c, s)? else { return Ok(Some(Value::Int(0))) };
            let to = usize::try_from(int_arg(a, 2)).unwrap_or(0).min(e.lines.len() - 1);
            Ok(Some(Value::Int(moved(&e.lines, e.caret, to, |l, p| e.x(s, l, p)) as i32)))
        }),
        m("getVisibleSoftLineBreakPositions", POSITIONS, |a, c, s| breaks(a, c, s, true)),
        m("getSoftLineBreakPositions", POSITIONS, |a, c, s| breaks(a, c, s, false)),
    ]),
];

/// An entry widget as a multi-line look sees it.
struct Entry {
    shown: Vec<u16>,
    caret: usize,
    area: [i32; 4],
    fm: Metrics,
    lines: Vec<Line>,
}

impl Entry {
    fn read(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<Option<Entry>, JavaFault> {
        Entry::of(c, s, recv(a, "HMultilineEntryLook")?, ref_arg(a, 1))
    }

    fn of(
        c: &mut NativeCtx<'_>,
        s: &Session,
        look: JRef,
        v: JRef,
    ) -> Result<Option<Entry>, JavaFault> {
        if !is_a(c, v, ENTRY)? {
            return Ok(None);
        }
        let area = look::content_area(c, look, v)?.unwrap_or([0; 4]);
        let font = component::font_of(c.machine(), s, v)?;
        let fm = Metrics::new(c, s, font)?;
        let shown = shown_text(c, v)?;
        let caret = entry::caret(c, v)?.min(shown.len());
        // The caret needs room behind the last character of a full line.
        let width = area[2] - CARET_WIDTH;
        let lines = wrap(&shown, width, |u| fm.width(s, &String::from_utf16_lossy(u)));
        Ok(Some(Entry { shown, caret, area, fm, lines }))
    }

    fn x(&self, s: &Session, line: Line, p: usize) -> i32 {
        self.fm.width(s, &String::from_utf16_lossy(&self.shown[line.start..p]))
    }

    /// The lines that fit, scrolled just far enough to show the caret.
    fn visible(&self) -> std::ops::Range<usize> {
        let room = (self.area[3] / self.fm.line.max(1)).max(1) as usize;
        let first = (line_of(&self.lines, self.caret) + 1).saturating_sub(room);
        first..(first + room).min(self.lines.len())
    }
}

/// The text with the echo character in place of what was typed.
fn shown_text(c: &mut NativeCtx<'_>, v: JRef) -> Result<Vec<u16>, JavaFault> {
    let mut text = entry::text(c, v)?;
    let echo = fget_i32(c.machine(), v, "echoChar")?;
    if echo != 0 {
        text.fill(echo as u16);
    }
    Ok(text)
}

fn caret_in(
    a: &[Value],
    c: &mut NativeCtx<'_>,
    s: &Session,
    to: fn(usize, usize) -> usize,
) -> Ret {
    let Some(e) = Entry::read(a, c, s)? else { return Ok(Some(Value::Int(0))) };
    let line = line_of(&e.lines, e.caret);
    let to = to(line, e.lines.len() - 1);
    let caret = if to == line { e.caret } else { moved(&e.lines, e.caret, to, |l, p| e.x(s, l, p)) };
    Ok(Some(Value::Int(caret as i32)))
}

fn breaks(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, visible: bool) -> Ret {
    let mut at = Vec::new();
    if let Some(e) = Entry::read(a, c, s)? {
        let range = if visible { e.visible() } else { 0..e.lines.len() };
        at.extend(e.lines[range].iter().filter(|l| l.soft).map(|l| l.start as i32));
    }
    Ok(Some(Value::Ref(list::new_int_array(c.machine(), &at)?)))
}

fn set_ink(c: &mut NativeCtx<'_>, s: &Session, g: JRef, v: JRef) -> Result<(), JavaFault> {
    let font = component::font_of(c.machine(), s, v)?;
    let fg = component::inherited_attr(c.machine(), v, "foreground")?;
    draw::set_font(c, g, font)?;
    draw::set_color(c, g, fg)
}

fn render_line(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g, v) = (recv(a, "renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    if !is_a(c, v, ENTRY)? {
        return Ok(None);
    }
    let Some([x, y, w, h]) = look::content_area(c, this, v)? else { return Ok(None) };
    let font = component::font_of(c.machine(), s, v)?;
    let fm = Metrics::new(c, s, font)?;
    let text = shown_text(c, v)?;
    let caret = entry::caret(c, v)?.min(text.len());
    let before = fm.width(s, &String::from_utf16_lossy(&text[..caret]));
    let halign = fget_i32(c.machine(), v, "halign")?;
    let valign = fget_i32(c.machine(), v, "valign")? / 4;
    let shown = String::from_utf16_lossy(&text);
    let left = scrolled(w - CARET_WIDTH, fm.width(s, &shown), before, halign);
    let top = y + align(h, fm.line, valign);
    set_ink(c, s, g, v)?;
    draw::text(c, g, &shown, x + left, top + fm.ascent)?;
    if is_on(c, v, "editMode")? {
        draw::fill(c, g, [x + left + before, top, CARET_WIDTH, fm.line])?;
    }
    Ok(None)
}

/// The offset of a line `len` long in a `space`, moved so that the caret stays visible.
fn scrolled(space: i32, len: i32, caret: i32, halign: i32) -> i32 {
    if len <= space {
        return align(space, len, halign);
    }
    (space - caret).min(0)
}

fn render_lines(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g, v) = (recv(a, "renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    let Some(e) = Entry::of(c, s, this, v)? else { return Ok(None) };
    let [x, y, w, h] = e.area;
    if w <= 0 || h <= 0 {
        return Ok(None);
    }
    let halign = fget_i32(c.machine(), v, "halign")?;
    let valign = fget_i32(c.machine(), v, "valign")? / 4;
    let editing = is_on(c, v, "editMode")?;
    let caret_line = line_of(&e.lines, e.caret);
    let visible = e.visible();
    let mut top = y + align(h, visible.len() as i32 * e.fm.line, valign);
    set_ink(c, s, g, v)?;
    for i in visible {
        let line = e.lines[i];
        let left = x + align(w - CARET_WIDTH, e.x(s, line, line.end), halign);
        let shown = String::from_utf16_lossy(&e.shown[line.start..line.end]);
        draw::text(c, g, &shown, left, top + e.fm.ascent)?;
        if editing && i == caret_line {
            let at = left + e.x(s, line, e.caret.clamp(line.start, line.end));
            draw::fill(c, g, [at, top, CARET_WIDTH, e.fm.line])?;
        }
        top += e.fm.line;
    }
    Ok(None)
}

/// Room for the text and the caret, or for one empty line.
pub fn natural_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    v: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    if !is_a(c, v, ENTRY)? {
        return Ok(None);
    }
    let font = component::font_of(c.machine(), s, v)?;
    let fm = Metrics::new(c, s, font)?;
    let text = String::from_utf16_lossy(&shown_text(c, v)?);
    let widest = text.split('\n').map(|l| fm.width(s, l)).max().unwrap_or(0);
    Ok(Some((widest + CARET_WIDTH, text.split('\n').count() as i32 * fm.line)))
}

#[cfg(test)]
mod tests {
    use super::scrolled;

    #[test]
    fn long_lines_scroll_to_the_caret() {
        for (len, caret, halign, want) in [
            (40, 40, 0, 0),
            (40, 0, 2, 60),
            (40, 0, 1, 30),
            (150, 150, 0, -50),
            (150, 120, 2, -20),
            (150, 30, 0, 0),
        ] {
            assert_eq!(scrolled(100, len, caret, halign), want, "{len} {caret} {halign}");
        }
    }
}
