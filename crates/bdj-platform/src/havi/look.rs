//! What every look shares: background, borders, sizes and the per-application defaults.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::{color, component, geom};
use crate::gui::{self, queue};
use crate::natutil::{alloc, fget_bool, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, Mixin, Ret};
use crate::app::context;

use super::draw;
use super::fields::is_a;
use super::visible::{self, ACTIONED, DISABLED, FIRST_STATE, FOCUSED, STATES};
use super::{animatelook, entrylook, graphiclook, listlook, textlook};

/// The border width while borders are enabled.
const BORDER: i32 = 2;
/// The descriptor of the drawing methods.
pub const DRAW: &str = "(Ljava/awt/Graphics;Lorg/havi/ui/HVisible;I)V";
const SIZE: &str = "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;";
const UNBOUNDED: i32 = i16::MAX as i32;

/// Everything but `fillBackground` and `renderVisible`.
pub static BASE: Mixin = Mixin {
    fields: &[],
    methods: &[
        m("<init>", "()V", crate::table::nop),
        m("showLook", DRAW, |a, c, _| {
            let this = recv(a, "HLook.showLook")?;
            for step in ["fillBackground", "renderVisible", "renderBorders"] {
                queue::call_void(c.machine(), this, step, DRAW, &a[1..])?;
            }
            Ok(None)
        }),
        m("renderBorders", DRAW, render_borders),
        m("widgetChanged", "(Lorg/havi/ui/HVisible;[Lorg/havi/ui/HChangeData;)V", |a, c, _| {
            let v = ref_arg(a, 1);
            if component::is_visible(c.machine(), v) {
                queue::call_void(c.machine(), v, "repaint", "()V", &[])?;
            }
            Ok(None)
        }),
        m("isOpaque", "(Lorg/havi/ui/HVisible;)Z", |a, c, _| {
            let bg = fill_colour(c, ref_arg(a, 1))?;
            let opaque = match bg {
                Some(bg) => (color::argb_of(c.machine(), bg)? as u32) >> 24 == 0xFF,
                None => false,
            };
            Ok(Some(Value::Int(opaque as i32)))
        }),
        m("getInsets", "(Lorg/havi/ui/HVisible;)Ljava/awt/Insets;", |a, c, _| {
            let on = fget_bool(c.machine(), ref_arg(a, 1), "borders")? != 0;
            let o = alloc(c.machine(), geom::INSETS)?;
            for side in ["top", "left", "bottom", "right"] {
                fset(c.machine(), o, side, "I", Value::Int(if on { BORDER } else { 0 }))?;
            }
            Ok(Some(Value::Ref(o)))
        }),
        m("getMinimumSize", SIZE, |a, c, s| size(a, c, s, Extent::Minimum)),
        m("getPreferredSize", SIZE, |a, c, s| size(a, c, s, Extent::Preferred)),
        m("getMaximumSize", SIZE, |a, c, s| size(a, c, s, Extent::Maximum)),
    ],
};

#[derive(Clone, Copy, PartialEq)]
enum Extent {
    Minimum,
    Preferred,
    Maximum,
}

/// The borders a look leaves free around the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Edges {
    pub top: i32,
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
}

impl Edges {
    /// Read an `Insets`; null is empty.
    pub fn read(c: &mut NativeCtx<'_>, insets: JRef) -> Result<Edges, JavaFault> {
        if insets.is_null() {
            return Ok(Edges::default());
        }
        let mut side = |name| fget_i32(c.machine(), insets, name);
        Ok(Edges {
            top: side("top")?,
            left: side("left")?,
            bottom: side("bottom")?,
            right: side("right")?,
        })
    }

    /// The area inside the edges as `[x, y, w, h]`; sizes may come out negative.
    pub fn inside(self, w: i32, h: i32) -> [i32; 4] {
        [self.left, self.top, w - self.left - self.right, h - self.top - self.bottom]
    }
}

pub fn edges(c: &mut NativeCtx<'_>, look: JRef, v: JRef) -> Result<Edges, JavaFault> {
    let o = c.call_method(look, "getInsets", "(Lorg/havi/ui/HVisible;)Ljava/awt/Insets;", &[Value::Ref(v)])?;
    Edges::read(c, ref_arg(&[o], 0))
}

/// The content area of a widget as `[x, y, w, h]`, or `None` when nothing is left.
pub fn content_area(
    c: &mut NativeCtx<'_>,
    look: JRef,
    v: JRef,
) -> Result<Option<[i32; 4]>, JavaFault> {
    let e = edges(c, look, v)?;
    let g = component::geometry(c.machine(), v)?;
    Ok(Some(e.inside(g.w, g.h)).filter(|a| a[2] > 0 && a[3] > 0))
}

fn fill_colour(c: &mut NativeCtx<'_>, v: JRef) -> Result<Option<JRef>, JavaFault> {
    if fget_i32(c.machine(), v, "backgroundMode")? == 0 {
        return Ok(None);
    }
    let bg = component::inherited_attr(c.machine(), v, "background")?;
    Ok((!bg.is_null()).then_some(bg))
}

/// `fillBackground` over the whole widget.
pub fn fill_all(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (g, v) = (ref_arg(a, 1), ref_arg(a, 2));
    if let Some(bg) = fill_colour(c, v)? {
        let own = component::geometry(c.machine(), v)?;
        draw::set_color(c, g, bg)?;
        draw::fill(c, g, [0, 0, own.w, own.h])?;
    }
    Ok(None)
}

/// `fillBackground` inside the borders, which stay see-through.
pub fn fill_content(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (look, g, v) = (recv(a, "fillBackground")?, ref_arg(a, 1), ref_arg(a, 2));
    if let Some(bg) = fill_colour(c, v)? {
        if let Some(area) = content_area(c, look, v)? {
            draw::set_color(c, g, bg)?;
            draw::fill(c, g, area)?;
        }
    }
    Ok(None)
}

/// A frame in the foreground colour marks the focused widget.
fn render_borders(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (look, g, v) = (recv(a, "renderBorders")?, ref_arg(a, 1), ref_arg(a, 2));
    if int_arg(a, 3) & FOCUSED == 0 || fget_bool(c.machine(), v, "borders")? == 0 {
        return Ok(None);
    }
    let fg = component::inherited_attr(c.machine(), v, "foreground")?;
    if !fg.is_null() {
        let e = edges(c, look, v)?;
        let own = component::geometry(c.machine(), v)?;
        draw::set_color(c, g, fg)?;
        draw::fill(c, g, [0, 0, own.w, e.top])?;
        draw::fill(c, g, [0, own.h - e.bottom, own.w, e.bottom])?;
        draw::fill(c, g, [0, 0, e.left, own.h])?;
        draw::fill(c, g, [own.w - e.right, 0, e.right, own.h])?;
    }
    Ok(None)
}

/// The states whose content may stand in for a state, best first.
pub fn substitutes(state: i32) -> [i32; 5] {
    [
        state,
        state & !DISABLED,
        state & !ACTIONED,
        state & !(DISABLED | ACTIONED),
        FIRST_STATE,
    ]
}

/// A widget's content for a state, asked through the given getter.
pub fn content(
    c: &mut NativeCtx<'_>,
    v: JRef,
    state: i32,
    (getter, desc): (&str, &str),
) -> Result<JRef, JavaFault> {
    for s in substitutes(state) {
        let o = ref_arg(&[c.call_method(v, getter, desc, &[Value::Int(s)])?], 0);
        if !o.is_null() {
            return Ok(o);
        }
    }
    Ok(JRef::NULL)
}

/// The largest extent over the states that have content.
pub fn over_states(
    c: &mut NativeCtx<'_>,
    v: JRef,
    mut measure: impl FnMut(&mut NativeCtx<'_>, JRef) -> Result<Option<(i32, i32)>, JavaFault>,
) -> Result<Option<(i32, i32)>, JavaFault> {
    let mut seen: Vec<JRef> = Vec::new();
    let mut best: Option<(i32, i32)> = None;
    for state in FIRST_STATE..FIRST_STATE + STATES {
        let o = visible::content(c, v, state)?;
        if o.is_null() || seen.contains(&o) {
            continue;
        }
        seen.push(o);
        if let Some((w, h)) = measure(c, o)? {
            let (bw, bh) = best.unwrap_or((0, 0));
            best = Some((bw.max(w), bh.max(h)));
        }
    }
    Ok(best)
}

fn natural_size(
    c: &mut NativeCtx<'_>,
    s: &Session,
    look: JRef,
    v: JRef,
) -> Result<Option<(i32, i32)>, JavaFault> {
    if is_a(c, look, textlook::LOOK)? {
        textlook::natural_size(c, v)
    } else if is_a(c, look, graphiclook::LOOK)? {
        graphiclook::natural_size(c, s, v)
    } else if is_a(c, look, animatelook::LOOK)? {
        animatelook::natural_size(c, s, v)
    } else if is_a(c, look, entrylook::LOOK)? {
        entrylook::natural_size(c, s, v)
    } else if is_a(c, look, listlook::LOOK)? {
        listlook::natural_size(c, s, v)
    } else {
        Ok(None)
    }
}

fn size(a: &[Value], c: &mut NativeCtx<'_>, s: &Session, which: Extent) -> Ret {
    let (look, v) = (recv(a, "HLook.getSize")?, ref_arg(a, 1));
    let e = edges(c, look, v)?;
    let own = component::geometry(c.machine(), v)?;
    let current = e.inside(own.w, own.h);
    let default = fget_ref(c.machine(), v, "defaultSize")?;
    let default = if default.is_null() {
        (-1, -1)
    } else {
        (fget_i32(c.machine(), default, "width")?, fget_i32(c.machine(), default, "height")?)
    };
    let natural = natural_size(c, s, look, v)?;
    let grows = is_a(c, look, textlook::LOOK)? || fget_i32(c.machine(), v, "resizeMode")? != 0;
    let inner = pick(which, natural, default, (current[2].max(0), current[3].max(0)), grows);
    let bound = |v: i32| v.clamp(0, UNBOUNDED);
    let size = match inner {
        Some((w, h)) => (bound(w + e.left + e.right), bound(h + e.top + e.bottom)),
        None => (UNBOUNDED, UNBOUNDED),
    };
    Ok(Some(Value::Ref(geom::new_dimension(c.machine(), size.0, size.1)?)))
}

/// The content size to report; `None` is unbounded. A default of -1 is unset.
fn pick(
    which: Extent,
    natural: Option<(i32, i32)>,
    default: (i32, i32),
    current: (i32, i32),
    grows: bool,
) -> Option<(i32, i32)> {
    let full_default = (default.0 != -1 && default.1 != -1).then_some(default);
    match which {
        Extent::Minimum => Some(natural.or(full_default).unwrap_or((0, 0))),
        Extent::Preferred => {
            let rest = natural.unwrap_or(current);
            let or = |d: i32, r: i32| if d == -1 { r } else { d };
            Some((or(default.0, rest.0), or(default.1, rest.1)))
        }
        Extent::Maximum => natural.filter(|_| !grows),
    }
}

/// The look an application's new widgets of a class get.
pub fn default_look(
    c: &mut NativeCtx<'_>,
    s: &Session,
    widget: &'static str,
    look: &str,
) -> Result<JRef, JavaFault> {
    let app = context::current(c.machine(), s);
    if let Some(known) = gui::installed(s, app, widget) {
        return Ok(known);
    }
    let made = alloc(c.machine(), look)?;
    gui::install(c.machine(), s, app, widget, made)?;
    Ok(made)
}

/// Replace what [`default_look`] answers; null goes back to the built-in look.
pub fn set_default_look(
    c: &mut NativeCtx<'_>,
    s: &Session,
    widget: &'static str,
    look: JRef,
) -> Ret {
    let app = context::current(c.machine(), s);
    gui::install(c.machine(), s, app, widget, look)?;
    Ok(None)
}

/// A mixin with a widget class's `getDefaultLook` and `setDefaultLook`.
macro_rules! look_accessors {
    ($widget:expr, $look:literal) => {
        crate::table::Mixin {
            fields: &[],
            methods: &[
                crate::table::stat("getDefaultLook", concat!("()L", $look, ";"), |_, c, s| {
                    let look = crate::havi::look::default_look(c, s, $widget, $look)?;
                    Ok(Some(bdj_vm::Value::Ref(look)))
                }),
                crate::table::stat("setDefaultLook", concat!("(L", $look, ";)V"), |a, c, s| {
                    crate::havi::look::set_default_look(c, s, $widget, crate::natutil::ref_arg(a, 0))
                }),
            ],
        }
    };
}
pub(crate) use look_accessors;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_prefer_content_then_defaults() {
        use Extent::*;
        const UNSET: (i32, i32) = (-1, -1);
        let content = Some((30, 20));
        for (which, natural, default, grows, want) in [
            (Minimum, content, (5, 5), false, Some((30, 20))),
            (Minimum, None, (5, 6), false, Some((5, 6))),
            (Minimum, None, (5, -1), false, Some((0, 0))),
            (Preferred, content, UNSET, false, Some((30, 20))),
            (Preferred, content, (5, 6), false, Some((5, 6))),
            (Preferred, content, (-1, 6), false, Some((30, 6))),
            (Preferred, None, (5, -1), false, Some((5, 80))),
            (Maximum, content, UNSET, false, Some((30, 20))),
            (Maximum, content, UNSET, true, None),
            (Maximum, None, (5, 6), false, None),
        ] {
            assert_eq!(pick(which, natural, default, (70, 80), grows), want, "{natural:?} {default:?}");
        }
    }

    #[test]
    fn missing_content_falls_back_towards_the_normal_state() {
        assert_eq!(substitutes(0x81), [0x81, 0x81, 0x81, 0x81, 0x80]);
        assert_eq!(substitutes(0x83), [0x83, 0x83, 0x81, 0x81, 0x80]);
        assert_eq!(substitutes(0x87), [0x87, 0x83, 0x85, 0x81, 0x80]);
    }
}
