//! `HListGroupLook`: a row or column of icons with labels.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{component, geom, list as refs};
use crate::gui::focus::opt_ref;
use crate::natutil::{self, alloc, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Ret};

use super::draw::{self, align, Metrics};
use super::fields::{boxed, is_a};
use super::list::{self, GROUP};
use super::navigate::is_on;
use super::orient::Axis;
use super::rangelook::{point, GET_VALUE, HIT_TEST, NONE};
use super::{look, visible};

pub const LOOK: &str = "org/havi/ui/HListGroupLook";
/// The space around an element's content; it holds the frame of the current element.
const INSET: i32 = 2;
/// The space between an icon and its label.
const GAP: i32 = 4;

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(LOOK, "java/lang/Object")
    .implements(&["org/havi/ui/HExtendedLook", "org/havi/ui/HAdjustableLook"])
    .with(&[&look::BASE])
    .methods(&[
        m("fillBackground", look::DRAW, look::fill_all),
        m("renderVisible", look::DRAW, render),
        m("hitTest", HIT_TEST, |a, c, s| Ok(Some(Value::Int(hit(a, c, s)?)))),
        m("getValue", GET_VALUE, |a, c, s| match hit(a, c, s)? {
            NONE => Ok(opt_ref(None)),
            i => Ok(Some(Value::Ref(boxed(c, i)?))),
        }),
        m("getElementInsets", "()Ljava/awt/Insets;", |_, c, _| {
            let o = alloc(c.machine(), geom::INSETS)?;
            for side in ["top", "left", "bottom", "right"] {
                fset(c.machine(), o, side, "I", Value::Int(INSET))?;
            }
            Ok(Some(Value::Ref(o)))
        }),
        m("getNumVisible", "(Lorg/havi/ui/HVisible;)I", |a, c, s| {
            let view = View::read(a, c, s)?;
            Ok(Some(Value::Int(view.map_or(0, |v| v.count()))))
        }),
    ])];

/// Where the elements of a list go.
struct View {
    area: [i32; 4],
    axis: Axis,
    fm: Metrics,
    icon: (i32, i32),
    label: (i32, i32),
    items: Vec<JRef>,
    scroll: i32,
}

impl View {
    fn read(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<Option<View>, JavaFault> {
        View::of(c, s, recv(a, "HListGroupLook")?, ref_arg(a, 1))
    }

    fn of(
        c: &mut NativeCtx<'_>,
        s: &Session,
        look: JRef,
        v: JRef,
    ) -> Result<Option<View>, JavaFault> {
        if !is_a(c, v, GROUP)? {
            return Ok(None);
        }
        let area = look::content_area(c, look, v)?.unwrap_or([0; 4]);
        let axis = Axis::of(c, v)?;
        let font = component::font_of(c.machine(), s, v)?;
        let fm = Metrics::new(c, s, font)?;
        let items = refs::items(c.machine(), v, "items");
        let (mut icon, mut label) = ((0, 0), (0, 0));
        for item in &items {
            let img = fget_ref(c.machine(), *item, "icon")?;
            if let Some((w, h)) = if img.is_null() { None } else { draw::image_size(c, s, img)? } {
                icon = (icon.0.max(w), icon.1.max(h));
            }
            let text = label_of(c, *item)?;
            if !text.is_empty() {
                label = (label.0.max(fm.width(s, &text)), fm.line);
            }
        }
        let icon = requested(c, v, "iconSize", icon)?;
        let label = requested(c, v, "labelSize", label)?;
        let scroll = fget_i32(c.machine(), v, "scroll")?;
        Ok(Some(View { area, axis, fm, icon, label, items, scroll }))
    }

    /// The size of one element with its insets.
    fn element(&self) -> (i32, i32) {
        let gap = if self.icon.0 > 0 && self.label.0 > 0 { GAP } else { 0 };
        let w = self.icon.0 + gap + self.label.0 + 2 * INSET;
        (w, self.icon.1.max(self.label.1) + 2 * INSET)
    }

    fn pitch(&self) -> i32 {
        let (w, h) = self.element();
        if self.axis.horizontal() { w } else { h }
    }

    /// How many elements fit, at least one.
    fn count(&self) -> i32 {
        (self.axis.length(self.area) / self.pitch()).max(1)
    }

    fn cell(&self, i: i32) -> [i32; 4] {
        self.axis.segment(self.area, (i - self.scroll) * self.pitch(), self.pitch())
    }

    fn shown(&self) -> std::ops::Range<i32> {
        self.scroll..(self.scroll + self.count()).min(self.items.len() as i32)
    }
}

/// A requested size; negative parts ask for the default.
fn requested(
    c: &mut NativeCtx<'_>,
    v: JRef,
    field: &str,
    natural: (i32, i32),
) -> Result<(i32, i32), JavaFault> {
    let size = fget_ref(c.machine(), v, field)?;
    if size.is_null() {
        return Ok(natural);
    }
    let (w, h) = (fget_i32(c.machine(), size, "width")?, fget_i32(c.machine(), size, "height")?);
    Ok((if w < 0 { natural.0 } else { w }, if h < 0 { natural.1 } else { h }))
}

fn label_of(c: &mut NativeCtx<'_>, item: JRef) -> Result<String, JavaFault> {
    let label = fget_ref(c.machine(), item, "label")?;
    Ok(natutil::natutil_string(c.machine(), label)?.unwrap_or_default())
}

fn hit(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<i32, JavaFault> {
    let (Some(view), Some(p)) = (View::read(a, c, s)?, point(a, c)?) else { return Ok(NONE) };
    let i = view.axis.position(view.area, p).map(|at| view.scroll + at / view.pitch());
    Ok(i.filter(|i| view.shown().contains(i)).unwrap_or(NONE))
}

pub fn visible_count(c: &mut NativeCtx<'_>, v: JRef) -> Result<i32, JavaFault> {
    let look = fget_ref(c.machine(), v, "look")?;
    if !is_a(c, look, LOOK)? {
        return Ok(1);
    }
    let n = c.call_method(look, "getNumVisible", "(Lorg/havi/ui/HVisible;)I", &[Value::Ref(v)])?;
    Ok(int_arg(&[n], 0).max(1))
}

/// Selected elements are drawn inverted, the current one of a focused list in a frame.
fn render(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let (this, g, v) = (recv(a, "HListGroupLook.renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    let Some(view) = View::of(c, s, this, v)? else { return Ok(None) };
    if view.area[2] <= 0 || view.area[3] <= 0 {
        return Ok(None);
    }
    let fg = component::inherited_attr(c.machine(), v, "foreground")?;
    let mut inverse = component::inherited_attr(c.machine(), v, "background")?;
    if inverse.is_null() {
        c.ensure_class_initialized("java/awt/Color")?;
        inverse = ref_arg(&[c.get_static("java/awt/Color", "black", "Ljava/awt/Color;")?], 0);
    }
    let font = component::font_of(c.machine(), s, v)?;
    draw::set_font(c, g, font)?;
    let selected = refs::items(c.machine(), v, "selected");
    let focused = int_arg(a, 3) & visible::FOCUSED != 0;
    let frame = if is_on(c, v, "selectionMode")? { INSET } else { 1 };
    let current = list::current(c, v)?;
    for i in view.shown() {
        let item = view.items[i as usize];
        let cell = view.cell(i);
        let mut ink = fg;
        if selected.contains(&item) {
            draw::set_color(c, g, fg)?;
            draw::fill(c, g, cell)?;
            ink = inverse;
        }
        draw::set_color(c, g, ink)?;
        if focused && i == current {
            draw::frame(c, g, cell, frame)?;
        }
        draw_element(c, s, g, v, &view, item, cell)?;
    }
    Ok(None)
}

fn draw_element(
    c: &mut NativeCtx<'_>,
    s: &Session,
    g: JRef,
    v: JRef,
    view: &View,
    item: JRef,
    cell: [i32; 4],
) -> Result<(), JavaFault> {
    let halign = fget_i32(c.machine(), v, "halign")?;
    let valign = fget_i32(c.machine(), v, "valign")? / 4;
    let resize = fget_i32(c.machine(), v, "resizeMode")?;
    let [x, y, w, h] = [cell[0] + INSET, cell[1] + INSET, cell[2] - 2 * INSET, cell[3] - 2 * INSET];
    let img = fget_ref(c.machine(), item, "icon")?;
    let size = if img.is_null() { None } else { draw::image_size(c, s, img)? };
    if let Some(size) = size {
        let to = draw::place([x, y, view.icon.0, h], size, (1, 4), resize);
        draw::image(c, g, img, to, v)?;
    }
    let text = label_of(c, item)?;
    if !text.is_empty() {
        let skip = if view.icon.0 > 0 { view.icon.0 + GAP } else { 0 };
        let left = x + skip + align(w - skip, view.fm.width(s, &text), halign);
        let top = y + align(h, view.fm.line, valign);
        draw::text(c, g, &text, left, top + view.fm.ascent)?;
    }
    Ok(())
}

/// Room for every element.
pub fn natural_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    v: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    let look = fget_ref(c.machine(), v, "look")?;
    let Some(view) = View::of(c, s, look, v)? else { return Ok(None) };
    let (w, h) = view.element();
    let n = view.items.len() as i32;
    Ok((n > 0).then_some(if view.axis.horizontal() { (w * n, h) } else { (w, h * n) }))
}
