//! Shorthand for natives that only move values between arguments and fields.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::awt::list;
use crate::gui::queue;
use crate::natutil::{self, fset, int_arg, recv, ref_arg};
use crate::table::Ret;

pub fn set_int(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    fset(c.machine(), recv(a, name)?, name, "I", Value::Int(int_arg(a, 1)))?;
    Ok(None)
}

pub fn set_bool(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    fset(c.machine(), recv(a, name)?, name, "Z", Value::Int((int_arg(a, 1) != 0) as i32))?;
    Ok(None)
}

pub fn set_ref(a: &[Value], c: &mut NativeCtx<'_>, name: &str, desc: &str) -> Ret {
    fset(c.machine(), recv(a, name)?, name, desc, Value::Ref(ref_arg(a, 1)))?;
    Ok(None)
}

pub fn listen(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    list::add(c.machine(), recv(a, name)?, name, ref_arg(a, 1))?;
    Ok(None)
}

pub fn unlisten(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    list::remove(c.machine(), recv(a, name)?, name, ref_arg(a, 1))?;
    Ok(None)
}

pub fn notify(
    c: &mut NativeCtx<'_>,
    owner: JRef,
    name: &str,
    (method, desc): (&str, &str),
    event: JRef,
) -> Result<(), JavaFault> {
    for l in list::items(c.machine(), owner, name) {
        queue::call_void(c.machine(), l, method, desc, &[Value::Ref(event)])?;
    }
    Ok(())
}

pub fn boxed(c: &mut NativeCtx<'_>, v: i32) -> Result<JRef, JavaFault> {
    let r = c
        .machine()
        .invoke_static("java/lang/Integer", "valueOf", "(I)Ljava/lang/Integer;", &[Value::Int(v)])
        .map_err(natutil::jf)?;
    Ok(match r {
        Some(Value::Ref(r)) => r,
        _ => JRef::NULL,
    })
}

/// Whether an object is an instance of a class or interface; null is not.
pub fn is_a(c: &mut NativeCtx<'_>, o: JRef, class: &str) -> Result<bool, JavaFault> {
    Ok(!o.is_null() && c.value_assignable(&Value::Ref(o), class)?)
}

pub fn bad_argument(what: impl Into<String>) -> JavaFault {
    JavaFault::IllegalArgumentException { what: what.into() }
}
