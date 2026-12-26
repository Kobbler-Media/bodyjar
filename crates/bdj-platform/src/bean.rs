//! Bodies shared by plain data classes: exceptions, events, value types and named constants.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Value};

use crate::natutil::{self, fget_f32, fget_i32, fget_i64, fget_ref, fset, recv, ref_arg};
use crate::session::Session;
use crate::table::{m, ClassDef, Method, Ret};

pub const STRING: &str = "Ljava/lang/String;";
pub const TO_STRING: &str = "()Ljava/lang/String;";

const EXCEPTION: &[Method] = &[
    m("<init>", "()V", |a, c, _| natutil::exception_ctor_empty(a, c)),
    m("<init>", "(Ljava/lang/String;)V", |a, c, _| natutil::exception_ctor_msg(a, c)),
];

/// An exception with the `()` and `(String)` constructors.
pub const fn exception(name: &'static str, superclass: &'static str) -> ClassDef {
    ClassDef::class(name, superclass).methods(EXCEPTION)
}

/// Store the arguments after the receiver, in order.
pub fn store(a: &[Value], c: &mut NativeCtx<'_>, fields: &[(&str, &str)]) -> Ret {
    let this = recv(a, "store")?;
    for ((name, desc), v) in fields.iter().zip(&a[1..]) {
        fset(c.machine(), this, name, desc, v.clone())?;
    }
    Ok(None)
}

/// An event constructor: the source first, then fields in order.
pub fn event(a: &[Value], c: &mut NativeCtx<'_>, fields: &[(&str, &str)]) -> Ret {
    let this = recv(a, "event")?;
    natutil::set_source(c.machine(), this, ref_arg(a, 1))?;
    for ((name, desc), v) in fields.iter().zip(&a[2..]) {
        fset(c.machine(), this, name, desc, v.clone())?;
    }
    Ok(None)
}

pub fn long_field(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    Ok(Some(Value::Long(fget_i64(c.machine(), recv(a, name)?, name)?)))
}

pub fn float_field(a: &[Value], c: &mut NativeCtx<'_>, name: &str) -> Ret {
    Ok(Some(Value::Float(fget_f32(c.machine(), recv(a, name)?, name)?)))
}

/// `String.valueOf(o)`.
pub fn text_of(c: &mut NativeCtx<'_>, o: JRef) -> Result<String, JavaFault> {
    if o.is_null() {
        return Ok("null".into());
    }
    Ok(natutil::call_string(c, o, "toString", TO_STRING)?.unwrap_or_else(|| "null".into()))
}

pub fn string(c: &mut NativeCtx<'_>, text: &str) -> Ret {
    Ok(Some(Value::Ref(c.new_string(text)?)))
}

/// The value of a field by name, as `String.valueOf` shows it.
fn shown(c: &mut NativeCtx<'_>, this: JRef, name: &str, desc: &str) -> Result<String, JavaFault> {
    Ok(match desc {
        "I" => fget_i32(c.machine(), this, name)?.to_string(),
        "Z" => (natutil::fget_bool(c.machine(), this, name)? != 0).to_string(),
        "J" => fget_i64(c.machine(), this, name)?.to_string(),
        "F" => bdj_corelib::floatfmt::float_to_string(fget_f32(c.machine(), this, name)?),
        _ => {
            let o = fget_ref(c.machine(), this, name)?;
            text_of(c, o)?
        }
    })
}

/// `Class[label=value,...]`; each part is a label, a field and its descriptor.
pub fn describe(a: &[Value], c: &mut NativeCtx<'_>, parts: &[(&str, &str, &str)]) -> Ret {
    let this = recv(a, "toString")?;
    let mut text = c.dotted_type_name(this);
    text.push('[');
    for (i, (label, field, desc)) in parts.iter().enumerate() {
        if i > 0 {
            text.push(',');
        }
        text.push_str(label);
        text.push('=');
        text.push_str(&shown(c, this, field, desc)?);
    }
    text.push(']');
    string(c, &text)
}

/// A typed constant: an instance of `class` holding its name, stored in a static of that class.
pub fn named_constants(
    c: &mut NativeCtx<'_>,
    class: &str,
    names: &[(&str, &str)],
) -> Result<(), JavaFault> {
    let desc = format!("L{class};");
    for (constant, name) in names {
        let o = natutil::alloc(c.machine(), class)?;
        let text = c.intern_string(name)?;
        fset(c.machine(), o, "name", STRING, Value::Ref(text))?;
        c.set_static(class, constant, &desc, Value::Ref(o))?;
    }
    Ok(())
}

/// The argument, or `NullPointerException`.
pub fn non_null(a: &[Value], i: usize) -> Result<JRef, JavaFault> {
    let r = ref_arg(a, i);
    if r.is_null() { Err(JavaFault::NullPointerException) } else { Ok(r) }
}

/// Raise a checked exception with no message.
pub fn throw(c: &mut NativeCtx<'_>, class: &str) -> Ret {
    natutil::raise(c, class, "()V", &[])?;
    Ok(None)
}

pub fn unsupported(_: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    throw(c, "java/lang/UnsupportedOperationException")
}

pub fn illegal(what: &str) -> JavaFault {
    JavaFault::IllegalArgumentException { what: what.into() }
}
