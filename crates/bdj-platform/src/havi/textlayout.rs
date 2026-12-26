//! `HDefaultTextLayoutManager`: lines split at newlines, aligned as a block.

use bdj_vm::native::NativeCtx;
use bdj_vm::Value;

use crate::awt::{component, geom};
use crate::natutil::{self, fget_i32, ref_arg};
use crate::session::Session;
use crate::table::{m, nop, ClassDef, Ret};

use super::draw::{self, align, Metrics};
use super::look::{self, Edges};

pub const DEFAULT_LAYOUT: &str = "org/havi/ui/HDefaultTextLayoutManager";
/// The descriptor of `HTextLayoutManager.render`.
pub const RENDER: &str = "(Ljava/lang/String;Ljava/awt/Graphics;Lorg/havi/ui/HVisible;Ljava/awt/Insets;)V";
const SIZE: &str = "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(DEFAULT_LAYOUT, "java/lang/Object")
    .implements(&["org/havi/ui/HTextLayoutManager"])
    .methods(&[
        m("<init>", "()V", nop),
        m("getMinimumSize", SIZE, text_size),
        m("getPreferredSize", SIZE, text_size),
        m("getMaximumSize", SIZE, |_, c, _| {
            let most = i32::from(i16::MAX);
            Ok(Some(Value::Ref(geom::new_dimension(c.machine(), most, most)?)))
        }),
        m("render", RENDER, render),
    ])];

fn text_size(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let v = ref_arg(a, 1);
    let font = component::font_of(c.machine(), s, v)?;
    let fm = Metrics::new(c, s, font)?;
    let size = look::over_states(c, v, |c, o| {
        if !c.machine().is_str_obj(o) {
            return Ok(None);
        }
        let text = natutil::natutil_string(c.machine(), o)?.unwrap_or_default();
        if text.is_empty() {
            return Ok(None);
        }
        let widest = text.split('\n').map(|l| fm.width(s, l)).max().unwrap_or(0);
        Ok(Some((widest, text.split('\n').count() as i32 * fm.line)))
    })?;
    let (w, h) = size.unwrap_or((0, 0));
    Ok(Some(Value::Ref(geom::new_dimension(c.machine(), w, h)?)))
}

fn render(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let Some(text) = natutil::string_arg(c.machine(), a.get(1))? else { return Ok(None) };
    let (g, v) = (ref_arg(a, 2), ref_arg(a, 3));
    let font = component::font_of(c.machine(), s, v)?;
    let fg = component::inherited_attr(c.machine(), v, "foreground")?;
    draw::set_font(c, g, font)?;
    draw::set_color(c, g, fg)?;
    let fm = Metrics::new(c, s, font)?;
    let own = component::geometry(c.machine(), v)?;
    let [x, y, w, h] = Edges::read(c, ref_arg(a, 4))?.inside(own.w, own.h);
    let halign = fget_i32(c.machine(), v, "halign")?;
    let valign = fget_i32(c.machine(), v, "valign")? / 4;
    let block = text.split('\n').count() as i32 * fm.line;
    let mut baseline = y + align(h, block, valign) + fm.ascent;
    for line in text.split('\n') {
        draw::text(c, g, line, x + align(w, fm.width(s, line), halign), baseline)?;
        baseline += fm.line;
    }
    Ok(None)
}
