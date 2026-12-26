//! `HComponentOrdering`: z-order changes shared by `HScene` and `HContainer`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::component::{self, children};
use crate::awt::list;
use crate::gui::queue;
use crate::natutil::{int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, m, ClassDef, Mixin, Ret};

pub static CLASSES: [ClassDef; 1] = [ClassDef::interface("org/havi/ui/HComponentOrdering").methods(&[
    abst("addBefore", "(Ljava/awt/Component;Ljava/awt/Component;)Ljava/awt/Component;"),
    abst("addAfter", "(Ljava/awt/Component;Ljava/awt/Component;)Ljava/awt/Component;"),
    abst("popToFront", "(Ljava/awt/Component;)Z"),
    abst("pushToBack", "(Ljava/awt/Component;)Z"),
    abst("pop", "(Ljava/awt/Component;)Z"),
    abst("push", "(Ljava/awt/Component;)Z"),
    abst("popInFrontOf", "(Ljava/awt/Component;Ljava/awt/Component;)Z"),
    abst("pushBehind", "(Ljava/awt/Component;Ljava/awt/Component;)Z"),
])];

pub static ORDERING: Mixin = Mixin {
    fields: &[],
    methods: &[
        m("addBefore", "(Ljava/awt/Component;Ljava/awt/Component;)Ljava/awt/Component;", add_before),
        m("addAfter", "(Ljava/awt/Component;Ljava/awt/Component;)Ljava/awt/Component;", add_after),
        m("popToFront", "(Ljava/awt/Component;)Z", pop_to_front),
        m("pushToBack", "(Ljava/awt/Component;)Z", push_to_back),
        m("pop", "(Ljava/awt/Component;)Z", pop),
        m("push", "(Ljava/awt/Component;)Z", push),
        m("popInFrontOf", "(Ljava/awt/Component;Ljava/awt/Component;)Z", pop_in_front_of),
        m("pushBehind", "(Ljava/awt/Component;Ljava/awt/Component;)Z", push_behind),
    ],
};

fn index(c: &mut NativeCtx<'_>, this: JRef, child: JRef) -> Option<usize> {
    children(c.machine(), this).iter().position(|k| *k == child)
}

fn insert(c: &mut NativeCtx<'_>, this: JRef, child: JRef, at: usize) -> Ret {
    let args = [Value::Ref(child), Value::Int(at as i32)];
    c.call_method(this, "add", "(Ljava/awt/Component;I)Ljava/awt/Component;", &args).map(Some)
}

/// Move a child so that it ends up at `to` (0 is the front) and repaint it.
fn reorder(
    c: &mut NativeCtx<'_>,
    s: &Session,
    this: JRef,
    child: JRef,
    to: impl FnOnce(&[JRef], usize) -> Option<usize>,
) -> Ret {
    let mut kids = children(c.machine(), this);
    let Some(from) = kids.iter().position(|k| *k == child) else {
        return Ok(Some(Value::Int(0)));
    };
    kids.remove(from);
    let Some(at) = to(&kids, from) else { return Ok(Some(Value::Int(0))) };
    let at = at.min(kids.len());
    if at != from {
        kids.insert(at, child);
        list::set(c.machine(), this, "children", &kids)?;
        component::repaint_all(c.machine(), s, child)?;
    }
    Ok(Some(Value::Int(1)))
}

fn add_before(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "addBefore")?;
    match index(c, this, ref_arg(a, 2)) {
        Some(i) => insert(c, this, ref_arg(a, 1), i),
        None => Ok(Some(Value::Ref(JRef::NULL))),
    }
}

fn add_after(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "addAfter")?;
    match index(c, this, ref_arg(a, 2)) {
        Some(i) => insert(c, this, ref_arg(a, 1), i + 1),
        None => Ok(Some(Value::Ref(JRef::NULL))),
    }
}

fn pop_to_front(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    reorder(c, s, recv(a, "popToFront")?, ref_arg(a, 1), |_, _| Some(0))
}

fn push_to_back(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    reorder(c, s, recv(a, "pushToBack")?, ref_arg(a, 1), |k, _| Some(k.len()))
}

fn pop(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    reorder(c, s, recv(a, "pop")?, ref_arg(a, 1), |_, i| Some(i.saturating_sub(1)))
}

fn push(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    reorder(c, s, recv(a, "push")?, ref_arg(a, 1), |_, i| Some(i + 1))
}

fn pop_in_front_of(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let other = ref_arg(a, 2);
    reorder(c, s, recv(a, "popInFrontOf")?, ref_arg(a, 1), |k, _| k.iter().position(|x| *x == other))
}

fn push_behind(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let other = ref_arg(a, 2);
    reorder(c, s, recv(a, "pushBehind")?, ref_arg(a, 1), |k, _| {
        k.iter().position(|x| *x == other).map(|i| i + 1)
    })
}

pub fn set_index(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Ret {
    let to = int_arg(a, 2).max(0) as usize;
    reorder(c, s, recv(a, "setComponentZOrder")?, ref_arg(a, 1), |_, _| Some(to))?;
    Ok(None)
}

/// `Container.paint` for classes that draw a background first.
pub fn paint_super(a: &[Value], c: &mut NativeCtx<'_>, s: &Session) -> Result<(), JavaFault> {
    crate::awt::container::paint_children(a, c, s).map(|_| ())
}

pub fn set_bounds(c: &mut NativeCtx<'_>, o: JRef, b: [i32; 4]) -> Result<(), JavaFault> {
    queue::call_void(c.machine(), o, "setBounds", "(IIII)V", &b.map(Value::Int))
}
