//! `HComponent` and `HContainer`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{self, bool_field};
use crate::awt::event::{self, fire};
use crate::gui::queue;
use crate::natutil::{fget_bool, fget_i32, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{field, m, prot, zero, ClassDef, Ret};

use super::event::{new_focus_event, FOCUS_EVENT};
use super::fields::is_a;
use super::matte::MATTE_LAYER;
use super::order;

pub const COMPONENT: &str = "org/havi/ui/HComponent";
pub const CONTAINER: &str = "org/havi/ui/HContainer";
const LAYERED: &[&str] = &["org/havi/ui/HMatteLayer", "org/dvb/ui/TestOpacity"];

pub static CLASSES: [ClassDef; 2] = [
    ClassDef::abstract_class(COMPONENT, component::COMPONENT)
        .implements(LAYERED)
        .with(&[&MATTE_LAYER])
        .methods(&[
            m("<init>", "()V", |a, c, _| init_native(a, c)),
            m("<init>", "(IIII)V", |a, c, _| init_native(a, c)),
            m("isDoubleBuffered", "()Z", zero),
            m("isOpaque", "()Z", zero),
            m("isEnabled", "()Z", |a, c, _| bool_field(a, c, "enabled")),
            m("setEnabled", "(Z)V", |a, c, _| {
                set_enabled(c, recv(a, "HComponent.setEnabled")?, int_arg(a, 1) != 0)?;
                Ok(None)
            }),
            prot("processFocusEvent", "(Ljava/awt/event/FocusEvent;)V", process_focus),
        ]),
    ClassDef::class(CONTAINER, "java/awt/Container")
        .implements(&["org/havi/ui/HMatteLayer", "org/havi/ui/HComponentOrdering", "org/dvb/ui/TestOpacity"])
        .fields(&[field("grouped", "Z")])
        .with(&[&order::ORDERING, &MATTE_LAYER])
        .methods(&[
            m("<init>", "()V", |a, c, _| init_native(a, c)),
            m("<init>", "(IIII)V", |a, c, _| init_native(a, c)),
            m("isDoubleBuffered", "()Z", zero),
            m("isOpaque", "()Z", zero),
            m("group", "()V", |a, c, _| set_grouped(a, c, 1)),
            m("ungroup", "()V", |a, c, _| set_grouped(a, c, 0)),
            m("isGrouped", "()Z", |a, c, _| bool_field(a, c, "grouped")),
        ]),
];

pub fn init(c: &mut NativeCtx<'_>, this: JRef, bounds: [i32; 4]) -> Result<(), JavaFault> {
    component::init(c.machine(), this)?;
    for (name, v) in ["x", "y", "width", "height"].into_iter().zip(bounds) {
        fset(c.machine(), this, name, "I", Value::Int(v))?;
    }
    Ok(())
}

/// Four consecutive `int` arguments.
pub fn bounds_arg(a: &[Value], at: usize) -> [i32; 4] {
    [0, 1, 2, 3].map(|i| int_arg(a, at + i))
}

/// The constructors: no arguments or the four bounds.
pub fn init_native(a: &[Value], c: &mut NativeCtx<'_>) -> Ret {
    init(c, recv(a, "HComponent.<init>")?, bounds_arg(a, 1))?;
    Ok(None)
}

/// A disabled component is not focusable either.
pub fn set_enabled(c: &mut NativeCtx<'_>, this: JRef, on: bool) -> Result<(), JavaFault> {
    if (fget_bool(c.machine(), this, "enabled")? != 0) != on {
        for f in ["enabled", "focusable"] {
            fset(c.machine(), this, f, "Z", Value::Int(on as i32))?;
        }
    }
    Ok(())
}

fn set_grouped(a: &[Value], c: &mut NativeCtx<'_>, on: i32) -> Ret {
    fset(c.machine(), recv(a, "HContainer.group")?, "grouped", "Z", Value::Int(on))?;
    Ok(None)
}

fn process_focus(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let (this, e) = (recv(a, "HComponent.processFocusEvent")?, ref_arg(a, 1));
    if is_a(c, this, "org/havi/ui/HNavigationInputPreferred")? {
        let id = fget_i32(c.machine(), e, "id")?;
        let e = if is_a(c, e, FOCUS_EVENT)? { e } else { new_focus_event(c, this, id)? };
        let desc = "(Lorg/havi/ui/event/HFocusEvent;)V";
        queue::call_void(c.machine(), this, "processHFocusEvent", desc, &[Value::Ref(e)])?;
    }
    fire(a, c, "focusListeners", event::FOCUS)
}
