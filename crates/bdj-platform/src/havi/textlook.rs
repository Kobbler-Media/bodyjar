use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::gui::queue;
use crate::natutil::{fget_i32, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Ret};

use super::fields::is_a;
use super::look;
use super::textlayout::{DEFAULT_LAYOUT, RENDER};

pub const LOOK: &str = "org/havi/ui/HTextLook";

pub static CLASSES: [ClassDef; 1] = [ClassDef::class(LOOK, "java/lang/Object")
    .implements(&["org/havi/ui/HExtendedLook"])
    .with(&[&look::BASE])
    .methods(&[
        m("fillBackground", look::DRAW, look::fill_all),
        m("renderVisible", look::DRAW, render),
    ])];

fn render(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, g, v) = (recv(a, "HTextLook.renderVisible")?, ref_arg(a, 1), ref_arg(a, 2));
    let layout = layout_of(c, v)?;
    if layout.is_null() || look::content_area(c, this, v)?.is_none() {
        return Ok(None);
    }
    let state = crate::natutil::int_arg(a, 3);
    let text = look::content(c, v, state, ("getTextContent", "(I)Ljava/lang/String;"))?;
    if text.is_null() {
        return Ok(None);
    }
    let insets = c.call_method(this, "getInsets", "(Lorg/havi/ui/HVisible;)Ljava/awt/Insets;", &[Value::Ref(v)])?;
    let args = [Value::Ref(text), Value::Ref(g), Value::Ref(v), insets];
    queue::call_void(c.machine(), layout, "render", RENDER, &args)?;
    Ok(None)
}

fn layout_of(c: &mut NativeCtx<'_>, v: JRef) -> Result<JRef, JavaFault> {
    let o = c.call_method(v, "getTextLayoutManager", "()Lorg/havi/ui/HTextLayoutManager;", &[])?;
    Ok(ref_arg(&[o], 0))
}

/// What the text layout manager wants; only the default one can be asked.
pub fn natural_size(c: &mut NativeCtx<'_>, v: JRef) -> Result<Option<(i32, i32)>, JavaFault> {
    let layout = layout_of(c, v)?;
    if !is_a(c, layout, DEFAULT_LAYOUT)? {
        return Ok(None);
    }
    let desc = "(Lorg/havi/ui/HVisible;)Ljava/awt/Dimension;";
    let d = ref_arg(&[c.call_method(layout, "getPreferredSize", desc, &[Value::Ref(v)])?], 0);
    if d.is_null() {
        return Ok(None);
    }
    let size = (fget_i32(c.machine(), d, "width")?, fget_i32(c.machine(), d, "height")?);
    Ok((size.0 > 0 || size.1 > 0).then_some(size))
}
